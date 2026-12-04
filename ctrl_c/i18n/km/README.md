# hio_ctrl_c

មាតិកា terminal, វដ្តហូរល្បែង ឬកម្មវិធីរ៉ែនដ័រ ជាធម្មតាមិនអាច `.await` នៅកណ្តាលហ្វ្រេមបានទេ។ ពេលដំណើរការទទួល `Ctrl+C` វានឹងត្រូវបានសម្លាប់ចោលក្នុងពេលបញ្ចេញព័ត៌មានកំពុងដំណើរការ ហើយស្ថានភាព terminal មិនទាន់ស្តារឡើងវិញទេ។

`hio_ctrl_c` សម្រាប់ runtime នៃ [hio](https://crates.io/crates/hio) ដាក់ឈុត listener សញ្ញាម្តងមួយ កត់ត្រា `Ctrl+C` (ជាមួយ `SIGTERM` នៅ Unix) ចូលទៅក្នុង latch ឥត lock ដែលអាចចែករំលែករវាង core បាន កូដអាជីវកម្មគ្រាន់តែត្រូវស្តុយដោយសកម្មបន្ទាប់ពីរាល់ frame បញ្ចប់។

ការចាប់សញ្ញាគ្រាន់តែបង្អាក់ពេលបញ្ចប់ការរំពឹង មិនបានបំបាត់សំណើបញ្ចប់ទេ៖ បន្ទាប់ពីរកឃើញសញ្ញា អ្នកហៅ (caller) ជាអ្នកសម្រេចថាត្រូវស្តារ terminal, រក្សាទុកវឌ្ឍនភាព ឬបញ្ចប់ផ្ទាល់។

## ការប្រើប្រាស់

កូដឧទាហរណ៍ សូមមើល [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs)។

ពាក្យបញ្ជាដំណើរការ៖ `cargo run -p hio_ctrl_c --example watch`

```rust
//! រង់ចាំ Ctrl+C ហើយរបាយលទ្ធផល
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

`watch()` ត្រូវការដំណើរការក្នុង hio runtime។ បើមតិមក `false` មានន័យថាគ្មាន runtime បច្ចុប្បន្ន ហើយប្រព័ន្ធផ្សិតរក្សាដំណើរការលក្ខណៈដើមមិនប្តូរ។

### poll ក្នុងវដ្តហូរហ្វ្រេម

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // គូរហ្វ្រេមមួយ រួចពិនិត្យមើលថាត្រូវបានទទួលការដកខណ្ឌឬទេ
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` គ្រាន់តែអាន acquire ម្តង មិនបែងចែក មិនដាក់ lock អាហាអាចហៅបានរាល់ហ្វ្រេមនៅ hot path។

### ការជូនដំណឹងរវាង core

`flag()` មតិ `hio::signal::ShutdownFlag` ជានិទ្ទិមតិមក ការ copy មានតម្លៃគឺការរាប់ reference count ម្តង អាចប្តូរទៅ core ដំណើរការផ្សេង ឬ thread រង់ចាំ ដើម្បី poll។

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // ប្តូរ flag ទៅ core ផ្សេងដែលត្រូវការដឹងអំពីការបញ្ចប់
  while !flag.hit() {
    // ...
  }
}
```

### ដំណើរការការសម្អាតម្តងមុនបញ្ចប់

`watch_with` ហៅ closure ពេលទទួលសញ្ញាជាលើកដំបូង សមស្របសម្រាប់ស្តារ terminal, រំលា ឬបញ្ចេញស្ថិតិ; សញ្ញារក្សមិនជំរុញឡើងវិញទេ។

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // ស្តារ terminal, រក្សាទុកវឌ្ឍនភាព
  }));
  // វដ្តហូរចម្បង
}
```

បើត្រូវការស្តាប់ Unix `SIGTERM` ព្រមទាំង ត្រូវប្តូរទៅ `watch_shutdown` ឬ `watch_shutdown_with`។

## ច្រក (Interface)

### CtrlC

Latch ដែលអាច copy បាន និងច្រកស្តាប់។

- `CtrlC::new()`៖ បង្កើត latch ស្ងាត់ មិនដំឡើង signal handler។
- `watch()`៖ ដំឡើងការស្តាប់ `Ctrl+C` នៅ hio runtime បច្ចុប្បន្ន មតិថាត្រឹមត្រូវដំឡើងបាន។
- `watch_shutdown()`៖ ស្តាប់ Unix `SIGTERM` បន្ថែម នៅ Windows ស្តាប់ `Ctrl+C` ប៉ុណ្ណោះ។
- `hit()`៖ តើ latch ត្រូវបានកំណត់ដោយសញ្ញា ឬសំណើដៃ រួចឬនៅ។
- `set()`៖ កំណត់ដោយដៃ អាចប្រើសម្រាប់តេស្ត, ក្តារចុចផ្ទាល់ ឬបញ្ជូនពីប្រភពបញ្ចប់ផ្សេង។
- `flag()`៖ Copy `ShutdownFlag` ជានិទ្ទិមតិមក ដើម្បីឱ្យ core ផ្សេង poll។

រាល់ពេលហៅ `watch` / `watch_shutdown` នឹងដំឡើងការងារស្តាប់ដាច់ដោយខ្លួន ការងារស្ថិតនៅ runtime បច្ចុប្បន្ន និងរក្សាទុកក្នុងជីវវិធី runtime។

### watch_with និង watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

ដំឡើងការស្តាប់នៅ runtime បច្ចុប្បន្ន និងដំណើរការ `on_signal` ម្តង នៅពេលទទួលសញ្ញាជាលើកដំបូង។ Closure ដំណើរការក្នុងការងារសញ្ញា មិនអាច block បានទេ៖ បើត្រូវការសម្អាតដោយ async គួរប្រើ channel ដើម្បីព្រេងការងារជំនួស។

មតិ `false` មានន័យថាគ្មាន hio runtime បច្ចុប្បន្ន ការស្តាប់មិនត្រូវបានដំឡើងទេ។

## ទំនាក់ទំនងជាមួយ hio::signal

Latch គ្រាន់តែយក `hio::signal::ShutdownFlag` មកប្រើឡើងវិញផ្ទាល់ គ្មានប្រព័ន្ធ channel ឬ lock ជានិទ្ទិម្ម៖

- `CtrlC` គ្រាន់តែជាស្ត្រាបសម្រាប់ `ShutdownFlag` ទាញរក runtime driver បច្ចុប្បន្នពេល `watch`។
- មូលដ្ឋានសញ្ញា deduplication និង cross-core wake-up ត្រូវបានផ្តល់ដោយ `hio::signal`; crate នេះមិនរក្សាទុក global state ទេ។
- គាំទ្រ Unix និង Windows៖ គោលដៅផ្សេង បង្ហាញកំហុសនៅពេល compile។
