# hio_epoll

Backend de disponibilitat Linux per al runtime hio. Utilitza un únic descriptor `epoll` per al bucle d'esdeveniments monocau i ofereix despertar entre fils, topologia i rellotge, gestió de disponibilitat de sockets, TCP, UDP, sockets de domini Unix, operacions de fitxers, escolta de senyals i enviament mitjançant `sendfile`.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) s'usa directament aquest crate o bé es pot recórrer a ell com a reserva en mode automàtic quan el nucli no admet `io_uring` (per exemple, versions anteriors a 5.1) o quan els permisos del contenidor n'estan restringits. Ambdós comparteixen el mateix conjunt de tipus públics i el contracte de controladors de [hio_trait](https://docs.rs/hio_trait), de manera que els protocols de nivell superior no han de conèixer el backend real.

`epoll` no pot gestionar fitxers regulars; les crides que impliquen disc s'assignen a fils de la pool de disc compartida que es creen sota demanda, i els esdeveniments de finalització tornen al bucle d'esdeveniments amb el despertar.

## Característiques principals

- Bucle d'esdeveniments de descriptor únic: `epoll_create1` crea el bucle, `epoll_pwait2` recull esdeveniments amb temporització en nanosegons (en nuclis antics es recorre a `epoll_wait` amb arrodoniment cap amunt a mil·lisegons), fins a 128 esdeveniments per tornada, i es reserven 32 llocs després de la recollida en estat inactiu.
- Disparament per flanc: en adoptar un socket, s'hi registra interès de lectura `EPOLLIN | EPOLLET | EPOLLRDHUP` un cop; el flanc de lectura només notifica transicions d'estat reals. `HIO_EPOLL_ET=0` permet tornar al disparament per nivell en crear el bucle. `EPOLLOUT` es manté en disparament per nivell i només s'activa quan el gestor d'escriptura està aturat, per evitar que l'estat gairebé sempre escripturable impedeixi que el bucle dormi. Per a cada socket es registra el patró d'interès que el nucli ha registrat i només s'envia `EPOLL_CTL_MOD` quan el patró canvia; si la modificació falla, es buiden els bits de disponibilitat en memòria cau i l'error es remet a la propera espera; mai es tracta com a disponible.
- Control de la memòria cau de disponibilitat de lectura: si una lectura és menor que la capacitat del buffer, demostra que el socket s'ha esbuat; aleshores s'esborren immediatament `RD_READY` / `RD_ASSUMED` i la propera recepció s'atura a `epoll_pwait2`. Si la lectura omple la finestra sencera, es mantenen els bits en memòria cau; el nucli de disparament per flanc no tornarà a notificar el mateix estat llegible, i els bits en memòria cau fan que la propera recepció entri directament al nucli sense aturar-se de manera permanent. Un resultat de zero bytes (tancament parcial del costat oposat) també manté els bits en memòria cau, i les lectures posteriors continuen retornant 0 directament. La documentació del mòdul especifica aquesta invariant d'"esbucament fins a `EAGAIN` o manteniment de finestra plena".
- Memòria cau de disponibilitat i validació per generació: les manilles encapsulen el `Sock` del [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) del motor compartit, i tenen directament `Rc<SockReady>`; el camí calent llegeix els bits en memòria cau sense cridar el controlador ni buscar en taules. `SockReadyTable` valida la generació de `ReadyKey` per a cada lloc, de manera que esdeveniments del nucli tardius no afectaran llocs alliberats o reutilitzats.
- Aïllament de tancament parcial i errors caducats: `EPOLLRDHUP` es registra com a `RD_EOF`, que només indica que el costat oposat ha tancat el costat d'escriptura, sense despertar esperes d'escriptura; quan es troba `WouldBlock`, s'esborren els bits en memòria cau i el `RD_ERR` caducat, i qualsevol error encara existent es notificarà amb el proper `EPOLLERR`.
- Enviament sense senyal: les vies de `send` inclouen sempre `MSG_NOSIGNAL`; un reinici del costat oposat es retorna com a error, sense generar `SIGPIPE`.
- Polling actiu de sockets: quan `DriverCfg.net_busy_poll_us` és diferent de zero, els sockets adoptats (incloent `sock_from_std_tcp` / `sock_from_std_udp`) configuren `SO_BUSY_POLL` un cop, i configuren `SO_INCOMING_CPU` segons el nucli on es troba el fil crident, perquè la pila de xarxa mantingui les interrupcions suaus de recepció d'aquest socket al mateix nucli. Si el nucli no admet o rebutja alguna opció, es manté el camí d'interrupció per defecte i l'adopció continua sent correcta.
- Despertar entre fils: `EpollWake` està format per un `eventfd` i un `AwakeFlag` compartit. Quan el bucle de destí està en execució només es posa el marcador; només quan el destí està a punt de dormir s'escriu el comptador; despertar després de tancar el bucle és una operació buida.
- Tornada neta sense préstec: l'estat de disposició de senyals es desa en memòria cau a `EpollDriver`; quan no hi ha escoltes, s'omple el torn sencer sense prestar l'estat de senyals. Les quatre files de lliberament diferit locals del fil es comproven primer si són buides; en tornades buides no es fan degradacions a referències febles ni es pren préstec de la fila.
- Reutilització de taules de llocs per generació: els llocs d'escoltes de directori / procés / descriptor brut i d'escolta de muntatges es mantenen amb `GenSlab` de [hio_slab](https://docs.rs/hio_slab), localitzant per índex i generació en O(1); esdeveniments del nucli tardius no afectaran llocs alliberats o reutilitzats.
- Reutilització de la base compartida: [hio_posix](https://docs.rs/hio_posix) proporciona la pool de fils de fitxers i auxilis de sockets; [hio_linux_sys](https://docs.rs/hio_linux_sys) proporciona topologia, rellotge, motor de senyals, exploració de directoris per lots, derivació de processos, memòria compartida, escolta de fitxers i polling de descriptors bruts; els dos backends Linux comparteixen la mateixa implementació.
- Còpia zero dins del nucli: amb `fs` i `tcp` activats simultàniament, s'implementa `SendFileDriver`, que fa servir `libc::sendfile` per enviar intervals de fitxer a sockets de flux, fins a 1 MiB per operació; quan el buffer d'enviament està ple, s'atura en disponible per escriure i continua.
- Destructió síncrona: el `Drop` de `EpollSock` cancel·la amb seguretat el desregistrament d'interès al fil crident, retorna el lloc, tanca el descriptor i desperta tasques aturades; `EpollFile` comparteix el descriptor mitjançant `Rc<OwnedFd>`, les operacions en curs en tenen una còpia cadascuna, i el darrer propietari tanca. El nivell superior descarta les manilles directament amb `sock_drop` / `file_drop` per defecte, i el lliberament no desperta tasques.
- Retalls de característiques ortogonals: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch`, cadascun controlat independentment; s'introdueixen els primitius corresponents a demanda; els objectius no-Linux encara es poden compilar.

## Control d'activació de característiques

| Nom de la característica     | Activació conjunta | Nova capacitat                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Característica buida per defecte | Cap       | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, estats de llestesa de sockets i `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | Implementació de `TcpDriver`, IO vectorial, rebudes gestionades amb assignació de blocs per classes de mida adaptatives                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | Implementació de `UdpDriver`, enviament i rebuda per lots de 64 paquets, IO ECN i enviament segmentat                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | Implementació de `UdsDriver`, sockets per camí i per espai de noms abstracte                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, motor compartit [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs)                              |
| `ktls`     | `hio_linux_sys/ktls` | Quan `tcp` està activat alhora, `EpollSock` implementa `AsKtlsFd`: `ktls_supported` informa del resultat de la detecció, `install_ktls` installa les claus d'enviament i rebuda mitjançant `install_ktls_stream` |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, els mànecs de senyal són `LinuxSignal` de hio_linux_sys                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` i `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` i `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` i `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, supervisi de directoris, espera de finalització de processos, espera de descriptors crus i supervisi de la taula de muntatges `EpollMountWatch`            |

Quan s'activen `fs` i `tcp` simultàniament, `EpollDriver` a més implementa `SendFileDriver`.

## Disposició de fitxers

- `src/lib.rs`: organització de mòduls, control d'activació de característiques i exportacions públiques a l'arrel del crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, bucle d'esdeveniments `epoll`, estat de llestesa compartit `ReactorInner`, esgotament auxiliar i cua de retard `hio_slab::DeferQueue` (canvis d'interès d'escriptura, alliberament de sockets/listeners).
- `src/wake.rs`: `EpollWake` format per `eventfd` i `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, implementació de `ReactorHost`, transferència de `NetDriver` / `NetStdDriver` al motor compartit, i control de la memòria cau de disponibilitat de lectura (`note_stream_read`).
- `src/tcp.rs`: transferència de `TcpDriver` i enviament dispersat amb `MSG_NOSIGNAL` a `StreamVecHost`.
- `src/udp.rs`: transferència de `UdpDriver` i reserva per paquet a `UdpBatchHost`.
- `src/uds.rs`: transferència de `UdsDriver`; els camins i l'espai de noms abstracte es codifiquen al motor compartit.
- `src/fs.rs`: manilles opaques `EpollFile`, enllaç de `FsBlockHost` i transferència de `FsDriver`; les operacions genèriques les proporciona `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, lectura/escriptura dispersa i assegurada, pèrquers d'interval, enllaços i marques de temps.
- `src/fs_bulk.rs`: delega l'exploració de directoris per lots i la consulta d'informació de volums de hio_linux_sys a la pool de disc.
- `src/signal.rs`: `SignalDriver`, connecta al registre de senyals de nivell de procés de hio_linux_sys.
- `src/watch.rs`: `WatchDriver` i taula de llocs de fitxes basada en `GenSlab`; esperes de directoris, finalització de processos i descriptors bruts.
- `src/mount.rs`: escolta de la taula de muntatges `EpollMountWatch` i taula de llocs d'espera basada en `GenSlab`.
- `src/proc.rs`: `ProcSpawnDriver`, enllaça la implementació de derivació de processos de hio_linux_sys.
- `src/shm.rs`: `ShmDriver` i `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, transporta intervals de fitxer mitjançant `libc::sendfile`.
- `src/net_ext.rs`: ajust de sockets i exportació de manilles natives de `NetExtDriver`.
- `src/uds_pass.rs`: pas de múltiples descriptors; `MAX_PASS_FD` i els auxilis d'enviament/recepció provenen del motor compartit.
- `src/tty.rs`: mode brut de terminal i lectura/escriptura de dimensions.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` i `epoll.rs` cobreixen el control de porta de llestesa, la taula de llocs i la cua de retard; les proves d'integració es troben a l'arrel de `tests/`.
- La topologia i el rellotge els proporciona hio_linux_sys; aquest crate no els torna a exportar.

## Ús i interfícies

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Altres fils poden clonar EpollWake i cridar wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Controlador bàsic i despertar entre fils

- `EpollPlatform` implementa `Platform`: `probe_topo` retorna `LinuxTopo` de hio_linux_sys, `new_driver` crea `Rc<EpollDriver>` vinculada al fil actual i `EpollWake` que es pot clonar entre fils. `EpollDriver::new` és privada; la construcció passa sempre per aquest punt d'entrada.
- `EpollDriver` implementa `IoDriver`: `flush_submit` (el model de disponibilitat no té cua de presentació; retorna el nombre d'enviament de senyals ja bloquejats en aquest torn), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (retorna el descriptor `epoll`) i `local_wake`.
- `EpollDriver::cfg()` retorna el `DriverCfg` de la construcció; `register_aux_drain` registra un ganxo auxiliar d'esbucament amb referència feble; amb `fs` activat, `fs_pool_started` i `fs_pool` informen i inicien respectivament la pool de disc d'aquest bucle.
- `EpollWake` implementa `RemoteWake`; `wake` es pot cridar des de qualsevol fil. La manilla la genera `new_driver`; les còpies comparteixen el mateix `eventfd`; després de tancar el bucle, la crida esdevé una operació buida.
- `hio_posix::aux::AuxDrain::drain` retorna el nombre d'entrades tractades en aquest torn. `submit_wait` esbua un cop les fonts registrades abans de dormir i un cop en tornar; les entrades que els fils del nucli hi injecten no han d'esperar el temporitzador.

### Topologia i rellotge

- `LinuxTopo` de hio_linux_sys implementa `Topology`, llegeix els CPU lògics permesos i ofereix `pin_current`, `pin_verify` per lligar al nucli.
- `LinuxClock` de hio_linux_sys implementa `Clock`; `now_ns` llegeix el rellotge monòton; `mono_now_ns` retorna el segell temporal en nanosegons del mateix rellotge.
- `platform::IS_NATIVE` indica si la compilació actual va dirigida a plataforma Linux.

### Sockets i buffers

Cal activar la característica `net`.

- `UnboundSock` encapsula un descriptor que encara no pertany a cap bucle; implementa `AsRawFd` i `AsFd`, permet consultar la família de protocol i el tipus amb `domain` i `sock_type`, i es pot migrar per valor al nucli de destí.
- `EpollSock` és un socket ja adoptat pel bucle; ofereix `raw_fd`, `domain`, `sock_type` i `AsRawFd`. Aquest tipus no es pot compartir entre fils; després de tancar, `raw_fd` retorna `-1`.
- `EpollBufPool` i `EpollManagedBuf` són àlies de tipus de `ManagedBufPool` i `ManagedBuf` a [hio_buf](https://docs.rs/hio_buf), que comparteixen la mateixa implementació amb altres backends.
- `EpollDriver` implementa `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` i `sock_drop` per defecte; a més implementa `NetStdDriver`, que ofereix `sock_from_std_tcp` i `sock_from_std_udp`.
- Els nous descriptors es configuren uniformement com a no bloquejants i amb `FD_CLOEXEC`, i s'hi apliquen opcions com reutilització d'adreces, buffers d'enviament/recepció i `IPV6_V6ONLY` segons `SockCfg`.

### TCP i enviament de fitxers

Cal activar la característica `tcp`.

- `EpollDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`.
- `tcp_connect_with` primer completa la connexió normal i després envia el primer paquet; la connexió asíncrona usa la disponibilitat per escriure com a senyal i empra `SO_ERROR` per distingir l'èxit del rebuig.
- `tcp_recv_managed` només accepta disponibilitats de lectura que entrega el nucli; lloga blocs de la pool per classe de mida adaptativa de 3 bits per socket (K1/K2/K4/K16/K64, inicial K4): omplir la capacitat del bloc puja un nivell, lectures curtes consecutives el baixen, i `EAGAIN` el manté. El camí calent ja no crida `FIONREAD` ni cal `MSG_PEEK` per revisar flancs obsolets; `FIONREAD` es manté només com a interfície pública de consulta de capacitat a `NetExtDriver::sock_fionread`.
- La recepció vectorial usa `readv`; l'enviament vectorial usa `sendmsg` amb `MSG_NOSIGNAL`; fins a 16 `iovec` es fan servir a la pila, més enllà es mouen a la pilota i queden sotmesos al límit `UIO_MAXIOV`. `tcp_send_zc` no té camí de còpia zero a `epoll`, i és igual que `tcp_send`.
- Quan s'activen `fs` i `tcp` simultàniament, `SendFileDriver::send_file_raw` transporta intervals de fitxer mitjançant `sendfile`; si el desplaçament supera el rang representable per `i64`, es retorna error; la longitud es trunca al rang restant representable; les peticions de longitud zero es retornen directament.
- Quan s'activa `ktls`, la implementació d'`AsKtlsFd` d'`EpollSock` informa el resultat en memòria cau de `probe_kernel_tls` a través de `ktls_supported`, i `install_ktls` rebutja els mànecs no de flux mitjançant `install_ktls_stream` abans d'instal·lar les claus d'enviament i rebuda; quan la característica no està activa, `AsKtlsFd` és una implementació buida amb els bits de capacitat en fals.

### Transmissió UDP

Cal activar la característica `udp`.

- `EpollDriver` implementa `UdpDriver`: configuració síncrona `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; enviament i rebuda asíncrona `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; camí ràpid no bloquejant `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- El límit per lot és de 64 datagrames. L'enviament/recepció per lot prioritza un sol `recvmmsg` o `sendmmsg` per a tot el lot; si el nucli no ho implementa, es recorre a `recvmsg` o `sendmsg` paquet a paquet.
- `set_gro` configura `UDP_GRO`; `gso_max_seg` fa una configuració exploratòria per detectar el suport de `UDP_SEGMENT` i retorna el límit de càrrega per família d'adreces (IPv4 65507, IPv6 65487); si l'exploració o la reinicialització falla, retorna 1. `udp_send_gso` agrupa fins a 64 segments en un sol `sendmsg` amb `UDP_SEGMENT`.
- L'adreça de destí d'un socket connectat es valida amb el parell en memòria cau d'adopció i `udp_connect`; l'enviament per lot no crida `getpeername` per lot; si l'adreça de destí no coincideix, es rebutja amb `EISCONN`.

### Sockets de domini Unix

Cal activar la característica `uds`.

- `EpollDriver` implementa `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`; admet camins de sistema de fitxers i noms abstractes amb el primer byte NUL.
- `uds_bind` en trobar `EADDRINUSE` primer explora el camí; només les entrades obsoletes que encara són fitxers de socket i rebutgen la connexió s'esborren i es torna a provar; els escoltadors actius i els fitxers regulars es mantenen com estan.

### Operacions de fitxers

Cal activar la característica `fs`.

- `EpollFile` ofereix `raw_fd`, `AsRawFd` i `Debug`. Després de tancar, `raw_fd` retorna `-1`.
- `EpollDriver` implementa `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` per defecte, i `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` admet `O_DIRECT` i l'avers d'apagar la memòria cau; la lectura/escriptura posicionada usa `pread` i `pwrite` sense moure el cursor compartit del fitxer; a `file_sync`, `SyncMode::Data` i `Barrier` segueixen `fdatasync` i `Full` segueix `fsync`.
- `EpollDriver` implementa `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` i `fs_set_time`.

### Senyals

Cal activar la característica `signal`.

- `EpollDriver` implementa `SignalDriver`; `Cap::signal` és `POSIX_SUPPORTED`, i ofereix `signal_open`, `signal_next` i `signal_close`; la manilla de senyal és `hio_linux_sys::signal::LinuxSignal`, i comparteix el registre de senyals de nivell de procés i el processador amb el backend `io_uring`.
- L'estat de disposició es desa en memòria cau al controlador; `signal_open` el posa a cert, i `signal_close` i el tancament del bucle l'actualitzen segons l'estat real; els torns sense escoltes no presten l'estat de senyals.

### Compilació entre plataformes

En objectius no Linux, el cos del crate és buit; no existeixen els tipus de controladors, xarxa, fitxers ni senyals. Per tant, els espais de treball superiors poden completar la compilació i les comprovacions entre plataformes en entorns com macOS o Windows.
