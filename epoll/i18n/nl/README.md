# hio_epoll

Linux readiness-backend voor de hio-runtime. De single-core event loop wordt gedragen door één `epoll`-descriptor en biedt cross-thread wakeup, topologie en klok, socket readiness-beheer, TCP, UDP, Unix-domain sockets, bestandsoperaties, signaalbewaking en `sendfile`-verzend.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) kan deze crate rechtstreeks gebruiken, of in automatische modus terugvallen op deze crate wanneer de kernel `io_uring` niet ondersteunt (bijv. lager dan 5.1) of containerrechten beperkt zijn. Beide delen dezelfde set openbare types en het [hio_trait](https://docs.rs/hio_trait) drivercontract; bovenliggende protocollen hoeven niet te weten welke backend daadwerkelijk actief is.

`epoll` kan geen reguliere bestanden aandrijven; schijfgerelateerde aanroepen worden toegewezen aan een gedeelde schijfpool-thread die op verzoek wordt gestart. Voltooiingseventen keren via wakeup terug in de event loop.

## Kernkenmerken

- Single-descriptor event loop: `epoll_create1` maakt de loop aan, `epoll_pwait2` oogst ready-events met een nanoseconde-timeout (op oudere kernels terugval naar `epoll_wait` met milliseconden afgerond naar boven), maximaal 128 events per ronde, na idle-opname blijven 32 slots gereserveerd.
- Edge-triggered: bij socketadoptie wordt eenmalig `EPOLLIN | EPOLLET | EPOLLRDHUP` leesinteresse geregistreerd; de read-side edge rapporteert alleen echte statusovergangen. `HIO_EPOLL_ET=0` schakelt bij loopcreatie terug naar level-triggered. `EPOLLOUT` blijft level-triggered en wordt alleen geactiveerd wanneer de schrijver stopt, zodat de bijna-constante schrijfbaar-status de loop niet van slapen voorkomt. Per socket wordt het door de kernel geregistreerde interessepatroon opgeslagen; `EPOLL_CTL_MOD` wordt alleen verzonden bij patroonsverandering. Een mislukte wijziging verwijdert de cached ready-bits en geeft de fout door aan de volgende wacht — nooit als ready.
- Read-side readiness-cache gating: als een leesoperatie korter is dan de buffergrootte, is de socket leeg; `RD_READY` / `RD_ASSUMED` worden onmiddellijk gewist en de volgende ontvangst stopt bij `epoll_pwait2`. Bij een volledige vensterlees worden de cached-bits behouden: de edge-triggered kernel rapporteert dezelfde leesbare status niet opnieuw, waardoor de cached-bits de volgende ontvangst rechtstreeks de kernel laten binnenspoelen zonder permanent te steken. Een nul-bytesresultaat (halve afsluiting door de tegenpartij) behoudt eveneens de cached-bits; opeenvolgende lezingen retourneren gewoon 0. De module-documentatie beschrijft deze invariant: 'leegmaken tot `EAGAIN` of een vol venster behouden'.
- Readiness-cache en generatieverificatie: de handler wrappt de `Sock` van het gedeelde engine [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) en houdt `Rc<SockReady>` direct vast; de hot path leest cached-bits zonder de driver te lenen of een tabel te raadplegen. `SockReadyTable` verifieert per slot de `ReadyKey`-generatie, zodat late kernel-events geen vrijgegeven of hergebruikte slots raken.
- Halve afsluiting en verouderde foutisolatie: `EPOLLRDHUP` wordt als `RD_EOF` geregistreerd, wat alleen betekent dat de tegenpartij de schrijfzijde heeft gesloten; write-waits worden niet gewekt. Bij `WouldBlock` worden de cached-bits en een verouderde `RD_ERR` gewist; nog bestaande fouten worden door de volgende `EPOLLERR` gerapporteerd.
- Geen signaalverzending: alle `send`-paden dragen `MSG_NOSIGNAL`; een reset door de tegenpartij keert terug als fout zonder `SIGPIPE` te genereren.
- Socket-busy polling: wanneer `DriverCfg.net_busy_poll_us` niet nul is, wordt bij socketadoptie (incl. `sock_from_std_tcp` / `sock_from_std_udp`) `SO_BUSY_POLL` eenmalig ingesteld en `SO_INCOMING_CPU` volgens de huidige core van de roepende thread, zodat de netwerkstack de receive-softirq van die socket op dezelfde core houdt. Ondersteunt of accepteert de kernel een van de opties niet, dan blijft de standaard interrupt-pad intact; de adoptie slaagt nog steeds.
- Cross-thread wakeup: `EpollWake` bestaat uit een `eventfd` en een gedeelde `AwakeFlag`. Terwijl de doelloop draait wordt alleen de vlag gezet; pas vlak voor de loop gaat slapen wordt de teller geschreven. Een wakeup na loopsluiting is een no-op.
- Schone ronde zonder lenen: de signaalbewaaksstatus wordt gecached op `EpollDriver`; zonder bewakers slaat de hele ronde de signaalstatus-leningen over. De vier thread-local lazy-drop queues worden eerst op leeg gecheckt; lege ronden doen geen zwakke-referentie-degradatie en lenen de queue niet.
- Generatie-slottabellenhergebruik: de slots voor directory-, proces-, raw-descriptor- en mount-listeners worden beheerd door `GenSlab` uit [hio_slab](https://docs.rs/hio_slab), op index en generatie O(1) opgezocht; late kernel-events raken geen vrijgegeven of hergebruikte slots.
- Gedeelde basis hergebruiken: [hio_posix](https://docs.rs/hio_posix) levert file-threadpools en socket-hulpen; [hio_linux_sys](https://docs.rs/hio_linux_sys) levert topologie, klok, signaal-engine, batch directory-scans, processenafleiding, gedeeld geheugen, file listening en raw-descriptor polling. Beide Linux backends delen dezelfde implementatie.
- Zero-copy in kernel: met zowel `fs` als `tcp` ingeschakeld implementeert het `SendFileDriver` via `libc::sendfile` om bestandsintervallen naar een streamsocket te sturen, maximaal 1 MiB per call; bij een vol send-buffer pauzeert het op write-ready en hervat.
- Synchrone destructie: `Drop` van `EpollSock` delegeert op de roepende thread cancel-safe interesseontkoppeling, slotterugkeer, descriptorafsluiting en wakeup van gestuurde taken. `EpollFile` deelt de descriptor via `Rc<OwnedFd>`; in-flight operaties houden elk een kloon en de laatste houder sluit. Bovenliggende code gooit handlers gewoon weg via de default `sock_drop` / `file_drop`; destructie dispatcheert geen taken.
- Orthogonale feature-slices: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` zijn elk afzonderlijk afgeschermd en voeren op basis van behoefte de bijbehorende primitieven in; niet-Linux doelen blijven compileerbaar.

## Feature-gates

| Feature | Activeert ook | Toegevoegde mogelijkheden |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Default (lege) feature | Geen | `EpollPlatform`, `EpollDriver`, `EpollWake` |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, socket-bereidheid en `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | `TcpDriver`-implementatie, vectoriele verzending en ontvangst, beheerde ontvangst via geleende blokken met adaptieve groottes                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | `UdpDriver`-implementatie, batch- verzending en ontvangst van 64 pakketten, ECN-verzending en -ontvangst en gesegmenteerde verzending                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | `UdsDriver`-implementatie, socket via pad en abstracte namespace                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, gedeelde [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs)-engine                              |
| `ktls`     | `hio_linux_sys/ktls` | Wanneer `tcp` gelijktijdig is ingeschakeld, implementeert `EpollSock` `AsKtlsFd`: `ktls_supported` rapporteert het proefresultaat, `install_ktls` installeert verzend- en ontvangersleutels via `install_ktls_stream` |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, signaalhandvatten zijn `LinuxSignal` uit hio_linux_sys                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` en `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` en `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` en `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, mapmonitoring, wachten op proceseindiging, wachten op ruwe descriptors en montagemtabelmonitoring `EpollMountWatch`            |

Met zowel `fs` als `tcp` ingeschakeld, implementeert `EpollDriver` additioneel `SendFileDriver`.

## Bestandsindeling

- `src/lib.rs`: moduleorganisatie, feature-gates en openbare exports op crate-root.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll`-eventloop, gedeelde bereidheidsstatus `ReactorInner`, hulpontlasting en `hio_slab::DeferQueue`-vertragingwachtrij (wijzigingen in schrijfbelang, socket-/listener-vrijgave).
- `src/wake.rs`: `EpollWake`, samengesteld uit `eventfd` en `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost`-implementatie, `NetDriver` / `NetStdDriver` forwarding naar de gedeelde engine, en read-side readiness-cache gating (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver`-forwarding en `MSG_NOSIGNAL` scatter-send van `StreamVecHost`.
- `src/udp.rs`: `UdpDriver`-forwarding en per-packet fallback van `UdpBatchHost`.
- `src/uds.rs`: `UdsDriver`-forwarding; paden en abstracte namespaces worden gecodeerd door de gedeelde engine.
- `src/fs.rs`: ondoorzichtige `EpollFile`-handler, `FsBlockHost`-binding en `FsDriver`-forwarding; generieke operaties worden geleverd door `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, scatter-gather I/O, range locks, links en timestamps.
- `src/fs_bulk.rs`: stuurt batch directory-scans en volumeinformatiequeries van hio_linux_sys naar de schijfpool.
- `src/signal.rs`: `SignalDriver`, verbindt met de procesniveau-signaalregister van hio_linux_sys.
- `src/watch.rs`: `WatchDriver` en token-slottabellen op basis van `GenSlab`; directory-, proceseinde- en raw-descriptor-wachten.
- `src/mount.rs`: mounttabellenbewaking `EpollMountWatch` en `GenSlab`-gebaseerde wacht-slottabellen.
- `src/proc.rs`: `ProcSpawnDriver`, bindt de processenafleidingsimplementatie van hio_linux_sys.
- `src/shm.rs`: `ShmDriver` en `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, verplaatst bestandsintervallen via `libc::sendfile`.
- `src/net_ext.rs`: socket-tuning en native handler-exports van `NetExtDriver`.
- `src/uds_pass.rs`: multi-descriptor passing; `MAX_PASS_FD` en I/O-hulpen komen uit de gedeelde engine.
- `src/tty.rs`: terminal raw mode en afmetings-I/O.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` en `epoll.rs` dekken readiness-gating, slot-tabellen en de vertragingwachtrij; integratietesten bevinden zich in de hoofdmap `tests/`.
- Topologie en klok worden geleverd door hio_linux_sys; deze crate exporteert ze niet dubbel.

## Gebruik en interfaces

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Andere threads kunnen EpollWake klonen en wake aanroepen.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Basisdriver en cross-thread wakeup

- `EpollPlatform` implementeert `Platform`: `probe_topo` retourneert de `LinuxTopo` van hio_linux_sys, `new_driver` maakt een aan de huidige thread gebonden `Rc<EpollDriver>` en een cross-thread kloonbare `EpollWake`. `EpollDriver::new` is privat; alle constructie gaat via deze ingang.
- `EpollDriver` implementeert `IoDriver`: `flush_submit` (het readiness-model heeft geen submit-queue; retourneert het aantal in deze ronde gereserveerde signaalbezorgingen), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (retourneert de `epoll`-descriptor) en `local_wake`.
- `EpollDriver::cfg()` retourneert de `DriverCfg` van het moment van constructie. `register_aux_drain` registreert zwakke-referentie aux-drain hooks. Met `fs` ingeschakeld rapporteert `fs_pool_started` en start `fs_pool` de schijfpool van deze loop.
- `EpollWake` implementeert `RemoteWake`; `wake` kan op willekeurige threads worden aangeroepen. De handler wordt gegenereerd door `new_driver`; een kloon deelt dezelfde `eventfd`. Na loopsluiting wordt de call een no-op.
- `hio_posix::aux::AuxDrain::drain` retourneert het aantal in deze ronde verwerkte items. `submit_wait` draait voor het slapen en na terugkeer een keer alle geregistreerde bronnen leeg; items die door de core-thread worden geduwd hoeven niet op timers te wachten.

### Topologie en klok

- De `LinuxTopo` van hio_linux_sys implementeert `Topology`, leest de toegestane logische CPUs en biedt `pin_current` en `pin_verify` voor core-pinning.
- De `LinuxClock` van hio_linux_sys implementeert `Clock`; `now_ns` leest de monotone klok, `mono_now_ns` retourneert de nanoseconde-tijdstempel van dezelfde klok.
- `platform::IS_NATIVE` geeft aan of de huidige build voor een Linux-platform is.

### Sockets en buffers

Vereist het `net`-feature.

- `UnboundSock` wrapt een descriptor die nog niet aan een loop is toegewezen, implementeert `AsRawFd` en `AsFd`, laat via `domain` en `sock_type` de protocolfamilie en het type zien, en kan by-value naar de doelcore worden verplaatst.
- `EpollSock` is een door de loop geadopteerd socket en biedt `raw_fd`, `domain`, `sock_type` en `AsRawFd`. Dit type is niet thread-safe; na sluiting retourneert `raw_fd` `-1`.
- `EpollBufPool` en `EpollManagedBuf` zijn respectievelijk typealiases van `ManagedBufPool` en `ManagedBuf` in [hio_buf](https://docs.rs/hio_buf), en delen dezelfde implementatie met andere backends.
- `EpollDriver` implementeert `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` en de default `sock_drop`; eveneens `NetStdDriver` met `sock_from_std_tcp` en `sock_from_std_udp`.
- Nieuwe descriptors worden standaard non-blocking en `FD_CLOEXEC` ingesteld; `SockCfg` past opties toe zoals adreshergebruik, receive/send-buffers en `IPV6_V6ONLY`.

### TCP en sendfile

Vereist het `tcp`-feature.

- `EpollDriver` implementeert `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` en `tcp_shutdown`.
- `tcp_connect_with` voltooit eerst een gewone connectie en verstuurt dan het eerste pak. Asynchrone connectie gebruikt write-ready als signaal en `SO_ERROR` om succes van afwijzing te onderscheiden.
- `tcp_recv_managed` accepteert alleen door de kernel geleverde read-ready en huurt per socket poolblokken volgens een 3-bits adaptieve grootteclass (K1/K2/K4/K16/K64, initieel K4): een vol blok leest omhoog naar de volgende class, opeenvolgende korte lezingen stappen naar de lagere class, `EAGAIN` houdt de class. De hot path roept niet meer `FIONREAD` aan en heeft ook geen `MSG_PEEK` meer nodig om verouderde edges te verifiëren; `FIONREAD` blijft uitsluitend beschikbaar als openbaar capability-query via `NetExtDriver::sock_fionread`.
- Vectorontvangst gebruikt `readv`, vectorverzend gebruikt `sendmsg` met `MSG_NOSIGNAL`; tot 16 `iovec` op de stack, daarbovenop op de heap met een `UIO_MAXIOV`-limiet. `tcp_send_zc` heeft op `epoll` geen zero-copy-pad en gedraagt zich identiek aan `tcp_send`.
- Met zowel `fs` als `tcp` ingeschakeld verplaatst `SendFileDriver::send_file_raw` bestandsintervallen via `sendfile`. Een offset buiten het voor `i64` representeerbare bereik geeft een fout; de lengte wordt afgekapt naar het resterende representeerbare interval; nul-lengteverzoeken retourneren direct.
- Wanneer `ktls` is ingeschakeld, rapporteert de `AsKtlsFd`-implementatie van `EpollSock` via `ktls_supported` het gecachte resultaat van `probe_kernel_tls`; `install_ktls` weigeren niet-stromingshandvatten en installeert via `install_ktls_stream` verzend- en ontvangersleutels; wanneer deze feature niet is ingeschakeld, is `AsKtlsFd` een lege implementatie en zijn de capaciteitsbits onwaar.

### UDP-overdracht

Vereist het `udp`-feature.

- `EpollDriver` implementeert `UdpDriver`: synchrone configuratie `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asynchrone verzending en ontvangst `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; niet-blokkerende snelpaden `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- De batchlimiet is 64 datagrams. Batch I/O gebruikt voorkeursgewijs één `recvmmsg` of `sendmmsg` voor de hele batch; is dit in de kernel niet geïmplementeerd, dan wordt per-packet `recvmsg`/`sendmsg` gebruikt.
- `set_gro` stelt `UDP_GRO` in. `gso_max_seg` probeert `UDP_SEGMENT`-ondersteuning met eenmalige probe-setting en retourneert per address family de payloadlimiet (IPv4: 65507, IPv6: 65487); bij probe- of reset-falen retourneert het 1. `udp_send_gso` bundelt maximaal 64 segmenten in één `sendmsg` met `UDP_SEGMENT`.
- Voor geconnecteerde sockets wordt het bestemmingsadres geverifieerd via de bij adoptie en `udp_connect` gecachte tegenpartij; batch-verzend roept niet per batch `getpeername` aan. Bij een adressenmismatch wordt nog steeds `EISCONN` geretourneerd.

### Unix-domain sockets

Vereist het `uds`-feature.

- `EpollDriver` implementeert `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` en `uds_shutdown`, met ondersteuning voor bestandsysteemspaden en abstracte namen die beginnen met NUL.
- Bij `EADDRINUSE` in `uds_bind` wordt eerst het pad geëindigd; alleen stale entries die nog een socket-bestand zijn en connectie weigeren, worden verwijderd en opnieuw geprobeerd. Actieve listeners en reguliere bestanden blijven ongewijzigd.

### Bestandsoperaties

Vereist het `fs`-feature.

- `EpollFile` biedt `raw_fd`, `AsRawFd` en `Debug`. Na sluiting retourneert `raw_fd` `-1`.
- `EpollDriver` implementeert `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, de default `file_drop`, evenals `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` en `fs_read_dir`.
- `file_open` ondersteunt `O_DIRECT` en cache-flush hints. Positionele I/O gebruikt `pread` en `pwrite` en verplaatst de gedeelde file cursor niet. `SyncMode::Data` en `Barrier` van `file_sync` gebruiken `fdatasync`, `Full` gebruikt `fsync`.
- `EpollDriver` implementeert `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` en `fs_set_time`.

### Signalen

Vereist het `signal`-feature.

- `EpollDriver` implementeert `SignalDriver`; `Cap::signal` is `POSIX_SUPPORTED`. Biedt `signal_open`, `signal_next` en `signal_close`. De signaалhandler is `hio_linux_sys::signal::LinuxSignal`, deelt dezelfde procesniveau signaalregistratie en -handler met de `io_uring`-backend.
- Bewaaksstatus wordt gecached op de driver: `signal_open` zet de vlag, `signal_close` en loopsluiting verversen op de daadwerkelijke status. Ronden zonder bewakers lenen geen signaalstatus.

### Cross-platform build

Op niet-Linux doelen is de crate-richtlijden leeg; driver-, netwerk-, bestand- en signaaltypes bestaan niet. De bovenliggende workspace kan daardoor cross-platform compileren en checken op macOS, Windows e.d.
