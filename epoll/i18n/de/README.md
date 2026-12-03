# hio_epoll

Das Linux-Readiness-Backend für das hio-Runtime. Es treibt einen Single-Core-Event-Loop über einen einzelnen `epoll`-Deskriptor und bietet Cross-Thread-Ackung, Topologie und Uhren, Socket-Readiness-Verwaltung, TCP, UDP, Unix-Domain-Sockets, Dateioperationen, Signal-Abfrage und `sendfile`-Transfer.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) kann dieses Crate direkt verwenden oder im Automatikmodus auf dieses Crate zurückfallen, wenn der Kernel `io_uring` nicht unterstützt (z.&nbsp;B. älter als 5.1) oder Container-Berechtigungen eingeschränkt sind. Beide teilen dieselben öffentlichen Typen und den [hio_trait](https://docs.rs/hio_trait)-Driver-Vertrag; Protokolle in oberen Schichten müssen nicht wissen, welcher Backend tatsächlich genutzt wird.

`epoll` kann reguläre Dateien nicht antreiben; diskbezogene Aufrufe werden an einen bedarfsgesteuerten gemeinsamen Disk-Pool-Thread übergeben, und Abschlussereignisse kehren per Ackung in den Event-Loop zurück.

## Kernfeatures

- Single-Deskriptor-Event-Loop: `epoll_create1` erzeugt den Loop, `epoll_pwait2` erntet Readiness-Events mit Nanosekunden-Timeout (ältere Kerne fallen auf `epoll_wait` mit Millisekunden-Obergrenze zurück), maximal 128 Events pro Runde; nach Idle-Reclaiming werden 32 Slots beibehalten.
- Edge-Triggered: Bei Socket-Adoption wird das Leseinteresse `EPOLLIN | EPOLLET | EPOLLRDHUP` einmalig registriert; die Read-Edge meldet nur echte Zustandsübergänge. `HIO_EPOLL_ET=0` schaltet beim Loop-Aufbau auf Level-Triggered um. `EPOLLOUT` bleibt level-triggered und wird nur aktiviert, wenn ein Writer geparkt ist, damit der nahezu immer wahre Schreibzustand den Loop nicht am Schlafen hindert. Jeder Socket speichert das beim Kernel registrierte Interesse-Muster; `EPOLL_CTL_MOD` wird nur bei Musteränderung gesendet. Ein fehlgeschlagener Change löscht die gecachten Readiness-Bits und überträgt den Fehler auf den nächsten Wait – er wird niemals als Readiness gewertet.
- Read-Readiness-Cache-Gating: Ein Short Read (kleiner als die Buffer-Kapazität) belegt, dass der Socket geleert ist – sofort werden `RD_READY` / `RD_ASSUMED` gelöscht, der nächste Receive parkt in `epoll_pwait2`. Ein Full-Window-Read hält den Cache-Bit; der edge-triggered Kernel meldet denselben Read-Zustand nicht erneut, und der Cache-Bit ermöglicht dem nächsten Receive, direkt in den Kernel einzutauchen, ohne endgültig zu parken. Ein 0-Byte-Ergebnis (Peer-Half-Close) hält ebenfalls den Cache-Bit; nachfolgende Reads liefern weiterhin direkt 0. Die Modul-Dokumentation definiert dieses „Leeren bis `EAGAIN` oder Full-Window behalten“-Invariant.
- Readiness-Cache und Generationsprüfung: Der Handle kapselt den [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs)-`Sock` der Shared Engine und hält `Rc<SockReady>` direkt; der Hot Path liest den Cache-Bit ohne Driver-Borrow und ohne Tabellensuche. `SockReadyTable` validiert den `ReadyKey`-Generationswert pro Slot, sodass verspätete Kernel-Events keine freigegebenen oder wiederverwendeten Slots treffe.
- Half-Close und Stale-Error-Isolation: `EPOLLRDHUP` wird als `RD_EOF` erfasst und bedeutet nur, dass der Peer die Schreibseite geschlossen hat – Write-Waiter werden nicht geweckt. Bei `WouldBlock` werden Cache-Bit und veralteter `RD_ERR` gelöscht; weiterhin bestehende Fehler meldet das nächste `EPOLLERR`.
- Kein Signal-Handling: Der `send`-Pfad setzt einheitlich `MSG_NOSIGNAL`; ein Peer-Reset wird als Fehler zurückgegeben, ohne `SIGPIPE` zu erzeugen.
- Socket-Busy-Polling: Ist `DriverCfg.net_busy_poll_us` ungleich null, wird bei adoptierten Sockets (einschließlich `sock_from_std_tcp` / `sock_from_std_udp`) `SO_BUSY_POLL` einmalig gesetzt und `SO_INCOMING_CPU` auf den aktuellen Kern des aufrufenden Threads festgelegt, damit die Network-Stack-RX-Softirq des Sockets auf demselben Kern bleibt. Unterstützt der Kernel eines der Optionen nicht oder lehnt sie ab, bleibt der Standard-Interrupt-Pfad bestehen; die Adoption gelingt weiterhin.
- Cross-Thread-Ackung: `EpollWake` besteht aus einem `eventfd` und einem geteilten `AwakeFlag`. Solange der Ziel-Loop läuft, wird nur der Flag gesetzt; erst wenn der Ziel-Loop schlafen gehen würde, wird der Counter geschrieben. Acken nach Loop-Shutdown ist ein No-Op.
- Clean-Round-Null-Borrow: Der Signal-Arming-Zustand ist im `EpollDriver` gecacht; ohne aktive Listener wird das Signal-State-Borrowen für die gesamte Runde übersprungen. Die vier thread-lokalen Deferred-Release-Queues werden vorab auf Leerheit geprüft – leere Runden erzeugen weder Weak-Ref-Degradierung noch einen Queue-Borrow.
- Generation-basierter Slot-Tabellen-Wiederverwendung: Slots für Directory- / Process- / Raw-Descriptor-Listener sowie Mount-Listener werden von [hio_slab](https://docs.rs/hio_slab)s `GenSlab` verwaltet; die Adressierung erfolgt per Index und Generation in O(1), sodass verspätete Kernel-Events keine freigegebenen oder wiederverwendeten Slots treffe.
- Shared-Infrastruktur-Reuse: [hio_posix](https://docs.rs/hio_posix) liefert den Datei-Thread-Pool und Socket-Helfer, [hio_linux_sys](https://docs.rs/hio_linux_sys) liefert Topologie, Uhren, Signal-Engine, Bulk-Directory-Scan, Process-Spawn, Shared Memory, File Watching und Raw-Descriptor-Polling – beide Linux-Backends teilen dieselbe Implementierung.
- Kernel-internal Zero-Copy: Sind sowohl `fs` als auch `tcp` aktiviert, wird `SendFileDriver` implementiert; `libc::sendfile` überträgt Datei-Intervalle in Stream-Sockets, maximal 1 MiB pro Aufruf. Ist der Send-Buffer voll, wird auf Writable-Readiness geparkt und der Transfer fortgesetzt.
- Synchroner Abbruch: `Drop` von `EpollSock` meldet das Interesse auf dem aufrufenden Thread cancel-sicher ab, gibt den Slot zurück, schließt den Deskriptor und weckt geparkte Tasks. `EpollFile` teilt den Deskriptor über `Rc<OwnedFd>`; jede in-flight-Operation hält einen Clone, und der letzte Inhaber schließt. Obere Ebenen verwerfen Handles über den standardmäßigen `sock_drop` / `file_drop`; die Freigabe dispatcht keine Tasks.
- Orthogonale Featureschnitte: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – jeweils einzeln feature-gated, die entsprechenden Primitiven werden bei Bedarf eingebracht; Nicht-Linux-Ziele bleiben kompilierbar

## Feature-Gates

| Feature | Aktiviert | Neue Funktionen |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Default (leer) | Keine | `EpollPlatform`, `EpollDriver`, `EpollWake` |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, Socket-Bereitschaftszustände sowie `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | Implementierung von `TcpDriver`, Vektor-Empfang/Sendung, verwaltetes Empfangen mit adaptiver Blockvermietung                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | Implementierung von `UdpDriver`, 64-Paket-Batch-Empfang/Sendung, ECN-Empfang/Sendung sowie segmentierte Sendung                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | Implementierung von `UdsDriver`, Pfad- und abstrakte-Namensraum-Sockets                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, gemeinsame [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs)-Engine                              |
| `ktls`     | `hio_linux_sys/ktls` | Bei gleichzeitiger Aktivierung von `tcp` implementiert `EpollSock` `AsKtlsFd`: `ktls_supported` meldet das Erkennungsergebnis, `install_ktls` installiert Send-/Empfangsschlüssel über `install_ktls_stream` |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, Signal-Handles sind `LinuxSignal` aus hio_linux_sys                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` und `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` und `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` und `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, Verzeichnisüberwachung, Warten auf Prozessende, Warten auf rohe Deskriptoren sowie Einhängepunkt-Überwachung `EpollMountWatch`            |

Sind sowohl `fs` als auch `tcp` aktiviert, implementiert `EpollDriver` zusätzlich `SendFileDriver`.

## Datei-Layout

- `src/lib.rs`: Modulorganisation, Feature-Gates und öffentliche Exporte der Crate-Root.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll`-Event-Loop, gemeinsamer Bereitschaftszustand `ReactorInner`, Hilfsdrain sowie `hio_slab::DeferQueue`-Spaltenwarteschlange (Schreibinteresse-Änderungen, Socket/Listener-Freigabe)
- `src/wake.rs`: `EpollWake`, zusammengesetzt aus `eventfd` und `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost`-Implementierung, `NetDriver` / `NetStdDriver`-Forwarding an die Shared Engine sowie Read-Readiness-Cache-Gating (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver`-Forwarding und `MSG_NOSIGNAL`-Scatter-Send von `StreamVecHost`.
- `src/udp.rs`: `UdpDriver`-Forwarding und per-Packet-Fallback von `UdpBatchHost`.
- `src/uds.rs`: `UdsDriver`-Forwarding; Pfad- und abstrakte Namespace-Adressierung werden von der Shared Engine kodiert.
- `src/fs.rs`: opakener `EpollFile`-Handle, `FsBlockHost`-Binding und `FsDriver`-Forwarding; generische Operationen werden von `hio_fsblock::op` bereitgestellt.
- `src/fs_ext.rs`: `FsExtDriver`, Scatter/Gather-I/O, Bereichs-Sperren, Links und Zeitstempel.
- `src/fs_bulk.rs`: Delegation von hio_linux_sys Bulk-Directory-Scans und Volume-Information-Queries an den Disk-Pool.
- `src/signal.rs`: `SignalDriver`, angebunden an die prozessweite Signal-Registry von hio_linux_sys.
- `src/watch.rs`: `WatchDriver` und `GenSlab`-basierte Token-Slot-Tabellen; Directory-Watching, Process-Exit-Wait und Raw-Descriptor-Wait.
- `src/mount.rs`: Mount-Table-Listener `EpollMountWatch` und `GenSlab`-basierte Wait-Slot-Tabellen.
- `src/proc.rs`: `ProcSpawnDriver`, angebunden an die Process-Spawn-Implementierung von hio_linux_sys.
- `src/shm.rs`: `ShmDriver` und `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, Datei-Intervall-Transfer über `libc::sendfile`.
- `src/net_ext.rs`: `NetExtDriver` Socket-Tuning und Native-Handle-Export.
- `src/uds_pass.rs`: Multi-Descriptor-Passing; `MAX_PASS_FD` und I/O-Helfer stammen aus der Shared Engine.
- `src/tty.rs`: Terminal-Raw-Mode und Terminal-Größe lesen/schreiben.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` und `epoll.rs` decken Readiness-Gating, Slot-Tabellen und Deferred-Queue ab; Integrationstests befinden sich im Stammverzeichnis von `tests/`
- Topologie und Uhren werden von hio_linux_sys bereitgestellt; dieses Crate exportiert sie nicht erneut.

## Verwendung und Schnittstellen

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Andere Threads können EpollWake klonen und dann wake aufrufen.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Basis-Drive und Cross-Thread-Ackung

- `EpollPlatform` implementiert `Platform`: `probe_topo` liefert hio_linux_sys `LinuxTopo` zurück; `new_driver` erstellt ein an den aktuellen Thread gebundenes `Rc<EpollDriver>` sowie ein cross-thread klonbares `EpollWake`. `EpollDriver::new` ist privat – die Konstruktion läuft ausschließlich über diesen Einstieg.
- `EpollDriver` implementiert `IoDriver`: `flush_submit` (das Readiness-Modell hat keine Submit-Queue; gibt die Anzahl der in dieser Runde bereits gebuchten Signal-Ablieferungen zurück), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (liefert den `epoll`-Deskriptor zurück) und `local_wake`.
- `EpollDriver::cfg()` gibt den beim Konstruktor aufgenommenen `DriverCfg` zurück; `register_aux_drain` registriert einen Weak-Ref-Auxiliary-Drain-Hook. Bei aktiviertem `fs` melden `fs_pool_started` und `fs_pool` den Disk-Pool dieses Loops ab bzw. starten ihn.
- `EpollWake` implementiert `RemoteWake`; `wake` ist von jedem Thread aus aufrufbar. Das Handle wird von `new_driver` erzeugt; Klone teilen dasselbe `eventfd`. Aufrufe nach Loop-Shutdown werden No-Ops.
- `hio_posix::aux::AuxDrain::drain` gibt die Anzahl der in dieser Runde verarbeiteten Einträge zurück. `submit_wait` leert registrierte Quellen vor dem Schlafen und nach der Rückkehr jeweils einmal; vom Core-Thread eingestellte Einträge müssen nicht auf einen Timer warten.

### Topologie und Uhren

- hio_linux_sys `LinuxTopo` implementiert `Topology`, liest die erlaubten logischen CPUs und bietet `pin_current` bzw. `pin_verify` zum Kern-Pinning.
- hio_linux_sys `LinuxClock` implementiert `Clock`; `now_ns` liest die Monotone Uhr; `mono_now_ns` liefert einen Nanosekunden-Zeitstempel derselben Uhr.
- `platform::IS_NATIVE` kennzeichnet, ob der aktuelle Build auf die Linux-Plattform ausgerichtet ist.

### Sockets und Buffer

Erfordert das `net`-Feature.

- `UnboundSock` kapselt einen noch keinem Loop zugeordneten Deskriptor, implementiert `AsRawFd` und `AsFd`; Protokollfamilie und Typ sind über `domain` bzw. `sock_type` abfragbar, und der Socket kann per Wert auf den Zielkern migriert werden.
- `EpollSock` ist ein vom Loop adoptierter Socket und bietet `raw_fd`, `domain`, `sock_type` und `AsRawFd`. Der Typ ist nicht `Send`; nach dem Schließen liefert `raw_fd` `-1`.
- `EpollBufPool` und `EpollManagedBuf` sind Typ-Aliase für `ManagedBufPool` bzw. `ManagedBuf` in [hio_buf](https://docs.rs/hio_buf) und teilen dieselbe Implementierung mit den anderen Backends.
- `EpollDriver` implementiert `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` sowie den Standard-`sock_drop`; zusätzlich `NetStdDriver` mit `sock_from_std_tcp` und `sock_from_std_udp`.
- Neu angelegte Deskriptoren werden einheitlich non-blocking mit `FD_CLOEXEC` gesetzt; Adress-Reuse, Send/Receive-Buffer und `IPV6_V6ONLY` werden gemäß `SockCfg` angewendet.

### TCP und Sendfile

Erfordert das `tcp`-Feature.

- `EpollDriver` implementiert `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` und `tcp_shutdown`.
- `tcp_connect_with` vollendet zuerst die reguläre Verbindung und sendet dann das erste Paket. Der asynchrone Connect wird per Writable-Readiness signalisiert; `SO_ERROR` unterscheidet Erfolg von Ablehnung.
- `tcp_recv_managed` akzeptiert nur kernelgelieferte Read-Readiness und mietet Pool-Blöcke nach einer 3-Bit-adaptiven Größenklasse pro Socket (K1/K2/K4/K16/K64, Start K4): ein Full-Block-Read steigert die Klasse um einen, aufeinanderfolgende Short Reads senken sie, `EAGAIN` hält die aktuelle Klasse. Der Hot Path ruft nicht mehr `FIONREAD` auf und benötigt auch kein `MSG_PEEK` zur Überprüfung veralteter Edges; `FIONREAD` bleibt ausschließlich als öffentliche Capability-Query-Schnittstelle über `NetExtDriver::sock_fionread` erhalten.
- Vektor-Receive nutzt `readv`; Vektor-Send nutzt `sendmsg` mit `MSG_NOSIGNAL`. Bis zu 16 `iovec`-Einträge werden auf dem Stack abgelegt, darüber auf dem Heap und durch `UIO_MAXIOV` begrenzt. `tcp_send_zc` hat auf `epoll` keinen Zero-Copy-Pfad und verhält sich identisch wie `tcp_send`.
- Sind sowohl `fs` als auch `tcp` aktiviert, überträgt `SendFileDriver::send_file_raw` Datei-Intervalle per `sendfile`. Eine Offset-Überschreitung des `i64`-Darstellungsbereichs führt zu einem Fehler; die Länge wird auf den verbliebenen darstellbaren Bereich abgeschnitten; Zero-Länge-Anfragen kehren sofort zurück.
- Nach Aktivierung von `ktls` meldet die `AsKtlsFd`-Implementierung von `EpollSock` per `ktls_supported` das zwischengespeicherte Ergebnis von `probe_kernel_tls`; `install_ktls` lehnt über `install_ktls_stream` nicht-Stream-Handles ab und installiert anschließend Send-/Empfangsschlüssel. Ohne diese Feature ist `AsKtlsFd` eine leere Implementierung und der Feature-Flag-Bit ist falsch

### UDP-Transport

Erfordert das `udp`-Feature.

- `EpollDriver` implementiert `UdpDriver`: Synchron-Konfiguration `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asynchroner Empfang/Sendung `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; nicht-blockierender Fast-Path `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`
- Maximal 64 Datagramme pro Batch. Batch-I/O bevorzugt einen einzelnen `recvmmsg` / `sendmmsg`-Aufruf für die gesamte Charge; fehlt die Kernel-Implementierung, wird per Packet `recvmsg` / `sendmsg` ausgeführt.
- `set_gro` setzt `UDP_GRO`; `gso_max_seg` erkennt `UDP_SEGMENT`-Support per einmaligem Test-Set und liefert die Payload-Obergrenze je Adressfamilie (IPv4 65507, IPv6 65487) – bei Erkennungs- oder Reset-Fehlschlag wird 1 zurückgegeben. `udp_send_gso` bündelt bis zu 64 Segmente in einen `sendmsg` mit `UDP_SEGMENT`.
- Bei verbundenen Sockets wird die Zieladresse anhand des bei Adoption bzw. `udp_connect` gecachten Peers validiert; Batch-Sends rufen nicht pro Batch `getpeername` auf. Eine Adress-Diskrepanz wird weiterhin mit `EISCONN` abgewiesen.

### Unix Domain Sockets

Erfordert das `uds`-Feature.

- `EpollDriver` implementiert `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` und `uds_shutdown` – unterstützt Dateisystem-Pfade und abstrakte Namen (erstes Byte NUL).
- Begegnen `uds_bind` mit `EADDRINUSE`, wird der Pfad zuerst geprüft. Nur Stale-Einträge, die noch Socket-Dateien sind und Verbindungen ablehnen, werden gelöscht und neu versucht; aktive Listener und reguläre Dateien bleiben unverändert.

### Dateioperationen

Erfordert das `fs`-Feature.

- `EpollFile` bietet `raw_fd`, `AsRawFd` und `Debug`. Nach dem Schließen liefert `raw_fd` `-1`.
- `EpollDriver` implementiert `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, Standard-`file_drop` sowie `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` unterstützt `O_DIRECT` und den No-Cache-Hint; positionierte Reads/Writes nutzen `pread` bzw. `pwrite` ohne Verschiebung des gemeinsamen Datei-Cursors. `file_sync` mit `SyncMode::Data` und `Barrier` ruft `fdatasync` auf, `Full` ruft `fsync` auf.
- `EpollDriver` implementiert `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` und `fs_set_time`.

### Signale

Erfordert das `signal`-Feature.

- `EpollDriver` implementiert `SignalDriver`; `Cap::signal` ist `POSIX_SUPPORTED`, und es stehen `signal_open`, `signal_next` und `signal_close` zur Verfügung. Das Signal-Handle ist `hio_linux_sys::signal::LinuxSignal` – dieselbe prozessweite Signal-Registry und Handlerinstanz wie beim `io_uring`-Backend.
- Der Arming-Zustand ist im Driver gecacht; `signal_open` setzt ihn auf wahr, `signal_close` und Loop-Shutdown aktualisieren ihn gemäß dem tatsächlichen Zustand. Runden ohne aktive Signal-Listener borrowen den Signal-Zustand nicht.

### Cross-Platform-Build

Auf Nicht-Linux-Targets ist der Crate-Körper leer – Drive-, Netzwerk-, Datei- und Signal-Typen existieren nicht. Das Workspace oben kann daher Cross-Platform-Kompilierung und Checks unter macOS, Windows u.&nbsp;a. durchlaufen.
