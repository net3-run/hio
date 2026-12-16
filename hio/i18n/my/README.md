# hio

core တစ်ခုစီအတွက် thread တစ်ခုတည်းဖြင့် လည်ပတ်သော async runtime မျက်နှာစာ။ application သည် ဤ crate တစ်ခုတည်းကိုသာ မှီခိုသည်။ platform backend ကို compile time တွင် static အဖြစ် ရွေးချယ်သတ်မှတ်ထားသည် − Linux တွင် io_uring သို့မဟုတ် epoll၊ macOS တွင် kqueue၊ Windows တွင် IOCP၊ bare metal တွင် board မှ ပံ့ပိုးပေးသော completion ring။

package အမည်နှင့် library အမည် နှစ်ခုစလုံးမှာ `hio` ဖြစ်သည်။ scheduling group၊ channel အမျိုးအစား tag များနှင့် kTLS အသွင်ပြောင်းခြင်း စသည့် ချိတ်ဆက်ရေး symbol များကို `#[doc(hidden)]` အဖြစ် သတ်မှတ်ထားသည်။ `DriverCfg`၊ `PollMode` စသည့် backend စာချုပ်များကို `hio::r#trait` မှတစ်ဆင့် ဖော်ထုတ်ပေးမည်ဖြစ်ပြီး၊ အများသိမြင်နိုင်သော မျက်နှာပြင်ကို အောက်ပါ module များအတိုင်း သတ်မှတ်ထားသည်။

Layer တစ်ခုချင်းစီကို လိုအပ်သလို ဖွင့်သည် - network (TCP/UDP/UDS)၊ file၊ DNS၊ TLS၊ HTTP client၊ signal၊ timer၊ cross-core scheduling နှင့် channel။ Global work stealing မရှိ၊ cross-core shared state မရှိပင်မဟုတ် - core တစ်ခုချင်းစီက ကိုယ့် driver၊ buffer pool နှင့် task queue ကိုယ်ပိုင်ရှိပြီး၊ cross-core ဆက်သွယ်မှုက message နှင့် wake မှတစ်ဆင့်သာ ပူးပေါင်းသည်။

## အဓိက လက္ခဏာများ

- တစ်ပါးမဝင်အသုံးပြုခြင်း: အပလီကေးရှင်းက `use hio::...` သာရေးသည်၊ backend နှင့် domain package များကို feature မှတစ်ဆင့် static တွဲဆက်ပြီး၊ platform ရွေးချယ်မှုကို ခေါ်ဆိုမှုတိုင်းတွင် မပြုလုပ်ပါ။
- Core တစ်ခုတစ်ခုအတွက် အသိအမှတ်ပြု - `Runtime` တစ်ခုက core တစ်ခုကို driver လုပ်သည်၊ task များက `Send` မလိုတောင်းပါဘူး၊ driver၊ buffer pool နှင့် queue များက thread ကြား မဖြတ်သန်းပါ။
- static platform alias များ − `PlatPlatform`၊ `PlatDriver` နှင့် `PlatTopo` တို့သည် compile time တွင် target system နှင့် ချိတ်ဆက်ထားပြီး၊ လုပ်ငန်း code များသည် ယင်းတို့အပေါ် အခြေခံ၍ monomorphize ပြုလုပ်သည်။ `PlatWake` သည် `local_wake` မှ ပြန်ပေးသော wake handle ဖြစ်သည်။
- Hardware tier များ - `RuntimeBuilder` က preset နှင့် hardware probe မှ ring depth၊ wait mode၊ blocking pool cap ကို တွက်ထုတ်ပြီး၊ `Runtime::profile` က အမှန်တကယ် အလုပ်လုပ်နေသော ဂဏန်းများကို အသိပေးသည်။
- ဂဏန်းနှစ်မျိုးဝင်ပေါက်: `Runtime::block_on` ကို လက်ဖြင့် လှုံ့ဆော်သည်၊ `#[hio::main]` နှင့် `#[hio::test]` မှာ compile-time တွင် single-core သို့မဟုတ် symmetric multi-core entry ကို တွဲဆက်သည်။
- Orthogonal feature များ - network၊ file၊ DNS၊ TLS၊ HTTP၊ signal၊ channel၊ cross-core mesh တစ်ခုချင်းစီကို gate ထားပြီး၊ ဖွင့်မထားသော layer များက dependency graph မှာ မဝင်ပါ။
- Bare-metal facade - `target_os = "none"` မှာ `#![no_std]` + `alloc` ဖြင့် compile လုပ်ပြီး၊ domain type များကို ထိန်းသိမ်းကာ host-specific `Runtime` ကို ဖယ်ရှားသည်။

## အသုံးပြုပုံနှင့် Interface

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Single-core runtime ကို ဖွဲ့စည်းပြီး၊ event loop ကို လက်ရှိ thread နဲ့ bind လုပ်သည်။
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Task များက `Send` မလို၊ `Rc`၊ `RefCell` စသည်တို့ကဲ့သို့ single-thread state များကို capture လုပ်နိုင်သည်။
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### တစ်ကားနုန်း လည်ပတ်ချိန်

`Runtime::new` က default config ဖြင့် ဖွဲ့စည်းသည်၊ backend၊ tier သို့မဟုတ် CPU pinning သတ်မှတ်လိုရင် `RuntimeBuilder` ကို သုံးပါ။

- `RuntimeBuilder::new` - default က `Backend::Auto`၊ `ProfilePreset::Balanced`၊ CPU pinning မလုပ်။
- `backend` - `Auto`၊ `IoUring`၊ `Epoll`၊ `Kqueue`၊ `Iocp` ပါဝင်သည်၊ လက်ရှိ platform မှာ မလိုက်လျောညီထွေသော loop ကို သတ်မှတ်ရင် `build` က `Unsupported` ကို ပြန်လွှတ်သည်။
- `preset` / `profile` - tier ရွေးချယ်သည်၊ သို့မဟုတ် တွက်ထုတ်ပြီးသော `HardwareProfile` ကို တိုက်ရိုက် သုံးစွဲသည်။
- `pin_cpu` / `pin_li` / `numa_local` - logical core တစ်ခု၊ core အုပ်စုတစ်ခု၊ သို့မဟုတ် အနီးကပ် NUMA node ကို bind လုပ်သည်။
- `tick_ns`၊ `sq_cap`၊ `cq_mult`၊ `fixed_fd_cap`၊ `submit_all` - timer wheel tick နှင့် ring geometry များ။
- `build` - `Runtime` ကို ဖန်တီးသည်၊ kernel က reject လုပ်သော polling သို့မဟုတ် registration များက fallback ဖြစ်ပြီး၊ `profile` က အမှန်တကယ် ဖြစ်ပျက်မှုကို အသိပေးသည်။

`Runtime` က ပေးထားသော -

- `block_on` - လက်ရှိ thread မှာ future တစ်ခုကို driver လုပ်သည်၊ ဝင်သောအခါ active driver context ကို install လုပ်သည်။
- `spawn` / `spawn_in` − `!Send` task များကို ဤ core ၏ scheduling group ထဲသို့ ထည့်သွင်းပြီး၊ စောင့်ဆိုင်းနိုင်သော `JoinHandle` ကို ပြန်ပေးသည်။ scheduling group နှင့် share tuning အစိတ်အပိုင်းများကို `hio::rt::tuning` မှ ယူသည်။
- `spawn_blocking` - blocking closure ကို ဤ core ၏ lazy-start worker thread pool မှာ ဆောင်တာက်သည်။
- `set_group_share` / `group_share` - scheduling group ၏ fair share ကို ညှိနှိုင်းသည်။
- `driver`၊ `cap`၊ `profile`၊ `backend`၊ `pinned_cpu`၊ `local_wake`၊ `core_state` - ဤ core ၏ driver၊ capability၊ tier နှင့် wake handle များကို ဖတ်ယူသည်။
- `current_driver` / `try_current_driver` - runtime အတွင်းမှာ လက်ရှိ core driver ကို ပြန်ယူသည်။

### အချက်ပြများနှင့် Ctrl+C

`hio::signal` သည် signal stream များ၊ တစ်ကြိမ်သာ စောင့်ဆိုင်းနိုင်သည့် လုပ်ဆောင်ချက်များ၊ reload နှင့် shutdown latch များကို ထုတ်ဖော်ပြပေးပြီး လက်ရှိ runtime သို့ အလိုအလျောက် ချိတ်ဆက်ထားသော Ctrl+C ဝင်ပေါက်ကိုလည်း ပံ့ပိုးပေးသည်။ `ShutdownFlag` သည် Ctrl+C (`watch_ctrl_c_shutdown` တွင် Unix ၏ `SIGTERM` လည်း ပါဝင်သည်) ကို core အချင်းချင်း မျှဝေအသုံးပြုနိုင်သော latch တစ်ခုတွင် မှတ်တမ်းတင်သဖြင့် စောင့်ဆိုင်း၍မရသော frame loop များအနေဖြင့် frame တစ်ခုနှင့်တစ်ခုကြားတွင် `hit` ကိုသာ poll လုပ်နိုင်သည်။

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // runtime အပြင်ဘက်မှ ခေါ်ဆိုပါက error ပြန်ပေးပြီး false အဖြစ် ပေါင်းစပ်သွားတော့မည် မဟုတ်။
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // terminal ကို မူလအတိုင်း ပြန်လည်ထူထောင်ကာ အကျဉ်းချုပ်ကို ထုတ်ပြပြီးနောက် ထွက်သွားမည်။
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`：latch ဖန်တီးခြင်း၊ poll လုပ်ခြင်း၊ signal အမျိုးအစားကို ဖတ်ရှုခြင်း၊ လက်ဖြင့် set လုပ်ခြင်းနှင့် reset လုပ်ခြင်း။
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`：လက်ရှိ runtime တွင် Ctrl+C နှင့် shutdown signal တို့ကို အသီးသီး စောင့်ကြည့်ပြီး delivery များကို ရှိပြီးသား latch ထဲသို့ မှတ်တမ်းတင်ကာ backend `SignalWatch` ကို ပြန်ပေးသည်။ runtime အပြင်ဘက်မှ ခေါ်ဆိုပါက error ပြန်ပေးသည်။
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`：ပထမဆုံး delivery အတွက် callback ကို တစ်ကြိမ်သာ execute လုပ်ပြီး task သည် လက်ရှိ runtime ၏ ပိုင်ဆိုင်မှုအောက်တွင် ဆက်လက်တည်ရှိသည်။

`SignalWatch` ကို drop လုပ်သောအခါ handle ကိုသာ ဖယ်ရှားပြီး listen task သည် runtime နှင့်အတူ ဆက်လက်ရှင်သန်နေသည်။ cancel လုပ်လိုပါက ၎င်း၏ `abort` ကို ခေါ်ဆိုပါ။

### ပုံသေ buffer

`hio::fs` သည် backend တွင် အကောင်အထည်ဖော်ပြီးဖြစ်သော registered buffer ဖတ်ခြင်း/ရေးခြင်းကို ဖော်ထုတ်ပေးသည်; ခေါ်သုံးသူသည် `io_uring` type ကို အမည်ပေးရန် မလိုအပ်ပါ −

- `fixed_buf` − လက်ရှိ driver သည် registered buffer များကို ပုံသေထားခြင်း ရှိ၊ မရှိ; `epoll`၊ `kqueue` နှင့် IOCP တို့သည် `false` ကို ပြန်ပေးသည်; bare metal တွင် ဤ facade အုပ်စုကို မပံ့ပိုးပါ။
- `register_buf_li` / `unregister_buf_li` − ဆက်တိုက် memory တစ်ပိုင်းကို fixed buffer အဖြစ် မှတ်ပုံတင်သည်; မှတ်ပုံတင်ထားစဉ်အတွင်း ဤ memory ကို လွှတ်ပေးခြင်း သို့မဟုတ် ပြန်လည်ခွဲဝေခြင်း မပြုရပါ။

မှတ်ပုံတင်ပြီးနောက်၊ သာမန် `read_at` / `write_at` သည် buffer တစ်ခုလုံးကို registered slot တစ်ခုအတွင်း ကျရောက်နေပါက အလိုအလျောက် `READ_FIXED` / `WRITE_FIXED` သို့ ပြောင်းလဲအသုံးပြုမည်ဖြစ်ပြီး၊ slot အပြင်ဘက်တွင် ကျန်ရှိနေသော buffer များမှာမူ သာမန်လမ်းကြောင်းအတိုင်း ဆက်လက်သွားမည်ဖြစ်သည်။ fixed transfer များသည် buffer ပိုင်ဆိုင်မှုကို ဆက်လက်ထမ်းဆောင်ထားဆဲဖြစ်ပြီး၊ future ကို cancel လုပ်သောအခါ driver သည် buffer ကို completion အထိ ထိန်းသိမ်းထားမည်ဖြစ်သောကြောင့်၊ သီးခြား raw pointer interface များ မလိုအပ်ပါ။ မှတ်ပုံတင်ခြင်း မအောင်မြင်ရသည့် အဖြစ်များသော အကြောင်းရင်းမှာ kernel ၏ locked-memory ကန့်သတ်ချက်ဖြစ်ပြီး၊ ထိုအချိန်တွင် `fixed_buf` သည် `true` ဖြစ်နေဆဲဖြစ်သောကြောင့်၊ ခေါ်သုံးသူသည် `register_buf_li` ၏ ပြန်ပေးတန်ဖိုးအရ မှတ်ပုံတင်ခြင်းကို ဆက်လက်ပြုလုပ်မည်/မပြုလုပ်မည်ကို ဆုံးဖြတ်သင့်သည်။ `unregister_buf_li` သည် `unsafe` ဖြစ်သည် − fixed transfer အားလုံး ပြီးဆုံးပြီးမှသာလျှင် မှတ်ပုံတင်ခြင်းကို ဖျက်သိမ်းရမည်။

### Multi-Core နှင့် Macro Entry

`run_each` က core တစ်ခုချင်းစီအတွက် bind လုပ်ထားသော `Runtime` ကို ဖွဲ့စည်းပြီး၊ closure တစ်ခုတည်းပေါ်မှာ symmetric အဖြစ် run လုပ်ကာ၊ နောက်ဆုံးမှာ core စဉ်အလိုက် ရလဒ်များကို စုစည်းသည်။

```rust
use hio_trait::Placement;

// Core 4 လုံးတစ်ခုချင်းစီက ကိုယ့် index ကို ပြန်လွှတ်သည်။
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` နှင့် `#[hio::test]` ကို [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) မှ `macro` feature အောက် re-export လုပ်သည်။ Default `mode = "master"` ဖြစ်သည်; `mode = "each"` မှာ core တစ်ခုစီတွင် copy တစ်ခုစီ လည်ပတ်ပြီး 0-th core ၏ တန်ဖိုးကို ပြန်ပေးသည်။

```rust
use std::io;

// Compile-time မှာ single-core entry ကို assemble လုပ်သည်။
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP ဆာဗာ

`srv` feature ကို enable လုပ်ပြီးနောက် `hio::srv` သည် `hio_srv` ကို လက်ရှိ platform driver နှင့် ချိတ်ဆက်ပေးပြီး လက်ရှိ runtime ကို အလိုအလျောက် ရယူသည့် `Server::bind` နှင့် `with_ctrl_c` တို့ကို ပံ့ပိုးပေးသည်：

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // listen address ကို runtime core ပေါ်တွင် bind လုပ်ပြီး Ctrl+C latch ကိုလည်း အတူတကွ တပ်ဆင်မည်။
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`：လက်ရှိ runtime core၊ ရှင်းလင်းစွာ ဖော်ပြထားသော network core သို့မဟုတ် listen လုပ်ပြီးသော socket တစ်ခုနှင့် bind လုပ်သည်။
- `with_ctrl_c`：`serve` က တစ်ကြိမ်သာ enable လုပ်သည့် Ctrl+C / `SIGTERM` monitor ကို တပ်ဆင်ပေးပြီး `ShutdownFlag::new()` ကို pass လုပ်ခြင်းနှင့် ညီမျှသည်။
- `as_inner` / `into_inner`：driver parameter များကို ရှင်းလင်းစွာ ဖော်ပြထားသော `hio_srv::Server` ကို ပြန်လည်ရယူသည်။
- `with_tls` နှင့် `serve_h3` တို့ကို `srv-tls` နှင့် `srv-h3` feature များက အသီးသီး ထည့်သွင်းပေးသည်။

### Hardware Tier များ

`ProfilePreset` မှာ `Balanced`၊ `Latency`၊ `Throughput`၊ `LowMemory` ပါဝင်သည်။ `Runtime::profile` က driver က အမှန်တကယ် လက်ခံသော ring depth၊ `poll_mode`၊ `napi`၊ `page_byte` စသည်တို့ကို ပြန်ပေးသည်၊ kernel က reject လုပ်သော request များက fallback value အဖြစ် ပေါ်လာပြီး၊ request လုပ်ထားသော value ကို အမှန်တကယ် အခြေအနေအဖြစ် မရေးသွား။

### Module Re-export များ

`hio::buf`၊ `hio::sync`၊ `hio::mesh`၊ `hio::chan`၊ `hio::signal`၊ `hio::net`၊ `hio::tcp`၊ `hio::idle`၊ `hio::udp`၊ `hio::uds`၊ `hio::fs`၊ `hio::dns`၊ `hio::tls`၊ `hio::cert`၊ `hio::req`၊ `hio::srv`၊ `hio::time`၊ `hio::topo`၊ `hio::watch`၊ `hio::shm`၊ `hio::proc` နှင့် `hio::tty` တို့သည် feature များအလိုက် သက်ဆိုင်ရာ crate များ၏ type များကို ဖော်ထုတ်ပေးသည်။ `hio::rt` သည် `Runtime`၊ `CoreCtx`၊ `run_each` နှင့် static platform alias များ (`PlatWake` ပါဝင်) ကို ပံ့ပိုးပေးပြီး ၎င်း၏ `tuning` submodule တွင် scheduling group၊ preemption နှင့် core state tuning များကို ဖော်ထုတ်ပေးသည်။ `hio::r#trait` သည် `DriverCfg`၊ `PollMode` နှင့် `SetupTier` စသည့် backend contract များကို ပံ့ပိုးပေးသည်။ `hio::time` သည် `sleep`၊ `timeout`၊ `interval`၊ `TimerSlot` နှင့် wall-clock reading ကို ပံ့ပိုးပေးသည်။ `hio::slab` သည် intrusive linked list၊ `WakerSlot`၊ `WeakHookList` နှင့် deferred queue များကို ထပ်မံ re-export ပြုလုပ်သည်။ `hio::buf` သည် `ManagedBuf` နှင့် pooled copy primitive များကို ထပ်မံ re-export ပြုလုပ်သည်။ `hio::sync` တွင် `watch` broadcast channel ပါဝင်သည်။ `hio::topo` သည် topology detection၊ available core list နှင့် core binding များကို ပံ့ပိုးပေးသည်။ `hio::tcp` သည် ထို့အပြင် `listen`၊ `listen_reused`၊ `connect` နှင့် `connect_host` များကို ပံ့ပိုးပေးသည်။ `hio::idle` သည် `idle` feature အောက်တွင် `IdleTcpSet`၊ `IdleEvent`၊ `IdleKey`၊ `idle_set`၊ `idle_set_with` နှင့် `idle_set_on` များကို ပံ့ပိုးပေးသည်။ `hio::dns` သည် `tcp` feature အောက်တွင် `connect_happy` နှင့် `connect_happy_with` များကို re-export ပြုလုပ်သည်။ `hio::tls` သည် `TlsSplit`၊ `TlsReadHalf`၊ `TlsReadIo`၊ `TlsWriteHalf` နှင့် `ktls_compiled` များကို re-export ပြုလုပ်သည်။ `hio::cert` သည် `cert` feature အောက်တွင် `hio_cert` နှင့် `hio_cert_trait` များကို စုစည်း re-export ပြုလုပ်သည်။ `hio::signal` သည် ထို့အပြင် `ShutdownFlag`၊ `ReloadFlag`၊ `PlatSignal`၊ `PlatControl`၊ `open_signal`၊ `open_control`၊ `watch_reload` နှင့် `watch_ctrl_c*` များကို ပံ့ပိုးပေးသည်။ Thread context accessor များနှင့် post-wake hook များကို crate root မှ တစ်သမတ်တည်း ရယူနိုင်သည်—`current_driver`၊ `current_net_core`၊ `current_resolver` (၎င်း၏ `try_` ပုံစံများပါဝင်) နှင့် `register_wake_hook` / `unregister_wake_hook` တို့ဖြစ်သည်။

## Feature Gate များ

| Feature    | ဖွင့်လိုက်ရသော                  | အသစ်ထည့်သွင်းသော အလားအလာ                     |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| ပုံမှန်       | `macro`၊ `epoll`၊ `uring`       | `Runtime`၊ platform alias များ၊ macro ဝင်ပေါက်များနှင့် ပုံမှန် event loop            |
| `macro`    | မရှိ                           | `#[hio::main]`၊ `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`၊ `MockRuntimeBuilder`၊ `run_each_mock` |
| `sync`     | မရှိ                           | `hio::sync` single-core တူညီမှု အခြေခံများ          |
| `mesh`     | မရှိ                           | `hio::mesh` core ကြား scheduling                    |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blocking နှင့် async channels            |
| `net`      | backend `net`                   | `hio::net` socket အခြေခံ                             |
| `tcp`      | `net`                           | `hio::tcp` TCP stream နှင့် listener                 |
| `idle`    | `tcp`၊ `hio_tcp/idle`           | `hio::idle` ၏ အကြပ်အတည်းမြင့်မားသော idle TCP အစုလိုက် listen လုပ်ခြင်း（ပုံမှန် hot path တွင် overhead သုည） |
| `udp`      | `net`                           | `hio::udp` datagram နှင့် batch send/receive        |
| `uds`      | `net`                           | `hio::uds` Unix domain socket                        |
| `dns`      | `net`၊ `udp`၊ `sync`           | `hio::dns` resolver                                  |
| `fs`       | နောက်ဆုံးပိုင်း `fs`                       | `hio::fs` အချိန်မရွေး ဖိုင်                                   |
| `tls`      | `hio_tls`၊ `hio_req?/tls`       | `hio::tls` ၏ user-space TLS stream                             |
| `cert`     | `tls`၊ `hio_cert`၊ `hio_cert_trait` | `hio::cert` ၏ single-core dynamic certificate cache နှင့် loading contract               |
| `ktls`     | `tls`၊ `hio_tls/ktls`၊ `hio_linux/ktls` | handshake ပြီးနောက် ရွေးချယ်အသုံးပြုနိုင်သော kernel TLS offload                            |
| `req`      | `tcp`၊ `dns`၊ `tls`၊ `fs`     | `hio::req` HTTP client                               |
| `req-json` | `req`                           | JSON request body                                      |
| `srv`      | `hio_srv`၊ `tcp`၊ `signal` | `hio::srv` HTTP ဆာဗာ                              |
| `srv-mw`   | `srv`                          | `hio::srv` ၏ ယေဘုယျ HTTP middleware                          |
| `srv-tls`  | `srv`、`tls`                   | ဆာဗာဘက် TLS handshake                                      |
| `srv-h2`   | `srv`                           | HTTP/2 ဆာဗာ                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3 ဆာဗာ                                        |
| `srv-cert` | `srv-tls`၊ `cert`              | SNI အလိုက် dynamic certificate ဖြေရှင်းပေးသည့် TLS server                      |
| `signal`   | `hio_signal`၊ နောက်ဆုံးပိုင်း `signal`     | `hio::signal` signal လမ်းကြောင်း                                 |
| `shm`      | `hio_queue`                     | `hio::shm` မျှဝေသိမ်းသုံး memory                                  |
| `watch`    | backend `watch`                 | `hio::watch` directory နှင့် mount watching          |
| `proc`     | နောက်ဆုံးပိုင်း `proc`                     | `hio::proc` သား process                                   |
| `tty`      | နောက်ဆုံးပိုင်း `tty`                      | `hio::tty` terminal အချက်အလက်                                  |
| `ext`      | `hio_fs`                       | `hio_fs::ext` ဖိုင်စနစ် extension ဝက်သား function များ                    |
| `bare`     | `hio_bare`                      | bare-metal backend                                   |
| `full`     | `macro`၊ `sync`၊ `mesh`၊ `chan`၊ `idle`၊ `tcp`၊ `udp`၊ `uds`၊ `shm`၊ `watch`၊ `ext`၊ `proc`၊ `tty`၊ `signal`၊ `dns`၊ `fs`၊ `tls`၊ `cert`၊ `req-json`၊ `srv-mw`၊ `srv-h2`၊ `srv-h3`၊ `srv-cert` | `srv-h2`/`srv-h3`/`srv-cert` ပါဝင်ပြီး `mock` နှင့် `bare` မပါဝင် |

`target_os = "none"` တွင် `bare`、`net`、`fs`、`watch`、`proc`、`tty` နှင့် `shm` feature slice များကို compile လုပ်နိုင်သည်။ Host သီးသန့်သုံး `Runtime` နှင့် `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` စသည်တို့ကဲ့သို့သော host layer များ မရရှိနိုင်ပါ၊ အသုံးပြုလိုက်လျှင် compile လုပ်၍မရမည် (`unresolved import` သို့မဟုတ် `std` မရှိခြင်း)။
