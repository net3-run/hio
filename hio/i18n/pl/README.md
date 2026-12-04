# hio

Jednowątkowa dla każdego rdzenia fasada asynchronicznego runtime'u. Aplikacje zależą tylko od tego crate'a, a backend platformy jest wybierany statycznie w czasie kompilacji: Linux korzysta z io_uring lub epoll, macOS z kqueue, Windows z IOCP, a bare metal z pierścienia zakończeń udostępnianego przez płytkę.

Nazwa pakietu i biblioteki to `hio`. Symbole połączeń, takie jak grupy harmonogramowania, etykiety rodzajów kanałów i konwersje kTLS, są oznaczone jako `#[doc(hidden)]`; kontrakty backendu, takie jak `DriverCfg`, `PollMode`, są teraz eksponowane przez `hio::r#trait`, a publiczny interfejs określają poniższe moduły.

Warstwy włączane na żądanie: sieci (TCP/UDP/UDS), pliki, DNS, TLS, klient HTTP, sygnały, timery, harmonizacja międzyrdzeniowa i kanały. Brak globalnego kradzieży pracy, brak stanu współdzielonego między rdzeniami; każdy rdzeń posiada własny sterownik, pulę buforów i kolejkę zadań; współpraca między rdzeniami odbywa się wyłącznie za pomocą komunikatów i wybudzeń.

## Kluczowe cechy

- Jedna zależność: aplikacja pisze wyłącznie `use hio::...`, a backend i pakiety domenowe są statycznie konfigurowane przez cechy — wybór platformy nie jest dokonywany przy każdym wywołaniu.
- Wyłączność per rdzeń: jeden `Runtime` obsługuje jeden rdzeń; zadania nie wymagają `Send`, a sterownik, pula buforów i kolejki nie przekraczają wątków.
- Statyczne aliasy platform: `PlatPlatform`, `PlatDriver` i `PlatTopo` są wiązane z systemem docelowym w czasie kompilacji, a kod biznesowy ulega na tej podstawie monomorfizacji; `PlatWake` to uchwyt budzenia zwracany przez `local_wake`.
- Poziomy sprzętowe: `RuntimeBuilder` na podstawie presetów i wykrywania sprzętu wyznacza głębokość pierścienia, sposób oczekiwania i limit puli blokującej; `Runtime::profile` raportuje faktycznie obwiązujące wartości.
- Podwójny punkt wejścia: `Runtime::block_on` — sterowanie ręczne; `#[hio::main]` oraz `#[hio::test]` w fazie kompilacji zestawiają wejście jednowądrowe lub symetrycznie wielowądrowe (SMP).
- Ortogonalne funkcje: sieci, pliki, DNS, TLS, HTTP, sygnały, kanały i mesh międzyrdzeniowy są bramkowane niezależnie; niewłączone warstwy nie wchodzą do grafu zależności.
- Fasada baremetal: przy `target_os = "none"` kompilacja z `#![no_std]` + `alloc`; zachowanie typów domenowych, usunięcie `Runtime` dedykowanego dla hosta.

## Użycie i interfejs

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Buduje jednordzeniowy runtime; pętla zdarzeń przypięta do bieżącego wątku.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Zadania nie wymagają Send; mogą przechwytywać jednowątkowy stan typu Rc i RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Jednordzeniowy runtime

`Runtime::new` buduje z domyślną konfiguracją; gdy trzeba wskazać backend, poziom lub przypięcie do rdzenia, używaj `RuntimeBuilder`.

- `RuntimeBuilder::new`: domyślnie `Backend::Auto`, `ProfilePreset::Balanced`, bez przypięcia do rdzenia.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` i `Iocp`; gdy wskaże się pętlę niewspieraną na bieżącej platformie, `build` zwraca `Unsupported`.
- `preset` / `profile`: wybór poziomu albo bezpośrednie zainstalowanie wydedukowanego `HardwareProfile`.
- `pin_cpu` / `pin_li` / `numa_local`: przypięcie do pojedynczego logicznego rdzenia, grupy rdzeni lub najbliższego węzła NUMA.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: skale kola czasowego i geometria pierścienia.
- `build`: tworzy `Runtime`; odrzucone przez jądro pollowania lub rejestracje są cofane, a `profile` raportuje faktyczne wartości.

`Runtime` oferuje:

- `block_on`: napędza future na bieżącym wątku; na czas wejścia instaluje aktywny kontekst sterownika.
- `spawn` / `spawn_in`: umieszczają zadania `!Send` w grupie harmonogramowania bieżącego rdzenia i zwracają awaitowalny `JoinHandle`; grupę harmonogramowania oraz elementy dostrajania udziałów pobiera się z `hio::rt::tuning`.
- `spawn_blocking`: przekazuje blokującą zamknięcie leniwie uruchamianej puli wątków roboczych bieżącego rdzenia.
- `set_group_share` / `group_share`: regulowanie sprawiedliwego udziału grupy harmonogramu.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: odczyt sterownika, możliwości, poziomu i uchwytu wybudzenia bieżącego rdzenia.
- `current_driver` / `try_current_driver`: pobranie sterownika bieżącego rdzenia wewnątrz runtime'u.

### Bufor stały

`hio::fs` udostępnia zaimplementowane już przez backend operacje odczytu i zapisu z zarejestrowanego bufora; wywołujący nie muszą nazywać typów `io_uring`:

- `fixed_buf`: czy bieżący sterownik obsługuje stałe zarejestrowane bufory; `epoll`, `kqueue` i IOCP zwracają `false`, a bare metal nie udostępnia tej grupy fasad.
- `register_buf_li` / `unregister_buf_li`: rejestrują ciągły obszar pamięci jako stały bufor; w czasie rejestracji nie wolno zwalniać ani realokować tej pamięci.

Po rejestracji zwykłe `read_at` / `write_at` automatycznie przełączą się na `READ_FIXED` / `WRITE_FIXED`, gdy cały bufor znajdzie się w zarejestrowanym slocie; bufory poza nim nadal będą korzystać ze zwykłej ścieżki. Stałe transfery nadal przenoszą własność bufora, a w razie anulowania future sterownik zachowuje bufor aż do zakończenia, dlatego nie jest potrzebny dodatkowy interfejs surowych wskaźników. Częstą przyczyną niepowodzenia rejestracji jest limit pamięci zablokowanej (locked-memory) jądra; wtedy `fixed_buf` nadal ma wartość `true`, a wywołujący powinien na podstawie wartości zwracanej przez `register_buf_li` zdecydować, czy kontynuować rejestrację. `unregister_buf_li` jest `unsafe`: wyrejestrowanie jest możliwe dopiero po zakończeniu wszystkich stałych transferów.

### Wielordzień i makro wejścia

`run_each` tworzy przypięty `Runtime` dla każdego rdzenia, symetrycznie uruchamia ten sam wyrażenie zamykające, a na końcu zbiera wyniki w kolejności rdzeni.

```rust
use hio_trait::Placement;

// 4 rdzenie zwracają własny indeks.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` oraz `#[hio::test]` są ponownie eksportowane przez [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) pod cechą `macro`. Domyślnie `mode = "master"`; przy `mode = "each"` na każdym jądrze uruchamiana jest osobna kopia, a zwracana wartość pochodzi z jądra 0.

```rust
use std::io;

// Składa w czasie kompilacji jednordzeniowy punkt wejścia.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Poziomy sprzętowe

`ProfilePreset` obejmuje `Balanced`, `Latency`, `Throughput` i `LowMemory`. `Runtime::profile` zwraca głębokość pierścienia faktycznie zaakceptowaną przez sterownik, `poll_mode`, `napi`, `page_byte` itp.; odrzucone przez jądro żądania pojawiają się jako wartości awaryjne, a żądana wartość nie jest zapisywana jako fakt.

### Ponowny eksport modułów

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` oraz `hio::tty` — w zależności od funkcji eksponują typy odpowiedniego crate'u. `hio::rt` dostarcza `Runtime`, `CoreCtx`, `run_each` oraz statyczne aliasy platformy; jego podmoduł `tuning` eksponuje grupy harmonogramu, preempcję i strojenie stanu rdzenia; `hio::r#trait` dostarcza kontraktów backendu, takich jak `DriverCfg`, `PollMode` i `SetupTier`. `hio::time` dostarcza `sleep`, `timeout` i `interval`; `hio::topo` dostarcza wykrywanie topologii, listę dostępnych rdzeni i przypisywanie do rdzenia. `hio::tcp` dodatkowo dostarcza `listen`, `listen_reused`, `connect` i `connect_host`; `hio::idle` w funkcji `idle-poll` dostarcza `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` i `idle_set_on`; `hio::dns` w funkcji `tcp` ponownie eksponuje `connect_happy` i `connect_happy_with`; `hio::tls` ponownie eksponuje `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` i `ktls_compiled`.

## Bramkowanie funkcji

| Funkcja    | Włączane łącznie              | Nowa możliwość                                      |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| domyślna   | `macro`                         | `Runtime`, aliasy platformowe i makro wejścia      |
| `macro`    | Brak                            | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`  |
| `sync`     | Brak                            | `hio::sync` — prymitywy synchronizacji dla pojedynczego rdzenia |
| `mesh`     | Brak                            | `hio::mesh` — planowanie między rdzeniami            |
| `chan`     | `hio_chan/rt`                   | `hio::chan` — kanały blokujące i asynchroniczne      |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                               |
| `net`      | backend `net`                   | `hio::net` — bazowa warstwa socketów                  |
| `tcp`      | `net`                           | `hio::tcp` — strumienie TCP i nasłuchiwanie           |
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` masowe nasłuchiwanie nieczynnych (idle) socketów TCP o wysokiej gęstości (zerowy koszt w typowym gorącym szlaku) |
| `udp`      | `net`                           | `hio::udp` — datagramy i przesyłanie wsadowe          |
| `uds`      | `net`                           | `hio::uds` — gniazda domeny Unix                     |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` — resolver nazw                            |
| `fs`       | backend `fs`                   | `hio::fs` — pliki asynchroniczne                      |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` strumienie TLS                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` — klient HTTP                              |
| `req-json` | `req`                           | Ciało żądania JSON                                    |
| `signal`   | `hio_signal`, backend `signal`     | `hio::signal` strumienie sygnałów                                 |
| `shm`      | `chan`                          | `hio::shm` — pamięć współdzielona                     |
| `watch`    | backend `watch`                 | `hio::watch` — nasłuchiwanie katalogów i montowań     |
| `proc`     | backend `proc`                  | `hio::proc` — procesy potomne                         |
| `tty`      | backend `tty`                   | `hio::tty` — informacje o terminalu                   |
| `ext`      | rozszerzenia `fs`, `net`        | rozszerzone opcje plików i gniazd                     |
| `pass`     | `uds`                           | przekazywanie deskryptora w domenie Unix               |
| `bare`     | `hio_bare`                      | backend baremetal                                     |
| `full`     | wszystkie                       | pełne złożenie                                         |

`target_os = "none"` dopuszcza wyłącznie wycinki `bare`, `net`, `fs` i `watch`: `Runtime` dedykowany dla hosta, `chan`, `dns`, `mesh`, `signal`, `tls` i `mock` są niedostępne na baremetal; ich włączenie generuje jasną diagnozę przez `compile_error!`.
