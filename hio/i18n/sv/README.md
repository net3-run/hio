# hio

Per-core threaded async runtime façade. The application depends on this single crate; the platform backend is statically selected at compile time: Linux uses io_uring or epoll, macOS uses kqueue, Windows uses IOCP, and bare-metal uses the completion ring provided by the board.

Each layer is enabled on demand: networking (TCP/UDP/UDS), files, DNS, TLS, HTTP client, signals, timers, cross-core scheduling and channels. There is no global work stealing and no cross-core shared state; each core owns its own driver, buffer pool, and task queue, and cross-core coordination happens only through messages and wake-ups.

## Key features

- Single dependency: the application only writes `use hio::...`; backends and domain packages are statically assembled via features, so the platform choice is not re-evaluated on every call.
- Per-core exclusivity: one `Runtime` drives one core; tasks are not required to be `Send`; the driver, buffer pool, and queue never cross threads.
- Static platform aliases: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` are bound to the target system at compile time; application code is monomorphized accordingly.
- Hardware presets: `RuntimeBuilder` derives ring depth, wait strategy, and blocking pool ceiling from the preset and hardware probing; `Runtime::profile` reports the values actually in effect.
- Dual-mode entry: `Runtime::block_on` for manual driving; `#[hio::main]` and `#[hio::test]` assemble single-core or symmetric multi-core entry points at compile time.
- Orthogonal features: networking, files, DNS, TLS, HTTP, signals, channels, and cross-core mesh are each gated independently; disabled layers do not enter the dependency graph.
- Bare-metal façade: under `target_os = "none"`, compiles with `#![no_std]` + `alloc`; domain types are retained while the host-only `Runtime` is removed.

## Usage and interface

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Build a single-core runtime; the event loop is bound to the current thread.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Tasks need not be Send; single-threaded state such as Rc and RefCell can be captured.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Single-core runtime

`Runtime::new` builds with the default configuration; use `RuntimeBuilder` when specifying a backend, preset, or CPU affinity.

- `RuntimeBuilder::new`: defaults to `Backend::Auto`, `ProfilePreset::Balanced`, with no CPU pinning.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue`, or `Iocp`; specifying a loop unsupported on the current platform causes `build` to return `Unsupported`.
- `preset` / `profile`: select a preset, or install a derived `HardwareProfile` directly.
- `pin_cpu` / `pin_li` / `numa_local`: bind to a single logical core, a set of cores, or the nearest NUMA node.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: timer-wheel tick and ring geometry.
- `build`: creates the `Runtime`; poll or registration requests rejected by the kernel fall back, and `profile` reports the actual values.

`Runtime` provides:

- `block_on`: drives a future on the current thread, installing an active driver context for its duration.
- `spawn` / `spawn_in`: enqueues a `!Send` task into this core's scheduling group, returning an awaitable `JoinHandle`.
- `spawn_blocking`: hands a blocking closure to this core's lazily started worker thread pool.
- `set_group_share` / `group_share`: adjust the fair share of the scheduling group.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: read this core's driver, capabilities, preset, and wake handle.
- `current_driver` / `try_current_driver`: retrieve the current core's driver from within the runtime.

### Multi-core and macro entry

`run_each` creates a pinned `Runtime` for each core, runs the same closure symmetrically, and collects results in core order.

```rust
use hio_trait::Placement;

// 4 cores each return their own index.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` and `#[hio::test]` are re-exported by [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) under the `macro` feature. The default is `mode = "master"`; with `mode = "each"`, each core runs its own copy and the value from core 0 is returned.

```rust
use std::io;

// Assembles a single-core entry point at compile time.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Hardware presets

`ProfilePreset` offers `Balanced`, `Latency`, `Throughput`, and `LowMemory`. `Runtime::profile` returns the ring depth, `poll_mode`, `napi`, `page_byte`, and so on actually accepted by the driver; requests rejected by the kernel appear as fallback values rather than the requested ones.

### Module re-exports

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc`, and `hio::tty` expose the corresponding crate types per feature. `hio::time` provides `sleep`, `timeout`, and `interval`; `hio::topo` provides topology probing, the list of available cores, and CPU pinning.

## Feature gating

| Feature    | Implies                         | Added capability                                     |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Default    | `macro`                         | `Runtime`, platform aliases, and macro entry points  |
| `macro`    | None                            | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`  |
| `sync`     | None                            | `hio::sync` single-core synchronization primitives    |
| `mesh`     | None                            | `hio::mesh` cross-core scheduling                     |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blocking and async channels               |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                               |
| `net`      | Backend `net`                   | `hio::net` socket foundation                          |
| `tcp`      | `net`                           | `hio::tcp` TCP streams and listeners                  |
| `udp`      | `net`                           | `hio::udp` datagrams and bulk I/O                     |
| `uds`      | `net`                           | `hio::uds` Unix domain sockets                        |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` resolver                                   |
| `fs`       | Backend `fs`                    | `hio::fs` async file I/O                              |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS streams                                |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP client                                |
| `req-json` | `req`                           | JSON request bodies                                   |
| `signal`   | `hio_signal`                    | `hio::signal` signal streams                          |
| `shm`      | `chan`                          | `hio::shm` shared memory                              |
| `watch`    | Backend `watch`                 | `hio::watch` directory and mount monitoring           |
| `proc`     | Backend `proc`                  | `hio::proc` child processes                           |
| `tty`      | Backend `tty`                   | `hio::tty` terminal information                       |
| `ext`      | `fs`, `net` extensions          | Extended file and socket options                      |
| `pass`     | `uds`                           | Unix domain descriptor passing                        |
| `bare`     | `hio_bare`                      | Bare-metal backend                                    |
| `full`     | All                             | Full assembly                                         |

Under `target_os = "none"`, only the `bare`, `net`, `fs`, and `watch` slices are permitted: host-only `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls`, and `mock` are unavailable on bare-metal; enabling any of them produces an explicit diagnostic via `compile_error!`.
