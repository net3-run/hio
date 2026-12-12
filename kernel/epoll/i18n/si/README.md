# hio_epoll

hio runtime එකේ Linux ready-type backend එක. එය single `epoll` descriptor එකකින් single-core event loop එක run කරලා, cross-thread wakeup, topology සහ clock, socket readiness management, TCP, UDP, Unix domain sockets, file operations, signal listening සහ `sendfile` sending provide කරලා.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) මේ crate එක direct විදිහට use කරන්නත්, auto mode එකේ kernel `io_uring` support කරන්නේ නැති විට (5.1 ට වඩා අඩු) හෝ container permissions limit වුණා වෙලා නම් මේ crate එකේ fall back කරන්නත් පුළුවන්. දෙකම same public types සහ [hio_trait](https://docs.rs/hio_trait) driver contract share කරලා, upper-layer protocols actual backend එක දැනගන්න අවශ්‍ය නෑ.

`epoll` regular files drive කරන්න බැහැ; disk-related calls on-demand start වෙන shared disk pool thread එකට hand off කරලා, completion events wake-up එක්ක event loop එකට ආපු එනවා.

## ප්‍රධාන ලක්ෂණ

- Single descriptor event loop: `epoll_create1` loop එක create කරලා, `epoll_pwait2` nanosecond timeout එකකින් readiness events harvest කරලා (old kernels වල ceil-to-millisecond `epoll_wait` එකට fall back), single round එකේ events 128 දක්වා, idle reclaim කරපු ඊටපස්සේ slots 32 retain කරලා.
- Edge-trigger: socket adopt කරන විට read interest `EPOLLIN | EPOLLET | EPOLLRDHUP` එක register කරනවා, read-side edge එක real state transitions විතරයි report කරලා; `HIO_EPOLL_ET=0` loop create කරන විට level-triggered එකට fall back කරන්න පුළුවන්. `EPOLLOUT` level-triggered විදියට hold කරලා, writer parked විට විතරයි arm කරලා, almost-always-true writable state එක loop එක sleep කරන්න බැරි වෙද්දුවෙන් වැළකෙන්න. Per-socket kernel register කරපු interest pattern එක record කරලා, pattern එක වෙනස් වුණා විට විතරයි `EPOLL_CTL_MOD` එක send කරලා; modify fail වුණා වෙලා නම් cached readiness bits clear කරලා error එක next wait එකට hand off කරනවා, readiness විදියට consider කරන්නේ නෑ.
- Read-side readiness cache gating: read එක buffer capacity එකට වඩා කුඩා නම් socket එක drain වුණා prove කරලා, `RD_READY` / `RD_ASSUMED` clear කරලා, next receive එක `epoll_pwait2` එකේ park වෙනවා; full window read වුණා නම් cache bits retain කරලා, edge-triggered kernel එක same readable state එකට duplicate report කරන්නේ නෑ, cache bits next receive එක kernel එකට direct enter කරලා permanent parking වෙන්න වළක්වා. Zero-byte results (peer half-close) ඔක්කොටම cache bits retain කරලා, subsequent reads 0 return කරලා. Module docs එකේ "drain කරන්නේ `EAGAIN` එකට හෝ full window retain" invariant එක document කරලා තියෙනවා.
- Readiness cache සහ generation verification: handles shared engine එකේ [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock` wrap කරලා, direct `Rc<SockReady>` hold කරලා, hot path එකේ cache bits read කරලා, driver borrow කරන්නේ නෑ table lookup කරන්නේ නෑ; `SockReadyTable` per-slot `ReadyKey` generation validate කරලා, late kernel events freed or reused slots hit වෙන්නේ නෑ.
- Half-close සහ stale error isolation: `EPOLLRDHUP` `RD_EOF` විදියට record කරලා, peer write-side close වුණා විතරයි indicate කරලා, write wait wake කරන්නේ නෑ; `WouldBlock` encounter වුණා වෙලා නම් cache bits සහ stale `RD_ERR` clear කරලා, still present errors next `EPOLLERR` එකෙන් report වෙනවා.
- Signal-free sending: `send` paths ඔක්කොම `MSG_NOSIGNAL` එක්ක uniform, peer reset error විදියට return කරලා, `SIGPIPE` generate කරන්නේ නෑ.
- Socket busy-polling: `DriverCfg.net_busy_poll_us` zero නැති විට, adopted sockets (`sock_from_std_tcp` / `sock_from_std_udp` ඔක්කොම) එක වෙලාවක `SO_BUSY_POLL` set කරලා, calling thread එකේ current core එකට අනුව `SO_INCOMING_CPU` set කරලා, network stack එක මේ socket එකේ receive soft-interrupt එක same core එකේ hold කරනවා. Kernel එක options ඕනෑම එකක් support කරන්නේ නැති වෙලා නම් හෝ reject කරලා නම් default interrupt path එක hold කරලා, adoption එක success.
- Cross-thread wakeup: `EpollWake` `eventfd` එකකින් සහ shared `AwakeFlag` එකකින් compose වෙනවා. Target loop running විට flag එක විතරයි set කරලා, target sleep වෙන්න මත්තේ විට counter එකට write කරනවා; loop close වුණා ඊටපස්සේ wakeup no-op.
- Clean round zero-borrow: signal arming state `EpollDriver` එකේ cached, no listener වුණා නම් whole round එක signal state borrow skip කරලා; thread-local deferred-release queues 4 සිට first empty check කරලා, empty round එකේ weak-reference downgrade කරන්නේ නෑ queue borrow කරන්නේ නෑ.
- Generation slot table reuse: directory / process / raw descriptor watchers සහ mount watchers slots [hio_slab](https://docs.rs/hio_slab) `GenSlab` එකෙන් maintain කරලා, index සහ generation එකෙන් O(1) locate කරලා, late kernel events freed or reused slots hit වෙන්නේ නෑ.
- Shared base reuse: [hio_posix](https://docs.rs/hio_posix) file thread pool සහ socket helpers provide කරලා, [hio_linux_sys](https://docs.rs/hio_linux_sys) topology, clock, signal engine, batch directory scanning, process spawning, shared memory, file watching සහ raw descriptor polling provide කරලා, Linux backends 2 දෙකම same implementation share කරනවා.
- In-kernel zero-copy: `fs` සහ `tcp` දෙකම enable කරපු විට `SendFileDriver` implement කරලා, `libc::sendfile` හරහා file ranges stream sockets එකට send කරනවා, single call එකේ max 1 MiB, send buffer full වුණා විට writable readiness එකේ park වෙලා resume කරනවා.
- Synchronous destruction: `EpollSock` `Drop` calling thread එකේ cancel-safe විදියට interest unregister කරලා, slot return කරලා, descriptor close කරලා, parked tasks wake කරනවා; `EpollFile` `Rc<OwnedFd>` එකකින් descriptor share කරලා, in-flight operations each clone hold කරලා, last holder close කරනවා. Upper layer default `sock_drop` / `file_drop` හරහා handles direct drop කරලා, release task dispatch කරන්නේ නෑ.
- ඔස්තොගෝනල් විශේෂත්ව කැබලි: `net`、`tcp`、`udp`、`uds`、`fs`、`ktls`、`signal`、`shm`、`proc`、`tty`、`watch` එකින් එක දර්ගාගත, අවශ්‍යතාව අනුව සම්බන්ධ මූලික ක්‍රියාවලි හඳුන්වා දෙනු ලැබේ; අ-ලිනක්ස් මාතෘකා තවමත් සංයෝජනය කළ හැක.

## Feature Gating

| Feature නම     | Transitive enable | New capabilities                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| පෙරනිමි හිස් විශේෂාංග | කිසිවක් නැත       | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | `hio_posix/net`、`hio_reactor/net`、`hio_buf` | `UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`、සොකට් සූදානම් තත්ත්වය සහ `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`、`hio_posix/tcp`、`hio_reactor/tcp` | `TcpDriver` පිළිවෙල, වෙක්ටර් ආහාර/ප්‍රචාරණ I/O, ස්වයං අභිවෘත්තක ප්‍රමාණ ශ්‍රේණි අනුව අරභු කැබලි භාවිතා කරන හොස්ටිං ලැබෙන ධාවන                                  |
| `udp`      | `net`、`hio_posix/udp`、`hio_reactor/udp` | `UdpDriver` පිළිවෙල, පැකට් 64 ස්පන්දිත ආහාර/ප්‍රචාරණය, ECN ආහාර/ප්‍රචාරණය සහ ඛන්ඩිත ධාවනය                                          |
| `uds`      | `net`、`hio_posix/uds`、`hio_reactor/uds` | `UdsDriver` පිළිවෙල, මාර්ග සහ අපූරු නාමකෝෂ සොකට්                                                 |
| `fs`       | `hio_posix/fs`、`hio_linux_sys/fs`、`hio_fsblock` | `EpollFile`、`FsDriver`、`FsExtDriver`, පොදු [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) එන්ජින්                              |
| `ktls`     | `hio_linux_sys/ktls` | `tcp` සමඟ විවෘත කළ විට `EpollSock` `AsKtlsFd` පිළිවෙල කරයි: `ktls_supported` අනාවරණ ප්‍රතිඵල වාර්තා කරයි, `install_ktls` `install_ktls_stream` හරහා ආහාර/ප්‍රචාරණ යතුරු ස්ථාපනය කරයි |
| `signal`   | `hio_posix/signal`、`hio_linux_sys/signal` | `SignalDriver`, සංඥා හැන්ඩ්ල් hio_linux_sys හි `LinuxSignal` වේ                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` සහ `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`、`proc_spawn` සහ `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` සහ `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`、නිවේදී ගලනය、ක්‍රියාවලිය විරාමයට අභියන්තය、මූලික විවරණක ඉල්ලීම් සහ බන්ධන පෙළලි නිවේදී `EpollMountWatch`            |

`fs` සහ `tcp` දෙකම enable කරපු විට, `EpollDriver` `SendFileDriver` implement කරනවා.

## File Layout

- `src/lib.rs`: module organization, feature gating සහ crate root public exports.
- `src/epoll/`: `EpollPlatform`、`EpollDriver`、`epoll` සිද්ධි චක්‍රය、පොදු සූදානම් තත්ත්වය `ReactorInner`、සහායුස ඉවත් කිරීම සහ `hio_slab::DeferQueue` ප්‍රමාදිත කොටු (ලේඛන ඉල්ලීම් වෙනස්වීම、සොකට්/සවාරි මුක්තිය).
- `src/wake.rs`: `eventfd` සහ `AwakeFlag` එකෙන් composed `EpollWake`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` implementation, `NetDriver` / `NetStdDriver` shared engine එකට forwarding, සහ read-side readiness cache gating (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` forwarding සහ `StreamVecHost` `MSG_NOSIGNAL` scatter send.
- `src/udp.rs`: `UdpDriver` forwarding සහ `UdpBatchHost` per-packet fallback.
- `src/uds.rs`: `UdsDriver` forwarding; path සහ abstract namespace shared engine එකෙන් encode කරනවා.
- `src/fs.rs`: opaque `EpollFile` handles, `FsBlockHost` binding සහ `FsDriver` forwarding; generic operations `hio_fsblock::op` එකෙන් provide කරනවා.
- `src/fs_ext.rs`: `FsExtDriver`, scatter-gather I/O, range locks, links සහ timestamps.
- `src/fs_bulk.rs`: hio_linux_sys batch directory scanning සහ volume info queries disk pool එකට execute කරලා hand off කරනවා.
- `src/signal.rs`: `SignalDriver`, hio_linux_sys process-level signal registry එකට connect කරනවා.
- `src/watch.rs`: `WatchDriver` සහ `GenSlab`-based token slot table; directory, process exit සහ raw descriptor waiting.
- `src/mount.rs`: mount table watching `EpollMountWatch` සහ `GenSlab`-based wait slot table.
- `src/proc.rs`: `ProcSpawnDriver`, hio_linux_sys process spawning implementation එකට bind කරනවා.
- `src/shm.rs`: `ShmDriver` සහ `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, `libc::sendfile` හරහා file ranges move කරනවා.
- `src/net_ext.rs`: `NetExtDriver` socket tuning සහ native handle export.
- `src/uds_pass.rs`: multi-descriptor passing, `MAX_PASS_FD` සහ send/receive helpers shared engine එකෙන්.
- `src/tty.rs`: terminal raw mode සහ size read/write.
- `tests/unit/`: `net.rs`、`mount.rs`、`watch.rs` සහ `epoll.rs` සූදානම් දර්ගා、ස්ලෝට් වගු සහ ප්‍රමාදිත කොටු පවතී; අන්තර්ගත පරීක්ෂණ `tests/` මූල පැතිකඩේ පිහිටා ඇත.
- Topology සහ clock hio_linux_sys එකෙන් provide කරනවා, මේ crate එක duplicate export කරන්නේ නෑ.

## Usage සහ Interface

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Other threads `EpollWake` clone කරලා `wake` call කරන්න පුළුවන්.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Base Driver සහ Cross-thread Wakeup

- `EpollPlatform` `Platform` implement කරනවා: `probe_topo` hio_linux_sys `LinuxTopo` return කරලා, `new_driver` current thread එකට bound `Rc<EpollDriver>` එකකුත් cross-thread clone කරන්න පුළුවන් `EpollWake` එකකුත් create කරනවා. `EpollDriver::new` private, construction all through මේ entry point එකෙන්.
- `EpollDriver` `IoDriver` implement කරනවා: `flush_submit` (ready model එකේ submission queue නැහැ, current round එකේ locked signal delivery count return කරනවා), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (`epoll` descriptor return කරනවා) සහ `local_wake`.
- `EpollDriver::cfg()` construction විට `DriverCfg` return කරනවා; `register_aux_drain` weak-reference auxiliary drain hook register කරනවා; `fs` enable කරපු ඊටපස්සේ, `fs_pool_started` සහ `fs_pool` මේ loop එකේ disk pool report කරලා start කරනවා.
- `EpollWake` `RemoteWake` implement කරනවා, `wake` arbitrary thread එකක call කරන්න පුළුවන්. Handles `new_driver` එකෙන් generate කරලා, clones same `eventfd` share කරනවා; loop close වුණා ඊටපස්සේ calls no-op වෙනවා.
- `hio_posix::aux::AuxDrain::drain` current round එකේ processed entry count return කරනවා. `submit_wait` sleep කට පෙර සහ return කුරු වුණා ඊටපස්සේ registered sources drain කරනවා, core threads push කරපු entries timers wait කරන්නේ නෑ.

### Topology සහ Clock

- hio_linux_sys `LinuxTopo` `Topology` implement කරනවා, allowed logical CPUs read කරලා `pin_current`, `pin_verify` core-pinning provide කරනවා.
- hio_linux_sys `LinuxClock` `Clock` implement කරනවා, `now_ns` monotonic clock read කරනවා; `mono_now_ns` same clock එකේ nanosecond timestamp return කරනවා.
- `platform::IS_NATIVE` current build එක Linux platform එකට target වෙනවාද කියලා indicate කරනවා.

### Sockets සහ Buffers

`net` feature enable වෙන්න අවශ්‍යයි.

- `UnboundSock` any loop එකට belong කරන්නේ නැති descriptor wrap කරනවා, `AsRawFd` සහ `AsFd` implement කරනවා, `domain`, `sock_type` protocol family සහ type බැලුන්න, target core එකට by-value migrate කරනවා.
- `EpollSock` loop එකට adopted socket එකක්, `raw_fd`, `domain`, `sock_type` සහ `AsRawFd` provide කරනවා. මේ type එක cross-thread නෑ; close වුණා ඊටපස්සේ `raw_fd` `-1` return කරනවා.
- `EpollBufPool` සහ `EpollManagedBuf` [hio_buf](https://docs.rs/hio_buf) එකේ `ManagedBufPool` සහ `ManagedBuf` type aliases, backends අතර සමාන implementation share කරනවා.
- `EpollDriver` `NetDriver` implement කරනවා: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` සහ default `sock_drop`; additionally `NetStdDriver` implement කරලා, `sock_from_std_tcp` සහ `sock_from_std_udp` provide කරනවා.
- New descriptors all non-blocking සහ `FD_CLOEXEC` set කරලා, `SockCfg` අනුව address reuse, send/receive buffer, `IPV6_V6ONLY` ආදී options apply කරනවා.

### TCP සහ File Sending

`tcp` feature enable වෙන්න අවශ්‍යයි.

- `EpollDriver` `TcpDriver` implement කරනවා: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` සහ `tcp_shutdown`.
- `tcp_connect_with` first normal connection complete කරලා then first packet send කරනවා; async connection writable readiness signal ලෙස, `SO_ERROR` success rejection වෙන් කරලා.
- `tcp_recv_managed` kernel-delivered read readiness විතරයි accept කරලා, per-socket 3-bit adaptive size-class (K1/K2/K4/K16/K64, initial K4) pool blocks lease කරනවා: block capacity full read වුණා විට upgrade කරලා, consecutive short reads වුණා විට downgrade කරලා, `EAGAIN` current tier hold කරනවා. Hot path `FIONREAD` call කරන්නේ නෑ, `MSG_PEEK` stale edge verification අවශ්‍ය නෑ; `FIONREAD` `NetExtDriver::sock_fionread` public capability query interface ලෙස විතරයි remain කරනවා.
- Vector receive `readv` use කරලා, vector send `MSG_NOSIGNAL` එක්ක `sendmsg` use කරනවා, `iovec` 16 දක්වා stack එකේ, ඊට වැඩි විට heap එකට move කරලා `UIO_MAXIOV` limit එකට subject. `tcp_send_zc` `epoll` එකේ zero-copy path නෑ, `tcp_send` එකට සමාන.
- `fs` සහ `tcp` දෙකම enable කරපු විට, `SendFileDriver::send_file_raw` `sendfile` හරහා file ranges move කරනවා; offset `i64` representable range එක ඔයාට වැඩි විට error, length remaining representable range එකට truncate කරනවා, zero-length requests direct return.
- `ktls` විවෘත කළ පසු、`EpollSock` හි `AsKtlsFd` පිළිවෙල `ktls_supported` මගින් `probe_kernel_tls` හි ශේඛරගත ප්‍රතිඵල වාර්තා කරයි、`install_ktls` `install_ktls_stream` හරහා අ-ප්‍රවාහ හැන්ඩ්ල් ප්‍රතික්ෂේප කර ආහාර/ප්‍රචාරණ යතුරු ස්ථාපනය කරයි; එම විශේෂත්වය විවෘත නොකළ විට `AsKtlsFd` ශුන්‍ය පිළිවෙලකි、සම්භාවීතා පිටත අසත්‍යයි.

### UDP Transfer

`udp` feature enable වෙන්න අවශ්‍යයි.

- `EpollDriver` `UdpDriver` පිළිවෙල කරයි: සමකාලීන සැකසුම් `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`; අසමකාලීන ආහාර/ප්‍රචාරණ `udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`; අ-අවහිර ඉක්මන් මාර්ග `try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`.
- Per-batch limit datagrams 64. Batch I/O first `recvmmsg`, `sendmmsg` single call එකකින් whole batch complete කරලා, kernel support නැති විට per-packet `recvmsg`, `sendmsg` fall back කරනවා.
- `set_gro` `UDP_GRO` set කරනවා; `gso_max_seg` single probe set එකකින් `UDP_SEGMENT` support detect කරලා, address family අනුව payload limits return කරනවා (IPv4 65507, IPv6 65487), probe fail හෝ reset fail විට 1 return කරනවා; `udp_send_gso` max 64 segments single `UDP_SEGMENT` එක්ක `sendmsg` එකකට merge කරනවා.
- Connected sockets destination addresses adoption සහ `udp_connect` cached peer වලින් validate කරලා, batch send per-batch `getpeername` call කරන්නේ නෑ; destination address mismatch වුණා විට `EISCONN` ලෙස reject කරනවා.

### Unix Domain Sockets

`uds` feature enable වෙන්න අවශ්‍යයි.

- `EpollDriver` `UdsDriver` implement කරනවා: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` සහ `uds_shutdown`, filesystem paths සහ first byte NUL abstract names support කරනවා.
- `uds_bind` `EADDRINUSE` encounter වුණා විට first probe කරනවා; still socket file විදියට තියෙන connection-refused stale entries විතරයි delete කරලා retry, active listeners සහ regular files unchanged.

### File Operations

`fs` feature enable වෙන්න අවශ්‍යයි.

- `EpollFile` `raw_fd`, `AsRawFd` සහ `Debug` provide කරනවා. Close වුණා ඊටපස්සේ `raw_fd` `-1` return කරනවා.
- `EpollDriver` `FsDriver` implement කරනවා: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, සහ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` `O_DIRECT` සහ cache-close hints support කරනවා; positioned I/O `pread` සහ `pwrite` use කරලා, shared file cursor move කරන්නේ නෑ; `file_sync` `SyncMode::Data` සහ `Barrier` `fdatasync` වලා, `Full` `fsync` වලා.
- `EpollDriver` `FsExtDriver` implement කරනවා: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` සහ `fs_set_time`.

### Signals

`signal` feature enable වෙන්න අවශ්‍යයි.

- `EpollDriver` `SignalDriver` implement කරනවා, `Cap::signal` `POSIX_SUPPORTED`, `signal_open`, `signal_next` සහ `signal_close` provide කරනවා; signal handles `hio_linux_sys::signal::LinuxSignal`, `io_uring` backend එකේ shared process-level signal registration සහ handlers එකම.
- Arming state driver එකේ cached, `signal_open` true set කරලා, `signal_close` සහ loop close විට real state refresh කරනවා; no listeners rounds signal state borrow කරන්නේ නෑ.

### බහු-ප්ලැට්‍ෆොර්ම ව්‍යුහය

Non-Linux targets වල crate body එක empty, driver, network, file, signal types නෑ. Upper workspaces macOS, Windows ආදී environments වල cross-platform compilation සහ checks complete කරන්න පුළුවන්.
