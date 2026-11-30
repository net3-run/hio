[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio-ийн нэг цөмийн диспетчерийн цөм. Нэг ОС-ын хөргүүр нэг гүйцэтгэх цөмийг дангаар эзэлдэг; үүрэг, бэлэн дараалал, хугацааны галзуурга, саатах баа бүгд тухайн хөргүүрийн эзэмшлийн хэвээр, диспетчерийн хурдацтай замыг түлхүүрлэхгүй, атомын заавар хэрэглэхгүй.

Дээд давхаргад гурь зүйлийг олгодог: үүрэг үүсгэж сүүтлэх, хугацааны хязгаараар үүрэг сүүтлэх, саатах дуудлагыг цөмөөр гадуухан хөргүүрт шилжүүлэх. Гүйцэлтэйгүйн үйл явдлыг дуудагчийн драйвер дамжуулдаг тул ижил цөм бүхнийг бодит платформын драйверээр хэрэглэх боломжтой, мөн цэвэр санаачлалд суурилсан тогтоогдсон тестын арын зүгээр хэрэглэх боломжтой.

## Үндсэн онцлогууд

- Төлбөртэй цээвэр тоолуур: 56 байтын үүрэгийн толгой эзэн хөргүүр хэрэглэгдэхдээ хэвийн тоолуур ашиглах ба зөвхөн цөм хооронд хуулбарласан сүүтлэгч л хол талын тоолуур хэрэглэдэг; үндэсний сүүтлэл, хуулбарлалт, чөлөөлөл бүгд хэвийн уншилт-бичлэл юм.
- Үүрэг цээвэр хадгалдаггүй: цөмийн контекстээр үүсгэсэн үүрэг зөвхөн хамаарах хөргүүр ба контекстийн дугарыг бүртгэдэг; үүсгэлт ба чөлөөлөлт бүр цээвэр тоолуур нэг удааг хэмнэдэг; бичлэх хайрц нь зөвхөн билет буцварт нэвтэрхэд л дугаргаар хайж олох юм.
- Цээвэрлэлтгүй бэлэн дараалал: 2 KB тогтмол цагираг нэгдүгээр түвшний кэшэд тоглогддог, мөн сүүлийн сүүтлэлийн хоол болон үүрэгийн толгойн хэсгийг хайршсан оролцоотой галт өөр дараалалтай. Цэцгэлэлт буусаан дараа дараалал тогтмол эзлэлтэд буцна.
- Тогтмол хугацаатай хугацаа тоолол: дөрвөн түвшний 64 хоолны бит-зургийн хугацааны галзуурга нийт 4 KB эзэлдэг, дараагийн хугацааны хязгаарыг бит-зургийн эргүүлэлт болон эцсийн нулилын тоолуураар нэг удааг олддог, хоосон хоолнуудыг бүгдийг нь хөндлөн давхцана.
- Хуранхуй санаачлалын буцаалт: 1 Hz буцаалтын зүүлгүүр хугацааны эргэлтээр урагшиж, хоолын хүснэгт, буферын баа эсвэл драйвер нь түүгээр хуранхуй физик санаачлалыг буцааж өгөх боломжтой, тусгай тоолох үүрэг хэрэггүй.
- Хөөхөн эхлэх саатах баа: анхны саатах үүрэг л ажилчин хөргүүр үүсгэдэг, хуранхуй хугацаа хэтэрсэн дараа хөргүүр өөрөө гардаг, саатах чадварыг хэрэглээгүй цөмд хөргүүр үлдэхгүй.
- Эртэмтэй хаалт: гүйцэтгэгч эхлээд үндсэн сүүтлэлийг хаана, дараа нь идэвхтэй үүргийг цуцалж, хугацааны галзуургыг цэвэрлэж, ажилчин хөргүүрүүдийг нэгтгэнэ, эцэст нь драйвери чөлөөлнө; хоцрогдсон сүүтлэл зөвхөн хаалттай мэдэгдэлд тохиолдох юм.

## Файлын бүтэц

| Файл                    | Агуулга                                                                                                 |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Пакетын ерөнхий танилцуулга болон нийтэд нээлттэй интерфейсний экспорт.                                 |
| `src/task.rs`           | Үүрэгийн толгой, төлбөртэй цээвэр тоолуур, төлөв механизм ба үндсэн үүрэгийн хүрээс.                    |
| `src/waker.rs`          | Хоёр замын сүүтлэлийн хүснэгт, зээлэх сүүтлэгч ба цөм хоорондын билет бичлэх хайрц.                     |
| `src/queue.rs`          | Бэлэн цагираг, галт өөр дараалал, хамтарсан төсөв ба цөмийн контекст.                                   |
| `src/timer.rs`          | Хугацааны галзуурга, унтарал болон хугацаа хэтэрхийн анхдагч зарчим, үет хугацаа ба буцаалтын зүүлгүүр. |
| `src/blocking.rs`       | Хэрэгтэй үед үүсгэж, хуранхуй үед гарах саатах хөргүүрийн баа.                                          |
| `src/exec.rs`           | Гүйцэтгэгчийн эргэлт, систем цаг ба хаалтын дараалал.                                                   |
| `src/join.rs`           | Үүрэгийн холбоо хүрээс ба үр дүний өргөтгөл.                                                            |
| `src/error.rs`          | Үүрэгийн амжилтгүй шалтгаан.                                                                            |
| `examples/exec_loop.rs` | Бүрэн демонстраци: үүрэг үүсгэлт, гүйлгэлт, хугацаа тоолол, саатах болон хаах үед цэвэрлэгээ.           |

## Хэрэглээ болон интерфейс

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

Бүрэн демонстраци `examples/exec_loop.rs`-д оршино, тогтоогдсон тестын арын зүгээр ажиллана.

## Интерфейс

### Гүйцэтгэгч

`Executor<D, C = SystemClock>` нь нэг цөмийн контекстийг нэг драйвэртэй холбож өгнө.

- `new`, `with_driver_clock`, `with_clock`: харгалзан систем цаг, драйверийн өөрийн цаг эсвэл аливаа цагаар үүсгэнэ.
- `driver`, `ctx`, `local_wake`, `enter`: драйвер, цөмийн контекст, эргэлтийн сүүтлэлийн хүрээс авах эсвэл контекстэд нэвтрэх.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: үүрэг үүсгэх, саатах замыг илгээх, баа үүсгэхийн өмнө түүний тохиргоо тохируулах.
- `register_reclaim`, `unregister_reclaim`: 1 Hz буцаалтын зүүлгүүр нэмэх, хасгах.
- `block_on`：гөлөг future-г ажиллуулна. Шилжүүр бүрт эхлээд цөм хоорондын хептийг хазайж, хугацааны гогцоо болон огцролын хэмийг шилжүүлж, нийтлэг эдийн засгийн нэг ээлжийг гүйцэтгэнэ; нэг цөмийн хурдан зам нь орон нутгийн дараалал, хүлээлдэг хепти эсвэл гөлөг гүйдэлд ажил үлдэж байвал дараагийн ээлж рүү шууд шилжинэ, гурван хэрэг бүгд хоосон үед л хүлээнэ. Таймер байхгүйгээр удирдлагын `has_dirty_reclaim()` худал байвал `None`-р дуусгалгүйгт блок болно, мөнгүй бол хамгийн ойрын хугацаагаар хязгаарлагдмал хүлээлт хийнэ. Орон нутгийн хоосон дарааллын шалгалт нь зөвхөн урт тооллыг уншдаг, бэлэн гогцоо (ready ring)-г скан хийхгүй. Өөрийн удирдсан future-ийн дотор дахин орох нь шууд алдаа гаргана.
- `Clock` ба `LocalSpawn`-ийг хангаж, устгахдаа тогтмол дарааллаар мэдэгдлийг хааж, үүргийг цуцаж, ажилчин хөргүүрүүдийг нэгтгэж, драйвери чөлөөлнө.

`SystemClock` нь `Instant`-ийг эхлэл хэрэглэх, уншлага нь нэг чиглэлт нано-секунд, системийн хэсгээ унах хугацааг хасжээ.

### Цөмийн контекст ба үүрэг

`CoreContext` нь бэлэн дараалал, идэвхтэй үүргийн хүснэгт, хугацааны галзуурга, цөм хоорондын билет бичлэх хайрц, саатах бааг хадгална.

- `new`, `with_now_ns`: тэгээс эсвэл өгөгдсөн унагаас үүсгэнэ.
- `enter`: хамгаалагч устгагдах хүртэл контекстэд нэвтрэх; `spawn` нь үүрэг үүсгэнэ.
- `drive_budget`, `drive_until_idle`, `drain_remote`: нэг эргэлтийн хамтарсан төсөв гүйцэтгэх, хуранхуй хүртэл ажиллуулах, эсвэл зөвхөн хол талын бичлэгийг боловсруулах.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: хугацааны шугамыг урагшуулж, асуух.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` нь цээвэрлэлтгүй бэлэн дараалал бөгөөд `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` болон уртаа асуухыг олгодог; `drive_budget` нь `DriveStat { polled, has_more }` буцаана. Тогтмол хэв маягийг `L1_RING_CAP`, `LIFO_STREAK_MAX` ба `COOP_BUDGET` тогтмолуудаар тодорхойлдог.

`spawn_local` ба `try_spawn_local` нь одоо нэвтэрсэн контекстэд үүрэг үүсгэнэ, `yield_now` нь нэг удааг гүйлгэж, дахин эрэмбэхийг FIFO талд шилжүүлнэ. `RawTask` ба `LocalWakeHandle` нь үүрэгийн түвшний диспетчерлэлт, цуцлалт, сүүтлэлт ба холболтыг олгодог; `TaskSched` нь үүрэгийн авч яваа диспетчерийн гэрээ, `TaskHdr` нь тогтмол 56 байтын үүрэгийн толгой, `current_owner_id` нь одоо хэрэглэгч хөргүүрийн эзэн дугарыг буцаана.

`JoinHandle<T>` нь `Future<Output = io::Result<T>>`-ийг хангаж, `is_finished`, `cancel`, `detach` ба `abort`-ийг олгодог. `JoinResultExt` нь үр дүнд `exec_error`, `is_cancelled`, `is_panicked` ба `unwrap_or_cancel`-ийг олгож, цуцлалт болон галбаарыг ялгаж боловсруулах боломжийг олгоно.

### Хугацаа тоолол

`TimerWheel` нь дөрвөн түвшний бит-зургийн хугацааны галзуурга бөгөөд `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` нь суулгаж, цуцаж, урагшуулж, асуухыг хамарна; `TOTAL_SLOT`, `WHEEL_SPAN` ба `NS_PER_TICK` нь түүний тогтмол хэмжигдэхүүнийг тодорхойлдог.

`sleep` ба `sleep_until` нь дотор нь `TimerNode` багтсан `Sleep`-ийг буцааж, санаачлал хуваахгүй; `timeout` ба `timeout_at` нь `Timeout<F>`-ийг буцааж, хугацаа хэтэрхийд `Elapsed`-ийг мэдэгдэнэ; `interval` нь `Interval`-ийг буцааж, `tick` нь үеийн дарааллаар урагшиж, босч буй тактуудыг давхцана. `Deadline` нь `Instant` эсвэл нано-секунд унагыг хүлээгчээ.

`register_reclaim`, `try_register_reclaim` ба `unregister_reclaim` нь контекстэд нэвтэрсэн 1 Hz буцаалтын зүүлгүүрийг удирдана, үе нь `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` нь нэг эргэлтийн урагшлахад эргэсэн нодын тоо болон гүйцэтгэсэн зүүлгүүрийн тоог мэдэгдэнэ.

### Саатах баа

`BlockingPool` нь анхны `spawn`-д л анхны ажилчин хөргүүр үүсгэнэ, `idle_timeout`-аас хэтэрхий хуранхуй хөргүүр өөрөө гарна.

- `new`, `with_wake`: эргэлтийн сүүтлэх эх сурвалгүй эсвэл бүхийгээр үүсгэнэ.
- `spawn`: замыг илгээж `BlockingHandle<R>`-ийг буцаана.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: тоолуурыг ажиглах эсвэл бааг хаах.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: тогтмол дээд хязгаар `DEFAULT_MAX_THREAD`, тогтмол хуранхуй `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` нь `Future<Output = io::Result<R>>`-ийг хангаж, `is_finished`, `cancel` ба `abort`-ийг олгодог, хүрээсийг түлхэхэд үүрэг цуцлагдана.
- `spawn_blocking` ба `try_spawn_blocking`: одоо нэвтэрсэн контекстэд замыг илгээх.

### Цөм хоорондын сүүтлэлт болон алдаа

`WakeDrainQueue` нь эзэн хөргүүрийн талын билет бичлэх хайрц бөгөөд `set_remote_wake` нь эргэлтийн сүүтлэх эх сурвалгийг суулгана; `WakeReturn` нь хол талын хөргүүрт өгөх үйлдвэрлэгчийн хүрээс; `WakerRef` нь зээлэх бөгөөд тоолуурыг нэмэгдүүлдэггүй сүүтлэгч.

Цөм бүрийн контекстийн бичлэх хайрц нь эзэн хөргүүр ба контекстийн дугараар ширхэг бүртгэлд бүртгэгддэг, үүрэг билет буцварт нэвтэрхэд л дугаргаар үйлдвэрлэгчийн хүрээсийг авна. Бичлэх хайрц хаахад л бүртгэл цуцлагдана, хоцрогдсон бичлэгийг илгээгч тухайн газардаа чөлөөлнө.

`ExecError` нь үүрэгийн цуцлалт, үүрэгийн галбаар, гүйцэтгэгчгүй байдал болон гүйцэтгэгч хаалттай байдаг гэдгийг ялгаж, `std::io::Error` руу хөрвүүлэх боломжтой.
