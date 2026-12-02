# hio_ctrl_c

Terminal UI, game loop, render program တို့သည် frame အလယ်၌ `.await` မပြုလုပ်နိုင်ပါ။ process က `Ctrl+C` လက်ခံရရှိသည့်အခါ output အလယ်ပိုင်းတွင် တိုက်ရိုက်သတ်ခံရပြီး၊ terminal state ကို ပြန်လည်ပြုပြင်စေရန် အချိန်မရပါ။

`hio_ctrl_c` သည် [hio](https://crates.io/crates/hio) runtime အတွက် signal listener တစ်ခုကို တစ်ကြိမ်တည်း setup လုပ်ပေးပြီး၊ `Ctrl+C` (Unix တွင် `SIGTERM` ကိုပါ) ကို core များအားလုံးတွင် share လုပ်နိုင်သော lock မလိုသည့် latch တွင် မှတ်တမ်းတင်ပေးပါသည်။ business code သည် frame တစ်ခုစီ ပြီးဆုံးပြီးနောက် တက်ကြွစွာ poll လုပ်ရုံဖြလေ့။

Signal ကို ဖမ်းယူခြင်းသည် termination အချိန်ကို အနားတင်ရုံသာဖြစ်ပြီး exit request ကို နှစ်သိမ့်မည်မဟုတ်ပါ။ signal ကို ရှာဖွေတွေ့ရှိပြီးနောက် caller က terminal ပြန်လည်ပြုပြင်ခြင်း၊ progress သိမ်းဆည်းခြင်း သို့မဟုတ် တိုက်ရိုက် exit လုပ်ခြင်းကို ဆုံးဖြတ်ရပါမည်။

## အသုံးပြုနည်း

Demo code ကို [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs) တွင် ကြည့်ရှုနိုင်ပါသည်။

Run လုပ်ရန် command: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Ctrl+C ကို စောင့်ဆိုင်းပြီး ရလဒ်ကို တင်ပြခြင်း
//!
//! cargo run -p hio_ctrl_c --example watch

use std::time::Duration;

use hio::time::sleep;
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch(), "requires a running hio runtime");

  println!("Press Ctrl+C to exit");
  while !sig.hit() {
    sleep(Duration::from_millis(100)).await;
  }
  println!("Interrupted");
}
```

`watch()` သည် hio runtime အတွင်းတွင်သာ run လုပ်ရပါမည်။ `false` ပြန်ပေးခြင်းသည် လက်ရှိ runtime မရှိကြောင်း ပြပါသည်၊ ထိုအခါ OS ၏ default behavioral pattern မှာ ပြောင်းလဲမှုမရှိပါ။

### Frame loop တွင် poll လုပ်နည်း

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // frame တစ်ခု render လုပ်ပြီးနောက် interrupt လက်ခံရရှိကြောင်း စစ်ဆေးခြင်း
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` သည် acquire read တစ်ကြိမ်သာ ပြုလုပ်ပြီး၊ allocation မရှိ၊ lock မရှိ၊ hot path တွင် frame တစ်ခုစီတွင် ခေါ်နိုင်ပါသည်။

### Cross-core notification

`flag()` သည် bottom-level `hio::signal::ShutdownFlag` ကို ပြန်ပေးပြီး၊ clone လုပ်ရန် ကုန်ကျစရိတ်သည် reference count တစ်ကြိမ်သာဖြစ်ပါသည်။ core အခြားများ သို့မဟုတ် blocking thread များထံ ပေးအပ်ပြီး poll လုပ်နိုင်ပါသည်။

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // flag ကို exit ကို သိရှိရန် လိုအပ်သော core အခြားများထံ ပေးအပ်ခြင်း
  while !flag.hit() {
    // ...
  }
}
```

### Exit မပြုလုပ်မီ cleanup တစ်ကြိမ် လုပ်ခြင်း

`watch_with` သည် signal ပထမဆုံး လက်ခံရရှိသည့်အခါ closure ကို call လုပ်ပြီး၊ terminal ပြန်လည်ပြုပြင်ခြင်း၊ disk flush လုပ်ခြင်း သို့မဟုတ် statistics ပရင့်ထုတ်ခြင်းများအတွက် သင့်လျော်ပါသည်။ signal ထပ်မံလာပါက ထပ်မံ trigger မလုပ်ပါ။

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // terminal ပြန်လည်ပြုပြင်ခြင်း၊ progress သိမ်းဆည်းခြင်း
  }));
  // main loop
}
```

Unix `SIGTERM` ကိုလည်း တစ်ပြိုင်နက် monitor လုပ်ရန်လိုပါက `watch_shutdown` သို့မဟုတ် `watch_shutdown_with` ကို အသုံးပြုပါ။

## API

### CtrlC

Clone လုပ်နိုင်သော latch နှင့် listener entry point များ။

- `CtrlC::new()` — လေးလွတ်လွတ် latch တစ်ခုကို create လုပ်ပြီး၊ signal handler မ setup လုပ်ပါ။
- `watch()` — လက်ရှိ hio runtime တွင် `Ctrl+C` listener ကို setup လုပ်ပြီး၊ setup အောင်မြင်ခြင်းကို ပြန်ပေးပါသည်။
- `watch_shutdown()` — Unix `SIGTERM` ကို အပေါင်းစား monitor လုပ်ပြီး၊ Windows တွင် `Ctrl+C` သာ monitor လုပ်ပါသည်။
- `hit()` — latch က signal သို့မဟုတ် manual request ဖြင့် set မှီရှိပါပြီ။
- `set()` — manual ဖြင့် set လုပ်ခြင်း၊ test, custom key သို့မဟုတ် exit source အခြားများကို forward လုပ်ရန် အသုံးပြုနိုင်ပါသည်။
- `flag()` — bottom-level `ShutdownFlag` ကို clone လုပ်ပြီး၊ core အခြားများအတွက် poll လုပ်ရန် ပေးအပ်ပါသည်။

`watch` / `watch_shutdown` ကို ခေါ်တိုင်း listener task သီးခြားတစ်ခုစီ setup လုပ်ပေးပြီး၊ task များသည် လက်ရှိ runtime အတွက် ဖြစ်ပြီး၊ runtime lifecycle အတွင်းတွင် maintain လုပ်ပေးပါသည်။

### watch_with နှင့် watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

လက်ရှိ runtime တွင် listener ကို setup လုပ်ပြီး၊ signal ပထမဆုံး လက်ခံရရှိသည့်အခါ `on_signal` ကို တစ်ကြိမ်သာ execute လုပ်ပါသည်။ closure သည် signal task အတွင်းတွင် run လုပ်ပြီး၊ block မလုပ်သင့်ပါ။ async cleanup လိုအပ်ပါက channel မှတစ်ဆင့် business task ကို wake up လုပ်ရပါမည်။

`false` ပြန်ပေးခြင်းသည် လက်ရှိ hio runtime မရှိကြောင်း ပြပြီး၊ listener မ setup လုပ်ရပါ။

## hio::signal နှင့် ဆက်စပ်မှု

Latch သည် `hio::signal::ShutdownFlag` ကို တိုက်ရိုက် reuse လုပ်ပြီး၊ channel သို့မဟုတ် lock အတွဲ ဒုတိယ မရှိပါ:

- `CtrlC` သည် `ShutdownFlag` ၏ thin wrapper သာဖြစ်ပြီး၊ `watch` လုပ်သည့်အခါ လက်ရှိ runtime driver ကို ရှာဖွေပေးသည့်တာဝန်ရှိပါသည်။
- Signal backend, deduplication နှင့် cross-core wakeup ကို `hio::signal` က ပေးအပ်ပါသည်။ ဤ crate သည် global state မှာ ဘာမှ မ register လုပ်ပါ။
- Unix နှင့် Windows ကို support လုပ်ပါသည်။ target အခြားများသည် compile time တွင် error ပြပါသည်။
