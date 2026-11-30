[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio चा एक-कोर शेड्यूलिंग कर्नल. एक ऑपरटिंग-सिस्टेम थ्रेड एका निष्कासन-कोरवर एकदम ताबा घेता; काम, रेडी क्यूप्रति, टाइमव्हील आणि ब्लॉकिंग पूल हे सर्व त्या थ्रेडकडेच असतात. शेड्यूलिंग हॉट-पाथवर लॉक लावले जात नाहीत, आणि अणु निर्देशनही दिली जात नाहीत.

ती वरच्या स्तराला तीन गोष्टी पुरवते: काम तयार करणे व जागवणे, डेडलाइननुसार काम जागवणे, आणि ब्लॉकिंग कॉल कोरबाहेरील थ्रेडना देणे. पूर्णतेची घटना कॉलरच्या ड्रायव्हरने पाठवली जाते, म्हणून तोच कर्नल खऱ्या प्लॅटफॉर्म ड्रायव्हरवरही चालतो आणि शुद्ध स्मृतीवरील ठरावक तपासणी-बॅकएंडवरही.

## मुख्य वैशिष्ट्ये

- बायस्ड रेफरन्स काउंटिंग: ५६ बाइट्सच्या काम-हेडरमध्ये मालक थ्रेड साधी गणना वापरतो; फक्त क्रॉस-कोर क्लोन केलेले जागवकर्ते (wakers) रिमोट गणना वापरतात. स्थानिक जागणे, क्लोनिंग आणि मुक्ती ही सर्व साध्या वाचन-लिहिण्यात होते.
- काम रेफरन्स धरून ठेवत नाही: कोर संदर्भाद्वारे जन्मलेले काम केवळ मालक थ्रेड आणि संदर्भ क्रमांक नोंदवते; निर्मिती व मुक्ती वेळेला प्रत्येकी एक रेफरन्स-गणना कमी होते; इनबॉक्स तिकीट परत आले तेव्हाच क्रमांकावरून शोधते.
- शून्य-आलोकायन रेडी क्यूप्रति: २ KB स्थिर रिंग पहिल्या-स्तर (L1) कॅशेत राहते; तसेच सर्वात आधी जागवलेला स्लॉट आणि काम-हेडर क्षेत्राचा पुनर्वापर करणारी इनट्र्युसिव्ह ओव्हरफ्लो शृंखला आहे; भरवसा कमी झाल्यावर क्यूप्रति स्थिर आकारावर परतते.
- स्थिर-वेळ टायमिंग: चार-स्तरांची ६४-स्लॉट बिटमॅप टाइमव्हील एकूण ४ KB घेत असते; पुढील डेडलाइन बिटमॅप घूर्णन व शेवटी शून्य-गणनेने एकाच वेळी काढली जाते, रिकाम्या स्लॉट्स सर्व उधळले जातात.
- बहिष्ठाची स्मृती परतावा: १ Hz परतावा-हुक लूपसोबत पुढे जाते; स्लॉट-टेबल, बफर-पूल किंवा ड्रायव्हर यामुळे बहिष्ठाची भौतिक स्मृती परतवता येते, वेगळी नियोजित कर्तव्य शिवाय.
- ऱ्हासप्रारंभ ब्लॉकिंग पूल: पहिले ब्लॉकिंग कामच काम-थ्रेड तयार करते; बहिष्ठ-टायमआउटनंतर थ्रेड स्वतः बंद होते; ब्लॉकिंग क्षमतेचा वापर न केलेले कोर थ्रेड सोडत नाहीत.
- क्रमबद्ध बंद: निष्कासक आधी मुळ जागणे बंद करते, मग सक्रिय काम रद्द करते, टाइमव्हील साफ करते, काम-थ्रेड जोडतो, आणि शेवटी ड्रायव्हर मुक्त करते. उशिरा आलेले जागणे फक्त बंद झालेल्या सिग्नलवरच लागतात.

## फाइल मांडणी

| फाइल                    | मजकूर                                                                             |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | पॅकेज-स्तरावरील सारांश व जाहीर इंटरफेस निर्यात.                                   |
| `src/task.rs`           | काम-हेडर, बायस्ड रेफरन्स काउंटिंग, स्थिती-यंत्रणा व मूळ काम-हँडल.                 |
| `src/waker.rs`          | दुहेरी-पाठ जागवणे-टेबल, उधार जागवकर्ते व क्रॉस-कोर तिकीट इनबॉक्स.                 |
| `src/queue.rs`          | रेडी रिंग, ओव्हरफ्लो शृंखला, सहकार-अनुदर व कोर संदर्भ.                            |
| `src/timer.rs`          | टाइमव्हील, निद्रा व टायमआउट मूलभूत, आवर्ती टायमिंग व परतावा-हुक.                  |
| `src/blocking.rs`       | आवश्यकतेनुसार तयार होणारे, बहिष्ठाने बंद होणारे ब्लॉकिंग थ्रेड-पूल.               |
| `src/exec.rs`           | निष्कासक-लूप, प्रणाली-गट व बंद-क्रम.                                              |
| `src/join.rs`           | काम-जोड हँडल व निकाल-विस्तार.                                                     |
| `src/error.rs`          | काम नसून-जाण्याचे कारण.                                                           |
| `examples/exec_loop.rs` | पूर्ण प्रत्यय: काम जन्म घेणे, सोडून देणे, टायमिंग, ब्लॉकिंग व बंद होताना साफसफाई. |

## वापर आणि इंटरफेस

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

पूर्ण प्रत्यय `examples/exec_loop.rs` मध्ये पाहा, तो ठरावक तपासणी-बॅकएंडवर चालतो.

## इंटरफेस

### निष्कासक

`Executor<D, C = SystemClock>` एक कोर संदर्भ आणि एक ड्रायव्हर एकत्र जोडतो.

- `new`, `with_driver_clock`, `with_clock`: अनुक्रमे प्रणाली-गटा, ड्रायव्हरच्या स्वतःच्या गटा किंवा कोणत्याही गटावरून तयार करणे.
- `driver`, `ctx`, `local_wake`, `enter`: ड्रायव्हर, कोर संदर्भ, लूप-जागवणे हँडल घेणे, किंवा संदर्भात प्रवेश करणे.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: काम जन्म घेणे, ब्लॉकिंग क्लोजर सादर करणे, पूल तयार होण्यापूर्वी त्याची रचना सेट करणे.
- `register_reclaim`, `unregister_reclaim`: १ Hz परतावा-हुक जोडणे किंवा काढणे.
- `block_on` : मूळ future चालवते. प्रत्येक फेरीत आधी क्रॉस-कोर तिकिटे शून्य करून, टाइम व्हील व रीक्लेम रितम पुढे नेऊन, एका सहकारी बजेटची फेरी चालवली जाते; एकल-कोर फास्ट पाथ स्थानिक पडव, प्रतीक्षाधीन तिकिटे किंवा मूळ जागारण्यात काम अजून बाकी असताना थेट पुढील फेरीत जाते, फक्त तीन्ही रिकीत असतानाच प्रतीक्षा होते. नियोजन नसून चालक `has_dirty_reclaim()` खोटी असताना `None` देऊन अनंत अडथळा घेतला जातो, अन्यथा जवळच्या निर्धारित वेळेनुसार मर्यादित प्रतीक्षा होते. स्थानिक रिकीत पडवची तपासणी फक्त लांबी मोजले वाचते, तयार व्हील उलगडत नाही. स्वतः चालवलेल्या future मध्ये पुन्हा प्रवेश केले तर थेट त्रुटी येते.
- `Clock` आणि `LocalSpawn` अंमलबजावणी; विघटनाने ठरावक क्रमाने सिग्नल बंद करते, काम रद्द करते, काम-थ्रेड जोडते आणि ड्रायव्हर मुक्त करते.

`SystemClock` `Instant` मुळावर आधारित असून, वाचन एकसंस्मरक नॅनोसेकंद असतात, आणि प्रणाली-निद्रावेळ वगळलेली असते.

### कोर संदर्भ आणि काम

`CoreContext` रेडी क्यूप्रति, सक्रिय काम-टेबल, टाइमव्हील, क्रॉस-कोर तिकीट इनबॉक्स आणि ब्लॉकिंग पूल धरून ठेवते.

- `new`, `with_now_ns`: शून्यापासून किंवा दिलेल्या वाचनापासून तयार करणे.
- `enter`: संरक्षणकारकाचे विघटन होईपर्यंत संदर्भात राहणे; `spawn` काम जन्म घेते.
- `drive_budget`, `drive_until_idle`, `drain_remote`: एक सहकार-अनुदर चालवणे, बहिष्ठ होईपर्यंत चालवणे, किंवा फक्त रिमोट तिकीट प्रक्रिया करणे.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: वेळरेषा पुढे सरकवणे आणि चौकशी करणे.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` शून्य-आलोकायन रेडी क्यूप्रति आहे, ज्यात `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` आणि लांबी-चौकशी; `drive_budget` `DriveStat { polled, has_more }` परतवतो. स्थिर आकार `L1_RING_CAP`, `LIFO_STREAK_MAX` आणि `COOP_BUDGET` स्थिरांकाने दर्शविला जातो.

`spawn_local` आणि `try_spawn_local` सध्याच्या प्रवेशित संदर्भात काम जन्म घेतात, `yield_now` एकदा सोडून द्यायला देतो आणि पुनःक्रम FIFO टोकाला सोपवतो. `RawTask` आणि `LocalWakeHandle` काम-स्तरावरील शेड्यूलिंग, रद्दीकरण, जागवणे आणि जोडणे पुरवतात; `TaskSched` कामासोबत असलेला शेड्यूलर करार आहे, `TaskHdr` स्थिर ५६-बाइट काम-हेडर आहे, `current_owner_id` सध्याच्या थ्रेडचा मालक क्रमांक परतवतो.

`JoinHandle<T>` `Future<Output = io::Result<T>>` अंमलबजावणी करतो, `is_finished`, `cancel`, `detach` आणि `abort` पुरवतो. `JoinResultExt` निकालावर `exec_error`, `is_cancelled`, `is_panicked` आणि `unwrap_or_cancel` पुरवतो, त्यामुळे रद्दीकरण आणि पॅनिक वेगळ्या प्रकारे निभावता येतात.

### टायमिंग

`TimerWheel` चार-स्तराची बिटमॅप टाइमव्हील आहे, `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` जॉडणे, रद्द करणे, पुढे सरकवणे आणि चौकशी कव्ह करतात; `TOTAL_SLOT`, `WHEEL_SPAN` आणि `NS_PER_TICK` तिची स्थिर पायरी दर्शवतात.

`sleep` आणि `sleep_until` `TimerNode` मध्ये नेस्टल असलेले `Sleep` परतवतात, स्मृती आलोकायन होत नाही; `timeout` आणि `timeout_at` `Timeout<F>` परतवतात, टायमआउट `Elapsed` रिपोर्ट करते; `interval` `Interval` परतवतो, `tick` कालावधीनुसार पुढे सरकवतो आणि जमा झालेल्या ठोस उधळतो. `Deadline` `Instant` किंवा नॅनोसेकंद वाचन स्वीकारतो.

`register_reclaim`, `try_register_reclaim` आणि `unregister_reclaim` संदर्भात प्रवेशित १ Hz परतावा-हुक व्यवस्थापित करतात, कालावधी `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` एका पुनःक्रमने ट्रिगर होऊनलेल्या नोड्सची संख्या आणि चाललेले हुक रिपोर्ट करते.

### ब्लॉकिंग पूल

`BlockingPool` पहिल्या `spawn` वेळीच पहिले काम-थ्रेड तयार करते; बहिष्ठ `idle_timeout`पेक्षा जास्त झाल्यावर थ्रेड स्वतः बंद होते.

- `new`, `with_wake`: लूप-जागवणे-स्रोत नसून किंवा असून तयार करणे.
- `spawn`: क्लोजर सादर करून `BlockingHandle<R>` परतवतो.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: मोजमाप पाहणे किंवा पूल बंद करणे.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: मूलभूत मर्यादा `DEFAULT_MAX_THREAD`, मूलभूत बहिष्ठ `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` `Future<Output = io::Result<R>>` अंमलबजावणी करतो, `is_finished`, `cancel` आणि `abort` पुरवतो; हँडल वरफाडला म्हणजे काम रद्द होते.
- `spawn_blocking` आणि `try_spawn_blocking`: सध्याच्या प्रवेशित संदर्भात क्लोजर सादर करणे.

### क्रॉस-कोर जागवणे आणि त्रुटी

`WakeDrainQueue` मालक थ्रेड बाजूचे तिकीट इनबॉक्स आहे, `set_remote_wake` लूप-जागवणे-स्रोत लावतो; `WakeReturn` रिमोट थ्रेडला दिलेल्या निर्माता हँडल आहे; `WakerRef` उधार व गणना न वाढवणारे जागवकर्ते आहे.

प्रत्येक कोर संदर्भाचे इनबॉक्स मालक थ्रेड व संदर्भ क्रमांकासह खण-नोंदवणीत नोंदवले जाते; काम परत तिकीट आणले तेव्हाच क्रमांकावरून निर्माता हँडल घेतले जाते. इनबॉक्स बंद झाल्यावरच नोंद काढली जाते; उशिरा तिकीट पाठवणार्याकडूनच स्थानीक मुक्ती होते.

`ExecError` काम रद्दीकरण, काम पॅनिक, निष्कासक गैरस्थिती आणि निष्कासक बंद यात भेद करतो, आणि `std::io::Error` मध्ये रूपांतरित होऊ शकतो.
