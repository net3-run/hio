# hio_exec

ເນື້ອໃຈການແຈ່ງແບບແຮບດຽວຂອງ hio. ເສື່ອງ OS ໜຶ່ງຈະດຶງໃຊ້ execution core ໜຶ່ງໂດຍດຽວ, ຕາເຮັດວຽກ, ເສັ້ນທາງລໍຖ້າ, ໝູນເວລາ ແລະ ແຖມ blocking ທັງໝົດເປັນຂອງເສື່ອງນັ້ນ, ເສັ້ນທາງແຈ່ງ rapid ບໍ່ໃຊ້ lock, ແລະ ບໍ່ແຈ່ງ atomic instruction.

ມັນສະໜອງສາມສິ່ງໃຫ້ຊັ້ນເທິງ: ສ້າງແລະປຸກວຽກ ປຸກວຽກຕາມເສັ້ນຕາຍ ແລະ ມອບການໂທທີ່ບລັອກໃຫ້ເທຣດນອກແກນ ເຫດການສຳເລັດຖືກສົ່ງເຂົ້າໂດຍໄດຣເວີຂອງຜູ້ໂທ ດັ່ງນັ້ນເຄີເນັນດຽວກັນຈຶ່ງສາມາດເຮັດວຽກໄດ້ທັ້ງກັບໄດຣເວີແພລດຟອມຈິງ ແລະ ແບັກເອັນການທົດສອບແບບກຳນົດໄດ້ທີ່ຢູ່ໃນຫນ່ວຍຄວາມຈຳລ້ວນ。

## ການປະເມີນປະສິດທິພາບ

${ ./bench.md }

## ຄຸນສົມບັດຫຼັກ

- ການນັບອ້າງອີງແບບລໍ້ຽງ: ຫົວວຽກຂະໜາດ 56 ໄບຕ໌ໃຊ້ຕົວນັບປົກກະຕິໃນເທຣດເຈົ້າຂອງ ມີພຽງໂຕປຸກທີ່ສຳເນົາຂ້າມແກນເທົ່ານັ້ນທີ່ໃຊ້ການນັບຝັ່ງໄກ ການປຸກ ການສຳເນົາ ແລະ ການປ່ອຍພາຍໃນລ້ວນເປັນການອ່ານແລະຂຽນປົກກະຕິ。
- ຕາຮາບແບບ paging: ແຖມ 5 ລະດັບຂະໜາດຈາກ 128 ຫາ 2048 ບາຍ, 16 ບາຍ align, ຄັ່ງແຕ່ page 16 KiB; ຕ້ານ core ໜຶ່ງ cache free block; hot path ຂອງ spawn ແລະ completion ບໍ່ມີ atomic instruction, address ບໍ່ປ່ຽນໃນຊ່ວງທີ່ task ຍັງມີຊີວິດ; ເມື່ອ page ທັງໝົດ block ກັບຄືນ, page ສ່ງກັບ global allocator ໂດຍກົງ; ແຖມທີ່ບໍ່ໄດ້ໃຊ້ມາໜຶ່ງ 1 Hz tick ກໍ່ flush cache block ກັບ page, ຈຶ່ງ core ທີ່ idle ບໍ່ຄວາມ long-held memory. ຄວາມຕ້ອງການ align ຕ່າງ 16 ບາຍ, future fallback ໄປ independent heap allocation.
- Zero atomic root wakeup: `block_on` root future ຂອງ wakeup ເຈົ້າຈັດ reference count ແລະ wakeup bit ພາຍໃນ regular cell ຂອງ owner thread, local wakeup, clone ແລະ release ບໍ່ມີ atomic instruction; ເຖັງແຕ່່ວກ clone ໄປ thread ອື່ນ wakeup ຈະ upgrade ເປັນ strong ref ແລະ notify loop ຜ່ານ atomic field. Cross-core wakeup ຜ່ານ lock-free hook slot ໜຶ່ງ, ບໍ່ lock ສຳລັບແຕ່່ວກ wakeup; ເມື່ອ shutdown signal, ລໍ້ cross-core signal ທີ່ຍັງ transit ຂາດ, ຫຼັງຈາກນັ້ນ local refs ທີ່ຍັງຄົງໄປ strong ref count, late wakeup ຈະ reclaim ກ່ອນ thread ທີ່ release ຝາກຖ້ວນ.
- Single entry loop: executor ແຕ່່ວກ round ເຮັດ entry ໃສ່ context ໜຶ່ງຄັ້ງເທົ່ານັ້ນ, wakeup ticket, time advance ແລະ task driving ສ່ວນໃຊ້ entry state ເດີ່ນດູ່ນ; ຮອບທີ່ບໍ່ມີ timer ຈະ lazy sample reclaim clock ຕາມ 64 round tick, idle ຫຼື local-only loop ບໍ່ແຕ່່ວກ round ເອີ້ນ clock ອີກ.
- Remote wakeup-driven adaptive spin: ເຖັງແຕ່່ວກ cross-core ຄືນ ticket ທີ່ແທ້ຈິງ, ຫຼື root future ກວດຫາ remote wakeup, spin budget ຈຶ່ງ reset ເປັນ `SHORT_SPIN_CNT`; ແຕ່່ວກ spin ທີ່ບໍ່ມີ work ໄດ້ຈະ half. Pure single-core I/O loop ຈຶ່ງ zero spin ກ່ອນ kernel wait, ແຕ່່ວກ remote producer burst ຈະ catch ອື່ນຂ້າງ wakeup ທີ່ຕາມມາ.
- Task ບໍ່ໄພ້ ref: task ທີ່ spawn ຜ່ານ core context ຈະ log context id, inbox pointer ແລະ epoch ເທົ່ານັ້ນ, generation ແລະ release ທຸກຄັ້ງມີ ref count ນ້ອຍລົງ; cross-core ticket ບໍ່ຈະ drop ໃນ inbox ນັ້ນໂດຍກົງ, ບໍ່ scan global registry. Inbox ຊ້າຍໃຊ້ຄືນຕາມ epoch, expired ticket ກັບຄືນໄປ sender, ຈຶ່ງ late wakeup ບໍ່ຈະ write ໃສ່ new context.
- ຄິວພ້ອມເຮັດວຽກແບບບໍ່ຈັດສັນ: ວົງແຫວນຄົງທີ່ຂະໜາດ 2 KB ປະຈຳຢູ່ໃນແຄຊລະດັບ 1 ນອກຈາກນີ້ຍັງມີຊ່ອງສຳລັບການປຸກຫຼ້າສຸດໜຶ່ງຊ່ອງ ແລະ ລາຍການເຊື່ອມໂຍງແບບ intrusive ສຳລັບສ່ວນລົ້ນທີ່ນຳຟິວຂອງຫົວວຽກມາໃຊ້ຊ້ຳ ເມື່ອກະແສວຽກສູງສຸດຫຼຸດລົງ ຄິວຈະກັບສູ່ການໃຊ້ພື້ນທີ່ຄົງທີ່。
- Constant-time timer: 4-level 64-slot bitmap time wheel ທັງໝົດຄ່ອນ 4 KB, next deadline ຈະ compute ດ້ວຍ bitmap rotation ແລະ trailing zero count ໃນຄັ້ງດຽວ, empty slot ທັງໝົດ skip. `with_tick_ns` ຈັບ tick ເປັນ 250 µs ຫຼື 500 µs, 4-level 64-slot layout ແລະ 4 KB footprint ບໍ່ປ່ຽນ, whole-wheel representable duration ຈະ short ນ້ອຍລົງຕາມ tick; sub-tick deadline ເດີ່ນໄປ precise nanosecond fast path, ຍັງບໍ່ due ຈະ keep linked list ບໍ່ຄ່ຽງ, cascade cross ໄປ ໄດ້ due linked list ທັງໄສ່ redistribute, same slot ຄຳ້ວ FIFO. Batch cancel ຈະ recalculate ອີກຄັ້ງຢ່າງຄຽງຄືນພຽງຄັ້ງດຽວຫຼັງຈາກ remove current min, ເພື່ອບໍ່ scan ແຕ່່ວກ.
- Weighted group scheduling: auxiliary scheduling group ເລືອກໂດຍ min scaled virtual runtime, share conversion ແປ້ນໃຊ້ pre-computed fixed-point reciprocal, ສ່ວນໜຶ່ງ multiply-add ແລະ ສ່ວນໜຶ່ງ right shift ໄດ້ bill, ບໍ່ integer divide ອີກແລ້ວ; billing ຈະ sample monotonic clock ຕາມ 8 tasks, ຕາມ batch mean ໃນ per-task, ທັງແຖບ feedback ຍັງ preserve ແຕ່່ວກ clock call ນ້ອຍລົງ; core ທີ່ບໍ່ໄດ້ໃຊ້ auxiliary group ທັງໝົດ skip idle reset.
- Idle memory reclaim: 1 Hz reclaim hook ຈະ advance ຕາມ loop, slot table, buffer pool ຫຼື driver ຈະ borrow ນີ້ ກັບ free physical memory, ບໍ່ຕ້ອງ dedicated timer task; hook ໃນ dense slot table ທີ່ມີ epoch, unregister ແລະ liveness check ລ້ວນໆ constant time, tick snapshot ຊ້າຍໃຊ້ same buffer, stable runtime ບໍ່ allocate ອີກ; task slot table ຂອງ idle size class ຍັງຕັ້ງຢູ່ເທື່ອນ tick ນີ້, ແລະ ເຖັງແຕ່່ວກມີ cache block ນັ້ນ ຈຶ່ງ ຕັ້ງ next reclaim time ໃນ spin ceiling.
- Lazy start blocking pool: first blocking task ຈຶ່ງ create worker thread, idle timeout ຫຼັງ thread ຈະ exit ຊ້າຍ, core ທີ່ບໍ່ໃຊ້ blocking capability ບໍ່ມີ residual thread; result ຜ່ານ lock-free single-value channel ກັບຄືນ, waiting side ບໍ່ lock ໃນ poll, cancel ແລະ pool close ຈຶ່ງ convert ເປັນ explicit error.
- ການປິດຢ່າງມີລຳດັບ: Executor ປິດການປຸກຮາກກ່ອນ ຈາກນັ້ນຍົກເລີກວຽກທີ່ຍັງເຄື່ອນໄຫວ ລ້າງວົງລໍ້ເວລາ ລໍຖ້າໃຫ້ເທຣດຜູ້ເຮັດວຽກສິ້ນສຸດ ແລະ ສຸດທ້າຍຈຶ່ງປ່ອຍໄດຣເວີ ການປຸກທີ່ມາຊ້າຈະກະທົບສະເພາະສັນຍານທີ່ປິດແລ້ວເທົ່ານັ້ນ。
- `no_std` + `alloc` dual track: ດ້ວຍ default `std` feature ຈະ provide system clock, blocking thread pool ແລະ std lib error conversion; ຕັ້ງ default feature off, scheduling kernel, time wheel ແລະ ticket inbox ຈະ compile ຈ້າງຂຶ້ນ, local state ຈະດູດດູນເຊິ່ງຢູ່ໃນ unified slot interface ໜຶ່ງ, bare-metal platform ສາມາດ `register_bare_tls_hook` ຕັ້ງ "current core id + per-core slot pointer" callback, ຖ້າບໍ່ຕັ້ງ ຈຶ່ງ fallback ໄປ core 0 built-in static slot.

## ໂຄງສ້າງໄຟລ໌

| ໄຟລ໌                    | ເນື້ອໃນ                                                                                    |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | ພາບລວມລະດັບ crate ແລະ ການສົ່ງອອກ API ສາທາລະນະ。                                            |
| `src/task/`             | ຫົວທຳການ, ການນັບອ້າງອີງແບບມື້ບຽວ, ເຄື່ອງຈັກສະຖານະ ແລະ ຫມູນທຳການດິບ.       |
| `src/slab.rs`           | Per-core size class task slot cache, 16 KiB paging slicing ແລະ page-level reclaim.  |
| `src/tls.rs`            | Per-core state unified slot, host thread-local ແລະ bare-metal slot callback.   |
| `src/cold_mutex.rs`     | Cold path mutex: host `Mutex` ຫຼື bare-metal single-byte spinlock.      |
| `src/portable.rs`       | Panic convergence, ref count overflow termination ແລະ yield fallback.             |
| `src/waker.rs`          | ຕາຕະລາງການປຸກສອງເສັ້ນທາງ ໂຕປຸກແບບຢືມ ແລະ ກ່ອງຈົດໝາຍເຂົ້າ ticket ຂ້າມແກນ。                  |
| `src/queue/`            | ວົງຈອນພ້ອມ, ລາຍຊື່ແປດເກີນ, ງົບປະມານການເຮັດວຽກຮ່ວມ ແລະ ເວົ້ວເບື້ອງແກນ.             |
| `src/timer/`            | ວັງຈອນເວລາ, ສາມັດພັກຜ່ອນ ແລະ ເວລາຜ່ານ, ການຕັ້ງເວລາຮອບດ່ອນ ແລະ ແຖບກຳຈັດ.       |
| `src/blocking.rs`       | On-demand create, idle-exit blocking thread pool (`std` ອັນດັ້ງດຽວ).       |
| `src/exec/`             | ວົງຈອນເຄື່ອງຕັ້ງ, ໂມງລະບົບ ແລະ ຕຳລະການປິດລົງ.                   |
| `src/join.rs`           | handle ສຳລັບ join ວຽກ ແລະ ສ່ວນຂະຫຍາຍຜົນລັບ。                                               |
| `src/comb.rs`           | Zero-allocation `join`, `try_join`, `select` ແລະ `Either`. |
| `src/error.rs`          | ສາເຫດທີ່ວຽກລົ້ມເຫຼວ。                                                                      |
| `examples/exec_loop.rs` | ການສາທິດແບບຄົບຖ້ວນ: ສ້າງວຽກຍ່ອຍ ຍອມໃຫ້ວຽກອື່ນເຮັດວຽກ ຈັດເວລາ ບລັອກ ແລະ ທຳຄວາມສະອາດຕອນປິດ。 |

## ການໃຊ້ງານ ແລະ API

```rust
//! ເດີ່ນ drive `Executor` ໜຶ່ງ ສູ່ deterministic mock backend: spawn task,
//! collaborative yield, ລໍ້ sleep, interval ແລະ timeout, offload
//! blocking closure, ຕັ້ງ 1 Hz reclaim hook, ແລະ ສາທິດ executor drop
//! ໃຫ້ background task ຖືກ cancel.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// ຄິດໄລ່ຂໍ້ reclaim tick ທີ່ຮັບ.
struct TickHook {
  /// ຂໍ້ tick ທີ່ຮັບ.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// ເມື່ອ future ທີ່ມັນມີຖືກຊ່ອນ, ຈະ set flag.
struct DropProbe {
  /// Flag ທີ່ share ກັບ main thread.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// ສາທິດຕົວເລກທີ່ collect.
struct Summary {
  /// ປ່ຽນ output ຂອງ spawned task, ເອີ້ນຜ່ານ `JoinResultExt`.
  joined: u32,
  /// Spawned task output ຜ່ານ free entry.
  nested: u32,
  /// ຄ່າປ່າຍອອກຂອງ closure ທີ່ block ທີ່ຖືກແກ້ໄພ
  offloaded: u32,
  /// ຂໍ້ reclaim tick ທີ່ຮັບໃນ root future sleep.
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
    // Spawned task ຈະ yield ໜຶ່ງ 3 ຄັ້ງກ່ອນ produce value.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Free entry ຈະ point ໄປ context ທີ່ເດີ່ນກ່າວວ່າ enter.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blocking closure ຈະ run ນອກ core, ແລະ ຜ່ານ loop ສູ່ result.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // ໃນແຕ່່ວກ cycle ໜຶ່ງ tick, ຈາກ same 4 KB time wheel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Inner sleep ຈະ past deadline, ຈຶ່ງ race ຈະ timeout ກ່ອນ.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Cancelled task ຈະ report cancel ແທນ return value.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Mock clock ລ້າວ interval ໜຶ່ງ, 1 Hz hook ຈະ trigger.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Background task ຈະ spin ຢູ່ສຸດນີ້; drop executor ຈະ cancel ມັນ.
    // Probe ຖືກ future capture, ຈຶ່ງ task ທີ່ບໍ່ poll ຍັງຈະ drop ມັນ.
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

`Executor<D, C = SystemClock>` ເປັນ alias ຂອງ `ExecutorWithClock<D, C>` ໃນ `std`, ດູດຕິດ core context ໜຶ່ງກັບ driver ໜຶ່ງ; bare-metal ບໍ່ມີ system clock, ຈຶ່ງ `Executor<D, C>` ຕ້ອງ explicit clock type. Single generic struct ດູດດູນທັງ 2 build, loop ແລະ shutdown order ມີສັບສະນີ້ໃຫ້ໃຊ້ຜິ້ງເທື່ອນດຽວ.

- `new`, `with_driver_clock`, `with_clock`: ດ້ວຍ system clock, driver own clock ຫຼື arbitrary clock ຕັ້ງ; `new` ໃຊ້ໄດ້ພາຍໃນ `std` ອັນດັ້ງດຽວ.
- `driver`、`ctx`、`local_wake`、`enter`：ດຶງໄດຣເວີ ບໍລິບົດແກນ handle ສຳລັບປຸກລູບຄືນ ຫຼື ເຂົ້າສູ່ບໍລິບົດ。
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: ສ້າງຕາເຮັດວຽກ, ສົ່ງ blocking closure, ຕັ້ງການລົງຄູ່ຂອງ pool ກ່ອນ pool ຖືກສ້າງ; ສອງລາຍການສຸດທ້າຍມີພຽງໃນ `std` ເທົ່ານັ້ນ.
- `set_poll_budget`, `poll_budget`: ຕັ້ງຫຼື read poll budget; `PollBudget` ສ່ວນ coop task budget ແລະ user-space busy-poll budget, `from_mode` ຈະ map `PollMode::BusyPoll` ເປັນ spin window ທີ່ບໍ່ເກີນ 50 µs, ອື່ນ wait strategy ຄຳ້ວ interrupt budget.
- `register_reclaim`、`unregister_reclaim`：ເພີ່ມຫຼືລຶບ hook ກູ້ຄືນ 1 Hz。
- `block_on`: ດຶງ root future. ແຕ່່ວກ round ຈະ clear cross-core ticket ກ່ອນ, advance ໝູນເວລາ ແລະ reclaim tick, ເຮັດ coop budget ໜຶ່ງ round; single-core fast path ຖ້າ local queue, pending ticket ຫຼື root wakeup ຍັງມີວຽກ ຈະເຂົ້າ round ຕໍ່ໄປໂດຍກົງ, ເຖັງທັງສາມວ່າງຈຶ່ງ wait. ບໍ່ມີ timer ແລະ driver `has_dirty_reclaim()` ບໍ່ແທ້ ເອີ້ນ `None` ລໍຖ້າບໍ່ມີຂີດຈຳກັດ, ແຕ່່ວກຕ້ອງ bounded wait ຕາມ deadline ທີ່ໃກ້ທີ່ສຸດ. ກວດ local queue ວ່າງ ຈະຖ້າຍ length counter ເທົ່ານັ້ນ, ບໍ່ scan ready ring. ໝູນເວລາບໍ່ມີ deadline, ບໍ່ມີ reclaim hook ແລະ driver ບໍ່ dirty ຈະ skip ທຳການຖ້າຍ clock, reading ຄົງຢູ່ຈຸດ advance ຄັ້ງສຸດທ້າຍ; deadline relative ແລະ periodic tick ທີ່ mount ຫຼັງຈາກນັ້ນ ຈະ refresh reading ດ້ວຍ clock ກ່ອນ, ຫຼັງຈາກນັ້ນ resolve ເປັນ absolute time. Re-enter ໃນ future ທີ່ດຶງໂດຍຕົນເອງ ຈະ direct error.
- ປະຕິບັດຕາມ `Clock` ແລະ `LocalSpawn`; ເມື່ອຖືກທຳລາຍ ມັນຈະປິດສັນຍານຕາມລຳດັບຄົງທີ່ ຍົກເລີກວຽກ ລໍຖ້າໃຫ້ເທຣດຜູ້ເຮັດວຽກສິ້ນສຸດ ແລະ ປ່ອຍໄດຣເວີ。

`SystemClock` ໃຊ້ `Instant` ເປັນຈຸດເລີ່ມຕົ້ນ, ຄ່າທີ່ຖ້າຍເປັນ monotonic nanoseconds, ລົບລະບາດ system sleep time, ໃຫ້ໃນ `std` ເທົ່ານັ້ນ. ຢູ່ bare-metal ຜູ້ເອີ້ນຈະດຶງ `Clock` ຂອງຕົນເອງຜ່ານ `with_clock`.

### ບໍລິບົດແກນ ແລະ ວຽກ

`CoreContext` ຖືຄິວພ້ອມເຮັດວຽກ ຕາຕະລາງວຽກທີ່ຍັງເຄື່ອນໄຫວ ວົງລໍ້ເວລາ ກ່ອງຈົດໝາຍເຂົ້າ ticket ຂ້າມແກນ ແລະ ພູລການບລັອກ。

- `new`、`with_now_ns`：ສ້າງຈາກຄ່າສູນ ຫຼື ຈາກຄ່າອ່ານທີ່ກຳນົດໃຫ້。
- `enter`：ເຂົ້າສູ່ບໍລິບົດຈົນກວ່າ guard ຈະຖືກທຳລາຍ; `spawn` ສ້າງວຽກຍ່ອຍ。
- `drive_budget`、`drive_until_idle`、`drain_remote`：ປະຕິບັດງົບປະມານຮ່ວມມືໜຶ່ງຮອບ ເຮັດວຽກຈົນຫວ່າງ ຫຼື ປະມວນຜົນສະເພາະ ticket ຝັ່ງໄກ。
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: ບູດ ແລະ ຖ້າຍ timeline; `next_deadline_ns` ຖ້າຍ cache ທີ່ refresh ທຸກຄັ້ງ mount, revoke ແລະ advance, ທຳການຖ້າຍບໍ່ borrow ໝູນເວລາ.
- `next_slab_reclaim_ns`: task slot idle reclaim ໃນ next 1 Hz tick, ຜິ້ງພາຍໃນມີ cache block.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `ready`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` ມີພຽງໃນ `std` ເທົ່ານັ້ນ.

`ReadyQueue` ແມ່ນ ready queue ທີ່ບໍ່ allocate, ລະບຸກຜ່ານ `CoreContext::ready`, ພາຍໃນປະກອບດ້ວຍ `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` ແລະ ກວດຫາຄວາມຍາວ; `drive_budget` ຜູ້ໃຫ້ຄຸນຄ່າກັບ `DriveStat { polled, has_more }`. ຮູບຮ່າງຕັ້ງໄວ້ອະທິບາຍດ້ວຍ constant `L1_RING_CAP`, `LIFO_STREAK_MAX` ແລະ `COOP_BUDGET`.

`spawn_local` ແລະ `try_spawn_local` ສ້າງ task ໄປ context ທີ່ເຂົ້າຢູ່ໃນປັດຈຸບັນ, `yield_now` ຢ່າງໃຫ້ໜຶ່ງຄັ້ງ ແລະ ສົ່ງການຈັດຮຽບໃໝ່ໄປດ້ານ FIFO. `RawTask` ໃຫ້ການແຈ່ງ task-level, ລີ້ງ, ເຕືອນ ແລະ ຕໍ່ເຊື່ອມ; `TaskSched` ແມ່ນ scheduler contract ທີ່ task ມ້ວງໄວ້, `TaskHdr` ແມ່ນ task header ຄວາມຍາວຕັ້ງໄວ້ 56 ບາຍ, `current_owner_id` ຜູ້ໃຫ້ຄຸນຄ່າກັບ owner id ຂອງເສື່ອງໃນປັດຈຸບັນ.

ຕາເຮັດວຽກ join ທີ່ລໍຖ້າ `JoinHandle<T>` ຈະຖືກຈັດຮຽບໄປດ້ານ FIFO ຜ່ານການເຕືອນຈົບ ແທນທີ່ຈະໄປ slot ເຕືອນໃດໃກ້: ຕາເຮັດວຽກລະດັບດຽວທີ່ເລີ່ມຈົບສ່ວນຫຼາຍຈະສຸດໃນ round ເດີ່ນດູ່ນ, ກ່ອນຢ່າງ joiner ຈະເຮັດໃຫ້ມັນ block ອີກ. `JoinHandle<T>` ຕັ້ງ `Future<Output = ExecResult<T>>`, ຢູ່ `std` alias ນີ້ແມ່ນ `io::Result<T>`, ຢູ່ bare-metal ແມ່ນ `hio_trait::IoResult<T>` ທີ່ບໍ່ຂຶ້ນກັບ allocation; ໃຫ້ `is_finished`, `cancel`, `detach` ແລະ `abort`. `JoinResultExt` ໃຫ້ `exec_error`, `is_cancelled`, `is_panicked` ແລະ `unwrap_or_cancel` ໃນ result, ໃຫ້ cancel ແລະ panic ສາມາດແຍກກັນໄດ້.

### ການຈັດເວລາ

`TimerWheel` ແມ່ນ time wheel ເບື້ອງ 4 ຊັ້ນ bitmap, `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` ແປກ mount, revoke, advance ແລະ query; `SLOT_CNT`, `WHEEL_SPAN` ແລະ `NS_PER_TICK` ອະທິບາຍ slot ຕັ້ງໄວ້ ແລະ tick ແບບຕັ້ງໄວ້, `tick_ns` ແລະ `span_ns` ຜູ້ໃຫ້ຄຸນຄ່າກັບ tick ໃນ runtime ແລະ ຄວາມຍາວສູງສຸດທີ່ສາມາດສະແດງໄດ້. `WHEEL_SPAN` ຄົງ count ໂດຍ tick ສະເໝີ (2²⁴ ticks), ຈຶ່ງ `span_ns = WHEEL_SPAN × tick_ns`: ຕັ້ງໄວ້ 1 ms ປະມານ 4.7 ຊົ່ວໂມງ, 250 µs ປະມານ 70 ນາທີ, 125 µs ປະມານ 35 ນາທີ.

`sleep` ແລະ `sleep_until` ຜູ້ໃຫ້ຄຸນຄ່າກັບ `Sleep` ທີ່ມີ `TimerNode` ພື່ອນໃນ, ບໍ່ allocate ເມມໍເຣ; node ຈະ initialize ໃນທີ່ດຶງເມື່ອ poll ຄັ້ງທຳອິດ, ຈຶ່ງ inner future ທີ່ ready ແລ້ວ, `Timeout` ທີ່ບໍ່ເຄີຍ poll ຈະຂຽນ deadline description ເທົ່ານັ້ນ, ບໍ່ build node, `node` ກ່ອນ poll ຄັ້ງທຳອິດ ຜູ້ໃຫ້ຄຸນຄ່າກັບ `None`. `timeout` ແລະ `timeout_at` ຜູ້ໃຫ້ຄຸນຄ່າກັບ `Timeout<F>`, ຜ່າຍ timeout ຈະ report `Elapsed`; `interval` ຜູ້ໃຫ້ຄຸນຄ່າກັບ `Interval`, `tick` ບູດຕາມ cycle ແລະ skip tick ທີ່ສະສົມ. `Deadline` ຍອມຮັບ `Instant` (ພຽງ `std` ເທົ່ານັ້ນ) ຫຼື ຄ່ານາໂນວິນາທີ.

`register_reclaim`, `try_register_reclaim` ແລະ `unregister_reclaim` ຈັດການ reclaim hook 1 Hz ທີ່ເຂົ້າ context, ເວລາ period ແມ່ນ `RECLAIM_INTERVAL_NS`, ການລະບຶກກັບຄືນ `ReclaimId` ທີ່ມີ generation; `TimerStat { fired, reclaimed }` ສະແດງຈຳນວນ nodes ທີ່ຖືກ trigger ແລະ ຈຳນວນ hooks ທີ່ຖືກ execute ໃນການແກະໜຶ່ງ.

`WeakReclaim<T>` ລະບຶກຫຼັງຈາກຫຼຸດ `Rc<T>` ໃຫ້ເປັນ weak reference, ເວລາ reclaim beat ຈະບໍ່ຍາດຊີວິດ owner: ໃນແຕ່ລະ beat ຈະພະຍາຍາມ upgrade ເທດໜຶ່ງ, ເມື່ອ owner ຖືກ release ແລ້ວຈະເປັນ no-op, `is_alive` ແລະ `has_reclaim` ທັງສອງກັບຄືນ `false`, idle loop ຈຶ່ງ park ທົນບົດ. `new` ລໍກອບ owner, `is_alive` ກວດ liveness ໂດຍສະເດ່.

### ພູລການບລັອກ

ແຖມ blocking ທັງໝົດຢູ່ໃນ feature `std`. `BlockingPool` ຈະສ້າງ worker thread ທຳອິດເມື່ອ `spawn` ຄັ້ງທຳອິດເທົ່ານັ້ນ, thread ທີ່ idle ເກີນ `idle_timeout` ຈະ exit ໂດຍຕົນເອງ.

- `new(cfg)`, `with_wake(cfg, wake)`: ສ້າງ pool ຕາມ config, ທາງຫຼັງມາພ້ອມ loop wake source.
- `spawn`：ສົ່ງ closure ແລະ ສົ່ງຄືນ `BlockingHandle<R>`。
- `worker_cnt`、`idle_cnt`、`pending_cnt`、`shutdown`：ກວດເບິ່ງຕົວນັບ ຫຼື ປິດພູລ。
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: ຂີດຈຳກັດຕັ້ງໄວ້ `DEFAULT_MAX_THREAD`, ນັ່ງ idle ຕັ້ງໄວ້ `DEFAULT_IDLE_TIMEOUT`; `worker_init` ແມ່ນ hook ທີ່ແຕ່່ວກ worker thread ເຮັດໜຶ່ງຄັ້ງກ່ອນ task ທຳອິດ, ຕັ້ງໄວ້ບໍ່ມີການກະທຳ, platform ສາມາດໃຊ້ມັນຕັ້ງ energy-efficient core binding ຫຼື background QoS.
- `BlockingHandle` ປະຕິບັດຕາມ `Future<Output = io::Result<R>>` ສະໜອງ `is_finished`、`cancel` ແລະ `abort` ການຖິ້ມ handle ຈະເປັນການຍົກເລີກວຽກ。
- `spawn_blocking` ແລະ `try_spawn_blocking`：ສົ່ງ closure ໃຫ້ບໍລິບົດທີ່ເຂົ້າຢູ່ໃນປັດຈຸບັນ。

### ການປຸກຂ້າມແກນ ແລະ ຂໍ້ຜິດພາດ

`WakeDrainQueue` ແມ່ນ ticket inbox ຕາມໜ້າ owner thread, `set_remote_wake` ສະແຕ່ງ loop wake source; `WakeReturn` ແມ່ນ producer handle ທີ່ຖືກສົ່ງໃຫ້ remote thread.

ກ່ອງຈົດໝາຍເຂົ້າຂອງແຕ່ລະບໍລິບົດແກນຖືກລົງທະບຽນໃນ registry ແບບແບ່ງ shard ດ້ວຍເທຣດເຈົ້າຂອງແລະເລກໝາຍບໍລິບົດ ວຽກຈະດຶງ handle ຝັ່ງຜູ້ຜະລິດຕາມເລກໝາຍກໍຕໍ່ເມື່ອ ticket ຖືກສົ່ງກັບຄືນ ກ່ອງຈົດໝາຍເຂົ້າຈະຖືກຍົກເລີກການລົງທະບຽນກໍຕໍ່ເມື່ອປິດ ticket ທີ່ມາຊ້າຈະຖືກປ່ອຍຢູ່ບ່ອນນັ້ນໂດຍຝັ່ງຜູ້ສົ່ງ。

`ExecError` ແຍກ task cancel, task panic, ຕາດ missing executor ແລະ executor ຖືກປິດ; ຢູ່ `std` ຈະ convert ເປັນ `std::io::Error`, ຢູ່ bare-metal ຈະ convert ເປັນ `hio_trait::IoError`, ແລະ ຂຶ້ນ reason ຕັ້ງໄວ້ໃນ raw system code field, `JoinResultExt` ຈຶ່ງຍັງສາມາດແຍກ cancel ກັບ panic ໄດ້. `TaskWakeRef` ຄົງເປັນ zero-atomic handle ຄວາມຍາວ 8 ບາຍ, `TaskHdr` ຄົງ 56 ບາຍ, ທັງສອງຖືກ pin ໂດຍ `assert_size!` ໃນ compile time.

## ລາຍລະອຽດການປະເມີນປະສິດທິພາບ

${ ./bench/detail.md }
