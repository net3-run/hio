[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

hioৰ বহু-প্লেটফৰ্ম প্ৰক্ৰিয়া সংকেত নিৰীক্ষণ, হট ৰিলোড আৰু সুশৃঙ্খল বন্ধকৰণৰ লাইব্ৰেৰী।

অন্তর্নিহিত স্তৰত বিভিন্ন অপাৰেটিং চিষ্টেমে `hio_trait::SignalDriver`ৰ জৰিয়তে বাহিৰলৈ একীভূত সংকেত চুক্তি প্ৰদান কৰে। ইয়াৰ ওপৰত `hio_signal`এ প্লেটফৰ্মৰ পাৰ্থক্য আৱৰি ৰাখি স্থায়ী বহু-সংকেত স্ট্ৰীম, একবাৰীয় অসিংক্ৰনাছ অপেক্ষা, একীভূত সেৱা নিয়ন্ত্ৰণ প্ৰবাহ `Control`, থ্ৰেডৰ মাজত লকবিহীন ৰিলোড আৰু বন্ধকৰণৰ পতাকা, তথা সিংক্ৰনাছভাৱে আৰ্ম কৰা কলবেক শ্ৰোতা প্ৰদান কৰে।

চুক্তিৰ স্তৰত ৰিলোড আৰু বন্ধকৰণ হৈছে পাৰস্পৰিকভাৱে পৰস্পৰবৰ্জনশীল দুটা সংকেত গোট: Unixত `SIGHUP`ৰে ৰিলোড কৰা হয়, Windowsত কনছ’ল বন্ধ কৰাৰ ঘটনাৰে বন্ধ কৰা হয়। ফলত ডেমন প্ৰক্ৰিয়াই ৱিণ্ড’ বন্ধ কৰাক হট ৰিলোড বুলি ভুলকৈ বিবেচনা নকৰে, আৰু হেংআপকো বন্ধকৰণ বুলি ভুলকৈ বিবেচনা নকৰে।

`watch_with`, `ShutdownFlag::watch` বা `ReloadFlag::watch` মাতিলে উভতি যোৱাৰ আগতে অপাৰেটিং চিষ্টেমৰ সংকেত হেণ্ডলাৰৰ পঞ্জীয়ন সিংক্ৰনাছভাৱে সম্পূৰ্ণ হয়। উভতি অহাৰ পিছত লগে লগে সংকেত আহিলেও বেকেণ্ডে সেয়া হেণ্ডল কিউত ৰাখে, সেয়েহে অসিংক্ৰনাছ টাস্ক প্ৰথমবাৰ নির্ধাৰিত হোৱাৰ আগৰ সময়খিনিত সেয়া হেৰুয়াই নাযায়।

## ডিজাইনৰ মুখ্য দিশ

- কোনো প্লেটফৰ্ম-চৰ্তসাপেক্ষ কম্পাইলেশন নাই: পেকেজৰ ভিতৰত `#[cfg]` নাই, সুসংগতভাৱে `SignalDriver` আৰু `SignalSet`ৰ ভিত্তিত ইয়াক লিখা হৈছে।
- অবিৰত অপেক্ষাত সংকেত হেৰুয়াই নাযায়: `Signal`এ নিজৰ জীৱনকালজুৰি গ্ৰাহ্যকৃত সংকেতবোৰ লেটচ কৰি ৰাখে, দুটা `recv`ৰ মাজৰ ব্যৱধানত অহা ঘটনাবোৰ পৰৱৰ্তী অপেক্ষাত লগে লগে উভতাই।
- একীভূত নিয়ন্ত্ৰণ প্ৰবাহ: `Control`এ এটা `recv`ৰ জৰিয়তে একেলগে ৰিলোড আৰু বন্ধকৰণৰ সংকেত গ্ৰহণ কৰে আৰু সংকেতৰ শ্ৰেণী অনুসৰি সেইবোৰক `ControlEvent`লৈ বিশ্লেষণ কৰে; একে সংকেত দুয়োটা গোটতে পৰিলে সেয়াক ৰিলোড হিচাপে বিবেচনা কৰা হয়।
- থ্ৰেডৰ মাজত লকবিহীন পোলিং: `ShutdownFlag`এ বন্ধ কৰা হৈছে নে নাই আৰু নিৰ্দিষ্ট `SignalKind` এক-বাইটৰ এটমিক অৱস্থাৰে ৰেকৰ্ড কৰে, আৰু `ReloadFlag`এ একগতীয়ভাৱে বৃদ্ধি পোৱা প্ৰজন্ম ব্যৱহাৰ কৰি একাধিক থ্ৰেডক নিজ নিজ কাৰ্ছৰ ৰাখি ৰিলোড পৰীক্ষা কৰিবলৈ দিয়ে।
- সিংক্ৰনাছ আৰ্মিংয়ে ৰেচ অবস্থা প্ৰতিৰোধ কৰে: টাস্ক স্প’ন কৰাৰ আগতে বেকেণ্ড শ্ৰবণ আৰম্ভ কৰা হয়; বৰ্তমান থ্ৰেডত `hio_exec` এক্সিকিউটৰ চলি নাথাকিলে হেণ্ডলটো লগে লগে মুক্ত কৰি `SignalError::NoRuntime` উভতোৱা হয়।

## ফাইলৰ বিন্যাস

| ফাইল                | বিষয়বস্তু                                                                            |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | পেকেজ-স্তৰৰ সাৰাংশ আৰু ৰাজহুৱা প্ৰতীক ৰপ্তানি।                                     |
| `src/error.rs`      | `SignalError` ত্ৰুটিৰ সংজ্ঞা আৰু `io::Error`লৈ ৰূপান্তৰ।                            |
| `src/signal.rs`     | স্থায়ী সংকেত স্ট্ৰীম `Signal`, একবাৰীয় অসিংক্ৰনাছ অপেক্ষা আৰু একীভূত নিয়ন্ত্ৰণ প্ৰবাহ `Control`। |
| `src/flag.rs`       | বন্ধকৰণৰ পতাকা `ShutdownFlag`, ৰিলোড প্ৰজন্ম `ReloadFlag`, টাস্ক গাৰ্ড `SignalWatch` আৰু কলবেক শ্ৰোতা। |
| `examples/watch.rs` | ছিমুলেটেড বেকেণ্ডত একীভূত নিয়ন্ত্ৰণ প্ৰবাহ, ৰিলোড প্ৰজন্মৰ পোলিং আৰু বন্ধকৰণৰ পতাকা চলোৱাৰ প্ৰদৰ্শনী। |

## ব্যৱহাৰ আৰু ইন্টাৰফেছ

```rust
//! ডিটাৰমিনিষ্টিক ছিমুলেটেড বেকেণ্ডত একীভূত সেৱা নিয়ন্ত্ৰণ প্ৰবাহ চলোৱা: এটা [`Control`] হেণ্ডলেৰে ৰিলোড আৰু বন্ধকৰণৰ ঘটনা বিতৰণ কৰা,
//! [`ReloadFlag`]ৰে থ্ৰেডৰ মাজত ৰিলোড প্ৰজন্ম অনুসৰণ কৰা, আৰু [`ShutdownFlag`]ৰে বন্ধকৰণৰ সংকেত ৰেকৰ্ড কৰা।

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

/// পোলিং থ্ৰেডে ৰিলোড সংকেতৰ বাবে অপেক্ষা কৰাৰ সৰ্বোচ্চ ছময়সীমা।
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // দুয়োটা পতাকাই ভাগ-বতৰা কৰা এটমিক অৱস্থা; কৰ্মী থ্ৰেডে স্বতন্ত্ৰ কাৰ্ছৰেৰে ৰিলোড প্ৰজন্ম পোল কৰিব পাৰে, এক্সিকিউটৰে তদুপৰি ধাৰণ কৰি ৰাখে
  // শ্ৰবণ হেণ্ডল; থ্ৰেড আৰম্ভ কৰাৰ আগতে প্ৰাৰম্ভিক প্ৰজন্ম পঢ়ক, যাতে থ্ৰেড পলমকৈ আৰম্ভ হ’লে প্ৰথম ৰিলোড হেৰুওৱা নহয়।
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

  // এটা নিয়ন্ত্ৰণ হেণ্ডলে একেলগে দুই প্ৰকাৰৰ সংকেত চম্ভালে: ৰিলোড পালে চলি থাকে, বন্ধকৰণ পালে ওলাই যায়।
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // সংকেতৰ পঞ্জীয়ন প্ৰথম awaitৰ আগতে সিংক্ৰনাছভাৱে সম্পূৰ্ণ হয়; উভতি অহাৰ পিছত লগে লগে অহা সংকেত বেকেণ্ডে কিউত ৰাখে, হেৰুয়াই নাযায়।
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

  // সংকেত একে একে ইনজেক্ট কৰক আৰু দুটা ইনজেক্সনৰ মাজত এক্সিকিউটৰ চলাওক, যাতে প্ৰতিটো ডেলিভাৰী পৃথকভাৱে নিৰীক্ষণ হয়।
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

প্ৰদৰ্শনীটো ডিটাৰমিনিষ্টিক ছিমুলেটেড বেকেণ্ডত চলে, আউটপুট `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`ৰ দৰে হয়। `polled` হৈছে পোলিং থ্ৰেডে নিৰীক্ষণ কৰা প্ৰজন্ম; দ্বিতীয় ৰিলোড দেখিবলৈ অধিক সময় অপেক্ষা কৰিব লাগে, সেয়েহে ই `Some(1)` বা `Some(2)` হ’ব পাৰে।

## ইন্টাৰফেছ

### স্থায়ী সংকেত স্ট্ৰীম

`Signal<D>`এ `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` আৰু `close` প্ৰদান কৰে।

- `open`এ গোটটো খালি নহয় আৰু সকলো সংকেত বৰ্তমান বেকেণ্ডে সমৰ্থন কৰে বুলি কঠোৰভাৱে প্ৰমাণিত কৰে; নহ’লে ক্ৰমে `SignalError::EmptySet` বা `SignalError::Unsupported` উভতায়।
- `open_supported`এ অনুৰোধিত গোট আৰু বেকেণ্ডৰ ক্ষমতাৰ ছেদ লয়; ছেদ খালি হ’লে `SignalError::Unsupported` উভতায়। `shutdown` `SignalSet::TERM`ৰ, `shutdown_all` `SignalSet::SHUTDOWN`ৰ, আৰু `reload` `SignalSet::RELOAD`ৰ সৈতে মিলে।

### একবাৰীয় অসিংক্ৰনাছ অপেক্ষা

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` আৰু `reload`এ এটা `await`ৰ সময়ত হেণ্ডল আৰ্ম কৰে আৰু উভতি যাওঁতে বা বাতিল হ’লে সেয়া মুক্ত কৰে। `wait_any`এ ইনপুট গোটটো কঠোৰভাৱে প্ৰমাণিত কৰে, বাকী সুবিধাজনক ফাংচনবোৰে স্বয়ংক্ৰিয়ভাৱে সেইবোৰক বৰ্তমান প্লেটফৰ্মত সমৰ্থিত উপগোটলৈ ছঁই দিয়ে।

### একীভূত সেৱা নিয়ন্ত্ৰণ প্ৰবাহ

`Control<D>`এ এটা ৰিলোড গোট আৰু এটা বন্ধকৰণৰ গোট একেটা শ্ৰবণ হেণ্ডলত একত্ৰিত কৰে।

- `open`এ ডিফ’ল্ট সংমিশ্ৰণ ব্যৱহাৰ কৰে: `SignalSet::SHUTDOWN`ৰে বন্ধকৰণ, `SignalSet::RELOAD`ৰে ৰিলোড।
- `with_set`এ নিজৰা নিৰ্ধাৰিত দুটা গোট গ্ৰহণ কৰে; ইয়াৰ সঙ্গম খালি হ’লে `SignalError::EmptySet` উভতায়, বেকেণ্ডে এটাও সমৰ্থন নকৰিলে `SignalError::Unsupported` উভতায়।
- `set`এ প্ৰকৃততে আৰ্ম কৰা সংকেতৰ গোট উভতায়।
- `recv`এ পৰৱৰ্তী ঘটনাৰ বাবে অপেক্ষা কৰি `ControlEvent::Reload` বা `ControlEvent::Shutdown(SignalKind)` উভতায়। গোটবোৰৰ মাজত ছেদ থাকিলে সেই সংকেত `Reload` হিচাপে বিবেচনা কৰা হয়, সেয়েহে নিজৰা নিৰ্ধাৰিত গোটবোৰ পৰস্পৰবৰ্জনশীল ৰাখিব লাগে; নহ’লে বন্ধকৰণৰ সংকেত ৰিলোডলৈ অৱনমিত হ’ব।
- একেটা হেণ্ডলত একে সময়ত এটাহে `recv` চলি থাকিব লাগে; ড্ৰাইভাৰ চুক্তি অনুসৰি প্ৰতিটো হেণ্ডলৰ বাবে এটাহে ৱেকাৰ পঞ্জীকৃত হয়।
- `close`এ শ্ৰবণ হেণ্ডল মুক্ত কৰে।

### থ্ৰেডৰ মাজত বন্ধকৰণ আৰু ৰিলোডৰ পতাকা

`ShutdownFlag`এ `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, তদুপৰি বৰ্তমান এক্সিকিউটৰৰ সৈতে বন্ধা `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` প্ৰদান কৰে।

`ReloadFlag` হৈছে একগতীয়ভাৱে বৃদ্ধি পোৱা প্ৰজন্ম গণক, যিয়ে `new`, `epoch`, `trigger`, `changed`, `watch` আৰু `watch_set` প্ৰদান কৰে। প্ৰজন্ম আগবাঢ়িলে `changed(&mut seen)`এ কাৰ্ছৰ আপডেট কৰি `true` উভতায়; একাধিক থ্ৰেডে নিজ নিজ কাৰ্ছৰ ৰাখি একেটা ৰিলোড স্বাধীনভাৱে নিৰীক্ষণ কৰিব পাৰে। দুটা পোলৰ মাজত অহা একাধিক ৰিলোড এটা নিৰীক্ষণত একত্ৰিত হয়, কিন্তু প্ৰজন্মৰ মান হেৰুয়াই নাযায়।

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` আৰু `watch_control_with`এ `SignalWatch` উভতায়। `watch_control_with`এ `ControlEvent` অনুসৰি কলবেক কৰে, যি সিংক্ৰনাছভাৱে `Control` খুলি প্ৰতিটো ঘটনা পাঠাবলৈ অগ্ৰবৰ্তী হোৱাৰ সমতুল্য। `SignalWatch` ধ্বংস হ’লে টাস্ক বিচ্ছিন্ন কৰি শ্ৰবণ সক্ৰিয় ৰাখে; ইয়াক সক্ৰিয়ভাৱে আৰ্মিংৰ পৰা আতৰাবলৈ আৰু অৱস্থা সুধিবলৈ `cancel`, `abort` বা `is_finished`ও মাতিব পাৰি।

### ত্ৰুটি

`SignalError`এ চাৰি প্ৰকাৰৰ অৱস্থা পৃথক কৰে: `Io`এ অন্তর্নিহিত চিষ্টেমৰ ত্ৰুটি স্বচ্ছভাৱে আগবঢ়ায়, `EmptySet`এ খালি সংকেত গোট বুজায়, `Unsupported`এ বেকেণ্ডে অনুৰোধিত সংকেত সমৰ্থন নকৰা বুজায়, `NoRuntime`এ বৰ্তমান থ্ৰেড `hio_exec`ৰ এক্সিকিউচন কণ্টেক্সটত সোমোৱা নাই বুজায়, আৰু ই `From<SignalError> for io::Error` বাস্তবায়িত কৰে।
