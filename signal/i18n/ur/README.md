[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

hio کی کراس پلت فارم پروسیس سگنل مانیٹرنگ، ہوٹ ریلوڈ اور نرمل شٹ ڈاؤن لائبریری۔

بنیادی سطح پر، مختلف آپریٹنگ سسٹمز `hio_trait::SignalDriver` کے ذریعے باہر ایک متحد سگنل معاہدہ فراہم کرتے ہیں۔ اس کے اوپر، `hio_signal` پلت فارم کے فرقوں کو پوشیدہ کرتا ہے اور دیرپا ملٹی سگنل اسٹریم، ایک بارہ ایسنک انتظار، متحد سروس کنٹرول فلو `Control`، کراس تھریڈ لوک فری ری لوڈ اور شٹ ڈاؤن فلگز، اور sync arm کردہ کیل بیک مانیٹرنگ فراہم کرتا ہے۔

معاہدے کی سطح پر ری لوڈ اور شٹ ڈاؤن دو متوازی سگنل سیٹس ہیں: Unix میں `SIGHUP` ری لوڈ کے لیے اور Windows میں کنسوئل بند ہونے کا ایونٹ شٹ ڈاؤن کے لیے استعمال ہوتا ہے۔ اس لیے ڈیمن پروسیس بند ہونے والی ونڈو کو غلطی سے ہوٹ ریلوڈ یا سپینڈ کو غلطی سے شٹ ڈاؤن نہیں سمجھتا۔

`watch_with`، `ShutdownFlag::watch` یا `ReloadFlag::watch` کا بل واپسی سے پہلے sync طور پر آپرٹنگ سسٹم سگنل ہینڈلر رجسٹریشن مکمل کر لیتا ہے۔ اگر واپسی کے فوراً بعد کوئی سگنل پہنچ جائے تو بھی بیکنڈ اسے ہینڈل کوا میں قطار میں لگا دیتا ہے، ایسنک ٹاسک کی پہلی شیڈولنگ سے پہلے کی وقت کی خلیج میں وہ ضائع نہیں ہوتا۔

## ڈیزائن کے نکات

- صفر پلت فارم کنڈیشنل کمپائل: پیک میں `#[cfg]` شامل نہیں، سب کچھ `SignalDriver` اور `SignalSet` کے حوالے سے تحریر کیا گیا ہے۔
- مسلسل انتظار میں سگنل ضائع نہیں: `Signal` اپنے لائف سائیکل میں سبسکرائبڈ سگنلز کو مسلسل latch رکھتا ہے، دو `recv` کی درمیانی مدت میں پہنچنے والے ایونٹس اگلے انتظار میں فوراً واپس آتے ہیں۔
- متحد کنٹرول فلو: `Control` ایک `recv` میں ری لوڈ اور شٹ ڈاؤن سگنل دونوں موصول کرتا ہے، سگنل کی قسم کے مطابق `ControlEvent` میں تجزیہ کرتا ہے؛ ایک ہی سگنل دو سیٹس دونوں میں موجود ہو تو اسے ری لوڈ کے طور پر منظر کیا جاتا ہے۔
- کراس تھریڈ لوک فری پولنگ: `ShutdownFlag` ایک واحد بایت ایٹومک اسٹیٹ میں شٹ ڈاؤن ہوا یا نہیں اور مخصوص `SignalKind` ریکارڈ کرتا ہے، `ReloadFlag` monotonic بڑھتی generation استعمال کرتا ہے تاکہ متعدد تھریڈز اپنا الگ cursor رکھ کر ری لوڈ جانچ سکیں۔
- sync arm سے race کو روکنا: بیکنڈ مانیٹرنگ کو ٹاسک derive سے پہلے کھولا جاتا ہے؛ اگر موجودہ تھریڈ `hio_exec` ایکسیکیوٹر نہیں چلا رہا تو فوراً ہینڈل جاری کیا جاتا ہے اور `SignalError::NoRuntime` لوٹایا جاتا ہے۔

## فائل لی آؤٹ

| فائل                | مواد                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | پیک کی مجموعی اہمیت اور عوامی سیمبل ایکسپورٹ۔                                                            |
| `src/error.rs`      | `SignalError` ایرر کی تعریف اور `io::Error` میں تبدیلی۔                                         |
| `src/signal.rs`     | دیرپا سگنل اسٹریم `Signal`، ایک بارہ ایسنک انتظار اور متحد کنٹرول فلو `Control`۔                         |
| `src/flag.rs`       | شٹ ڈاؤن فلگ `ShutdownFlag`، ری لوڈ generation `ReloadFlag`، ٹاسک گارڈ `SignalWatch` اور کیل بیک مانیٹرنگ۔ |
| `examples/watch.rs` | simulated بیکنڈ پر متحد کنٹرول فلو، ری لوڈ generation پولنگ اور شٹ ڈاؤن فلگ کی نمائش۔                          |

## استعمال اور انٹرفیس

```rust
//! definitive simulated بیکنڈ پر متحد سروس کنٹرول فلو چلائیں: ایک [`Control`] ہینڈل سے ری لوڈ اور شٹ ڈاؤن ایونٹس تقسیم کریں،
//! [`ReloadFlag`] سے کراس تھریڈ ری لوڈ generation ٹریک کریں، [`ShutdownFlag`] سے شٹ ڈاؤن سگنل ریکارڈ کریں۔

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

/// پولنگ تھریڈ کا ری لوڈ سگنل پر انتظار کا وقت حد۔
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // دونوں فلگز مشترکہ ایٹومک اسٹیٹ ہیں، ورکر تھریڈز اپنا الگ cursor رکھ کر ری لوڈ generation پول کر سکتے ہیں، ایکسیکیوٹر مانیٹرنگ
  // ہینڈل برقرار رکھتا ہے؛ تھریڈ شروع کرنے سے پہلے ابتدائی generation پڑھیں تاکہ تھریڈ بعد میں شروع ہو تو پہلا ری لوڈ نہ گم ہو۔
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

  // ایک واحد کنٹرول ہینڈل دونوں قسم کے سگنل ایک ساتھ ہینڈل کرتا ہے: ری لوڈ ملنے پر جاری رکھیں، شٹ ڈاؤن ملنے پر باہر نکلیں۔
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // سگنل رجسٹریشن پہلے await سے پہلے sync طور پر مکمل ہوجاتی ہے، واپسی کے فوراً بعد پہنچنے والے سگنل بیکنڈ قطار میں لگاتا ہے ضائع نہیں ہوتے۔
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

  // ایک ایک کر کے سگنل inject کریں اور دو inject کے درمیان ایکسیکیوٹر چلائیں، تاکہ ہر دہائی الگ سے مشاہدہ ہو۔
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

نمائش definitive simulated بیکنڈ پر چلتی ہے، آؤٹ پٹ جیسا `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` ہوگا۔`polled` پولنگ تھریڈ کی دیکھی ہوئی generation ہے، دوسرے ری لوڈ دیکھنے کے لیے مزید انتظار ہوگا، اس لیے `Some(1)` یا `Some(2)` ہو سکتا ہے۔

## انٹرفیس

### دیرپا سگنل اسٹریم

`Signal<D>` میں `open`، `open_supported`، `ctrl_c`، `shutdown`، `shutdown_all`، `reload`، `set`، `recv` اور `close` دستیاب ہیں۔

- `open` سختی سے تھاک سیٹ غیر خالی ہے اور تمام سگنل موجودہ بیکنڈ کے زیرِ حمایت ہیں کی تصدیق کرتا ہے، ورنہ `SignalError::EmptySet` یا `SignalError::Unsupported` لوٹاتا ہے۔
- `open_supported` مطلوبہ سیٹ اور بیکنڈ کی صلاحیتوں کا common ground نکالتا ہے، common ground خالی ہو تو `SignalError::Unsupported` لوٹاتا ہے؛ `shutdown` کا تعلق `SignalSet::TERM` سے، `shutdown_all` کا تعلق `SignalSet::SHUTDOWN` سے، `reload` کا تعلق `SignalSet::RELOAD` سے ہے۔

### ایک بارہ ایسنک انتظار

`ctrl_c`، `wait`، `wait_any`، `shutdown`، `shutdown_all` اور `reload` ایک `await` کی مدت میں ہینڈل arm کرتے ہیں اور واپسی یا cancel پر آزاد کرتے ہیں۔`wait_any` انپٹ سیٹ کی سخت تصدیق کرتا ہے، باقی مفید فنکشن خودکار طور پر موجودہ پلت فارم کے زیرِ حمایت subset میں فلٹر کر دیتے ہیں۔

### متحد سروس کنٹرول فلو

`Control<D>` ایک ری لوڈ سیٹ اور ایک شٹ ڈاؤن سیٹ کو ایک ہی مانیٹرنگ ہینڈل میں ملاتا ہے۔

- `open` ڈیفالٹ ترکیب استعمال کرتا ہے: `SignalSet::SHUTDOWN` شٹ ڈاؤن کے لیے، `SignalSet::RELOAD` ری لوڈ کے لیے۔
- `with_set` کسٹم دو سیٹس قبول کرتا ہے؛ union خالی ہو تو `SignalError::EmptySet` لوٹتا ہے، بیکنڈ کسی بھی سیٹ کو سپورٹ نہ کرے تو `SignalError::Unsupported` لوٹتا ہے۔
- `set` دراصل arm کیے گئے سگنل سیٹ لوٹاتا ہے۔
- `recv` اگلے ایونٹ کے انتظار میں رہتا ہے، `ControlEvent::Reload` یا `ControlEvent::Shutdown(SignalKind)` لوٹاتا ہے۔ سیٹس میں overlap ہو تو سگنل `Reload` کے طور پر منظر کیا جاتا ہے، اس لیے کسٹم سیٹس non-overlapping رکھنے چاہییں، ورنہ شٹ ڈاؤن سگنل ری لوڈ میں تبدیل ہو جائے گا۔
- ایک ہی ہینڈل پر ایک ساتھ صرف ایک `recv` in-flight ہونا چاہیے، ڈرائیور معاہدہ ہر ہینڈل پر صرف ایک wake-up درج کرتا ہے۔
- `close` مانیٹرنگ ہینڈل آزاد کرتا ہے۔

### کراس تھریڈ شٹ ڈاؤن اور ری لوڈ فلگز

`ShutdownFlag` میں `new`، `hit`، `kind`، `set`، `set_kind`، `reset`، اور موجودہ ایکسیکیوٹر سے منسلک `watch`، `watch_ctrl_c`، `watch_shutdown`، `watch_shutdown_all` دستیاب ہیں۔

`ReloadFlag` monotonic generation counter ہے، جس میں `new`، `epoch`، `trigger`، `changed`، `watch` اور `watch_set` دستیاب ہیں۔`changed(&mut seen)` generation بڑھنے پر cursor اپڈیٹ کرتا ہے اور `true` لوٹاتا ہے؛ متعدد تھریڈز اپنا اپنا cursor رکھ کر ایک ہی ری لوڈ کو الگ الگ مشاہدہ کر سکتے ہیں، دو poll کے درمیان آنے والے متعدد ری لوڈ ایک مشاہدے میں ضم ہو جاتے ہیں، لیکن generation کی قدر ضائع نہیں ہوتی۔

`watch_with`، `watch_ctrl_c_with`، `watch_shutdown_with`، `watch_shutdown_all_with`، `watch_reload_with` اور `watch_control_with` `SignalWatch` لوٹاتے ہیں۔`watch_control_with` `ControlEvent` پر callback کرتا ہے، جو sync طور پر `Control` کھولنے اور پھر ہر ایونٹ فارورڈ کرنے کے برابر ہے۔`SignalWatch` کی تباہی پر ٹاسک detached ہوتا ہے اور مانیٹرنگ برقرار رہتی ہے،`cancel`،`abort` یا `is_finished` بھی کال کر کے فعال طور پر unsuarm اور اسٹیٹ جانچ سکتے ہیں۔

### ایررز

`SignalError` چار اقسام کی حالتوں میں تقسیم ہوتا ہے: `Io` بنیادی سسٹم ایرر کو شفاف طور پر فارورڈ کرتا ہے،`EmptySet` خالی سگنل سیٹ کی علامت ہے،`Unsupported` کی علامت ہے کہ بیکنڈ مطلوبہ سگنل سپورٹ نہیں کرتا،`NoRuntime` کی علامت ہے کہ موجودہ تھریڈ `hio_exec` ایکسیکیوٹنگ کنٹیکسٹ میں نہیں ہے،اور `From<SignalError> for io::Error` بھی implement کرتا ہے۔
