[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

เคอร์เนล scheduling แบบ single-core ของ hio เทรด OS เดียวครอบครอง core การประมวลผลหนึ่งตัวแบบเอกสิทธิ์ งาน คิวพร้อมใช้ วงล้อเวลา และพูลบล็อก ทั้งหมดอยู่ใต้การครอบครองของเทรดนั้น เส้นทางร้อนของการ scheduling ไม่ใช้ lock และไม่ emit คำสั่ง atomic

ส่วนบนได้รับสามสิ่งจากเคอร์เนล: สร้างและปลุกงาน, ปลุกงานตาม deadline, ส่งการเรียกบล็อกให้เทรดนอกเคอร์เนล เหตุการณ์เสร็จสมบูรณ์ถูกป้อนโดย driver ของผู้เรียก จึงทำให้เคอร์เนลตัวเดียวกันทำงานได้ทั้งบน driver ของแพลตฟอร์มจริงและบน backend ทดสอบแบบ deterministic ในหน่วยความจำล้วน ๆ

## จุดเด่นหลัก

- การนับ reference แบบมี bias: หัวงานขนาด 56 ไบต์ใช้การนับธรรมดาในเทรดเจ้าของ มีเพียง waker ที่ clone ข้าม core เท่านั้นที่ใช้การนับแบบ remote การปลุกในเครื่อง การ clone และการปล่อยล้วนเป็นการอ่าน/เขียนธรรมดา
- งานไม่ถือ reference: งานที่เกิดจาก core context บันทึกเฉพาะเทรดเจ้าของและ ID context ทำให้ลดการนับ reference ลงหนึ่งครั้งตอนสร้างและหนึ่งครั้งตอนปล่อย inbox จะค้นตาม ID เมื่อ ticket ไหลกลับถึงเท่านั้น
- คิวพร้อมใช้แบบ zero-allocation: ring ขนาด 2 KB ค้างอยู่บน L1 cache ตลอด พร้อมสล็อตปลุกล่าสุดหนึ่งตัวและ链表 overflow แบบ intrusive ที่รีใช้ฟิลด์จากหัวงาน เมื่อจุดสูงสุดผ่านพ้น คิวจะกลับสู่ขนาดใช้พื้นที่ที่คงที่
- การตั้งเวลาแบบเวลาคงที่: วงล้อเวลาแบบ bitmap 4 ระดับ 64 สล็อต ใช้พื้นที่รวม 4 KB deadline ถัดไปคำนวณได้ครั้งเดียวจากการหมุน bitmap และ trailing-zero count สล็อตว่างทั้งหมดถูกข้าม
- การกู้คืนหน่วยความจำว่าง: hook กู้คืน 1 Hz เดินหน้าพร้อมกับลูป ตารางสล็อต buffer pool หรือ driver ใช้ช่องทางนี้คืนหน่วยความจำกายภาพที่ว่างได้ โดยไม่ต้องมีงานตั้งเวลาเฉพาะทาง
- พูลบล็อกแบบ lazy-start: งานบล็อกตัวแรกเท่านั้นที่สร้างเทรดคนงาน เมื่อ idle เกิน timeout เทรดจะออกด้วยตัวเอง core ที่ไม่ใช้ความสามารถบล็อกจะไม่เหลือเทรดค้างอยู่
- การปิดแบบมีลำดับ: executor ปิดการปลุกรากก่อน จากนั้นยกเลิกงานที่ active ล้างวงล้อเวลา join เทรดคนงาน และสุดท้ายจึงปล่อย driver การปลุกที่มาสายจะพบเพียงสัญญาณที่ปิดแล้วเท่านั้น

## โครงสร้างไฟล์

| ไฟล์                    | เนื้อหา                                                                |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | ภาพรวมระดับ package และการส่งออก interface สาธารณะ                     |
| `src/task.rs`           | หัวงาน, การนับ reference แบบ bias, state machine และ handle งานแบบ raw |
| `src/waker.rs`          | ตารางปลุกสองเส้นทาง, waker แบบ borrow และ inbox ticket ข้าม core       |
| `src/queue.rs`          | Ring พร้อมใช้, 链表 overflow, budget แบบ cooperative และ core context  |
| `src/timer.rs`          | วงล้อเวลา, primitive sleep กับ timeout, การตั้งเวลารอบ และ hook กู้คืน |
| `src/blocking.rs`       | พูลเทรดบล็อกที่สร้างตามต้องการและออกเมื่อ idle                         |
| `src/exec.rs`           | ลูป executor, นาฬิกา system และลำดับการปิด                             |
| `src/join.rs`           | Handle เชื่อมงานและการขยาย result                                      |
| `src/error.rs`          | สาเหตุความล้มเหลวของงาน                                                |
| `examples/exec_loop.rs` | การสาธิตครบถ้วน: สร้างงาน, yield, ตั้งเวลา, บล็อก และการล้างตอนปิด     |

## การใช้งานและ interface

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

ดูการสาธิตแบบครบถ้วนที่ `examples/exec_loop.rs` ทำงานบน backend ทดสอบแบบ deterministic

## Interface

### Executor

`Executor<D, C = SystemClock>` จับคู่ core context หนึ่งตัวเข้ากับ driver หนึ่งตัว

- `new`, `with_driver_clock`, `with_clock`: สร้างด้วยนาฬิกา system, นาฬิกาของ driver เอง หรือนาฬิกาใด ๆ ตามลำดับ
- `driver`, `ctx`, `local_wake`, `enter`: เรียกคืน driver, core context, handle ปลุกแบบลูป หรือเข้า context
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: สร้างงาน, ส่ง closure แบบบล็อก, หรือตั้งค่าก่อนสร้างพูล
- `register_reclaim`, `unregister_reclaim`: เพิ่ม/ลบ hook กู้คืน 1 Hz
- `block_on`: ขับเคลื่อน root future ในแต่ละรอบจะล้าง ticket ข้ามคอร์ก่อน เลื่อน timing wheel และจังหวะการ reclaim จากนั้นดำเนินการตาม cooperative budget หนึ่งรอบ fast path แบบคอร์เดียวจะเข้าสู่รอบถัดไปทันทีหากยังมีงานในคิวภายในเครื่อง ticket ที่รอดำเนินการ หรือ root wakeup และจะรอเมื่อทั้งสามส่วนว่างเท่านั้น เมื่อไม่มี timer และ `has_dirty_reclaim()` ของตัวขับเคลื่อนคืนค่าเท็จ จะส่ง `None` เพื่อบล็อกโดยไม่จำกัดเวลา มิฉะนั้นจะรอแบบมีขอบเขตตามเดดไลน์ที่ใกล้ที่สุด การตรวจสอบว่าคิวภายในเครื่องว่างจะอ่านเฉพาะตัวนับความยาว โดยไม่สแกน ready ring การ re-enter ภายใน future ที่ตัวเองขับเคลื่อนจะรายงานข้อผิดพลาดทันที
- implement `Clock` และ `LocalSpawn`; destructor ปิดสัญญาณ, ยกเลิกงาน, join เทรดคนงาน และปล่อย driver ตามลำดับคงที่

`SystemClock` ใช้ `Instant` เป็นจุดเริ่มต้น ค่าอ่านเป็นนาโนวินาทีแบบ monotonic ไม่รวมเวลา sleep ของระบบ

### Core Context และ Task

`CoreContext` ครอบครองคิวพร้อมใช้, ตารางงาน active, วงล้อเวลา, inbox ticket ข้าม core และพูลบล็อก

- `new`, `with_now_ns`: สร้างจากศูนย์หรือจากค่าอ่านที่กำหนด
- `enter`: เข้า context จนกว่า guard จะถูกทำลาย; `spawn` สร้างงาน
- `drive_budget`, `drive_until_idle`, `drain_remote`: ทำงาน budget หนึ่งรอบ, ทำงานจน idle, หรือจัดการเฉพาะ ticket แบบ remote
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: ล่วงหน้าและสอบถาม timeline
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`

`ReadyQueue` คือคิวพร้อมใช้แบบ zero-allocation ให้ `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` และการตรวจสอบความยาว; `drive_budget` คืนค่า `DriveStat { polled, has_more }` รูปร่างคงที่อธิบายด้วยค่าคงที่ `L1_RING_CAP`, `LIFO_STREAK_MAX` และ `COOP_BUDGET`

`spawn_local` และ `try_spawn_local` สร้างงานเข้า context ที่กำลังเข้าอยู่, `yield_now` ย้ายสิทธิ์หนึ่งครั้งและให้ FIFO จัดการการเรียงใหม่ `RawTask` และ `LocalWakeHandle` ให้ scheduling, การยกเลิก, การปลุก และการ join ระดับงาน; `TaskSched` คือสัญญา scheduler ที่งานพกไป, `TaskHdr` คือหัวงานขนาด 56 ไบต์คงที่, `current_owner_id` คืนค่า owner ID ของเทรดปัจจุบัน

`JoinHandle<T>` implement `Future<Output = io::Result<T>>` ให้ `is_finished`, `cancel`, `detach` และ `abort` `JoinResultExt` ให้ `exec_error`, `is_cancelled`, `is_panicked` และ `unwrap_or_cancel` บน result ทำให้แยกการจัดการ cancel กับ panic ได้

### การตั้งเวลา

`TimerWheel` เป็นวงล้อเวลาแบบ bitmap 4 ระดับ `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` ครอบคลุมการติดตั้ง, ถอน, ล่วงหน้า และการสอบถาม; `TOTAL_SLOT`, `WHEEL_SPAN` และ `NS_PER_TICK` อธิบายสเกลคงที่ของมัน

`sleep` และ `sleep_until` คืนค่า `Sleep` ที่ฝัง `TimerNode` ไว้ในตัวเอง ไม่ allocate หน่วยความจำ; `timeout` และ `timeout_at` คืนค่า `Timeout<F>`, เมื่อ timeout จะรายงาน `Elapsed`; `interval` คืนค่า `Interval`, `tick` ล่วงหน้าตามรอบและข้ามจังหวะที่ค้างอยู่ `Deadline` รับ `Instant` หรือค่าอ่านเป็นนาโนวินาที

`register_reclaim`, `try_register_reclaim` และ `unregister_reclaim` จัดการ hook กู้คืน 1 Hz ที่เข้า context รอบคือ `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` รายงานจำนวนโหนดที่ถูก trigger ในหนึ่งรอบการล่วงหน้าและจำนวน hook ที่ถูกเรียก

### พูลบล็อก

`BlockingPool` สร้างเทรดคนงานตัวแรกก็ต่อเมื่อ `spawn` ครั้งแรก เทรดที่ idle เกิน `idle_timeout` จะออกด้วยตัวเอง

- `new`, `with_wake`: สร้างโดยไม่มีหรือมีแหล่งปลุกแบบลูป
- `spawn`: ส่ง closure และคืนค่า `BlockingHandle<R>`
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: ตรวจสอบตัวนับหรือปิดพูล
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: ค่าสูงสุดโดยค่าเริ่มต้นคือ `DEFAULT_MAX_THREAD`, idle โดยค่าเริ่มต้นคือ `DEFAULT_IDLE_TIMEOUT`
- `BlockingHandle` implement `Future<Output = io::Result<R>>` ให้ `is_finished`, `cancel` และ `abort`, การทิ้ง handle เท่ากับยกเลิกงาน
- `spawn_blocking` และ `try_spawn_blocking`: ส่ง closure เข้า context ที่กำลังเข้าอยู่

### การปลุกข้าม core และ Error

`WakeDrainQueue` คือ inbox ticket ฝั่งเทรดเจ้าของ, `set_remote_wake` ติดตั้งแหล่งปลุกแบบลูป; `WakeReturn` คือ handle ผู้ผลิตที่ส่งให้เทรดฝั่ง remote; `WakerRef` คือ waker แบบ borrow ที่ไม่เพิ่มการนับ

inbox ของ core context แต่ละตัวถูกบันทึกใน sharded registry ด้วยเทรดเจ้าของและ ID context เมื่อ ticket ของงานไหลกลับถึงจะค้นตาม ID เพื่อรับ handle ผู้ผลิต inbox ถอนบันทึกก็ต่อเมื่อปิด ticket ที่มาสายจะถูกปล่อยโดยผู้ส่งที่จุดนั้น

`ExecError` แยกแยะการยกเลิกงาน, panic ของงาน, ขาด executor และ executor ปิดแล้ว และแปลงเป็น `std::io::Error` ได้
