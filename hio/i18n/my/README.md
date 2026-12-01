# hio

Core တစ်ခုတစ်ခုအတွက် thread-based async runtime facade။ အက်ပ်က ဤ crate တစ်ခုတည်းကိုသာ မှီခိုပြီး၊ platform backend ကို compile-time မှာ static လိုက်တွဲသည် - Linux မှာ io_uring သို့မဟုတ် epoll၊ macOS မှာ kqueue၊ Windows မှာ IOCP၊ bare-metal မှာ board က ပေးသော completion ring ကို သုံးသည်။

Layer တစ်ခုချင်းစီကို လိုအပ်သလို ဖွင့်သည် - network (TCP/UDP/UDS)၊ file၊ DNS၊ TLS၊ HTTP client၊ signal၊ timer၊ cross-core scheduling နှင့် channel။ Global work stealing မရှိ၊ cross-core shared state မရှိပင်မဟုတ် - core တစ်ခုချင်းစီက ကိုယ့် driver၊ buffer pool နှင့် task queue ကိုယ်ပိုင်ရှိပြီး၊ cross-core ဆက်သွယ်မှုက message နှင့် wake မှတစ်ဆင့်သာ ပူးပေါင်းသည်။

## အဓိက လက္ခဏာများ

- တစ်ပါးမဝင်အသုံးပြုခြင်း: အပလီကေးရှင်းက `use hio::...` သာရေးသည်၊ backend နှင့် domain package များကို feature မှတစ်ဆင့် static တွဲဆက်ပြီး၊ platform ရွေးချယ်မှုကို ခေါ်ဆိုမှုတိုင်းတွင် မပြုလုပ်ပါ။
- Core တစ်ခုတစ်ခုအတွက် အသိအမှတ်ပြု - `Runtime` တစ်ခုက core တစ်ခုကို driver လုပ်သည်၊ task များက `Send` မလိုတောင်းပါဘူး၊ driver၊ buffer pool နှင့် queue များက thread ကြား မဖြတ်သန်းပါ။
- Static platform alias များ - `PlatPlatform`၊ `PlatDriver`၊ `PlatTopo`၊ `PlatWake` ကို compile-time မှာ target system နဲ့ bind လုပ်ပြီး၊ business code များက ဒါကို မူတည်၍ monomorphize လုပ်သည်။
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

### Single-Core Runtime

`Runtime::new` က default config ဖြင့် ဖွဲ့စည်းသည်၊ backend၊ tier သို့မဟုတ် CPU pinning သတ်မှတ်လိုရင် `RuntimeBuilder` ကို သုံးပါ။

- `RuntimeBuilder::new` - default က `Backend::Auto`၊ `ProfilePreset::Balanced`၊ CPU pinning မလုပ်။
- `backend` - `Auto`၊ `IoUring`၊ `Epoll`၊ `Kqueue`၊ `Iocp` ပါဝင်သည်၊ လက်ရှိ platform မှာ မလိုက်လျောညီထွေသော loop ကို သတ်မှတ်ရင် `build` က `Unsupported` ကို ပြန်လွှတ်သည်။
- `preset` / `profile` - tier ရွေးချယ်သည်၊ သို့မဟုတ် တွက်ထုတ်ပြီးသော `HardwareProfile` ကို တိုက်ရိုက် သုံးစွဲသည်။
- `pin_cpu` / `pin_li` / `numa_local` - logical core တစ်ခု၊ core အုပ်စုတစ်ခု၊ သို့မဟုတ် အနီးကပ် NUMA node ကို bind လုပ်သည်။
- `tick_ns`၊ `sq_cap`၊ `cq_mult`၊ `fixed_fd_cap`၊ `submit_all` - timer wheel tick နှင့် ring geometry များ။
- `build` - `Runtime` ကို ဖန်တီးသည်၊ kernel က reject လုပ်သော polling သို့မဟုတ် registration များက fallback ဖြစ်ပြီး၊ `profile` က အမှန်တကယ် ဖြစ်ပျက်မှုကို အသိပေးသည်။

`Runtime` က ပေးထားသော -

- `block_on` - လက်ရှိ thread မှာ future တစ်ခုကို driver လုပ်သည်၊ ဝင်သောအခါ active driver context ကို install လုပ်သည်။
- `spawn` / `spawn_in` - `!Send` task များကို ဤ core ၏ scheduling group မှာ ထည့်သွင်းပြီး၊ await လုပ်နိုင်သော `JoinHandle` ကို ပြန်ပေးသည်။
- `spawn_blocking` - blocking closure ကို ဤ core ၏ lazy-start worker thread pool မှာ ဆောင်တာက်သည်။
- `set_group_share` / `group_share` - scheduling group ၏ fair share ကို ညှိနှိုင်းသည်။
- `driver`၊ `cap`၊ `profile`၊ `backend`၊ `pinned_cpu`၊ `local_wake`၊ `core_state` - ဤ core ၏ driver၊ capability၊ tier နှင့် wake handle များကို ဖတ်ယူသည်။
- `current_driver` / `try_current_driver` - runtime အတွင်းမှာ လက်ရှိ core driver ကို ပြန်ယူသည်။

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

### Hardware Tier များ

`ProfilePreset` မှာ `Balanced`၊ `Latency`၊ `Throughput`၊ `LowMemory` ပါဝင်သည်။ `Runtime::profile` က driver က အမှန်တကယ် လက်ခံသော ring depth၊ `poll_mode`၊ `napi`၊ `page_byte` စသည်တို့ကို ပြန်ပေးသည်၊ kernel က reject လုပ်သော request များက fallback value အဖြစ် ပေါ်လာပြီး၊ request လုပ်ထားသော value ကို အမှန်တကယ် အခြေအနေအဖြစ် မရေးသွား။

### Module Re-export များ

`hio::buf`၊ `hio::slab`၊ `hio::sync`၊ `hio::mesh`၊ `hio::chan`၊ `hio::signal`၊ `hio::net`၊ `hio::tcp`၊ `hio::udp`၊ `hio::uds`၊ `hio::fs`၊ `hio::dns`၊ `hio::tls`၊ `hio::req`၊ `hio::time`၊ `hio::topo`၊ `hio::watch`၊ `hio::shm`၊ `hio::proc` နှင့် `hio::tty` တို့ကို feature များအလိုက် သက်ဆိုင်ရာ crate ၏ type များကို ဖြစ်ထွန်းပြသသည်။ `hio::time` တွင် `sleep`၊ `timeout` နှင့် `interval` ပေးအပ်သည်; `hio::topo` တွင် topology ကို ရှာဖွေခြင်း၊ ဝိုင်းသုံးနိုင်သော core စာရင်း နှင့် core ချိတ်နှောင်ခြင်း ပေးအပ်သည်။

## Feature Gate များ

| Feature    | ဖွင့်လိုက်ရသော                  | အသစ်ထည့်သွင်းသော အလားအလာ                     |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Default    | `macro`                         | `Runtime`၊ platform alias များနှင့် macro entry      |
| `macro`    | မရှိ                           | `#[hio::main]`၊ `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`၊ `MockRuntimeBuilder`၊ `run_each_mock` |
| `sync`     | မရှိ                           | `hio::sync` single-core တူညီမှု အခြေခံများ          |
| `mesh`     | မရှိ                           | `hio::mesh` core ကြား scheduling                    |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blocking နှင့် async channels            |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`၊ `ByteBufMut`                              |
| `net`      | backend `net`                   | `hio::net` socket အခြေခံ                             |
| `tcp`      | `net`                           | `hio::tcp` TCP stream နှင့် listener                 |
| `udp`      | `net`                           | `hio::udp` datagram နှင့် batch send/receive        |
| `uds`      | `net`                           | `hio::uds` Unix domain socket                        |
| `dns`      | `net`၊ `udp`၊ `sync`           | `hio::dns` resolver                                  |
| `fs`       | backend `fs`                    | `hio::fs` async file                                 |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS stream                                |
| `req`      | `tcp`၊ `dns`၊ `tls`၊ `fs`     | `hio::req` HTTP client                               |
| `req-json` | `req`                           | JSON request body                                      |
| `signal`   | `hio_signal`                    | `hio::signal` signal stream                          |
| `shm`      | `chan`                          | `hio::shm` shared memory                             |
| `watch`    | backend `watch`                 | `hio::watch` directory နှင့် mount watching          |
| `proc`     | backend `proc`                  | `hio::proc` subprocess                               |
| `tty`      | backend `tty`                   | `hio::tty` terminal info                             |
| `ext`      | `fs`၊ `net` extension           | extended file နှင့် socket option များ               |
| `pass`     | `uds`                           | Unix domain descriptor passing                         |
| `bare`     | `hio_bare`                      | bare-metal backend                                   |
| `full`     | အားလုံး                         | full assembly                                           |

`target_os = "none"` မှာ `bare`၊ `net`၊ `fs`၊ `watch` slice များသာ ခွင့်ပြုသည် - host-specific `Runtime`၊ `chan`၊ `dns`၊ `mesh`၊ `signal`၊ `tls`၊ `mock` များက bare-metal မှာ မသုံးနိုင်ဘူး၊ ဖွင့်လိုက်ရင် `compile_error!` ဖြင့် မှတ်ချက်တိတိလင်းလင်း ပေးမည်။
