[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio ର ଟେକ-କୋର୍ ସ୍କେଡ୍ୟୁଲିଂ କର୍ଣ୍ଣେଲ୍। ଏକ ଓସ୍-ସିଷ୍ଟମ୍ ଥ୍ରେଡ୍ ଏକ ଏକ୍ସେକ୍ୟୁଟର କୋର୍‌କୁ ପ୍ରତିଦ୍ୱନ୍ଦ୍ୱିତା-ମୁକ୍ତ ଭାବେ ଅଧୀନ କରେ; ଟାସ୍କ, ରେଡି କ୍ୟୁ, ଟାଇମ୍ୱିଲ୍ ଏବଂ ବ୍ଲୋକିଂ ପୁଲ୍ ସମସ୍ତେ ସେହି ଥ୍ରେଡ୍‌ର ଅନ୍ତର୍ଗତ। ସ୍କେଡ୍ୟୁଲିଂ ହଟ୍ ପାଥ୍‌ରେ କୌଣସି ଲକ୍ ନାହିଁ, ଆଟମ୍‌ହିକ୍ ଆନୁଦେଶିକା ମଧ୍ୟ ନିର୍ଗତ ହୁଏ ନାହିଁ।

ଏହା ଉପରିତର ସ୍ତରକୁ ତିନି କାର୍ଯ୍ୟ ଦିଏ: ଟାସ୍କ ସୃଷ୍ଟି ଓ ଘୋଷଣା କରିବା, ଡେଡଲାଇନ୍ ଅନୁସାରେ ଟାସ୍କ ଘୋଷଣା କରିବା, ଏବଂ ବ୍ଲୋକିଂ କଲ୍‌କୁ କୋର୍-ବ୍ୟାହତ ଥ୍ରେଡ୍‌କୁ ସପର୍ଡ କରିବା। ସମାପ୍ତି ଇଭେଣ୍ଟ କଲିଂ-ସାଇଡ୍ ଡ୍ରାଇଭର ଦ୍ୱାରା ପ୍ରଦାନ ହୁଏ, ତେଣୁ ଏହି ଗୋଟିଏ କର୍ଣ୍ଣେଲ୍ ଉପରଯାଉଥିବା ପ୍ଲାଟଫର୍ମ ଡ୍ରାଇଭର ଉପରେ ମଧ୍ୟ ଚାଲେ, ଏବଂ ଶୁଦ୍ଧ-ମେମୋରି ନିର୍ଦ୍ଧାରାତ୍ମକ ଟେଷ୍ଟ ବାକେଣ୍ଡ ଉପରେ ମଧ୍ୟ।

## ମୁଖ୍ୟ ବୈଶିଷ୍ଟ୍ୟ

- ବିସମ୍ୱାଦିତ ରେଫରେନ୍ସ କାଉଣ୍ଟିଂ: ୫୬ ବାଇଟ୍ ଟାସ୍କ-ହେଡ୍ ମଲ୍ଲିକୀ ଥ୍ରେଡ୍‌ରେ ସାଧାରଣ କାଉଣ୍ଟ ବ୍ୟବହାର କରେ, କେବଳ କ୍ରସ୍-କୋର୍ କ୍ଲୋନ୍-କିତ୍ ଘୋଷଣାକାରୀ ହିଁ ଦୂରବର୍ତ୍ତୀ କାଉଣ୍ଟରେ ଚାଲେ; ସ୍ଥାନୀୟ ଘୋଷଣା, କ୍ଲୋନ୍ ଓ ମୁକ୍ତି ସମସ୍ତେ ସାଧାରଣ ପଢ଼ିବା-ଲେଖିବା।
- ଟାସ୍କ ରେଫରେନ୍ସ ଆବଦ୍ଧ ନ କରେ: କୋର୍-କଣ୍ଟେକ୍ସ୍ଟରୁ ପାଇତ୍ ଟାସ୍କ କେବଳ ନିଜର ସମ୍ପୃକ୍ତି ଥ୍ରେଡ୍ ଓ କଣ୍ଟେକ୍ସ୍ଟ-ନମ୍ବର ରେକର୍ଡ କରେ, ସୃଷ୍ଟି ଓ ମୁକ୍ତି ପ୍ରତ୍ୟେକରେ ଗୋଟିଏ ରେଫରେନ୍ସ-କାଉଣ୍ଟ କମିଯାଏ; ଇନ‌ବକ୍ସ କେବଳ ଟିକେଟ୍ ପ୍ରତିଲୋମ ଆସିଲେ ନମ୍ବର ଅନୁସାରେ ଖୋଜିବାର ପାଇଁ ଆବଶ୍ୟକ।
- ଶୂନ-ଆଲୋକେସନ ରେଡି କ୍ୟୁ: ୨ KB ନିର୍ଦ୍ଧାରିତ ରିଙ୍ଗ L1 କ୍ୟାଶ୍‌ରେ ଲଗାତାର ରହେ, ସହରେ ଗୋଟିଏ ଅଭିଯତ ଘୋଷଣା-ସ୍ଲଟ୍ ଏବଂ ଗୋଟିଏ ଟାସ୍କ-ହେଡ୍ ଫିଲ୍ଡ ପୁନର୍ବ୍ୟବହାର କରୁଥିବା ଇନ୍‌ଭେସିଭ ଅଫରଫଲୌ ଲିଂକେଡ୍ ଲିଷ୍ଟ; ଶୀଘ୍ର-ଅବସ୍ଥାର ପରେ କ୍ୟୁ ନିର୍ଦ୍ଧାରିତ ଅବକାଶକୁ ଫେରିଯାଏ।
- ସ୍ଥିର-ସମୟ ଟାଇମିଂ: ଚାର୍ଟିୟର ୬୪-ସ୍ଲଟ୍ ବିଟମ୍ୟାପ୍ ଟାଇମ୍ୱିଲ୍ ମୋଟ ୪ KB ଗ୍ରହଣ କରେ, ପରବର୍ତ୍ତୀ ଡେଡଲାଇନ୍ ବିଟମ୍ୟାପ୍ ରଟେସନ୍ ଓ ଟେଲ୍-ଜିରୋ କାଉଣ୍ଟରେ ଗୋଟିଏରେ ନିର୍ଣ୍ଣୟ ହୁଏ, ଖାଲି ସ୍ଲଟ୍ ସମସ୍ତେ ପରିହୀତ।
- ଆଇଡଲ୍ ମେମୋରି ପୁନରୁଦ୍ଧାର: ୧ Hz ପୁନରୁଦ୍ଧାର ହୁକ୍ ଲୁପ୍ ସହାୟତାରେ ଅଗ୍ରସୀଂ ଚାଲେ, ସ୍ଲଟ୍-ଟେବଲ୍, ବଫର-ପୁଲ୍ କିମ୍ବା ଡ୍ରାଇଭର ଏହି ପରି ଖାଲି ଭୌତିକ ମେମୋରିକୁ ଫେରାଇବାର ସୁଯୋଗ ପାଏ, ବିଶେଷ ଟାଇମର୍-ଟାସ୍କ ଆବଶ୍ୟକ ନୁହେଁ।
- ଲେଜି-ଷ୍ଟାର୍ଟଅପ୍ ବ୍ଲୋକିଂ ପୁଲ୍: ପ୍ରଥମ ବ୍ଲୋକିଂ-ଟାସ୍କ ହିଁ କାର୍ଯ୍ୟକ୍ଷମ ଥ୍ରେଡ୍ ସୃଷ୍ଟି କରେ, ଆଇଡଲ୍ ଟାଇମ୍‌ଆଉଟ୍ ପରେ ଥ୍ରେଡ୍ ନିଜେ ଶେଷ ହୁଏ, ବ୍ଲୋକିଂ-ସାମର୍ଥ୍ୟ ବ୍ୟବହାର ନ କରୁଥିବା କୋର୍‌ରେ କୌଣସି ଥ୍ରେଡ୍ ଅବଶିଷ୍ଟ ନ ରହେ।
- କ୍ରମାନୁସାରେ ବନ୍ଦ: ଏକ୍ସିକ୍ୟୁଟର ପ୍ରଥମେ ମୂଳ ଘୋଷଣା ବନ୍ଦ କରେ, ତଦ୍ପରେ ସକ୍ରିୟ ଟାସ୍କ ରଦ୍ଦ, ଟାଇମ୍ୱିଲ୍ ଖାଲି, କାର୍ଯ୍ୟକ୍ଷମ ଥ୍ରେଡ୍ ମିଳାନ୍ତି, ସର୍ବଶେଷରେ ଡ୍ରାଇଭର ମୁକ୍ତ କରେ; ବିଳମ୍ବିତ ଘୋଷଣା କେବଳ ବନ୍ଦ-ସଙ୍କେତ୍ ସହ ପ୍ରତିକ୍ରିୟା କରେ।

## ଫାଇଲ୍ ଗଠନ

| ଫାଇଲ୍                   | ସାମାଗ୍ରୀ                                                                          |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | ପ୍ୟାକ୍-ସ୍ତର ସାରଣୀ ଓ ପ୍ରସୀଦ ଇନ୍ଟରଫେସ୍ ରପ୍ତାନି।                                     |
| `src/task.rs`           | ଟାସ୍କ-ହେଡ୍, ବିସମ୍ୱାଦିତ ରେଫରେନ୍ସ କାଉଣ୍ଟିଂ, ଅବସ୍ଥା-ମେକ୍ସିନ୍ ଓ ମୂଳ ଟାସ୍କ-ହ୍ୟାଣ୍ଡଲ୍।  |
| `src/waker.rs`          | ଦ୍ୱି-ପଥ ଘୋଷଣା-ଟେବଲ୍, ଅଧିକୃତ ଘୋଷଣାକାରୀ ଓ କ୍ରସ୍-କୋର୍ ଟିକେଟ୍-ଇନ‌ବକ୍ସ।                |
| `src/queue.rs`          | ରେଡି-ରିଙ୍ଗ, ଅଫରଫଲୌ ଲିଷ୍ଟ, ସହକର୍ମୀ ବଜେଟ୍ ଓ କୋର୍-କଣ୍ଟେକ୍ସ୍ଟ।                        |
| `src/timer.rs`          | ଟାଇମ୍ୱିଲ୍, ସ୍ଲିପ୍ ଓ ଟାଇମ୍‌ଆଉଟ୍ ପ୍ରମିତିଭ୍, ପର୍ଯ୍ୟାୟକାଳୀନ ଟାଇମିଂ ଓ ପୁନରୁଦ୍ଧାର ହୁକ୍। |
| `src/blocking.rs`       | ଆବଶ୍ୟକତା ଅନୁସାରେ ସୃଷ୍ଟି, ଆଇଡଲ୍ରେ ଶେଷ ହେଉଥିବା ବ୍ଲୋକିଂ ଥ୍ରେଡ୍-ପୁଲ୍।                 |
| `src/exec.rs`           | ଏକ୍ସିକ୍ୟୁଟର-ଲୁପ୍, ସିଷ୍ଟମ୍ ଘଣ୍ଟା ଓ ବନ୍ଦ-କ୍ରମ।                                      |
| `src/join.rs`           | ଟାସ୍କ-ଜଏନ୍ ହ୍ୟାଣ୍ଡଲ୍ ଓ ଫଳାଫଳ-ପ୍ରସାରଣ।                                             |
| `src/error.rs`          | ଟାସ୍କ ବିଫଳତାର କାରଣ।                                                               |
| `examples/exec_loop.rs` | ସମ୍ପୂର୍ଣ୍ଣ ଦର୍ଶାବୀ: ଟାସ୍କ-ପୂର୍ବକ୍ରମ, ଯିଲ୍ଡ, ଟାଇମିଂ, ବ୍ଲୋକିଂ ଓ ବନ୍ଦ-ସମୟ ସଫାସ୍ଫେତା। |

## ବ୍ୟବହାର ଓ ଇନ୍ଟରଫେସ୍

```rust
//! Drives one `Executor` on the deterministic mock backend: spawns tasks,
//! yields cooperatively, waits on a sleep, an interval and a timeout, offloads
//! a blocking closure, arms the 1 Hz reclaim hook and shows that a background
//! task is cancelled when the executor drops.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Counts the reclaim ticks it receives.
struct TickHook {
  /// Number of offered ticks.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Sets a flag when the future holding it is dropped.
struct DropProbe {
  /// Flag shared with the main thread.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Values collected by the demonstration.
struct Summary {
  /// Output of a spawned task, read through `JoinResultExt`.
  joined: u32,
  /// Output of a task spawned through the free entry point.
  nested: u32,
  /// Output of the offloaded blocking closure.
  offloaded: u32,
  /// Reclaim ticks received while the root future slept.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // A spawned task yields three times before it produces a value.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // The free entry point targets the context entered on this thread.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // A blocking closure runs off core and reports back through the loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // One tick per period, served by the same 4 KB wheel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // The inner sleep outlives the deadline, so the race expires first.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // A cancelled task reports the cancellation instead of a value.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // The 1 Hz hook fires once the simulated clock passes one interval.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // A background task stays parked here; dropping the executor cancels it.
    // The probe is captured by the future, so an unpolled task still drops it.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

ସମ୍ପୂର୍ଣ୍ଣ ଦର୍ଶାବୀ `examples/exec_loop.rs` ଦେଖନ୍ତୁ, ନିର୍ଦ୍ଧାରାତ୍ମକ ଟେଷ୍ଟ ବାକେଣ୍ଡ ଉପରେ ଚାଲେ।

## ଇନ୍ଟରଫେସ୍

### ଏକ୍ସିକ୍ୟୁଟର

`Executor<D, C = SystemClock>` ଏକ କୋର୍-କଣ୍ଟେକ୍ସ୍ଟ ଓ ଏକ ଡ୍ରାଇଭରକୁ ଗଢ଼ାଇଦିଏ।

- `new`、`with_driver_clock`、`with_clock`: ସେକେକେ ସିଷ୍ଟମ୍ ଘଣ୍ଟା, ଡ୍ରାଇଭର ନିଜର ଘଣ୍ଟା କିମ୍ବା କୌଣସି ଘଣ୍ଟାରେ ନିର୍ମାଣ।
- `driver`、`ctx`、`local_wake`、`enter`: ଡ୍ରାଇଭର, କୋର୍-କଣ୍ଟେକ୍ସ୍ଟ, ଲୁପ୍-ଘୋଷଣା-ହ୍ୟାଣ୍ଡଲ୍ ପ୍ରାପ୍ତ କରନ୍ତୁ, କିମ୍ବା କଣ୍ଟେକ୍ସ୍ଟକୁ ପ୍ରବେଶ କରନ୍ତୁ।
- `spawn`、`spawn_blocking`、`set_blocking_cfg`: ଟାସ୍କ-ପୂର୍ବକ୍ରମ, ବ୍ଲୋକିଂ-କଲୋଜୁର ସପ୍ତିକରଣ, ପୁଲ୍-ସୃଷ୍ଟି ପୂର୍ବେ ସେ ରକାମ ନିର୍ଦ୍ଧାରଣ।
- `register_reclaim`、`unregister_reclaim`: ୧ Hz ପୁନରୁଦ୍ଧାର ହୁକ୍ ଯୋଡ଼ିବା-ହଟାଇବା।
- `block_on`: ମୂଳ future କୁ ଚାଳିତ କରେ। ପ୍ରତି ଚକ୍ରରେ ପ୍ରଥମେ କ୍ରସ୍-କୋର ଟିକେଟ୍ ଖାଲି କରାଯାଏ, ଟାଇମ୍-ୱିଲ୍ ଓ ରିକ୍ଲେମ୍ ବେତ୍ ଆଗକୁ ବଢ଼ାଯାଏ, ଏକ ଚକ୍ରର ସହକାରିୟ ବ୍ୟୁଡ୍ଜେଟ୍ ସମ୍ପାଦନ କରାଯାଏ; ସିଙ୍ଗଲ୍-କୋର୍ ଦ୍ରୁତ ପଥରେ ଲୋକାଲ୍ କ୍ୟୁ, ଅସମାପ୍ତ ଟିକେଟ୍, କିମ୍ବା ମୂଳ ଉଏକ୍‌ଆକ୍‌ରେ କାମ ଅଛି ବୋଲି ଧରାଯାଉଥିବାବେଳେ ସିଧାସଳଖ ପରବର୍ତ୍ତୀ ଚକ୍ରକୁ ଯାଆଯାଏ, ତିନିଟି ସମସ୍ତେ ଖାଲି ହେଲେ ମାତ୍ର ଅପେକ୍ଷା କରାଯାଏ। କୌଣସି ଟାଇମର ନଥାଇ ଡ୍ରାଇଭରର `has_dirty_reclaim()` ମିଥ୍ୟା ଥିଲେ `None` ପ୍ରବେଶ କରାଇ ଅସୀମ ଅବରୋଧ, ନଚେହେ ନିକଟତମ ଡେଡଲାଇନ୍ ଅନୁଯାୟୀ ସୀମିତ ଅପେକ୍ଷା। ଲୋକାଲ୍ ଖାଲି କ୍ୟୁ ପରୀକ୍ଷା କେବଳ ଦୈର୍ଘ୍ୟ ଗଣନା ପଢ଼େ, ରିଡି ରିଙ୍ଗ ସ୍କାନ କରାଯାଏ ନାହିଁ। ନିଜ ଚାଳିତ future ଭିତରେ ପୁନଃ-ପ୍ରବେଶ କଲେ ସିଧାସଳଖ ତ୍ରୁଟି ଦେଖାଯିବ।
- `Clock` ଓ `LocalSpawn` କାର୍ଯ୍ୟକରଣ; ବିଲେକ୍ସନସ୍ କ୍ରମାନୁସାରେ ସଙ୍କେତ୍ ବନ୍ଦ, ଟାସ୍କ ରଦ୍ଦ, କାର୍ଯ୍ୟକ୍ଷମ ଥ୍ରେଡ୍ ମିଳାନ୍ତି ଓ ଡ୍ରାଇଭର ମୁକ୍ତ କରେ।

`SystemClock` ର ଉପମୁଖ୍ୟ `Instant`, ପଢ଼ିବା ମୂଲ୍ୟ ସମରୂପ ନାନୋସେକେଣ୍ଡ, ସିଷ୍ଟମ୍-ସସ୍ପେଣ୍ଡ୍ ସମୟ ବହିଷ୍କୃତ।

### କୋର୍-କଣ୍ଟେକ୍ସ୍ଟ ଓ ଟାସ୍କ

`CoreContext` ରେଡି-କ୍ୟୁ, ସକ୍ରିୟ-ଟାସ୍କ-ଟେବଲ୍, ଟାଇମ୍ୱିଲ୍, କ୍ରସ୍-କୋର୍ ଟିକେଟ୍-ଇନ‌ବକ୍ସ ଓ ବ୍ଲୋକିଂ-ପୁଲ୍ ଧାରଣ କରେ।

- `new`、`with_now_ns`: ଶୂନ କିମ୍ବା ଦିଆଯାଇଥିବା ପଢ଼ିବା-ମୂଲ୍ୟରୁ ସୃଷ୍ଟି।
- `enter`: କଣ୍ଟେକ୍ସ୍ଟକୁ ପ୍ରବେଶ କରେ ଯାଏସୁକି ଗାର୍ଡ ବିଲେକ୍ସନ ହେବ; `spawn` ଟାସ୍କ-ପୂର୍ବକ୍ରମ କରେ।
- `drive_budget`、`drive_until_idle`、`drain_remote`: ଗୋଟିଏ ସହକର୍ମୀ-ବଜେଟ୍ ଚକ୍ର ଚାଳନା, ଆଇଡଲ୍ ପର୍ଯ୍ୟନ୍ତ ଚାଳନା, କିମ୍ବା କେବଳ ଦୂରବର୍ତ୍ତୀ ଟିକେଟ୍ ପ୍ରକରିୟଣ।
- `advance_time`、`now_ns`、`next_deadline_ns`、`next_wakeup_ns`、`set_clock_anchor`: ସମୟ-ରେଖା ଅଗ୍ରସୀଂ ଓ ପ୍ରଶ୍ନ।
- `register_reclaim`、`unregister_reclaim`、`set_remote_wake`、`set_blocking_cfg`、`spawn_blocking`、`blocking_worker_cnt`、`has_blocking_pool`、`has_active`、`ready`、`wake_sink`、`shutdown_active`।

`ReadyQueue` ଶୂନ-ଆଲୋକେସନ ରେଡି-କ୍ୟୁ, ଯାହା `push_fifo`、`push_lifo`、`pop_fifo`、`pop`、`clear` ଓ ଦୈର୍ଘ୍ୟ-ପ୍ରଶ୍ନ ପ୍ରଦାନ କରେ; `drive_budget` `DriveStat { polled, has_more }` ପ୍ରତିଲବ୍ଧ କରେ। ନିର୍ଦ୍ଧାରିତ ଆକୃତି କନସ୍ଟାଣ୍ଟ `L1_RING_CAP`、`LIFO_STREAK_MAX` ଓ `COOP_BUDGET` ଦ୍ୱାରା ବର୍ଣ୍ଣିତ।

`spawn_local` ଓ `try_spawn_local` ବର୍ତ୍ତମାନ ପ୍ରବେଶିତ କଣ୍ଟେକ୍ସ୍ଟକୁ ଟାସ୍କ-ପୂର୍ବକ୍ରମ କରେ, `yield_now` ଗୋଟିଏ ଯିଲ୍ଡ ଦେଇ ପୁନଃ-ସ୍ଥାପନକୁ FIFO ପାର୍ଶ୍ୱକୁ ସପର୍ଡ କରେ। `RawTask` ଓ `LocalWakeHandle` ଟାସ୍କ-ସ୍ତର ସ୍କେଡ୍ୟୁଲିଂ, ରଦ୍ଦ, ଘୋଷଣା ଓ ଜଏନ୍ ପ୍ରଦାନ କରେ; `TaskSched` ଟାସ୍କ-ଧରିତ ସ୍କେଡ୍ୟୁଲର୍ ସଂକ୍ଷେପ, `TaskHdr` ନିର୍ଦ୍ଧାରିତ ୫୬ ବାଇଟ୍ ଟାସ୍କ-ହେଡ୍, `current_owner_id` ବର୍ତ୍ତମାନ ଥ୍ରେଡ୍‌ର ମଲ୍ଲିକୀ-ନମ୍ବର ପ୍ରତିଲବ୍ଧ କରେ।

`JoinHandle<T>` `Future<Output = io::Result<T>>` କାର୍ଯ୍ୟକରଣ, `is_finished`、`cancel`、`detach` ଓ `abort` ପ୍ରଦାନ କରେ। `JoinResultExt` ଫଳାଫଳ ଉପରେ `exec_error`、`is_cancelled`、`is_panicked` ଓ `unwrap_or_cancel` ପ୍ରଦାନ କରେ, ଯେପରି ରଦ୍ଦ ଓ ପାଣିକ୍ ପୃଥକ ଭାବେ ପରିଚାଳନା ହୋଇପାରିବ।

### ଟାଇମିଂ

`TimerWheel` ଚାର୍ଟିୟର-ସ୍ତର ବିଟମ୍ୟାପ୍ ଟାଇମ୍ୱିଲ୍, `new`、`arm`、`disarm`、`advance_into`、`clear`、`next_expiration`、`next_deadline_ns` ପରିବେଶନ, ନିବାରଣ, ଅଗ୍ରସୀଂ ଓ ପ୍ରଶ୍ନକୁ ଆବରଣ କରେ; `TOTAL_SLOT`、`WHEEL_SPAN` ଓ `NS_PER_TICK` ଏହାର ନିର୍ଦ୍ଧାରିତ ମାପକାଠି ବର୍ଣ୍ଣନା କରେ।

`sleep` ଓ `sleep_until` ଅଭିନନ୍ତର `TimerNode` ଧାରଣ `Sleep` ପ୍ରତିଲବ୍ଧ କରେ, କୌଣସି ମେମୋରି ଆଲୋକେସନ୍ ନାହିଁ; `timeout` ଓ `timeout_at` `Timeout<F>` ପ୍ରତିଲବ୍ଧ କରେ, ଟାଇମ୍‌ଆଉଟ୍ରେ `Elapsed` ଅଭିବିକ୍ଷେପ; `interval` `Interval` ପ୍ରତିଲବ୍ଧ କରେ, `tick` ପର୍ଯ୍ୟାୟ ଅନୁସାରେ ଅଗ୍ରସୀଂ ଓ ସଊକ୍ଷ୍ମିତ ଟିକ୍-ଗୁଡ଼ିକୁ ପରିହୀତ କରେ। `Deadline` `Instant` କିମ୍ବା ନାନୋସେକେଣ୍ଡ-ପଢ଼ିବା-ମୂଲ୍ୟ ଗ୍ରହଣ କରେ।

`register_reclaim`、`try_register_reclaim` ଓ `unregister_reclaim` କଣ୍ଟେକ୍ସ୍ଟ-ପ୍ରବେଶିତ ୧ Hz ପୁନରୁଦ୍ଧାର-ହୁକ୍ ପରିଚାଳନା କରେ, ପର୍ଯ୍ୟାୟ `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` ଗୋଟିଏ ଅଗ୍ରସୀଂରେ ଟ୍ରିଗର୍-ହିତ ନୋଡ୍-ସଂଖ୍ୟା ଓ ଚାଳିତ-ହିତ ହୁକ୍-ସଂଖ୍ୟା ରିପୋର୍ଟ କରେ।

### ବ୍ଲୋକିଂ ପୁଲ୍

`BlockingPool` ପ୍ରଥମ `spawn` ରେ ପ୍ରଥମ କାର୍ଯ୍ୟକ୍ଷମ-ଥ୍ରେଡ୍ ସୃଷ୍ଟି କରେ, `idle_timeout` ଅତିକ୍ରମ କରିଥିବା ଥ୍ରେଡ୍ ନିଜେ ଶେଷ ହୁଏ।

- `new`、`with_wake`: ଲୁପ୍-ଘୋଷଣା-ସ୍ରୋତ ବିହୀନ କିମ୍ବା ସହ ଗଠନ।
- `spawn`: କଲୋଜୁର ସପ୍ତିକରଣ ଓ `BlockingHandle<R>` ପ୍ରତିଲବ୍ଧ।
- `worker_cnt`、`idle_cnt`、`pending_cnt`、`shutdown`: ଗଣନା ଦେଖନ୍ତୁ କିମ୍ବା ପୁଲ୍ ବନ୍ଦ କରନ୍ତୁ।
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: ନିର୍ଦ୍ଦିଷ୍ଟ ଉପରସୀମା `DEFAULT_MAX_THREAD`, ନିର୍ଦ୍ଦିଷ୍ଟ ଆଇଡଲ୍ `DEFAULT_IDLE_TIMEOUT`।
- `BlockingHandle` `Future<Output = io::Result<R>>` କାର୍ଯ୍ୟକରଣ, `is_finished`、`cancel` ଓ `abort` ପ୍ରଦାନ କରେ, ହ୍ୟାଣ୍ଡଲ୍ ପଚାନ୍ତାଇଲେ ଟାସ୍କ ରଦ୍ଦ ହୁଏ।
- `spawn_blocking` ଓ `try_spawn_blocking`: ବର୍ତ୍ତମାନ ପ୍ରବେଶିତ କଣ୍ଟେକ୍ସ୍ଟକୁ କଲୋଜୁର ସପ୍ତିକରଣ।

### କ୍ରସ୍-କୋର୍ ଘୋଷଣା ଓ ତ୍ରୁଟି

`WakeDrainQueue` ମଲ୍ଲିକୀ-ଥ୍ରେଡ୍ ପାର୍ଶ୍ୱର ଟିକେଟ୍-ଇନ‌ବକ୍ସ, `set_remote_wake` ଲୁପ୍-ଘୋଷଣା-ସ୍ରୋତ ପ୍ରତିଷ୍ଠା କରେ; `WakeReturn` ଦୂରବର୍ତ୍ତୀ ଥ୍ରେଡ୍‌କୁ ଦିଆଯାଉଥିବା ପ୍ରୋଡ୍ୟୁସର-ହ୍ୟାଣ୍ଡଲ୍; `WakerRef` ଅଧିକୃତ ଓ କାଉଣ୍ଟ-ବୃଦ୍ଧି ନ କରୁଥିବା ଘୋଷଣାକାରୀ।

ପ୍ରତ୍ୟେକ କୋର୍-କଣ୍ଟେକ୍ସ୍ଟର ଇନ‌ବକ୍ସ ମଲ୍ଲିକୀ-ଥ୍ରେଡ୍ ଓ କଣ୍ଟେକ୍ସ୍ଟ-ନମ୍ବର ଦ୍ୱାରା ଶ୍ରେଣୀଭିତ୍ତ ରିଜିଷ୍ଟ୍ରିରେ ପଞ୍ଜିତ, ଟାସ୍କ ଟିକେଟ୍-ପ୍ରତିଲୋମ ସମୟରେ ନମ୍ବର ଅନୁସାରେ ପ୍ରୋଡ୍ୟୁସର-ହ୍ୟାଣ୍ଡଲ୍ ପ୍ରାପ୍ତ କରେ। ଇନ‌ବକ୍ସ ବନ୍ଦ ସମୟରେ ମୁକ୍ତ, ବିଳମ୍ବିତ ଟିକେଟ୍ ପ୍ରେରକ ନିଜ ସ୍ଥାନରେ ମୁକ୍ତ କରେ।

`ExecError` ଟାସ୍କ-ରଦ୍ଦ, ଟାସ୍କ-ପାଣିକ୍, ଏକ୍ସିକ୍ୟୁଟର ଅଭାବ ଓ ଏକ୍ସିକ୍ୟୁଟର-ବନ୍ଦକୁ ପୃଥକ କରେ, ଏବଂ `std::io::Error` ରେ ରୂପାନ୍ତର ସମ୍ଭବ।
