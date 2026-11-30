[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

hio - ക്രോസ്-പ്ലാറ്ഫോം പ്രോസസ് സിഗ്നൽ മോണിറ്ററിംഗ്, ഹോട്ട് റീലോഡ്, ഗ്രേസ്ഫുൾ ഷട്ടഡൗൺ ലൈബ്രറി.

അടിസ്ഥാനതലത്തിൽ വ്യത്യസ്ത ഓപ്പറേറ്റിംഗ് സിസ്റ്റങ്ങൾ `hio_trait::SignalDriver` വഴി ഏകീകൃതമായ സിഗ്നൽ കരാർ നൽകുന്നു. ഇതിന് മുകളിൽ `hio_signal` പ്ലാറ്ഫോം വ്യത്യാസങ്ങൾ മറച്ചുവെച്ച്, നിലനിൽപ്പുള്ള മൾട്ടി-സിഗ്നൽ ഫ്ലോ, ഒറ്റ-വട്ട് അസിൻക്രണസ് വെയ്റ്റ്, ഏകീകൃത സർവീസ് കൺട്രോൾ ഫ്ലോ `Control`, ത്രേഡ്-മറഞ്ഞ ലോക്ക്-മുക്ത റീലോഡും ഷട്ടഡൗൺ ഫ്ലാഗുകളും, സിങ്ക്രണസ് ആർമിംഗ് ഡ് കോൾബാക്ക് മോണിറ്ററിംഗ് നൽകുന്നു.

റീലോഡും ഷട്ടഡൗണും കരാർ തലത്തിൽ രണ്ട് പരസ്പര-വിരുദ്ധ സിഗ്നൽ സെറ്റുകളാണ്: Unix-ൽ റീലോഡിന് `SIGHUP` ഉപയോഗിക്കുന്നു, Windows-ൽ കൺസോൾ ക്ലോസ് ഇവന്റ് വഴി ഷട്ടഡൗൺ നടക്കുന്നു. അതിനാൽ ഡേമൺ പ്രോസസ്, വിൻഡോ അടയുന്നത് ഹോട്ട് റീലോഡ് ആയി തെറ്റായി വ്യാഖ്യാനിക്കില്ല, ഹാങ്-അപ് ഷട്ടഡൗൺ ആയി തെറ്റായി വ്യാഖ്യാനിക്കില്ല.

`watch_with`, `ShutdownFlag::watch` അല്ലെങ്കിൽ `ReloadFlag::watch` വിളിക്കുമ്പോൾ, തിരിച്ചുവരുന്നതിന് മുൻപ് ഓപറേറ്റിംഗ് സിസ്റ്റം സിഗ്നൽ ഹാൻഡ്ലർ റെജിസ്ട്രേഷൻ സിങ്ക്രണസ് ആയി പൂർത്തിയാക്കുന്നു. തിരിച്ചുവന്ന ശേഷം ഉടൻ സിഗ്നൽ എത്തുകയാണെങ്കിൽ, ബാക്ക്എൻഡ് ഇത് ഹാൻഡിൾ ക്യൂയിലേക്ക് ചേർക്കും; അസിൻക്രണസ് ടാസ്കിന്റെ ആദ്യ സക്യൂളിംഗിന് മുൻപുള്ള വിൻഡോ കാലയളവിൽ നഷ്ടപ്പെടില്ല.

## ഡിസൈൻ മൗലിക പ്രത്യേകതകൾ

- പ്ലാറ്ഫോം-അവധി കംപൈലേഷൻ ഇല്ല: പാക്കേജിൽ `#[cfg]` ഇല്ല; `SignalDriver` ഉം `SignalSet` ഉം ഉദ്ദേശിച്ചുള്ള ഒരേ രീതിയിൽ എഴുതിയിരിക്കുന്നു.
- തുടർച്ചയായ വെയ്റ്റിൽ സിഗ്നൽ നഷ്ടപ്പെടില്ല: `Signal` അതിന്റെ ലൈഫ്സ്പാൻ കഴിയുന്നതുവരെ സബ്സ്ക്രൈബ് ചെയ്ത സിഗ്നലുകൾ തുടർച്ചയായി ലാച്ചുചെയ്യുന്നു; രണ്ട് `recv` വിളികളുടെ ഇടയിൽ എത്തിയ ഇവന്റുകൾ അടുത്ത വെയ്റ്റ്-ൽ ഉടൻ തിരിച്ചുവരും.
- ഏകീകൃത കൺട്രോൾ ഫ്ലോ: `Control` ഒരൊറ്റ `recv` വഴി റീലോഡും ഷട്ടഡൗൺ സിഗ്നലുകളും ഒരേസമയം സ്വീകരിക്കുന്നു, സിഗ്നൽ വിഭാഗം അനുസരിച്ച് `ControlEvent` ആയി പരിവർത്തനം ചെയ്യുന്നു; ഒരേ സിഗ്നൽ രണ്ട് സെറ്റുകളിലും വരുന്നാൽ റീലോഡ് ആയി പരിഗണിക്കുന്നു.
- ത്രിഥ്-മറഞ്ഞ ലോക്ക്-മുക്ത പോളിംഗ്: `ShutdownFlag` ഒരു സിംഗിൾ-ബൈറ്റ് ആറ്റോമിക് സ്റ്റേറ്റ് ഉപയോഗിച്ച് ഷട്ടഡൗൺ ചെയ്തോ എന്ന് এবং നിശ്ചിത `SignalKind` സൂചിപ്പിക്കുന്നു; `ReloadFlag` മോണോട്ടോണിക്കിക് ഏരിച്ചിൻഗ് ഉപയോഗിച്ച് മൾട്ടിപ്പിൾ ത്രേഡുകൾ ഓരോന്നും സ്വന്തം കേഴ്സർ ഉപയോഗിച്ച് റീലോഡ് പരിശോധിക്കുന്നു.
- സിങ്ക്രണസ് ആർമിംഗ് റേസ്-കണ്ടീഷൻ വെർതിലിംഗ്: ബാക്ക്എൻഡ് മോണിറ്ററിംഗ് ടാസ്ക് സ്പോൻ-ന് മുൻപ് തുറക്കുന്നു; നിലവിലെ ത്രേഡിൽ `hio_exec` എക്സിക്യൂട്ടർ റൺ ചെയ്തില്ലെങ്കിൽ, ഹാൻഡിൾ ഉടൻ റിലീസ് ചെയ്ത് `SignalError::NoRuntime` തിരികെ നൽകുന്നു.

## ഫൈൽ അടുപ്പം

| ഫൈൽ                | ഉള്ളടക്കം                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | പാക്ക് തലത്തിലുള്ള സമർശനവും പബ്ലിക് സിംബോൾ എക്സ്പോർട്ടും.                                                            |
| `src/error.rs`      | `SignalError` എറർ നിർവചനവും `io::Error` പരിവർത്തനവും.                                         |
| `src/signal.rs`     | നിലനിൽപ്പുള്ള സിഗ്നൽ ഫ്ലോ `Signal`, ഒറ്റ-വട്ട് അസിൻക്രണസ് വെയ്റ്റ്, ഏകീകൃത കൺട്രോൾ ഫ്ലോ `Control`.                         |
| `src/flag.rs`       | ഷട്ടഡൗൺ ഫ്ലാഗ് `ShutdownFlag`, റീലോഡ് ഏരിച്ചിൻ `ReloadFlag`, ടാസ്ക് ഗാർഡ് `SignalWatch` കൂടാതെ കോൾബാക്ക് മോണിറ്ററിംഗ്. |
| `examples/watch.rs` | സിമുലേറ്റഡ് ബാക്ക്എൻഡിൽ ഏകീകൃത കൺട്രോൾ ഫ്ലോ, റീലോഡ് ഏരിച്ചിൻ പോളിംഗ്, ഷട്ടഡൗൺ ഫ്ലാഗ് ഡെമോ.                          |

## ഉപയോഗവും ഇന്റർഫേസും

```rust
//! ഡിറ്റർമിനിസ്റ്റിക് സിമുലേഷൻ ബാക്ക്എൻഡിൽ ഏകീകൃത സർവീസ് കൺട്രോൾ ഫ്ലോ റൺ ചെയ്യുന്നു: ഒരൊറ്റ [`Control`] ഹാൻഡിൾ വഴി റീലോഡും ഷട്ടഡൗൺ ഇവന്റുകളും ഡിസ്പാച്ച് ചെയ്യുന്നു,
//! [`ReloadFlag`] വഴി ത്രേഡ്-മറച്ച് റീലോഡ് ഏരിച്ചിൻ ട്രാക്ക് ചെയ്യുന്നു, [`ShutdownFlag`] വഴി ഷട്ടഡൗൺ സിഗ്നൽ രേഖപ്പെടുത്തുന്നു.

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

/// പോളിംഗ് ത്രേഡിന്റെ റീലോഡ് സിഗ്നൽ വെയ്റ്റ് ടൈമൗട്ട് മൂല്യം.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // രണ്ട് ഫ്ലാഗുകളും ഷെയ്ർഡ് ആറ്റോമിക് സ്റ്റേറ്റാണ്; വർക്ക് ത്രേഡ് സ്വതന്ത്ര കേഴ്സർ ഉപയോഗിച്ച് റീലോഡ് ഏരിച്ചിൻ പോൾ ചെയ്യാം, എക്സിക്യൂട്ടർ
  // മോണിറ്ററിംഗ് ഹാൻഡിൾ തുടർന്നും ഹോൾഡ് ചെയ്യുന്നു; ത്രേഡ് ഷടപ്പ് ചെയ്യുന്നതിന് മുൻപ് പ്രാഥമിക ഏരിച്ചിൻ വായിക്കുക, ത്രേഡ് പിന്നീട് ഷടപ്പ് ചെയ്താൽ ആദ്യ റീലോഡ് മിസ് ചെയ്യാതിരിക്കാൻ.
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

  // ഒരൊറ്റ കൺട്രോൾ ഹാൻഡിൾ രണ്ട് തരം സിഗ്നലുകളും കൈകാര്യം ചെയ്യുന്നു: റീലോഡ് ലഭിച്ചാൽ റൺ തുടരുന്നു, ഷട്ടഡൗൺ ലഭിച്ചാൽ ഇക്സിറ്റ്.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // സിഗ്നൽ റെജിസ്ട്രേഷൻ ആദ്യത്തെ await-ന് മുൻപ് സിങ്ക്രണസ് ആയി പൂർത്തീകരിക്കുന്നു; തിരിച്ചുവന്ന ശേഷം ഉടൻ എത്തുന്ന സിഗ്നൽ ബാക്ക്എൻഡ് ക്യൂ ചെയ്യുന്നതിനാൽ നഷ്ടപ്പെടില്ല.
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

  // സിഗ്നലുകൾ ഒന്ന് ഓരോന്നായി ഇൻജക്റ്റ് ചെയ്ത് രണ്ട് ഇൻജക്ഷനുകളുടെ ഇടയിൽ എക്സിക്യൂട്ടർ ഡ്രൈവ് ചെയ്യുക; ഓരോ ഡിലിവറിയും വ്യക്തമായി നിരീക്ഷിക്കപ്പെടുന്നുവെന്ന് ഉറപ്പുവരുത്തുന്നു.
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

ഡെമോ ഡിറ്റർമിനിസ്റ്റിക് സിമുലേഷൻ ബാക്ക്എൻഡിൽ റൺ ചെയ്യുന്നു; ഔട്ട്പൂട്ട് `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` എന്ന രൂപത്തിലായിരിക്കും. `polled` പോളിംഗ് ത്രേഡ് നിരീക്ഷിച്ച ഏരിച്ചിൻ; കൂടുതൽ കാത്തിരിപ്പ് അടുത്ത രണ്ടാമത്തെ റീലോഡ് കാണാൻ ആവശ്യമായതിനാൽ, `Some(1)` അല്ലെങ്കിൽ `Some(2)` ആകാം.

## ഇന്റർഫേസ്

### നിലനിൽപ്പുള്ള സിഗ്നൽ ഫ്ലോ

`Signal<D>` നൽകുന്നത് `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv`, `close` എന്നിവയാണ്.

- `open` സെറ്റ് നോൺ-എംപ്റ്റിയും എല്ലാ സിഗ്നലുകളും നിലവിലെ ബാക്ക്എൻഡ് പിൻഗണിക്കുന്നുവെന്നും കർമ്മകർമ്മമായി പരിശോധിക്കുന്നു; അല്ലെങ്കിൽ `SignalError::EmptySet` അല്ലെങ്കിൽ `SignalError::Unsupported` തിരികെ നൽകുന്നു.
- `open_supported` അഭ്യർത്ഥിച്ച സെറ്റും ബാക്ക്എൻഡ് ക്യാപാബിലിറ്റിയും കടിച്ചെടുക്കുന്നു; കടിക്കൽ ഏമ്പ്റ്റിയാണെങ്കിൽ `SignalError::Unsupported` തിരികെ നൽകുന്നു; `shutdown` `SignalSet::TERM`-ന് അനുയോജ്യം, `shutdown_all` `SignalSet::SHUTDOWN`-ന്, `reload` `SignalSet::RELOAD`-ന്.

### ഒറ്റ-വട്ട് അസിൻക്രണസ് വെയ്റ്റ്

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all`, `reload` എന്നിവ ഒരൊറ്റ `await` കാലയളവിൽ ഹാൻഡിൾ ആർം ചെയ്യുകയും, തിരിച്ചുവരുമ്പോഴോ ക്യാൻസൽ ചെയ്യുമ്പോഴോ റിലീസ് ചെയ്യുകയും ചെയ്യുന്നു. `wait_any` ഇൻപുട്ട് സെറ്റ് കർമ്മകർമ്മമായി പരിശോധിക്കുന്നു; മറ്റ് കൺവീനിയൻസ് ഫംഗ്ഷനുകൾ നിലവിലെ പ്ലാറ്ഫോം പിൻഗണിക്കുന്ന സബ്‌സെറ്റ് ആയി ഓട്ടോമാറ്റിക്കായി ഫിൽട്ടർ ചെയ്യുന്നു.

### ഏകീകൃത സർവീസ് കൺട്രോൾ ഫ്ലോ

`Control<D>` ഒരു റീലോഡ് സെറ്റും ഒരു ഷട്ടഡൗൺ സെറ്റും ഒരേ മോണിറ്ററിംഗ് ഹാൻഡിളിൽ ഹാർഡുചെയ്യുന്നു.

- `open` ഡിഫോൾട്ട് കോമ്പോസിഷൻ ഉപയോഗിക്കുന്നു: `SignalSet::SHUTDOWN` ഷട്ടഡൗൺ, `SignalSet::RELOAD` റീലോഡ്.
- `with_set` കസ്റ്റം ടൂ സെറ്റുകൾ സ്വീകരിക്കുന്നു; യുണിയൻ ഏമ്പ്റ്റിയാണെങ്കിൽ `SignalError::EmptySet`, ബാക്ക്എൻഡ് ഒന്നും പിൻഗണിക്കുന്നില്ലെങ്കിൽ `SignalError::Unsupported`.
- `set` യഥാർത്ഥത്തിൽ ആർം ചെയ്ത സിഗ്നൽ സെറ്റ് തിരികെ നൽകുന്നു.
- `recv` അടുത്ത ഇവന്റ് കാത്തിരിക്കുന്നു, `ControlEvent::Reload` അല്ലെങ്കിൽ `ControlEvent::Shutdown(SignalKind)` തിരികെ നൽകുന്നു. സെറ്റുകൾക്ക് ഇടക്കുള്ള സിഗ്നൽ ഉണ്ടെങ്കിൽ അത് `Reload` ആയി പരിഗണിക്കുന്നു; അതിനാൽ കസ്റ്റം സെറ്റുകൾ പരസ്പര-വിരുദ്ധമായി വേണം, അല്ലെങ്കിൽ ഷട്ടഡൗൺ സിഗ്നൽ റീലോഡായി ഡഗ്രേഡ് ചെയ്യപ്പെടും.
- ഒരേ ഹാൻഡിളിൽ ഒരേസമയം ഒരൊറ്റ `recv` മാത്രം റൺ ചെയ്യാം; ഡ്രൈവിംഗ് കരാർ ഓരോ ഹാൻഡിളിനും ഒരു വാക്ക്-അപ്പ റെജിസ്റ്റർ ചെയ്യുന്നു.
- `close` മോണിറ്ററിംഗ് ഹാൻഡിൾ റിലീസ് ചെയ്യുന്നു.

### ത്രേഡ്-മറഞ്ഞ ഷട്ടഡൗണും റീലോഡ് ഫ്ലാഗുകളും

`ShutdownFlag` നൽകുന്നത് `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, കൂടാതെ നിലവിലെ എക്സിക്യൂട്ടറുമായി ബൈൻഡ് ചെയ്ത `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` എന്നിവയാണ്.

`ReloadFlag` മോണോട്ടോണിക്കിക് ഏരിച്ചിൻ കൗണ്ടറാണ്; `new`, `epoch`, `trigger`, `changed`, `watch`, `watch_set` നൽകുന്നു. `changed(&mut seen)` ഏരിച്ചിൻ മുന്നോട്ട് പോകുമ്പോൾ കേഴ്സർ അപ്ഡേറ്റ് ചെയ്ത് `true` തിരികെ നൽകുന്നു; മൾട്ടിപ്പിൾ ത്രേഡുകൾ ഓരോന്നും കേഴ്സർ ഹോൾഡ് ചെയ്ത് ഒരേ റീലോഡ് സ്വതന്ത്രമായി നിരീക്ഷിക്കാം; രണ്ട് പോളുകൾക്കിടയിൽ എത്തിയ മൾട്ടിപ്പിൾ റീലോഡുകൾ ഒരേ നിരീക്ഷണമായി മർജ് ചെയ്യപ്പെടുന്നു, പക്ഷേ ഏരിച്ചിൻ മൂല്യം നഷ്ടപ്പെടില്ല.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with`, `watch_control_with` എന്നിവ `SignalWatch` തിരികെ നൽകുന്നു. `watch_control_with` `ControlEvent` കോൾബാക്ക് ഉപയോഗിക്കുന്നു; സിങ്ക്രണസ് `Control` തുറന്ന് ഓരോ ഇവന്റും ഫോർവേർഡ് ചെയ്യുന്നതിന് തുല്യം. `SignalWatch` ഡിസ്റ്റ്രക്ട് ചെയ്യുമ്പോൾ ടാസ്ക് ഡി-ബൈൻഡ് ചെയ്യുകയും മോണിറ്ററിംഗ് വാലിഡ് ആയി തുടരുകയും ചെയ്യുന്നു; `cancel`, `abort`, `is_finished` വിളിച്ച് സജീവമായി ഡി-ആർം ചെയ്യാനും സ്റ്റേറ്റ് ചോദിക്കാനും സാധിക്കും.

### എററുകൾ

`SignalError` നാല് തരം സ്റ്റേറ്റ് വേർതിരിക്കുന്നു: `Io` അടിസ്ഥാന സിസ്റ്റം എറർ ട്രാൻസ്‌പറന്റ്‌ലി ഫോർവേർഡ് ചെയ്യുന്നു, `EmptySet` ഏമ്പ്റ്റി സിഗ്നൽ സെറ്റ് സൂചിപ്പിക്കുന്നു, `Unsupported` ബാക്ക്എൻഡ് അഭ്യർത്ഥിച്ച സിഗ്നൽ പിൻഗണിക്കുന്നില്ലെന്ന് സൂചിപ്പിക്കുന്നു, `NoRuntime` നിലവിലെ ത്രേഡ് `hio_exec` എക്സിക്യൂഷൻ കോണ്ടെക്സ്റ്റിലല്ലെന്ന് സൂചിപ്പിക്കുന്നു; `From<SignalError> for io::Error` ഇംപ്ലീമെന്റ് ചെയ്യുന്നു.
