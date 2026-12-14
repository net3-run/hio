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

### Sygnały i Ctrl+C

`hio::signal` udostępnia strumień sygnałów, jednorazowe oczekiwanie, przeładowania i blokady wyłączenia, a także domyślne powiązanie punktu wejścia Ctrl+C z bieżącym środowiskiem uruchomieniowym. `ShutdownFlag` zapisuje Ctrl+C (`watch_ctrl_c_shutdown` obejmuje również sygnał `SIGTERM` w systemach Unix) w blokadzie współdzielonej między rdzeniami; pętle klatek, które nie mogą czekać, muszą jedynie okresowo sprawdzać `hit` między kolejnymi klatkami.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Wywołanie spoza środowiska uruchomieniowego zwraca błąd, a nie jest już tłumione do wartości false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Przywraca terminal, wyświetla podsumowanie, a następnie kończy działanie.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`：tworzy blokadę, umożliwia okresowe sprawdzanie, odczytuje rodzaj sygnału oraz ręcznie ustawia i resetuje blokadę.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`：nasłuchują odpowiednio sygnału Ctrl+C i sygnału wyłączenia w bieżącym środowisku uruchomieniowym, zapisują dostarczone sygnały w istniejącej blokadzie i zwracają backendowy `SignalWatch`; wywołanie spoza środowiska uruchomieniowego zwraca błąd.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`：wykonują jednorazowo funkcję zwrotną przy pierwszym dostarczeniu sygnału, przy czym zadanie nadal należy do bieżącego środowiska uruchomieniowego.

Po odrzuceniu `SignalWatch` zwalniany jest jedynie uchwyt; zadanie nasłuchiwania nadal istnieje wraz ze środowiskiem uruchomieniowym. Aby je anulować, należy wywołać jego metodę `abort`.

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

### Serwer HTTP

Po włączeniu funkcjonalności `srv` moduł `hio::srv` przypisuje `hio_srv` do sterownika bieżącej platformy oraz udostępnia domyślne metody `Server::bind` i `with_ctrl_c`, które pobierają bieżące środowisko uruchomieniowe:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Adres nasłuchiwania jest powiązywany z rdzeniem środowiska uruchomieniowego, a blokada Ctrl+C jest instalowana wraz z nim.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`：powiązanie z rdzeniem bieżącego środowiska uruchomieniowego, jawnym rdzeniem sieciowym lub już nasłuchującym gniazdem.
- `with_ctrl_c`：instaluje nasłuchiwanie sygnałów Ctrl+C / `SIGTERM`, które jest włączane tylko raz przez `serve`; jest to równoznaczne z przekazaniem `ShutdownFlag::new()`.
- `as_inner` / `into_inner`：zwracają `hio_srv::Server` z jawnie podanymi parametrami sterownika.
- `with_tls` i `serve_h3` są wprowadzane odpowiednio przez funkcjonalności `srv-tls` i `srv-h3`.

### Poziomy sprzętowe

`ProfilePreset` obejmuje `Balanced`, `Latency`, `Throughput` i `LowMemory`. `Runtime::profile` zwraca głębokość pierścienia faktycznie zaakceptowaną przez sterownik, `poll_mode`, `napi`, `page_byte` itp.; odrzucone przez jądro żądania pojawiają się jako wartości awaryjne, a żądana wartość nie jest zapisywana jako fakt.

### Ponowny eksport modułów

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` oraz `hio::tty` udostępniają typy z odpowiednich crate'ów w zależności od włączonych cech. `hio::rt` zapewnia `Runtime`, `CoreCtx`, `run_each` oraz statyczne aliasy platformowe (w tym `PlatWake`), a podmoduł `tuning` udostępnia grupy harmonogramu, mechanizmy przełączania kontekstu oraz optymalizacje stanu rdzeni; `hio::r#trait` dostarcza umowy implementacyjne warstwy backendowej, takie jak `DriverCfg`, `PollMode` i `SetupTier`. `hio::time` oferuje `sleep`, `timeout`, `interval`, `TimerSlot` oraz odczyt zegara systemowego; `hio::slab` uzupełnia o ponowne eksporty inwazyjnych list połączonych, `WakerSlot`, `WeakHookList` oraz kolejek opóźnionych zadań; `hio::buf` uzupełnia o ponowne eksporty `ManagedBuf` oraz prymitywy kopiowania w puli; `hio::sync` zawiera kanał rozgłoszeniowy `watch`; `hio::topo` zapewnia wykrywanie topologii, listę dostępnych rdzeni oraz wiązanie do rdzeni. `hio::tcp` dodatkowo udostępnia `listen`, `listen_reused`, `connect` i `connect_host`; `hio::idle` w ramach cechy `idle` oferuje `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` oraz `idle_set_on`; `hio::dns` w ramach cechy `tcp` ponownie eksportuje `connect_happy` i `connect_happy_with`; `hio::tls` ponownie eksportuje `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` oraz `ktls_compiled`; `hio::cert` w ramach cechy `cert` agreguje i ponownie eksportuje `hio_cert` oraz `hio_cert_trait`; `hio::signal` dodatkowo udostępnia `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` oraz `watch_ctrl_c*`. Dostęp do kontekstu wątku oraz haki wywoływane po przebudzeniu są dostępne bezpośrednio z korzenia crate'a: `current_driver`, `current_net_core`, `current_resolver` (w tym jego wersja `try_`) oraz `register_wake_hook` / `unregister_wake_hook`.

## Bramkowanie funkcji

| Funkcja    | Włączane łącznie              | Nowa możliwość                                      |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Domyślnie    | `macro`, `epoll`, `uring`       | `Runtime`, aliasy platformowe, punkty wejścia makr i domyślne pętle zdarzeń            |
| `macro`    | Brak                            | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`  |
| `sync`     | Brak                            | `hio::sync` — prymitywy synchronizacji dla pojedynczego rdzenia |
| `mesh`     | Brak                            | `hio::mesh` — planowanie między rdzeniami            |
| `chan`     | `hio_chan/rt`                   | `hio::chan` — kanały blokujące i asynchroniczne      |
| `net`      | backend `net`                   | `hio::net` — bazowa warstwa socketów                  |
| `tcp`      | `net`                           | `hio::tcp` — strumienie TCP i nasłuchiwanie           |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` — gęste, zbiorcze nasłuchiwanie nieaktywnych połączeń TCP (bez narzutu w normalnej ścieżce wykonania) |
| `udp`      | `net`                           | `hio::udp` — datagramy i przesyłanie wsadowe          |
| `uds`      | `net`                           | `hio::uds` — gniazda domeny Unix                     |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` — resolver nazw                            |
| `fs`       | backend `fs`                   | `hio::fs` — pliki asynchroniczne                      |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` — strumienie TLS w przestrzeni użytkownika                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | Umowa dotycząca dynamicznego buforowania i ładowania certyfikatów na pojedynczym rdzeniu w `hio::cert` |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | opcjonalne odciążenie TLS do jądra po nawiązaniu połączenia                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` — klient HTTP                              |
| `req-json` | `req`                           | Ciało żądania JSON                                    |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` — serwer HTTP                              |
| `srv-mw`   | `srv`                          | `hio::srv` — uniwersalne middleware HTTP                          |
| `srv-tls`  | `srv`、`tls`                   | Serwerowe nawiązywanie TLS                          |
| `srv-h2`   | `srv`                           | Serwer HTTP/2                                        |
| `srv-h3`   | `srv-tls`、`udp`                | Serwer HTTP/3                                        |
| `srv-cert` | `srv-tls`, `cert`              | Serwer TLS dynamicznie wdrażający certyfikaty na podstawie SNI |
| `signal`   | `hio_signal`, backend `signal`     | `hio::signal` strumienie sygnałów                                 |
| `shm`      | `hio_queue`                     | Współdzielona pamięć `hio::shm`                      |
| `watch`    | backend `watch`                 | `hio::watch` — nasłuchiwanie katalogów i montowań     |
| `proc`     | backend `proc`                  | `hio::proc` — procesy potomne                         |
| `tty`      | backend `tty`                   | `hio::tty` — informacje o terminalu                   |
| `ext`      | `hio_fs`                       | Wygodne funkcje rozszerzeń systemu plików `hio_fs::ext`           |
| `bare`     | `hio_bare`                      | backend baremetal                                     |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Zawiera `srv-h2`/`srv-h3`/`srv-cert`, z wyłączeniem `mock` i `bare` |

Na `target_os = "none"` można skompilować wycinki `bare`, `net`, `fs`, `watch`, `proc`, `tty` i `shm`; hostowy `Runtime` oraz takie warstwy hosta jak `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` są niedostępne — po ich włączeniu kompilacja się nie powiedzie (`unresolved import` lub brak `std`).
