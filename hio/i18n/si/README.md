# hio

එක් එක් කෝරය සඳහා තනි-ත්රෙඩ් අසමමුහුරු ධාවනකාල මුහුණත. යෙදුම රඳා පවතින්නේ මෙම එක් crate එකක් මත පමණි; වේදිකා පසුපස (backend) සම්පාදන කාලයේදී ස්ථිතිකව තෝරා ගැනේ: Linux සඳහා io_uring හෝ epoll, macOS සඳහා kqueue, Windows සඳහා IOCP, bare metal සඳහා බෝඩ් පුවරුව සපයන completion ring භාවිතා වේ.

පැකේජ නාමය සහ පුස්තකාල නාමය දෙකම `hio` වේ. කාලසටහන් කණ්ඩායම්, චැනල් වර්ග ලේබල සහ kTLS පරිවර්තන ආදී වයරිං සංකේත `#[doc(hidden)]` ලෙස සලකුණු කර ඇත; `DriverCfg`, `PollMode` වැනි පසුපස කොන්ත්රාත්තු දැන් `hio::r#trait` මගින් නිරාවරණය වන අතර, පොදු මුහුණත පහත සඳහන් මොඩියුල මගින් තීරණය වේ.

සෑම layer එකක්ම අවශ්‍යතාවයට අනුව enable කරයි: network (TCP/UDP/UDS), file, DNS, TLS, HTTP client, signals, timers, cross-core scheduling සහ channels. Global work-stealing නොම, cross-core shared state ද නොම; සෑම core එකකම own driver, buffer pool සහ task queue ඇත, cross-core coordination messages සහ wake-ups මගින් පමණි.

## මූලික ලක්ෂණ

- තනි අවශ්‍යතාවය: යෙදුම `use hio::...` පමණක් ලියයි; පසුබද්ධ සහ ක්ෂේත්‍ර පැකේජ ලක්ෂණ මගින් ස්ථිතිකව සංයෝජනය කෙරේ, ප්‍රතිමා තේරීම හැම කැමකටම නොවැටේ.
- Per-core exclusive: `Runtime` එකක core එකක් drive කරයි; tasks සඳහා `Send` අවශ්‍ය නොවේ; driver, buffer pool සහ queue thread අතර share නොකරයි.
- ස්ථිතික වේදිකා අන්වර්ථ: `PlatPlatform`, `PlatDriver` සහ `PlatTopo` සම්පාදන කාලයේදී ඉලක්ක පද්ධතියට බැඳෙන අතර, යෙදුම් කේත ඒ අනුව monomorphize වේ; `PlatWake` යනු `local_wake` විසින් ආපසු ලබා දෙන අවදි කිරීමේ හැන්ඩලයයි.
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

### එක-කෝර runtime

`Runtime::new` default config මගින් build කරයි; backend, tier හෝ core pin අවශ්‍ය විට `RuntimeBuilder` භාවිතා කරන්න.

- `RuntimeBuilder::new`: default `Backend::Auto`, `ProfilePreset::Balanced`, core pinning නොම.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` සහ `Iocp`; current platform එකේ support නොකරන loop එකක් සඳහන් කළ විට `build` `Unsupported` ආපසු ලබා දේ.
- `preset` / `profile`: tier එකක් තෝරන්න, හෝ derive වූ `HardwareProfile` එකක් සෘජුව install කරන්න.
- `pin_cpu` / `pin_li` / `numa_local`: logical core එකක්, core කණ්ඩායමක්, හෝ ආසන්නම NUMA node එකට bind කරයි.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: time-wheel tick සහ ring geometry.
- `build`: `Runtime` එකක් සාදයි; kernel එකේ reject කරන polling හෝ registration fallback වේ, `profile` truthfully වාර්තා කරයි.

`Runtime` ලබා දේ:

- `block_on`: current thread එකේ future එකක් drive කරයි; entry වන විට active driver context එකක් install කරයි.
- `spawn` / `spawn_in`: `!Send` කාර්යයන් මෙම කෝරයේ කාලසටහන් කණ්ඩායමට පෝලිම් කරයි, රැඳී සිටිය හැකි `JoinHandle` එකක් ලබා දෙයි; කාලසටහන් කණ්ඩායම සහ කෝටා සුසර කිරීමේ උපාංග `hio::rt::tuning` වලින් ලබා ගන්න.
- `spawn_blocking`: blocking closure එකක් මෙම core එකේ lazily-started worker thread pool එකට hand කරයි.
- `set_group_share` / `group_share`: scheduling group එකේ fair share adjust කරයි.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: මෙම core එකේ driver, capabilities, tier සහ wake handle read කරයි.
- `current_driver` / `try_current_driver`: runtime interior ඉදී current core එකේ driver retrieve කරයි.

### සංඥා සහ Ctrl+C

`hio::signal` මඟින් සංඥා ප්‍රවාහ, එක් වරක් පමණක් බලා සිටීම, ප්‍රතිභාරෝපණ සහ වසා දැමීමේ ලැච්, එමෙන්ම වත්මන් ක්‍රියාකාරීත්වයට ස්වයංක්‍රීයව බැඳෙන Ctrl+C ප්‍රවේශය සපයයි. `ShutdownFlag` මඟින් Ctrl+C (`watch_ctrl_c_shutdown` හි Unix `SIGTERM` ද ඇතුළත්) න්‍යෂ්ටි අතර බෙදාගත හැකි ලැච් එකකට සටහන් කරයි; බලා සිටිය නොහැකි ෆ්‍රේම් චක්‍රයකට එක් එක් ෆ්‍රේම් අතර `hit` පරීක්ෂා කිරීම පමණක් ප්‍රමාණවත්ය.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // ක්‍රියාකාරීත්වයෙන් පිටත කැඳවීමක් වැරැද්දක් ආපසු ලබා දෙයි; තවදුරටත් false ලෙස සංකෝචනය නොකෙරේ.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // ටර්මිනල් ප්‍රතිස්ථාපනය කර, සාරාංශය මුද්‍රණය කර, පසුව නිමා වේ.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: ලැච් නිර්මාණය කිරීම, පරීක්ෂා කිරීම, සංඥා වර්ගය කියවීම, අතින් සක්‍රිය කිරීම සහ අක්‍රිය කිරීම.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: වත්මන් ක්‍රියාකාරීත්වය මත පිළිවෙළින් Ctrl+C සහ වසා දැමීමේ සංඥා නිරීක්ෂණය කර, එවීම් පවතින ලැච් එකට සටහන් කර පසුපස `SignalWatch` එකක් ආපසු ලබා දෙයි; ක්‍රියාකාරීත්වයෙන් පිටත කැඳවීමක් වැරැද්දක් ආපසු ලබා දෙයි.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: පළමු එවීමේදී කැල්බැක් එකක් එක් වරක් ක්‍රියාත්මක කරයි; කාර්යය තවමත් වත්මන් ක්‍රියාකාරීත්වයට අයත් වේ.

`SignalWatch` එක අතහැර දැමූ විට හැන්ඩ්ල් එක පමණක් අවලංගු වේ; නිරීක්ෂණ කාර්යය ක්‍රියාකාරීත්වය සමඟම පවතී. අවලංගු කිරීම අවශ්‍ය නම් එහි `abort` කැඳවන්න.

### ස්ථාවර බෆර

`hio::fs` මගින් backend දැනටමත් ක්රියාත්මක කර ඇති ලියාපදිංචි බෆර් කියවීම/ලිවීම නිරාවරණය කරයි; ඇමතුම්කරුට `io_uring` වර්ග නම් කිරීමට අවශ්ය නොවේ:

- `fixed_buf`: වර්තමාන ධාවකය ස්ථාවර ලියාපදිංචි බෆර සපයන්නේද යන්න; `epoll`, `kqueue` සහ IOCP සඳහා `false` ලෙස ආපසු ලබා දෙයි, bare metal සඳහා මෙම මුහුණත් කට්ටලය ලබා නොදේ.
- `register_buf_li` / `unregister_buf_li`: අඛණ්ඩ මතක කොටසක් ස්ථාවර බෆරයක් ලෙස ලියාපදිංචි කරයි; ලියාපදිංචි කාලය තුළ මෙම මතකය මුදා හැරීම හෝ නැවත වෙන් කිරීම නොකළ යුතුය.

ලියාපදිංචියෙන් පසු, සාමාන්ය `read_at` / `write_at` මගින් බෆරය සම්පූර්ණයෙන්ම යම් ලියාපදිංචි කොටසක් තුළ පිහිටන විට ස්වයංක්රීයව `READ_FIXED` / `WRITE_FIXED` වෙත මාරු වේ; පිටත පිහිටන බෆර සාමාන්ය මාර්ගයෙන්ම යයි. ස්ථාවර මාරු කිරීම් තවමත් බෆරයේ හිමිකම දරන අතර, future එකක් අවලංගු කළ විට ධාවකය එය සම්පූර්ණ වන තෙක් බෆරය රඳවා තබයි; එබැවින් අමතර raw pointer අතුරුමුහුණතක් අවශ්ය නොවේ. ලියාපදිංචි කිරීම අසාර්ථක වීමට පොදු හේතුව kernel හි locked-memory සීමාවයි; එවිට `fixed_buf` තවමත් `true` වන අතර, ඇමතුම්කරු තවදුරටත් ලියාපදිංචි කළ යුතුද නැද්ද යන්න තීරණය කළ යුත්තේ `register_buf_li` හි ආපසු අගය අනුවය. `unregister_buf_li` යනු `unsafe` ය: සියලු ස්ථාවර මාරු කිරීම් සම්පූර්ණ වූ පසුව පමණක් ලියාපදිංචිය ඉවත් කළ යුතුය.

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

### HTTP සේවාදායකය

`srv` විශේෂාංගය සක්‍රිය කළ පසු, `hio::srv` මඟින් `hio_srv` වත්මන් ප්‍රවර්තකයට ස්ථිරව බැඳ දමන අතර, වත්මන් ක්‍රියාකාරීත්වය ස්වයංක්‍රීයව ලබාගන්නා `Server::bind` සහ `with_ctrl_c` ද සපයයි:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // නිරීක්ෂණ ලිපිනය ක්‍රියාකාරීත්වයේ මූලධරයට බැඳෙන අතර, Ctrl+C ලැච් එක ද ඒ සමඟ ස්ථාපනය වේ.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: වත්මන් ක්‍රියාකාරීත්වයේ මූලධරයට, පැහැදිලිව දක්වන ජාල මූලධරයකට හෝ දැනටමත් නිරීක්ෂණය කරන සොකට් එකකට බැඳීම.
- `with_ctrl_c`: `serve` මඟින් එක් වරක් පමණක් සක්‍රිය කරන Ctrl+C / `SIGTERM` නිරීක්ෂණය ස්ථාපනය කරයි; එය `ShutdownFlag::new()` පැවරීමට සමාන වේ.
- `as_inner` / `into_inner`: ප්‍රවර්තක පරාමිතීන් පැහැදිලිව දක්වන `hio_srv::Server` එක ආපසු ලබාගැනීම.
- `with_tls` සහ `serve_h3` පිළිවෙළින් `srv-tls` සහ `srv-h3` විශේෂාංග මඟින් හඳුන්වා දෙනු ලැබේ.

### Hardware tiers

`ProfilePreset` හි `Balanced`, `Latency`, `Throughput` සහ `LowMemory` ඇත. `Runtime::profile` driver මගින් actual ලෙස accept කරන ring depth, `poll_mode`, `napi`, `page_byte` වැනි ආපසු ලබා දේ; kernel එකේ reject කරන requests fallback values ලෙස පෙනේ, requested values facts ලෙස ලියන්නේ නැත.

### මොඩියුල් නැවත-ප්‍රථි-ආදානය

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` සහ `hio::tty` ලක්ෂණ අනුව අදාළ crate වර්ග අනාවරණය කරයි. `hio::rt` විසින් `Runtime`, `CoreCtx`, `run_each` සහ ස්ථාවර ප්ලැට්ෆෝරම් විශේෂණ (ඇතුළුව `PlatWake`) සපයයි; එහි `tuning` උපමොඩියුලය විසින් කාලසූචක කණ්ඩායම්, ප්‍රේක්ෂණය සහ කෝර් තත්ත්ව සූජනය අනාවරණය කරයි. `hio::r#trait` විසින් `DriverCfg`, `PollMode` සහ `SetupTier` වැනි පසුපස ගිවිසුම් සපයයි. `hio::time` විසින් `sleep`, `timeout`, `interval`, `TimerSlot` සහ සත්‍ය-කාල ඔරලෝසු කියවීම සපයයි; `hio::slab` විසින් ආක්‍රමණශීලී සංයුක්ත ලැයිස්තු, `WakerSlot`, `WeakHookList` සහ ප්‍රමාද කළ පෝලිම් අමතරව යළි-නිකුත් කරයි; `hio::buf` විසින් `ManagedBuf` සහ පූල්-පිටපත් මූලධර්ම අමතරව යළි-නිකුත් කරයි; `hio::sync` තුළ `watch` විකාශන නාලිකාව ඇතුළත් වේ; `hio::topo` විසින් ටොපෝලජි සොයාගැනීම, ලබාගත හැකි කෝර් ලැයිස්තු සහ කෝර් බැඳීම සපයයි. `hio::tcp` විසින් `listen`, `listen_reused`, `connect` සහ `connect_host` අමතරව සපයයි; `hio::idle` විසින් `idle` ලක්ෂණය යටතේ `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` සහ `idle_set_on` සපයයි; `hio::dns` විසින් `tcp` ලක්ෂණය යටතේ `connect_happy` සහ `connect_happy_with` යළි-නිකුත් කරයි; `hio::tls` විසින් `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` සහ `ktls_compiled` යළි-නිකුත් කරයි; `hio::cert` විසින් `cert` ලක්ෂණය යටතේ `hio_cert` සහ `hio_cert_trait` එකතු කර යළි-නිකුත් කරයි; `hio::signal` විසින් `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` සහ `watch_ctrl_c*` අමතරව සපයයි. තෘතීය සන්දර්භ ප්‍රවේශක සහ අවදි කිරීමෙන් පසු හුක් සියල්ලම crate මූලයෙන් ලබාගනී: `current_driver`, `current_net_core`, `current_resolver` (එහි `try_` ආකාර ඇතුළුව) සහ `register_wake_hook` / `unregister_wake_hook`.

## Feature gating

| Feature       | අමතරව enable වන                        | අලුත් capability                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| පෙරනිමියෙන්       | `macro`, `epoll`, `uring`       | `Runtime`, ප්‍රවර්තක විශේෂනාම, මැක්‍රෝ ප්‍රවේශ සහ පෙරනිමි සිදුවීම් චක්‍රය            |
| `macro`    | නැත                              | `#[hio::main]`、`#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`、`MockRuntimeBuilder`、`run_each_mock` |
| `sync`     | නැත                              | `hio::sync` ඒක-කර්මකල සමකාලීන මූලධර්ම                             |
| `mesh`     | නැත                              | `hio::mesh` බහු-කර්මකල අර්ධාදායනය                                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` අවහානික සහ අසමකාලීන චානල්                           |
| `net`      | පසුබද්ධ `net`                      | `hio::net` සෝකට් මූලිකය                                |
| `tcp`      | `net`                           | `hio::tcp` TCP ගල සහ අනුවීක්ෂක                              |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` ඉහළ ඝනත්වයකින් නිෂ්ක්‍රිය TCP සමූහ නිරීක්ෂණය (සාමාන්‍ය උණ්ඩ මාර්ගයේ වියදමක් නැත) |
| `udp`      | `net`                           | `hio::udp` දත්තපත්‍ර සහ සමූහයෙන් යැවීම/ලැබීම                          |
| `uds`      | `net`                           | `hio::uds` Unix වෘත්ත සෝකට්                             |
| `dns`      | `net`、`udp`、`sync`            | `hio::dns` විසඳුම්කරු                                    |
| `fs`       | පසුබද්ධ `fs`                       | `hio::fs` අසමකාලීන ගොනු                                   |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` පරිශීලක-අවකාශ TLS ප්‍රවාහ                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | `hio::cert` එක-කෝර් ගතික සහතික කැෂ් සහ ආයාත්තන ගිවිසුම               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | අත්සන් කිරීමෙන් පසු විකල්පීය කර්නල් TLS අවතලනය                            |
| `req`      | `tcp`、`dns`、`tls`、`fs`       | `hio::req` HTTP ක්ලයන්ට්                               |
| `req-json` | `req`                           | JSON request body                                          |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` HTTP සේවාදායකය                              |
| `srv-mw`   | `srv`                          | `hio::srv` සාමාන්‍ය HTTP මැදිවැඩියා                          |
| `srv-tls`  | `srv`、`tls`                   | සේවාපුරුෂ TLS හැන්ඩ්ෂේක්                                      |
| `srv-h2`   | `srv`                           | HTTP/2 සේවාපුරුෂ                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3 සේවාපුරුෂ                                        |
| `srv-cert` | `srv-tls`, `cert`              | SNI අනුව ගතිකව සහතික විශ්ලේෂණය කරන TLS සේවාදායකය                      |
| `signal`   | `hio_signal`, පසුපස `signal`     | `hio::signal` සංඥා ප්‍රවාහ                                 |
| `shm`      | `hio_queue`                     | `hio::shm` පොදු මතකය                                  |
| `watch`    | පසුබද්ධ `watch`                    | `hio::watch` වේලාව සහ බැඳීම් නිරීක්ෂණය                          |
| `proc`     | පසුබද්ධ `proc`                     | `hio::proc` උප-ප්‍රත්‍යාය                                   |
| `tty`      | පසුබද්ධ `tty`                      | `hio::tty` අන්ත තොරතුරු                                  |
| `ext`      | `hio_fs`                       | `hio_fs::ext` ෆයිල් සිස්ටම් විස්තාරණ පහසුකම් ශ්‍රිත                    |
| `bare`     | `hio_bare`                      | බේර් මෙටල් පසුබද්ධය                                             |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | `srv-h2`/`srv-h3`/`srv-cert` ඇතුළත්, `mock` සහ `bare` ඇතුළත් නොවේ |

`target_os = "none"` යටතේ `bare`、`net`、`fs`、`watch`、`proc`、`tty` සහ `shm` ස්ලයිස් කේතනය කළ හැක; සත්කාරකයට විශේෂිත `Runtime` සහ `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` වැනි සත්කාරක ස්ථරයේ කොටස් ලබාගත නොහැකි බැවින්, ඒවා සක්‍රිය කළ විට කේතනය කළ නොහැක (`unresolved import` හෝ `std` අඩු වීම).
