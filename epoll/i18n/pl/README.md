# hio_epoll

Backend getowy Linux dla runtime'u hio. Pętla zdarzeń na pojedynczym rdzeniu opiera się na jednym deskrytorze `epoll`; zapewnia budzenie między wątkami, topologię i zegary, zarządzanie gotowością gniazd, TCP, UDP, gniazda domeny Unix, operacje na plikach, nasłuchiwanie sygnałów oraz wysyłanie przez `sendfile`.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) można używać bezpośrednio z tego crate, a w trybie automatycznym służy on jako zapas, gdy jądro nie obsługuje `io_uring` (np. wersja poniżej 5.1) lub gdy uprawnienia kontenera są ograniczone. Oba współdzielą ten sam zestaw publicznych typów i kontrakt sterownika [hio_trait](https://docs.rs/hio_trait), więc protokoły wyższych warstw nie muszą znać faktycznego backendu.

`epoll` nie może sterować zwykłych plików — wywołania dotyczące dysku są przekazywane do współdzielonego wątku puli dyskowej uruchamianego na żądanie, a zdarzenia zakończenia wracają do pętli zdarzeń wraz z budzeniem.

## Kluczowe cechy

- Pętla zdarzeń na jednym deskrytorze: pętlę tworzy `epoll_create1`, `epoll_pwait2` zbiera gotowość z wygaszeniem w nanosekundach (starsze jądra cofają się do `epoll_wait` z wygaszeniem zaokrąglonym w górę do milisekund), w jednej rundzie co najwyżej 128 zdarzeń, po odzyskaniu niezajętych pozostawia 32 miejsca.
- Wywołanie krawędziowe: przy przysposobieniu gniazda rejestruje się raz zainteresowanie czytaniem `EPOLLIN | EPOLLET | EPOLLRDHUP`; krawędź po stronie czytania zgłasza wyłącznie prawdziwe przejścia stanów. `HIO_EPOLL_ET=0` pozwala przy tworzeniu pętli cofnąć się do wywołania poziomowego. `EPOLLOUT` pozostaje wywołane poziomo i jest montowane tylko, gdy piszący oczekuje, aby niemal zawsze prawdziwy stan zdatności do zapisu nie blokował uśpienia pętli. Dla każdego gniazda zapisuje się zarejestrowany w jądrze wzór zainteresowania i wysyła `EPOLL_CTL_MOD` wyłącznie przy zmianie wzoru; niepowodzenie modyfikacji czyści buforowany bit gotowości i przekazuje błąd kolejnemu oczekiwaniu — nigdy nie traktuje się go jako gotowość.
- Bramkowanie bufora gotowości po stronie czytania: gdy pojedyncze odczytanie jest krótsze niż pojemność bufora, dowodzi to, że gniazdo zostało wypompowane — natychmiast czyści się `RD_READY` / `RD_ASSUMED`, a kolejna operacja odbierania zatrzymuje się w `epoll_pwait2`; gdy odczyt wypełnia całe okno, buforowy bit pozostaje, bo jądro w trybie krawędziowym nie zgłosi ponownie tego samego stanu czytelności — dzięki buforowemu bitowi kolejne odbieranie wchodzi od razu do jądra bez stałego zatrzymania. Wynik zero bajtów (połowa zamknięcia po drugiej stronie) również pozostawia buforowy bit, a kolejne odczyty nadal zwracają natychmiast 0. Dokumentacja modułu opisuje ten niezmiennik: „wypompuj do `EAGAIN` lub zachowaj pełne okno".
- Bufor gotowości i weryfikacja generacji: uchwyt kapsuluje `Sock` współdzielonego silnika [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) i bezpośrednio trzyma `Rc<SockReady>`; ścieżka krytyczna odczytuje buforowy bit bez pożyczania sterownika i bez przeszukiwania tabeli; `SockReadyTable` weryfikuje generację `ReadyKey` dla każdego slotu — spóźnione zdarzenie z jądra nie trafi w zwolniony lub ponownie użyty slot.
- Izolacja zamknięcia połowy i przeterminowanych błędów: `EPOLLRDHUP` jest zapisywany jako `RD_EOF`, oznaczający wyłącznie zamknięcie strony pisania po drugiej stronie — nie budzi oczekujących na pisanie. Napotkanie `WouldBlock` czyści buforowy bit i przeterminowany `RD_ERR`; wciąż obecny błąd zostanie zgłoszony przez kolejne `EPOLLERR`.
- Wysyłanie bez sygnałów: ścieżki `send` zawsze zawierają `MSG_NOSIGNAL`; reset po drugiej stronie zwracany jest jako błąd, nie generując `SIGPIPE`.
- Aktywne opytywania gniazd: gdy `DriverCfg.net_busy_poll_us` jest różne od zera, przysposobione gniazda (w tym `sock_from_std_tcp` / `sock_from_std_udp`) jednokrotnie ustawiają `SO_BUSY_POLL`, a następnie `SO_INCOMING_CPU` wg bieżącego rdzenia wątku wywołującego, dzięki czemu stos sieciowy utrzymuje miękkie przerwanie odbierania pakietów tego gniazda na tym samym rdzeniu. Jeśli jądro nie obsługuje lub odrzuci którykolwiek z opcji, pozostawia się domyślną ścieżkę przerwania, a przysposobienie i tak się powiedzie.
- Budzenie między wątkami: `EpollWake` składa się z `eventfd` i współdzielonego `AwakeFlag`. Gdy docelowa pętla działa, ustawia się jedynie flagę; licznik zapisuje się dopiero, gdy docelowa pętla ma wejść w uśpienie. Budzenie po zamknięciu pętli jest operacją pustą.
- Czysta runda bez pożyczania: stan nasłuchiwania sygnałów jest buforowany w `EpollDriver`; przy braku nasłuchiwania cała runda pomija pożyczanie stanu sygnałów. Cztery lokalne dla wątku kolejki opóźnionego zwalniania są najpierw sprawdzane pod kątem pustki — pusta runda nie wykonuje degradacji referencji słabej ani nie bierze pożyczki kolejki.
- Ponowne użycie tabeli slotów generacyjnych: sloty dla nasłuchiwania katalogów / procesów / surowych deskryptorów oraz nasłuchiwania montowań prowadzi `GenSlab` z [hio_slab](https://docs.rs/hio_slab), lokalizacja O(1) wg indeksu i generacji; spóźnione zdarzenia z jądra nie trafią w zwolniony lub ponownie użyty slot.
- Współdzielona podstawa: [hio_posix](https://docs.rs/hio_posix) dostarcza pulę wątków plikowych i pomocnicze funkcje gniazd, [hio_linux_sys](https://docs.rs/hio_linux_sys) dostarcza topologię, zegary, silnik sygnałów, batchowe skanowanie katalogów, tworzenie procesów, pamięć współdzieloną, nasłuchiwanie plików i opytywania surowych deskryptorów — oba backendi Linuxowe współdzielą tę samą implementację.
- Zero kopiowania w jądrze: gdy włączono jednocześnie `fs` i `tcp`, implementowany jest `SendFileDriver`, który przez `libc::sendfile` przenosi zakres pliku do gniazda strumieniowego, maks. 1 MiB na raz; gdy bufor wysyłki się zapełni, zatrzymuje się na gotowości pisania i kontynuuje.
- Synchroniczne niszczenie: `Drop` w `EpollSock` w sposób bezpieczny wobec anulowania na wątku wywołującym odrejestrowuje zainteresowanie, zwraca slot, zamyka deskryptor i budzi oczekujące zadania; `EpollFile` współdzieli deskryptor przez `Rc<OwnedFd>`, operacje w toku trzymają klon — ostatni posiadacz zamyka. Wyższe warstwy bezpośrednio porzucają uchwyt za domyślnym `sock_drop` / `file_drop`; zwolnienie nie dispatchuje zadań.
- Ortonogonalne fragmenty cech: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` — każdy bramkowany niezależnie, z wprowadzaniem odpowiednich prymitywów na żądanie; cele inne niż Linux nadal się kompilują.

## Bramkowanie funkcjonalności

| Nazwa funkcji | Włącza łącznie | Nowe możliwości |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Domyślna pusta funkcja | Brak | `EpollPlatform`, `EpollDriver`, `EpollWake` |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, stan gotowości gniazda oraz `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | Implementacja `TcpDriver`, wektorowe odbieranie i wysyłanie, zarządzane odbieranie pakietów z adaptacyjnymi klasami rozmiaru bloków |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | Implementacja `UdpDriver`, partycje po 64 pakiety do odbierania i wysyłania, odbieranie i wysyłanie ECN oraz segmentowane wysyłanie |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | Implementacja `UdsDriver`, gniazda ścieżkowe i w abstrakcyjnej przestrzeni nazw |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, współdzielony silnik [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) |
| `ktls`     | `hio_linux_sys/ktls` | Przy jednoczesnym włączeniu `tcp` `EpollSock` implementuje `AsKtlsFd`: `ktls_supported` raportuje wynik rozpoznania, `install_ktls` instaluje klucze odbioru i wysyłania za pośrednictwem `install_ktls_stream` |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, uchwyt sygnału to `LinuxSignal` z hio_linux_sys |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` i `EpollShm` |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` i `proc_kill` |
| `tty`      | `hio_posix/tty` | `TtyDriver` i `EpollRawGuard` |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, nasłuchiwanie katalogów, oczekiwanie na zakończenie procesu, oczekiwanie na surowe deskryptory oraz nasłuchiwanie tabeli montowań `EpollMountWatch` |

Przy jednoczesnym włączeniu `fs` i `tcp`, `EpollDriver` dodatkowo implementuje `SendFileDriver`.

## Układ plików

- `src/lib.rs`: organizacja modułów, bramkowanie funkcji i publiczne eksporty korzenia crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, pętla zdarzeń `epoll`, współdzielony stan gotowości `ReactorInner`, pomocnicze opróżnianie oraz kolejka opóźnień `hio_slab::DeferQueue` (zmiany zainteresowania zapisem, zwalnianie gniazd/dosłuchań).
- `src/wake.rs`: `EpollWake` złożony z `eventfd` i `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, implementacja `ReactorHost`, przekazywanie `NetDriver` / `NetStdDriver` do wspólnego silnika oraz bramkowanie bufora gotowości po stronie czytania (`note_stream_read`).
- `src/tcp.rs`: przekazywanie `TcpDriver` i rozproszone wysyłanie `MSG_NOSIGNAL` w `StreamVecHost`.
- `src/udp.rs`: przekazywanie `UdpDriver` i cofanie pakiet-po-pakiecie w `UdpBatchHost`.
- `src/uds.rs`: przekazywanie `UdsDriver`; ścieżki i przestrzeń nazw abstrakcyjnej kodowane przez wspólny silnik.
- `src/fs.rs`: nieprzezroczysty uchwyt `EpollFile`, wiązanie `FsBlockHost` i przekazywanie `FsDriver`; operacje ogólne zapewnia `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, rozproszony i zbiorczy odczyt/zapis, blokady zakresów, dowiązania i znaczniki czasowe.
- `src/fs_bulk.rs`: przekazanie batchowego skanowania katalogów i zapytań o woluminy z hio_linux_sys do puli dyskowej.
- `src/signal.rs`: `SignalDriver`, połączony z procesową tablicą rejestracji sygnałów z hio_linux_sys.
- `src/watch.rs`: `WatchDriver` i tabela slotów tokenów oparta o `GenSlab`; oczekiwanie na katalogi, zakończenie procesu i surowe deskryptory.
- `src/mount.rs`: nasłuchiwanie tabeli montowań `EpollMountWatch` i tabela slotów oczekiwania oparta o `GenSlab`.
- `src/proc.rs`: `ProcSpawnDriver`, wiązany z implementacją tworzenia procesów z hio_linux_sys.
- `src/shm.rs`: `ShmDriver` i `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, przenoszenie zakresów pliku przez `libc::sendfile`.
- `src/net_ext.rs`: dostrojanie gniazd i eksport uchwytów natywnych w `NetExtDriver`.
- `src/uds_pass.rs`: przekazywanie wielu deskryptorów; `MAX_PASS_FD` i pomocnicze funkcje wysyłki/odbioru pochodzą ze wspólnego silnika.
- `src/tty.rs`: tryb surowy terminala i odczyt/zapis rozmiarów.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` i `epoll.rs` pokrywają bramkowanie gotowości, tablicę gniazd i kolejki opóźnień; testy integracyjne znajdują się w katalogu głównym `tests/`.
- Topologia i zegary są dostarczane przez hio_linux_sys; ten crate nie eksportuje ich ponownie.

## Użycie i interfejs

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Inny wątek może sklonować EpollWake i wywołać wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Podstawowy sterownik i budzenie między wątkami

- `EpollPlatform` implementuje `Platform`: `probe_topo` zwraca `LinuxTopo` z hio_linux_sys, `new_driver` tworzy `Rc<EpollDriver>` powiązanego z bieżącym wątkiem oraz klonowalny między wątkami `EpollWake`. `EpollDriver::new` jest prywatna — konstrukcja zawsze odbywa się przez ten wejście.
- `EpollDriver` implementuje `IoDriver`: `flush_submit` (model gotowości nie ma kolejki wysyłek, zwraca liczbę wysłanych w tej rundzie sygnałów), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (zwraca deskryptor `epoll`) i `local_wake`.
- `EpollDriver::cfg()` zwraca `DriverCfg` z momentu konstrukcji; `register_aux_drain` rejestruje pomocniczy hak wypompowywania przez referencję słabą; po włączeniu `fs`, `fs_pool_started` i `fs_pool` odpowiednio raportują i uruchamiają pulę dyskową bieżącej pętli.
- `EpollWake` implementuje `RemoteWake`, `wake` może być wywoływane w dowolnym wątku. Uchwyt generuje `new_driver`, klon współdzieli ten sam `eventfd`; po zamknięciu pętli wywołanie jest operacją pustą.
- `hio_posix::aux::AuxDrain::drain` zwraca liczbę przetworzonych w tej rundzie wpisów. `submit_wait` wypompowuje zarejestrowane źródła raz przed uśpieniem i raz po powrocie; wpisy wpychane przez wątki główne nie wymagają czekania na timer.

### Topologia i zegary

- `LinuxTopo` z hio_linux_sys implementuje `Topology`, odczytuje dozwolone logiczne CPU i zapewnia `pin_current`, `pin_verify` (przyklejenie do rdzenia).
- `LinuxClock` z hio_linux_sys implementuje `Clock`; `now_ns` odczytuje zegar monotoniczny; `mono_now_ns` zwraca znacznik czasowy w nanosekundach tego samego zegara.
- `platform::IS_NATIVE` wskazuje, czy bieżące kompilacja dotyczy platformy Linux.

### Gniazda i bufor

Wymagana włączona funkcja `net`.

- `UnboundSock` kapsuluje deskryptor jeszcze nie przypisany do żadnej pętli; implementuje `AsRawFd` i `AsFd`, pozwala sprawdzić rodzinę protokołu i typ przez `domain`, `sock_type`, a także przenieść po wartości na docelowy rdzeń.
- `EpollSock` to gniazdo już przysposobione przez pętlę; zapewnia `raw_fd`, `domain`, `sock_type` i `AsRawFd`. Ten typ nie jest przenośny między wątkami; po zamknięciu `raw_fd` zwraca `-1`.
- `EpollBufPool` i `EpollManagedBuf` to odpowiednio aliasy typów `ManagedBufPool` i `ManagedBuf` z [hio_buf](https://docs.rs/hio_buf), współdzielone z innymi backendami.
- `EpollDriver` implementuje `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` i domyślne `sock_drop`; dodatkowo implementuje `NetStdDriver`, zapewniając `sock_from_std_tcp` i `sock_from_std_udp`.
- Nowo utworzone deskryptory są zawsze ustawiane jako nieblokujące z `FD_CLOEXEC`, a `SockCfg` nakłada opcje takie jak ponowne użycie adresów, bufor wysyłki/odbioru i `IPV6_V6ONLY`.

### TCP i wysyłanie pliku

Wymagana włączona funkcja `tcp`.

- `EpollDriver` implementuje `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`.
- `tcp_connect_with` najpierw ukończa zwykłe połączenie, a potem wysyła pierwszy pakiet; asynchroniczne łączenie sygnalizuje gotowość do pisania i używa `SO_ERROR` do rozróżnienia sukcesu od odrzucenia.
- `tcp_recv_managed` akceptuje wyłącznie gotowość czytania dostarczaną przez jądro i wynajmuje bloki z puli według 3-bitowej adaptacyjnej klasy rozmiaru per gniazdo (K1/K2/K4/K16/K64, początkowo K4): gdy odczyt wypełnia pojemność bloku, klasa rośnie; po kolejnych krótkich odczytach spada; `EAGAIN` utrzymuje bieżącą klasę. Ścieżka krytyczna nie wywołuje już `FIONREAD` i nie wymaga `MSG_PEEK` do weryfikacji przestarzałej krawędzi; `FIONREAD` pozostaje jedynie jako publiczny interfejs zapytania o możliwości `NetExtDriver::sock_fionread`.
- Wektorowy odbiór używa `readv`, wektorowa wysyłka używa `sendmsg` z `MSG_NOSIGNAL`; do 16 `iovec` trafia na stos, powyżej przenoszona jest na stertę z limitem `UIO_MAXIOV`. `tcp_send_zc` w `epoll` nie ma ścieżki zero-copy — zachowuje się jak `tcp_send`.
- Przy jednoczesnym włączeniu `fs` i `tcp`, `SendFileDriver::send_file_raw` przenosi zakres pliku przez `sendfile`; przesunięcie poza zakres reprezentowalny przez `i64` wywołuje błąd, długość jest obcinana do pozostałego reprezentowanego zakresu, a żądanie o zerowej długości zwraca natychmiast.
- Po włączeniu `ktls` implementacja `AsKtlsFd` w `EpollSock` raportuje za pomocą `ktls_supported` buforowany wynik `probe_kernel_tls`, a `install_ktls` za pośrednictwem `install_ktls_stream` odrzuca niestrumieniowe uchwyty, po czym instaluje klucze odbioru i wysyłania; gdy cecha jest wyłączona, `AsKtlsFd` pozostaje pustą implementacją, a bit możliwości jest fałszywy.

### Przesyłanie UDP

Wymagana włączona funkcja `udp`.

- `EpollDriver` implementuje `UdpDriver`: synchroniczne ustawienia `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asynchroniczne odbieranie i wysyłanie `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; nieblokująca ścieżka szybka `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Limit jednej partii to 64 datagramów. Partia odbioru i wysyłki jest realizowana w pierwszej kolejności jednym wywołaniem `recvmmsg` / `sendmmsg`; gdy jądro ich nie implementuje, cofa się do pakiet-po-pakiecie `recvmsg` / `sendmsg`.
- `set_gro` ustawia `UDP_GRO`; `gso_max_seg` bada obsługę `UDP_SEGMENT` przez próbne ustawienie i zwraca limit obciążenia wg rodziny adresów (IPv4: 65507, IPv6: 65487); przy niepowodzeniu testu lub resetu zwraca 1. `udp_send_gso` łączy do 64 segmentów w jedno `sendmsg` z `UDP_SEGMENT`.
- Adres docelowy gniazda połączanego jest weryfikowany przez buforowane dane o przeciwniku z przysposobienia i `udp_connect`; wysyłka batchowa nie wywołuje `getpeername` dla każdej partii. Przy niezgodności adresu docelowego odrzucenie następuje zgodnie z `EISCONN`.

### Gniazda domeny Unix

Wymagana włączona funkcja `uds`.

- `EpollDriver` implementuje `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`; obsługiwane są ścieżki w systemie plików oraz abstrakcyjne nazwy z początkowym bajtem NUL.
- Gdy `uds_bind` napotka `EADDRINUSE`, najpierw sprawdza ścieżkę; tylko starą pozycję, która nadal jest plikiem gniazda i odrzuca połączenia, usuwa i ponawia — aktywny nasłuchujący i zwykłe pliki pozostają nietknięte.

### Operacje na plikach

Wymagana włączona funkcja `fs`.

- `EpollFile` zapewnia `raw_fd`, `AsRawFd` i `Debug`. Po zamknięciu `raw_fd` zwraca `-1`.
- `EpollDriver` implementuje `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, domyślne `file_drop`, oraz `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` obsługuje `O_DIRECT` i podpowiedzi wyłączania cache'a; odczyt i zapis pozycyjny używają `pread` i `pwrite`, nie przesuwając współdzielonego kursora pliku; `SyncMode::Data` i `Barrier` w `file_sync` korzystają z `fdatasync`, `Full` z `fsync`.
- `EpollDriver` implementuje `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` i `fs_set_time`.

### Sygnały

Wymagana włączona funkcja `signal`.

- `EpollDriver` implementuje `SignalDriver`, `Cap::signal` wynosi `POSIX_SUPPORTED`; zapewniane są `signal_open`, `signal_next` i `signal_close`. Uchwyt sygnału to `hio_linux_sys::signal::LinuxSignal` — ten sam procesowy rejestr sygnałów i obsługa co w backendzie `io_uring`.
- Stan nasłuchiwania jest buforowany na sterowniku: `signal_open` ustawia prawdę, `signal_close` i zamknięcie pętli odświeżają według faktycznego stanu; runda bez nasłuchiwania nie pożycza stanu sygnałów.

### Kompilacja międzyplatformowa

Na celach innych niż Linux korpus crate jest pusty — typy sterownika, sieci, plików i sygnałów nie istnieją. Dzięki temu wyższe workspace'y mogą ukończyć kompilację i kontrolę międzyplatformową na macOS, Windows itp.
