[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

کتێبخانەی گشتپلاتفۆمی سیگناڵی پرۆسا، بارکردنەوەی گەرم و وەستاندنی ڕەوشتی لە hio.

سیستەمە کارپێکەرە جیاوازەکان لە هێرشەوە بە ڕێگای `hio_trait::SignalDriver` ڕێککەوتنی سیگناڵی یەکگرتوو بۆ دەرەوە دەپەخشن. لەسەر ئەوە، `hio_signal` جیاوازییە پلاتفۆمەکانی شاراوە دەکات و ڕووەنی سیگناڵی پەرچێنراوی چەند سیگناڵ، چاوەڕوانیی هاوسەنگی یەک جار، ڕوودای کۆنترۆڵی خزمەتگوزاری یەکگرتووی `Control`، نیشانەی بارکردنەوە و وەستاندنی بێ قوفڵی نێوان تڕیدەکان، و چاودێری گەڕاندنەوەی هەمان کاتی ئامادەکراو دەبەخشت.

بارکردنەوە و وەستاندن لە قاتە ڕێککەوتنیان هەردوو کۆمەڵەی سیگناڵی یەکتر هەڵبەسەرن: Unix `SIGHUP` بۆ بارکردنەوە بەکاردەهێنێت، Windows ڕووداوی داخستنی کۆنسۆڵ بۆ وەستاندن. پرۆسای دیێمۆن بۆیە پەنجەرەی داخستن بە هەڵە نادرێژێت بۆ بارکردنەوەی گەرم، و ڕاکردنیش بە هەڵە نادرێژێت بۆ وەستاندن.

گەڕان بە `watch_with`، `ShutdownFlag::watch` یان `ReloadFlag::watch` پێش گەڕانەوە، تۆمارکردنی دەستکاریکاری سیگناڵی سیستەمە کارپێکەر بە هەمان کاتی تەواو دەکات. سیگناڵێک پاش گەڕانەوەی بەم زووانی بگات، ڕووەنی پشتەوە دەخاتە ڕیزبەندیی دەستە، و لە دەوی چاوەڕوانیی یەکەمی کرداری هاوسەنگی لەناو نایات.

## خاڵە ڕوونکەرەوەکان

- بێ کۆمپایلە کرداری پلاتفۆم: ناو پاکێتەکە هیچ `#[cfg]` نییە، هەموو بۆ `SignalDriver` و `SignalSet` نووسراون.
- چاوەڕوانیی بەردەوام سیگناڵ لەناو نایات: `Signal` لە ماوەی ژیانیان سیگناڵە ڕێکدراوەکان بەردەوام ڕاکەوتووێن، و ڕووداوەکانی دێن لە نێوان دوو `recv` لە چاوەڕوانیی داهاتوودا بە خێرایی گەڕدراونەوە.
- ڕوودای کۆنترۆڵی یەکگرتوو: `Control` بە یەک `recv` سیگناڵە بارکردنەوە و وەستاندنیان هەمان کاتی وەردەگرێت و بەپێی جۆری سیگناڵ بۆ `ControlEvent` وەردەگۆڕدرێت؛ سیگناڵێک هەمان کاتی لە دوو کۆمەڵدا بێت بە بارکردنەوە دەدرێژدرێتەوە.
- گەڕانەوەی بێ قوفڵی نێوان تڕیدەکان: `ShutdownFlag` بە بارۆمێکی ئاتۆمی یەک بایت تۆمار دەکات ئایا وەستاوە یان نا و `SignalKind`ی دیاریکراو، `ReloadFlag` بە نەوەی بەردەوام بەرزبوونەوە، چەند تڕیدێک هەر یەک ڕاستەووی خۆی بۆ پشکنینی بارکردنەوە ڕادەڕێژن.
- ڕێکخستن بە هەمان کاتی بۆ ڕێگەپێدانی شەڕی ڕادەی: کردنەوەی چاودێریی پشتەوە پێش لەدایکبوونی کردار؛ ئەگەر تڕیدی ئێستا `hio_exec` ڕادەکێشێت نەکات، دەستەیەک بەم زووانی ئازاد دەکرێت و `SignalError::NoRuntime` گەڕدراوە.

## ڕیزبەندیی فایلەکان

| فایل                | ناوەڕۆک                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | تێکڕای پاکێتی و گەڕاندنەوەی نیشانە کراوەکان.                                                            |
| `src/error.rs`      | پێناسەی هەڵەی `SignalError` و گۆڕینی `io::Error`.                                         |
| `src/signal.rs`     | ڕووەنی سیگناڵی پەرچێنراوی `Signal`، چاوەڕوانیی هاوسەنگی یەک جار و ڕوودای کۆنترۆڵی یەکگرتووی `Control`.                         |
| `src/flag.rs`       | نیشانەی وەستاندنی `ShutdownFlag`، نەوەی بارکردنەوەی `ReloadFlag`، پاسەوانی کرداری `SignalWatch` و چاودێری گەڕاندنەوە. |
| `examples/watch.rs` | نموونەی ڕاهێنانی ڕوودای کۆنترۆڵی یەکگرتوو، گەڕانەوەی نەوەی بارکردنەوە و نیشانەی وەستاندن لەسەر پشتەوەی شیکاری.                          |

## بەکارهێنان و ڕووبەر

```rust
//! ڕاهێنانی ڕوودای کۆنترۆڵی خزمەتگوزاری یەکگرتوو لەسەر پشتەوەی شیکاریی دیاقاری: بە دەستەیەک [`Control`] ڕووداوە بارکردنەوە و وەستاندنیان بڵاو دەکرێنەوە،
//! بە [`ReloadFlag`] نەوەی بارکردنەوە بە نێوان تڕیدەکان دەڕادێژرێتەوە، بە [`ShutdownFlag`] سیگناڵی وەستاندن تۆمار دەکرێت.

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// خولیانی کاتی چاوەڕوانیی تڕیدی گەڕانەوە بۆ سیگناڵی بارکردنەوە.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // هەردوو نیشانە بارۆمێکی ئاتۆمی هاوبەشن، تڕیدی کەرێستان دەتوانێت بە ڕاستەووی جیاواز نەوەی بارکردنەوە بپشکنێت، ڕاکێشەری ڕادەگەڵ دەستەیەک هەڵدەگرێت
  // چاودێری دەستەی؛ پێش دەستپێکردنی تڕید نەوەی سەرەتا بخوێنەرەوە، بۆی ئەگەر تڕید دواکەوت کە بارکردنەوەی یەکەم لەناو نەچێت.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // دەستەی کۆنترۆڵی تاکە جۆری سیگناڵی هەر دوو جۆر دەڕادڕێژێت: سیگناڵی بارکردنەوە وەرگیرا بەردەوامبە، سیگناڵی وەستاندن وەرگیرا دەرچە.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // تۆمارکردنی سیگناڵ پێش یەکەم `await` بە هەمان کاتی تەواو دەبێت، سیگناڵەکانی دێن لەگەڵ گەڕانەوەدا پشتەوە ڕیزبەندی دەکات و لەناو ناچێت.
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // سیگناڵەکان یەک بە یەک لەناو دەخەن و لە نێوان دوو چوونەناو ڕاکێشەری ڕادەبەخژن، بۆی هەر بڵاوکردنەوەیەک بە تەنیا دەرکەوت.
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

نموونە لەسەر پشتەوەی شیکاریی دیاقاری ڕادەڕێژێت، دەرکردن شێوەی `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` دەکات. `polled` نۆییەکە کە تڕیدی گەڕانەوە دیکەوت، چاوەڕوانی زیاتر پێویستە بۆ بینینی بارکردنەوەی دووەم، بۆیە `Some(1)` یان `Some(2)` دەبێت.

## ڕووبەر

### ڕووەنی سیگناڵی پەرچێنراو

`Signal<D>` ئەمانە دەپەخشت: `open`، `open_supported`، `ctrl_c`، `shutdown`، `shutdown_all`، `reload`، `set`، `recv` و `close`.

- `open` بە توندی پشکنین دەکات کە کۆمەڵەکە valider نەبێت و هەموو سیگناڵەکان پشتەوەی ئێستا پشتگیریان بکات، ئەگرنەکە `SignalError::EmptySet` یان `SignalError::Unsupported` گەڕدراوە.
- `open_supported` کۆمەڵەی داواکراو و توانای پشتەوە دەکاتە ڕەوتی هاوبەش، ئەگەر ڕەوتی هاوبەش بەتا بێت `SignalError::Unsupported` گەڕدراوە؛ `shutdown` ڕەوتەکەی `SignalSet::TERM`، `shutdown_all` ڕەوتەکەی `SignalSet::SHUTDOWN`، `reload` ڕەوتەکەی `SignalSet::RELOAD`。

### چاوەڕوانیی هاوسەنگی یەک جار

`ctrl_c`، `wait`، `wait_any`، `shutdown`، `shutdown_all` و `reload` لە ماوەی `await` یەکیاندا دەستە ئامادە دەکەن و لە کاتی گەڕانەوە یان هەڵوەشاندنەوە ئازاد دەکەن. `wait_any` بە توندی کۆمەڵەی داخراو پشکنین دەکات، فەنکشنە ڕەوانەکانی تر بە خۆکارانە بۆ ژێrkۆمەڵەی پشتگیریکراوی پلاتفۆمی ئێستا دەڕواننەوە.

### ڕوودای کۆنترۆڵی خزمەتگوزاری یەکگرتوو

`Control<D>` کۆمەڵەیەکی بارکردنەوە و کۆمەڵەیەکی وەستاندن دەکاتە یەک دەستەی چاودێری.

- `open` ڕەوتە ڕەوانەکان بەکاردەهێنێت: `SignalSet::SHUTDOWN` بۆ وەستاندن، `SignalSet::RELOAD` بۆ بارکردنەوە.
- `with_set` دوو کۆمەڵەی ڕوونکراو دەگەڕێنێتەوە؛ ئەگەر ڕەوتی هاوبەش valider بێت `SignalError::EmptySet` گەڕدراوە، ئەگەر پشتەوە هیچیان پشتگیری نەکات `SignalError::Unsupported` گەڕدراوە.
- `set` کۆمەڵەی سیگناڵی ڕاستەقینەی ئامادەکراو گەڕدراوە.
- `recv` چاوەڕوانی ڕووداوی داهاتووە، `ControlEvent::Reload` یان `ControlEvent::Shutdown(SignalKind)` گەڕدراوە. ئەگەر کۆمەڵەکان ڕەوتی هاوبەش هەبێت ئەو سیگناڵە بە `Reload` ڕادەڕێژێت، بۆیە کۆمەڵەی ڕوونکراو دەبێت ڕەوتی هاوبەش نەبێت، ئەگرنەکە سیگناڵی وەستاندن دەبێتە بارکردنەوە.
- دەستەیەک هەمان کاتی تەنها `recv` یەک دەبێت، ڕێککەوتنی ڕاکێشەری هەر دەستەیەک تەنها ڕاپەڕینەرێکی تۆماردەکات.
- `close` دەستەی چاودێری ئازاد دەکات.

### نیشانەی وەستاندن و بارکردنەوەی نێوان تڕیدەکان

`ShutdownFlag` ئەمانە دەپەخشت: `new`، `hit`، `kind`، `set`، `set_kind`، `reset`، و ڕاکێشەری ئێستای بسترابوو `watch`، `watch_ctrl_c`، `watch_shutdown`، `watch_shutdown_all`.

`ReloadFlag` ژمێری نەوەی بەردەوامی نۆژەنەوەیە، ئەمانە دەپەخشت: `new`، `epoch`، `trigger`، `changed`، `watch` و `watch_set`. `changed(&mut seen)` کاتێک نەوە پێشەوە بچێت ڕاستەووی نوێ دەکات و `true` گەڕدراوە؛ چەند تڕیدێک هەر یەک ڕاستەووی خۆی هەڵدەگرێت بۆی بارکردنەوەیەکی هەمانی بە جیاوازی دەدۆزیتەوە، بارکردنەوەی چەند جار لە نێوان دوو گەڕانەوەدا ڕەوتی هاوبەش دەکات بۆ یەک دۆزینەوە، بەڵام ژمارەی نەوە لەناو ناچێت.

`watch_with`، `watch_ctrl_c_with`، `watch_shutdown_with`، `watch_shutdown_all_with`، `watch_reload_with` و `watch_control_with` `SignalWatch` گەڕدراوە. `watch_control_with` بە `ControlEvent` گەڕاندنەوە هەیە، هەمانی کردنەوەی `Control` بە هەمان کاتی و بڵاوکردنەوەی ڕووداوان یەک بە یەکە. `SignalWatch` لە کاتی هەڵوەشاندنەوە کرداری جیادەکاتەوە و چاودێری سەلامەت دەبێت، دەکرێت `cancel`، `abort` یان `is_finished` بخرێتە جێ بۆ هەڵوەشاندنەوەی چاودێری و پشکنینی بارۆم.

### هەڵە

`SignalError` چوار جۆری بارۆم جیاوازدەکات: `Io` هەڵەی سیستەمی هێرشەوە بە ڕوونی گواشتەوە دەکات، `EmptySet` واتای کۆمەڵەی سیگناڵی valider، `Unsupported` واتای پشتەوە سیگناڵی داواکراو پشتگیری ناکات، `NoRuntime` واتای تڕیدی ئێستا نەچوویتە ڕووبەری ڕاکێشەری `hio_exec`، و `From<SignalError> for io::Error` جێبەجێ دەکات.
