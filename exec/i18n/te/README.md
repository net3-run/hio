[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio యొక్క సింగిల్-కోర్ షెడ్యూలింగ్ కర్నెల్. ఒక OS త్రెడ్ ఒక ఎక్సేషన్ కోర్‌ను ప్రత్యేకంగా అధిగమిస్తుంది; టాస్కులు, రెడీ క్యూలు, టైమర్ వీల్‌లు, బ్లాకింగ్ పూల్‌లు అన్నీ ఆ త్రెడ్‌కు చెందినవి. షెడ్యూలింగ్ హాట్-పాస్‌లో లాక్‌లు లేవు, యాటమిక్ ఇన్స్ట్రక్షన్‌లు కూడా ఇవ్వబడవు.

ఇది పై పొటముకు మూడు విషయాలను అందిస్తుంది: టాస్క్‌ను సృష్టించి గేల్ చేయడం, డెడ్‌లైన్ ప్రకారం టాస్క్‌ను గేల్ చేయడం, బ్లాకింగ్ కాల్‌లను కోర్-బయటి త్రెడ్‌లకు అప్పగించడం. పూర్తి కాలంశాలు కాల్‌ చేయే వ్యక్తి యొక్క డ్రైవర్ ద్వారా అందించబడతాయి, కాబట్టి అదే కర్నెల్ వాస్తవ ప్లాట్ఫారమ్ డ్రైవర్ల మీదనైనా, ప్యూర్-మెమరీ డిసిస్టివిస్టిక్ టెస్ట్ బ్యాక్‌ఎండ్ మీదనైనా పనిచేయగలదు.

## ప్రధాన లక్షణాలు

- వైపాస్‌డ్ రెఫరెన్స్ కౌంటింగ్: 56-బైట్ టాస్క్ హెడర్ ఆనర్ త్రెడ్‌పై సాధారణ కౌంటింగ్ వాడుతుంది; క్రాస్-కోర్ క్లోన్‌ చేసిన వేకర్లు మాత్రమే రిమోట్ కౌంటింగ్‌ను అనుసరిస్తాయి. లోకల్ వేక్, క్లోన్, రిలీస్ — అన్నీ సాధారణ రీడ్/రైట్.
- టాస్క్‌లు రెఫరెన్స్ పడకండి: కోర్ కాంటెక్స్ట్ ద్వారా ఉత్పన్నమయ్యే టాస్క్‌లు తాము ఎటువంటి త్రెడ్, కాంటెక్స్ట్ నంబర్ కు చెందుతున్నాయన్నది మాత్రమే నమోదు చేస్తాయి; సృష్టించడం, రిలీస్ చేయడం — ప్రతి ఒక్కదానికి ఒక రెఫరెన్స్ కౌంట్ తక్కువ. ఇన్‌బాక్స్ టికెట్లు వాపసు వచ్చినప్పుడు మాత్రమే నంబర్ ప్రకారం లుక్అప్ చేస్తుంది.
- జీరో-అలొకేషన్ రెడీ క్యూ: 2 KB ఫిక్సెడ్ రింగ్ L1 క్యాష్‌లో నిత్యం ఉంటుంది; ఇంకా ఒక రీసెంట్‌లీ-వెక్ట్ స్లాట్, టాస్క్ హెడర్ ఫీల్డ్‌లను వాడుకునే ఇన్‌త్ర్యూసివ్ ఓవర్ఫ్లో లింక్డ్ లిస్ట్ ఉంటాయి. ఫ్లోడ్ తగ్గిన తర్వాత క్యూ ఫిక్సెడ్ ఆక్యుపెన్సీకి తిరిగి వస్తుంది.
- కాంస్టెంట్-టైమ్ టైమింగ్: నాలుగో రేటు 64-స్లాట్ బిట్‌మ్యాప్ టైమర్ వీల్‌లు మొత్తం 4 KB వాడతాయి; తదుపరి డెడ్‌లైన్‌ను బిట్‌మ్యాప్ రోటేషన్, ట్రయిలింగ్-జీరో కౌంట్ ఒకే దశలో లెక్కిస్తాయి, అన్ని ఖాళీ స్లాట్‌లు స్కిప్ అవుతాయి.
- ఖాళీ మెమరీ రీక్లెయిమేషన్: 1 Hz రీక్లెయిమ్ హుక్ లూప్‌తో పాటు ప్రోగ్రెస్ అవుతుంది; స్లాట్ టేబుల్‌లు, బఫర్ పూల్‌లు లేదా డ్రైవర్లు దీని ద్వారా ఖాళీ ఫిజికల్ మెమరీని వాపసు చేయగలవు — ప్రత్యేక టైమర్ టాస్క్ అవసరం లేదు.
- లేజీ-స్టార్ట్ బ్లాకింగ్ పూల్: మొదటి బ్లాకింగ్ టాస్క్ వచ్చే దాకా వర్కర్ త్రెడ్లు సృష్టించబడవు; ఖాళీ టైమ్‌అవుట్ తర్వాత త్రెడ్లు సహజంగా నిమగ్నం అవుతాయి; బ్లాకింగ్ సామర్థ్యం ఉపయోగించని కోర్‌లు త్రెడ్లు అవశేషించవు.
- ఆర్డరెడ్ షట్‌డౌన్: ఎగ్జిక్యూటర్ ముందు రూట్ వేక్ని మూసి, అక్టివ్ టాస్క్‌లు కాన్సిల్ చేసి, టైమర్ వీల్‌ను క్లియర్ చేసి, వర్కర్ త్రెడ్‌లు జాయిన్ చేసి, చివరకు డ్రైవర్‌ను రిలీస్ చేస్తుంది; ఆలస్యమైన వేక్‌లు మూసుకుపోయిన సిగ్నల్‌ను మాత్రమే అభిముఖిస్తాయి.

## ఫైల్ లేఅవుట్

| ఫైల్                    | కంటెంట్                                                                                     |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | ప్యాక్-స్థాయి ఓవర్వ్యూ మరియు పబ్లిక్ ఇంటర్‌ఫేస్ ఎగుమతులు.                                   |
| `src/task.rs`           | టాస్క్ హెడర్, వైపాస్‌డ్ రెఫరెన్స్ కౌంటింగ్, స్టేట్ మెషీన్ మరియు రావ్ టాస్క్ హెండిల్.        |
| `src/waker.rs`          | డ్యూ얼-పాత్ వేక్ టేబుల్, బోరో యెడ్ వేకర్ మరియు క్రాస్-కోర్ టికెట్ ఇన్‌బాక్స్.               |
| `src/queue.rs`          | రెడీ రింగ్, ఓవర్ఫ్లో లిస్ట్, కోఆపరేటివ్ బడ్జెట్ మరియు కోర్ కాంటెక్స్ట్.                     |
| `src/timer.rs`          | టైమర్ వీల్, స్లీప్ మరియు టైమ్‌అవుట్ ప్రైమిటివ్‌లు, పీరియడిక్ టైమింగ్ మరియు రీక్లెయిమ్ హుక్. |
| `src/blocking.rs`       | ఆన్-డిమాండ్ సృష్టించబడే, ఖాళీగా ఉన్నప్పుడు నిమగ్నమయ్యే బ్లాకింగ్ త్రెడ్ పూల్.               |
| `src/exec.rs`           | ఎగ్జిక్యూటర్ లూప్, సిస్టమ్ క్లాక్ మరియు షట్‌డౌన్ క్రమం.                                     |
| `src/join.rs`           | టాస్క్ జాయిన్ హెండిల్ మరియు రిజల్ట్ ఎక్స్టెన్షన్.                                           |
| `src/error.rs`          | టాస్క్ ఫెయిల్‌యూర్ కారణాలు.                                                                 |
| `examples/exec_loop.rs` | పూర్తి డెమో: టాస్క్ ఉత్పత్తి, యీల్డ్, టైమింగ్, బ్లాకింగ్ మరియు షట్‌డౌన్ సమయ క్లీనింగ్.      |

## ఉపయోగం మరియు ఇంటర్‌ఫేస్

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

పూర్తి డెమో `examples/exec_loop.rs` లో ఉంది, డిసిస్టివిస్టిక్ టెస్ట్ బ్యాక్‌ఎండ్ పై అభివృద్ధి అవుతుంది.

## ఇంటర్‌ఫేస్

### ఎగ్జిక్యూటర్

`Executor<D, C = SystemClock>` ఒక కోర్ కాంటెక్స్ట్‌ను ఒక డ్రైవర్‌తో బంధిస్తుంది.

- `new`, `with_driver_clock`, `with_clock`: వరుసగా సిస్టమ్ క్లాక్, డ్రైవర్ సొంత క్లాక్ లేదా ఏదైనా క్లాక్‌తో కన్స్ట్రక్ట్ చేయడం.
- `driver`, `ctx`, `local_wake`, `enter`: డ్రైవర్, కోర్ కాంటెక్స్ట్, లూప్ వేక్ హెండిల్ తీసుకోవడం, లేదా కాంటెక్స్ట్‌లోకి ప్రవేశించడం.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: టాస్క్ ఉత్పత్తి, బ్లాకింగ్ క్లోజర్ సబ్మిట్, పూల్ సృష్టించే ముందు దాని కాన్ఫిగరేషన్ సెట్ చేయడం.
- `register_reclaim`, `unregister_reclaim`: 1 Hz రీక్లెయిమ్ హుక్‌ను జోడించడం/తీసివేత చేయడం.
- `block_on`: రూట్ ఫ్యూచర్‌ను నడుపుతుంది. ప్రతి రౌండ్‌లో ముందుగా క్రాస్-కోర్ టిక్కెట్లను క్లియర్ చేసి, టైమర్ వీల్ మరియు రీక్లెయిమ్ బీట్‌ను ముందుకు నెట్టి, ఒక రౌండ్ కోఆపరేటివ్ బడ్జెట్‌ను అమలు చేస్తుంది; సింగిల్-కోర్ ఫాస్ట్ పాత్‌లో లోకల్ క్యూ, పెండింగ్ టిక్కెట్లు లేదా రూట్ వేక్‌అప్‌లో ఇంకా పని ఉంటే నేరుగా తదుపరి రౌండ్‌కు వెళ్తుంది, మూడూ ఖాళీగా ఉన్నప్పుడే వేచి చూస్తుంది. టైమర్లు లేకపోయి, డ్రైవర్ `has_dirty_reclaim()` false అయినప్పుడు `None`ను అందించి అనిశ్చిత కాలం బ్లాక్ అవుతుంది; లేకపోతే సమీప డెడ్‌లైన్ ప్రకారం పరిమిత సమయం వేచి చూస్తుంది. లోకల్ క్యూ ఖాళీగా ఉందో లేదో నిర్ణయించేటప్పుడు పొడవు కౌంటర్‌ను మాత్రమే చదువుతుంది, రెడీ రింగ్‌ను స్కాన్ చేయదు. తాను నడుపుతున్న ఫ్యూచర్ లోపల మళ్లీ ప్రవేశిస్తే వెంటనే లోపం ఇస్తుంది.
- `Clock` మరియు `LocalSpawn`ను ఇంప్లిమెంట్ చేస్తుంది; డిస్ట్రక్టర్ ఫిక్సెడ్ ఆర్డర్‌లో సిగ్నల్ మూసి, టాస్క్లు కాన్సిల్ చేసి, వర్కర్ త్రెడ్లు జాయిన్ చేసి, డ్రైవర్‌ను రిలీస్ చేస్తుంది.

`SystemClock` `Instant`‌ను మూల점으로 తీసుకుంటుంది, రీడింగ్లు మోనోటోనిక్ నానోసెకన్‌లు, సిస్టమ్ స్లీప్ టైమ్‌ను తప్పిస్తుంది.

### కోర్ కాంటెక్స్ట్ మరియు టాస్కులు

`CoreContext` రెడీ క్యూ, అక్టివ్ టాస్క్ టేబుల్, టైమర్ వీల్, క్రాస్-కోర్ టికెట్ ఇన్‌బాక్స్ మరియు బ్లాకింగ్ పూల్‌ను నిర్వహిస్తుంది.

- `new`, `with_now_ns`: సున్నా లేదా ఇచ్చిన రీడింగ్ నుండి సృష్టించడం.
- `enter`: గార్డ్ డిస్ట్రక్ట్ వరకు కాంటెక్స్ట్‌లోకి ప్రవేశించడం; `spawn` టాస్క్ ఉత్పత్తి.
- `drive_budget`, `drive_until_idle`, `drain_remote`: ఒక కోఆపరేటివ్ బడ్జెట్ రౌండ్ అమలు, ఖాళీ వరకు డ్రైవ్, లేదా రిమోట్ టికెట్లను మాత్రమే ప్రాసెస్ చేయడం.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: టైం‌లైన్‌ను ప్రోగ్రెస్ చేయడం మరియు క్వెరీ చేయడం.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` జీరో-అలొకేషన్ రెడీ క్యూ; `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` మరియు లెంగ్త్ క్వెరీ అందిస్తుంది; `drive_budget` `DriveStat { polled, has_more }`‌ను రిటర్న్ చేస్తుంది. ఫిక్సెడ్ షేప్‌ను కాంస్టెంట్‌లు `L1_RING_CAP`, `LIFO_STREAK_MAX`, `COOP_BUDGET` వివరిస్తాయి.

`spawn_local` మరియు `try_spawn_local` ప్రస్తుతం ఎంటర్‌ చేసిన కాంటెక్స్ట్‌కు టాస్క్‌లు ఉత్పత్తి చేస్తాయి, `yield_now` ఒకసారి యీల్డ్ చేసి రీ‌స్క్యూల్‌ను FIFO ఎండ్‌కు అప్పగిస్తుంది. `RawTask` మరియు `LocalWakeHandle` టాస్క్-స్థాయి షెడ్యూలింగ్, కాన్సిలేషన్, వేకింగ్ మరియు జాయినింగ్ అందిస్తాయి; `TaskSched` టాస్క్ యొక్క షెడ్యూలర్ కాలేడు, `TaskHdr` ఫిక్సెడ్ 56-బైట్ టాస్క్ హెడర్, `current_owner_id` ప్రస్తుత త్రెడ్ యొక్క ఆనర్ ID‌ను రిటర్న్ చేస్తుంది.

`JoinHandle<T>` `Future<Output = io::Result<T>>`‌ను ఇంప్లిమెంట్ చేస్తుంది, `is_finished`, `cancel`, `detach`, `abort` అందిస్తుంది. `JoinResultExt` రిజల్ట్ పై `exec_error`, `is_cancelled`, `is_panicked`, `unwrap_or_cancel` అందిస్తుంది, కాన్సిలేషన్ మరియు పానిక్‌ను వేరుగా చిగుర్తించేలా చేస్తుంది.

### టైమింగ్

`TimerWheel` నాలుగో రేటు బిట్‌మ్యాప్ టైమర్ వీల్; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` మౌంట్, రివోక్, ప్రోగ్రెస్ మరియు క్వెరీ‌లను కవర్ చేస్తాయి; `TOTAL_SLOT`, `WHEEL_SPAN`, `NS_PER_TICK` దాని ఫిక్సెడ్ స్కేల్‌ను వివరిస్తాయి.

`sleep` మరియు `sleep_until` ఎంబెడెడ్ `TimerNode` తో కూడిన `Sleep`‌ను రిటర్న్ చేస్తాయి, మెమరీ అలొకేట్ చేయవు; `timeout` మరియు `timeout_at` `Timeout<F>`‌ను రిటర్న్ చేస్తాయి, టైమ్‌అవుట్‌లో `Elapsed` రిపోర్ట్ అవుతుంది; `interval` `Interval`‌ను రిటర్న్ చేస్తుంది, `tick` పీరియడ్ ప్రకారం ప్రోగ్రెస్ అయ్యి బ్యాక్‌లాగ్‌డ్ బీట్‌లు స్కిప్ అవుతాయి. `Deadline` `Instant` లేదా నానోసెకండ్ రీడింగ్‌ను అంగీకరిస్తుంది.

`register_reclaim`, `try_register_reclaim`, `unregister_reclaim` కాంటెక్స్ట్‌లో ప్రవేశించిన 1 Hz రీక్లెయిమ్ హుక్‌లను నిర్వహిస్తాయి, పీరియడ్ `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` ఒక ప్రోగ్రెస్‌లో ట్రిగర్ అయిన నోడ్‌ల సంఖ్య మరియు అమలైన హుక్‌ల సంఖ్యను రిపోర్ట్ చేస్తుంది.

### బ్లాకింగ్ పూల్

`BlockingPool` మొదటి `spawn` వరకు మొదటి వర్కర్ త్రెడ్‌ను సృష్టించదు, `idle_timeout` పరిమితి దాటిన త్రెడ్లు సహజంగా నిమగ్నం అవుతాయి.

- `new`, `with_wake`: లూప్ వేక్ సోర్స్ లేకుండా లేదా తో సృష్టించడం.
- `spawn`: క్లోజర్‌ను సబ్మిట్ చేసి `BlockingHandle<R>`‌ను రిటర్న్ చేయడం.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: కౌంట్‌లను పర్యవేక్షించడం లేదా పూల్‌ను షట్‌డౌన్ చేయడం.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: డిఫాల్ట్ లిమిట్ `DEFAULT_MAX_THREAD`, డిఫాల్ట్ ఖాళీ `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` `Future<Output = io::Result<R>>`‌ను ఇంప్లిమెంట్ చేస్తుంది, `is_finished`, `cancel`, `abort` అందిస్తుంది; హెండిల్ వదిలేయడం టాస్క్‌ను కాన్సిల్ చేస్తుంది.
- `spawn_blocking` మరియు `try_spawn_blocking`: ప్రస్తుతం ఎంటర్‌ చేసిన కాంటెక్స్ట్‌కు క్లోజర్‌ను సబ్మిట్ చేయడం.

### క్రాస్-కోర్ వేకింగ్ మరియు ఎర్రర్లు

`WakeDrainQueue` ఆనర్ త్రెడ్ సైడ్‌లోని టికెట్ ఇన్‌బాక్స్; `set_remote_wake` లూప్ వేక్ సోర్స్‌ను ఇన్స్టాల్ చేస్తుంది; `WakeReturn` రిమోట్ త్రెడ్‌కు అందించే ప్రొడ్యూసర్ హెండిల్; `WakerRef` బోరో చేసి కౌంట్ పెంచని వేకర్.

ప్రతి కోర్ కాంటెక్స్ట్ ఇన్‌బాక్స్ ఆనర్ త్రెడ్ మరియు కాంటెక్స్ట్ నంబర్‌తో షార్డ్ రిజిస్ట్రీలో నమోదవుతుంది; టాస్క్ టికెట్లు వాపసు వచ్చినప్పుడు నంబర్ ప్రకారం ప్రొడ్యూసర్ హెండిల్ తీసుకుంటాము. ఇన్‌బాక్స్ మూసుకుపోయినప్పుడు మాత్రమే డీ-రిజిస్టర్ అవుతుంది; ఆలస్యమైన టికెట్లు సెండర్ వద్దే ఫ్రీ చేయబడతాయి.

`ExecError` టాస్క్ కాన్సిలేషన్, టాస్క్ పానిక్, ఎగ్జిక్యూటర్ లేకపోవడం, ఎగ్జిక్యూటర్ మూసుకుపోవడం — ఇవற்றేను వేరు చేస్తుంది, మరియు `std::io::Error`‌కు కన్వర్ట్ చేయవచ్చు.
