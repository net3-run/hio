[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio का एकल-कोर शेड्यूलिंग कर्नल। एक OS थ्रेड किसी एक निष्पादन कोर पर अनन्य अधिकार रखता है, और टास्क, रेडी क्यू, टाइमर व्हील तथा ब्लॉकिंग पूल सभी उसी थ्रेड के स्वामित्व में होते हैं; शेड्यूलिंग हॉट पाथ में न लॉक लगता है और न एटॉमिक निर्देश जारी होते हैं।

यह ऊपरी परत को तीन सुविधाएँ देता है: टास्क बनाना और जगाना, डेडलाइन के अनुसार टास्क जगाना, और ब्लॉकिंग कॉल कोर से बाहर के थ्रेड को सौंपना। समाप्ति इवेंट कॉल करने वाले के ड्राइवर द्वारा भेजे जाते हैं, इसलिए एक ही कर्नल वास्तविक प्लेटफ़ॉर्म ड्राइवर पर भी चल सकता है और पूरी तरह इन-मेमोरी, डिटरमिनिस्टिक टेस्ट बैकएंड पर भी।

## मुख्य विशेषताएँ

- बायास्ड रेफरेंस काउंटिंग: 56-बाइट टास्क हेडर स्वामी थ्रेड में सामान्य काउंटर इस्तेमाल करता है, और केवल क्रॉस-कोर क्लोन किए गए वेकर रिमोट काउंटर का मार्ग लेते हैं; स्थानीय वेकअप, क्लोनिंग और रिलीज़ सभी सामान्य रीड-राइट हैं।
- टास्क रेफरेंस नहीं रखते: कोर कॉन्टेक्स्ट से स्पॉन किए गए टास्क केवल संबंधित थ्रेड और कॉन्टेक्स्ट संख्या दर्ज करते हैं, जिससे निर्माण और रिलीज़ दोनों में एक-एक रेफरेंस काउंट कम होता है; इनबॉक्स का पता टिकट के वापस आने पर ही उसी संख्या से लगाया जाता है।
- शून्य-आवंटन रेडी क्यू: 2 KB की निश्चित रिंग L1 कैश में स्थायी रहती है, साथ में हालिया वेकअप का एक स्लॉट और टास्क हेडर फ़ील्ड का पुनः उपयोग करने वाली एक इंट्रूसिव ओवरफ़्लो लिंक्ड लिस्ट होती है; भारी उछाल समाप्त होने के बाद क्यू फिर निश्चित मेमोरी-उपयोग पर लौट आती है।
- स्थिर-समय टाइमिंग: चार स्तरों वाला 64-स्लॉट बिटमैप टाइमर व्हील कुल 4 KB घेरता है, अगली डेडलाइन बिटमैप रोटेशन और ट्रेलिंग-ज़ीरो काउंट से एक ही बार में निकाली जाती है, और खाली स्लॉट पूरी तरह छोड़ दिए जाते हैं।
- निष्क्रिय मेमोरी रिक्लेमेशन: 1 Hz रिक्लेम हुक लूप के आगे बढ़ने के साथ चलता है, और स्लॉट टेबल, बफ़र पूल या ड्राइवर इसके माध्यम से निष्क्रिय भौतिक मेमोरी लौटा सकते हैं; किसी समर्पित टाइमर टास्क की आवश्यकता नहीं होती।
- आलसी-स्टार्ट ब्लॉकिंग पूल: पहला ब्लॉकिंग टास्क आने पर ही वर्कर थ्रेड बनाया जाता है, निष्क्रियता टाइमआउट के बाद थ्रेड स्वयं समाप्त हो जाते हैं, और ब्लॉकिंग सुविधा न इस्तेमाल करने वाले कोर में कोई थ्रेड शेष नहीं रहता।
- व्यवस्थित शटडाउन: एक्ज़िक्यूटर पहले रूट वेकअप बंद करता है, फिर सक्रिय टास्क रद्द करता है, टाइमर व्हील खाली करता है, वर्कर थ्रेड जॉइन करता है, और अंत में ड्राइवर रिलीज़ करता है; देर से आने वाले वेकअप केवल पहले से बंद सिग्नल तक पहुँचते हैं।

## फ़ाइल व्यवस्था

| फ़ाइल                   | विषय-वस्तु                                                                            |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | क्रेट-स्तरीय अवलोकन और सार्वजनिक इंटरफ़ेस एक्सपोर्ट।                                  |
| `src/task.rs`           | टास्क हेडर, बायास्ड रेफरेंस काउंटिंग, स्टेट मशीन और रॉ टास्क हैंडल।                   |
| `src/waker.rs`          | दोहरे-पथ वेकअप तालिका, बॉरो किए गए वेकर और क्रॉस-कोर टिकट इनबॉक्स।                    |
| `src/queue.rs`          | रेडी रिंग, ओवरफ़्लो लिंक्ड लिस्ट, कोऑपरेटिव बजट और कोर कॉन्टेक्स्ट।                   |
| `src/timer.rs`          | टाइमर व्हील, स्लीप और टाइमआउट प्रिमिटिव, आवधिक टाइमिंग और रिक्लेम हुक।                |
| `src/blocking.rs`       | मांग पर बनने और निष्क्रिय होने पर समाप्त होने वाला ब्लॉकिंग थ्रेड पूल।                |
| `src/exec.rs`           | एक्ज़िक्यूटर लूप, सिस्टम क्लॉक और शटडाउन क्रम।                                        |
| `src/join.rs`           | टास्क जॉइन हैंडल और परिणाम एक्सटेंशन।                                                 |
| `src/error.rs`          | टास्क विफलता के कारण।                                                                 |
| `examples/exec_loop.rs` | पूर्ण डेमो: टास्क स्पॉन करना, यील्ड करना, टाइमिंग, ब्लॉकिंग और शटडाउन के समय क्लीनअप। |

## उपयोग और इंटरफ़ेस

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

पूर्ण डेमो `examples/exec_loop.rs` में देखें; यह डिटरमिनिस्टिक टेस्ट बैकएंड पर चलता है।

## इंटरफ़ेस

### एक्ज़िक्यूटर

`Executor<D, C = SystemClock>` एक कोर कॉन्टेक्स्ट को एक ड्राइवर से बांधता है।

- `new`, `with_driver_clock`, `with_clock`: क्रमशः सिस्टम क्लॉक, ड्राइवर की अपनी क्लॉक या किसी स्वेच्छ क्लॉक से ऑब्जेक्ट बनाते हैं।
- `driver`, `ctx`, `local_wake`, `enter`: ड्राइवर, कोर कॉन्टेक्स्ट और लूप वेकअप हैंडल वापस पाने, या कॉन्टेक्स्ट में प्रवेश करने के लिए।
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: टास्क स्पॉन करना, ब्लॉकिंग क्लोजर सबमिट करना, और पूल बनने से पहले उसका कॉन्फ़िगरेशन सेट करना।
- `register_reclaim`, `unregister_reclaim`: 1 Hz रिक्लेम हुक जोड़ते या हटाते हैं।
- `block_on`: मूल future को संचालित करता है। प्रत्येक चक्र में पहले क्रॉस-कोर टिकट साफ़ किए जाते हैं, टाइमर वहील एवं रिक्लेम ताल को अग्रसर किया जाता है, तथा एक सहकारिता-बजट चक्र संपन्न किया जाता है; सिंगल-कोर फ़ास्ट पैथ में यदि स्थानीय कतार, लंबित टिकट या मूल जगाह में अभी भी कार्य बचा हो तो सीधे अगले चक्र में प्रवेश किया जाता है, केवल तभी प्रतीक्षा होती है जब तीनों शून्य हों। कोई टाइमर न हो और ड्राइवर `has_dirty_reclaim()` का मान `false` हो तो `None` पास कर अनिश्चित अवरोधन होता है, अन्यथा निकटतम डेडलाइन के अनुसार सीमित प्रतीक्षा की जाती है। स्थानीय खाली-कतार का निर्णय केवल लंबाई-गणना पढ़ता है, रेडी रिंग का स्कैन नहीं करता। स्वयं-संचालित future के भीतर पुनःप्रवेश करने पर तुरंत त्रुटि उत्पन्न होती है।
- `Clock` और `LocalSpawn` लागू करता है; डिस्ट्रक्शन निश्चित क्रम में सिग्नल बंद करता है, टास्क रद्द करता है, वर्कर थ्रेड जॉइन करता है और ड्राइवर रिलीज़ करता है।

`SystemClock` `Instant` को मूलबिंदु मानता है, इसका पठन मोनोटोनिक नैनोसेकंड में होता है और सिस्टम स्लीप का समय इसमें शामिल नहीं होता।

### कोर कॉन्टेक्स्ट और टास्क

`CoreContext` रेडी क्यू, सक्रिय टास्क तालिका, टाइमर व्हील, क्रॉस-कोर टिकट इनबॉक्स और ब्लॉकिंग पूल रखता है।

- `new`, `with_now_ns`: शून्य या दिए गए पठन से बनाते हैं।
- `enter`: गार्ड के डिस्ट्रक्ट होने तक कॉन्टेक्स्ट में प्रवेश करता है; `spawn` टास्क स्पॉन करता है।
- `drive_budget`, `drive_until_idle`, `drain_remote`: कोऑपरेटिव बजट का एक राउंड चलाना, निष्क्रिय होने तक चलाना, या केवल रिमोट टिकट संसाधित करना।
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: टाइमलाइन आगे बढ़ाने और उसे क्वेरी करने के लिए।
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`।

`ReadyQueue` शून्य-आवंटन रेडी क्यू है, जो `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` और लंबाई क्वेरी प्रदान करती है; `drive_budget` `DriveStat { polled, has_more }` लौटाता है। इसकी निश्चित संरचना को स्थिरांक `L1_RING_CAP`, `LIFO_STREAK_MAX` और `COOP_BUDGET` बताते हैं।

`spawn_local` और `try_spawn_local` वर्तमान में प्रवेश किए गए कॉन्टेक्स्ट में टास्क स्पॉन करते हैं, `yield_now` एक बार यील्ड करता है और पुनःक्रमण FIFO छोर पर करता है। `RawTask` और `LocalWakeHandle` टास्क-स्तरीय शेड्यूलिंग, रद्दीकरण, वेकअप और जॉइन प्रदान करते हैं; `TaskSched` टास्क के साथ रहने वाला शेड्यूलर कॉन्ट्रैक्ट है, `TaskHdr` निश्चित 56-बाइट टास्क हेडर है, और `current_owner_id` वर्तमान थ्रेड का स्वामी ID लौटाता है।

`JoinHandle<T>` `Future<Output = io::Result<T>>` लागू करता है और `is_finished`, `cancel`, `detach` तथा `abort` प्रदान करता है। `JoinResultExt` परिणाम पर `exec_error`, `is_cancelled`, `is_panicked` और `unwrap_or_cancel` देता है, जिससे रद्दीकरण और पैनिक को अलग-अलग संभाला जा सके।

### टाइमिंग

`TimerWheel` चार-स्तरीय बिटमैप टाइमर व्हील है; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` इसे लगाना, हटाना, आगे बढ़ाना और क्वेरी करना कवर करते हैं; `TOTAL_SLOT`, `WHEEL_SPAN` और `NS_PER_TICK` इसके निश्चित टिक-विन्यास को बताते हैं।

`sleep` और `sleep_until` एम्बेडेड `TimerNode` वाला `Sleep` लौटाते हैं और मेमोरी आवंटित नहीं करते; `timeout` और `timeout_at` `Timeout<F>` लौटाते हैं, और टाइमआउट पर `Elapsed` रिपोर्ट करते हैं; `interval` `Interval` लौटाता है, `tick` आवधि के अनुसार आगे बढ़ता है और बैकलॉग में जमा टिक छोड़ देता है। `Deadline` `Instant` या नैनोसेकंड पठन स्वीकार करता है।

`register_reclaim`, `try_register_reclaim` और `unregister_reclaim` प्रवेश किए गए कॉन्टेक्स्ट के 1 Hz रिक्लेम हुक प्रबंधित करते हैं, जिनकी आवधि `RECLAIM_INTERVAL_NS` है; `TimerStat { fired, reclaimed }` एक advance में फायर हुए नोड और निष्पादित हुक की संख्या बताता है।

### ब्लॉकिंग पूल

`BlockingPool` पहले `spawn` पर ही पहला वर्कर थ्रेड बनाता है, और `idle_timeout` से अधिक निष्क्रिय रहने वाले थ्रेड स्वयं बाहर निकल जाते हैं।

- `new`, `with_wake`: लूप वेकअप स्रोत के बिना या उसके साथ बनाते हैं।
- `spawn`: क्लोजर सबमिट करता है और `BlockingHandle<R>` लौटाता है।
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: काउंट देखना या पूल बंद करना।
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: डिफ़ॉल्ट सीमा `DEFAULT_MAX_THREAD`, डिफ़ॉल्ट निष्क्रियता समय `DEFAULT_IDLE_TIMEOUT`।
- `BlockingHandle` `Future<Output = io::Result<R>>` लागू करता है और `is_finished`, `cancel` तथा `abort` प्रदान करता है; हैंडल ड्रॉप करते ही टास्क रद्द हो जाता है।
- `spawn_blocking` और `try_spawn_blocking`: वर्तमान में प्रवेश किए गए कॉन्टेक्स्ट में क्लोजर सबमिट करते हैं।

### क्रॉस-कोर वेकअप और त्रुटियां

`WakeDrainQueue` स्वामी थ्रेड-साइड टिकट इनबॉक्स है, `set_remote_wake` लूप वेकअप स्रोत स्थापित करता है; `WakeReturn` रिमोट थ्रेड को दिया जाने वाला प्रोड्यूसर हैंडल है; `WakerRef` बॉरो किया गया ऐसा वेकर है जो काउंट नहीं बढ़ाता।

प्रत्येक कोर कॉन्टेक्स्ट का इनबॉक्स स्वामी थ्रेड और कॉन्टेक्स्ट संख्या के साथ शार्डेड रजिस्ट्री में पंजीकृत होता है, और टास्क के टिकट वापस भेजने पर ही संख्या के अनुसार प्रोड्यूसर हैंडल लिया जाता है। इनबॉक्स बंद होने पर ही इसका पंजीकरण हटाया जाता है, और देर से आए टिकट प्रेषक द्वारा वहीं रिलीज़ कर दिए जाते हैं।

`ExecError` टास्क रद्द होना, टास्क पैनिक, एक्ज़िक्यूटर का न होना और एक्ज़िक्यूटर का बंद होना अलग-अलग बताता है, और इसे `std::io::Error` में बदला जा सकता है।
