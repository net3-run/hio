# hio

Per-core threaded async runtime façade. The application depends on this single crate; the platform backend is statically selected at compile time: Linux uses io_uring or epoll, macOS uses kqueue, Windows uses IOCP, and bare-metal uses the completion ring provided by the board.

Each layer is enabled on demand: networking (TCP/UDP/UDS), files, DNS, TLS, HTTP client, signals, timers, cross-core scheduling and channels. There is no global work stealing and no cross-core shared state; each core owns its own driver, buffer pool, and task queue, and cross-core coordination happens only through messages and wake-ups.

## Key features

- Endast ett beroende: Applikationen skriver enbart `use hio::...`, bakändar och domänpaket assemblas statiskt via features, plattformsval görs inte per anrop.
- Per-core exclusivity: one `Runtime` drives one core; tasks are not required to be `Send`; the driver, buffer pool, and queue never cross threads.
- Static platform aliases: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` are bound to the target system at compile time; application code is monomorphized accordingly.
- Hardware presets: `RuntimeBuilder` derives ring depth, wait strategy, and blocking pool ceiling from the preset and hardware probing; `Runtime::profile` reports the values actually in effect.
- Inngång i två lägen: `Runtime::block_on` drivs manuellt, `#[hio::main]` och `#[hio::test]` assemblerar en singelkärnig eller symmetrisk flerkärnig inngång vid kompilering.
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

`#[hio::main]` och `#[hio::test]` återexporteras av [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) under funktionen `macro`. Standard är `mode = "master"`; vid `mode = "each"` körs en instans per kärna och värdet från kärna 0 returneras.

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

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` och `hio::tty` exponerar respektive crate:s typer baserat på funktion. `hio::time` tillhandahåller `sleep`, `timeout` och `interval`; `hio::topo` tillhandahåller topologiupptäckt, lista över tillgängliga kärnor och kärnbindning.

## Feature gating

| Feature    | Implies                         | Added capability                                     |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Default    | `macro`                         | `Runtime`, platform aliases, and macro entry points  |
| `macro`    | Ingen                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Ingen                           | `hio::sync` singelkärniga synkroniseringsprimitiver |
| `mesh`     | Ingen                           | `hio::mesh` schemaläggning mellan kärnor             |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blockerande och asynkrona kanaler        |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Bakände `net`                  | `hio::net` socketgrunden                             |
| `tcp`      | `net`                           | `hio::tcp` TCP-strömmar och lyssnare                 |
| `udp`      | `net`                           | `hio::udp` datagram och partierad sänd-/mottagning   |
| `uds`      | `net`                           | `hio::uds` Unix-domänsocketar                        |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` resolver                                  |
| `fs`       | Bakände `fs`                   | `hio::fs` asynkrona filer                            |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS-strömmar                              |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP-klient                               |
| `req-json` | `req`                           | JSON request bodies                                   |
| `signal`   | `hio_signal`                    | `hio::signal` signalströmmar                         |
| `shm`      | `chan`                          | `hio::shm` delat minne                               |
| `watch`    | Bakände `watch`                | `hio::watch` katalog- och monteringsövervakning      |
| `proc`     | Bakände `proc`                 | `hio::proc` underprocesser                           |
| `tty`      | Bakände `tty`                  | `hio::tty` terminalinformation                       |
| `ext`      | `fs`, `net` extensions          | Extended file and socket options                      |
| `pass`     | `uds`                           | Unix domain descriptor passing                        |
| `bare`     | `hio_bare`                      | Brutenmaskinsbakände                                 |
| `full`     | All                             | Full assembly                                         |

Under `target_os = "none"`, only the `bare`, `net`, `fs`, and `watch` slices are permitted: host-only `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls`, and `mock` are unavailable on bare-metal; enabling any of them produces an explicit diagnostic via `compile_error!`.
