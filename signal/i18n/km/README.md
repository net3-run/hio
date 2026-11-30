[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

បណ្ណាល័យ cross-platform របស់ hio សម្រាប់សម្លឹងសញ្ញា process, hot reload និង graceful shutdown។

ប្រព័ន្ធប្រតិបត្តិការផ្សេងៗនៅជាន់ក្រោម ផ្តល់ contract សញ្ញាសុទ្ធ តាមរយៈ `hio_trait::SignalDriver`។ លើសពីនេះ `hio_signal` បិទបាំងភាពខុសគ្នារវាង platform, ផ្តល់សូរសញ្ញាច្បាស់លាស់ច្រើន, ការរង់ចាំ async ម្តងសិន, រលូនគ្រប់គ្រងសេវាសុទ្ធ `Control`, ទង់សញ្ញា hot reload និង shutdown ឆ្លង thread lock-free, ព្រមទាំង callback listener ដែលបាន arm ជា sync។

Hot reload និង shutdown នៅជាន់ contract គឺជាសេតសញ្ញាដាច់ដោយឡែកពីគ្នាពីរ: Unix ប្រើ `SIGHUP` សម្រាប់ hot reload, Windows ប្រើ console close event សម្រាប់ shutdown។ ដូច្នេះ daemon មិន misinterpret ការបិទ window ជា hot reload, ក៏មិន misinterpret ការ disconnect ជា shutdown ដែរ។

ការ invoke `watch_with`, `ShutdownFlag::watch` ឬ `ReloadFlag::watch` នឹង sync complete ការ register OS signal handler មុនពេល return។ សញ្ញាដែលមកដល់ភ្លាមៗក្រោយ return ក៏ត្រូវបាន backend ដាក់ចូល handle queue, មិនបាត់បង់នៅពេល window មុន task async ត្រូវបាន schedule ដំបូង។

## ចំណុចរចនាសំខាន់

- គ្មាន conditional compilation platform ណា៖ ក្នុង package គ្មាន `#[cfg]` ទេ, សរសេរសុទ្ធតាម `SignalDriver` និង `SignalSet`។
- រង់ចាំបន្តបន្ទាប់មិនបាត់សញ្ញា៖ `Signal` ក្នុង lifecycle រក្សា latch សញ្ញាដែលបាន subscribe ជាប្រកប, ព្រឹត្តិការណ៍ដែលមកដល់រវាង `recv` ពីរគ្រុះ នឹង return ភ្លាមនៅពេលរង់ចាំក្រោម។
- រលូនគ្រប់គ្រងសុទ្ធ៖ `Control` ប្រើ `recv` ម្តងសិន ទទួលទាំងសញ្ញា hot reload និង shutdown, បកស្រាយជា `ControlEvent` តាមប្រភេទសញ្ញា។ បើសញ្ញាតែមួយស្ថិតក្នុងសេតទាំងពីរ គឺដ្ឋាប់តាម hot reload។
- ការ poll ឆ្លង thread lock-free៖ `ShutdownFlag` ប្រើ atomic ទីបាយតែមួយ កត់ត្រាថា shutdown ឬមិន និង `SignalKind` ជាក់លាក់, `ReloadFlag` ប្រើ monotonic ទីជំនាន់ ឱ្យ thread ច្រើនរក្សា cursor ដាច់ដោយឡែក ដើម្បីពិនិត្យ hot reload។
- ការ arm sync ការពារ race condition៖ ការបើក backend listener កើតឡើងមុន task spawn។ បើ thread បច្ចុប្បន្នមិនកំពុង run `hio_exec` runtime, នឹង release handle ភ្លាម និង return `SignalError::NoRuntime`។

## រចនាសម្ព័ន្ធទ្រឺ

| ឯកសារ                | ខ្លឹមសា                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | ការពិពណ៌នាជាន់ package និង export សញ្ញាសាធារណ៍។                                                            |
| `src/error.rs`      | កំណត់ error `SignalError` និង conversion ទៅ `io::Error`។                                         |
| `src/signal.rs`     | សូរសញ្ញាច្បាស់លាស់ `Signal`, ការរង់ចាំ async ម្តងសិន និងរលូនគ្រប់គ្រងសុទ្ធ `Control`។                         |
| `src/flag.rs`       | ទង់ shutdown `ShutdownFlag`, ទីជំនាន់ hot reload `ReloadFlag`, task guard `SignalWatch` និង callback listener។ |
| `examples/watch.rs` | Demo ដែល run លើ simulated backend រលូនគ្រប់គ្រងសុទ្ធ, ការ poll ទីជំនាន់ hot reload និងទង់ shutdown។                          |

## ការប្រើ និង interface

```rust
//! ក្នុង simulated backend ដែលមាន certainty, run រលូនគ្រប់គ្រងសេវាសុទ្ធ: ប្រើ handle [`Control`] តែមួយ ដើម្បី dispatch សញ្ញា hot reload និង shutdown,
//! ប្រើ [`ReloadFlag`] តាមដានទីជំនាន់ hot reload ឆ្លង thread, ប្រើ [`ShutdownFlag`] កត់ត្រាសញ្ញា shutdown។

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

/// ពេលវេលា timeout ខាងលើ សម្រាប់ thread ពិនិត្យ រង់ចាំសញ្ញា hot reload។
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // ទង់ទាំងពីរជា shared atomic state, worker thread អាចប្រើ cursor ដាច់ដោយឡែក ដើម្បី poll ទីជំនាន់ hot reload, ខណៈដែល executor តែងរក្សា
  // handle សម្លឹង; មុន spawn thread គឺត្រូវរួមថយទីជំនាន់ដំបូង, ដើម្បីចៀសវាង thread ដែល spawn យឺត រំលង hot reload ដំបូង។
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

  // handle គ្រប់គ្រងតែមួយ ដំណើរការសញ្ញាពីរប្រភេទប៉ុណ្ណា: ទទួល hot reload បន្ត run, ទទួល shutdown ឈប់។
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // ការ register សញ្ញា បាន sync complete មុន await ដំបូង, សញ្ញាដែលមកដល់ភ្លាមៗក្រោយ return នឹងត្រូវបាន backend ដាក់ queue មិនបាត់បង់។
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

  // បញ្ចូលសញ្ញាមួយម្តងម្តង រវាងពេលបញ្ចូល ឯរុញ executor, ដើម្បីធានាថា delivery ម្តងៗត្រូវបាន observe ដាច់ដោយឡែក។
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

Demo ដើរលើ simulated backend ដែលមាន certainty, output មានទម្រង់ `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`។ `polled` ជាទីជំនាន់ដែល thread ពិនិត្យ observe, រង់ចាំយូរជាងនេះទើបឃើញ hot reload ទីពីរ, ដូច្នេះអាចជា `Some(1)` ឬ `Some(2)`។

## interface

### សូរសញ្ញាច្បាស់លាស់

`Signal<D>` ផ្តល់ `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` និង `close`។

- `open` ពិនិត្យយក្ស សេតមិនទទេ និងសញ្ញាទាំងអស់ត្រូវបាន backend បច្ចុប្បន្ន support, បើមិនមែននោះនឹង return `SignalError::EmptySet` ឬ `SignalError::Unsupported` ដាច់ដោយឡែក។
- `open_supported` ធ្វើ intersection រវាងសេតដែល request និង capability របស់ backend, បើ intersection ទទេ នឹង return `SignalError::Unsupported`។ `shutdown` ត្រូវនឹង `SignalSet::TERM`, `shutdown_all` ត្រូវនឹង `SignalSet::SHUTDOWN`, `reload` ត្រូវនឹង `SignalSet::RELOAD`។

### ការរង់ចាំ async ម្តងសិន

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` និង `reload` នឹង arm handle ក្នុងពេល `await` ម្តងសិន ហើយ release ពេល return ឬ cancel។ `wait_any` ពិនិត្យយក្ស input ធមណ៍, អនុគមន៍ជម្រើសផ្សេងទៀត auto filter ទៅជា subset ដែល platform បច្ចុប្បន្ន support។

### រលូនគ្រប់គ្រងសេវាសុទ្ធ

`Control<D>` រួមបញ្ចូលសេត hot reload មួយ និងសេត shutdown មួយ ទៅក្នុង handle សម្លឹងតែមួយ។

- `open` ប្រើ default ការរួមបញ្ចូល: `SignalSet::SHUTDOWN` សម្រាប់ shutdown, `SignalSet::RELOAD` សម្រាប់ hot reload។
- `with_set` ទទួលសេតពីរក្នុង custom។ បើ union ទទេ នឹង return `SignalError::EmptySet`, បើ backend មិន support សញ្ញាណាមួយទេ នឹង return `SignalError::Unsupported`។
- `set` return សេតសញ្ញាដែលបាន arm ជាក់ស្តែង។
- `recv` រង់ចាំព្រឹត្តិការណ៍ក្រោម, return `ControlEvent::Reload` ឬ `ControlEvent::Shutdown(SignalKind)`។ បើសេតមាន intersection សញ្ញានោះនឹងដ្ឋាប់តាម `Reload`, ដូច្នេះ custom ធមណ៍គួររក្សា disjoint, បើមិនមែននោះ shutdown សញ្ញានឹងត្រូវ demote ទៅជា hot reload។
- Handle តែមួយគួរមាន `recv` មួយតែមួយកំពុង ប្រតិបត្ត, កម្មសិទ្ធការ drive កំណត់ wake-up មួយតែមួយក្នុងមួយ handle។
- `close` release handle សម្លឹង។

### ទង់ shutdown និង hot reload ឆ្លង thread

`ShutdownFlag` ផ្តល់ `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, ព្រមទាំង `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` ដែល bind ទៅ runtime បច្ចុប្បន្ន។

`ReloadFlag` ជា monotonic ទីជំនាន់ counter, ផ្តល់ `new`, `epoch`, `trigger`, `changed`, `watch` និង `watch_set`។ `changed(&mut seen)` ពេលទីជំនាន់រីក គឺ update cursor និង return `true`។ Thread ច្រើនរក្សា cursor ដាច់ដោយឡែក អាច observe hot reload តែមួយដាច់ដោយឡែក, hot reload ច្រើនដែលមកដល់រវាង poll ពីរគ្រុះនឹង combine ជាការ observe ម្តងសិន, ប៉ុន្តែតម្លៃទីជំនាន់មិនបាត់បង់ទេ។

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` និង `watch_control_with` return `SignalWatch`។ `watch_control_with` ប្រើ callback តាម `ControlEvent`, ស្មើនឹង sync open `Control` រួច dispatch ព្រឹត្តិការណ៍មួយម្តងម្តង។ ពេល `SignalWatch` destruct គឺ detach task ហើយរក្សា listener កើត, ក៏អាច invoke `cancel`, `abort` ឬ `is_finished` ដើម្បី deactivate ដោយសុដ្ឋាន និង query ស្ថានភាព។

### កំហុស

`SignalError` ប្រកបចា 4 ស្ថានភាព៖ `Io` transparent forward គ្រឹះបង្អ្រៀន system error, `EmptySet` បង្ហាញសេតសញ្ញាទទេ, `Unsupported` បង្ហាញ backend មិន support សញ្ញាដែល request, `NoRuntime` បង្ហាញ thread បច្ចុប្បន្នមិនស្ថិតក្នុង `hio_exec` runtime context, ព្រមទាំង implement `From<SignalError> for io::Error`។
