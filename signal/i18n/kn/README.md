[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

hio ನಿಂದ ಕ್ರಾಸ್-ಪ್ಲಾಟ್‌ಫಾರ್ಮ್ ಪ್ರಕ್ರಿಯೆ ಸಿಗ್ನಲ್ ಮನವಣ್ಣ, ಹಾಟ್ ರಿಲೋಡ್ ಮತ್ತು ಸ್ವಚ್ಛ ಶಟ್‌ಡೌನ್ ಲೈಬ್ರರಿ.

ಉಳೆ ಲೇಯರ್‌ನಲ್ಲಿ ವಿಭಿನ್ನ ಆಪರೇಟಿಂಗ್ ಸಿಸ್ಟಮ್‌ಗಳು `hio_trait::SignalDriver` ಮೂಲಕ ಒಂದು ಸಾಮಾನ್ಯ ಸಿಗ್ನಲ್ ಒಪ್ಪಂದವನ್ನು ಹೊರಗೆ ಒದಗಿಸುತ್ತವೆ. ಇದರ ಮೇಲೆ, `hio_signal` ಪ್ಲಾಟ್‌ಫಾರ್ಮ್ ವ್ಯತ್ಯಾಸಗಳನ್ನು ಮರೆಮಾಡಿ, ಸ್ಥಿರ ಬಹು-ಸಿಗ್ನಲ್ ಪ್ರವಹ, ಒನ್-ಟೈಮ್ ಅಸಿಂಕ್ರೋನಸ್ ಏಟ್, ಸಾಮಾನ್ಯ ಸರ್ವಿಸ್ ಕಂಟ್ರೋಲ್ ಫ್ಲೋ `Control`, ಕ್ರಾಸ್-ಥ್ರೆಡ್ ಲಾಕ್-ಫ್ರೀ ರಿಲೋಡ್ ಮತ್ತು ಶಟ್‌ಡೌನ್ ಫ್ಲಾಗ್‌ಗಳು, ಮತ್ತು ಸಿಂಕ್ರೋನಸ್ ಆರ್ಮ್‌ಡ್ ಕ್ಯಾಬ್‌ಬಾಕ್ ಮನವಣ್ಣ ಒದಗಿಸುತ್ತದೆ.

ರಿಲೋಡ್ ಮತ್ತು ಶಟ್‌ಡೌನ್ ಒಪ್ಪಂದ ಲೇಯರ್‌ನಲ್ಲಿ ಎರಡು ಪರಸ್ಪರ ವಿನಾಶಕಾರಿ ಸಿಗ್ನಲ್ ಸೆಟ್‌ಗಳಾಗಿವೆ: Unix `SIGHUP` ಬಳಸಿ ರಿಲೋಡ್ ಮಾಡುತ್ತದೆ, Windows ಕನ್ಸೋಲ್ ಮುಚ್ಚುವ ಘಟನೆ ಬಳಸಿ ಶಟ್‌ಡೌನ್ ಮಾಡುತ್ತದೆ. ಇದರಿಂದ ಡೀಮನ್ ಪ್ರಕ್ರಿಯೆ ಮುಚ್ಚುವ ಕಿಟಕಿಯನ್ನು ಹಾಟ್ ರಿಲೋಡ್ ಎಂದು ತಪ್ಪಾಗಿ ಪರಿಗಣಿಸುವುದಿಲ್ಲ, ಸ್ಪ್ಲೀಟ್ ಅನ್ನು ಶಟ್‌ಡೌನ್ ಎಂದು ತಪ್ಪಾಗಿ ಪರಿಗಣಿಸುವುದಿಲ್ಲ.

`watch_with`, `ShutdownFlag::watch` ಅಥವಾ `ReloadFlag::watch` ಕರೆಯುವುದು ರಿಟರ್ನ್ ಮೊದಲು ಆಪರೇಟಿಂಗ್ ಸಿಸ್ಟಮ್ ಸಿಗ್ನಲ್ ಹ್ಯಾಂಡ್ಲರ್ ನೋಂದಣಿಯನ್ನು ಸಿಂಕ್ರೋನಸ್‌ಾಗಿ ಪೂರ್ಣಗೊಳಿಸುತ್ತದೆ. ಸಿಗ್ನಲ್ ರಿಟರ್ನ್ ನಂತೆ ತಕ್ಷಣ ಬಂದರೂ, ಹಿಂಭಾಗದಿಂದ ಹ್ಯಾಂಡಲ್ ಕ್ಯೂ‌ಗೆ ರೇಂಗ್ ಆಗುತ್ತದೆ; ಅಸಿಂಕ್ರೋನಸ್ ಟಾಸ್ಕ್ ಮೊದಲ ಸ್ಕೆಡ್ಯೂಲಿಂಗ್ ಮೊದಲಿನ ವೈನ್ಡೋ ಅವಧಿಯಲ್ಲಿ ಕಳೆಯುವುದಿಲ್ಲ.

## ವಿನ್ಯಾಸದ ಪ್ರಮುಖ ಅಂಶಗಳು

- ಶೂನ್ಯ ಪ್ಲಾಟ್‌ಫಾರ್ಮ್ ಕಂಡೀಶನಲ್ ಕಂಪೈಲೇಶನ್: ಪ್ಯಾಕೇಜ್‌ನಲ್ಲಿ `#[cfg]` ಇಲ್ಲದೆ, `SignalDriver` ಮತ್ತು `SignalSet` ಕಡೆಗೆ ಒನ್‌ವರ್ಕವಾಗಿ ರಚಿಸಲಾಗಿದೆ.
- ನಿರಂತರ ಏಟ್‌ನಲ್ಲಿ ಸಿಗ್ನಲ್ ಕಳೆಯುವುದಿಲ್ಲ: `Signal` ಆದ್ಯಾವಯದ ಜೀವನಕಾಲದಲ್ಲಿ ಸ್ಥಿರವಾಗಿ ಸಬ್‌ಸ್ಕ್ರೈಬ್ ಮಾಡಿದ ಸಿಗ್ನಲ್‌ಗಳನ್ನು ಲಾಚ್ ಮಾಡುತ್ತದೆ; ಎರಡು `recv` ಗ್ಯಾಪ್‌ಗಳ ನಡುವೆ ಬರುವ ಘಟನೆಗಳು ಮುಂದಿನ ಏಟ್‌ನಲ್ಲಿ ತಕ್ಷಣ ರಿಟರ್ನ್ ಆಗುತ್ತವೆ.
- ಸಾಮಾನ್ಯ ಕಂಟ್ರೋಲ್ ಫ್ಲೋ: `Control` ಒಂದೇ `recv` ಇಂದ ರಿಲೋಡ್ ಮತ್ತು ಶಟ್‌ಡೌನ್ ಸಿಗ್ನಲ್‌ಗಳನ್ನು ಒಟ್ಟಿಗೆ ಸ್ವೀಕರಿಸುತ್ತದೆ, ಸಿಗ್ನಲ್ ಪ್ರಕಾರದ ಪ್ರಕಾರ `ControlEvent` ಆಗಿ ಪಾರ್ಸ್ ಮಾಡುತ್ತದೆ; ಒಂದೇ ಸಿಗ್ನಲ್ ಎರಡೂ ಸೆಟ್‌ಗಳಲ್ಲಿ ಒಂದೇ ಸಮಯದಲ್ಲಿದ್ದರೆ ರಿಲೋಡ್ ಆಗಿ ಸಂಸ್ಕರಿಸಲಾಗುತ್ತದೆ.
- ಕ್ರಾಸ್-ಥ್ರೆಡ್ ಲಾಕ್-ಫ್ರೀ ಪಾಲಿಂಗ್: `ShutdownFlag` ಒಂದು-ಬೈಟ್ ಅಟಾಮಿಕ್ ಸ್ಟೇಟ್ ಬಳಸಿ ಶಟ್‌ಡೌನ್ ಆದಿದೆಯೇ ಮತ್ತು ನಿರ್ದಿಷ್ಟ `SignalKind` ನಮೂದಿಸುತ್ತದೆ; `ReloadFlag` ಏಕಮಾನ ಏರಿಕೆ ಜನರೇಶನ್ ಬಳಸಿ ಬಹು ಥ್ರೆಡ್‌ಗಳು ಪ್ರತ್ಯೇಕ ಕರ್ಸರ್‌ಗಳನ್ನು ಪಾಲಿಸಿಕೊಂಡು ರಿಲೋಡ್ ಪರಿಶೀಲಿಸಲು ಅನುವು ಮಾಡಿಕೊಡುತ್ತದೆ.
- ಸಿಂಕ್ರೋನಸ್ ಆರ್ಮ್ ಮಾಡುವುದು ರೇಸ್-ಕಂಡೀಶನ್ ತಡೆ: ಹಿಂಭಾಗದ ಮನವಣ್ಣ ಟಾಸ್ಕ್ ಡೇರಿವೇಶನ್‌ಗಿಂತ ಮೊದಲೆ ಓಪನ್ ಆಗುತ್ತದೆ; ಪ್ರಸ್ತುತ ಥ್ರೆಡ್‌ನಲ್ಲಿ `hio_exec` ಎಕ್ಸೆಕ್ಯೂಟರ್ ಕೆಲಸ ಮಾಡುತ್ತಿಲ್ಲದಿದ್ದರೆ, ಹ್ಯಾಂಡಲ್ ತಕ್ಷಣ ಬಿಡುಗಡೆ ಮಾಡಿ `SignalError::NoRuntime` ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ.

## ಫೈಲ್ ಲೇಔಟ್

| ಫೈಲ್                | ವಿಷ್ಯ                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | ಪ್ಯಾಕೇಜ್-ಲ್ಯಾವ್ ಪ್ರಬಂಧ ಮತ್ತು ಪಬ್ಲಿಕ್ ಸಿಂಬಲ್ ಎಕ್ಸ್‌ಪೋರ್ಟ್‌ಗಳು.                                                            |
| `src/error.rs`      | `SignalError` ದೋಷ ವ್ಯಾಖ್ಯಾನ ಮತ್ತು `io::Error` ಟ್ರಾನ್ಸ್‌ಫಾರ್ಮ್‌ಗಳು.                                         |
| `src/signal.rs`     | ಸ್ಥಿರ ಸಿಗ್ನಲ್ ಪ್ರವಹ `Signal`, ಒನ್-ಟೈಮ್ ಅಸಿಂಕ್ರೋನಸ್ ಏಟ್ ಮತ್ತು ಸಾಮಾನ್ಯ ಕಂಟ್ರೋಲ್ ಫ್ಲೋ `Control`.                         |
| `src/flag.rs`       | ಶಟ್‌ಡೌನ್ ಫ್ಲಾಗ್ `ShutdownFlag`, ರಿಲೋಡ್ ಜನರೇಶನ್ `ReloadFlag`, ಟಾಸ್ಕ್ ಗಾರ್ಡ್ `SignalWatch` ಮತ್ತು ಕ್ಯಾಬ್‌ಬಾಕ್ ಮನವಣ್ಣ. |
| `examples/watch.rs` | ಸಿಮ್ಯುಲೇಟೆಡ್ ಹಿಂಭಾಗದಲ್ಲಿ ಸಾಮಾನ್ಯ ಕಂಟ್ರೋಲ್ ಫ್ಲೋ, ರಿಲೋಡ್ ಜನರೇಶನ್ ಪಾಲಿಂಗ್ ಮತ್ತು ಶಟ್‌ಡೌನ್ ಫ್ಲಾಗ್‌ಗಳ ಡೆಮೋ.                          |

## ಬಳಕೆ ಮತ್ತು ಇಂಟರ್ಫೇಸ್

```rust
//! ಖಚಿತ ಸಿಮ್ಯುಲೇಶನ್ ಹಿಂಭಾಗದಲ್ಲಿ ಸಾಮಾನ್ಯ ಸರ್ವಿಸ್ ಕಂಟ್ರೋಲ್ ಫ್ಲೋ ಚಾಲನೆ: ಒಂದೇ [`Control`] ಹ್ಯಾಂಡಲ್ ಇಂದ ರಿಲೋಡ್ ಮತ್ತು ಶಟ್‌ಡೌನ್ ಘಟನೆಗಳನ್ನು ವಿತರಿಸುತ್ತದೆ,
//! [`ReloadFlag`] ಇಂದ ಕ್ರಾಸ್-ಥ್ರೆಡ್ ರಿಲೋಡ್ ಜನರೇಶನ್ ಟ್ರ್ಯಾಕ್ ಮಾಡಲಾಗುತ್ತದೆ, [`ShutdownFlag`] ಇಂದ ಶಟ್‌ಡೌನ್ ಸಿಗ್ನಲ್ ದಾಖಲಿಸಲಾಗುತ್ತದೆ.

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

/// ಪಾಲಿಂಗ್ ಥ್ರೆಡ್ ರಿಲೋಡ್ ಸಿಗ್ನಲ್ ಏಟ್ ಮಾಡುವುದಕ್ಕೆ ಸುಪರ್ಟೈಮ್ ಮಿತಿ.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // ಎರಡೂ ಫ್ಲಾಗ್‌ಗಳು ಶೇರ್ಡ್ ಅಟಾಮಿಕ್ ಸ್ಟೇಟ್ ಆಗಿವೆ; ವರ್ಕರ್ ಥ್ರೆಡ್ ಪ್ರತ್ಯೇಕ ಕರ್ಸರ್ ಬಳಸಿ ರಿಲೋಡ್ ಜನರೇಶನ್ ಪಾಲಿಸಿಕೊಳ್ಳಬಹುದು, ಎಕ್ಸೆಕ್ಯೂಟರ್ ಮುಂದುವರಿಸಿ
  // ಮನವಣ್ಣ ಹ್ಯಾಂಡಲ್ ಹೊಂದಿರುತ್ತದೆ; ಥ್ರೆಡ್ ಸ್ಟಾರ್ಟ್ ಮಾಡುವ ಮೊದಲು ಮೊದಲ ಜನರೇಶನ್ ಪಠಿಸಿ, ಥ್ರೆಡ್ ವಿಳಂಬದಿಂದ ಸ್ಟಾರ್ಟ್ ಆದಾಗ ಮೊದಲ ರಿಲೋಡ್ ಕಳೆಯುವುದನ್ನು ತಡೆಯಿರಿ.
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

  // ಒಂದೇ ಕಂಟ್ರೋಲ್ ಹ್ಯಾಂಡಲ್ ಎರಡು ಪ್ರಕಾರದ ಸಿಗ್ನಲ್‌ಗಳನ್ನು ಒಟ್ಟಿಗೆ ನಿರ್ವಹಿಸುತ್ತದೆ: ರಿಲೋಡ್ ಬಂದರೆ ಮುಂದುವರಿಸಿ ಚಲಿಸಿ, ಶಟ್‌ಡೌನ್ ಬಂದರೆ ನಿರ್ಗಮಿಸಿ.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // ಸಿಗ್ನಲ್ ನೋಂದಣಿ ಮೊದಲ await ಮೊದಲು ಸಿಂಕ್ರೋನಸ್‌ಾಗಿ ಪೂರ್ಣಗೊಳ್ಳುತ್ತದೆ; ರಿಟರ್ನ್ ನಂತೆ ತಕ್ಷಣ ಬರುವ ಸಿಗ್ನಲ್ ಹಿಂಭಾಗದಿಂದ ಕ್ಯೂ ಮಾಡಲ್ಪಡುತ್ತದೆ, ಕಳೆಯುವುದಿಲ್ಲ.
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

  // ಸಿಗ್ನಲ್‌ಗಳನ್ನು ಒಂದೊಂದಾಗಿ ಇಂಜೆಕ್ಟ್ ಮಾಡಿ ಮತ್ತು ಎರಡು ಇಂಜೆಕ್ಶನ್‌ಗಳ ನಡುವೆ ಎಕ್ಸೆಕ್ಯೂಟರ್‌ನ್ನು ಚಾಲಿಸಿ, ಪ್ರತಿ ಡೆಲಿವರಿ ಪ್ರತ್ಯೇಕವಾಗಿ ಅನ್ವೇಶಿಸಲ್ಪಡುವುದನ್ನು ಖಚಿತಪಡಿಸಿಕೊಳ್ಳಿ.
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

ಡೆಮೋ ಖಚಿತ ಸಿಮ್ಯುಲೇಶನ್ ಹಿಂಭಾಗದಲ್ಲಿ ಚಾಲನೆಯಾಗುತ್ತದೆ; ಔಟ್‌ಪುಟ್ `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` ರೂಪದಲ್ಲಿದೆ. `polled` ಪಾಲಿಂಗ್ ಥ್ರೆಡ್ ಅನ್ವೇಶಿಸಿದ ಜನರೇಶನ್; ಹೆಚ್ಚು ಏಟ್‌ಮಾಡಿದರೆ ಎರಡನೇ ರಿಲೋಡ್ ಕಾಣುತ್ತದೆ, ಆದ್ದರಿಂದ `Some(1)` ಅಥವಾ `Some(2)` ಆಗಿರಬಹುದು.

## ಇಂಟರ್ಫೇಸ್

### ಸ್ಥಿರ ಸಿಗ್ನಲ್ ಪ್ರವಹ

`Signal<D>` ಗೆ `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` ಮತ್ತು `close` ಲಭ್ಯವಿದೆ.

- `open` ಸೆಟ್ ಕೂಡಲಿಲ್ಲ ಮತ್ತು ಎಲ್ಲ ಸಿಗ್ನಲ್‌ಗಳು ಪ್ರಸ್ತುತ ಹಿಂಭಾಗದಿಂದ ಬೆಂಬಲಿತವೆಂದು ಕಠಿಣ ಪರಿಶೀಲನೆ ಮಾಡುತ್ತದೆ; ಇಲ್ಲದಿದ್ದರೆ `SignalError::EmptySet` ಅಥವಾ `SignalError::Unsupported` ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ.
- `open_supported` ಬೇಡಿಕೆ ಸೆಟ್ ಮತ್ತು ಹಿಂಭಾಗದ ಸಾಮರ್ಥ್ಯದ ಸಂಕೇತವನ್ನು ಲೆಕ್ಕಹಾಕುತ್ತದೆ; ಸಂಕೇತ ಖಾಲಿಯಾಗಿದ್ದಾಗ `SignalError::Unsupported` ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ; `shutdown` `SignalSet::TERM` ಗೆ, `shutdown_all` `SignalSet::SHUTDOWN` ಗೆ, `reload` `SignalSet::RELOAD` ಗೆ ಅನುರೂಪ.

### ಒನ್-ಟೈಮ್ ಅಸಿಂಕ್ರೋನಸ್ ಏಟ್

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` ಮತ್ತು `reload` ಒಂದೇ `await` ಅವಧಿಯಲ್ಲಿ ಹ್ಯಾಂಡಲ್ ಆರ್ಮ್ ಮಾಡಿ, ರಿಟರ್ನ್ ಅಥವಾ ಕ್ಯಾನ್ಸಲ್ ಆದಾಗ ಬಿಡುಗಡೆ ಮಾಡುತ್ತವೆ. `wait_any` ಇನ್‌ಪುಟ್ ಸೆಟ್‌ನ ಕಠಿಣ ಪರಿಶೀಲನೆ ಮಾಡುತ್ತದೆ; ಉಳಿದ ಕನ್ವೀನಿಯೆಂಟ್ ಫಂಕ್ಷನ್‌ಗಳು ಪ್ರಸ್ತುತ ಪ್ಲಾಟ್‌ಫಾರ್ಮ್ ಬೆಂಬಲಿತ ಅಡ್‌ಸೆಟ್‌ಗೆ ಸ್ವಯಂಚಾಲಿತವಾಗಿ ಫಿಲ್ಟರ್ ಮಾಡುತ್ತವೆ.

### ಸಾಮಾನ್ಯ ಸರ್ವಿಸ್ ಕಂಟ್ರೋಲ್ ಫ್ಲೋ

`Control<D>` ಒಂದು ರಿಲೋಡ್ ಸೆಟ್ ಮತ್ತು ಒಂದು ಶಟ್‌ಡೌನ್ ಸೆಟ್ ಅನ್ನು ಒಂದೇ ಮನವಣ್ಣ ಹ್ಯಾಂಡಲ್‌ನಲ್ಲಿ ಜೋಡಿಸುತ್ತದೆ.

- `open` ಡೀಫಾಲ್ಟ್ ಸಂಯೋಜನೆಯನ್ನು ಬಳಸುತ್ತದೆ: `SignalSet::SHUTDOWN` ಶಟ್‌ಡೌನ್, `SignalSet::RELOAD` ರಿಲೋಡ್.
- `with_set` ಕಸ್ಟಮ್ ಎರಡು ಸೆಟ್‌ಗಳನ್ನು ಸ್ವೀಕರಿಸುತ್ತದೆ; ಯೂನಿಯನ್ ಖಾಲಿಯಾಗಿದ್ದರೆ `SignalError::EmptySet` ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ, ಹಿಂಭಾಗ ಯಾವುದನ್ನೂ ಬೆಂಬಲಿಸದಿದ್ದರೆ `SignalError::Unsupported` ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ.
- `set` ನೈಜ ಆರ್ಮ್ ಮಾಡಿದ ಸಿಗ್ನಲ್ ಸೆಟ್ ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ.
- `recv` ಮುಂದಿನ ಘಟನೆಗೆ ಏಟ್ ಮಾಡಿ, `ControlEvent::Reload` ಅಥವಾ `ControlEvent::Shutdown(SignalKind)` ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ. ಸೆಟ್‌ಗಳಿಗೆ ಒಪ್ಪಂದವಿದ್ದರೆ ಆ ಸಿಗ್ನಲ್‌ನನ್ನು `Reload` ಆಗಿ ಸಂಸ್ಕರಿಸಲಾಗುತ್ತದೆ; ಆದ್ದರಿಂದ ಕಸ್ಟಮ್ ಸೆಟ್‌ಗಳು ಒಪ್ಪಂದರಹಿತವಾಗಿರುತ್ತಿರಬೇಕು, ಇಲ್ಲದಿದ್ದರೆ ಶಟ್‌ಡೌನ್ ಸಿಗ್ನಲ್ ರಿಲೋಡ್‌ಗೆ ಡೌನ್‌ಗ್ರೇಡ್ ಆಗುತ್ತದೆ.
- ಒಂದೇ ಹ್ಯಾಂಡಲ್‌ನಲ್ಲಿ ಒಂದೇ ಸಮಯದಲ್ಲಿ ಒಂದೇ `recv` ಟ್ರಾವೆಲ್‌ನಲ್ಲಿ ಇರಬೇಕು; ಡ್ರೈವರ್ ಒಪ್ಪಂದವು ಪ್ರತಿ ಹ್ಯಾಂಡಲ್‌ಗೆ ಒಂದೇ ವೇಕ್ಯರ್ ನೋಂದಾಯಿಸುತ್ತದೆ.
- `close` ಮನವಣ್ಣ ಹ್ಯಾಂಡಲ್ ಬಿಡುಗಡೆ ಮಾಡುತ್ತದೆ.

### ಕ್ರಾಸ್-ಥ್ರೆಡ್ ಶಟ್‌ಡೌನ್ ಮತ್ತು ರಿಲೋಡ್ ಫ್ಲಾಗ್‌ಗಳು

`ShutdownFlag` ಗೆ `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, ಮತ್ತು ಪ್ರಸ್ತುತ ಎಕ್ಸೆಕ್ಯೂಟರ್‌ಗೆ ಬೈಂಡ್ ಆದ `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` ಲಭ್ಯವಿದೆ.

`ReloadFlag` ಏಕಮಾನ ಜನರೇಶನ್ ಕೌಂಟರ್ ಆಗಿದೆ; `new`, `epoch`, `trigger`, `changed`, `watch` ಮತ್ತು `watch_set` ಒದಗಿಸುತ್ತದೆ. `changed(&mut seen)` ಜನರೇಶನ್ ಮುಂದೆ ಸಾಗಿದಾಗ ಕರ್ಸರ್ ಅಪ್ಡೇಟ್ ಮಾಡಿ `true` ರಿಟರ್ನ್ ಮಾಡುತ್ತದೆ; ಬಹು ಥ್ರೆಡ್‌ಗಳು ಪ್ರತ್ಯೇಕ ಕರ್ಸರ್‌ಗಳನ್ನು ಹೊಂದಿ ಒಂದೇ ರಿಲೋಡ್ ಅನ್ನು ಸ್ವತಂತ್ರವಾಗಿ ಅನ್ವೇಶಿಸಬಹುದು; ಎರಡು ಪಾಲಿಂಗ್‌ಗಳ ನಡುವೆ ಬರುವ ಬಹು ರಿಲೋಡ್‌ಗಳು ಒಂದೇ ಅನ್ವೇಶನವಾಗಿ ಒಂದುಗೂಡುತ್ತವೆ, ಆದರೆ ಜನರೇಶನ್ ಮೌಲ್ಯ ಕಳೆಯುವುದಿಲ್ಲ.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` ಮತ್ತು `watch_control_with` ಗಳು `SignalWatch` ರಿಟರ್ನ್ ಮಾಡುತ್ತವೆ. `watch_control_with` `ControlEvent` ಆಧಾರಿತ ಕ್ಯಾಬ್‌ಬಾಕ್; ಇದು ಸಿಂಕ್ರೋನಸ್‌ಾಗಿ `Control` ಓಪನ್ ಮಾಡಿ ಘಟನೆ-ಘಟನೆ ಫಾರ್ವರ್ಡ್ ಮಾಡಲು ಸಮಾನ. `SignalWatch` ಡಿಸ್ಟ್ರ್ಯೂಕ್ಷನ್ ಆದಾಗ ಟಾಸ್ಕ್ ಅನ್ನು ವಿಚ್ಛಿನ್ನಗೊಳಿಸಿ ಮನವಣ್ಣ ಪ್ರಬಲವಾಗಿರಬೇಕು; `cancel`, `abort` ಅಥವಾ `is_finished` ಕರೆಯುವ ಮೂಲಕ ಸಕ್ರಿಯವಾಗಿ ಉಂಟಾಗಿಸಿ ಸ್ಟೇಟ್ ಪರಿಶೀಲಿಸಬಹುದು.

### ದೋಷಗಳು

`SignalError` ನಾಲ್ಕು ಪ್ರಕಾರದ ಸ್ಟೇಟ್‌ಗಳನ್ನು ಪ್ರತ್ಯೇಕಿಸುತ್ತದೆ: `Io` ಮೂಲದ ಸಿಸ್ಟಮ್ ದೋಷಗಳನ್ನು ಪಾರ್ದರ್ಶಕವಾಗಿ ಫಾರ್ವರ್ಡ್ ಮಾಡುತ್ತದೆ, `EmptySet` ಖಾಲಿ ಸಿಗ್ನಲ್ ಸೆಟ್ ಅನ್ನು ಸೂಚಿಸುತ್ತದೆ, `Unsupported` ಹಿಂಭಾಗ ಬೇಡಿಕೆ ಸಿಗ್ನಲ್ ಬೆಂಬಲಿಸುವುದಿಲ್ಲ ಎಂಬುದನ್ನು ಸೂಚಿಸುತ್ತದೆ, `NoRuntime` ಪ್ರಸ್ತುತ ಥ್ರೆಡ್ `hio_exec` ಎಕ್ಸೆಕ್ಯೂಶನ್ ಕಾಂಟೆಕ್ಸ್ಟ್‌ಗೆ ಪ್ರವೇಶಿಸಿಲ್ಲ ಎಂಬುದನ್ನು ಸೂಚಿಸುತ್ತದೆ, ಮತ್ತು `From<SignalError> for io::Error` ಅನ್ನು ಅನ್ವಯಿಸಿದೆ.
