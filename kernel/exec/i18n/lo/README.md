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
- ການຕັ້ງເວລາແບບຄົງທີ່: ກົງລໍ້ເວລາແບບບິດແມັບ 4 ລະດັບ 64 ຊ່ອງ ໃຊ້ພື້ນທີ່ທັງໝົດ 4 KB, ເວລາສິ້ນສຸດຕໍ່ໄປຖືກຄຳນວນໄດ້ພຽງຄັ້ງດຽວໂດຍການໝູນບິດແມັບ ແລະ ການນັບໂຕສູນທ້າຍ, ຊ່ອງວ່າງທັງໝົດຖືກຂ້າມ; ຍັງມີ `TimerSlot` ອິດສະຫຼະທີ່ສາມາດຕິດຕັ້ງໃໝ່ ແລະ ຍົກເລີກຢູ່ກັບທີ່ໄດ້. `with_tick_ns` ສາມາດປ່ຽນຂັ້ນເວລາເປັນ 250 µs ຫຼື 500 µs, ໂຄງສ້າງ 4 ລະດັບ 64 ຊ່ອງ ແລະ ການໃຊ້ 4 KB ຍັງຄົງເກົ່າ, ໄລຍະເວລາສູງສຸດທີ່ວົງຈອນໜຶ່ງສາມາດສະແດງໄດ້ຈະສັ້ນລົງຕາມຂັ້ນເວລາ; ເວລາສິ້ນສຸດແບບນອກຂັ້ນຈະໄປຜ່ານເສັ້ນທາງໄວແບບນາໂນວິນາທີ, ຕອນທີ່ຍັງບໍ່ຮອດເວລາລິສັດແບບເຊື່ອມຈະຖືກເກັບໄວ້ບໍ່ປ່ຽນ, ຕອນລະເບີດຂ້າມລະດັບຈະແຈກຈ່າຍລິສັດແບບເຊື່ອມທີ່ໝົດເວລາທັງໝົດໃໝ່ເປັນກຸ່ມ, ພາຍໃນຊ່ອງດຽວກັນຍັງຮັກສາລຳດັບ FIFO. ການຍົກເລີກເປັນກຸ່ມຈະຄຳນວນໃໝ່ພຽງຄັ້ງດຽວຫຼັງເອົາຄ່ານ້ອຍສຸດປັດຈຸບັນອອກ, ເພື່ອຫຼີກລ່ຽງການກວດຄືນໃໝ່ເອກະລາດ.
- ນາຍົກແບບຊັກຊ້າ ແລະ ຮູກຫຼັງຕື່ນ: `now_ns` / `now_ms` ອ່ານນາຍົກທີ່ເພີ່ມຂຶ້ນຢ່າງຕໍ່ເນື່ອງທີ່ຜູ້ດຳເນີນງານແຕ່ລະວົງຈອນໄດ້ເກັບໄວ້, `wall_clock_us` / `wall_clock_ms` ໃຊ້ການປັບແບບຊັກຊ້າເພື່ອຫຼີກລ່ຽງການເອີ້ນລະບົບ `clock_gettime` ດ້ວຍຄວາມຖີ່ສູງ; `register_wake_hook` ໃຫ້ສິດສູດປະຕິບັດ ຫຼື ເຄື່ອງຈັກສະຖານະລົງທະບຽນຟັງຊັນເອີ້ນກັບຊັບພະຍາກອນຕ່ຳຕາມໄລຍະສະໜາມຫຼັງນິວເຄລຍຕື່ນກັບມາ.
- ການຈັດສັນແບບຈັດກຸ່ມຕາມນ້ຳໜັກ: ກຸ່ມຊ່ວຍຈັດສັນຈະເລືອກໂຕດີທີ່ສຸດຕາມເວລາດຳເນີນງານສຳຜັດທີ່ຫານນ້ອຍສຸດ, ການປ່ຽນຄ່າສ່ວນແບ່ງໃຊ້ຄ່າປີ້ນກັບແບບຈຸດຄົງທີ່ທີ່ຄຳນວນໄວ້ລ່ວງໜ້າ, ເຊິ່ງການຄູນບວກໜຶ່ງຄັ້ງ ແລະ ເລື່ອນຂວາໜຶ່ງຄັ້ງກໍພຽງພໍ, ບໍ່ຕ້ອງຫານຈຳນວນເຕັມອີກ; ແຕ່ລະການສອບຖາມຈະຄິດໄລ່ຕາມຄວາມແຕກຕ່າງຂອງນາຍົກ, ການຄິດໄລ່ແຕ່ລະຄັ້ງມີຂອບເຂດເທິງຄືຊິ້ນແບບຮ່ວມມື, ເວລາທີ່ແກນຖືກລະບົບປະຕິບັດການຍຶດບໍ່ຖືກບັນທຶກເຂົ້າກຸ່ມທີ່ຖືກຍຶດ; ການຂັດຂວາງແທ້ຈິງໃນ poll ກໍຄິດໄລ່ພຽງໜຶ່ງຊິ້ນເຊັ່ນກັນ, ເພາະມັນໄດ້ໃຊ້ແກນໜຶ່ງໝົດແລ້ວ, ໜ້າວຽກຂັດຂວາງຄວນມອບໃຫ້ຊຸດຂັດຂວາງ; ແກນທີ່ບໍ່ເຄີຍໃຊ້ກຸ່ມຊ່ວຍຈະຂ້າມການຣີເຊັດທອນວ່າງໄປໂດຍສິ້ນເຊີງ.
- Idle memory reclaim: 1 Hz reclaim hook ຈະ advance ຕາມ loop, slot table, buffer pool ຫຼື driver ຈະ borrow ນີ້ ກັບ free physical memory, ບໍ່ຕ້ອງ dedicated timer task; hook ໃນ dense slot table ທີ່ມີ epoch, unregister ແລະ liveness check ລ້ວນໆ constant time, tick snapshot ຊ້າຍໃຊ້ same buffer, stable runtime ບໍ່ allocate ອີກ; task slot table ຂອງ idle size class ຍັງຕັ້ງຢູ່ເທື່ອນ tick ນີ້, ແລະ ເຖັງແຕ່່ວກມີ cache block ນັ້ນ ຈຶ່ງ ຕັ້ງ next reclaim time ໃນ spin ceiling.
- Lazy start blocking pool: first blocking task ຈຶ່ງ create worker thread, idle timeout ຫຼັງ thread ຈະ exit ຊ້າຍ, core ທີ່ບໍ່ໃຊ້ blocking capability ບໍ່ມີ residual thread; result ຜ່ານ lock-free single-value channel ກັບຄືນ, waiting side ບໍ່ lock ໃນ poll, cancel ແລະ pool close ຈຶ່ງ convert ເປັນ explicit error.
- ການປິດຢ່າງມີລຳດັບ: Executor ປິດການປຸກຮາກກ່ອນ ຈາກນັ້ນຍົກເລີກວຽກທີ່ຍັງເຄື່ອນໄຫວ ລ້າງວົງລໍ້ເວລາ ລໍຖ້າໃຫ້ເທຣດຜູ້ເຮັດວຽກສິ້ນສຸດ ແລະ ສຸດທ້າຍຈຶ່ງປ່ອຍໄດຣເວີ ການປຸກທີ່ມາຊ້າຈະກະທົບສະເພາະສັນຍານທີ່ປິດແລ້ວເທົ່ານັ້ນ。
- `no_std` + `alloc` dual track: ດ້ວຍ default `std` feature ຈະ provide system clock, blocking thread pool ແລະ std lib error conversion; ຕັ້ງ default feature off, scheduling kernel, time wheel ແລະ ticket inbox ຈະ compile ຈ້າງຂຶ້ນ, local state ຈະດູດດູນເຊິ່ງຢູ່ໃນ unified slot interface ໜຶ່ງ, bare-metal platform ສາມາດ `register_bare_tls_hook` ຕັ້ງ "current core id + per-core slot pointer" callback, ຖ້າບໍ່ຕັ້ງ ຈຶ່ງ fallback ໄປ core 0 built-in static slot.

## ໂຄງສ້າງໄຟລ໌

- `src/lib.rs`: ຂໍ້ຄວາມພາບລວມລະດັບພາກສ່ວນ ແລະ ການສົ່ງອອກອິນເຕີເຟສຳປະທານ.
- `src/task/`: ຫົວຂໍ້ໜ້າວຽກ, ການນັບອ້າງອີງແບບເລື່ອນ, ເຄື່ອງຈັກສະຖານະ ແລະ ຫຼັກຖານໜ້າວຽກດັ້ງເດີມ.
- `src/slab.rs`: ແຄຊຊ່ອງໜ້າວຽກຕາມໄລຍະຂະໜາດຂອງແຕ່ລະແກນ, ການແບ່ງກ້ອນໜ້າ 16 KiB ແລະ ການຟື້ນຄືນລະດັບໜ້າ.
- `src/tls.rs`: ຊ່ອງສະຖານະສະເພາະແກນແບບເອກະພາບ, ສະຖານະສະເພາະເທຣດຂອງໂຮສ ແລະ ຟັງຊັນເອີ້ນກັບຂອງຊ່ອງແບບບໍ່ມີເຄື່ອງຈັກ.
- `src/cold_mutex.rs`: ການລັອກແບບເສັ້ນທາງເຢັນ: `Mutex` ຂອງໂຮສ ຫຼື ລັອກແບບໝູນວຽນໜຶ່ງໄບບໍ່ມີເຄື່ອງຈັກ.
- `src/portable.rs`: ການຫາຈຸດປະສານໃນສະຖານະຕົກຕະລຶງ, ການສິ້ນສຸດເມື່ອການນັບອ້າງອີງເກີນຂອບເຂດ ແລະ ການຖອຍກັບໂດຍການຍອມປ່ອຍ.
- `src/waker.rs`: ຕາຕະລາງການຕື່ນແບບສອງເສັ້ນທາງ, ຜູ້ຕື່ນແບບຢືມ ແລະ ກ່ອງຮັບຕັ່ວຂ້າມແກນ.
- `src/queue/`: ວົງແຫວນຄວາມພ້ອມ, ລິສັດແບບເຊື່ອມເກີນຂະໜາດ, ງົບປະມານແບບຮ່ວມມື ແລະ ບໍລິບົດຂອງແກນ.
- `src/timer/`: ກົງລໍ້ເວລາ, ພື້ນຖານການນອນ ແລະ ເວລາໝົດ, ການຕັ້ງເວລາເປັນວົງຈອນ ແລະ ຮູກຟື້ນຄືນ.
- `src/blocking.rs`: ຊຸດເທຣດຂັດຂວາງທີ່ສ້າງຕາມຄວາມຕ້ອງການ ແລະ ປິດເມື່ອວ່າງ (ມີພຽງ `std`).
- `src/exec/`: ວົງຈອນຜູ້ດຳເນີນງານ, ນາຍົກລະບົບ ແລະ ລຳດັບການປິດ.
- `src/join.rs`: ຫຼັກຖານການເຊື່ອມຕໍ່ໜ້າວຽກ ແລະ ການຂະຫຍາຍຜົນລັບ.
- `src/comb.rs`: `join`, `try_join`, `select` ແລະ `Either` ແບບບໍ່ຈັດສັນໜ່ວຍຄວາມຈຳ.
- `src/error.rs`: ເຫດຜົນຄວາມລົ້ມເຫຼວຂອງໜ້າວຽກ.
- `examples/exec_loop.rs`: ການສະແດງຜົນຄົບຖ້ວນ: ການສ້າງໜ້າວຽກຍ່ອຍ, ການຍອມປ່ອຍ, ການຕັ້ງເວລາ, ການຂັດຂວາງ ແລະ ການລ້າງຂໍ້ມູນຕອນປິດ.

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
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` ມີຢູ່ພຽງໃນ `std`.

ຄິວສຳເລັດຖືກຂັບເຄື່ອນໂດຍ `CoreContext::drive_budget` ແລະ `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` ແລະ `clear` ເປັນລາຍລະອຽດການຈັດວາງພາຍໃນ crate. `drive_budget` ສົ່ງຄືນ `DriveStat { polled, has_more }`. `COOP_BUDGET` ເປັນງົບປະມານແບບຮ່ວມມືສຳປະທານ; ຄວາມຈຸວົງແຫວນ, ຂອບເຂດເທິງການເອົາ LIFO ແລະ ຮູບຮ່າງຄົງທີ່ແມ່ນຄ່າຄົງທີ່ການຈັດວາງພາຍໃນ crate, ບໍ່ໄດ້ຖືກຕັ້ງຊື່ຈາກພາຍນອກ.

`spawn_local` ແລະ `try_spawn_local` ສ້າງ task ໄປ context ທີ່ເຂົ້າຢູ່ໃນປັດຈຸບັນ, `yield_now` ຢ່າງໃຫ້ໜຶ່ງຄັ້ງ ແລະ ສົ່ງການຈັດຮຽບໃໝ່ໄປດ້ານ FIFO. `RawTask` ໃຫ້ການແຈ່ງ task-level, ລີ້ງ, ເຕືອນ ແລະ ຕໍ່ເຊື່ອມ; `TaskSched` ແມ່ນ scheduler contract ທີ່ task ມ້ວງໄວ້, `TaskHdr` ແມ່ນ task header ຄວາມຍາວຕັ້ງໄວ້ 56 ບາຍ, `current_owner_id` ຜູ້ໃຫ້ຄຸນຄ່າກັບ owner id ຂອງເສື່ອງໃນປັດຈຸບັນ.

ຕາເຮັດວຽກ join ທີ່ລໍຖ້າ `JoinHandle<T>` ຈະຖືກຈັດຮຽບໄປດ້ານ FIFO ຜ່ານການເຕືອນຈົບ ແທນທີ່ຈະໄປ slot ເຕືອນໃດໃກ້: ຕາເຮັດວຽກລະດັບດຽວທີ່ເລີ່ມຈົບສ່ວນຫຼາຍຈະສຸດໃນ round ເດີ່ນດູ່ນ, ກ່ອນຢ່າງ joiner ຈະເຮັດໃຫ້ມັນ block ອີກ. `JoinHandle<T>` ຕັ້ງ `Future<Output = ExecResult<T>>`, ຢູ່ `std` alias ນີ້ແມ່ນ `io::Result<T>`, ຢູ່ bare-metal ແມ່ນ `hio_trait::IoResult<T>` ທີ່ບໍ່ຂຶ້ນກັບ allocation; ໃຫ້ `is_finished`, `cancel`, `detach` ແລະ `abort`. `JoinResultExt` ໃຫ້ `exec_error`, `is_cancelled`, `is_panicked` ແລະ `unwrap_or_cancel` ໃນ result, ໃຫ້ cancel ແລະ panic ສາມາດແຍກກັນໄດ້.

### ການຈັດເວລາ

`TimerWheel` ເປັນກົງລໍ້ເວລາແບບບິດແມັບ 4 ລະດັບ, `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` ກວມຄອບການຕິດຕັ້ງ, ການຍົກເລີກ, ການເລື່ອນໄປ ແລະ ການສອບຖາມ; `SLOT_CNT` ແລະ `WHEEL_SPAN` ເປັນຄ່າຄົງທີ່ການຈັດວາງພາຍໃນ crate, `NS_PER_TICK` ເປັນຂັ້ນເວລາເລີ່ມຕົ້ນສຳປະທານ, `NS_PER_TICK_NZ` ເປັນຮູບແບບ `NonZeroU64` ທີ່ຜູ້ສ້າງຂັ້ນເວລາໃຊ້; `tick_ns` ແລະ `span_ns` ລາຍງານຂັ້ນເວລາຕອນດຳເນີນງານ ແລະ ໄລຍະເວລາດົນສຸດທີ່ສາມາດສະແດງໄດ້. `WHEEL_SPAN` ນັບໂດຍໃຊ້ຂັ້ນເວລາສະເໝີ (2²⁴ ໄພກ), ດັ່ງນັ້ນ `span_ns = WHEEL_SPAN × tick_ns`: ຄ່າເລີ່ມຕົ້ນ 1 ms ປະມານ 4.7 ຊົ່ວໂມງ, 250 µs ປະມານ 70 ນາທີ, 125 µs ປະມານ 35 ນາທີ.

`sleep` ແລະ `sleep_until` ຜູ້ໃຫ້ຄຸນຄ່າກັບ `Sleep` ທີ່ມີ `TimerNode` ພື່ອນໃນ, ບໍ່ allocate ເມມໍເຣ; node ຈະ initialize ໃນທີ່ດຶງເມື່ອ poll ຄັ້ງທຳອິດ, ຈຶ່ງ inner future ທີ່ ready ແລ້ວ, `Timeout` ທີ່ບໍ່ເຄີຍ poll ຈະຂຽນ deadline description ເທົ່ານັ້ນ, ບໍ່ build node, `node` ກ່ອນ poll ຄັ້ງທຳອິດ ຜູ້ໃຫ້ຄຸນຄ່າກັບ `None`. `timeout` ແລະ `timeout_at` ຜູ້ໃຫ້ຄຸນຄ່າກັບ `Timeout<F>`, ຜ່າຍ timeout ຈະ report `Elapsed`; `interval` ຜູ້ໃຫ້ຄຸນຄ່າກັບ `Interval`, `tick` ບູດຕາມ cycle ແລະ skip tick ທີ່ສະສົມ. `Deadline` ຍອມຮັບ `Instant` (ພຽງ `std` ເທົ່ານັ້ນ) ຫຼື ຄ່ານາໂນວິນາທີ.

`register_reclaim`, `try_register_reclaim` ແລະ `unregister_reclaim` ຈັດການຮູກຟື້ນຄືນ 1 Hz ທີ່ເຂົ້າໃນບໍລິບົດ, ຊ່ວງເວລາ `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` ລາຍງານຈຳນວນໂນດທີ່ຖືກກະຕຸ້ນ ແລະ ຈຳນວນຮູກທີ່ດຳເນີນການໃນການເລື່ອນໄປແຕ່ລະຄັ້ງ. ການລົງທະບຽນຈະຢູ່ໃນບໍລິບົດທີ່ເຂົ້າມາຕອນເອີ້ນ ຫຼື ບໍລິບົດທີ່ຕັ້ງຊື່ໂດຍ `Executor`/`CoreContext`; `ReclaimId` ທີ່ສົ່ງຄືນຈະບັນທຶກບໍລິບົດເຈົ້າຂອງ ແລະ ກີ່ສະຖານະທີ່ມີໄລຍະ, ແລະ ເປັນ `!Send`: ການຍົກເລີກຈະກວດສອບພຽງເຈົ້າຂອງ, ບໍ່ຂຶ້ນກັບວ່າບໍລິບົດປັດຈຸບັນແມ່ນອັນໃດ, ຫຼັງຈາກເຈົ້າຂອງຖືກທຳລາຍຈະສົ່ງຄືນ `false`.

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

ຕັ່ວຂ້າມແກນຈະຖືກສົ່ງໂດຍກົງໄປທີ່ຕົວຊີ້ຢູ່ໃນກ່ອງຮັບຂອງບັນທຶກໜ້າວຽກ, ບໍ່ຜ່ານຕາຕະລາງລົງທະບຽນໃດໆ ແລະ ບໍ່ມີການລັອກ; ກ່ອງຮັບຈະຖືກນຳໃຊ້ຄືນຕາມໄລຍະ, ຕັ່ວທີ່ໄລຍະບໍ່ກົງກັນຈະຖືກສົ່ງຄືນໃຫ້ຜູ້ສົ່ງເລີຍ, ດັ່ງນັ້ນຜູ້ຕື່ນທີ່ມາຊ້າຈະບໍ່ຂຽນລົງໃນບໍລິບົດໃໝ່; ເມື່ອບໍລິບົດຖືກທຳລາຍ, ກ່ອງຮັບຈະຖືກສົ່ງກັບໄປໃຫ້ຊຸດນຳໃຊ້ຄືນຂອງໂປຣເຊສ, ບໍ່ແມ່ນການຍົກເລີກ.

`ExecError` ແຍກ task cancel, task panic, ຕາດ missing executor ແລະ executor ຖືກປິດ; ຢູ່ `std` ຈະ convert ເປັນ `std::io::Error`, ຢູ່ bare-metal ຈະ convert ເປັນ `hio_trait::IoError`, ແລະ ຂຶ້ນ reason ຕັ້ງໄວ້ໃນ raw system code field, `JoinResultExt` ຈຶ່ງຍັງສາມາດແຍກ cancel ກັບ panic ໄດ້. `TaskWakeRef` ຄົງເປັນ zero-atomic handle ຄວາມຍາວ 8 ບາຍ, `TaskHdr` ຄົງ 56 ບາຍ, ທັງສອງຖືກ pin ໂດຍ `assert_size!` ໃນ compile time.

## ລາຍລະອຽດການປະເມີນປະສິດທິພາບ

${ ./bench/detail.md }
