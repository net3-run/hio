# hio_bare

Back-endy bare-metal i unikernel hio. Zastępuje wywołania systemów operacyjnych strukturą `BarePlatHook` dostarczaną przez kod poziomu płyty: zegar monotoniczny, krótkie oczekiwanie `sevl`/`wfe`, długie uśpienie `wfi` oraz przerwanie międzyrdzeniowe, a także dwa pierścienie ukończeń dla urządzeń blokowych i kart sieciowych. Możliwości domenowe, takie jak wyliczanie woluminów, monitorowanie montowań, pamięć współdzielona, izolacja zadań, konsola i sygnały, są podłączane przez modułowe haczyki domenowe, bez konieczności wciskania wszystkich urządzeń w ten sam interfejs.

Sterownik zależy wyłącznie od `core` i `alloc` i może być kompilowany bezpośrednio dla `target_os = "none"`. Zgłoszenia pozostają w gestii wątku pętli: w czasie wykonania deskryptory są pobierane z kolejki zgłoszeń i programowane do urządzenia, a po ukończeniu urządzenia do pierścienia ukończeń haka trafia `BareDoneItem`. Hak wykonuje wyłącznie operacje po stronie przerwania, bez alokacji i bez blokad blokujących. Haki domenowe wykonują się synchronicznie na rdzeniu właścicielskim, mogą krótko trzymać blokadę na poziomie płyty, ale nie mogą blokować ani zasypiać.

## Kluczowe cechy

- Dwa pierścienie zgłoszeń i dwa pierścienie ukończeń: żądania urządzeń blokowych i sieciowych są kolejkowane osobno, kod płyty pobiera deskryptory według kolejki, a po stronie przerwania ukończenia są zapisywane według klucza slotu.
- DYNAMICZNE ROZSZCZANIANIE TABELI SLOTÓW: przy starcie sterownika nie rezerwuje się slotów; pojemność rośnie w stronach przy pierwszym zapisie, aż do limitu `sq_cap`, a adresy slotów pozostają stabilne przez cały cykl życia deskryptora.
- Zapobieganie ponownemu użyciu dzięki numerom generacji: przy zwolnieniu slotu inkrementuje się numer generacji; spóźnione ukończenie po anulowaniu zadania jest klasyfikowane jako przestarzałe ze względu na niezgodność numeru generacji i nie trafi do ponownie użytego slotu.
- Bezwstratne obudzenie: kod obudzenia i licznik ukończeń zamieszczone w jednym `AtomicU64`; pojedynczy CAS przejmuje powiadomienie i zawansowuje generację; weryfikacja przed uśpieniem w tym samym obszarze krytycznym, krótkie oczekiwanie przez `sevl`/`wfe`, długie przez `wfi` i przerwę międzyrdzeniową.
- Ortogonalne cechy: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` są niezależne; domyślnie wszystkie są wyłączane, a można je dowolnie łączyć i kompilować pod `aarch64-unknown-none` oraz `x86_64-unknown-none`.
- Modułowe hooki domenowe: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` są montowane za pomocą `BareDriver::set_*_hook`; w przypadku braku hooka odpowiednia zdolność zwraca `Unsupported`, a `cap()` również wyłącza tę zdolność.
- Weryfikacja własności uchwytów: uchwyty nasłuchiwania montowań i sygnałów zawierają identyfikator właściciela; przekazanie ich do innego sterownika zwraca `InvalidInput`, co zapobiega przypadkowej obsłudze niepowiązanych slotów.
- Brak zależności od biblioteki standardowej: błędy wewnętrzne sterowników implementują ręcznie napisany `Display` i są konwertowane do `hio_trait::IoError`, zachowując oryginalne kody statusu urządzenia; haczyki domenowe zwracają bezpośrednio `IoResult`, a interfejsy publiczne nie ujawniają wewnętrznych wyliczeń błędów.

## Gateowanie funkcji

| Nazwa funkcji   | Włączane łącznie     | Nowe możliwości                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Puste domyślnie   | Brak           | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`, `BareFile`, `FsBulkDirDriver` oraz `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm`    | Brak           | `ShmDriver`, `BareShmRegion`, `BareShmHook` oraz stałe wyrównania                    |
| `proc`   | Brak           | `ProcSpawnDriver`, `BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`, `BareRawGuard`, `BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`, `BareSignal`, `BareSignalHook`                            |

`hio_slab` jest wprowadzane tylko w plasterach wymagających odzyskiwalnej tablicy slotów; `shm` i `proc` są w pełni obsługiwane przez hooki dziedzinowe i nie pociągają tego uzależnienia.

## Układ plików

| Plik                     | Zawartość                                                            |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Eksport modułów i interfejs publiczny.                              |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` i przenośny `BareNullHook`.          |
| `src/driver/`            | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, kolejka deskryptorów oraz rosnąca na żądanie tablica slotów. |
| `src/future.rs`          | Operacyjne zadania oczekujące na ukończenie: stan, wynik stałej długości, bufor odczytu i bufor zapisu. |
| `src/error.rs`           | Klasyfikacja błędów wewnętrznych i dekodowanie stanu ukończeń.      |
| `src/event_queue.rs`     | Współdzielona kolejka zdarzeń dla montowań, katalogów i konsoli.    |
| `src/op.rs`              | Kody operacji deskryptora, bity opcji i bity flag ukończeń.         |
| `src/fs.rs`              | Implementacja `FsDriver` i `BareFile`.                              |
| `src/fs_bulk.rs`         | Implementacja `FsBulkDirDriver`: katalogi partiami i informacje o woluminie. |
| `src/net.rs`             | Implementacja `NetDriver`, `BareSock`, `BareUnboundSock` i `BareBufPool`. |
| `src/watch.rs`           | Implementacja `WatchDriver`, `BareDirWatch` i kolejka zdarzeń katalogu. |
| `src/mount.rs`           | Implementacja `MountWatchDriver`, `BareMountWatch` i kolejka zdarzeń hot-swap. |
| `src/shm.rs`             | Implementacja `ShmDriver` i `BareShmRegion`.                        |
| `src/proc.rs`            | Implementacja `ProcSpawnDriver` i zapytanie o stan wyjścia.         |
| `src/tty.rs`             | Implementacja `TtyDriver`, `BareRawGuard` i kolejka zdarzeń konsoli. |
| `src/signal.rs`          | Implementacja `SignalDriver`, `BareSignal` i dostarczanie przez bitmapę przerw. |
| `tests/bare_sim.rs`      | Deterministyczna symulacja: wstrzykiwanie ukończeń, przerwania międzyrdzeniowe, wygasanie czasu i anulowanie. |
| `tests/bare_ext_sim.rs`  | Symulacja haków domenowych: wyliczanie woluminów, montowanie, strony współdzielone, zadania, konsola i sygnały. |

## Użycie i interfejs

Kod płyty najpierw implementuje hook, a następnie przekazuje sterownik wątkowi pętli:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Szkielet haka płyty: każda metoda odczytuje lub steruje odpowiednim sprzętem.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // odczyt timera płyty
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // wywołanie sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // ponowna weryfikacja numeru generacji wybudzenia, następnie wfi lub hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // wywołanie przerwania międzyrdzeniowego
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // przeniesienie oczekujących ukończeń blokowych do out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // przeniesienie oczekujących ukończeń sieciowych do out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Wątek pętli najpierw wypłukuje zbuforowane deskryptory, programuje nimi urządzenie, a następnie czeka na ukończenie lub wybudzenie z innego rdzenia.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programowanie urządzenia blokowego przez item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` akceptuje `Arc<dyn BarePlatHook>`; kod płyty może zachować uchwyt do tego samego haka do wstrzykiwania przerwania, podczas gdy wątek pętli nadal posiada `Rc<BareDriver>`.

### Sterownik

- `new` / `new_on`: tworzy sterownik i uchwyt wybudzenia według `DriverCfg`; logiczny identyfikator procesora domyślnie równy zero.
- `with_shared_hook`: tworzy sterownik z współdzielonym hakiem, ułatwiając zachowanie wejścia przerwania po stronie płyty.
- `now_ns`: odczytuje monotoniczny zegar płyty, spełniając jednocześnie `Clock`.
- `flush_submit`: przenosi zbuforowane deskryptory do dostępnej kolejki zgłoszeń; gdy `submit_all` jest fałszem, przenosi co najwyżej 32 na raz.
- `drain_blk_submit_li` / `drain_net_submit_li`: pobiera deskryptory według kategorii urządzenia, zwraca liczbę zapisywanych wpisów.
- `submit_wait`: najpierw zgłasza, a następnie opróżnia oba pierścienie ukończeń; przy braku ukończeń wchodzi w krótkie oczekiwanie lub `wfi` zgodnie z wygaśnięciem czasu; wybudzenie przez przerwanie międzyrdzeniowe zwraca zero.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: liczniki slotów w transicie, przestarzałych ukończeń, sierot zwalnianych przez ukończenie po anulowaniu, buforowanych deskryptorów oraz deskryptorów oczekujących na odebranie.
- `local_wake`: zwraca `BareWake` wskazujący na bieżącą pętlę.
- `BareQueue` rozróżnia kolejkę wysyłki dla dysków i sieci; `slot_leak_cnt` zgłasza sloty niezwrócone przy dekonstrukcji sterownika, do weryfikacji wycieków w testach płytowych.

### Platforma i topologia

- `BarePlatform<H>` implementuje `Platform`: `probe_topo` zwraca jednordzeniowe `BareTopo`, `new_driver` tworzy hook za pomocą `H::default()`; płyty wymagające parametrów w czasie wykonania używają bezpośrednio `BareDriver::new_on`.
- `BareTopo::new` (oraz `Default`) buduje jednordzeniową izogeniczną topologię wydajności; `with_cpu_li` akceptuje tabelę procesorów dostarczaną z płytą; `pin_current` rejestruje bieżący rdzeń, `pin_verify` weryfikuje rejestr.
- `BareWake` implementuje `RemoteWake`: `wake` inkrementuje numer generacji wybudzenia i wywołuje przerwanie międzyrdzeniowe; `wake_from_core` używa `sev`, gdy źródłowy rdzeń jest rdzeniem właścicielskim.

### System plików

Po włączeniu `fs` implementuje się `FsDriver`; typ uchwytu to `BareFile`, a `Cap::direct_io` ma wartość prawda.

- Otwieranie, odczyt, zapis, synchronizacja, zmiana długości, przydzielenie z góry, sugerowanie dostępu i zamykanie korzystają z kolejki zgłoszeń blokowych; bufory i ścieżki są trzymane przez zadanie do ukończenia.
- `file_stat` i `fs_stat` kopiują `FileStat` zwrócony przez urządzenie z buforu wyniku slotu; bufor wyniku ma stałą wielkość 128 bajtów.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` i `fs_sync_dir` zwracają wyłącznie status.
- `fs_read_dir` zwraca `Unsupported`: wpisy katalogowe mają nazwy plików o zmiennej długości, których nie da się wyrazić ABI deskryptora stałej długości; płyta musi zdefiniować własny format wpisów.

### Sieć

Po włączeniu `net` implementuje się `NetDriver`.

- `sock_open` przydziela numer gniazda i wysyła deskryptor sterujący do kolejki zgłoszeń sieciowych; bity opcji opisane są w module `op`; `sock_adopt` konwertuje nieprzypisany uchwyt w `BareSock` należący do pętli.
- `buf_pool_new` zwraca `BareBufPool`, rejestrując liczbę fragmentów i liczbę bajtów na fragment; odmawia, gdy liczba fragmentów lub bajtów na fragment wynosi zero. `ManagedBuf` to `Vec<u8>`.
- `sock_close` korzysta z pierścienia ukończeń sieciowych; po ukończeniu zwraca uchwyt.

### Nasłuchiwanie

Po włączeniu `watch` implementuje się `WatchDriver`.

- `dir_watch_open` zapisuje ścieżkę i bity filtrowania, odrzucając pusty filtr; gdy płyta wykryje zmianę katalogu w wątku pętli, wywołuje `inject_dir_event`; sterownik zatrzaskuje zdarzenie i wybudza odpowiadające zadanie.
- Dekonstrukcja uchwytu nasłuchiwania czyści jego zdarzenia i czekających; nawet bez jawnego `dir_watch_close` nic nie pozostaje.
- `dir_watch_next` pobiera wszystkie zdarzenia tego nasłuchiwania w jednej operacji; przy anulowaniu zadania czyści wyłącznie czekających, nie pozostawia zdarzeń.
- `dir_watch_close` jest idempotentna; zdarzenia po zamknięciu są odrzucane, a kolejne oczekiwania zwracają `Closed`.
- `proc_wait_exit` i `raw_fd_wait` korzystają z pierścienia ukończeń sieciowych, dekodując odpowiednio stan wyjścia i znacznik gotowości; uchwyt nasłuchu surowego deskryptora to `BareRawHandle`. Jeśli jednocześnie jest włączone `proc` i podłączony hook, `proc_wait_exit` najpierw pyta `BareProcHook::wait_exit`, a gdy hook zwróci `Unsupported`, cofa się do pierścienia ukończeń.

### Haki domenowe

Hooki dziedzinowe są przechowywane w sterowniku w postaci `&'static dyn` i dołączane przez `set_*_hook`. Niedołączone hooki powodują, że odpowiadające wywołania zwracają `Unsupported`, a `IoDriver::cap()` wyłączy odpowiedni bit; stałe `CAP` nadal odzwierciedlają funkcje w czasie kompilacji. `BareNullHook` to implementacja no-op dla hooków platformy, służąca do testów i startu płytowego bez podłączonego sprzętu.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` i `volume_info` obsługują `FsBulkDirDriver`; `mount_list` dostarcza początkowy snapshot dla nasłuchiwania montowań. Wpisy katalogowe są generowane bezpośrednio przez tylko-do-odczytu warstwę woluminów płyty, bez użycia deskryptorów bloków.
- `MountWatchDriver` (`watch`): przy pierwszym otwarciu `mount_watch_open` zasiewa snapshot za pomocą hooka; płyta zgłasza hot-swap przez `inject_mount_event`, a sterownik aktualizuje snapshot i wybudza czekające zadania. Gdy bufor pojedynczego nasłuchiwania przekroczy 8 wpisów, są one złożone do jednego `Overflow`; wywołujący powinien ponownie odczytać `mount_list`. Uchwyty zawierają identyfikator właściciela; przekazanie do innego sterownika zwraca `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` zwraca bazę mapowania bezpośredniego i uchwyt fizyczny z zarezerwowanego puli stron fizycznych; sterownik weryfikuje wyrównanie i długość, `BareShmRegion` przy dekonstrukcji zwraca pulę przez `shm_free`. Domyślne wyrównanie 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` obsługuje do 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` przez `shm_adopt` przejmuje przełożony region, domyślnie zwracając `Unsupported`.
- `BareProcHook` (`proc`): `spawn` zwraca pid i uchwyty potoków standardowych, `signal` dostarcza `ProcSignal`, `wait_exit` raportuje `ProcExitStatus`; `proc_wait_status` udostępnia zapytanie o stan wyjścia.
- `BareConsoleHook` (`tty`): `info` zwraca `TtyInfo`, `set_raw` zwraca stan surowy sprzed przełączenia; `BareRawGuard` przy dekonstrukcji precyzyjnie przywraca ten stan, jest bezpiecznie zagnieżdżalny. Płata używa `inject_tty_event` do zgłaszania naciśnięć klawiszy, klawisza przerwania lub zmiany rozmiaru okna; `tty_next_event` budzi oczekujące zadania; limit wydarzeń na pojedynczy cykl to `BARE_TTY_EVENT_MAX`, typy wydarzeń to `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): obsługa przerwania jedynie ustawia bity atomowej bitmapy, `take_pending` opróżnia ją na rdzeniu pętli; sterownik zatrzaskuje każdy sygnał na nasłuchiwanie, które go zażądało, i wybudza zadanie – powtarzające się sygnały są łączone. `inject_signal`/`inject_signal_set` umożliwiają bezpośrednie dostarczenie przez wątek pętli. Uchwyty nasłuchiwania również weryfikują właściciela; obce uchwyty zwracają `InvalidInput`.

## ABI deskryptora

`BareSubmitItem` to deskryptor `#[repr(C)]` z 12 polami (w tym jawne pole wypełnienia `_pad`); `slot_key` równe zero oznacza wyłącznie operację sterującą, bez zbierania ukończenia. Moduł `op` definiuje stabilne kody operacji:

- Operacje plikowe 1–16, operacje sieciowe 32 i 33, operacje nasłuchiwania 48 i 49.
- `flag` niesie opcje otwarcia, poziom synchronizacji, sugestię dostępu lub kierunek gotowości; `handle` to uchwyt pliku, gniazda, nasłuchiwania lub procesu; `off` oraz `arg0`, `arg1` niosą przesunięcie i dodatkowe wartości skalarne; `addr` i `len` opisują wejście, `out_addr` i `out_len` opisują wyjście stałej długości.

`BareDoneItem` to rekord `#[repr(C)]` o rozmiarze 16 bajtów: `slot_key` odwołuje się do slotu, `res` to liczba bajtów, uchwyt lub ujemny status, `flag` to flaga gotowości lub wyjścia. Ujemny status jest mapowany na `IoError`, z zachowaniem oryginalnego kodu.

