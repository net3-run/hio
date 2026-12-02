# hio_linux_sys

Warstwa prymityw systemowych Linux dedykowana runtime hio, współdzielona przez backend oparty na ukończeniach `io_uring` i backend oparty na gotowości `epoll`: wykrywanie topologii, monotonny zegar, jądrowy TLS, zbiorcze skanowanie katalogów, odpisywanie procesów, anonimowa pamięć współdzielona, mechanizm sygnałów oraz monitorowanie plików i procesów oparte na `inotify` i `pidfd`.

Dwa backendy Linux różnią się mechanizmem ukończeń, ale leżące pod spodem wywołania systemowe są niemal identyczne. Prymitywy te są scentralizowane w jednym miejscu; backendy zachowują jedynie pętlę zdarzeń i wiązanie kontraktu, a różnice w jądrze wyrażone są przez `cfg` i bramkowanie funkcji.

## Główne cechy

- Topologia odczytywana w jednej operacji: `probe_cpu_li` pobiera wyłącznie maskę afinity zgłoszoną przez jądro oraz atrybuty sysfs; ograniczenia cpuset kontenera i `taskset` działają naturalnie; rdzenie dużej i małej mocy, węzły NUMA i grupy SMT są analizowane łącznie, `LinuxTopo` i `LinuxClock` bezpośrednio implementują `Topology` i `Clock`.
- Przywiązywanie do rdzeni i zegar rozdzielone: `pin_current` ustawia maskę afinity i strategię pamięci, `confine_current` ogranicza wątek do zestawu CPU z zachowaniem elastyczności harmonogramowania, `pin_verify` weryfikuje, czy bieżący wątek jest przypięty wyłącznie do docelowych CPU, `mono_now_ns` odczytuje nanosekundy z `CLOCK_MONOTONIC`.
- Jądrowy TLS odwzorowuje ABI jądra 1:1: `TlsCryptoInfo` i trzy struktury kluczy rekordów są ułożone bajt po bajcie zgodnie z `linux/tls.h`; rozmiar, wyrównanie i przesunięcia weryfikowane są asercjami w czasie kompilacji, bajty klucza są zerowane zapisem volatilenym podczas niszczenia. `probe_kernel_tls` buforuje wynik sondowania raz na proces; po pomyślnym zainstalowaniu klucza dąży się do włączenia `TLS_TX_ZEROCOPY_RO` (5.19+) i `TLS_RX_EXPECT_NO_PAD` (6.0+); odrzucenie przez starsze jądro nie wpływa na instalację.
- Mechanizm sygnałów na poziomie procesu: obsługa `sigaction` jedynie zwiększa bezryglowy licznik generacji i zapisuje do zarejestrowanego deskryptora pobudzenia; `LinuxSignalState` wedle generacji zapamiętuje dostarczenie do bitów oczekujących; instalacja `0 -> 1` i przywracanie `1 -> 0` współdzielą jedno usprawnienie procesu.
- Jednoprzebiegowe skanowanie katalogu: `read_dir_bulk` iteruje `getdents64` na jednym deskrypcie katalogu; każdy wpis uzupełnia metadane przez `statx` na tym samym deskrypcie, starsze jądro wycofuje się do `fstatat`; `volume_info` na podstawie `statfs` i `FS_IOC_GETFLAGS` wyznacza pojemność i składanie wielkich i małych liter.
- Odpisywanie procesu bez wyścigów: przeszukiwanie ścieżki, scalanie środowiska, kodowanie argumentów, weryfikacja dziedziczonych deskryptorów i podłączenie strumieni standardowych wykonuje się przed `fork`; proces potomny używa wyłącznie bezpiecznych asynchronicznie wywołań systemowych dla sygnałów, niepowodzenie `execve` jest przesyłane z powrotem przez potok błędów close-on-exec i odbiera się proces potomny。
- Zapieczętowana anonimowa pamięć współdzielona: `shm_create` alokuje przez `memfd_create` i zapieczętowuje `F_SEAL_SHRINK`, unikając kolizji nazw w `/dev/shm` i relikty po awarii; `shm_from_raw` przed przejęciem własności sprawdza ważność deskryptora.
- Monitorowanie jednym deskryptorem: `LinuxDirWatch` trzyma wyłącznie jeden nieblokujący deskryptor `inotify` i jedno identyfikator obserwacji jądra; nazwy zdarzeń są parsowane jako surowe bajty; `open_pidfd` i `reap_pidfd` czekają na zakończenie procesu potomnego przez `pidfd`, starsze jądro wycofuje się do `waitpid`.

## Bramkowanie funkcji

| Nazwa funkcji | Włączane łącznie | Nowa funkcjonalność                                                                          |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Domyślna pusta funkcja | brak | `LinuxSysError`, moduł `topo` (topologia, przywiązywanie do rdzeni, monotonny zegar) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                 |
| `ktls`    | brak             | Pusta funkcja; stałe `SOL_TLS`, `TCP_ULP`, `TLS_*`, struktury kluczy rekordów i `install_ktls_key` są zawsze kompilowane na Linuxie |
| `proc`    | brak             | `proc_spawn`, `proc_kill`                                                                      |
| `shm`     | brak             | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` oraz przeeksportowane `POSIX_SUPPORTED`                     |
| `watch`   | brak             | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Cele inne niż Linux kompilują jedynie moduł błędów i `LinuxSysError`; pozostałe moduły są w całości wykluczane przez `cfg`; crate nadal buduje się prawidłowo, co ułatwia kontrolę przekrojową całego obszaru roboczego.

## Układ plików

- `src/lib.rs`: organizacja modułów i bramkowanie funkcji.
- `src/error.rs`: `LinuxSysError` i konwersja do `IoError`.
- `src/topo.rs`: maska afinity, analiza sysfs dla rdzeni dużej i małej mocy oraz NUMA, przywiązywanie do rdzeni, `parse_cpu_list`, bieżący CPU, `LinuxTopo`, `LinuxClock` i `mono_now_ns`.
- `src/eventfd.rs`: tworzenie i opróżnianie licznika pobudzenia wspólnego dla dwóch backendów Linux.
- `src/volume.rs`: geometria bloków woluminu i detekcja składania wielkich i małych liter, wspólne dla zbiorczego skanowania katalogów i migawki montowań.
- `src/ktls.rs`: stałe jądrowego TLS, struktury kluczy rekordów, `probe_kernel_tls` i `install_ktls_key` (zawsze kompilowane na Linuxie; funkcja `ktls` pozostaje pusta, by utrzymać ortogonalność grafu zależności).
- `src/signal.rs`: obsługa `sigaction`, sloty deskryptora pobudzenia, rejestr na poziomie procesu i uchwyty sygnałów (funkcja `signal`).
- `src/fs_bulk.rs`: zbiorcze skanowanie `getdents64` i metadane `statx` (funkcja `fs`).
- `src/proc.rs`: odpisywanie `fork`/`execve` bez wyścigów, biała lista deskryptorów i dostarczanie sygnałów (funkcja `proc`).
- `src/shm.rs`: alokacja, importowanie i mapowanie zapieczętowanej pamięci współdzielonej `memfd` (funkcja `shm`).
- `src/watch.rs`: monitorowanie katalogów przez `inotify`, oczekiwanie na zakończenie procesu przez `pidfd` oraz maska odpytywania surowych deskryptorów (cecha `watch`); `drive_dir_watch`, `wait_proc_exit` i `wait_raw_fd` skupiają jedyne pozostałe różnice w przepływie oczekiwania między dwoma backendami linuksowymi.
- `src/mount.rs`: migawka `/proc/self/mountinfo`, różnicowanie posortowane i monitorowanie montowań (funkcja `watch`).

## Zastosowanie i interfejs

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Zwraca wyłącznie rdzenie logiczne dozwolone przez maskę afinity jądra; ograniczenia cpuset kontenera i taskset działają naturalnie.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Przywiązuje bieżący wątek i wykonuje weryfikację przez odczyt.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotonny zegar nanosekundowy; punkt odniesienia dowolny, porównywalny wyłącznie z odczytami tego samego zegara.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologia i zegar

`probe_cpu_li` zwraca dozwolone rdzenie logiczne; `LinuxTopo` i `LinuxClock` odpowiednio implementują `Topology` i `Clock`. `pin_current` przywiązuje wątek, `confine_current` ogranicza wątek do zestawu rdzeni z zachowaniem elastyczności harmonogramowania, `pin_verify` wykonuje weryfikację przez odczyt.

### Jądrowy TLS

`TlsCryptoInfo` i klucze rekordów nadawczych/odbiorczych są ułożone według `linux/tls.h`; `probe_kernel_tls` buforuje wynik sondowania na raz; `install_ktls_key` instaluje klucz na gnieździe.

### Monitorowanie katalogów i procesów

`LinuxDirWatch::open` tworzy obserwację `inotify`; `drain_event_li` parsuje zdarzenia jako surowe bajty; `open_pidfd` i `reap_pidfd` czekają na zakończenie procesu potomnego; starsze jądro wycofuje się do `waitpid`.

### Pamięć współdzielona

`shm_create` alokuje przez `memfd_create` i zapieczętowuje `F_SEAL_SHRINK`; `shm_from_raw` przed przejęciem deskryptora sprawdza jego ważność.
