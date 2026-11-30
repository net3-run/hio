[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Das macOS-Backend der hio-Laufzeitumgebung, direkt auf der `kevent64`-Schnittstelle von `kqueue` aufbauend, stellt dem Ein-Kern-Ausführungslauf Topologie- und QoS-Verwaltung, interthreadiges Wecken, Socket-Bereitschaftscache, TCP, UDP, Unix-Domain-Sockets sowie einen bei Bedarf gestarteten Datei-Pool bereit.

macOS verfügt über kein `eventfd` und kann auch keine asynchronen Socket-Submissions vornehmen. `hio_mac` trägt den Loop mit einem einzelnen `kqueue`-Deskriptor; Submission, Ernte und Weckung konvergieren auf denselben Pfad; reguläre Dateien können nicht von `kqueue` gesteuert werden und werden einem bei Bedarf gestarteten Datei-Pool-Thread übergeben.

## Kernmerkmale

- Single-Deskriptor-Event-Schleife: Submit, Harvest und Wake-up teilen sich einen `kqueue`; Änderungen werden in Chargen von 128 an den Kernel übergeben, `EV_ERROR`-Rückmeldungen werden gelesen, die Ereignispartie-Obergrenze liegt ebenfalls bei 128.
- Edge-getriggerte Bereitschaft: Bei der ersten Übernahme werden `EVFILT_READ` und `EVFILT_WRITE` (`EV_CLEAR`) vorläufig zwischengespeichert und in der nächsten `submit_wait`-Runde gemeinsam registriert; im Normalbetrieb werden keine weiteren Änderungen mehr eingesendet; jeder Socket ist direkt mit dem `Rc<SockReady>`-Ein-Kern-Cache verdrahtet, der Hot Path ist lock-frei.
- Threadübergreifendes Aufwecken: `MacWake` hält einen geteilten Wake-Flag sowie einen registrierten `EVFILT_USER`; solange der Ziel-Loop läuft, wird nur das Flag geändert; erst wenn der Ziel-Thread schlummert oder kurz vor dem Schlummern steht, wird `NOTE_TRIGGER` in den Kernel gesendet.
- QoS-Platzierung: `MacTopo` ermittelt Performance- und Effizienzkerne aus `hw.perflevel*`, setzt bei der Platzierung die `pthread`-QoS-Klasse und ergänzt Mach-Cache-Affinitäts-Hinweise.
- Optionaler Disk-Pool: `FsPool` wird bei der ersten Dateioperation gestartet; Arbeits-Threads residieren mit `QOS_CLASS_USER_INITIATED` auf Performance-Kernen, um die Wecklatenz zwischen Clustern bei synchronen Spitzen zu vermeiden; Kern- und Arbeits-Thread kommunizieren über zwei 128-Byte-ausgerichtete SPSC-Ringe, Ringslots sind auf eine Cache Line beschränkt (`FsOp` ≤ 48 Byte, `SubJob` und `DoneJob` ≤ 64 Byte), inaktive `OpenPath`- und `IovSet`-Objekte werden dem Pool zurückgegeben.
- Synchroner Destruktor: `Drop` von `MacFile` und `MacSock` gibt Deskriptoren und Bereitschaftsregistrierungen direkt über den Standard-`file_drop` / `sock_drop` im aufrufenden Thread frei, ohne Tasks zu allozieren und ohne Abhängigkeit vom Loop-Betrieb.
- Orthogonale Feature-Slices: `net`, `tcp`, `udp`, `uds`, `fs` sind jeweils eigens gegated und werden bedarfsgemäß importiert.

## Feature-Gates

| Funktionsname | Mitaktivierung | Neue Funktionen                                                                                     |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Standard: leeres Feature | Keine | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | Keine    | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, Socket-Bereitschaftstabelle                 |
| `tcp`      | `net`    | `TcpDriver`-Implementierung, `connectx`-Verbindungsaufbau, Vektor-Ein-/Ausgabe, verwalteter Paketempfang gemäß `kevent64_s::data`-Hinweis |
| `udp`      | `net`    | `UdpDriver`-Implementierung, Batch-Ein-/Ausgabe von 64 Paketen, ECN-Ein-/Ausgabe, Zieladresse-Prüfung bei verbundenen Sockets |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (atomare Übertragung mehrerer Handles via `SCM_RIGHTS`)            |
| `fs`       | Keine    | `MacFile`, `FsOp`, `FsPool`, komplette asynchrone Dateifunktionalität mit `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | Keine    | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/Pipes) und `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Keine    | `ShmDriver` und `MacShm` (`shm_open` + `mmap`)                                                        |
| `proc`     | Keine    | `ProcSpawnDriver` (`posix_spawnp`-Whitelist-Erbschaft, `Suspend`/`Resume`/`Kill`)                     |
| `tty`      | Keine    | `TtyDriver` und `MacRawGuard`                                                                          |
| `signal`   | Keine    | `SignalDriver` und `MacSignal` (`EVFILT_SIGNAL`)                                                       |

Sind sowohl `fs` als auch `tcp` aktiviert, implementiert `MacDriver` zusätzlich `SendFileDriver` und überträgt Dateiabschnitte per Darwin `sendfile` in Sockets.

## Dateiaufbau

- `src/lib.rs`: Modulorganisation, Feature-Gates und öffentliche Exporte auf Crate-Ebene.
- `src/error.rs`: `MacError` und Konvertierung nach `io::Error`.
- `src/topo.rs`: `MacTopo`-Topologie-Ermittlung und QoS-Platzierung, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: Geteiltes Wake-Flag und `EVFILT_USER`-Wake-up-Implementierung `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` und `kevent64`-Event-Schleife.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, Socket-Adresskodierung und Readiness-Warteschleife.
- `src/tcp.rs`: `TcpDriver`, `connectx`-Verbindungsaufbau, vektorisiertes I/O, verwaltetes Empfangen und `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x`-Batch- und per-Paket-Fallback.
- `src/uds.rs`: `UdsDriver`, Unix-Domain-Adresskodierung und Stale-Pfad-Rückgewinnung.
- `src/fs_pool.rs`: `FsPool`, Single-Producer-Single-Consumer-Ringe, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` und `SendFileDriver`.
- `examples/wake_cancel.rs`: Demo für threadübergreifendes Aufwecken, Auxiliary-Drain, Staged-Submit und Idle-Reclaim.

## Nutzung und Schnittstellen

Das folgende vollständige, lauffähige Beispiel entspricht `examples/wake_cancel.rs`:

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

### Basis-Driver und threadübergreifendes Aufwecken

- `MacPlatform` implementiert `Platform`, `probe_topo` liefert `MacTopo`, `new_driver` erzeugt einen an den aktuellen Thread gebundenen `Rc<MacDriver>` sowie ein threadübergreifend übergebenes `MacWake`. `MacDriver::new` ist äquivalent verfügbar.
- `MacDriver` implementiert `IoDriver` und bietet `flush_submit`, `submit_wait`, `reclaim_idle` und `local_wake`. `submit_wait(None)` wartet bis zu Completion, Wake-up oder Signal; `Some(d)` begrenzt die Wartezeit. Timeouts über `i32::MAX` Sekunden werden abgeschnitten.
- `MacDriver` bietet zudem `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` und `register_aux_drain`. Bei aktiviertem `net` sind `ready_live_cnt` und `ready_seg_cnt` verfügbar; bei aktiviertem `fs` sind `fs_pool_started` und `fs_pool` verfügbar.
- `AuxDrain::drain` gibt die Anzahl der in diesem Durchgang verarbeiteten Einträge zurück. `submit_wait` leert die registrierten Quellen einmal vor dem Schlummern und einmal nach der Rückkehr; dadurch müssen vom Kern-Thread eingereichte Einträge nicht auf einen Timer warten, Einträge anderer Threads treffen gemeinsam mit dem Wake-up ein.
- `MacWake` implementiert `RemoteWake`, `wake` kann aus jedem Thread aufgerufen werden. Nach Schließen des Handles wird der Aufruf zu einer No-Op; solange der Ziel-Loop aktiv ist, wird nur das geteilte Flag gesetzt, erst wenn der Ziel-Thread idle ist, wird `EVFILT_USER` ausgelöst.

### Topologie-Ermittlung und Uhr

- `MacTopo` implementiert `Topology`, liest `hw.nperflevels` sowie `hw.perflevel{level}.logicalcpu` und `hw.perflevel{level}.physicalcpu`, markiert Level 0 als Performance-Kerne und die übrigen als Effizienzkerne; bei Fehlen dieses Baums wird auf `hw.logicalcpu`, `hw.ncpu` und `hw.physicalcpu` zurückgefallen.
- `pin_current` setzt je nach Kerntyp `QOS_CLASS_USER_INTERACTIVE` oder `QOS_CLASS_UTILITY` und schreibt über `thread_affinity_policy` Cache-Affinitäts-Labels; `pin_verify` liest die Affinitätsstrategie zurück und fällt bei fehlender Kernel-Abfrage auf die QoS-Hinweise des eigenen Threads zurück.
- `MacClock` implementiert `Clock`; `now_ns` und `mono_now_ns` lesen beide `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Diese Uhr wird über commpage bereitgestellt, die Abtauerung erfolgt ohne Syscall und bleibt über die gesamte Prozesslebensdauer monoton.
- Das `platform`-Modul existiert ausschließlich in macOS-Builds; `IS_NATIVE` ist stets wahr.

### Generische Sockets und Puffer

Erfordert das `net`-Feature.

- `UnboundSock` kapselt einen noch keinem Loop zugeordneten Deskriptor, implementiert `AsRawFd` und `AsFd`, ermöglicht über `domain` und `sock_type` die Abfrage von Protokollfamilie und -typ und kann wertweise zwischen Kernen migriert werden.
- `MacSock` ist ein vom Loop adoptierter Socket und bietet `raw_fd`, `domain`, `sock_type` sowie `AsRawFd`. Dieser Typ ist nicht thread-übergreifend; bei der Destruktion wird der Readiness-Slot freigegeben.
- `MacBufPool` bietet `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` und `mapped_byte_cnt`; `MacManagedBuf` bietet `len`, `cap`, `is_empty`, `class`, `as_slice` und implementiert `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` sowie `SetLen`.
- `MacDriver` implementiert `NetDriver` und bietet `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` sowie den Standard-`sock_drop`. Neue Deskriptoren werden einheitlich auf nicht-blockierend, `FD_CLOEXEC` und `SO_NOSIGPIPE` gesetzt; entsprechend `SockCfg` werden Adresswiederverwendung, `TCP_NODELAY`, Send-/Empfangspuffer und `IPV6_V6ONLY` angewendet.
- Bei der Adresskodierung wird `sin_len` oder `sin6_len` geschrieben; beim Dekodieren wird zunächst geprüft, ob die Länge ausreicht, um die Adressfamilie und die entsprechende Variante zu decken, bevor Felder gelesen werden.

### TCP-Übertragung und Dateiübermittlung

- Bei aktiviertem `tcp`-Feature implementiert `MacDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` und `tcp_shutdown`.
- `tcp_connect_with` bevorzugt `connectx` und schickt das erste Paket mit dem SYN mit; lehnt der Kernel den Aufruf ab, wird auf reguläres `connect` plus Senden zurückgefallen. Nach Abschluss des asynchronen Verbindungsaufbaus wird über `SO_ERROR` zwischen Erfolg und Ablehnung unterschieden.
- Vektorisiertes I/O verwendet `readv` und `writev`; bis zu 16 `iovec`-Einträge werden auf dem Stack platziert, darüber hinaus auf dem Heap, begrenzt durch `IOV_MAX`. `tcp_send_zc` hat auf Darwin keinen Zero-Copy-Pfad und entspricht `tcp_send`.
- `tcp_recv_managed` liest den Byte-Hinweis aus dem Readiness-Event, prüft bei Bedarf mit `FIONREAD` und einem `MSG_PEEK` und reserviert anschließend den kleinstmöglichen Pool-Block gemäß Hinweis; verfehlt der Hinweis, wird der Pool-Block freigegeben und erneut geschlummert.
- Sind sowohl `fs` als auch `tcp` aktiviert, verwenden `MacDriver::send_file_fd` und `SendFileDriver::send_file_raw` `sendfile` zum Übertragen von Dateiabschnitten. Der Kernel schreibt auch bei `EAGAIN` oder Signal-Unterbrechung bereits vorangeschrittene Byte-Zahlen, worauf der Loop den Offset fortschreitet; Null-Länge-Anfragen werden vor dem Aufruf direkt zurückgegeben.

### UDP-Batch und ECN

Erfordert das `udp`-Feature.

- `MacDriver` implementiert `UdpDriver`, bestehend aus synchroner Konfiguration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchronem Einzel- und Batch-I/O (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) sowie nichtblockierendem Fast-Path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Die Batch-Obergrenze beträgt 64 Datagramme. `recvmsg_x` und `sendmsg_x` werden bei Erstbenutzung über `dlsym(RTLD_DEFAULT, ...)` aufgelöst und pro Prozess gecacht; bei fehlendem Symbol oder Rückgabe von `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` wird per Paket auf `recvmsg` bzw. `sendmsg` zurückgefallen. Im Debug-Build erzwingt `HIO_MAC_UDP_NO_MSG_X` den Fallback-Pfad.
- `MsghdrX` wird gemäß XNU `struct msghdr_x` deklariert; Compile-Time-Assertions pinnen jede Feld-Offset des öffentlichen `msghdr` sowie Gesamtgröße und -Ausrichtung an diese Struktur.
- Die Empfangsseite liest die per-Paket-Traffic-Class über `IP_RECVTOS` oder `IPV6_RECVTCLASS` und extrahiert die unteren zwei Bits als ECN-Codepoint; `set_tos_ecn` schreibt in `IP_TOS` bzw. `IPV6_TCLASS`.
- Batch-Send auf verbundenen Sockets liest zunächst per `getpeername` die Gegenstelle ab und vergleicht sie per Paket; bei Abweichung wird `EISCONN` gemeldet, um eine stille Ignorierung der Zieladresse durch `sendmsg_x` im verbundenen Fast-Path zu vermeiden.
- `set_gro` akzeptiert die Anfrage, führt aber keine Koaleszierung aus; `gso_max_seg` liefert 1; `udp_send_gso` übergibt jedes Segment als eigenständiges Datagramm an den Batch-Aufruf.

### Unix-Domain-Sockets

Erfordert das `uds`-Feature.

- `MacDriver` implementiert `UdsDriver` und bietet `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` und `uds_shutdown`.
- Der Pfad muss ein nichtleerer Dateisystempfad sein: Abstrakte Namen mit NUL als erstem Byte werden abgelehnt; interne NULs sowie Pfade, die mit dem abschließenden NUL nicht in die `sun_path`-Länge passen, erzeugen ebenfalls einen Fehler. Bei der Kodierung wird `sun_len` geschrieben; die Länge deckt Adressfamilie, Pfad und abschließendes NUL ab.
- `uds_bind` verwendet bei `EADDRINUSE` zunächst eine Datagramm-Probe, die den Pfad verbindet: Nur veraltete Einträge, die noch Socket-Dateien sind und `ECONNREFUSED` zurückgeben, werden gelöscht und erneut versucht; aktive Listener, reguläre Dateien, Verzeichnisse und Symlinks bleiben unverändert.

### Dateioperationen und Disk-Pool

Erfordert das `fs`-Feature.

- `MacFile` bietet `raw_fd`, `AsRawFd` und `Debug`. Der Deskriptor wird als `Rc<OwnedFd>` gehalten; in-flight-Operationen halten eigene Klone; nach Future-Abbrechen und Handle-Verwerfen schließt der letzte Inhaber.
- `FsPool` wird über `MacDriver::fs_pool` bei Bedarf gestartet. `submit` liefert ein `FsFuture`, `submit_batch` ein `Vec<FsFuture<R>>` in Eingabe-Reihenfolge; die Ausgaben sind jeweils `(FsOutcome, R)`. `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` und `worker_qos` dienen der Observierung.
- `FsOp` bietet `nop`, `callback` sowie die unsicheren Konstruktoren `read_at` und `write_at`, die vom Aufrufer garantieren, dass Deskriptor und Puffer weiterleben. Wird die Future frühzeitig verworfen, wird per Ring-Slot-Cancel-Flag gekürzt; verworfene Payloads bleiben am Slot, bis der Kern-Thread die Completion-Events dringt und sie freigibt.
- Zwischen Kern- und Worker-Thread befinden sich zwei 256-Slot-Single-Producer-Single-Consumer-Ringe; jeder der beiden Indizes belegt eine 128-Byte-Cacheline. Beide der Worker-Thread vor dem Schlummern und der Kern-Thread vor dem Klingeln führen eine `SeqCst`-Sperre aus, um Speicher-/Lade-Reorderings auf ARM64 zu verhindern, die Wake-ups verpassen könnten. Worker-Threads fangen Operation-Panics ab und publizieren einen Fehler-Completion, damit der Ring-Slot nicht dauerhaft verloren geht.
- `MacDriver` implementiert `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, Standard-`file_drop` sowie `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Auf Darwin existiert kein `O_DIRECT`; `direct_supported` liefert wahr, und beim Öffnen wird über `F_NOCACHE` der Unified-Buffer-Cache für den Deskriptor deaktiviert – die Ablehnung des Hints würde das Öffnen scheitern lassen; `no_cache` schaltet den Cache lediglich best-effort ab. Regelmäßiges Lesen und Schreiben erfolgt per `pread` bzw. `pwrite` auf dem Worker-Thread, max. `i32::MAX` pro Aufruf; Handles mit `O_APPEND` verwenden stattdessen `write`, da XNU auf `pwrite` die Append-Semantik verwirft.
- `file_sync` mit `SyncMode::Data` und `SyncMode::Barrier` verwendet `F_BARRIERFSYNC`, `SyncMode::Full` verwendet `F_FULLFSYNC`; wird vom Volume nicht unterstützt, wird auf `fsync` zurückgefallen. `fs_sync_dir` öffnet das Verzeichnis mit `O_DIRECTORY` und führt `F_FULLFSYNC` aus.
- `file_alloc` reserviert per `F_PREALLOCATE` und `F_PEOFPOSMODE` bis zum Ziel-Ende, zuerst mit Kontiguität, bei Fehlschlag ohne; `file_advise` schaltet per `F_RDAHEAD` sequenzielles Pre-Reading, `Advise::DontNeed` wird direkt zurückgegeben.

### Nicht-macOS-Cross-Builds

Auf nicht-macOS-Zielen werden die Driver-, Netzwerk- und Dateimodule nicht kompiliert; es wird nur `MacError` sowie `From<MacError> for io::Error` exportiert, das `platform`-Modul existiert nicht. Die übergeordnete Workspace kann dadurch plattformübergreifend kompiliert und geprüft werden, z. B. auf Linux oder Windows.
