# hio

Per-thread, per-core async runtime façade. Applications depend on this single crate only; the platform backend is statically selected at compile time: Linux uses io_uring or epoll, macOS uses kqueue, Windows uses IOCP, bare-metal uses the completion ring provided by the board.

Each layer is enabled on demand: network (TCP/UDP/UDS), files, DNS, TLS, HTTP client, signals, timers, cross-core scheduling and channels. No global work stealing, no cross-core shared state; each core owns its own driver, buffer pool and task queue; cross-core coordination happens only through messages and wake-ups.

## Core features

- Single dependency: applications only write `use hio::...`; backends and domain packages are statically assembled via features, platform selection does not fall through to every call.
- Per-core exclusive: one `Runtime` drives one core, tasks do not require `Send`; driver, buffer pool and queues never cross threads.
- Static platform aliases: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` are bound to the target system at compile time; business code is monomorphised accordingly.
- Hardware profiles: `RuntimeBuilder` derives ring depth, wait mode and blocking pool limits from presets and hardware probing; `Runtime::profile` reports the values actually in effect.
- Dual-mode entry: `Runtime::block_on` for manual driving, `#[hio::main]` and `#[hio::test]` assemble a single-core or symmetric multi-core entry at compile time.
- Orthogonal features: network, files, DNS, TLS, HTTP, signals, channels and cross-core mesh are each independently gated; unenabled layers do not enter the dependency graph.
- Bare-metal façade: compiles with `#![no_std]` + `alloc` under `target_os = "none"`, retains domain types, removes the host-only `Runtime`.

## Usage and interface

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Build a single-core runtime, event loop bound to the current thread.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Tasks need not be Send; they can capture single-threaded state such as Rc and RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Single-core runtime

`Runtime::new` builds with default configuration; use `RuntimeBuilder` when you need to specify a backend, profile or core pinning.

- `RuntimeBuilder::new`: defaults to `Backend::Auto`, `ProfilePreset::Balanced`, no core pinning.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` and `Iocp`; specifying a loop unsupported on the current platform causes `build` to return `Unsupported`.
- `preset` / `profile`: select a profile tier, or install a derived `HardwareProfile` directly.
- `pin_cpu` / `pin_li` / `numa_local`: bind to a single logical core, a set of cores, or the nearest NUMA node.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: timer-wheel tick and ring geometry.
- `build`: creates the `Runtime`; kernel-rejected polling or registrations fall back and are faithfully reported by `profile`.

`Runtime` provides:

- `block_on`: drives a future on the current thread, installing the active driver context for its duration.
- `spawn` / `spawn_in`: schedules a `!Send` task into this core's scheduling group, returning an awaitable `JoinHandle`.
- `spawn_blocking`: hands a blocking closure to this core's lazily started worker thread pool.
- `set_group_share` / `group_share`: adjust the fair share of a scheduling group.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: read this core's driver, capabilities, profile and wake handles.
- `current_driver` / `try_current_driver`: retrieve the current core's driver from within the runtime.

### Multi-core and macro entry points

`run_each` creates a pinned `Runtime` for each core, runs the same closure symmetrically, and collects results in core order.

```rust
use hio_trait::Placement;

// 4 cores each return their own index.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` and `#[hio::test]` are re-exported by [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) under the `macro` feature. Default is `mode = "master"`; with `mode = "each"`, each core runs its own copy and the value from core 0 is returned.

```rust
use std::io;

// Assemble a single-core entry point at compile time.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Hardware profiles

`ProfilePreset` has `Balanced`, `Latency`, `Throughput` and `LowMemory`. `Runtime::profile` returns the ring depth, `poll_mode`, `napi`, `page_byte` etc. actually accepted by the driver; kernel-rejected requests appear as fallback values, not the requested values stated as fact.

### Module re-exports

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` and `hio::tty` expose the types of their corresponding crates per feature. `hio::time` provides `sleep`, `timeout` and `interval`; `hio::topo` provides topology probing, available core list and core pinning.

## Feature gating

| Feature    | Enables                         | New capabilities                                     |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Default    | `macro`                         | `Runtime`, platform aliases and macro entry points   |
| `macro`    | None                            | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | None                            | `hio::sync` single-core synchronization primitives   |
| `mesh`     | None                            | `hio::mesh` cross-core scheduling                    |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blocking and asynchronous channels       |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Backend `net`                   | `hio::net` socket foundation                         |
| `tcp`      | `net`                           | `hio::tcp` TCP streams and listeners                  |
| `udp`      | `net`                           | `hio::udp` datagrams and batch I/O                    |
| `uds`      | `net`                           | `hio::uds` Unix domain sockets                        |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` resolver                                    |
| `fs`       | Backend `fs`                    | `hio::fs` asynchronous files                          |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS streams                                |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP client                                 |
| `req-json` | `req`                           | JSON request bodies                                    |
| `signal`   | `hio_signal`                    | `hio::signal` signal streams                           |
| `shm`      | `chan`                          | `hio::shm` shared memory                               |
| `watch`    | Backend `watch`                 | `hio::watch` directory and mount watching             |
| `proc`     | Backend `proc`                  | `hio::proc` subprocesses                               |
| `tty`      | Backend `tty`                   | `hio::tty` terminal information                        |
| `ext`      | `fs`, `net` extensions          | Extended file and socket options                      |
| `pass`     | `uds`                           | Unix domain descriptor passing                          |
| `bare`     | `hio_bare`                      | Bare-metal backend                                     |
| `full`     | All                             | Full assembly                                          |

`target_os = "none"` only allows the `bare`, `net`, `fs` and `watch` slices: host-only `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` and `mock` are unavailable on bare-metal; enabling them produces a clear diagnostic via `compile_error!`.
