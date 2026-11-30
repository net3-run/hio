[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio ແມ່ນເຄີເນັນການຈັດຕາຕະລາງແບບແກນດຽວ ເທຣດລະບົບປະຏິບັດການໜຶ່ງເທຣດຖືແກນປະມວນຜົນໜຶ່ງແກນໂດຍສະເພາະ ວຽກ ຄິວພ້ອມເຮັດວຽກ ວົງລໍ້ເວລາ ແລະ ພູລການບລັອກລ້ວນເປັນຂອງເທຣດນັ້ນ ເສັ້ນທາງຮ້ອນຂອງການຈັດຕາຕະລາງບໍ່ໃຊ້ລັອກ ແລະ ບໍ່ອອກຄຳສັ່ງແບບອະຕອມ。

ມັນສະໜອງສາມສິ່ງໃຫ້ຊັ້ນເທິງ: ສ້າງແລະປຸກວຽກ ປຸກວຽກຕາມເສັ້ນຕາຍ ແລະ ມອບການໂທທີ່ບລັອກໃຫ້ເທຣດນອກແກນ ເຫດການສຳເລັດຖືກສົ່ງເຂົ້າໂດຍໄດຣເວີຂອງຜູ້ໂທ ດັ່ງນັ້ນເຄີເນັນດຽວກັນຈຶ່ງສາມາດເຮັດວຽກໄດ້ທັ້ງກັບໄດຣເວີແພລດຟອມຈິງ ແລະ ແບັກເອັນການທົດສອບແບບກຳນົດໄດ້ທີ່ຢູ່ໃນຫນ່ວຍຄວາມຈຳລ້ວນ。

## ຄຸນສົມບັດຫຼັກ

- ການນັບອ້າງອີງແບບລໍ້ຽງ: ຫົວວຽກຂະໜາດ 56 ໄບຕ໌ໃຊ້ຕົວນັບປົກກະຕິໃນເທຣດເຈົ້າຂອງ ມີພຽງໂຕປຸກທີ່ສຳເນົາຂ້າມແກນເທົ່ານັ້ນທີ່ໃຊ້ການນັບຝັ່ງໄກ ການປຸກ ການສຳເນົາ ແລະ ການປ່ອຍພາຍໃນລ້ວນເປັນການອ່ານແລະຂຽນປົກກະຕິ。
- ວຽກບໍ່ຖືອ້າງອີງ: ວຽກທີ່ສ້າງຜ່ານບໍລິບົດແກນຈະບັນທຶກພຽງເທຣດເຈົ້າຂອງແລະເລກໝາຍບໍລິບົດ ເຮັດໃຫ້ການສ້າງແລະການປ່ອຍຫຼຸດການນັບອ້າງອີງລົງຢ່າງລະໜຶ່ງຄັ້ງ ກ່ອງຈົດໝາຍເຂົ້າຈະຖືກຄົ້ນຫາຕາມເລກໝາຍກໍຕໍ່ເມື່ອ ticket ຖືກສົ່ງກັບຄືນ。
- ຄິວພ້ອມເຮັດວຽກແບບບໍ່ຈັດສັນ: ວົງແຫວນຄົງທີ່ຂະໜາດ 2 KB ປະຈຳຢູ່ໃນແຄຊລະດັບ 1 ນອກຈາກນີ້ຍັງມີຊ່ອງສຳລັບການປຸກຫຼ້າສຸດໜຶ່ງຊ່ອງ ແລະ ລາຍການເຊື່ອມໂຍງແບບ intrusive ສຳລັບສ່ວນລົ້ນທີ່ນຳຟິວຂອງຫົວວຽກມາໃຊ້ຊ້ຳ ເມື່ອກະແສວຽກສູງສຸດຫຼຸດລົງ ຄິວຈະກັບສູ່ການໃຊ້ພື້ນທີ່ຄົງທີ່。
- ການຈັດເວລາໃນເວລາຄົງທີ່: ວົງລໍ້ເວລາແບບ bitmap ສີ່ລະດັບທີ່ມີ 64 ຊ່ອງໃຊ້ພື້ນທີ່ລວມ 4 KB ເສັ້ນຕາຍຖັດໄປຖືກຄຳນວນພຽງຄັ້ງດຽວດ້ວຍການໝູນ bitmap ແລະ ການນັບສູນທ້າຍ ຊ່ອງຫວ່າງທັງໝົດຈະຖືກຂ້າມ。
- ການກູ້ຄືນຫນ່ວຍຄວາມຈຳຫວ່າງ: hook ກູ້ຄືນ 1 Hz ເດີນໜ້າໄປພ້ອມລູບ ຕາຕະລາງຊ່ອງ ພູລ buffer ຫຼື ໄດຣເວີສາມາດໃຊ້ມັນເພື່ອຄືນຫນ່ວຍຄວາມຈຳຟີຊິກທີ່ຫວ່າງ ໂດຍບໍ່ຕ້ອງມີວຽກຈັດເວລາສະເພາະ。
- ພູລການບລັອກແບບເລີ່ມເມື່ອຈຳເປັນ: ສ້າງເທຣດຜູ້ເຮັດວຽກກໍຕໍ່ເມື່ອມີວຽກບລັອກທຳອິດ ເທຣດຈະອອກເອງຫຼັງຈາກຫວ່າງເກີນເວລາທີ່ກຳນົດ ແກນທີ່ບໍ່ໃຊ້ຄວາມສາມາດດ້ານການບລັອກຈະບໍ່ມີເທຣດຄົງຄ້າງ。
- ການປິດຢ່າງມີລຳດັບ: Executor ປິດການປຸກຮາກກ່ອນ ຈາກນັ້ນຍົກເລີກວຽກທີ່ຍັງເຄື່ອນໄຫວ ລ້າງວົງລໍ້ເວລາ ລໍຖ້າໃຫ້ເທຣດຜູ້ເຮັດວຽກສິ້ນສຸດ ແລະ ສຸດທ້າຍຈຶ່ງປ່ອຍໄດຣເວີ ການປຸກທີ່ມາຊ້າຈະກະທົບສະເພາະສັນຍານທີ່ປິດແລ້ວເທົ່ານັ້ນ。

## ໂຄງສ້າງໄຟລ໌

| ໄຟລ໌                    | ເນື້ອໃນ                                                                                    |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | ພາບລວມລະດັບ crate ແລະ ການສົ່ງອອກ API ສາທາລະນະ。                                            |
| `src/task.rs`           | ຫົວວຽກ ການນັບອ້າງອີງແບບລໍ້ຽງ ເຄື່ອງສະຖານະ ແລະ handle ວຽກດິບ。                              |
| `src/waker.rs`          | ຕາຕະລາງການປຸກສອງເສັ້ນທາງ ໂຕປຸກແບບຢືມ ແລະ ກ່ອງຈົດໝາຍເຂົ້າ ticket ຂ້າມແກນ。                  |
| `src/queue.rs`          | ວົງແຫວນພ້ອມເຮັດວຽກ ລາຍການເຊື່ອມໂຍງສ່ວນລົ້ນ ງົບປະມານຮ່ວມມື ແລະ ບໍລິບົດແກນ。                 |
| `src/timer.rs`          | ວົງລໍ້ເວລາ primitive ສຳລັບ sleep ແລະ timeout ການຈັດເວລາເປັນໄລຍະ ແລະ hook ກູ້ຄືນ。          |
| `src/blocking.rs`       | ພູລເທຣດບລັອກທີ່ສ້າງຕາມຄວາມຕ້ອງການແລະອອກເມື່ອຫວ່າງ。                                        |
| `src/exec.rs`           | ລູບ Executor ໂມງລະບົບ ແລະ ລຳດັບການປິດ。                                                    |
| `src/join.rs`           | handle ສຳລັບ join ວຽກ ແລະ ສ່ວນຂະຫຍາຍຜົນລັບ。                                               |
| `src/error.rs`          | ສາເຫດທີ່ວຽກລົ້ມເຫຼວ。                                                                      |
| `examples/exec_loop.rs` | ການສາທິດແບບຄົບຖ້ວນ: ສ້າງວຽກຍ່ອຍ ຍອມໃຫ້ວຽກອື່ນເຮັດວຽກ ຈັດເວລາ ບລັອກ ແລະ ທຳຄວາມສະອາດຕອນປິດ。 |

## ການໃຊ້ງານ ແລະ API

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

ເບິ່ງການສາທິດແບບຄົບຖ້ວນໄດ້ທີ່ `examples/exec_loop.rs` ເຊິ່ງເຮັດວຽກຢູ່ເທິງແບັກເອັນການທົດສອບແບບກຳນົດໄດ້。

## API

### Executor

`Executor<D, C = SystemClock>` ຜູກບໍລິບົດແກນໜຶ່ງກັບໄດຣເວີໜຶ່ງເຂົ້າດ້ວຍກັນ。

- `new`、`with_driver_clock`、`with_clock`：ສ້າງຕາມລຳດັບດ້ວຍໂມງລະບົບ ໂມງຂອງໄດຣເວີເອງ ຫຼື ໂມງໃດກໍໄດ້。
- `driver`、`ctx`、`local_wake`、`enter`：ດຶງໄດຣເວີ ບໍລິບົດແກນ handle ສຳລັບປຸກລູບຄືນ ຫຼື ເຂົ້າສູ່ບໍລິບົດ。
- `spawn`、`spawn_blocking`、`set_blocking_cfg`：ສ້າງວຽກຍ່ອຍ ສົ່ງ closure ທີ່ບລັອກ ຫຼື ຕັ້ງຄ່າພູລກ່ອນທີ່ມັນຈະຖືກສ້າງ。
- `register_reclaim`、`unregister_reclaim`：ເພີ່ມຫຼືລຶບ hook ກູ້ຄືນ 1 Hz。
- `block_on`: ຊຸກດູງ future ຮາກ. ແຕ່ລະກ້ອນກ່ອນໃຫ້ລ້າງບັດຂ້າມນິວເຄລຍ, ຊຸກດູງວົງເວລາ ແລະ ຂັ້ນຕັ້ງການກັກຄືນ, ຕັ້ງງົບຮ່ວມມືໜຶ່ງກ້ອນ; ເສັ້ນທາງໄວສຳລັບນິວເຄລຍດຽວ ຖ້າຊັງປະຈຸບັນ, ບັດລໍຖ້າ ຫຼື ຕັ້ງຂຶ້ນຂອງ future ຮາກ ຍັງມີວຽກ, ຈະເຂົ້າກ້ອນຕໍ່ໄປໂດຍກົງ, ມີແຕ່ສາມຢ່າງນີ້ປາຍໝົດຈຶ່ງລໍຖ້າ. ຖ້າບໍ່ມີໄລຍະ ແລະ `has_dirty_reclaim()` ເປີດ ສະຕອນ, ຈະນຳເຂົ້າ `None` ແຈບໂລກບໍ່ມີຈຳກັດ, ອີກແບບຈະລໍຖ້າຈຳກັດຕາມໄລຍະສຸດທ້າຍໃກ້ທີ່ສຸດ. ການກວດຊັງປະຈຸບັນປາຍອ່ານພຽງຕົວຊີ້ຄວາມຍາວ, ບໍ່ສະກັດວົງແຖວພ້ອມ. ການຄຸມເຂົ້າໃໝ່ໃນ future ທີ່ຕົນເອງຊຸກດູງຈະແຈ້ງຂໍ້ຜິດພາດທັນທີ.
- ປະຕິບັດຕາມ `Clock` ແລະ `LocalSpawn`; ເມື່ອຖືກທຳລາຍ ມັນຈະປິດສັນຍານຕາມລຳດັບຄົງທີ່ ຍົກເລີກວຽກ ລໍຖ້າໃຫ້ເທຣດຜູ້ເຮັດວຽກສິ້ນສຸດ ແລະ ປ່ອຍໄດຣເວີ。

`SystemClock` ໃຊ້ `Instant` ເປັນຈຸດອ້າງອີງ ຄ່າອ່ານເປັນນາໂນວິນາທີແບບ monotonic ໂດຍບໍ່ລວມເວລາທີ່ລະບົບຢູ່ໃນໂໝດຈຳ。

### ບໍລິບົດແກນ ແລະ ວຽກ

`CoreContext` ຖືຄິວພ້ອມເຮັດວຽກ ຕາຕະລາງວຽກທີ່ຍັງເຄື່ອນໄຫວ ວົງລໍ້ເວລາ ກ່ອງຈົດໝາຍເຂົ້າ ticket ຂ້າມແກນ ແລະ ພູລການບລັອກ。

- `new`、`with_now_ns`：ສ້າງຈາກຄ່າສູນ ຫຼື ຈາກຄ່າອ່ານທີ່ກຳນົດໃຫ້。
- `enter`：ເຂົ້າສູ່ບໍລິບົດຈົນກວ່າ guard ຈະຖືກທຳລາຍ; `spawn` ສ້າງວຽກຍ່ອຍ。
- `drive_budget`、`drive_until_idle`、`drain_remote`：ປະຕິບັດງົບປະມານຮ່ວມມືໜຶ່ງຮອບ ເຮັດວຽກຈົນຫວ່າງ ຫຼື ປະມວນຜົນສະເພາະ ticket ຝັ່ງໄກ。
- `advance_time`、`now_ns`、`next_deadline_ns`、`next_wakeup_ns`、`set_clock_anchor`：ເດີນໜ້າແລະສອບຖາມເສັ້ນເວລາ。
- `register_reclaim`、`unregister_reclaim`、`set_remote_wake`、`set_blocking_cfg`、`spawn_blocking`、`blocking_worker_cnt`、`has_blocking_pool`、`has_active`、`ready`、`wake_sink`、`shutdown_active`。

`ReadyQueue` ແມ່ນຄິວພ້ອມເຮັດວຽກແບບບໍ່ຈັດສັນ ສະໜອງ `push_fifo`、`push_lifo`、`pop_fifo`、`pop`、`clear` ແລະ ການສອບຖາມຄວາມຍາວ; `drive_budget` ສົ່ງຄືນ `DriveStat { polled, has_more }` ໂຄງສ້າງຄົງທີ່ຖືກອະທິບາຍດ້ວຍຄ່າຄົງທີ່ `L1_RING_CAP`、`LIFO_STREAK_MAX` ແລະ `COOP_BUDGET`。

`spawn_local` ແລະ `try_spawn_local` ສ້າງວຽກຍ່ອຍໃຫ້ບໍລິບົດທີ່ເຂົ້າຢູ່ໃນປັດຈຸບັນ `yield_now` ຍອມສະລະການປະມວນຜົນໜຶ່ງຄັ້ງ ແລະ ມອບການຈັດລຳດັບໃໝ່ໃຫ້ຝັ່ງ FIFO `RawTask` ແລະ `LocalWakeHandle` ສະໜອງການຈັດຕາຕະລາງລະດັບວຽກ ການຍົກເລີກ ການປຸກ ແລະ ການ join; `TaskSched` ແມ່ນສັນຍາຂອງຕົວຈັດຕາຕະລາງທີ່ວຽກພົກພາ `TaskHdr` ແມ່ນຫົວວຽກຄົງທີ່ຂະໜາດ 56 ໄບຕ໌ `current_owner_id` ສົ່ງຄືນເລກໝາຍເຈົ້າຂອງຂອງເທຣດປັດຈຸບັນ。

`JoinHandle<T>` ປະຕິບັດຕາມ `Future<Output = io::Result<T>>` ສະໜອງ `is_finished`、`cancel`、`detach` ແລະ `abort` `JoinResultExt` ສະໜອງ `exec_error`、`is_cancelled`、`is_panicked` ແລະ `unwrap_or_cancel` ຢູ່ເທິງຜົນລັບ ເຮັດໃຫ້ສາມາດແຍກການຍົກເລີກອອກຈາກ panic ເພື່ອຈັດການໄດ້。

### ການຈັດເວລາ

`TimerWheel` ແມ່ນວົງລໍ້ເວລາແບບ bitmap ສີ່ລະດັບ `new`、`arm`、`disarm`、`advance_into`、`clear`、`next_expiration`、`next_deadline_ns` ຄອບຄຸມການຕິດຕັ້ງ ການຍົກເລີກການຕິດຕັ້ງ ການເດີນໜ້າ ແລະ ການສອບຖາມ; `TOTAL_SLOT`、`WHEEL_SPAN` ແລະ `NS_PER_TICK` ອະທິບາຍຂັ້ນເວລາຄົງທີ່ຂອງມັນ。

`sleep` ແລະ `sleep_until` ສົ່ງຄືນ `Sleep` ທີ່ຝັງ `TimerNode` ໄວ້ພາຍໃນ ໂດຍບໍ່ຈັດສັນຫນ່ວຍຄວາມຈຳ; `timeout` ແລະ `timeout_at` ສົ່ງຄືນ `Timeout<F>` ເມື່ອໝົດເວລາຈະລາຍງານ `Elapsed`; `interval` ສົ່ງຄືນ `Interval` `tick` ເດີນໜ້າຕາມໄລຍະແລະຂ້າມ tick ທີ່ຄ້າງສະສົມ `Deadline` ຮັບ `Instant` ຫຼື ຄ່າອ່ານນາໂນວິນາທີ。

`register_reclaim`、`try_register_reclaim` ແລະ `unregister_reclaim` ຈັດການ hook ກູ້ຄືນ 1 Hz ຂອງບໍລິບົດທີ່ເຂົ້າຢູ່ ໂດຍມີໄລຍະເວລາເປັນ `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` ລາຍງານຈຳນວນໂຫນດທີ່ຖືກກະຕຸ້ນແລະຈຳນວນ hook ທີ່ດຳເນີນການໃນການເດີນໜ້າໜຶ່ງຄັ້ງ。

### ພູລການບລັອກ

`BlockingPool` ສ້າງເທຣດຜູ້ເຮັດວຽກຄົນທຳອິດກໍຕໍ່ເມື່ອມີການໂທ `spawn` ຄັ້ງທຳອິດ ເທຣດທີ່ຫວ່າງເກີນ `idle_timeout` ຈະອອກເອງ。

- `new`、`with_wake`：ສ້າງໂດຍບໍ່ມີ ຫຼື ມີແຫຼ່ງປຸກລູບຕິດມາ。
- `spawn`：ສົ່ງ closure ແລະ ສົ່ງຄືນ `BlockingHandle<R>`。
- `worker_cnt`、`idle_cnt`、`pending_cnt`、`shutdown`：ກວດເບິ່ງຕົວນັບ ຫຼື ປິດພູລ。
- `BlockingCfg { max_thread, idle_timeout, stack_size }`：ຂີດຈຳກັດເລີ່ມຕົ້ນແມ່ນ `DEFAULT_MAX_THREAD` ເວລາຫວ່າງເລີ່ມຕົ້ນແມ່ນ `DEFAULT_IDLE_TIMEOUT`。
- `BlockingHandle` ປະຕິບັດຕາມ `Future<Output = io::Result<R>>` ສະໜອງ `is_finished`、`cancel` ແລະ `abort` ການຖິ້ມ handle ຈະເປັນການຍົກເລີກວຽກ。
- `spawn_blocking` ແລະ `try_spawn_blocking`：ສົ່ງ closure ໃຫ້ບໍລິບົດທີ່ເຂົ້າຢູ່ໃນປັດຈຸບັນ。

### ການປຸກຂ້າມແກນ ແລະ ຂໍ້ຜິດພາດ

`WakeDrainQueue` ແມ່ນກ່ອງຈົດໝາຍເຂົ້າ ticket ຢູ່ຝັ່ງເທຣດເຈົ້າຂອງ `set_remote_wake` ຕິດຕັ້ງແຫຼ່ງປຸກລູບ; `WakeReturn` ແມ່ນ handle ຝັ່ງຜູ້ຜະລິດທີ່ມອບໃຫ້ເທຣດຝັ່ງໄກ; `WakerRef` ແມ່ນໂຕປຸກແບບຢືມທີ່ບໍ່ເພີ່ມຕົວນັບ。

ກ່ອງຈົດໝາຍເຂົ້າຂອງແຕ່ລະບໍລິບົດແກນຖືກລົງທະບຽນໃນ registry ແບບແບ່ງ shard ດ້ວຍເທຣດເຈົ້າຂອງແລະເລກໝາຍບໍລິບົດ ວຽກຈະດຶງ handle ຝັ່ງຜູ້ຜະລິດຕາມເລກໝາຍກໍຕໍ່ເມື່ອ ticket ຖືກສົ່ງກັບຄືນ ກ່ອງຈົດໝາຍເຂົ້າຈະຖືກຍົກເລີກການລົງທະບຽນກໍຕໍ່ເມື່ອປິດ ticket ທີ່ມາຊ້າຈະຖືກປ່ອຍຢູ່ບ່ອນນັ້ນໂດຍຝັ່ງຜູ້ສົ່ງ。

`ExecError` ແຍກລະຫວ່າງວຽກຖືກຍົກເລີກ ວຽກ panic ບໍ່ມີ Executor ແລະ Executor ຖືກປິດແລ້ວ ແລະ ສາມາດແປງເປັນ `std::io::Error` ໄດ້。
