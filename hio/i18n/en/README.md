# hio

A per-core, single-threaded async runtime facade. Applications depend on this one crate only; the platform backend is statically selected at compile time: Linux uses io_uring or epoll, macOS uses kqueue, Windows uses IOCP, and bare metal uses the completion ring provided by the board.

Both the package name and library name are `hio`. Wiring symbols such as scheduling groups, channel kind tags, and kTLS transforms are marked `#[doc(hidden)]`; backend contracts like `DriverCfg` and `PollMode` are now exposed via `hio::r#trait`, with the public API defined by the modules listed below.

Each layer is enabled on demand: networking (TCP/UDP/UDS), file I/O, DNS, TLS, HTTP client, signals, timers, cross-core scheduling, and channels. There is no global work stealing and no cross-core shared state; each core owns its own driver, buffer pool, and task queue, with cross-core coordination happening only through messages and wakeups.

## Core Features

- Single dependency: applications only write `use hio::...`; backends and domain-specific crates are statically assembled via features, so platform selection does not happen on every call.
- Per-core exclusivity: one `Runtime` drives one core; tasks do not require `Send`, and the driver, buffer pool, and queues never cross threads.
- Static platform aliases: `PlatPlatform`, `PlatDriver`, and `PlatTopo` are bound to the target system at compile time, allowing application code to monomorphize accordingly; `PlatWake` is the wake handle returned by `local_wake`.
- Hardware profiles: `RuntimeBuilder` derives ring depth, wait mode, and blocking pool limits from presets and hardware probing; `Runtime::profile` reports the values actually in effect.
- Dual-mode entry points: `Runtime::block_on` provides manual runtime driving, while `#[hio::main]` and `#[hio::test]` assemble single-core or symmetric multicore entry points at compile time.
- Orthogonal features: networking, file I/O, DNS, TLS, HTTP, signals, channels, and cross-core mesh are each gated independently; disabled layers do not enter the dependency graph.
- Bare-metal facade: compiles with `#![no_std]` + `alloc` under `target_os = "none"`, retaining domain types while removing the host-only `Runtime`.

## Usage and API

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Build a single-core runtime; the event loop is bound to the current thread.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Tasks need not be Send and may capture single-thread state such as Rc and RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Single-Core Runtime

`Runtime::new` builds with default configuration; use `RuntimeBuilder` when you need to specify a backend, profile, or core pinning.

- `RuntimeBuilder::new`: defaults to `Backend::Auto` and `ProfilePreset::Balanced`, with no core pinning.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue`, and `Iocp`; `build` returns `Unsupported` if the specified loop is not supported on the current platform.
- `preset` / `profile`: select a preset or install a derived `HardwareProfile` directly.
- `pin_cpu` / `pin_li` / `numa_local`: pin to a single logical core, a set of cores, or the nearest NUMA node.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: timer-wheel granularity and ring geometry.
- `build`: creates the `Runtime`; polls or registrations rejected by the kernel fall back gracefully and are reported truthfully by `profile`.

`Runtime` provides:

- `block_on`: drives a future on the current thread, installing the active driver context for its duration.
- `spawn` / `spawn_in`: enqueues `!Send` tasks into the local-core scheduling group and returns an awaitable `JoinHandle`; scheduling-group and share tuning knobs are accessed from `hio::rt::tuning`.
- `spawn_blocking`: delegates a blocking closure to this core's lazily started worker thread pool.
- `set_group_share` / `group_share`: adjust the fair share of the scheduling group.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: read this core's driver, capabilities, profile, and wakeup handles.
- `current_driver` / `try_current_driver`: retrieve the current core's driver from within the runtime.

### Fixed Buffers

`hio::fs` exposes the backend's existing support for reading and writing with registered buffers, so callers do not need to name `io_uring` types:

- `fixed_buf`: whether the current driver supports fixed registered buffers; `epoll`, `kqueue`, and IOCP return `false`, and bare-metal targets do not provide this set of facade APIs.
- `register_buf_li` / `unregister_buf_li`: register a contiguous region of memory as a fixed buffer; this memory must not be freed or reallocated while it is registered.

After registration, ordinary `read_at` / `write_at` operations automatically switch to `READ_FIXED` / `WRITE_FIXED` when the entire buffer falls within a registered slot; buffers outside these slots continue to use the normal path. Fixed transfers still carry ownership of the buffer, and if the future is canceled, the driver retains the buffer until completion, so no additional raw-pointer interface is needed. A common cause of registration failure is the kernel's locked-memory limit. In this case, `fixed_buf` remains `true`, and callers should use the return value of `register_buf_li` to decide whether to continue registering buffers. `unregister_buf_li` is `unsafe`: all fixed transfers must complete before the buffer can be unregistered.

### Multi-Core and Macro Entry Points

`run_each` creates a pinned `Runtime` for each core, runs the same closure symmetrically, and collects results in core order.

```rust
use hio_trait::Placement;

// Four cores each return their own index.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` and `#[hio::test]` are re-exported by [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) when the `macro` feature is enabled. The default is `mode = "master"`; with `mode = "each"`, each core runs its own instance, and the value from core 0 is returned.

```rust
use std::io;

// Assemble a single-core entry point at compile time.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Hardware Profiles

`ProfilePreset` offers `Balanced`, `Latency`, `Throughput`, and `LowMemory`. `Runtime::profile` returns the ring depth, `poll_mode`, `napi`, `page_byte`, and other values actually accepted by the driver; requests rejected by the kernel appear as their fallback values, not the requested values.

### Module Re-exports

`hio::buf`、`hio::slab`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::idle`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::req`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` and `hio::tty` feature-gate the types from their corresponding crates. `hio::rt` provides `Runtime`、`CoreCtx`、`run_each` and static platform aliases; its `tuning` submodule exposes tuning knobs for scheduler groups, preemption, and core state. `hio::r#trait` provides backend contracts such as `DriverCfg`、`PollMode` and `SetupTier`. `hio::time` provides `sleep`、`timeout` and `interval`; `hio::topo` provides topology discovery, the list of available cores, and core pinning. `hio::tcp` additionally provides `listen`、`listen_reused`、`connect` and `connect_host`; `hio::idle` provides `IdleTcpSet`、`IdleEvent`、`IdleKey`、`idle_set`、`idle_set_with` and `idle_set_on` under the `idle-poll` feature; `hio::dns` re-exports `connect_happy` and `connect_happy_with` under the `tcp` feature; `hio::tls` re-exports `TlsSplit`、`TlsReadHalf`、`TlsWriteHalf` and `ktls_compiled`.

## Feature Gating

| Feature       | Enables                        | Capabilities Added                                   |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Default       | `macro`                         | `Runtime`, platform aliases, and macro entry points   |
| `macro` | None | `#[hio::main]`, `#[hio::test]` |
| `mock` | `hio_mock` | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync` | None | Single-core synchronization primitives in `hio::sync` |
| `mesh` | None | Cross-core scheduling in `hio::mesh` |
| `chan` | `hio_chan/rt` | Blocking and asynchronous channels in `hio::chan` |
| `bytes` | `hio_buf/bytes` | `ByteBuf`, `ByteBufMut` |
| `net` | Backend `net` | Socket foundation in `hio::net` |
| `tcp` | `net` | TCP streams and listeners in `hio::tcp` |
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` high-density idle TCP batch listening (zero overhead on the normal hot path) |
| `udp` | `net` | Datagrams and batch send/receive in `hio::udp` |
| `uds` | `net` | Unix domain sockets in `hio::uds` |
| `dns` | `net`, `udp`, `sync` | Resolver in `hio::dns` |
| `fs` | Backend `fs` | Asynchronous file support in `hio::fs` |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` TLS stream                                    |
| `req` | `tcp`, `dns`, `tls`, `fs` | HTTP client in `hio::req` |
| `req-json` | `req`                           | JSON request bodies                                    |
| `signal`   | `hio_signal`, backend `signal`     | `hio::signal` signal stream                                 |
| `shm` | `chan` | Shared memory in `hio::shm` |
| `watch` | Backend `watch` | Directory and mount monitoring in `hio::watch` |
| `proc` | Backend `proc` | Child processes in `hio::proc` |
| `tty` | Backend `tty` | Terminal information in `hio::tty` |
| `ext`      | `fs`, `net` extensions         | Extended file and socket options                       |
| `pass`     | `uds`                           | Unix domain descriptor passing                          |
| `bare` | `hio_bare` | Bare-metal backend |
| `full`     | All                            | Full assembly                                          |

Under `target_os = "none"`, only the `bare`, `net`, `fs`, and `watch` slices are permitted: the host-only `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls`, and `mock` are unavailable on bare-metal; enabling any of them produces a clear `compile_error!` diagnostic.
