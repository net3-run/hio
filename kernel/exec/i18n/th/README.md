# hio_exec

เคอร์เนลจัดตารางคอร์เดียวของ hio — เธรดระบบปฏิบัติการหนึ่งตัวผูกครองคอร์ execution ตัวหนึ่ง ภารกิจ คิวพร้อมทำงาน ล้อเวลา และโพลล์บล็อกกิ้งทั้งหมดเป็นของเธรดนั้น hot path ของการจัดตารางไร้ล็อก ไร้คำสั่งอะตอมมิก

ส่วนบนได้รับสามสิ่งจากเคอร์เนล: สร้างและปลุกงาน, ปลุกงานตาม deadline, ส่งการเรียกบล็อกให้เทรดนอกเคอร์เนล เหตุการณ์เสร็จสมบูรณ์ถูกป้อนโดย driver ของผู้เรียก จึงทำให้เคอร์เนลตัวเดียวกันทำงานได้ทั้งบน driver ของแพลตฟอร์มจริงและบน backend ทดสอบแบบ deterministic ในหน่วยความจำล้วน ๆ

## การประเมินประสิทธิภาพ

${ ./bench.md }

## จุดเด่นหลัก

- การนับ reference แบบมี bias: หัวงานขนาด 56 ไบต์ใช้การนับธรรมดาในเทรดเจ้าของ มีเพียง waker ที่ clone ข้าม core เท่านั้นที่ใช้การนับแบบ remote การปลุกในเครื่อง การ clone และการปล่อยล้วนเป็นการอ่าน/เขียนธรรมดา
- สล็อตภารกิจแบบแบ่งเพจ: ขนาด 5 ระดับตั้งแต่ 128 ถึง 2048 ไบต์ จัดแนว 16 ไบต์ ตัดจากเพจ 16 KiB แต่ละคอร์แคชบล็อกว่าง; hot path ของ spawn และเสร็จไม่งอคำสั่งอะตอมมิก; ที่อยู่คงที่ตลอดอายุภารกิจ; เมื่อคืนบล็อกทั้งเพจแล้ว เพจถูกส่งคืนสู่ตัวจัดสรรระดับระบบทันที; ระดับขนาดที่ไม่ถูกใช้ตลอดจังหวะ 1 Hz หนึ่งรอบก็จะคืนบล็อกแคชสู่เพจ คอร์ว่างจึงไม่กักหน่วยความมายนานเกินไป; future ที่ต้องการจัดแนวเกิน 16 ไบต์จะ fallback ไปที่ heap แยก
- ปลุกรากแบบศูนย์อะตอมมิก: ตัวปลุกของ future ราก `block_on` วางตัวนับอ้างอิงและบิตปลุกในหน่วยความจำปกติของเธรดผู้ครอบครอง; ปลุกท้องถิ่น คลอน และ release ไม่กงอคำสั่งอะตอมมิก; เฉพาะตัวปลุกที่คลอนข้ามเธรดจึงยกระดับเป็น strong ref และแจ้ง loop ผ่านฟิลด์อะตอมมิก; การปลุกข้ามคอร์ออกผ่านสล็อต hook ไร้ล็อกหนึ่งจุด ไม่ต้องล็อกต่อครั้งปลุก; เมื่อ shutdown รอสัญญาณข้ามคอร์ในอากาศหมดก่อน แล้วแปลง reference ท้องถิ่นคงเหลือเป็น strong ref count; ตัวปลุกที่มาล่าช้าถูกเธรดสุดท้ายที่ drop เก็บกู้
- loop เข้าบริบทครั้งเดียว: ตัวดำเนินการเข้า context เพียงครั้งเดียวต่อรอบ; wake ticket การเลื่อนเวลา และการขับเคลื่อนภารกิจ reuse สถานะการเข้าครั้งเดียวกัน; รอบไม่มี timer ล่วง lazy sample นาฬิกาทุก 64 รอบเพื่อ reclaim; loop ว่างหรือ loop ท้องถิ่นล้วนไม่เรียกนาฬิกาทุกroundอีก
- สปิน adaptive ที่ปลุกจากไกลขับเคลื่อน: เฉพาะเมื่อบิลเล็ตไหลกลับข้ามคอร์จริง หรือ future รากสังเกต remote wake เท่านั้น spin budget จึง reset เป็น `SHORT_SPIN_CNT`; spin แต่ละครั้งที่ไม่พบงานจะลดครึ่งหนึ่ง; loop I/O คอร์เดียวล้วนจึง zero spin ก่อน kernel wait แต่ burst จากผู้ผลิตฝั่งไกลยังจับ wake ครั้งถัดมาได้ทัน
- ภารกิจไร้ reference: ภารกิจที่ spawn ผ่าน core context บันทึกเฉพาะ context number inbox pointer และ generation เท่านั้น spawn และ release แต่ละครั้งประหยัด reference count หนึ่งครั้ง; บิลเล็ตข้ามคอร์ส่งตรงเข้า inbox นั้น ไม่ต้องสแกน global registry; inbox reuse ตาม generation บิลเล็ตหมดอายุส่งคืน sender ทำให้ late waker ไม่เขียนเข้า context ใหม่
- คิวพร้อมใช้งานแบบ zero-allocation: วงแหวนคงที่ขนาด 2 KB อยู่ในแคชระดับ 1 อย่างถาวร พร้อมช่อง slot ที่เพิ่งตื่นขึ้นหนึ่งช่อง และลิสต์ล้นแบบ intrusive ที่รีใช้ฟิลด์หัวงาน เมื่อภาวะน้ำท่วมลดลง คิวจะกลับไปใช้พื้นที่คงที่ตามเดิม
- การกำหนดเวลาแบบคงที่: วงล้อเวลาแบบบิตแมป 4 ระดับ 64 ช่องใช้พื้นที่รวม 4 KB เวลาหมดอายุถัดไปคำนวณเพียงครั้งเดียวจากการหมุนบิตแมปและการนับศูนย์ท้าย โดยข้ามช่องว่างทั้งหมด นอกจากนี้ยังมี `TimerSlot` อิสระที่สามารถติดตั้งซ้ำและยกเลิกในที่ได้ `with_tick_ns` สามารถปรับช่วงเวลาเป็น 250 µs หรือ 500 µs โดยโครงสร้าง 4 ระดับ 64 ช่องและการใช้พื้นที่ 4 KB ยังคงเดิม ความยาวช่วงเวลาที่แสดงได้ตลอดรอบจะสั้นลงตามช่วงเวลาที่ปรับ; เวลาหมดอายุระดับย่อยใช้เส้นทางนาโนวินาทีที่แม่นยำ หากยังไม่ถึงเวลาจะไม่เคลื่อนย้ายลิงก์ลิสต์ เมื่อเชื่อมต่อข้ามระดับ ลิงก์ลิสต์ที่หมดอายุทั้งหมดจะถูกจัดสรรใหม่เป็นชุด และภายในช่องเดียวกันยังคงรักษาลำดับ FIFO การยกเลิกเป็นชุดจะคำนวณใหม่เพียงครั้งเดียวหลังจากนำค่าต่ำสุดปัจจุบันออก เพื่อหลีกเลี่ยงการสแกนซ้ำทีละรายการ
- นาฬิกาผนังแบบเฉื่อยและฮุคหลังปลุก: `now_ns` / `now_ms` อ่านค่านาฬิกาแบบมอนอโทนิกที่ผู้ดำเนินการแต่ละรอบแคชไว้ ส่วน `wall_clock_us` / `wall_clock_ms` ใช้การสอบเทียบแบบเฉื่อยเพื่อหลีกเลี่ยงการเรียกใช้ระบบ `clock_gettime` บ่อยครั้ง; `register_wake_hook` อนุญาตให้กลุ่มการเชื่อมต่อหรือเครื่องจักรสถานะลงทะเบียนฟังก์ชันเรียกกลับที่ใช้ทรัพยากรน้อยหลังจากเคอร์เนลปลุกกลับมาได้ตามรุ่น
- การจัดตารางแบบกลุ่มถ่วงน้ำหนัก: กลุ่มจัดตารางเสริมจะเลือกตามเวลาทำงานเสมือนที่ปรับสเกลแล้วน้อยที่สุด การแปลงส่วนแบ่งเปลี่ยนไปใช้ส่วนกลับแบบจุดตรรกยะที่คำนวณไว้ล่วงหน้า โดยใช้การคูณบวกหนึ่งครั้งและการเลื่อนขวาหนึ่งครั้งเพื่อคิดค่าบริการ โดยไม่ต้องทำการหารจำนวนเต็มอีกต่อไป; การสำรวจแต่ละครั้งจะคิดค่าตามความแตกต่างของนาฬิกาผนัง การคิดค่าครั้งเดียวมีขอบเขตบนเป็นการแบ่งเวลาแบบร่วมมือ เวลาที่เธรดของคอร์ถูกแย่งชิงโดยระบบปฏิบัติการจะไม่ถูกนับเข้ากลุ่มที่ถูกแย่งชิง; การบล็อกจริงภายใน poll ก็จะนับเป็นเพียงการแบ่งเวลาหนึ่งครั้งเช่นกัน เนื่องจากมันใช้คอร์ทั้งหมดเพียงผู้เดียว และงานที่บล็อกควรถูกส่งไปยังกลุ่มสำหรับงานบล็อกอยู่แล้ว; คอร์ที่ไม่เคยใช้กลุ่มเสริมจะข้ามการรีเซ็ตขณะว่างไปโดยสิ้นเชิง
- reclaim หน่วยความจำว่าง: hook reclaim 1 Hz เดินตาม loop; slot table buffer pool หรือ driver ใช้คืน physical memory ว่างได้โดยไร้ dedicated timer task; hook เก็บใน dense slot table แบบมี generation; deregister และ check alive เป็น O(1); beat snapshot reuse buffer เดียวกัน stable runtime ไม่ allocate; idle size class ของ task slot table ก็ต่อ hook 1 Hz นี้ด้วย และนับเวลา reclaim ถัดไปเข้า spin ceiling เฉพาะเมื่อมี cached block จริง
- blocking pool แบบ lazy start: สร้าง worker thread ตัวแรกเมื่อมี blocking task ตัวแรก; thread ว่างเกิน timeout แล้ว self exit; คอร์ที่ไม่ใช้ blocking capability ไม่เหลือ thread; ผลส่งกลับผ่าน lock-free single-value channel; ผู้รอ poll ไม่ lock; cancel และ pool close แปลงเป็น error ชัดเจน
- การปิดแบบมีลำดับ: executor ปิดการปลุกรากก่อน จากนั้นยกเลิกงานที่ active ล้างวงล้อเวลา join เทรดคนงาน และสุดท้ายจึงปล่อย driver การปลุกที่มาสายจะพบเพียงสัญญาณที่ปิดแล้วเท่านั้น
- `no_std` + `alloc` สองแนวทาง: ฟีเจอร์ `std` เริ่มต้นจะ provide นาฬิกาแบบระบบ, thread pool แบบ blocking และการแปลง error จาก standard library; เมื่อปิดฟีเจอร์เริ่มต้นแล้ว เคอร์เนลตัวปรับตาราง, time wheel และ inbox ตั๋วจะคอมไพล์ครบถ้วน โดยสถานะท้องถิ่นเปลี่ยนให้ใช้ interface slot แบบรวมเพียงหนึ่งเดียว แพลตฟอร์ม bare-metal สามารถใช้ `register_bare_tls_hook` ลงทะเบียน callback "หมายเลขคอร์ปัจจุบัน + พอยเนอเรอร์ slot ต่อคอร์" เมื่อไม่ได้ลงทะเบียนจะ fallback ไปยัง static slot ในตัวที่คอร์ 0

## โครงสร้างไฟล์

- `src/lib.rs`: ภาพรวมระดับแพ็กเกจและการส่งออกอินเทอร์เฟซสาธารณะ
- `src/task/`: ส่วนหัวของงาน การนับอ้างอิงแบบออฟเซ็ต เครื่องจักรสถานะ และแฮนเดิลงานดิบ
- `src/slab.rs`: แคชช่องงานตามขนาดสำหรับแต่ละคอร์ การแบ่งหน้าขนาด 16 KiB และการรีไซเคิลระดับหน้า
- `src/tls.rs`: ช่องสถานะเฉพาะคอร์แบบรวมศูนย์ สถานะเฉพาะเธรดโฮสต์ และฟังก์ชันเรียกกลับของช่องแบบ bare-metal
- `src/cold_mutex.rs`: การกีดกันสำหรับเส้นทางที่ไม่บ่อย: `Mutex` ของโฮสต์หรือสปินล็อกหนึ่งไบต์แบบ bare-metal
- `src/portable.rs`: การลดระดับเมื่อเกิดแพนิค การสิ้นสุดเมื่อการนับอ้างอิงล้น และการถอยกลับเมื่อต้องปล่อยทรัพยากร
- `src/waker.rs`: ตารางปลุกสองเส้นทาง ตัวปลุกแบบยืม และกล่องรับตั๋วข้ามคอร์
- `src/queue/`: วงแหวนงานที่พร้อม ลิงก์ลิสต์สำหรับกรณีล้น ขอบเขตการใช้งานแบบร่วมมือ และบริบทของคอร์
- `src/timer/`: วงล้อเวลา พริมิตีฟสำหรับการนอนหลับและหมดเวลา การกำหนดเวลาแบบรอบ และฮุคเพื่อรีไซเคิล
- `src/blocking.rs`: กลุ่มเธรดสำหรับงานบล็อกที่สร้างเมื่อจำเป็นและสลายเมื่อว่าง (เฉพาะ `std`)
- `src/exec/`: วงจรของผู้ดำเนินการ นาฬิการะบบ และลำดับการปิด
- `src/join.rs`: แฮนเดิลสำหรับเชื่อมต่องานและการขยายผลลัพธ์
- `src/comb.rs`: `join`, `try_join`, `select` และ `Either` ที่ไม่มีการจัดสรรหน่วยความจำ
- `src/error.rs`: สาเหตุความล้มเหลวของงาน
- `examples/exec_loop.rs`: ตัวอย่างสมบูรณ์: การสร้างงานย่อย การปล่อยทรัพยากร การกำหนดเวลา การบล็อก และการทำความสะอาดเมื่อปิด

## การใช้งานและ interface

```rust
//! ขับเคลื่อน `Executor` บน deterministic mock backend: spawn ภารกิจ
//! yield แบบ cooperative, รอ sleep, interval และ timeout, offload
//! blocking closure, ติดตั้ง 1 Hz reclaim hook, และสาธิตว่าเมื่อ executor ถูก
//! drop ภารกิจพื้นหลังจะถูกล้าง

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// นับจำนวน reclaim beat ที่ได้รับ
struct TickHook {
  /// จำนวน beat ที่ได้รับ
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// ตั้ง flag เมื่อ future ที่ถือมันถูก drop
struct DropProbe {
  /// flag ที่ share กับ main thread
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// ค่าที่สาธิตการเก็บ
struct Summary {
  /// output ของภารกิจที่ spawn อ่านผ่าน `JoinResultExt`
  joined: u32,
  /// output ของภารกิจที่ spawn ผ่าน free entry
  nested: u32,
  /// output ของ blocking closure ที่ offload
  offloaded: u32,
  /// จำนวน reclaim beat ที่ได้รับระหว่าง root future sleep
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
    // งานแบบ derived จะ yield สามครั้งก่อนส่งค่าออก
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // free entry ชี้ไปที่ context ที่เธรดนี้เข้า
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // blocking closure รันนอกคอร์ และส่งผลกลับผ่าน loop
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // หนึ่ง beat ต่อ period จัดการโดย time wheel 4 KB เดียว
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // sleep ชั้นในเกิน deadline ดังนั้น race timeout ก่อน
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // ภารกิจที่ถูก cancel รายงาน cancel ไม่ใช่ค่าคืน
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // เมื่อ mock clock ข้าม period หนึ่งแล้ว 1 Hz hook trigger
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // ภารกิจพื้นหลัง stop ที่นี่; drop executor จะ cancel มัน
    // probe ถูก capture โดย future ดังนั้น ภารกิจที่ไม่ถูก poll ก็ยัง drop มัน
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

`Executor<D, C = SystemClock>` เป็น alias ของ `ExecutorWithClock<D, C>` ภายใต้ `std` ผูก core context หนึ่งตัวกับ driver หนึ่งตัว; bare-metal ไม่มี system clock ดังนั้น `Executor<D, C>` ต้องให้ clock type ชัดเจน; generic struct เดียวรองรับทั้งสอง build loop กับ shutdown order เขียนครั้งเดียว

- `new` `with_driver_clock` `with_clock`: สร้างด้วย system clock driver clock ของตัวมันเอง หรือ clock ใดก็ได้ตามลำดับ; `new` ใช้ได้เฉพาะ `std`
- `driver`, `ctx`, `local_wake`, `enter`: เรียกคืน driver, core context, handle ปลุกแบบลูป หรือเข้า context
- `spawn` `spawn_blocking` `set_blocking_cfg`: spawn ภารกิจ ส่ง blocking closure ตั้ง config ก่อน pool สร้าง; สองอย่างหลังมีเฉพาะ `std`
- `set_poll_budget` `poll_budget`: ติดตั้งหรืออ่าน poll budget; `PollBudget` แบ่งเป็น cooperative task budget กับ user-mode busy poll budget; `from_mode` map `PollMode::BusyPoll` เป็น spin window ไม่เกิน 50 µs; wait strategy อื่นคง interrupt budget
- `register_reclaim`, `unregister_reclaim`: เพิ่ม/ลบ hook กู้คืน 1 Hz
- `block_on`: ขับ root future; แต่ละรอบล้าง cross-core ticket ก่อน เลื่อน time wheel กับ reclaim beat แล้วขับ cooperative budget หนึ่งรอบ; fast path คอร์เดียวเข้ารอบถัดไปทันทีเมื่อ local queue pending ticket หรือ root wake ยังมีงาน; รอเมื่อทั้งสามว่าง; ไม่มี timer และ driver `has_dirty_reclaim()` เป็น false แล้วส่ง `None` รอ block ไม่จำกัด; ไม่อย่างนั้น bounded wait ตาม nearest deadline; เช็ค empty queue ท้องถิ่นอ่าน length count เท่านั้น ไม่สแกน ready ring; รอบที่ time wheel ไม่มี deadline ไม่มี reclaim hook และ driver ไม่ dirty ข้ามการอ่านนาฬิกา ค่าคงที่ตำแหน่งเลื่อนครั้งหลัง; relative deadline กับ periodic beat ที่ติดทีหลัง refresh ค่าเดิมด้วยนาฬิกา ก่อน resolve เป็น absolute time; re-enter ใน future ที่ driver ตัวเองจะ error ทันที
- implement `Clock` และ `LocalSpawn`; destructor ปิดสัญญาณ, ยกเลิกงาน, join เทรดคนงาน และปล่อย driver ตามลำดับคงที่

`SystemClock` ใช้ `Instant` เป็น origin ค่าเป็น monotonic นาโนวินาที ตัด system sleep time มีเฉพาะ `std`; bare-metal ผู้เรียกส่ง `Clock` ของตัวเองผ่าน `with_clock`

### Core Context และ Task

`CoreContext` ครอบครองคิวพร้อมใช้, ตารางงาน active, วงล้อเวลา, inbox ticket ข้าม core และพูลบล็อก

- `new`, `with_now_ns`: สร้างจากศูนย์หรือจากค่าอ่านที่กำหนด
- `enter`: เข้า context จนกว่า guard จะถูกทำลาย; `spawn` สร้างงาน
- `drive_budget`, `drive_until_idle`, `drain_remote`: ทำงาน budget หนึ่งรอบ, ทำงานจน idle, หรือจัดการเฉพาะ ticket แบบ remote
- `advance_time` `now_ns` `next_deadline_ns` `next_wakeup_ns` `set_clock_anchor`: เลื่อนและ query timeline; `next_deadline_ns` อ่าน cache ที่ refresh ทุกครั้ง arm disarm และ advance, query ไม่ borrow time wheel
- `next_slab_reclaim_ns`: 1 Hz beat ถัดไปของ task slot idle reclaim, คืนเฉพาะเมื่อมี cached block
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` มีอยู่เฉพาะภายใต้ `std` เท่านั้น

คิวงานที่พร้อมขับเคลื่อนโดย `CoreContext::drive_budget` และ `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` และ `clear` เป็นรายละเอียดโครงสร้างภายในของ crate `drive_budget` คืนค่า `DriveStat { polled, has_more }` `COOP_BUDGET` เป็นขอบเขตการใช้งานแบบร่วมมือที่เปิดเผย; ความจุของวงแหวน ขีดจำกัดการดึงแบบ LIFO ต่อเนื่อง และรูปทรงคงที่ล้วนเป็นค่าคงที่โครงสร้างภายในของ crate ไม่ได้ถูกกำหนดชื่อจากภายนอก

`spawn_local` และ `try_spawn_local` spawn ภารกิจเข้า context ปัจจุบัน, `yield_now` yield ครั้งเดียวและส่ง re-schedule ให้ FIFO end; `RawTask` ให้ task-level scheduling cancel wake และ join; `TaskSched` เป็น scheduler contract ที่ภารกิจถือ, `TaskHdr` เป็น task header 56 ไบต์คงที่, `current_owner_id` คืน owner number ของเธรดปัจจุบัน

join task ที่รอ `JoinHandle<T>` ถูก schedule ไป FIFO end ไม่ใช่ nearest wake slot: peer tasks ที่เพิ่งเสร็จมักจบใน round เดียวกัน รันท่า join ก่อนทำให้ block อีก; `JoinHandle<T>` implement `Future<Output = ExecResult<T>>`, ใน `std` alias นี้คือ `io::Result<T>`, bare-metal เป็น allocation-agnostic `hio_trait::IoResult<T>`; มี `is_finished` `cancel` `detach` และ `abort`; `JoinResultExt` ให้ `exec_error` `is_cancelled` `is_panicked` และ `unwrap_or_cancel` บน result, แยก cancel กับ panic ได้

### การตั้งเวลา

`TimerWheel` คือวงล้อเวลาแบบบิตแมป 4 ระดับ `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` ครอบคลุมการติดตั้ง การยกเลิก การเลื่อนเวลา และการตรวจสอบ; `SLOT_CNT` และ `WHEEL_SPAN` เป็นค่าคงที่โครงสร้างภายในของ crate `NS_PER_TICK` เป็นช่วงเวลาเริ่มต้นที่เปิดเผย ส่วน `NS_PER_TICK_NZ` เป็นรูปแบบ `NonZeroU64` ที่ตัวสร้างช่วงเวลาใช้; `tick_ns` และ `span_ns` รายงานช่วงเวลาที่ทำงานและความยาวสูงสุดที่สามารถแสดงได้ `WHEEL_SPAN` นับเป็นจำนวนช่วงเวลาเสมอ (2²⁴ ติ๊ก) ดังนั้น `span_ns = WHEEL_SPAN × tick_ns`: ค่าเริ่มต้น 1 ms อยู่ที่ประมาณ 4.7 ชั่วโมง, 250 µs ประมาณ 70 นาที, 125 µs ประมาณ 35 นาที

`sleep` และ `sleep_until` คืน `Sleep` ที่มี `TimerNode` ฝัง, ไม่ allocation; node init in-place เมื่อ poll ครั้งแรก, ดังนั้น inner future ที่ ready แล้วและ `Timeout` ที่ไม่มี poll เพียงแค่เขียน deadline desc, ไม่ build node, `node` คืน `None` ก่อน poll ครั้งแรก; `timeout` และ `timeout_at` คืน `Timeout<F>`, timeout รายงาน `Elapsed`; `interval` คืน `Interval`, `tick` เดินตาม period และข้าม backlog beat; `Deadline` รับ `Instant` (เฉพาะ `std`) หรือค่านาโนวินาที

`register_reclaim`, `try_register_reclaim` และ `unregister_reclaim` จัดการฮุคการรีไซเคิล 1 Hz ที่เข้ามาในบริบท โดยมีรอบเป็น `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` รายงานจำนวนโหนดที่ถูกกระตุ้นและจำนวนฮุคที่ดำเนินการในการเลื่อนเวลาหนึ่งครั้ง การลงทะเบียนจะเกิดขึ้นในบริบทที่เข้ามา ณ เวลาเรียกใช้ หรือบริบทที่ชื่อว่า `Executor`/`CoreContext` โดย `ReclaimId` ที่คืนค่าจะบันทึกบริบทเจ้าของและคีย์ช่องพร้อมรุ่น และเป็นประเภท `!Send`: การยกเลิกจะตรวจสอบเฉพาะเจ้าของเท่านั้น โดยไม่เกี่ยวว่าบริบทที่เข้ามาในปัจจุบันคืออะไร และจะคืนค่า `false` หากเจ้าของถูกทำลายไปแล้ว

`WeakReclaim<T>` ลด `Rc<T>` ลงเป็น weak reference แล้วลงทะเบียน คาBreclaim ไม่ยืดอายุ owner: ทุกคาบพยายาม upgrade เพียงครั้งเดียว เมื่อ owner ถูกปล่อยแล้วจะกลายเป็น no-op ทั้ง `is_alive` และ `has_reclaim` คืนค่า `false` loop ว่างจึง park ไม่จำกัดตามนี้ `new` ครอบ owner, `is_alive` เช็คความเป็นอยู่ตรง ๆ

### พูลบล็อก

blocking pool ทั้งหมดอยู่ภายใต้ `std` feature; `BlockingPool` สร้าง worker thread ตัวแรกเมื่อ `spawn` ครั้งแรก; thread ว่างเกิน `idle_timeout` แล้ว self exit

- `new(cfg)`、`with_wake(cfg, wake)`: สร้าง pool ตาม config, หลังมาพร้อม loop wake source
- `spawn`: ส่ง closure และคืนค่า `BlockingHandle<R>`
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: ตรวจสอบตัวนับหรือปิดพูล
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: upper limit default `DEFAULT_MAX_THREAD`, idle default `DEFAULT_IDLE_TIMEOUT`; `worker_init` เป็น hook ที่ worker thread แต่ละตัวรันก่อน task แรก, default no-op, platform ใช้ตั้ง energy-efficiency core binding หรือ background QoS
- `BlockingHandle` implement `Future<Output = io::Result<R>>` ให้ `is_finished`, `cancel` และ `abort`, การทิ้ง handle เท่ากับยกเลิกงาน
- `spawn_blocking` และ `try_spawn_blocking`: ส่ง closure เข้า context ที่กำลังเข้าอยู่

### การปลุกข้าม core และ Error

`WakeDrainQueue` เป็น inbox ตั๋วฝั่ง owner thread, `set_remote_wake` ติดตั้ง loop wake source; `WakeReturn` เป็น producer handle ที่ส่งให้ remote thread

ตั๋วข้ามคอร์จะถูกส่งตรงไปยังตัวชี้กล่องรับในบันทึกของงาน โดยไม่ผ่านตารางลงทะเบียนใดๆ และไม่ต้องใช้ล็อก; กล่องรับจะถูกนำกลับมาใช้ใหม่ตามรุ่น ตั๋วที่รุ่นไม่ตรงจะถูกส่งกลับไปยังผู้ส่งตามเดิม ดังนั้นตัวปลุกที่มาช้าจะไม่ถูกเขียนลงในบริบทใหม่; เมื่อบริบทถูกทำลาย กล่องรับจะถูกส่งกลับไปยังกลุ่มที่นำกลับมาใช้ใหม่ภายในโปรเซส แทนที่จะถูกยกเลิกการลงทะเบียน

`ExecError` แยก task cancel task panic executor ขาด และ executor ปิดแล้ว; `std` convert เป็น `std::io::Error`, bare-metal convert เป็น `hio_trait::IoError`, และ encode cause ใน raw syscode field; `JoinResultExt` จึงยังแยก cancel กับ panic ได้; `TaskWakeRef` คงที่ 8 ไบต์ zero-atomic handle, `TaskHdr` คงที่ 56 ไบต์, ทั้งสองถูก pin โดย compile-time `assert_size!`

## รายละเอียดการประเมินประสิทธิภาพ

${ ./bench/detail.md }
