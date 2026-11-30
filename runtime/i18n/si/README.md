# hio

thread-per-core async runtime façade. යෙදුමක් මෙම crate එකකට පමණක් රඳාබැඳේ; platform backend එක compile-time දී statically තෝරාගත වේ: Linux සඳහා io_uring හෝ epoll, macOS සඳහා kqueue, Windows සඳහා IOCP, bare-metal සඳහා board මගින් සැපයෙන completion ring.

සෑම layer එකක්ම අවශ්‍යතාවයට අනුව enable කරයි: network (TCP/UDP/UDS), file, DNS, TLS, HTTP client, signals, timers, cross-core scheduling සහ channels. Global work-stealing නොම, cross-core shared state ද නොම; සෑම core එකකම own driver, buffer pool සහ task queue ඇත, cross-core coordination messages සහ wake-ups මගින් පමණි.

## මූලික ලක්ෂණ

- Single dependency: යෙදුම `use hio::...` පමණක් ලියයි, backend සහ domain packages features මගින් statically assemble වේ; platform selection එක එක call එකට පමුවෙත.
- Per-core exclusive: `Runtime` එකක core එකක් drive කරයි; tasks සඳහා `Send` අවශ්‍ය නොවේ; driver, buffer pool සහ queue thread අතර share නොකරයි.
- Static platform aliases: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` compile-time දී target system එකට bind වේ; business code එම අනුව monomorphize වේ.
- Hardware tiers: `RuntimeBuilder` presets සහ hardware probing අනුව ring depth, wait mode සහ blocking pool limit derive කරයි; `Runtime::profile` actual effective values වාර්තා කරයි.
- Dual-mode entry: `Runtime::block_on` manual driving සඳහා; `#[hio::main]` සහ `#[hio::test]` compile-time දී single-core හෝ symmetric multi-core entry assemble කරයි.
- Orthogonal features: network, file, DNS, TLS, HTTP, signals, channels, cross-core mesh සෑම එකක්ම gated; enable නොකළ layers dependency graph එකට ඇතුළත් නොවේ.
- Bare-metal façade: `target_os = "none"` යටතේ `#![no_std]` + `alloc` භාවිතයෙන් compile වේ, domain types රැකගනී, host-specific `Runtime` ඉවත් කරයි.

## භාවිතය සහ interface

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Single-core runtime එකක් build කරන්න; event loop එක current thread එකට bind වේ.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Tasks සඳහා Send අවශ්‍ය නොවේ; Rc සහ RefCell වැනි single-thread state capture කළ හැක.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Single-core runtime

`Runtime::new` default config මගින් build කරයි; backend, tier හෝ core pin අවශ්‍ය විට `RuntimeBuilder` භාවිතා කරන්න.

- `RuntimeBuilder::new`: default `Backend::Auto`, `ProfilePreset::Balanced`, core pinning නොම.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` සහ `Iocp`; current platform එකේ support නොකරන loop එකක් සඳහන් කළ විට `build` `Unsupported` ආපසු ලබා දේ.
- `preset` / `profile`: tier එකක් තෝරන්න, හෝ derive වූ `HardwareProfile` එකක් සෘජුව install කරන්න.
- `pin_cpu` / `pin_li` / `numa_local`: logical core එකක්, core කණ්ඩායමක්, හෝ ආසන්නම NUMA node එකට bind කරයි.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: time-wheel tick සහ ring geometry.
- `build`: `Runtime` එකක් සාදයි; kernel එකේ reject කරන polling හෝ registration fallback වේ, `profile` truthfully වාර්තා කරයි.

`Runtime` ලබා දේ:

- `block_on`: current thread එකේ future එකක් drive කරයි; entry වන විට active driver context එකක් install කරයි.
- `spawn` / `spawn_in`: `!Send` task එකක් මෙම core එකේ scheduling group එකට schedule කරයි; awaitable `JoinHandle` ආපසු ලබා දේ.
- `spawn_blocking`: blocking closure එකක් මෙම core එකේ lazily-started worker thread pool එකට hand කරයි.
- `set_group_share` / `group_share`: scheduling group එකේ fair share adjust කරයි.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: මෙම core එකේ driver, capabilities, tier සහ wake handle read කරයි.
- `current_driver` / `try_current_driver`: runtime interior ඉදී current core එකේ driver retrieve කරයි.

### Multi-core සහ macro entry

`run_each` සෑම core එකකටම bound `Runtime` එකක් සාදයි, සමාන closure එකක් symmetric ලෙස execute කරයි, අවසානයේ core order අනුව results gather කරයි.

```rust
use hio_trait::Placement;

// cores 4 ක් එක එක index ආපසු ලබා දේ.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` සහ `#[hio::test]` [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) මගින් `macro` feature යටතේ re-export වේ. Default `mode = "master"`; `mode = "each"` දී සෑම core එකක්ම own copy එකක් execute කරයි, core 0 හි value ආපසු ලබා දේ.

```rust
use std::io;

// Compile-time දී single-core entry එකක් assemble කරයි.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Hardware tiers

`ProfilePreset` හි `Balanced`, `Latency`, `Throughput` සහ `LowMemory` ඇත. `Runtime::profile` driver මගින් actual ලෙස accept කරන ring depth, `poll_mode`, `napi`, `page_byte` වැනි ආපසු ලබා දේ; kernel එකේ reject කරන requests fallback values ලෙස පෙනේ, requested values facts ලෙස ලියන්නේ නැත.

### Module re-exports

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` සහ `hio::tty` feature අනුව corresponding crate හි types expose කරයි. `hio::time` `sleep`, `timeout` සහ `interval` ලබා දේ; `hio::topo` topology probing, available core list සහ core pinning ලබා දේ.

## Feature gating

| Feature       | අමතරව enable වන                        | අලුත් capability                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Default       | `macro`                         | `Runtime`, platform aliases සහ macro entry                          |
| `macro`    | නොම                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | නොම                              | `hio::sync` single-core sync primitives                             |
| `mesh`     | නොම                              | `hio::mesh` cross-core scheduling                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blocking සහ async channels                           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | backend `net`                      | `hio::net` socket foundation                                |
| `tcp`      | `net`                           | `hio::tcp` TCP stream සහ listen                              |
| `udp`      | `net`                           | `hio::udp` datagram සහ batch I/O                          |
| `uds`      | `net`                           | `hio::uds` Unix domain socket                             |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` resolver                                    |
| `fs`       | backend `fs`                       | `hio::fs` async file                                   |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS stream                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP client                               |
| `req-json` | `req`                           | JSON request body                                          |
| `signal`   | `hio_signal`                    | `hio::signal` signal stream                                 |
| `shm`      | `chan`                          | `hio::shm` shared memory                                  |
| `watch`    | backend `watch`                    | `hio::watch` directory සහ mount watch                          |
| `proc`     | backend `proc`                     | `hio::proc` subprocess                                   |
| `tty`      | backend `tty`                      | `hio::tty` terminal info                                  |
| `ext`      | `fs`, `net` extensions                | extended file සහ socket options                                 |
| `pass`     | `uds`                           | Unix domain descriptor passing                                    |
| `bare`     | `hio_bare`                      | bare-metal backend                                             |
| `full`     | සියල්ල                            | full assembly                                             |

`target_os = "none"` `bare`, `net`, `fs` සහ `watch` slices පමණක් allow කරයි: host-specific `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` සහ `mock` bare-metal එකේ available නොවේ; enable කළ විට `compile_error!` clear diagnostic එකක් දේ.
