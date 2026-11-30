# hio_linux

Backend Linuksa runtime'u hio; zapewnia jednocześnie pętlę zdarzeń `io_uring` (tryb ukończenia) i pętlę zdarzeń `epoll` (tryb gotowości), dostarczając pętli wykonawczej na pojedynczym jądrze: wykrywanie topologii, wybudzanie międzywątkowe, stałe sloty plików, TCP, TLS jądra, partycjonowane przetwarzanie i agregację segmentów UDP, gniazda domen Unix oraz primitive asynchroniczne plików.

Jeden artefakt publikacyjny automatycznie wybiera backend w zależności od środowiska uruchomieniowego: nowe jądra korzystają z `io_uring`, starsze jądra lub ograniczone kontenery przechodzą na `epoll`. Obie pętle współdzielą ten sam zestaw typów publicznych; `LinuxDriver` i poszczególne uchwyty są enumami backendów w fazie kompilacji, więc warstwa protokołowa nie musi znać implementacji faktycznej.

Żądania jądra w trybie ukończenia utrzymują bufor i stan deskryptora do momentu powrotu, a zwykłe wątki systemowe nie przynależą do żadnego pierścienia. `hio_linux` przypina instancje pierścieni, sloty w toku oraz pulę buforów do pojedynczego jądra roboczego, współdzieląc między wątkami jedynie uchwyt wybudzania `LinuxWake`; wybudzanie preferuje wspólną atomową flagę czujności, a jądra robocze w tym samym procesie mogą bezpośrednio dostarczać zdarzenia ukończenia przez pierścień komunikacyjny.

## Kluczowe cechy

- Automatyczna adaptacja podwójnego backendu: `LinuxBackend` rozróżnia tryb automatyczny, wymuszenie `io_uring` i wymuszenie `epoll`; tryb automatyczny zapisuje wynik wykrywania do procesowego cache'u trójsztatnego (nieznany, dostępny, niedostępny). W stanie nieznanym najpierw sprawdza `io_uring_disabled`, a następnie faktycznie tworzy pierścień – sukces oznacza dostępność, odrzucenie możliwości oznacza niedostępność; gdy stan to dostępny, tworzy pierścień bezpośrednio, a jeśli w trakcie działania zostanie zablokowany, zmienia stan na niedostępny; gdy stan to niedostępny, bezpośrednio używa `epoll`. Tymczasowy brak zasobów powoduje jedynie przejście, bez zmiany cache'u.
- Błąd natychmiast oznacza przejście: gdy `io_uring_setup` zwróci `ENOSYS`, `EPERM`, `EACCES` lub `EINVAL`, stan oznaczany jest jako trwale niedostępny i przełączanie na `epoll`; systemy z `io_uring_disabled=2` nie podlegają wykrywaniu. Pozostałe błędy poza tymczasowym brakiem zasobów są przekazywane dalej bez zmian i nie są cache'owane.
- Uchwyty między backendami natychmiast zgłaszają błąd: przekazanie gniazda lub pliku z pętli `epoll` sterownikowi `io_uring` zwraca `InvalidInput` i nie dotyka deskryptorów nienależących do danej pętli.
- Interfejs jądra bez obudowy: wpisy kolejki wysyłki, kolejki ukończenia i współdzielona głowa ringa są odwzorowane bajt w bajt zgodnie z ABI jądra, weryfikowane asercjami rozmiaru i przesunięcia w czasie kompilacji, bez bibliotek obudowywanych przez stronę trzecią.
- Progresywna negocjacja funkcji: inicjalizacja ringa cofa flagi `EINVAL` w zależności od poziomu wsparcia wersji jądra; detekcja kodów operacji i rejestracja deskryptorów ringa są włączane best-effort, a przy braku wsparcia cofają się do ścieżki uniwersalnej。
- Hybrydowe budzenie międzyrdzeniowe: `LinuxWake` przechowuje flagę przebudzenia, `eventfd` i deskryptor docelowego ringa; gdy docelowy rdzeń nie śpi, nie jest wywoływany system call; między rdzeniami roboczymi woli dostawę zero-handle przez `IORING_OP_MSG_RING`, a zwykłe wątki cofają się do `eventfd`。
- Asynchroniczne anulowanie i odzyskiwanie osieroconych zasobów: `OpFuture` w stanie in-flight po odrzuceniu przekazuje własność bufora do kontekstu slotu i ustawia asynchroniczne anulowanie w kolejce; po opóźnionym powrocie jądra uwalnia bufor, wypożyczony blok ringu buforów lub nowo otrzymany deskryptor。
- Pojedyncze przesłanie z oczekiwaniem: odpytywanie zdarzenia wybudzenia i przesłanie zgromadzonych operacji trafiają do jądra w ramach jednego wywołania `submit_and_wait(1, ...)`, więc cykl oczekiwania nie wymaga już dodatkowego wywołania systemowego do przesłania operacji.
- Ponowne wykorzystywanie buforów tymczasowych: otwieranie plików przy użyciu krótkich ścieżek i niewielkie operacje typu scatter-gather współdzielą pulę `ScratchPool` w sterowniku; bufory ścieżek i tablice `iovec` są ponownie wykorzystywane w kolejnych turach, a w czasie bezczynności ich odzyskiwanie jest ograniczane zgodnie z limitem retencji.
- Jednokrotne wyszukiwanie slotu: zdarzenie zakończenia jednym wywołaniem `get_checked_mut` jednocześnie sprawdza generację i pobiera slot; zakończenia zwolnionych lub nieaktualnych operacji są bezpośrednio odrzucane, bez ponownego przeszukiwania tabeli.
- Synchroniczna destrukcja: `LinuxFile` i `LinuxSock` współdzielą jednowątkowy `Rc<OwnedFd>`, a każda operacja w toku przechowuje własny klon; `Drop`, korzystając z domyślnych metod `file_drop` / `sock_drop`, anuluje operację i bezpiecznie zwalnia zasób w wątku wywołującym, bez kolejkowania zadań.
- Warunkowe odzyskiwanie zasobów w czasie bezczynności: `has_dirty_reclaim` jest ustawiana tylko wtedy, gdy w alokatorze slab znajdują się strony nadające się do odzyskania, zarejestrowano hak odzyskiwania lub bufor tymczasowy przekracza limit retencji; dzięki temu pętla bezczynności może blokować się bezterminowo, nie wykonując pustych obrotów.
- Prostopadłe fragmenty funkcji: `uring`, `poll` oraz `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` są niezależnie bramkowane w kompilacji; cele inne niż Linux kompilują do pustej biblioteki, zapewniając, że górna przestrzeń robocza może ukończyć sprawdzanie wieloplatformowe.
- Wykrywanie sprzętu i środowiska: moduł `tune` odczytuje `topology/core_type` i `cpu_capacity`, aby rozróżnić jądra Perf/Eff (gdy pliki brakują lub wartości są nieznane, wszystkie traktowane jako Perf), wzdłuż łańcucha przodków cgroup v2 `cpu.max` (lub v1 `cpu,cpuacct` pod mountem) `cpu.cfs_quota_us` do oceny kwoty CPU, a z poziomu platformy ACPI lub stanu baterii – tryb niskiego zużycia; `profile_env` składa wyniki w `ProfileEnv`. `probe_eff_cpu_li` podaje listę jąder efektywnościowych w tym samym przebiegu wykrywania, `confine_eff_cpu` ogranicza blokujących workerów do tego zbioru, `bind_local_numa` ustawia `MPOL_PREFERRED` dla węzła NUMA pierwszego dozwolonego jądra; wywołujący posiadający już topologię używa `bind_local_numa_node` do bezpośredniego wskazania węzła; gdy jądro nie obsługuje, brak uprawnień lub węzeł poza zakresem – zwraca `false` zamiast niepowodzenia.
- Wspólne primitive Linuksa: topologia, zegar, silnik sygnałów, partycjonowane skanowanie katalogów, wywoływanie procesów, pamięć współdzielona, monitorowanie plików i TLS jądra są centralnie implementowane przez [hio_linux_sys](https://docs.rs/hio_linux_sys); ten crate tylko wiąże umowy i reeksportuje.

## Gateowanie funkcji

| Nazwa funkcji | Włączane łącznie   | Nowe możliwości                                                                                |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Domyślne funkcje | `uring`, `poll`  | Wybór podwójnego backendu                                                                      |
| `uring`  | brak                  | Pętla `io_uring` (tryb ukończenia), surowe op-kody pierścienia `op_code`                       |
| `poll`   | `hio_epoll`           | Pętla `epoll` (tryb gotowości)                                                                 |
| `net`    | brak                  | Wspólne dla obu backendów: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`; tabela stałych slotów plików `io_uring` |
| `tcp`    | `net`                 | `TcpDriver`; `io_uring` – buforowany pierścień hostingu odbioru (z ponownym pobraniem przy `ENOBUFS`) i `SEND_ZC`, `epoll` – sterowanie gotowością do wysyłania i odbierania |
| `ktls`   | brak                  | Instalacja kluczy `SOL_TLS` / `TCP_ULP`; przy jednoczesnym `tcp` – `LinuxSock` implementuje `AsKtlsFd` |
| `udp`    | `net`                 | `UdpDriver`, partycjonowany wysyłanie/odbieranie 64 pakietów i szybka ścieżka asynchronicznych burstów; `io_uring` dodatkowo – agregacja segmentów GSO/GRO |
| `uds`    | `net`                 | `UdsDriver`, ścieżki i gniazda abstrakcyjne `AF_UNIX` – asynchroniczne łączenie i wysyłanie/odbieranie |
| `fs`     | brak                  | `LinuxFile`, `FsDriver` – odczyt/zapis na pozycji, `O_DIRECT`, `fsync`/`fdatasync`, prealokacja i zarządzanie katalogami |
| `signal` | brak                  | `SignalDriver`, `LinuxSignal`; wspólne dla obu backendów: obsługa `sigaction` i sloty deskryptora wybudzania |
| `shm`    | brak                  | `ShmDriver` i `LinuxShm`                                                                       |
| `proc`   | brak                  | `ProcSpawnDriver`, `proc_spawn` i `proc_kill`                                                   |
| `tty`    | brak                  | `TtyDriver` i `LinuxRawGuard`                                                                   |
| `watch`  | brak                  | `WatchDriver`, monitorowanie katalogów, oczekiwanie na zakończenie procesu i oczekiwanie na surowe deskryptory |

Wymagana co najmniej jedna z funkcji: `uring` lub `poll`, inaczej kompilacja celu Linuxa zakończy się niepowodzeniem. Przy jednoczesnym włączeniu `fs` i `tcp`, `LinuxDriver` dodatkowo implementuje `SendFileDriver`: `io_uring` – przez pool rurek i `splice`, `epoll` – przez `sendfile`.

## Układ plików

Ten crate zawiera jedynie wybór backendu i przenośną warstwę uchwytów; implementacje obu pętli zdarzeń znajdują się w odpowiednich crate'ach backendowych.

- `src/lib.rs`: organizacja modułów, gateowanie funkcji i publiczne eksporty z korzenia crate.
- `src/tune.rs`: typy jąder P/E i lista jąder efektywnościowych, kwota CPU cgroup, stan niskiego zużycia oraz wykrywanie lokalnego przypisania NUMA.
- `src/select/mod.rs`: wybór `LinuxBackend`, jednorazowe wykrywanie, reeksportowanie umów `LinuxDriver` / `LinuxWake` / `LinuxPlatform` i enumów uchwytów.
- `src/select/net.rs`: wspólne dla obu backendów `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, oraz instalacja kluczowa `AsKtlsFd` dla `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: przekazywanie umów sterowników do `io_uring` lub `epoll` w zależności od aktywnego backendu.
- Topologia, zegar, silnik sygnałów, partycjonowane skanowanie katalogów, wywoływanie procesów, pamięć współdzielona, monitorowanie plików i TLS jądra implementuje hio_linux_sys; korzeń crate'u reeksportuje jedynie `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` i interfejs kTLS.
- Implementacja `io_uring` w trybie ukończenia (ABI jądra, pierścienie, anulowanie, wybudzanie, gniazda, pierścienie buforów i primitive plików) znajduje się w [hio_uring](https://docs.rs/hio_uring).
- Implementacja `epoll` w trybie gotowości znajduje się w [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: demonstracja budzenia międzywłókien, asynchronicznej operacji noop i zwracania buforów po przekroczeniu limitu czasu.

## Użycie i interfejs

Poniższy kompletny, działający przykład odpowiada `examples/wake_cancel.rs`:

```rust
//! Mieszane wybudzanie, asynchroniczne no-op i zwrot buforu po czasie na pojedynczej pętli zdarzeń Linuksa.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// Uruchomienie dema.
  pub fn run() -> io::Result<()> {
    // Surowe no-op i sloty czasu istnieją tylko w backendzie trybu ukończenia.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Zwykłe wątki systemowe nie posiadają pierścienia, więc mogą jedynie zwiększać licznik zdarzeń.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asynchroniczne no-op są ukończone przez tę samą pętlę.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Czas zachowuje bufor na żywo; po wygaśniu zwraca go bez zmian.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Wybór backendu

- `LinuxBackend::Auto` domyślnie wykonuje automatyczne wykrywanie: zmienna środowiskowa `HIO_LINUX_BACKEND` ma priorytet, następnie odczyt `/proc/sys/kernel/io_uring_disabled`, w końcu jednorazowa weryfikacja przez rzeczywiste `io_uring_setup`; pomyślnie utworzony pierścień jest używany bezpośrednio, bez tworzenia dodatkowego pierścienia testowego.
- `HIO_LINUX_BACKEND` przyjmuje `auto`, `uring`, `io_uring`, `epoll` i `poll`; inne wartości zwracają `InvalidInput`.
- `LinuxDriver::with_backend` może jawno wymusić backend; request backendu nieprzekompilowanego zwraca `Unsupported`.
- `LinuxDriver::backend` zwraca faktycznie używany `IoUring` lub `Epoll`.
- `LinuxPlatform::new_driver` jest równoważne `LinuxDriver::new`, używając trybu automatycznego.

### Podstawowy driver i międzyrdzeniowe budzenie

- `LinuxPlatform` implementuje `Platform`, tworząc przez `new_driver` powiązany z bieżącym wątkiem `Rc<LinuxDriver>` oraz przekazywalny między wątkami `LinuxWake`.
- `LinuxDriver` implementuje `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) i zapewnia `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` oraz metody obserwacji stanu (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). Backend `epoll` nie ma surowych slotów pierścienia – te metody obserwacji zwracają zero lub `false`, a metody wysyłania zwracają `Unsupported`.
- `LinuxWake` implementuje `RemoteWake`; `wake` jest do użytku zwykłych wątków, `wake_from_core` – gdy wątek wywołujący posiada sterownik i obie strony to `io_uring` – preferuje bezpośrednie dostarczenie przez pierścień komunikacyjny, inaczej przechodzi na `eventfd`.
- `op_code` udostępnia stałe kodów operacji `io_uring` używane przez wewnętrzne sondy.

### Wykrywanie topologii i zegar

- `LinuxTopo` implementuje `Topology`, odczytując CPU systemu, węzły NUMA, grupy hyperthreadingu oraz ograniczenia cpuset/cgroup i zapewniając wiązanie afinicji rdzeni.
- `LinuxClock` implementuje `Clock`; `mono_now_ns` zwraca monotoniczny znacznik czasu w nanosekundach.
- `platform::IS_NATIVE` wskazuje, czy bieżący build jest skierowany na platformę Linux.

### Uniwersalne gniazda i tabela plików o stałym rozmiarze

Wymaga włączenia funkcji `net`.

- `UnboundSock` encapsuluje surowy deskryptor gniazda jeszcze nieprzypięty do konkretnej pętli zdarzeń (implementuje `AsRawFd` i `AsFd`; `domain` / `sock_type` – przeglądanie rodziny i typu protokołu); można go przenieść do docelowego jądra przez `sock_adopt`.
- `LinuxSock` składa się z wariantu `io_uring` lub `epoll`; zapewnia `raw_fd`, `domain`, `sock_type` i `detach_fd`; wariant `io_uring` ma dodatkowo indeks stałego slotu pliku `fixed_idx`, a przy destrukcji własności automatycznie wyrejestrowuje slot i zamyka deskryptor.
- `LinuxBufPool` i `LinuxManagedBuf` zapewniają bufor odbioru zarządzany per arena stronic; obserwacja: `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; wariant `io_uring` ma dodatkowo `pbuf_active`, `enobuf_cnt` i bezpośredni `alloc`; wariant `epoll` wypożycza pod zapotrzebowanie przez jądro przez podpowiedzi bajtowe.
- Oba backendy `LinuxDriver` implementują `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, domyślny `sock_drop`); obserwacja stałej tabeli plików (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) pod `epoll` zwraca zera.

### Transmisja TCP i szyfrowanie jądra

- Po włączeniu funkcji `tcp`, `LinuxDriver` implementuje `TcpDriver`, obejmując `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (wspiera nawiązywanie TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`.
- Przy jednoczesnym włączeniu `tcp` i `ktls` eksportowane są `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, stałe `TLS_CIPHER_*` oraz struktury serii `TlsCryptoInfo`; `LinuxSock` udostępnia `AsKtlsFd` do wstrzykiwania kluczy nadawania/odbioru do jądra.

### Partia UDP i agregacja segmentów

Wymaga włączenia funkcji `udp`.

- `LinuxDriver` implementuje `UdpDriver`, obejmując konfigurację synchroniczną (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchroniczne nadawanie/odbieranie pojedynczych pakietów i partii (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) oraz nieblokujące szybkie ścieżki (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Limit partii to 64 datagramy; limit payloadu pojedynczego pakietu GSO zbiega do 65507 bajtów dla IPv4 / 65487 bajtów dla natywnego IPv6 (`gso_max_seg` zwraca 1 po nieudanej sondzie lub degradacji); gdy jądro nie wspiera `UDP_SEGMENT` lub zgłasza błąd przekroczenia limitu, automatycznie wykonuje podział lub przełącza na ścieżkę `sendmmsg`.

### Gniazda domeny Unix

Wymaga włączenia funkcji `uds`.

- `LinuxDriver` implementuje `UdsDriver`, dostarczając `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`; obsługuje gniazda ścieżkowe i abstrakcyjnej przestrzeni nazw.

### Operacje na plikach i zero-copy wysyłka

- Po włączeniu funkcji `fs` eksportowane jest `LinuxFile` (`raw_fd` i `AsRawFd`); `LinuxDriver` implementuje `FsDriver`: `Cap::direct_io` jako true, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (pod `io_uring` `SyncMode::Data` i `SyncMode::Barrier` przez `IORING_FSYNC_DATASYNC`, pod `epoll` odpowiednio `fdatasync`; `SyncMode::Full` przez `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, domyślny `file_drop`, oraz `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Przy jednoczesnym włączeniu `fs` i `tcp`, `LinuxDriver` implementuje `SendFileDriver::send_file_raw`: `io_uring` – cache'uje parne rurki w jądrze i asynchronicznie przenosi zakresy plików do gniazda strumieniowego przez `splice`; `epoll` – używa `sendfile(2)` do tego samego zero-copy.
- `io_uring` obsługuje buforowanie stałe: `register_buf_li` rejestruje `IORING_REGISTER_BUFFERS` z listą `IoSliceRaw`; `file_read_fixed_at` i `file_write_fixed_at` używają indeksu slotu przez `READ_FIXED` / `WRITE_FIXED`, eliminując koszt blokowania stron przy każdej transakcji; `unregister_buf_li` wyrejestrowuje, a destrukcja sterownika automatycznie wyrejestrowuje przed zamknięciem pierścienia.
- `register_buf_li` to metoda `unsafe`: podczas rejestracji adres i długość bufora muszą pozostać ważne i nie mogą być zwalniane ani przydzielane ponownie. Backend `epoll` nie ma stałej tabeli buforów – rejestracja zwraca `Unsupported`, wyrejestracja jest no-op.

### Cross-build poza Linuksem

Na celach innych niż Linux nie są eksportowane sterowniki, typy sieciowe i plikowe; ciało crate'u jest puste, zapewniając, że górna przestrzeń robocza może ukończyć kompilację i sprawdzanie wieloplatformowe (macOS, Windows itp.).
