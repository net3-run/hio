[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

የhio መስተጋቢ-ፕላቶፍ ፕሮሰስ ሰገን ጥረት፣ ሆት ሬሎድ እና ሕያዳ ማቋረጥ መጋድሚያ።

ጥልቁ የተለያዩ ንዑስ ሥርዓቶች በ`hio_trait::SignalDriver` አማካኝነት ጥረት-ሃፋን የሰገን ዋናን ጥረት ይሰጣሉ። በዚህ ላይ፣ `hio_signal` የፕላቶፍ ልዩነቶችን ይደቀምል፣ ጸደይ ብዙ-ሰገን ስትሪም፣ አንድ-ጊዜ አሲንክሮነስ ጥረት፣ ዋና አገልግሎት ቁጥር ስትሪም `Control`፣ የብዙ-መስመር ነቅሪ-ገብ የሆነ ሆት ሬሎድ እና ማቋረጥ ምልክት፣ እና ገብታ-ጥገት ብቐር ጥረት ይሰጣል።

ሆት ሬሎድ እና ማቋረጥ በዋና ሰገን ደረጃ ሁለት ያልተገናኙ ሰገን ስብስቦች ናቸው፡ Unix `SIGHUP`ን ለሬሎድ ይጠቀማል፣ Windows ደግሞ የኮንሶል ማቋረጥ ሂደትን ለማቋረጥ ይጠቀማል። ጋዳጭ ፕሮሰስ ስለዚህ ማቋረጥን ሆት ሬሎድ አይገምትም፣ የሰለጠፈንም ማቋረጥ አይገምትም።

`watch_with`፣ `ShutdownFlag::watch` ወይም `ReloadFlag::watch`ን ሲጠሩ፣ ንዑስ ሥርዓቱ የሰገን ሙከራን ገብታ-ጥገት ጋር ያጸድቃል። ሰገን ከመመለሱ በኋላ ከጥቂት ዋና ይጠግባለች፣ በኋላ ማምቤቅ በመስመር ቅደም-ተከተል ይቀመጣል፣ ከአሲንክሮነስ ስራ ቀዳሚ ስገራ በፊት ያለውን መስኮት ጊዜ አይጠፋም።

## የዲዛይን ዋና ነጥቦች

- ዜሮ የፕላቶፍ ቅጠያማ ምሰረታ፡ ጋባዱ ውስጥ `#[cfg]` የለም፣ በአንድነት ወደ `SignalDriver` እና `SignalSet` ተዘጋቢ ይጻፋል።
- ቀጣይነት ያለው ጥረት ሰገን አይጠፋም፡ `Signal` በህይወት ዘመኑ ውስጥ ተመዝገቡ ሰገኖችን ቀጣይነት ያጸድቃል፣ በሁለት `recv` መካከል የደረሱ ሂደቶች በቀጣዩ ጥረት ወጥ ይመለሳሉ።
- ዋና ቁጥር ስትሪም፡ `Control` በአንድ `recv` ቀጥቶ ሆት ሬሎድ እና ማቋረጥ ሰገኖችን ይቀበላል፣ በሰገን ዓይነት ወደ `ControlEvent` ይቀየራል፤ አንድ ሰገን በሁለቱም ስብስቦች ውስጥ ከተገኘ በሬሎድ ይቆጠራል።
- የብዙ-መስመር ነቅሪ-ገብ ምርመራ፡ `ShutdownFlag` በአንድ ባይት አቶሚክ ሁነታ ማቋረጥ እና ዝርዝር `SignalKind`ን ይመዘግባል፣ `ReloadFlag` ደግሞ ዘግይቶ የሚጨምር ዘመን ይጠቀማል፣ ብዙ መስመሮች እያንዳንዳቸው የራሳቸውን ጋሪት ለሬሎድ ምርመራ ያሸግባሉ።
- ገብታ-ጥገት ልወ-ማከላከል፡ ኋላ ጥረት ከስራ ኃላፊነት በፊት ይከፈታል፤ አሁን ያለው መስመር `hio_exec` ሙከራ ማሰራችን ሲሆን፣ ክብ-ቆንጫ ስለማለፈ ወጥ ይተጠበቃል እና `SignalError::NoRuntime` ይመለሳል።

## የማስፋሻ ንጽሥፈት

| ማስፋሻ                | ተለጣፊ                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | የጋባድ ደረጃ አጫጭር እና ትክክለኛ ምልክት ግብ።                                                            |
| `src/error.rs`      | `SignalError` ስሌት ግምገማ እና `io::Error` ለውጥ።                                         |
| `src/signal.rs`     | ጸደይ ሰገን ስትሪም `Signal`፣ አንድ-ጊዜ አሲንክሮነስ ጥረት እና ዋና ቁጥር ስትሪም `Control`።                         |
| `src/flag.rs`       | ማቋረጥ ምልክት `ShutdownFlag`፣ ሆት ሬሎድ ዘመን `ReloadFlag`፣ ስራ ጋዳጭ `SignalWatch` እና ተመለሳ-ጥረት። |
| `examples/watch.rs` | በሞከራ ኋላ ላይ ዋና ቁጥር ስትሪም፣ ሆት ሬሎድ ዘመን ምርመራ እና ማቋረጥ ምልክት የሚያሳይ ጋገብ።                          |

## መጠቀም እና መገናኛ

```rust
//! በወጥ ቀሪ ሞከራ ኋላ ላይ ዋና አገልግሎት ቁጥር ስትሪም ማሰራት፡ በአንድ [`Control`] ክብ-ቆንጫ ሆት ሬሎድ እና ማቋረጥ ሂደቶችን ማስተላለፍ፣
//! በ[`ReloadFlag`] ብዙ-መስመር ሆት ሬሎድ ዘመንን ማከታተል፣ በ[`ShutdownFlag`] ማቋረጥ ሰገንን መመዝገብ።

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

/// የምርመራ መስመር ለሬሎድ ሰገን ጥረት ወደፊት ጊዜ ገደብ።
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // ሁለቱም ምልክቶች የተጋላጭ አቶሚክ ሁነታ ናቸው፣ የሥራ መስመሮች ነፃ ጋሪቶችን በመጠቀም ሆት ሬሎድ ዘመንን ማሳያ፣ ሙከራ ማሰራችን ይገባል
  // ጥረት ክብ-ቆንጫ፤ መስመር ከመጀመር በፊት መነሻ ዘመን ያንበባለህ፣ መስመር በሚዘገው ጊዜ የመጀመሪያውን ሬሎድ እንዳትያያው።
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

  // አንድ ቁጥር ክብ-ቆንጫ ብዙ ሰገኖችን በአንድ ጊዜ ያያዛል፡ ሬሎድ ከተቀበለ ሥራ ይቀጥላል፣ ማቋረጥ ከተቀበለ ይወጣል።
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // የሰገን ምዝገባ ከመጀመሪያ await በፊት በገብታ-ጥገት ይጠናል፣ ከመመለሱ በኋላ ወጥ የደረሰ ሰገን በኋላ ማምቤቅ በምስር ቅደም-ተከተል ይቀመጣልና አይጠፋም።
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

  // ሰገኖችን አንድ-አንድ በመግባት እና በሁለቱ መግባቶች መካከል ሙከራ ማሰራችንን በማንቀሳቀስ፣ እያንዳንዱን መልሳ በቀላላ እንዲታይ አረጋግጥ።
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

ጋገቡ በወጥ ቀሪ ሞከራ ኋላ ላይ ይሠራል፣ ውጤት መልኩ `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` ነው። `polled` የምርመራ መስመር ያየው ዘመን ነው፣ ትቶም ጊዜ መጠንቅቆ የሁለተኛውን ሬሎድ ለማየት ስለሚያስፈልግ፣ `Some(1)` ወይም `Some(2)` ሊሆን ይችላል።

## መገናኛ

### ጸደይ ሰገን ስትሪም

`Signal<D>` `open`፣ `open_supported`፣ `ctrl_c`፣ `shutdown`፣ `shutdown_all`፣ `reload`፣ `set`፣ `recv` እና `close` ይሰጣል።

- `open` ስብስቡ ባዶ እንደሆነ እና ሁሉም ሰገኖች በአሁን ኋላ ማምቤቅ እንደሚደገፉ በጥብቅ ያረጋግጣል፣ ካልሆነ በተለየ `SignalError::EmptySet` ወይም `SignalError::Unsupported` ይመልሳል።
- `open_supported` የተጠየቀውን ስብስብ ከኋላ ማምቤቅ ክብረት ጋር ያጋጣል፣ መጋጠሙ ባዶ ሲሆን `SignalError::Unsupported` ይመልሳል፤ `shutdown` ለ `SignalSet::TERM`፣ `shutdown_all` ለ `SignalSet::SHUTDOWN`፣ `reload` ለ `SignalSet::RELOAD` ይገባል።

### አንድ-ጊዜ አሲንክሮነስ ጥረት

`ctrl_c`፣ `wait`፣ `wait_any`፣ `shutdown`፣ `shutdown_all` እና `reload` በአንድ `await` ጊዜ ክብ-ቆንጫ ያስገባሉና መመለስ ወይም ማቋረጥ ሲሆን ይተጠበቃሉ። `wait_any` የግቤት ስብስብ በጥብቅ ያረጋግጣል፣ ወዲሱ የመቸነት ተግባራት በአካላዊ ለፕላቶፉ የሚደገፉን ምንጩ ቅጅ በራስ-ስርዓት ያጣጥማሉ።

### ዋና አገልግሎት ቁጥር ስትሪም

`Control<D>` ሆት ሬሎድ ስብስብን ከማቋረጥ ስብስብ አንድ ጥረት ክብ-ቆንጫ ውስጥ ይገባሉ።

- `open` ወጥ ጥረት ይጠቀማል፡ `SignalSet::SHUTDOWN` ለማቋረጥ፣ `SignalSet::RELOAD` ለሬሎድ።
- `with_set` በራስ የተፈጠሩ ሁለት ስብስቦችን ይቀበላል፤ ስብስቦቹ ስብስብ ሲሆን `SignalError::EmptySet` ይመልሳል፣ ኋላ ማምቤቅ አንዱንም ሰገን ካላደገፈ `SignalError::Unsupported` ይመልሳል።
- `set` በእውነት የተገባው የሰገን ስብስብን ይመልሳል።
- `recv` ለቀጣዩ ሂደት ይጠበቃል፣ `ControlEvent::Reload` ወይም `ControlEvent::Shutdown(SignalKind)` ይመልሳል። ስብስቦች መጋጠም ሲኖር ያ ሰገን እንደ `Reload` ይቆጠራል፣ ስለዚህ በራስ የተፈጠሩ ስብስቦች አይጋጠሙ ማለት ይመረጣል፣ ካልሆነ ማቋረጥ ሰገን ወደ ሬሎድ ይቀንሳል።
- አንድ ክብ-ቆንጫ በአንድ ጊዜ አንድ `recv` ብቻ ሊኖር ይገባዋል፣ ሙከራ ማሰራችን ክብ-ቆንጫ ለእያንዳንዱ አንድ መነሳያ ብቻ ይመዘግባል።
- `close` ጥረት ክብ-ቆንጫን ይተጠባሉ።

### ብዙ-መስመር ማቋረጥ እና ሆት ሬሎድ ምልክቶች

`ShutdownFlag` `new`፣ `hit`፣ `kind`፣ `set`፣ `set_kind`፣ `reset` እና ከአሁን ሙከራ ማሰራችን ጋር ተጣራ `watch`፣ `watch_ctrl_c`፣ `watch_shutdown`፣ `watch_shutdown_all` ይሰጣል።

`ReloadFlag` ዘግይቶ የሚጨምር ዘመን ቁጣሪ ነው፣ `new`፣ `epoch`፣ `trigger`፣ `changed`፣ `watch` እና `watch_set` ይሰጣል። `changed(&mut seen)` ዘመን ሲጨምር ጋሪቱን ያዘጋጃል እና `true` ይመልሳል፤ ብዙ መስመሮች እያንዳንዳቸው ጋሪት ሲያሸግቡ አንድ ሬሎድ በነፃነት ማየት ይችላሉ፣ በሁለት ምርመራዎች መካከል የደረሱ ብዙ ሬሎዶች ወደ አንድ ተገለጫ ይገባሉ፣ ግን ዘመን ዋጋ አይጠፋም።

`watch_with`፣ `watch_ctrl_c_with`፣ `watch_shutdown_with`፣ `watch_shutdown_all_with`፣ `watch_reload_with` እና `watch_control_with` `SignalWatch` ይመልሳሉ። `watch_control_with` በ `ControlEvent` ተመለሳ ነው፣ ገብታ-ጥገት `Control` ክፈቶ እያንዳንዱን ሂደት በማስተላለፍ ለእያንዳንዱ ተመሳሳይ ነው። `SignalWatch` ሲጣፋ ሥራን ይገልጣል ግን ጥረቱን ተግባራዊ ያደርጋል፣ `cancel`፣ `abort` ወይም `is_finished` ሊተጠቀሙ ይችላሉ።

### ስሌት

`SignalError` አራት ዓይነት ሁነታዎችን ያለጣል፡ `Io` ከፊተኛ የንዑስ ሥርዓት ስሌትን በግልጽነት ያስተላልፋል፣ `EmptySet` ባዶ የሰገን ስብስብ ያመለክታል፣ `Unsupported` ኋላ ማምቤቅ የተጠየቀውን ሰገን አላደገፈም ይጠቁማል፣ `NoRuntime` አሁን ያለው መስመር `hio_exec` ሙከራ አውድ ውስጥ አልገባም ያመለክታል፣ እና `From<SignalError> for io::Error` ያሰራል።
