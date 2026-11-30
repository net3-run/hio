[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Backend macOS dla runtime'u hio, implementowany bezpośrednio na interfejsie `kevent64` z `kqueue`, dostarcza jednordzeniowej pętli wykonania zarządzanie topologią i jakością usługi, wybudzanie międzywątkowe, bufor gotowości gniazd, TCP, UDP, gniazda domeny Unix oraz pulę plików uruchamianą na żądanie.

macOS nie posiada `eventfd` ani nie umożliwia asynchronicznego wysyłania do gniazd. `hio_mac` prowadzi pętlę na jednym deskryptorze `kqueue`; wysyłanie, zbieranie i wybudzanie konwergują do jednej ścieżki; pliki zwykłe nie mogą być sterowane przez `kqueue` — obsługę przejmują wątki puli plików uruchamiane na żądanie.

## Główne cechy

- Pętla zdarzeń z jednym deskryptorem: submit, harvest i wake współdzielą jeden `kqueue`; zmiany są partycjonowane po 128 rekordów i przekazywane do jądra z odczytem potwierdzenia `EV_ERROR`; limit partii zdarzeń również wynosi 128.
- Gotowość oparta na krawędzi: przy pierwszym przejęciu buforowo rejestruje `EVFILT_READ` i `EVFILT_WRITE` (`EV_CLEAR`), a rejestrację wysyła hurtowo w kolejnym `submit_wait`; w stanie ustalonym nie wysyła już zmian; każde gniazdo jest bezpośrednio połączone z jednordzeniowym buforem `Rc<SockReady>`, ścieżka gorąca jest bezblokowa.
- Przebudzenie między wątkami: `MacWake` trzyma wspólną flagę czujności i zarejestrowane `EVFILT_USER`; gdy docelowa pętla działa, modyfikowana jest wyłącznie flaga; `NOTE_TRIGGER` wchodzi do jądra dopiero gdy cel jest uśpiony lub wkrótce się uśpi.
- Umieszczanie QoS: `MacTopo` rozstrzyga rdzenie wydajnościowe i efektywne z `hw.perflevel*`; przy umieszczaniu ustawia klasę QoS `pthread` i dołącza wskazówkę affinitetu cache Mach.
- Opcjonalna pula dyskowa: `FsPool` uruchamia się przy pierwszej operacji na pliku; wątek roboczy rezyduje na rdzeniu wydajnościowym z klasą `QOS_CLASS_USER_INITIATED`, eliminując opóźnienia wybudzania między klastrami przy synchronicznych szczytach; rdzeń i wątek roboczy komunikują się przez dwa wyrównane do 128 B pierścienie jednoproducentowo-jednokonsumentowe, sloty pierścienia ograniczone do jednej linii bufora (`FsOp` ≤ 48 B, `SubJob` i `DoneJob` ≤ 64 B), zwolnione `OpenPath` i `IovSet` wracają do puli na ponowne użycie.
- Synchroniczne niszczenie: `Drop` dla `MacFile` i `MacSock` bezpośrednio przez domyślne `file_drop` / `sock_drop` uwalnia deskryptory i rejestracje gotowości w wątku wywołującym, bez alokacji zadań i bez zależności od działającej pętli.
- Ortogonalne wycinki funkcji: `net`, `tcp`, `udp`, `uds`, `fs` są bramkowane niezależnie; odpowiadające prymitywy są importowane na żądanie.

## Bramkowanie funkcji

| Nazwa funkcji | Włączane łącznie | Nowe funkcjonalności                                                                                |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Pusta funkcja domyślna | Brak | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net` | Brak | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabela gotowości gniazd                     |
| `tcp` | `net` | Implementacja `TcpDriver`, nawiązywanie połączeń przez `connectx`, transmisja wektorowa, zarządzane odbieranie pakietów zgodnie z `kevent64_s::data` |
| `udp` | `net` | Implementacja `UdpDriver`, wsadowa transmisja 64 pakietów, transmisja ECN, walidacja adresu docelowego gniazda połączonego |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (atomarne przekazywanie wielu uchwytów przez `SCM_RIGHTS`)        |
| `fs` | Brak | `MacFile`, `FsOp`, `FsPool`, kompletny zestaw plików asynchronicznych oraz `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | Brak | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/rurka) oraz `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | Brak | `ShmDriver` oraz `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc` | Brak | `ProcSpawnDriver` (dziedziczenie listy białej `posix_spawnp`, `Suspend`/`Resume`/`Kill`)              |
| `tty` | Brak | `TtyDriver` oraz `MacRawGuard`                                                                         |
| `signal` | Brak | `SignalDriver` oraz `MacSignal` (`EVFILT_SIGNAL`)                                                      |

Gdy jednocześnie włączone są `fs` i `tcp`, `MacDriver` dodatkowo implementuje `SendFileDriver`, przenosząc zakresy pliku do gniazda przez `sendfile` w Darwin.

## Układ plików

- `src/lib.rs`: organizacja modułów, bramkowanie funkcji i publiczne eksporty z korzenia crate.
- `src/error.rs`: `MacError` i konwersja do `io::Error`.
- `src/topo.rs`: `MacTopo` – analiza topologii i umieszczanie QoS, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: wspólna flaga czujności i implementacja `MacWake` budzącego przez `EVFILT_USER`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` i pętla zdarzeń `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, kodowanie adresów gniazd i oczekwanie na gotowość.
- `src/tcp.rs`: `TcpDriver`, nawiązywanie połączenia przez `connectx`, wektorowe nadawanie/odbieranie, zarządzane odbieranie pakietów i `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, partycjonowanie `recvmsg_x`/`sendmsg_x` i stopniowy fallback pakiet po pakiecie.
- `src/uds.rs`: `UdsDriver`, kodowanie adresów domeny Unix i odzyskiwanie przeterminowanych ścieżek.
- `src/fs_pool.rs`: `FsPool`, pierścienie SPSC, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` i `SendFileDriver`.
- `examples/wake_cancel.rs`: demo przebudzenia między wątkami, opróżniania pomocniczego, tymczasowego submitu i odzyskiwania elementów w bezczynności.

## Użycie i interfejsy

Poniższy kompletny, uruchamialny przykład odpowiada `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Podstawowy sterownik i przebudzenie między wątkami

- `MacPlatform` implementuje `Platform`; `probe_topo` zwraca `MacTopo`; `new_driver` tworzy `Rc<MacDriver>` przypięty do bieżącego wątku oraz `MacWake`, które można przekazywać między wątkami. `MacDriver::new` jest równoważnie dostępny.
- `MacDriver` implementuje `IoDriver`, oferując `flush_submit`, `submit_wait`, `reclaim_idle` i `local_wake`. `submit_wait(None)` czeka do ukończenia, przebudzenia lub sygnału; `Some(d)` ogranicza czas oczekiwania; przekroczenie `i32::MAX` sekund jest obcinane.
- `MacDriver` ma dodatkowo `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` i `register_aux_drain`. Po włączeniu `net` dostępne są `ready_live_cnt` i `ready_seg_cnt`; po włączeniu `fs` – `fs_pool_started` i `fs_pool`.
- `AuxDrain::drain` zwraca liczbę przetworzonych w bieżącej rundzie pozycji. `submit_wait` opróżnia zarejestrowane źródła przed uśpieniem i po powrocie, więc pozycje wsuwane przez wątek główny nie wymagają oczekiwania na timer; pozycje z innych wątków docierają razem z przebudzeniem.
- `MacWake` implementuje `RemoteWake`; `wake` można wywołać z dowolnego wątku. Po zamknięciu uchwodu wywołanie staje się no-op; gdy docelowa pętla działa, ustawiana jest tylko wspólna flaga; `EVFILT_USER` jest wyzwalane jedynie gdy cel jest bezczynny.

### Wykrywanie topologii i zegary

- `MacTopo` implementuje `Topology`, czytając `hw.nperflevels` oraz `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`; poziom zero oznaczany jest jako rdzenie wydajnościowe, pozostałe jako efektywne; przy braku tego drzewa stosuje fallback do `hw.logicalcpu`, `hw.ncpu` i `hw.physicalcpu`.
- `pin_current` ustawia `QOS_CLASS_USER_INTERACTIVE` lub `QOS_CLASS_UTILITY` w zależności od typu rdzenia i zapisuje etykietę affinitetu cache przez `thread_affinity_policy`; `pin_verify` odczytuje strategię affinitetu, a gdy jądro nie wspiera zapytania, stosuje podpowiedź QoS bieżącego wątku.
- `MacClock` implementuje `Clock`; `now_ns` i `mono_now_ns` czytają `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Ten zegar jest dostarczony przez commpage; próbkowanie nie przechodzi przez wywołanie systemowe i pozostaje monotoniczne przez cały czas życia procesu.
- Moduł `platform` istnieje wyłącznie w buildzie macOS; `IS_NATIVE` jest zawsze prawdziwy.

### Ogólne gniazda i bufory

Wymaga włączenia funkcji `net`.

- `UnboundSock` inkapsuluje deskryptory nieprzypisane jeszcze do żadnej pętli; implementuje `AsRawFd` i `AsFd`; rodzinę protokołu i typ można odczytać przez `domain` i `sock_type`; obiekt można przenosić między rdzeniami po wartości.
- `MacSock` to gniazdo już zaadoptowane przez pętlę; oferuje `raw_fd`, `domain`, `sock_type` i `AsRawFd`. Ten typ nie jest współdzielony między wątkami; przy destrukcji zwalnia slot gotowości.
- `MacBufPool` oferuje `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` i `mapped_byte_cnt`; `MacManagedBuf` oferuje `len`, `cap`, `is_empty`, `class`, `as_slice` i implementuje `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` oraz `SetLen`.
- `MacDriver` implementuje `NetDriver`, dostarczając `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` oraz domyślne `sock_drop`. Nowo tworzone deskryptory są zawsze ustawiane jako nieblokujące z `FD_CLOEXEC` i `SO_NOSIGPIPE`, a zgodnie z `SockCfg` stosowane są ponowne użycie adresów, `TCP_NODELAY`, buforowanie nadawczo-odbiorcze oraz `IPV6_V6ONLY`.
- Kodowanie adresu zapisuje `sin_len` lub `sin6_len`; przy dekodowaniu najpierw weryfikuje się, czy długość pokrywa rodzinę adresu i odpowiedni wariant, a następnie odczytuje pola.

### Transmisja TCP i wysyłanie plików

- Po włączeniu funkcji `tcp`, `MacDriver` implementuje `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`.
- `tcp_connect_with` woli wywołać `connectx` i wysłać pierwszy pakiet razem z SYN; gdy jądro odrzuci to wywołanie, stosuje zwykłe `connect` z kolejnym wysłaniem. Po asynchronicznym zakończeniu nawiązywania połączenia `SO_ERROR` rozróżnia sukces i odrzucenie.
- Wektorowe nadawanie/odbieranie używa `readv` i `writev`; do 16 `iovec` mieści się na stosie, powyżej tego limitu przenoszone są na stertę i ograniczone przez `IOV_MAX`. `tcp_send_zc` w Darwin nie ma ścieżki zero-copy i działa identycznie jak `tcp_send`.
- `tcp_recv_managed` odczytuje podpowiedź o liczbie bajtów ze zdarzenia gotowości; w razie potrzeby weryfikuje przez `FIONREAD` i jednokrotne `MSG_PEEK`, a następnie pożycza blok poola o minimalnym wymaganym rozmiarze; gdy podpowiedź jest mylna, zwraca blok poola i ponownie uśpia pętlę.
- Gdy jednocześnie włączone są `fs` i `tcp`, `MacDriver::send_file_fd` i `SendFileDriver::send_file_raw` przenoszą zakresy pliku przez `sendfile`. Jądro przy `EAGAIN` lub przerwaniu sygnałem również zwraca liczbę przesuniętych bajtów, na podstawie której pętla aktualizuje przesunięcie; żądanie zerowej długości zwraca natychmiast przed wywołaniem.

### Partycjonowanie UDP i ECN

Wymaga włączenia funkcji `udp`.

- `MacDriver` implementuje `UdpDriver`, obejmując synchroniczną konfigurację (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchroniczne pojedyncze i partycjonowane nadawanie/odbieranie (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) oraz nieblokujące ścieżki szybkie (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Limit partii wynosi 64 datagramów. `recvmsg_x` i `sendmsg_x` są resolvane przez `dlsym(RTLD_DEFAULT, ...)` przy pierwszym użyciu i cache'owane per proces; brak symbolu lub zwrócenie `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` powoduje stopniowy fallback do `recvmsg` i `sendmsg`. W buildzie debug ustawienie `HIO_MAC_UDP_NO_MSG_X` wymusza ścieżkę fallback.
- `MsghdrX` jest zadeklarowany zgodnie ze `struct msghdr_x` w XNU; asercje w czasie kompilacji przypinają przesunięcia każdego pola publicznego `msghdr` oraz całkowity rozmiar i wypoziomowanie do tej struktury.
- Strona odbierająca czyta klasę przepływu per pakiet przez `IP_RECVTOS` lub `IPV6_RECVTCLASS`, biorąc dwa najmniejsze bity jako punkty ECN; `set_tos_ecn` zapisuje odpowiednio do `IP_TOS` i `IPV6_TCLASS`.
- Partycjonowane nadawanie połączonych gniazd najpierw odczytuje parę przez `getpeername` i porównuje pakiet po pakiecie; przy niepasowaniu zgłasza `EISCONN`, aby zapobiec cichej ignoracji adresu docelowego przez `sendmsg_x` na szybkiej ścieżce połączenia.
- `set_gro` akceptuje żądanie, ale nie wykonuje agregacji; `gso_max_seg` zwraca 1; `udp_send_gso` przekazuje każdy segment jako osobny datagram do wywołania partycyjnego.

### Gniazda domeny Unix

Wymaga włączenia funkcji `uds`.

- `MacDriver` implementuje `UdsDriver`, oferując `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`.
- Ścieżka musi być niepustą ścieżką systemu plików: abstrakcyjne nazwy z pierwszym bajtem NUL są odrzucane, wewnętrzny NUL oraz przypadki, gdy ścieżka z końcowym NUL nie mieści się w długości `sun_path`, również zwracają błąd; przy kodowaniu zapisuje się `sun_len`, a długość pokrywa rodzinę adresu, ścieżkę i końcowy NUL.
- Gdy `uds_bind` natrafi na `EADDRINUSE`, najpierw łączy się z tą ścieżką datagramem-rozpoznanym: tylko przestarzałe wpisy, które nadal są plikami gniazd i zwracają `ECONNREFUSED`, są usuwane i ponawiane; aktywny nasłuchiwaniec, zwykłe pliki, katalogi i linki symboliczne pozostają nietknięte.

### Operacje plikowe i pool dyskowy

Wymaga włączenia funkcji `fs`.

- `MacFile` oferuje `raw_fd`, `AsRawFd` i `Debug`. Deskryptory są przechowywane jako `Rc<OwnedFd>`; operacje w toku trzymają własne klony; po anulowaniu future i odrzuceniu uchwodu zamyka go ostatni posiadacz.
- `FsPool` jest uruchamiany na żądanie przez `MacDriver::fs_pool`. `submit` zwraca `FsFuture`; `submit_batch` zwraca `Vec<FsFuture<R>>` w kolejności wejściowej, a wyniki to zawsze `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` i `worker_qos` służą do monitoringu.
- `FsOp` oferuje `nop`, `callback` oraz niebezpieczne konstruktory `read_at` i `write_at`, wymagające od wywołującego zagwarantowania żywotności deskryptora i bufora. Gdy future zostanie wczesne odrzucone, flaga anulowania w pierścieniu omija operację; porzucone obciążenie zostaje w slotie i zwalniane jest przez wątek główny podczas opróżniania zdarzeń zakończenia.
- Między wątkiem głównym a roboczymi znajdują się dwa pierścienie SPSC o 256 slotach; każdy z dwóch indeksów zajmuje wiersz cache o 128 bajtów. Przed zaśnięciem wątek roboczy i przed zabudzeniem się wątek główny wykonują barierę `SeqCst`, aby uniknąć utraty przebudzenia przez ponowne sekwencjonowanie zapisów i odczytów na ARM64. Wątek roboczy łapie panikę operacji i publikuje ukończenie z błędem, zapobiegając trwałej utracie slotu pierścienia.
- `MacDriver` implementuje `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, domyślne `file_drop`, oraz `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin nie ma `O_DIRECT`; `direct_supported` zwraca true – przy otwarciu `F_NOCACHE` wyłącza unifikowany cache dla tego deskryptora, a odrzucenie tej podpowiedzi powoduje porażenie otwarcia; `no_cache` tylko stara się wyłączyć cache. Zwykłe odczty i zapisy są zlecanie wątkom roboczym odpowiednio przez `pread` i `pwrite`, z maksymalną długością `i32::MAX` per operację; uchwyty z `O_APPEND` używają `write`, ponieważ XNU gubi semantykę doklejania przy `pwrite`.
- `file_sync` – `SyncMode::Data` i `SyncMode::Barrier` korzystają z `F_BARRIERFSYNC`, `SyncMode::Full` z `F_FULLFSYNC`; gdy wolumen nie wspiera odpowiedniej komendy, stosowany jest fallback do `fsync`. `fs_sync_dir` otwiera katalog z `O_DIRECTORY` i wykonuje `F_FULLFSYNC`.
- `file_alloc` rezerwuje pamięć do docelowego końca przez `F_PREALLOCATE` i `F_PEOFPOSMODE`, najpierw wymagając ciągłości; po niepowodzeniu próbuje bez wymagania ciągłości. `file_advise` włącza lub wyłącza sekwencyjne wczytywanie przez `F_RDAHEAD`; `Advise::DontNeed` zwraca natychmiast.

### Cross-build spoza macOS

Na celach spoza macOS moduły sterownika, sieci i plików nie są kompilowane; eksportowane są jedynie `MacError` i `From<MacError> for io::Error`; moduł `platform` również nie istnieje. Górna warstwa workspace może dzięki temu ukończyć kompilację i sprawdzenia cross-platform na Linuxie, Windows i innych systemach.
