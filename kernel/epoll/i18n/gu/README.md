# hio_epoll

hio runtime માટે Linux ready-type backend. તે એકમાત્ર `epoll` descriptor પર single-core event loop ધરાવે છે, cross-thread wakeup, topology અને clock, socket readiness management, TCP, UDP, Unix domain socket, file operations, signal monitoring અને `sendfile` transfer પ્રદાન કરે છે.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) માનંતે આ crate સીધું વાપરી શકાય છે, અથવા automatic mode માં kernel `io_uring` support કરતું ન હોય (દા.ત. 5.1 થી નીચે) અથવા container permissions limited હોય ત્યારે આ crate પર fallback કરી શકાય છે. બંને એ જ public types અને [hio_trait](https://docs.rs/hio_trait) driver contract share કરે છે, upper-layer protocol actual backend ને ઓળખતું નથી.

`epoll` regular files દ્વારા driven થઈ શકતું નથી, disk-related calls on-demand start થતા shared disk pool thread પર hand-off થાય છે, completion events wakeup સાથે event loop માં પાછા આવે છે.

## મુખ્ય લક્ષણો

- Single-descriptor event loop: `epoll_create1` લૂપ create કરે છે, `epoll_pwait2` નેનોસેકન્ડ timeout સાથે readiness collect કરે છે (પૂર્વ kernel માં ceiling-મિલિસેકન્ડ `epoll_wait` પર fallback), એક round માં 128 events સુધી, idle reclaim પછી 32 slots preserve કરે છે.
- Edge-triggered: socket adoption વખતે એકવાર `EPOLLIN | EPOLLET | EPOLLRDHUP` read interest register થાય છે, read-side edge ફક્ત real state transition report કરે છે; `HIO_EPOLL_ET=0` loop creation વખતે level-triggered પર fallback કરી શકે છે. `EPOLLOUT` level-triggered રહે છે અને ફક્ત writer parked હોય ત્યારે equip થાય છે, almost-always-true writable state loop ને non-sleepable બનવાથી રોકે છે. દરેક socket માટે kernel દ્વારા registered interest pattern નો record રાખવામાં આવે છે, ફક્ત pattern change વખતે `EPOLL_CTL_MOD` મોકલવામાં આવે છે; modification failure cached readiness bits clear કરે છે અને error next wait ને સોંપે છે, ક્યારેય readiness તરીકે handle નથી કરવામાં.
- Read-side readiness cache gating: એક read buffer capacity થી ઓછું return કરે ત્યારે socket drain થઈ ગયું તે દર્શાય છે, તાબાદ `RD_READY` / `RD_ASSUMED` clear થાય છે, next receive `epoll_pwait2` પર park થાય છે; full window read થાય ત્યારે cache bit preserve થાય છે, edge-triggered kernel same readable state માટે ફરી report કરતું નથી, cache bit ને next receive kernel માં સીધું પ્રવેશ કરાવે છે અને permanently park થતું નથી. Zero-byte result (peer half-close) માં પણ cache bit preserve થાય છે, subsequent reads સીધા 0 return કરે છે. Module documentation આ "drain to `EAGAIN` અથવા full window preserve" invariant નો ઉલ્લેખ કરે છે.
- Readiness cache અને generation validation: handle shared engine ના [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock` wrap કરે છે, directly `Rc<SockReady>` ધરાવે છે, hot path cache bits વાંચે છે, driver નો borrow નથી અને table lookup નથી; `SockReadyTable` દરેક slot માટે `ReadyKey` generation validate કરે છે, delayed kernel events released અથવા reused slot પર hit થતી નથી.
- Half-close અને stale error isolation: `EPOLLRDHUP` ને `RD_EOF` તરીકે record થાય છે, ફક્ત peer ની write-side close દર્શાવે છે, write wait ને wake નથી કરતું; `WouldBlock` મળતા cache bits અને stale `RD_ERR` clear થાય છે, હજી existing error next `EPOLLERR` દ્વારા report થાય છે.
- Signal-free sending: `send` path unified રીતે `MSG_NOSIGNAL` સાથે, peer reset error તરીકે return થાય છે, `SIGPIPE` ઉત્પન્ન થતું નથી.
- Socket busy-polling: `DriverCfg.net_busy_poll_us` non-zero હોય ત્યારે, adopted sockets (including `sock_from_std_tcp` / `sock_from_std_udp`) માટે એકવાર `SO_BUSY_POLL` set થાય છે, અને calling thread ના current core પર `SO_INCOMING_CPU` set થાય છે, network stack ને તે socket ના receive softirq ને same core પર રાખવા માટે. Kernel ને કોઈ પણ option support ન હોય અથવા reject કરે ત્યારે ફક્ત default interrupt path preserve થાય છે, adoption સફળ રહે છે.
- Cross-thread wakeup: `EpollWake` `eventfd` અને shared `AwakeFlag` માંથી બને છે. Target loop running હોય ત્યારે ફક્ત flag set થાય છે, target about-to-sleep વખતે counter write થાય છે; loop close પછી wakeup no-op છે.
- Clean round zero-borrow: Signal arming state `EpollDriver` પર cache થાય છે, no listener હોય ત્યારે entire round signal state borrow skip થાય છે; four thread-local deferred-release queues first empty-check, empty round માં no weak-ref downgrade અને queue borrow નથી થતું.
- Generation slot table reuse: Directory / process / raw descriptor listeners અને mount listener ના slots [hio_slab](https://docs.rs/hio_slab) ના `GenSlab` દ્વારા maintain થાય છે, index અને generation પર O(1) locate, delayed kernel events released અથવા reused slot પર hit થતી નથી.
- Shared foundation reuse: [hio_posix](https://docs.rs/hio_posix) file thread pool અને socket helpers પ્રદાન કરે છે, [hio_linux_sys](https://docs.rs/hio_linux_sys) topology, clock, signal engine, batch directory scan, process spawn, shared memory, file watching અને raw descriptor polling પ્રદાન કરે છે, બંને Linux backends એ જ implementation share કરે છે.
- Kernel zero-copy: `fs` અને `tcp` સાથે enable થાય ત્યારે `SendFileDriver` implement થાય છે, `libc::sendfile` દ્વારા file range streaming socket માં push કરે છે, single call માં 1 MiB સુધી, send buffer full હોય ત્યારે writable readiness પર park થઈને resume કરે છે.
- Synchronous destruction: `EpollSock` નું `Drop` calling thread પર cancellation-safe રીતે interest deregister, slot return, descriptor close અને parked task wake કરે છે; `EpollFile` `Rc<OwnedFd>` દ્વારા descriptor share કરે છે, in-flight operations દરેક clone ધરાવે છે, last holder close કરે છે. Upper-layer default `sock_drop` / `file_drop` દ્વારા handle directly discard કરે છે, release માં task dispatch નથી થતું.
- ઑર્થોગોનલ ફીચર સ્લાઇસો: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` દરેક અલગથી ગેટેડ છે અને જરૂર મુજબ સંબંધિત પ્રિમિટિવ્ઝ ઉમેરાય છે; નોન-Linux ટાર્ગેટ્સ પર પણ કમ્પાઇલ થઈ શકે છે。

## Feature gating

| Feature નામ     | સહ-activate | Nવા capability                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Default (ખાલી feature) | નથી | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | `hio_posix/net`、`hio_reactor/net`、`hio_buf` | `UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`、સોકેટ રેડીનેસ સ્થિતિ અને `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`、`hio_posix/tcp`、`hio_reactor/tcp` | `TcpDriver` અમલીકરણ、વેક્ટરાઇઝ્ડ ટ્રાન્સમિશન/પ્રાપ્તિ、અનુકૂલનાત્મક કદ-વર્ગો મુજબ બ્લૉક લીઝ લઈને મેનેજ થતી પૅકેટ પ્રાપ્તિ                                  |
| `udp`      | `net`、`hio_posix/udp`、`hio_reactor/udp` | `UdpDriver` અમલીકરણ、64-પૅકેટ બૅચ ટ્રાન્સમિશન/પ્રાપ્તિ、ECN ટ્રાન્સમિશન/પ્રાપ્તિ અને સેગમેન્ટેડ ટ્રાન્સમિશન                                          |
| `uds`      | `net`、`hio_posix/uds`、`hio_reactor/uds` | `UdsDriver` અમલીકરણ、પાથ અને ઍબ્સ્ટ્રૅક્ટ નેમસ્પેસ સોકેટ્સ                                                 |
| `fs`       | `hio_posix/fs`、`hio_linux_sys/fs`、`hio_fsblock` | `EpollFile`、`FsDriver`、`FsExtDriver`，શેર્ડ [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) એન્જિન                              |
| `ktls`     | `hio_linux_sys/ktls` | `tcp` પણ સક્ષમ હોય ત્યારે `EpollSock` માટે `AsKtlsFd` અમલીકરણ：`ktls_supported` પ્રોબ પરિણામ જણાવે છે，`install_ktls` `install_ktls_stream` દ્વારા ટ્રાન્સમિટ/રિસીવ કીઝ ઇન્સ્ટોલ કરે છે |
| `signal`   | `hio_posix/signal`、`hio_linux_sys/signal` | `SignalDriver`，સિગ્નલ હૅન્ડલ hio_linux_sys નું `LinuxSignal` છે                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` અને `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`、`proc_spawn` અને `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` અને `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`、ડિરેક્ટરી વૉચિંગ、પ્રોસેસ એગ્ઝિટની પ્રતીક્ષા、રૉ ડિસ્ક્રિપ્ટરની પ્રતીક્ષા અને માઉન્ટ ટેબલ વૉચિંગ `EpollMountWatch`            |

`fs` અને `tcp` સાથે enable થાય ત્યારે, `EpollDriver` additionally `SendFileDriver` implement કરે છે.

## File layout

- `src/lib.rs`: Module organization, feature gating અને crate root public exports.
- `src/epoll/`：`EpollPlatform`、`EpollDriver`、`epoll` ઇવેન્ટ લૂપ、શેર્ડ રેડીનેસ સ્થિતિ `ReactorInner`、સહાયક ડ્રેનિંગ અને `hio_slab::DeferQueue` ડિફર્ડ ક્યૂ（રાઇટ-ઇન્ટરેસ્ટ ફેરફારો、સોકેટ/લિસનર મુક્તિ）。
- `src/wake.rs`: `eventfd` અને `AwakeFlag` માંથી બનેલો `EpollWake`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` implementation, `NetDriver` / `NetStdDriver` shared engine પ્રમાણે forwarding, અને read-side readiness cache gating (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` forwarding અને `StreamVecHost` નું `MSG_NOSIGNAL` scatter sending.
- `src/udp.rs`: `UdpDriver` forwarding અને `UdpBatchHost` નો per-packet fallback.
- `src/uds.rs`: `UdsDriver` forwarding; path અને abstract namespace shared engine દ્વારા encode થાય છે.
- `src/fs.rs`: Opaque `EpollFile` handle, `FsBlockHost` binding અને `FsDriver` forwarding; general operations `hio_fsblock::op` દ્વારા પ્રદાન થાય છે.
- `src/fs_ext.rs`: `FsExtDriver`, scattered/gathered I/O, range locking, symlinks અને timestamps.
- `src/fs_bulk.rs`: hio_linux_sys નું batch directory scan અને volume query disk pool પર execute કરાવે છે.
- `src/signal.rs`: `SignalDriver`, hio_linux_sys ના process-level signal registry ને connect કરે છે.
- `src/watch.rs`: `WatchDriver` અને `GenSlab`-based token slot table; directory, process exit અને raw descriptor wait.
- `src/mount.rs`: Mount table watching `EpollMountWatch` અને `GenSlab`-based wait slot table.
- `src/proc.rs`: `ProcSpawnDriver`, hio_linux_sys ના process spawn implementation બાંધે છે.
- `src/shm.rs`: `ShmDriver` અને `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, `libc::sendfile` દ્વારા file range move કરે છે.
- `src/net_ext.rs`: `NetExtDriver` નું socket tuning અને native handle export.
- `src/uds_pass.rs`: Multi-descriptor passing, `MAX_PASS_FD` અને I/O helpers shared engine માંથી.
- `src/tty.rs`: Terminal raw mode અને size I/O.
- `tests/unit/`：`net.rs`、`mount.rs`、`watch.rs` અને `epoll.rs` રેડીનેસ ગેટિંગ、સ્લોટ ટેબલ્સ અને ડિફર્ડ ક્યૂઝને આવરી લે છે；ઇન્ટિગ્રેશન ટેસ્ટ્સ `tests/` રૂટ ડિરેક્ટરીમાં છે。
- Topology અને clock hio_linux_sys દ્વારા પ્રદાન થાય છે, આ crate ફરી export નથી કરતું.

## Usage અને interface

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // અન્ય thread માં `EpollWake` clone કરી `wake` કૉલ કરી શકાય છે.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Foundation driver અને cross-thread wakeup

- `EpollPlatform` `Platform` implement કરે છે: `probe_topo` hio_linux_sys નું `LinuxTopo` return કરે છે, `new_driver` current thread ને bound `Rc<EpollDriver>` અને cross-thread clonable `EpollWake` create કરે છે. `EpollDriver::new` private છે, construction unified રીતે આ entry થી થાય છે.
- `EpollDriver` `IoDriver` implement કરે છે: `flush_submit` (ready model માં submit queue નથી, current round માં locked signal delivery count return કરે છે), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (`epoll` descriptor return કરે છે) અને `local_wake`.
- `EpollDriver::cfg()` construction વખતે નું `DriverCfg` return કરે છે; `register_aux_drain` weak-ref auxiliary drain hook register કરે છે; `fs` enable પછી, `fs_pool_started` અને `fs_pool` આ loop નું disk pool report અને start કરે છે.
- `EpollWake` `RemoteWake` implement કરે છે, `wake` કોઈ પણ thread પર કૉલ કરી શકાય છે. Handle `new_driver` દ્વારા generate થાય છે, clone same `eventfd` share કરે છે; loop close પછી calls no-op થાય છે.
- `hio_posix::aux::AuxDrain::drain` current round માં processed entry count return કરે છે. `submit_wait` sleep પહેલાં અને return પછી registered sources દરેક વારે drain કરે છે, core thread દ્વારા push થયેલો entries timer નું રાહ ન લેવાય.

### Topology અને clock

- hio_linux_sys નું `LinuxTopo` `Topology` implement કરે છે, available logical CPUs વાંચે છે અને `pin_current`, `pin_verify` core binding પ્રદાન કરે છે.
- hio_linux_sys નું `LinuxClock` `Clock` implement કરે છે, `now_ns` monotonic clock વાંચે છે; `mono_now_ns` same clock નું નેનોસેકન્ડ timestamp return કરે છે.
- `platform::IS_NATIVE` current build Linux platform માટે છે કે નહીં તે દર્શાવે છે.

### Socket અને buffer

`net` feature enable કરવું પડશે.

- `UnboundSock` અનુબદ્ધ કોઈ loop ના descriptor ને wrap કરે છે, `AsRawFd` અને `AsFd` implement કરે છે, `domain`, `sock_type` દ્વારા protocol family અને type જોઈ શકાય છે, અને by-value target core પર migrate થઈ શકે છે.
- `EpollSock` loop દ્વારા adopted socket છે, `raw_fd`, `domain`, `sock_type` અને `AsRawFd` પ્રદાન કરે છે. આ type cross-thread નથી થઈ શકતું; close પછી `raw_fd` `-1` return કરે છે.
- `EpollBufPool` અને `EpollManagedBuf` [hio_buf](https://docs.rs/hio_buf) માં `ManagedBufPool` અને `ManagedBuf` ના type aliases છે, અન્ય backends સાથે same implementation share કરે છે.
- `EpollDriver` `NetDriver` implement કરે છે: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` અને default `sock_drop`; additionally `NetStdDriver` implement કરે છે, `sock_from_std_tcp` અને `sock_from_std_udp` પ્રદાન કરે છે.
- Nવા descriptors unified રીતે non-blocking અને `FD_CLOEXEC` set થાય છે, અને `SockCfg` પ્રમાણે address reuse, I/O buffer અને `IPV6_V6ONLY` જેવા options apply થાય છે.

### TCP અને file sending

`tcp` feature enable કરવું પડશે.

- `EpollDriver` `TcpDriver` implement કરે છે: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` અને `tcp_shutdown`.
- `tcp_connect_with` first regular connection complete કરી પછી first packet મોકલે છે; async connection writable readiness ને signal તરીકે વાપરે છે, અને `SO_ERROR` દ્વારા success અને rejection વચ્ચે અંતર જોડે છે.
- `tcp_recv_managed` માત્ર કેનલ દ્વારા પૂરા પાડવામાં આવેલું રીડ-રેડીનેસ ક્ષેત્ર સ્વીકારે છે; દરેક સોકેટ માટે 3-બિટ અદાપ્ટિવ સાઇઝ ક્લાસ (K1/K2/K4/K16/K64, પ્રારંભિક K4) નો ઉપયોગ કરીને પૂલ બ્લોક ભાડે લે છે: બ્લોક ક્ષમતા સંપૂર્ણપણે વાંચાય ત્યારે એક સ્તર ઉપર, સીધા ટૂંકા વાંચનો પછી એક સ્તર નીચે, `EAGAIN` વર્તમાન સ્તર જાળવે છે. હોટ પાથ હવે `FIONREAD` કોલ કરતું નથી, અને `MSG_PEEK` વડે પૂર્વ-અવસથા કિનારાઓ ફરી ચકાસવાની પણ જરૂર નથી; `FIONREAD` ફક્ત `NetExtDriver::sock_fionread` પ્રકાશિત ક્ષમતા-પૂછપેછ ઇન્ટરફેસ તરીકે જ રાખવામાં આવે છે.
- Vector receive `readv` વાપરે છે, vector send `MSG_NOSIGNAL` સાથે `sendmsg` વાપરે છે, 16 `iovec` સુધી stack પર, તેથી વધુ heap પર move થાય છે અને `UIO_MAXIOV` થી limit થાય છે. `tcp_send_zc` `epoll` પર zero-copy path નથી, `tcp_send` સમાન છે.
- `fs` અને `tcp` સાથે enable થાય ત્યારે, `SendFileDriver::send_file_raw` `sendfile` દ્વારા file range move કરે છે; offset `i64` representable range થી વધુ હોય ત્યારે error, length remaining representable range પ્રમાણે truncate થાય છે, zero-length request directly return થાય છે.
- `ktls` સક્ષમ કર્યા પછી，`EpollSock`નો `AsKtlsFd` અમલ `ktls_supported` દ્વારા `probe_kernel_tls`નું કૅશ થયેલું પરિણામ જણાવે છે，`install_ktls` `install_ktls_stream` દ્વારા બિન-સ્ટ્રીમ હૅન્ડલ્સને નકાર્યા પછી ટ્રાન્સમિટ/રિસીવ કીઝ ઇન્સ્ટોલ કરે છે；આ ફીચર સક્ષમ ન હોય ત્યારે `AsKtlsFd` ખાલી અમલીકરણ હોય છે અને ક્ષમતા બિટ false હોય છે。

### UDP transfer

`udp` feature enable કરવું પડશે.

- `EpollDriver` `UdpDriver` અમલમાં મૂકે છે：`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok` સિંક્રનસ રીતે ગોઠવે છે；`udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso` અસિંક્રનસ ટ્રાન્સમિશન/પ્રાપ્તિ；`try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso` નોન-બ્લોકિંગ ફાસ્ટ પાથ。
- Single batch upper limit 64 datagrams છે. Batch I/O first `recvmmsg`, `sendmmsg` દ્વારા entire batch complete કરવા પ્રયત્ન કરે છે, kernel માં implement ન હોય ત્યારે per-packet `recvmsg`, `sendmsg` પર fallback થાય છે.
- `set_gro` `UDP_GRO` સેટ કરે છે; `gso_max_seg` એક પ્રયત્ન સેટિંગથી `UDP_SEGMENT` સપોર્ટની પ્રબાહન કરે છે અને ઍડ્રેસ ફેમિલિ મુજબ પેલોડ ઉપરમર્યાદા પાછી લાવે છે (IPv4 65507, IPv6 65487); પ્રબાહન નિષ્ફળતા અથવા રીસેટ નિષ્ફળતા હોય ત્યારે 1 પાછી લાવે છે; `udp_send_gso` વધુમાં વધુ 64 સેગમેન્ટ્સને એક `UDP_SEGMENT` સહિતના `sendmsg` માં જોડે છે.
- Connected socket નું destination address adoption અને `udp_connect` cache કરેલો peer દ્વારા validate થાય છે, batch sending માં per-batch `getpeername` કૉલ નથી થતું; destination address match ન થાય ત્યારે પણ `EISCONN` દ્વારા reject થાય છે.

### Unix domain socket

`uds` feature enable કરવું પડશે.

- `EpollDriver` `UdsDriver` implement કરે છે: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` અને `uds_shutdown`, file system path અને NUL first-byte abstract names support કરે છે.
- `uds_bind` `EADDRINUSE` મળ્યા પછી first path probe કરે છે; ફક્ત હજી socket file હોય અને stale entry connection reject કરતું હોય ત્યારે delete કરીને retry થાય છે, active listener અને regular files unchanged રહે છે.

### File operations

`fs` feature enable કરવું પડશે.

- `EpollFile` `raw_fd`, `AsRawFd` અને `Debug` પ્રદાન કરે છે. Close પછી `raw_fd` `-1` return કરે છે.
- `EpollDriver` `FsDriver` implement કરે છે: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, તથા `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` `O_DIRECT` અને cache-bypass hints support કરે છે; positioned I/O `pread` અને `pwrite` વાપરે છે, shared file cursor move નથી કરતું; `file_sync` માં `SyncMode::Data` અને `Barrier` `fdatasync` વાપરે છે, `Full` `fsync` વાપરે છે.
- `EpollDriver` `FsExtDriver` implement કરે છે: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` અને `fs_set_time`.

### Signals

`signal` feature enable કરવું પડશે.

- `EpollDriver` `SignalDriver` implement કરે છે, `Cap::signal` `POSIX_SUPPORTED` છે, અને `signal_open`, `signal_next` અને `signal_close` પ્રદાન કરે છે; signal handle `hio_linux_sys::signal::LinuxSignal` છે, `io_uring` backend સાથે same process-level signal registration અને handler share કરે છે.
- Arming state driver પર cache થાય છે, `signal_open` true set કરે છે, `signal_close` અને loop close વખતે actual state પ્રમાણે refresh થાય છે; no listener round માં signal state borrow નથી થતું.

### ક્રોસ-પ્લેટફોર્મ બિલ્ડ

Non-Linux targets પર crate body ખાલી છે, driver, network, file અને signal types અસ્તિત્વમાં નથી. Upper-layer workspace આથી macOS, Windows વગેરે environments માં cross-platform compilation અને check complete કરી શકે છે.
