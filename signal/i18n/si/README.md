[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

hio හි ප්‍රති-පරිදර්ශන ප්‍රතිකාර signal monitoring, hot reload සහ graceful shutdown පුස්තකාලය.

පාෂ්ඨමට්ටමේ විවිධ වාට්ටු පද්ධති `hio_trait::SignalDriver` හරහා ඒකාකාරී signal contract බාහිර ලෙස සපයයි. ඒ මත, `hio_signal` පරිදර්ශන වෙනත්කම් සඟවමින් දිගුකාලීන බහු-signal stream, ඒක-පාරිභෝගික async wait, ඒකාකාරී service control flow `Control`, cross-thread lock-free reload සහ shutdown flag, සහ sync-armed callback monitoring සපයයි.

reload සහ shutdown contract මට්ටමේම දෙකක mutual-exclusion signal set වේ: Unix `SIGHUP` reload සඳහා භාවිතා කරයි, Windows console close event shutdown සඳහා භාවිතා කරයි. ඒ නිසා daemon process close window hot reload ලෙස වැරදි හඳුනා නොගනී, hangup shutdown ලෙස වැරදි හඳුනා නොගනී.

`watch_with`, `ShutdownFlag::watch` හෝ `ReloadFlag::watch` භාවිතා කිරීම return කිරීමට පෙර sync ලෙස OS signal handler registration සම්පූර්ණ කරයි. return වීමෙන් පසු immediately signal එකක් පැමිණේ නම්, backend එක handle queue එකට එය enqueue කරයි, async task first scheduling පෙර window period එකේදී අහිමි නොවේ.

## නිර්මාණ ඉතායාපාදක මොකම්

- zero platform conditional compilation: package එකේ `#[cfg]` කිසිවක් නොමැත, `SignalDriver` සහ `SignalSet` සඳහා ඒකාකාරී ලෙස ලියා ඇත.
- continuous wait signal loss නොවේ: `Signal` lifecycle එක තුළ subscribe කළ signal සුළු latch කර දержит, `recv` දෙවරක් අතර interval එකේදී ඇති වන event ඉතින් wait එකේදී immediately return වේ.
- unified control flow: `Control` එක `recv` එකක් භාවිතයෙන් reload සහ shutdown signal දෙකම එකවර receive කර signal category අනුව `ControlEvent` ලෙස parse කරයි; එකම signal දෙකේ set එකේම එකවර වේ නම් `Reload` ලෙස handle කරයි.
- cross-thread lock-free polling: `ShutdownFlag` single-byte atomic state එකකින් shutdown වී ඇති බව සහ specific `SignalKind` සටහන් කරයි, `ReloadFlag` monotonic-incrementing epoch එකක් භාවිතයෙන් thread බහුතරයක් ඔබ එක් එක cursor maintain කර reload check කරයි.
- sync arm race condition වළක්වයි: backend listen open කිරීම task spawn කිරීමට පෙර සිදු වේ; current thread `hio_exec` executor එක මෙහෙයුමෙන් නැත්නම්, handle එක immediately release වී `SignalError::NoRuntime` return වේ.

## file layout

| file                | අන්තර්ගතය                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | package මට්ටම් summary සහ public symbol export.                                                            |
| `src/error.rs`      | `SignalError` error definition සහ `io::Error` conversion.                                         |
| `src/signal.rs`     | දිගුකාලීන signal stream `Signal`, ඒක-පාරිභෝගික async wait සහ unified control flow `Control`.                         |
| `src/flag.rs`       | shutdown flag `ShutdownFlag`, reload epoch `ReloadFlag`, task guard `SignalWatch` සහ callback monitoring. |
| `examples/watch.rs` | simulated backend එකක unified control flow, reload epoch polling සහ shutdown flag demo.                          |

## භාවිතය සහ interface

```rust
//! deterministic simulated backend එකක unified service control flow එක මෙහෙයවයි: [`Control`] handle එකකින් reload සහ shutdown event dispatch කර,
//! [`ReloadFlag`] cross-thread reload epoch track කර, [`ShutdownFlag`] shutdown signal record කරයි.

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

/// polling thread reload signal wait timeout limit.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // flag දෙකම shared atomic state වේ, worker thread එක independent cursor වලින් reload epoch poll කළ හැක, executor එක
  // listen handle එක continue hold කරයි; thread start කිරීමට පෙර initial epoch එක read කර, thread late start වන විට first reload miss වීම වළකයි.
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

  // control handle එකකින් signal වර්ග දෙකම එකවර handle කරයි: reload ලැබුණා නම් continue run, shutdown ලැබුණා නම් exit.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // signal registration first await පෙර sync ලෙස සම්පූර්ණ වේ, return වීමෙන් පසු immediately signal පැමිණේ නම් backend එක queue කර අහිමි නොවේ.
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

  // signal වෙනුවෙන් inject කර inject දෙක අතර executor drive කර, delivery එකක් එකක් වෙනුවෙන් observe වන බව අස්සුරු කරයි.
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

demo deterministic simulated backend එකක මෙහෙයවනවා, output `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` ආකාරයේ. `polled` polling thread observe කළ epoch වේ, longer wait කළා විතරයි second reload බලන්න හැකි, එහෙයින් `Some(1)` හෝ `Some(2)` විය හැක.

## interface

### දිගුකාලීන signal stream

`Signal<D>` `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` සහ `close` සපයයි.

- `open` set එක හිස් නොවන බව සහ සියලු signal current backend support කරන බව strict validate කරයි, නැත්නම් උත්තරයට `SignalError::EmptySet` හෝ `SignalError::Unsupported` return වේ.
- `open_supported` requested set එක backend capability එක සමග intersection කරයි, intersection හිස් නම් `SignalError::Unsupported` return වේ; `shutdown` `SignalSet::TERM` ට, `shutdown_all` `SignalSet::SHUTDOWN` ට, `reload` `SignalSet::RELOAD` ට අදාළයි.

### ඒක-පාරිභෝගික async wait

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` සහ `reload` single `await` period එකේදී handle arm කර return හෝ cancel විට release කරයි. `wait_any` input set strict validate කරයි, අනිත convenience function current platform support කරන subset එකට auto filter වේ.

### ඒකාකාරී service control flow

`Control<D>` reload set එකක් සහ shutdown set එකක් එකම listen handle එකකට merge කරයි.

- `open` default combination භාවිතා කරයි: `SignalSet::SHUTDOWN` shutdown සඳහා, `SignalSet::RELOAD` reload සඳහා.
- `with_set` custom set දෙකක් accept කරයි; union හිස් නම් `SignalError::EmptySet` return වේ, backend support නොකරන නම් `SignalError::Unsupported` return වේ.
- `set` actual armed signal set return කරයි.
- `recv` next event සඳහා wait කර, `ControlEvent::Reload` හෝ `ControlEvent::Shutdown(SignalKind)` return කරයි. set intersection තිබේ නම් signal එක `Reload` ලෙස handle වේ, එහෙයින් custom set disjoint තබාගත යුතුයි, නැත නම් shutdown signal reload වලට downgrade වේ.
- එකම handle එකක simultaneous `recv` එකක් පමණක් in-flight තිබිය යුතුයි, driver contract එක handle එකකට wake-up register එකක් පමණක් register කරයි.
- `close` listen handle release කරයි.

### cross-thread shutdown සහ reload flag

`ShutdownFlag` `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, සහ current executor එකට bind වන `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` සපයයි.

`ReloadFlag` monotonic epoch counter වේ, `new`, `epoch`, `trigger`, `changed`, `watch` සහ `watch_set` සපයයි. `changed(&mut seen)` epoch advance වන විට cursor update කර `true` return කරයි; thread බහුතරයක් ඔබ එක cursor hold කර same reload independently observe කර ගත හැක, poll දෙක අතර ඇති වන reload බහුතරයක් single observation එකට merge වේ, නමුත් epoch value අහිමි නොවේ.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` සහ `watch_control_with` `SignalWatch` return කරයි. `watch_control_with` `ControlEvent` අනුව callback කරයි, `Control` sync open කර event වෙනුවෙන් forward කරන ආකාරයට සමකාළීනයයි. `SignalWatch` destructor විට task separate කර listen active තබාගනී, `cancel`, `abort` හෝ `is_finished` භාවිතයෙන් active disarm සහ status query කර හැක.

### error

`SignalError` status වර්ග හතරකට වෙන් කරයි: `Io` පාෂ්ඨමට්ටම් system error transparently forward කරයි, `EmptySet` හිස් signal set දක්වයි, `Unsupported` backend requested signal support නොකරන බව දක්වයි, `NoRuntime` current thread `hio_exec` execution context එකට enter නොවී බව දක්වයි, සහ `From<SignalError> for io::Error` implement කරයි.
