# hio_idle

hio's high-density idle TCP connection batch listening layer that converges the idle wait of massive long-lived connections from "one async task per connection" into a single set of paged tables and OS batch multiplexing.

The `TcpStream` hot path for normal busy connections introduces zero feature gating or extra bytes; only after a silent connection is moved into `IdleTcpSet<D, T>` are native sockets and optional inline metadata `T` stored in paged packs, supporting depark-free, zero-task-allocation `try_recv` / `try_send` / `rearm` short-frame fast paths.

## Memory Benchmark Comparison

Uses the isolated process suite [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (with `CountingAlloc` global heap statistics and OS RSS sampling; all runs verified against identical bidirectional echo XOR digests):

Linux x86_64 (`sea` Ubuntu, 20,000 idle connections, 8 listen ports):

| Runtime model | Idle heap delta (KiB) | Peak heap delta (KiB) | Per-connection heap (B) | Idle RSS delta (KiB) | Heap reclaimed on full close |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (per-connection task + 4 KiB buffer) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (per-connection bufferless `readable`) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (per-connection bufferless task) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`, no per-connection task)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (local machine, 2,000 idle connections, 8 listen ports):

| Runtime model | Idle heap delta (KiB) | Peak heap delta (KiB) | Per-connection heap (B) | Idle RSS delta (KiB) | Heap reclaimed on full close |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

At the 20,000-connection scale, `hio-idle`'s user-space idle heap is only 1/305 of `tokio-buf` and 1/48 of `tokio-readable`; after the peak surge settles back to the static idle state, more than 98 % of the transient heap memory is released.

## Core Design

- Compact slot storage: `ParkedUnix<()>` is a fixed 8 bytes; `ParkedWin<()>` stays under 40 bytes. Leveraging `PagedGenSlab<T>`'s tag-free `[MaybeUninit<T>; 64]` and $O(1)$ `hole_li` hole reuse, batch-parked connections retain no task frames or receive buffers.
- Linux (`epoll_ctl_mod`): uses an embedded `epoll` fd paired with `EPOLLONESHOT`; `clear_read_ready` triggers a second drain only when it actually clears a cached ready bit. The normal-connection `io_uring` and `epoll` main paths see zero changes and zero branch overhead.
- macOS (`EV_ONESHOT` piggyback re-arm): the embedded `kqueue` is registered as one-shot; on event fire the kernel auto-removes it. `rearm` mutations are queued into a batch and submitted in a single piggyback pass at the next `kevent64` pull; on `close`, the fd is simply closed, skipping the `EV_DELETE` syscall.
- Windows (512-byte-aligned `WakePage` + zero-byte liveness probe): leverages IOCP bufferless zero-byte `WSARecv` (`ZeroRecvArm` / `ZeroRecvOwner`) without pinning non-paged pool memory. Every 64 slots share one 512-byte-aligned `WakePage`; `RawWaker` masks the low 9 bits via strict pointer provenance to reach the page base directly and verifies the generation, eliminating dangling `Waker` references and ABA hazards.
- Inline fast path: `try_recv`, `try_send`, and `rearm` execute non-blocking I/O and in-place re-arming directly on the parked slot; short request/response round-trips do not trigger unparking, re-sampling, or re-registration.
- Page-level reclaim: once `close` or `unpark` empties a full page, `reclaim_idle()` is called to synchronously release fully empty `Slab` pages and Windows `WakePageHandle` slots back to the allocator.

## Feature Gating

- Default build: compiles only the current host platform and `PagedGenSlab` support.
- `mock`: enables the deterministic in-memory backend `MockIdleSet` for cross-platform, kernel-free tests and examples.

## File Layout

- `src/lib.rs`: `IdleKey`, `IdleEvent`, `IdlePollDriver` contracts and the unified entry point `IdleTcpSet<D, T>`.
- `src/unix.rs`: the 8-byte `ParkedUnix<T>` shared by Linux and macOS, state bits, and the `UnixPoller` main loop.
- `src/linux.rs`: `LinuxIdleSet<T>` based on nested `epoll`.
- `src/macos.rs`: `MacIdleSet<T>` based on `EV_ONESHOT` and the batch piggyback queue.
- `src/windows.rs`: 512 B-aligned `WakePage`, `ZeroRecvOwner` cancel guard, and `WinIdleSet<T>`.
- `src/mock.rs`: `MockIdleSet<T>` under the `mock` feature.
- `examples/basic.rs`: a fully runnable example covering parking, waiting for readiness, unpark-and-read, and page reclamation.

## Usage & API

The following complete runnable example corresponds to `examples/basic.rs`:

```rust
//! Minimal example of parking idle TCP connections into `IdleTcpSet`.

use std::{net::SocketAddr, rc::Rc};

use hio_exec::{Executor, spawn_local, yield_now};
use hio_idle::{IdleEvent, IdleKey, idle_set};
use hio_mock::MockDriver;
use hio_net::{NetCore, Unbound};
use hio_tcp::TcpStream;
use hio_trait::{
  AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, NetDriver, SockCfg, SockType, TcpDriver,
};

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let core = NetCore::new(driver);

  exec.block_on(async move {
    let listener = {
      let unbound = core
        .driver()
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open listener");
      let sock = core.driver().sock_adopt(unbound).expect("adopt listener");
      let addr: SocketAddr = "127.0.0.1:0".parse().expect("loopback");
      core.driver().tcp_bind(&sock, addr).expect("bind");
      core.driver().tcp_listen(&sock, 16).expect("listen");
      sock
    };
    let addr = core.driver().tcp_local_addr(&listener).expect("local addr");

    let mut client = TcpStream::connect(core.clone(), addr)
      .await
      .expect("connect");
    let (raw, _) = core
      .driver()
      .tcp_accept_unbound(&listener)
      .await
      .expect("accept");
    let server = TcpStream::from_unbound(core.clone(), Unbound::from_raw(raw)).expect("adopt");

    let mut set = idle_set(core).expect("idle set");
    let key = set.park(server).map_err(|(_, err)| err).expect("park");

    let waiter = spawn_local(async move {
      let mut out = [IdleEvent {
        key: IdleKey::from_u64(0),
        hup: false,
      }; 4];
      let cnt = set.wait_ready(&mut out).await.expect("wait_ready");
      assert_eq!(cnt, 1);
      assert_eq!(out[0].key, key);
      let mut sock = set.unpark(out[0].key).expect("unpark");
      let (res, buf) = sock.read(vec![0u8; 4]).await;
      let n = res.expect("read");
      assert_eq!(&buf[..n], b"hi");
      set.reclaim_idle();
    });

    yield_now().await;
    let (res, _) = client.write(b"hi".to_vec()).await;
    res.expect("write");
    waiter.await.expect("join");
  });
}
```
