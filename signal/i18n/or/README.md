[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

hio ର କ୍ରସ୍-ପ୍ଲାଟଫର୍ମ ପ୍ରକ୍ରିୟା ସିଗ୍ନାଲ୍ ଲିସ୍ଟେନିଂ, ହଟ୍ ରିଲୋଡ୍ ଓ ଗ୍ରାସିଫୁଲ୍ ଷଟଡାଉନ୍ ଲାଇବ୍ରେରୀ।

ତଳତମରେ ବିଭିନ୍ନ ଅପରେଟିଂ ସିସ୍ଟମ୍ ଗୁଡ଼ିକ `hio_trait::SignalDriver` ମାଧ୍ୟମରେ ବାହାରକୁ ଏକ ଏକୀକୃତ ସିଗ୍ନାଲ୍ କନ୍ଟ୍ରାକ୍ଟ ପ୍ରଦାନ କରନ୍ତି। ଏହା ଉପରେ, `hio_signal` ପ୍ଲାଟଫର୍ମ ପାର୍ଥକ୍ୟକୁ ଯାଇପାରେ, ଦୀର୍ଘ-କାଳୀନ ବହୁ-ସିଗ୍ନାଲ୍ ପ୍ରବାହ, ଏକକ-ଥର ଅସିଂକ୍ରୋନସ୍ ଅପେକ୍ଷା, ଏକୀକୃତ ସର୍ଭିସ୍ କଣ୍ଟ୍ରୋଲ୍ ପ୍ରବାହ `Control`, କ୍ରସ୍-ଥ୍ରେଡ୍ ଲକ୍-ମୁକ୍ତ ରିଲୋଡ୍ ଓ ଷଟଡାଉନ୍ ଫ୍ଲାଗ୍, ଏବଂ ସିଂକ୍ରୋନସ୍ ଅର୍ମିଂ କ୍ରମେ କାଲ୍ବ୍ୟାକ୍ ଲିସ୍ଟେନିଂ ପ୍ରଦାନ କରେ।

ରିଲୋଡ୍ ଓ ଷଟଡାଉନ୍ କନ୍ଟ୍ରାକ୍ଟ ସ୍ତରରେ ଦୁଇଟି ପାରସ୍ପରିକ-ବୈକଳ୍ପିକ ସିଗ୍ନାଲ୍ ସେଟ୍: Unix `SIGHUP` ଦ୍ୱାରା ରିଲୋଡ୍, Windows କନସୋଲ୍ ବନ୍ଦ ଘଟଣା ଦ୍ୱାରା ଷଟଡାଉନ୍। ତେଣୁ ଡାଏମନିକ୍ ପ୍ରକ୍ରିୟା କନସୋଲ୍ ବନ୍ଦକୁ ହଟ୍ ରିଲୋଡ୍ ଭାବରେ ଭୁଲ ବ୍ୟାଖ୍ୟା ନକରିବ, ଏବଂ ହାଙ୍ଗଅପ୍ କୁ ଷଟଡାଉନ୍ ଭାବରେ ଭୁଲ ବ୍ୟାଖ୍ୟା ନକରିବ।

`watch_with`, `ShutdownFlag::watch` କିମ୍ବା `ReloadFlag::watch` କୁକଲ କରିବା ଦ୍ୱାରା ଅପରେଟିଂ ସିସ୍ଟମ୍ ସିଗ୍ନାଲ୍ ହ୍ୟାଣ୍ଡଲର୍ ପଞ୍ଜୀକରଣ ଫେରଣ ପୂର୍ବରୁ ସିଂକ୍ରୋନସ୍ ଭାବରେ ସମ୍ପୃକ୍ତ ହୁଏ। ଫେରଣ ପରେ ତୁରନ୍ତ ଉପସ୍ଥିତ ସିଗ୍ନାଲ୍ ମଧ୍ୟ ବ୍ୟାକେଣ୍ଡ୍ ଦ୍ୱାରା ହ୍ୟାଣ୍ଡଲ୍ କ୍ୟୁରେ ଯୁକ୍ତ ହୁଏ, ଅସିଂକ୍ରୋନସ୍ ଟାସ୍କ ପ୍ରଥମ ଚାଳନା ପୂର୍ବରୁ ଇନ୍ଡୋ ଖଣ୍ଡରେ ହରାଇବ ନାହିଁ।

## ଡିଜାଇନ୍ ମୁଖ୍ୟବିନ୍ଦୁ

- ଶୂନ୍ୟ ପ୍ଲାଟଫର୍ମ କଣ୍ଡିସନାଲ୍ କମ୍ପାଇଲେସନ୍: ପ୍ୟାକେଜ୍‌ରେ କୌଣସି `#[cfg]` ନାହିଁ, ଏକୀକୃତ ଭାବରେ `SignalDriver` ଓ `SignalSet` ପାଇଁ ଲେଖାଯାଇଛି।
- ସମ୍ଭିତ ଅପେକ୍ଷାରେ ସିଗ୍ନାଲ୍ ହରାଏ ନାହିଁ: `Signal` ତାହାର ଜୀବନକାଳରେ ସର୍ବଦା ସବସ୍କ୍ରାଇବ୍ କରାଯାଇଥିବା ସିଗ୍ନାଲ୍ଗୁଡ଼ିକୁ ଲକ୍ସନ୍ କରି ରଖେ, ଦୁଇଟି `recv` ମଧ୍ୟରେ ଉପସ୍ଥିତ ଘଟଣାଗୁଡ଼ିକ ପରବର୍ତ୍ତୀ ଅପେକ୍ଷାରେ ତୁରନ୍ତ ଫେରତ ହୁଏ।
- ଏକୀକୃତ କଣ୍ଟ୍ରୋଲ୍ ପ୍ରବାହ: `Control` ଦ୍ୱାରା ଏକ `recv` ରେ ରିଲୋଡ୍ ଓ ଷଟଡାଉନ୍ ସିଗ୍ନାଲ୍ ଉଭୟକୁ ଗ୍ରହଣ କରେ, ସିଗ୍ନାଲ୍ ପ୍ରକାର ଅନୁସାରେ `ControlEvent` ରେ ବ୍ୟାଖ୍ୟା କରେ; ଗୋଟିଏ ସିଗ୍ନାଲ୍ ଉଭୟ ସେଟ୍‌ରେ ଥିଲେ ତାହାକୁ ରିଲୋଡ୍ ଭାବରେ ବିଚାର କରେ।
- କ୍ରସ୍-ଥ୍ରେଡ୍ ଲକ୍-ମୁକ୍ତ ପୋଲିଂ: `ShutdownFlag` ଏକକ-ପାଇଟ୍ ଆଟମିକ୍ ଅବସ୍ଥାରେ ଷଟଡାଉନ୍ ଥିବା-ନଥିବା ଓ ନିର୍ଦ୍ଦିଷ୍ଟ `SignalKind` ସ୍ତୁତ କରି ରଖେ, `ReloadFlag` ଏକକ ଅଭିବୃଦ୍ଧ ଗୋଷ୍ଠୀ ମାଧ୍ୟମରେ କେତେକ ଥ୍ରେଡ୍ ପ୍ରତ୍ୟେକ ନିଜର ଯୁକ୍ତ ଡାମିନ୍ ଯାଞ୍ଚ କରି ରିଲୋଡ୍ ଟ୍ରାକ୍ କରେ।
- ସିଂକ୍ରୋନସ୍ ଅର୍ମିଂ ରେସ୍-ସର୍ବୋ ଠାବେଇ: ବ୍ୟାକେଣ୍ଡ୍ ଲିସ୍ଟେନିଂ ଟାସ୍କ ଡେରିଭେସନ୍ ପୂର୍ବରୁ ଖୋଲିଯାଏ; ଯଦି ବର୍ତ୍ତମାନ ଥ୍ରେଡ୍ `hio_exec` ଏକସିୟୁଟରରେ ଚାଲୁନାହିଁ, ତେବେ ହ୍ୟାଣ୍ଡଲ୍ ତୁରନ୍ତ ମୁକ୍ତ ହେବ ଓ `SignalError::NoRuntime` ଫେରତ ହେବ।

## ଫାଇଲ୍ ବିନ୍ୟାସ

| ଫାଇଲ୍                | ସଂଯୋଗ                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | ପ୍ୟାକେଜ୍-ସ୍ତରୀୟ ସାରଂଶୀକ୍ରଣ ଓ ପ୍ରଚାର ସିମ୍ବଲ୍ ଏକସ୍ପୋର୍ଟ।                                                            |
| `src/error.rs`      | `SignalError` ତ୍ରୁଟି ପରିବୃତ୍ତି ଓ `io::Error` ରୂପାନ୍ତର।                                         |
| `src/signal.rs`     | ଦୀର୍ଘ-କାଳୀନ ସିଗ୍ନାଲ୍ ପ୍ରବାହ `Signal`, ଏକକ-ଥର ଅସିଂକ୍ରୋନସ୍ ଅପେକ୍ଷା ଓ ଏକୀକୃତ କଣ୍ଟ୍ରୋଲ୍ ପ୍ରବାହ `Control`।                         |
| `src/flag.rs`       | ଷଟଡାଉନ୍ ଫ୍ଲାଗ୍ `ShutdownFlag`, ରିଲୋଡ୍ ଗୋଷ୍ଠୀ `ReloadFlag`, ଟାସ୍କ ଗାର୍ଡ `SignalWatch` ଓ କାଲ୍ବ୍ୟାକ୍ ଲିସ୍ଟେନିଂ। |
| `examples/watch.rs` | ସିମୁଲେଟେଡ୍ ବ୍ୟାକେଣ୍ଡ୍ ଉପରେ ଏକୀକୃତ କଣ୍ଟ୍ରୋଲ୍ ପ୍ରବାହ, ରିଲୋଡ୍ ଗୋଷ୍ଠୀ ପୋଲିଂ ଓ ଷଟଡାଉନ୍ ଫ୍ଲାଗ୍ ଚାଲାଣ।                          |

## ବ୍ୟବହାର ଓ ଇଣ୍ଟରଫେସ୍

```rust
//! ନିର୍ଦ୍ଧାରକ ସିମୁଲେଟେଡ୍ ବ୍ୟାକେଣ୍ଡ୍ ଉପରେ ଏକୀକୃତ ସର୍ଭିସ୍ କଣ୍ଟ୍ରୋଲ୍ ପ୍ରବାହ ଚାଳନା: ଗୋଟିଏ [`Control`] ହ୍ୟାଣ୍ଡଲ୍ ଦ୍ୱାରା ରିଲୋଡ୍ ଓ ଷଟଡାଉନ୍ ଘଟଣା ବଣ୍ଟନ,
//! [`ReloadFlag`] ଦ୍ୱାରା କ୍ରସ୍-ଥ୍ରେଡ୍ ରିଲୋଡ୍ ଗୋଷ୍ଠୀ ଟ୍ରାକ୍, [`ShutdownFlag`] ଦ୍ୱାରା ଷଟଡାଉନ୍ ସିଗ୍ନାଲ୍ ରେକର୍ଡ।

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

/// ପୋଲିଂ ଥ୍ରେଡ୍ ରିଲୋଡ୍ ସିଗ୍ନାଲ୍ ଅପେକ୍ଷାର ସର୍ବାଧିକ ଟାଇମ୍ଆଉଟ୍।
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // ଦୁଇଟି ଫ୍ଲାଗ୍ ଉଭୟେ ସେୟାର୍ଡ ଆଟମିକ୍ ଅବସ୍ଥା, ଓର୍କିଂ ଥ୍ରେଡ୍ ସ୍ୱାଧୀନ ଯୁକ୍ତ ଡାମିନ୍ ଦ୍ୱାରା ରିଲୋଡ୍ ଗୋଷ୍ଠୀ ଯାଞ୍ଚ କରେ, ଏକସିୟୁଟର ଲିସ୍ଟେନିଂ
  // ହ୍ୟାଣ୍ଡଲ୍ ରଖେ; ଥ୍ରେଡ୍ ଚାଳନା ପୂର୍ବରୁ ପ୍ରାରମ୍ବିକ ଗୋଷ୍ଠୀ ପଢ଼ିନିଅନ୍, ଥ୍ରେଡ୍ ମେଧୁର ଚାଲିଲେ ପ୍ରଥମ ରିଲୋଡ୍ ମିସ୍ ନ ହୋଇବ।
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

  // ଗୋଟିଏ କଣ୍ଟ୍ରୋଲ୍ ହ୍ୟାଣ୍ଡଲ୍ ଦ୍ୱୟ ପ୍ରକାର ସିଗ୍ନାଲ୍ ସମ୍ପୃକ୍ତ: ରିଲୋଡ୍ ପାଇଲେ ଚାଳନା ଆଗକୁ ବଢ଼ନ୍, ଷଟଡାଉନ୍ ପାଇଲେ ନିରାକରଣ।
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // ସିଗ୍ନାଲ୍ ପଞ୍ଜୀକରଣ ପ୍ରଥମ await ପୂର୍ବରୁ ସିଂକ୍ରୋନସ୍ ଭାବରେ ସମ୍ପୃକ୍ତ, ଫେରଣ ପରେ ତୁରନ୍ତ ଉପସ୍ଥିତ ସିଗ୍ନାଲ୍ ବ୍ୟାକେଣ୍ଡ୍ ଦ୍ୱାରା କ୍ୟୁରେ ଯୁକ୍ତ ହୋଇ ହରାଇବ ନାହିଁ।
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

  // ପ୍ରତ୍ୟେକ ସିଗ୍ନାଲ୍ ଅଲଗା ଅଲଗା ଇଞ୍ଜେକ୍ଟ କରି ଦୁଇଟି ଇଞ୍ଜେକ୍ଟିଂ ମଧ୍ୟରେ ଏକସିୟୁଟର ଚାଳିତ କରନ୍, ପ୍ରତ୍ୟେକ ଡିଲିଭେରୀ ଅଲଗା ଭାବରେ ପର୍ଯ୍ୟବେକ୍ଷିତ ହେବାର ନିଶ୍ଚିତତା।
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

ଡେମୋ ନିର୍ଦ୍ଧାରକ ସିମୁଲେଟେଡ୍ ବ୍ୟାକେଣ୍ଡ୍ ଉପରେ ଚାଳିତ, ଆଉଟପୁଟ୍ `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` ଭଳି। `polled` ହେଉଛି ପୋଲିଂ ଥ୍ରେଡ୍ ପର୍ଯ୍ୟବେକ୍ଷିତ ଗୋଷ୍ଠୀ, ଅଧିକ ଅପେକ୍ଷା କଲେ ଦ୍ୱିତୀୟ ରିଲୋଡ୍ ଦେଖାଯିବ, ତେଣୁ `Some(1)` କିମ୍ବା `Some(2)` ହୋଇପାରେ।

## ଇଣ୍ଟରଫେସ୍

### ଦୀର୍ଘ-କାଳୀନ ସିଗ୍ନାଲ୍ ପ୍ରବାହ

`Signal<D>` ରେ `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` ଓ `close` ଅଛି।

- `open` କଠୋର ଭାବରେ ସେଟ୍ ଶୂନ୍ୟ ନହେବା ଓ ସମସ୍ତ ସିଗ୍ନାଲ୍ ବର୍ତ୍ତମାନ ବ୍ୟାକେଣ୍ଡ୍ ଦ୍ୱାରା ସମ୍ପୂର୍ଣ୍ଣ ସମର୍ଥିତ ଯାଞ୍ଚ କରେ, ନହେଲେ ପ୍ରତ୍ୟେକ `SignalError::EmptySet` କିମ୍ବା `SignalError::Unsupported` ଫେରତ କରେ।
- `open_supported` ଆବେଦନ ସେଟ୍ ଓ ବ୍ୟାକେଣ୍ଡ୍ ସମର୍ଥନକୁ ଛେଦନିର୍ଣ୍ଣ କରେ, ଛେଦନିର୍ଣ୍ଣ ଶୂନ୍ୟ ହେଲେ `SignalError::Unsupported` ଫେରତ କରେ; `shutdown` ହେଉଛି `SignalSet::TERM`, `shutdown_all` ହେଉଛି `SignalSet::SHUTDOWN`, `reload` ହେଉଛି `SignalSet::RELOAD`।

### ଏକକ-ଥର ଅସିଂକ୍ରୋନସ୍ ଅପେକ୍ଷା

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` ଓ `reload` ଏକ `await` ସମୟରେ ହ୍ୟାଣ୍ଡଲ୍ ଅର୍ମ୍ କରେ ଓ ଫେରଣ କିମ୍ବା କ୍ୟାନ୍ସେଲ୍ ସମୟରେ ମୁକ୍ତ କରେ। `wait_any` ଆବେଦନ ସେଟ୍ କଠୋର ଭାବରେ ଯାଞ୍ଚ କରେ, ଅନ୍ୟ ସୁବିଧା ଫଙ୍କସନ୍ ବର୍ତ୍ତମାନ ପ୍ଲାଟଫର୍ମରେ ସମର୍ଥିତ ଉପ-ସେଟ୍‌ରେ ସ୍ୱତଃ ଛାଣିଦିଏ।

### ଏକୀକୃତ ସର୍ଭିସ୍ କଣ୍ଟ୍ରୋଲ୍ ପ୍ରବାହ

`Control<D>` ଗୋଟିଏ ରିଲୋଡ୍ ସେଟ୍ ଓ ଗୋଟିଏ ଷଟଡାଉନ୍ ସେଟ୍ ଏକମାତ୍ର ଲିସ୍ଟେନିଂ ହ୍ୟାଣ୍ଡଲ୍‌ରେ ମିଶାଏ।

- `open` ମୌଳିକ ସଂଯୋଗ ବ୍ୟବହାର କରେ: `SignalSet::SHUTDOWN` ଷଟଡାଉନ୍, `SignalSet::RELOAD` ରିଲୋଡ୍।
- `with_set` ସ୍ୱାଧୀନ ଦୁଇଟି ସେଟ୍ ଗ୍ରହଣ କରେ; ସଂଯୋଜନ ଶୂନ୍ୟ ହେଲେ `SignalError::EmptySet` ଫେରତ, ବ୍ୟାକେଣ୍ଡ୍ ଗୋଟିଏ ମଧ୍ୟ ସମର୍ଥନ ନକଲେ `SignalError::Unsupported` ଫେରତ।
- `set` ବାସ୍ତବରେ ଅର୍ମ୍ କରାଯାଇଥିବା ସିଗ୍ନାଲ୍ ସେଟ୍ ଫେରତ।
- `recv` ପରବର୍ତ୍ତୀ ଘଟଣା ଅପେକ୍ଷା କରେ, `ControlEvent::Reload` କିମ୍ବା `ControlEvent::Shutdown(SignalKind)` ଫେରତ। ସେଟ୍ ଛେଦନିର୍ଣ୍ଣ ଥିଲେ ସେହି ସିଗ୍ନାଲ୍ `Reload` ଭାବରେ ବିଚାର ହୁଏ, ତେଣୁ ସ୍ୱାଧୀନ ସେଟ୍ ଅସଂଗାମୀ ରହିବା ଉଚିତ, ନହେଲେ ଷଟଡାଉନ୍ ସିଗ୍ନାଲ୍ ରିଲୋଡ୍‌କୁ ଅବନୀତ ହେବ।
- ସମାନ ହ୍ୟାଣ୍ଡଲ୍‌ରେ ଏକକାଲରେ କେବଳ ଗୋଟିଏ `recv` ଚାଲିବା ଉଚିତ, ଡ୍ରାଇଭିଂ କନ୍ଟ୍ରାକ୍ଟ ପ୍ରତ୍ୟେକ ହ୍ୟାଣ୍ଡଲ୍‌ରେ ଗୋଟିଏ ଅବକେକ୍ଣର ରେଜିଷ୍ଟର କରେ।
- `close` ଲିସ୍ଟେନିଂ ହ୍ୟାଣ୍ଡଲ୍ ମୁକ୍ତ କରେ।

### କ୍ରସ୍-ଥ୍ରେଡ୍ ଷଟଡାଉନ୍ ଓ ରିଲୋଡ୍ ଫ୍ଲାଗ୍

`ShutdownFlag` ରେ `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, ଏବଂ ବର୍ତ୍ତମାନ ଏକସିୟୁଟର ସହ ବାଣ୍ଡ୍ ହେଉଥିବା `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` ଅଛି।

`ReloadFlag` ହେଉଛି ଏକକ ଅଭିବୃଦ୍ଧ ଗୋଷ୍ଠୀ ଗଣନାକାରୀ, `new`, `epoch`, `trigger`, `changed`, `watch` ଓ `watch_set` ପ୍ରଦାନ କରେ। `changed(&mut seen)` ଗୋଷ୍ଠୀ ଆଗକୁ ବଢ଼ିଲେ ଯୁକ୍ତ ଡାମିନ୍ ଅପଡେଟ୍ କରି `true` ଫେରତ କରେ; କେତେକ ଥ୍ରେଡ୍ ପ୍ରତ୍ୟେକ ନିଜର ଯୁକ୍ତ ଡାମିନ୍ ରଖି ଏକ ରିଲୋଡ୍ ଅଲଗା ଭାବରେ ପର୍ଯ୍ୟବେକ୍ଷଣ କରେ, ଦୁଇଟି ପୋଲିଂ ମଧ୍ୟରେ ଆସିଥିବା ବହୁ ରିଲୋଡ୍ ଗୋଟିଏ ପର୍ଯ୍ୟବେକ୍ଷଣରେ ମିଶିଯାଏ, କିନ୍ତୁ ଗୋଷ୍ଠୀ ମାନ ହରାଇବ ନାହିଁ।

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` ଓ `watch_control_with` `SignalWatch` ଫେରତ କରେ। `watch_control_with` `ControlEvent` କ୍ରମେ କାଲ୍ବ୍ୟାକ୍, ଏହା ସିଂକ୍ରୋନସ୍ ଭାବରେ `Control` ଖୋଲି ପ୍ରତ୍ୟେକ ଘଟଣା ଆଗକୁ ପଠାଇବା ସମାନ। `SignalWatch` ବିନଷ୍ଟି ସମୟରେ ଟାସ୍କ ଅଲଗା ହୁଏ ଓ ଲିସ୍ଟେନିଂ ପ୍ରଭାବୀ ରହେ, `cancel`, `abort` କିମ୍ବା `is_finished` ଡକ୍ କରି ସକ୍ରିୟ ଭାବରେ ଅର୍ମିଂ ହଟାଇବା ଓ ଅବସ୍ଥା ପଚରାଯାଇପାରେ।

### ତ୍ରୁଟି

`SignalError` ଚାରି ପ୍ରକାର ଅବସ୍ଥା ଭେଦ କରେ: `Io` ତଳତମ ସିସ୍ଟମ୍ ତ୍ରୁଟି ସ୍ପଷ୍ଟ ଭାବରେ ଆଗକୁ ପଠାଏ, `EmptySet` ଶୂନ୍ୟ ସିଗ୍ନାଲ୍ ସେଟ୍, `Unsupported` ବ୍ୟାକେଣ୍ଡ୍ ଆବେଦନ ସିଗ୍ନାଲ୍ ସମର୍ଥନ ନକରେ, `NoRuntime` ବର୍ତ୍ତମାନ ଥ୍ରେଡ୍ `hio_exec` ଏକସିୟୁଟର ସାମ୍ଭବନୀୟତାରେ ନାହିଁ, ଏବଂ `From<SignalError> for io::Error` ପ୍ରତିପାଦନ କରେ।
