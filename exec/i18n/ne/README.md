[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio को एक-कोर श्युड्युलिङ कर्नल। एउटा अपरेटिङ सिस्टेम थ्रेडले एउटा एक्ज्युकसन कोरलाई एकलव्य रूपमा प्रयोग गर्छ; टास्कहरू, रेडी क्यु, टाइम वुल र ब्लकिङ पुल सबै त्यो थ्रेडकै हुन्। श्युड्युलिङ हट-पथमा ताला लाग्दैन, र एटामिक निर्देशन पनि पठाइँदैन।

यसले माथिल्लो स्तरलाई तीन कुरा दिन्छ: टास्क सिर्जना गरेर जागाउने, डेडलाइन अनुसार टास्क जागाउने, र ब्लकिङ कललाई कोर-बाहिर थ्रेडमा हनदिने। कम्प्लिशन इभेन्ट कलकर्ताको ड्राइभरले पठाउँछ, त्यसैले एउटै कर्नल वास्तविक प्लेटफर्म ड्राइभरमा पनि चल्छ र शुद्ध मेमोरी-आधारित निर्धारित परीक्षण ब्याकएन्डमा पनि।

## मूल विशेषताहरू

- बाइएज रिफरेन्स काउन्टिङ: ५६ बाइट टास्क हेडर मालिक थ्रेडमा साधारण काउन्टर प्रयोग गर्छ; केवल क्रस-कोर क्लोन हुने वेकरहरू मात्र रिमोट काउन्टरको मार्ग लिन्छन्। स्थानीय जागर्‍ने, क्लोनिङ र रिलीज सबै साधारण राइट/रीड हुन्।
- टास्कले रिफरेन्स होल्ड गर्दैन: कोर कन्टेक्स्टबाट डिर्इभ गरिएका टास्कहरूले आत्म-थ्रेड र कन्टेक्स्ट नम्बर मात्र रेकर्ड गर्छन्; सिर्जना र रिलीजमा कोही एउटा रिफरेन्स-काउन्ट अपरेसन बचत हुन्छ; इनबक्समा टिकेट फर्कने बेला मात्र नम्बरबाट खोजिन्छ।
- 제रो-एलोकेशन रेडी क्यु: २ KB फिक्स्ड रिंग प्रथम-स्तरीय क्यासमै स्थायी रूपमा रहन्छ, साथै एउटा रिसेन्ट-वेक स्लट र टास्क-हेडर फिल्ड रिउज गर्ने इन्वेसिभ ओभरफ्लो लिस्ट पनि छ; फ्लडको पछि क्यु फिक्स्ड अपुनिङमा फर्किन्छ।
- स्थिर-समय टाइमर: चार-स्तरीय ६४-स्लट बिटम्याप टाइम वुल कुल ४ KB भन्छन्; अर्को डेडलाइन बिटम्याप रोटेशन र ट्रेइलिङ-जिरो काउन्टले एउटै पालामा निकालिन्छ, खाली स्लट सबै स्किप हुन्छन्।
- इडल मेमोरी रिक्लेम: १ Hz रिक्लेम हुक लुपसँगै अगाडि बढ्छ; स्लट तालिका, बफर पुल वा ड्राइभरले यसबाट इडल फिजिकल मेमोरी फिर्ता गर्न सक्छन्, समर्पित टाइमर टास्कको आवश्यकता पर्दैन।
- ल्याङ-स्टार्ट ब्लकिङ पुल: पहिलो ब्लकिङ टास्कले मात्र वर्क थ्रेड सिर्जना गर्छ; इडल टाइमआउटपछि थ्रेड आफैं टिर्छ, ब्लकिङ क्षमता प्रयोग नगरेको कोरमा कुनै थ्रेड बँकी हुँदैन।
- क्रमबद्ध शटडाउन: एक्जेक्युटरले पहिले रुट वेक बन्द गर्छ, त्यसपछि सक्रिय टास्कहरू कान्सल गर्छ, टाइम वुल खाली गर्छ, वर्क थ्रेडहरू मिलाउँछ, र अन्त्यमा ड्राइभर रिलीज गर्छ; ढिलो आउने वेकहरू बन्द भएको सिग्नलमा मात्र हित गर्छन्।

## फाइल लेआउट

| फाइल                    | सामग्री                                                                  |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | प्याकेज-स्तरीय सारांश र पब्लिक इन्टरफेस एक्सपोर्ट।                       |
| `src/task.rs`           | टास्क हेडर, बाइएज रिफरेन्स काउन्टिङ, स्टेट मेशिन र क्राउ टास्क ह्यान्डल। |
| `src/waker.rs`          | दुई-मार्ग वेक तालिका, लोन वेकर र क्रस-कोर टिकेट इनबक्स।                  |
| `src/queue.rs`          | रेडी रिंग, ओभरफ्लो लिस्ट, कोपरेटिभ बजेट र कोर कन्टेक्स्ट।                |
| `src/timer.rs`          | टाइम वुल, स्लीप र टाइमआउट प्यरिमिटिभ, पिरियडिक टाइमर र रिक्लेम हुक।      |
| `src/blocking.rs`       | अन-डिमाण्ड सिर्जना, इडल-एक्सिट ब्लकिङ थ्रेड पुल।                         |
| `src/exec.rs`           | एक्जेक्युटर लुप, सिस्टम क्लक र शटडाउन क्रम।                              |
| `src/join.rs`           | टास्क जोइन ह्यान्डल र रिजल्ट एक्सटन्सन।                                  |
| `src/error.rs`          | टास्क फेलियर कारण।                                                       |
| `examples/exec_loop.rs` | पूर्ण डेमो: टास्क डिर्इभ, इल्ड, टाइमर, ब्लकिङ र शटडाउनसम्म सफाइ।         |

## प्रयोग र इन्टरफेस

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

पूर्ण डेमो `examples/exec_loop.rs` मा हेर्नुहोस्, जुन निर्धारित परीक्षण ब्याकएन्डमा चल्छ।

## इन्टरफेस

### एक्जेक्युटर

`Executor<D, C = SystemClock>` ले एउटा कोर कन्टेक्स्ट र एउटा ड्राइभरलाई बाँध्छ।

- `new`, `with_driver_clock`, `with_clock`: क्रमशः सिस्टम क्लक, ड्राइभर आफ्नै क्लक, वा कुनै पनि क्लकले सिर्जना गर्छ।
- `driver`, `ctx`, `local_wake`, `enter`: ड्राइभर, कोर कन्टेक्स्ट, लुप वेक ह्यान्डल लिने, वा कन्टेक्स्टमा प्रवेश गर्ने।
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: टास्क डिर्इभ, ब्लकिङ क्लोजर सबमिट, र पुल सिर्जना अघि तसको कन्फिग राख्ने।
- `register_reclaim`, `unregister_reclaim`: १ Hz रिक्लेम हुक थप्ने/हटाउने।
- `block_on`：root future चलाउने। हरेक चक्रमा पहिले cross-core tickets खाली गरिन्छ, time wheel र reclaim beat अघि बढाइन्छ, र एक round cooperative budget कार्यान्वयन गरिन्छ; single-core fast path मा local queue, pending tickets वा root wakeup मा अझ काम बाँकी छ भने प्रत्यक्ष नै अर्को चक्रमा जान्छ, तीनै खाली भए मात्र पर्ख्छ। Timer छैन र driver को `has_dirty_reclaim()` false भएमा `None` पास गरी अनन्त block हुन्छ, अन्यथा नजिकै deadline अनुसार bounded wait हुन्छ। Local empty queue check ले length count मात्र पढ्छ, ready ring scan गर्दैन। आफ्नै चलाएको future भित्र re-enter गर्दा सिधै error आउँछ।
- `Clock` र `LocalSpawn` इम्प्लिमेन्ट गर्छ; डिकनस्ट्रक्टरले निश्चित क्रममा सिग्नल बन्द, टास्क कान्सल, वर्क थ्रेड जोड, र ड्राइभर रिलीज गर्छ।

`SystemClock` ले `Instant` लाई मूलभूत मान्छ, पढाइ मोनोटोनिक नानोसेकन्ड हुन्छ, र सिस्टम स्लीप समय समेटिएको हुँदैन।

### कोर कन्टेक्स्ट र टास्क

`CoreContext` ले रेडी क्यु, एक्टिभ टास्क तालिका, टाइम वुल, क्रस-कोर टिकेट इनबक्स र ब्लकिङ पुल राख्छ।

- `new`, `with_now_ns`: शून्यबाट वा दिइएको पढाइबाट सिर्जना गर्ने।
- `enter`: गार्ड डिकनस्ट्रक्ट हुँदासम्म कन्टेक्स्टमा प्रवेश गर्छ; `spawn` ले टास्क डिर्इभ गर्छ।
- `drive_budget`, `drive_until_idle`, `drain_remote`: एउटा कोपरेटिभ बजेट चलाउने, इडलसम्म ड्राइभ गर्ने, वा रिमोट टिकेट मात्र प्रोसेस गर्ने।
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: टाइमलाइन अगाडि बढाउने र क्वेरी गर्ने।
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`।

`ReadyQueue` लेरो-एलोकेशन रेडी क्यु हो, `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` र लेंथ क्वेरी प्रदान गर्छ; `drive_budget` ले `DriveStat { polled, has_more }` रिटर्न गर्छ। फिक्स्ड आकार स्थिरांक `L1_RING_CAP`, `LIFO_STREAK_MAX` र `COOP_BUDGET` ले वर्णन गर्छन्।

`spawn_local` र `try_spawn_local` ले चालु कन्टेक्स्टमा टास्क डिर्इभ गर्छन्, `yield_now` ले एउटा पाला इल्ड गरेर रिस्युड्युल FIFO पालामा हनदिन्छ। `RawTask` र `LocalWakeHandle` ले टास्क-लेभल श्युड्युलिङ, कान्सल, वेकिङ र जोइनिङ प्रदान गर्छन्; `TaskSched` टास्कले साथ राख्ने श्युड्युलेर कन्ट्र्याक्ट हो, `TaskHdr` फिक्स्ड ५६-बाइट टास्क हेडर हो, `current_owner_id` ले चालु थ्रेडको ओनर नम्बर रिटर्न गर्छ।

`JoinHandle<T>` ले `Future<Output = io::Result<T>>` इम्प्लिमेन्ट गर्छ, `is_finished`, `cancel`, `detach` र `abort` प्रदान गर्छ। `JoinResultExt` ले रिजल्टमा `exec_error`, `is_cancelled`, `is_panicked` र `unwrap_or_cancel` प्रदान गर्छ, जसले कान्सल र प्यानिकलाई फरक-फरकरीचै हान्डल गर्न मिल्छ।

### टाइमर

`TimerWheel` चार-स्तरीय बिटम्याप टाइम वुल हो, `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` ले माउन्ट, डि-माउन्ट, एड्भान्स र क्वेरी कभर गर्छन्; `TOTAL_SLOT`, `WHEEL_SPAN` र `NS_PER_TICK` ले तसको फिक्स्ड स्केल वर्णन गर्छन्।

`sleep` र `sleep_until` ले इनबेडेड `TimerNode` भएको `Sleep` रिटर्न गर्छन्, मेमोरी एलोकेशन हुँदैन; `timeout` र `timeout_at` ले `Timeout<F>` रिटर्न गर्छन्, टाइमआउटमा `Elapsed` रिपोर्ट गर्छ; `interval` ले `Interval` रिटर्न गर्छ, `tick` ले पिरियडिक रूपमा अगाडि बढाउँछ र ब्याकलॉग बीटहरू स्किप गर्छ। `Deadline` ले `Instant` वा नानोसेकन्ड रीडिङ मान्य गर्छ।

`register_reclaim`, `try_register_reclaim` र `unregister_reclaim` ले कन्टेक्स्ट-प्रवेश गरिएको १ Hz रिक्लेम हुक व्यवस्थापन गर्छन्, पिरियड `RECLAIM_INTERVAL_NS` हो; `TimerStat { fired, reclaimed }` ले एउटा एड्भान्समा ट्रिगर भएका नोड संख्या र चलाइएका हुक संख्या रिपोर्ट गर्छ।

### ब्लकिङ पुल

`BlockingPool` ले पहिलो `spawn` मा मात्र पहिलो वर्क थ्रेड सिर्जना गर्छ; `idle_timeout` पछि इडल भएको थ्रेड आफैं टिर्छ।

- `new`, `with_wake`: लुप वेक स्रोतसहित वा बिना सिर्जना गर्ने।
- `spawn`: क्लोजर सबमिट गरेर `BlockingHandle<R>` रिटर्न गर्छ।
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: काउन्ट हेर्ने वा पुल बन्द गर्ने।
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: डिफोल्ट लिमिट `DEFAULT_MAX_THREAD`, डिफोल्ट इडल `DEFAULT_IDLE_TIMEOUT`।
- `BlockingHandle` ले `Future<Output = io::Result<R>>` इम्प्लिमेन्ट गर्छ, `is_finished`, `cancel` र `abort` प्रदान गर्छ; ह्यान्डल ड्रप गर्दा टास्क कान्सल हुन्छ।
- `spawn_blocking` र `try_spawn_blocking`: चालु कन्टेक्स्टमा क्लोजर सबमिट गर्ने।

### क्रस-कोर वेकिङ र त्रुटि

`WakeDrainQueue` मालिक थ्रेड-साइडको टिकेट इनबक्स हो, `set_remote_wake` ले लुप वेक स्रोत इनस्टाल गर्छ; `WakeReturn` रिमोट थ्रेडलाई दिने प्रोड्युसर ह्यान्डल हो; `WakerRef` लोन र काउन्ट नबढाउने वेकर हो।

प्रत्येक कोर कन्टेक्स्टको इनबक्स मालिक थ्रेड र कन्टेक्स्ट नम्बरमा शार्ड-रेजिस्ट्रीमा दर्ज हुन्छ; टास्क टिकेट फर्काउँदा नम्बरबाट प्रोड्युसर ह्यान्डल लिन्छ। इनबक्स बन्द हुँदा मात्र डरिजिस्टर हुन्छ; ढिलो आउने टिकेटहरू पठाउने पक्षले स्थानीय रूपमा रिलीज गर्छ।

`ExecError` ले टास्क कान्सल, टास्क प्यानिक, एक्जेक्युटर नभएको, र एक्जेक्युटर बन्द भइसकेकोलाई फरक पार्छ, र `std::io::Error` मा रूपान्तरण गर्न सकिन्छ।
