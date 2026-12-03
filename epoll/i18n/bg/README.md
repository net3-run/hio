# hio_epoll

Linux-ready backend for the hio runtime. It hosts a single-core event loop on a single `epoll` descriptor, providing cross-thread wake-up, topology and clock, socket readiness management, TCP, UDP, Unix domain sockets, file operations, signal monitoring, and `sendfile` transmission.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) can use this crate directly, or in automatic mode it can fall back to this crate when the kernel does not support `io_uring` (e.g. below 5.1) or when container permissions are restricted. Both share the same public types and [hio_trait](https://docs.rs/hio_trait) driver contract; upper-layer protocols are unaware of the actual backend.

`epoll` cannot drive regular files; disk-related calls are delegated to on-demand shared disk-pool threads, and completion events return to the event loop via wake-up.

## Core features

- Single-descriptor event loop: `epoll_create1` creates the loop; `epoll_pwait2` harvests readiness with a nanosecond timeout (older kernels fall back to `epoll_wait` with a millisecond-rounded-up timeout). Up to 128 events per round; 32 slots are retained after idle reclaim.
- Edge-triggered: on socket adoption, a one-time `EPOLLIN | EPOLLET | EPOLLRDHUP` read interest is registered; the read-side edge reports only genuine state transitions. `HIO_EPOLL_ET=0` can fall back to level-triggered at loop creation. `EPOLLOUT` remains level-triggered and is armed only when a writer is parked, preventing the near-always-true writable state from keeping the loop awake. Per-socket, the kernel-registered interest pattern is recorded; `EPOLL_CTL_MOD` is issued only when the pattern changes. A failed modification clears cached readiness bits and defers the error to the next wait; it is never treated as ready.
- Read-side readiness-cache gating: a read shorter than buffer capacity proves the socket is drained, immediately clearing `RD_READY` / `RD_ASSUMED`; the next receive parks at `epoll_pwait2`. A full-window read retains the cache bit—the edge-triggered kernel will not re-report the same readable state, and the cache bit lets the next receive go directly into the kernel without permanently parking. Zero-byte results (peer half-close) also retain the cache bit; subsequent reads continue to return 0 directly. The module documents this "drain to `EAGAIN` or retain full window" invariant.
- Readiness cache and generation validation: handles wrap the shared engine's [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock`, holding `Rc<SockReady>` directly. The hot path reads cache bits without borrowing the driver or looking up tables. `SockReadyTable` validates the `ReadyKey` generation per slot, so late kernel events will not hit freed or reused slots.
- Half-close and stale-error isolation: `EPOLLRDHUP` is recorded as `RD_EOF`, indicating only that the peer closed its write side; it does not wake write waiters. On `WouldBlock`, cached bits and stale `RD_ERR` are cleared; errors that still exist are reported by the next `EPOLLERR`.
- Signal-free send: `send` paths uniformly carry `MSG_NOSIGNAL`; peer resets are returned as errors without generating `SIGPIPE`.
- Socket busy-polling: when `DriverCfg.net_busy_poll_us` is non-zero, adopted sockets (including `sock_from_std_tcp` / `sock_from_std_udp`) set `SO_BUSY_POLL` once and set `SO_INCOMING_CPU` to the core of the calling thread, keeping the network stack's receive softirqs on the same core. If the kernel does not support or rejects either option, the default interrupt path is retained and adoption still succeeds.
- Cross-thread wake-up: `EpollWake` consists of an `eventfd` and a shared `AwakeFlag`. While the target loop is running, only the flag is set; the counter is written only when the target is about to sleep. Wake-up after loop closure is a no-op.
- Zero-borrow clean round: signal-arming state is cached on `EpollDriver`; when no listeners exist, the entire round skips signal-state borrowing. The four thread-local deferred-release queues are checked for emptiness first; an empty round performs no weak-reference demotion and takes no queue borrow.
- Generation slot-table reuse: directory / process / raw-descriptor listener and mount-listener slots are maintained by [hio_slab](https://docs.rs/hio_slab)'s `GenSlab`, located by index and generation in O(1); late kernel events will not hit freed or reused slots.
- Shared-foundation reuse: [hio_posix](https://docs.rs/hio_posix) provides file thread pools and socket helpers; [hio_linux_sys](https://docs.rs/hio_linux_sys) provides topology, clock, signal engine, batch directory scanning, process spawning, shared memory, file watching, and raw-descriptor polling. Both Linux backends share the same implementation.
- In-kernel zero-copy: when both `fs` and `tcp` are enabled, `SendFileDriver` is implemented, using `libc::sendfile` to stream file ranges into a socket, up to 1 MiB per call. When the send buffer is full, it parks on writable readiness to resume.
- Synchronous deallocation: `EpollSock`'s `Drop` cancel-safely deregisters interest, returns the slot, closes the descriptor, and wakes parked tasks on the calling thread. `EpollFile` shares the descriptor via `Rc<OwnedFd>`; in-flight operations each hold a clone, and the last holder closes it. Upper layers drop handles directly via default `sock_drop` / `file_drop`; deallocation does not dispatch tasks.
- Ортогонално разделяне на функционалностите: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty` и `watch` се управляват поотделно, а съответните примитиви се включват само при необходимост; компилацията за цели, различни от Linux, остава възможна

## Feature gates

| Feature     | Enables | New capabilities                                                                                          |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Default (empty) | None  | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, състояние на готовност на сокетите и `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | Имплементация на `TcpDriver`, векторно изпращане и получаване, управлявано получаване на пакети с наемане на блокове според адаптивни класове размери |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | Имплементация на `UdpDriver`, групово изпращане и получаване на 64 пакета, изпращане и получаване с ECN и сегментирано изпращане |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | Имплементация на `UdsDriver`, сокети с адресиране чрез път и в абстрактно пространство от имена |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, със споделен механизъм [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) |
| `ktls`     | `hio_linux_sys/ktls` | Когато е включена и функционалността `tcp`, `EpollSock` имплементира `AsKtlsFd`: `ktls_supported` отчита резултата от проверката, а `install_ktls` инсталира ключовете за изпращане и получаване чрез `install_ktls_stream` |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, като манипулаторът на сигнали е `LinuxSignal` от hio_linux_sys |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` и `EpollShm` |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` и `proc_kill` |
| `tty`      | `hio_posix/tty` | `TtyDriver` и `EpollRawGuard` |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, наблюдение на директории, изчакване на приключване на процес, изчакване на сурови дескриптори и наблюдение на таблицата с монтирания чрез `EpollMountWatch` |

When both `fs` and `tcp` are enabled, `EpollDriver` additionally implements `SendFileDriver`.

## File layout

- `src/lib.rs`: module organization, feature gates, and crate-root public exports.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, цикъл на събитията `epoll`, споделено състояние на готовност `ReactorInner`, помощно изпразване и опашка за отложени операции `hio_slab::DeferQueue` (промени в интереса за запис, освобождаване на сокети/слушатели).
- `src/wake.rs`: `EpollWake` composed of `eventfd` and `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` implementation, `NetDriver` / `NetStdDriver` forwarding to the shared engine, and read-side readiness-cache gating (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` forwarding and `StreamVecHost`'s `MSG_NOSIGNAL` scatter send.
- `src/udp.rs`: `UdpDriver` forwarding and `UdpBatchHost`'s per-packet fallback.
- `src/uds.rs`: `UdsDriver` forwarding; filesystem paths and abstract namespace are encoded by the shared engine.
- `src/fs.rs`: opaque `EpollFile` handles, `FsBlockHost` binding, and `FsDriver` forwarding; general operations are provided by `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, scatter-gather I/O, range locks, links, and timestamps.
- `src/fs_bulk.rs`: delegates hio_linux_sys batch directory scanning and volume-info queries to the disk pool.
- `src/signal.rs`: `SignalDriver`, connecting to hio_linux_sys's process-level signal registry.
- `src/watch.rs`: `WatchDriver` and a `GenSlab`-based token slot table; directory, process-exit, and raw-descriptor waiting.
- `src/mount.rs`: mount-table watcher `EpollMountWatch` and a `GenSlab`-based wait slot table.
- `src/proc.rs`: `ProcSpawnDriver`, binding hio_linux_sys's process-spawning implementation.
- `src/shm.rs`: `ShmDriver` and `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, transferring file ranges via `libc::sendfile`.
- `src/net_ext.rs`: `NetExtDriver` socket tuning and native-handle export.
- `src/uds_pass.rs`: multi-descriptor passing; `MAX_PASS_FD` and send/receive helpers come from the shared engine.
- `src/tty.rs`: terminal raw mode and size read/write.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` и `epoll.rs` покриват контрола на готовността, таблиците със слотове и опашката за отложени операции; интеграционните тестове се намират в кореновата директория на `tests/`.
- Topology and clock are provided by hio_linux_sys; this crate does not re-export them.

## Usage and interface

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Other threads can clone EpollWake and then call wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Base driver and cross-thread wake-up

- `EpollPlatform` implements `Platform`: `probe_topo` returns hio_linux_sys's `LinuxTopo`; `new_driver` creates an `Rc<EpollDriver>` bound to the current thread and a cross-thread-clonable `EpollWake`. `EpollDriver::new` is private; construction always goes through this entry point.
- `EpollDriver` implements `IoDriver`: `flush_submit` (the readiness model has no submit queue; returns the number of signal deliveries locked in this round), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (returns the `epoll` descriptor), and `local_wake`.
- `EpollDriver::cfg()` returns the `DriverCfg` from construction; `register_aux_drain` registers a weak-reference auxiliary drain hook. With `fs` enabled, `fs_pool_started` and `fs_pool` report and start this loop's disk pool respectively.
- `EpollWake` implements `RemoteWake`; `wake` can be called from any thread. The handle is produced by `new_driver`; clones share the same `eventfd`. After loop closure, calls become no-ops.
- `hio_posix::aux::AuxDrain::drain` returns the number of entries processed this round. `submit_wait` drains registered sources once before sleeping and once after returning; entries pushed by core threads need no timer wait.

### Topology and clock

- hio_linux_sys's `LinuxTopo` implements `Topology`, reading allowed logical CPUs and providing `pin_current`, `pin_verify` core-pinning.
- hio_linux_sys's `LinuxClock` implements `Clock`; `now_ns` reads the monotonic clock; `mono_now_ns` returns the same clock's nanosecond timestamp.
- `platform::IS_NATIVE` indicates whether the current build targets a Linux platform.

### Sockets and buffers

Requires the `net` feature to be enabled.

- `UnboundSock` wraps a descriptor not yet belonging to any loop; implements `AsRawFd` and `AsFd`. `domain` and `sock_type` expose the protocol family and type; the handle migrates by value to the target core.
- `EpollSock` is a socket adopted by a loop; provides `raw_fd`, `domain`, `sock_type`, and `AsRawFd`. This type is not cross-thread-safe; after closure, `raw_fd` returns `-1`.
- `EpollBufPool` and `EpollManagedBuf` are type aliases for `ManagedBufPool` and `ManagedBuf` in [hio_buf](https://docs.rs/hio_buf) respectively, sharing the same implementation with other backends.
- `EpollDriver` implements `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close`, and default `sock_drop`. Also implements `NetStdDriver`, providing `sock_from_std_tcp` and `sock_from_std_udp`.
- Newly created descriptors are uniformly set to non-blocking with `FD_CLOEXEC`; `SockCfg` options such as address reuse, send/receive buffers, and `IPV6_V6ONLY` are applied.

### TCP and sendfile

Requires the `tcp` feature to be enabled.

- `EpollDriver` implements `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, and `tcp_shutdown`.
- `tcp_connect_with` completes a regular connection first, then sends the initial packet. Async connection uses writable readiness as the signal and `SO_ERROR` to distinguish success from rejection.
- `tcp_recv_managed` accepts only kernel-delivered read readiness, leasing pool blocks by per-socket 3-bit adaptive size class (K1/K2/K4/K16/K64, initial K4): a full-block read steps up one class, consecutive short reads step down one class, and `EAGAIN` holds the class. The hot path no longer calls `FIONREAD`, and `MSG_PEEK` is no longer needed to verify stale edges; `FIONREAD` is retained only as the `NetExtDriver::sock_fionread` public capability-query interface.
- Vector receive uses `readv`; vector send uses `sendmsg` with `MSG_NOSIGNAL`. Up to 16 `iovec` entries are placed on the stack; beyond that they move to the heap and are bounded by `UIO_MAXIOV`. `tcp_send_zc` has no zero-copy path on `epoll` and is identical to `tcp_send`.
- When both `fs` and `tcp` are enabled, `SendFileDriver::send_file_raw` transfers file ranges via `sendfile`. An offset beyond the `i64` range is an error; length is truncated to the remaining representable range; zero-length requests return immediately.
- След включване на `ktls` имплементацията на `AsKtlsFd` за `EpollSock` отчита чрез `ktls_supported` кеширания резултат от `probe_kernel_tls`, а `install_ktls` отхвърля чрез `install_ktls_stream` манипулаторите, които не са поточни, след което инсталира ключовете за изпращане и получаване; когато тази функционалност не е включена, `AsKtlsFd` има празна имплементация, а битът за възможност е нулиран.

### UDP transport

Requires the `udp` feature to be enabled.

- `EpollDriver` имплементира `UdpDriver`: синхронна конфигурация чрез `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; асинхронно получаване и изпращане чрез `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; неблокиращи бързи пътища чрез `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Per-batch limit is 64 datagrams. Batch I/O prefers a single `recvmmsg` / `sendmmsg` call for the whole batch; when the kernel has not implemented them, it falls back to per-packet `recvmsg` / `sendmsg`.
- `set_gro` sets `UDP_GRO`. `gso_max_seg` probes `UDP_SEGMENT` support with a single trial set, returning the payload limit per address family (IPv4 65507, IPv6 65487); on probe or reset failure it returns 1. `udp_send_gso` merges up to 64 segments into a single `sendmsg` with `UDP_SEGMENT`.
- Connected-socket destination addresses are validated against the peer cached at adoption and `udp_connect`; batch send does not call `getpeername` per batch. A destination mismatch is still rejected with `EISCONN`.

### Unix domain sockets

Requires the `uds` feature to be enabled.

- `EpollDriver` implements `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, and `uds_shutdown`; supports filesystem paths and abstract names (first byte NUL).
- On `EADDRINUSE`, `uds_bind` probes the path first; only stale entries that are still socket files and refuse connections are removed and retried. Active listeners and regular files are left as-is.

### File operations

Requires the `fs` feature to be enabled.

- `EpollFile` provides `raw_fd`, `AsRawFd`, and `Debug`. After closure, `raw_fd` returns `-1`.
- `EpollDriver` implements `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, as well as `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` supports `O_DIRECT` and cache-bypass hints; positioned I/O uses `pread` and `pwrite` without moving the shared file cursor. For `file_sync`: `SyncMode::Data` and `Barrier` use `fdatasync`; `Full` uses `fsync`.
- `EpollDriver` implements `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link`, and `fs_set_time`.

### Signals

Requires the `signal` feature to be enabled.

- `EpollDriver` implements `SignalDriver`; `Cap::signal` is `POSIX_SUPPORTED`; provides `signal_open`, `signal_next`, and `signal_close`. Signal handles are `hio_linux_sys::signal::LinuxSignal`, sharing the same process-level signal registration and handler with the `io_uring` backend.
- Arming state is cached on the driver; `signal_open` sets it true, `signal_close` and loop closure refresh it to the actual state. Rounds with no listeners do not borrow signal state.

### Cross-platform build

On non-Linux targets the crate body is empty; driver, network, file, and signal types do not exist. Upper-layer workspaces can therefore complete cross-platform compilation and checks on macOS, Windows, and similar environments.
