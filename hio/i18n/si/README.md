# hio

thread-per-core async runtime façade. යෙදුමක් මෙම crate එකකට පමණක් රඳාබැඳේ; platform backend එක compile-time දී statically තෝරාගත වේ: Linux සඳහා io_uring හෝ epoll, macOS සඳහා kqueue, Windows සඳහා IOCP, bare-metal සඳහා board මගින් සැපයෙන completion ring.

සෑම layer එකක්ම අවශ්‍යතාවයට අනුව enable කරයි: network (TCP/UDP/UDS), file, DNS, TLS, HTTP client, signals, timers, cross-core scheduling සහ channels. Global work-stealing නොම, cross-core shared state ද නොම; සෑම core එකකම own driver, buffer pool සහ task queue ඇත, cross-core coordination messages සහ wake-ups මගින් පමණි.

## මූලික ලක්ෂණ

- තනි අවශ්‍යතාවය: යෙදුම `use hio::...` පමණක් ලියයි; පසුබද්ධ සහ ක්ෂේත්‍ර පැකේජ ලක්ෂණ මගින් ස්ථිතිකව සංයෝජනය කෙරේ, ප්‍රතිමා තේරීම හැම කැමකටම නොවැටේ.
- Per-core exclusive: `Runtime` එකක core එකක් drive කරයි; tasks සඳහා `Send` අවශ්‍ය නොවේ; driver, buffer pool සහ queue thread අතර share නොකරයි.
- Static platform aliases: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` compile-time දී target system එකට bind වේ; business code එම අනුව monomorphize වේ.
- Hardware tiers: `RuntimeBuilder` presets සහ hardware probing අනුව ring depth, wait mode සහ blocking pool limit derive කරයි; `Runtime::profile` actual effective values වාර්තා කරයි.
- ද්වි-මාදිලි ඇතුල්වීම: `Runtime::block_on` අත්කර ධාවනය, `#[hio::main]` සහ `#[hio::test]` සම්පූරණ කාලයේදී ඒක-කර්මකල හෝ සමමිතික බහු-කර්මකල ඇතුල්වීම සංයෝජනය කරයි.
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

`#[hio::main]` සහ `#[hio::test]` [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) විසින් `macro` ලක්ෂණය යටතේ නැවත ප්‍රතිනිෂ්පාදනය කෙරේ. පෙරනිමි `mode = "master"`; `mode = "each"` විට සෑම කර්මකලයකම එකක් ධාවනය කරයි, 0 සංඛ්‍යාත්මක කර්මකලයේ අගය ආපසු ලබා දේ.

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

`hio::buf`、`hio::slab`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::req`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` සහ `hio::tty` ලක්ෂණ අනුව අදාළ crate වර්ග ප්‍රදර්ශනය කරයි. `hio::time` මගින් `sleep`、`timeout` සහ `interval` පවරයි; `hio::topo` මගින් ආකාර ඡේදනය、භාවිතයට හැකි කර්මකල ලැයිස්තුව සහ කර්මකල බැඳීම පවරයි.

## Feature gating

| Feature       | අමතරව enable වන                        | අලුත් capability                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Default       | `macro`                         | `Runtime`, platform aliases සහ macro entry                          |
| `macro`    | නැත                              | `#[hio::main]`、`#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`、`MockRuntimeBuilder`、`run_each_mock` |
| `sync`     | නැත                              | `hio::sync` ඒක-කර්මකල සමකාලීන මූලධර්ම                             |
| `mesh`     | නැත                              | `hio::mesh` බහු-කර්මකල අර්ධාදායනය                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` අවහානික සහ අසමකාලීන චානල්                           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`、`ByteBufMut`                              |
| `net`      | පසුබද්ධ `net`                      | `hio::net` සෝකට් මූලිකය                                |
| `tcp`      | `net`                           | `hio::tcp` TCP ගල සහ අනුවීක්ෂක                              |
| `udp`      | `net`                           | `hio::udp` දත්තපත්‍ර සහ සමූහයෙන් යැවීම/ලැබීම                          |
| `uds`      | `net`                           | `hio::uds` Unix වෘත්ත සෝකට්                             |
| `dns`      | `net`、`udp`、`sync`            | `hio::dns` විසඳුම්කරු                                    |
| `fs`       | පසුබද්ධ `fs`                       | `hio::fs` අසමකාලීන ගොනු                                   |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS ගල                                    |
| `req`      | `tcp`、`dns`、`tls`、`fs`       | `hio::req` HTTP ක්ලයන්ට්                               |
| `req-json` | `req`                           | JSON request body                                          |
| `signal`   | `hio_signal`                    | `hio::signal` සංඥා ගල                                 |
| `shm`      | `chan`                          | `hio::shm` බෙදාගත් මතකය                                  |
| `watch`    | පසුබද්ධ `watch`                    | `hio::watch` වේලාව සහ බැඳීම් නිරීක්ෂණය                          |
| `proc`     | පසුබද්ධ `proc`                     | `hio::proc` උප-ප්‍රත්‍යාය                                   |
| `tty`      | පසුබද්ධ `tty`                      | `hio::tty` අන්ත තොරතුරු                                  |
| `ext`      | `fs`, `net` extensions                | extended file සහ socket options                                 |
| `pass`     | `uds`                           | Unix domain descriptor passing                                    |
| `bare`     | `hio_bare`                      | බේර් මෙටල් පසුබද්ධය                                             |
| `full`     | සියල්ල                            | full assembly                                             |

`target_os = "none"` `bare`, `net`, `fs` සහ `watch` slices පමණක් allow කරයි: host-specific `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` සහ `mock` bare-metal එකේ available නොවේ; enable කළ විට `compile_error!` clear diagnostic එකක් දේ.
