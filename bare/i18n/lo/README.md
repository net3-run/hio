# hio_bare

ເບຍ bare-metal ແລະ unikernel ຂອງ hio. ມັນໃຊ້ `BarePlatHook` ທີ່ປະກອບໂດຍຄອມໂມໂທເວລະດັບເປັນ ແທນການຕັ້ງສັ່ງ OS: ໂມງ monotonic, ເກີດ `sevl`/`wfe` ຕື່ນກະລັງສັ້ນ, `wfi` ເຈັບສູນຍາວ ແລະ ເລກກະຕິລະຫວ່າງ core, ລວມທັງຮຽງສຳເລັດສອງຊ່ອງຂອງເຄື່ອງ block ແລະ ເຄື່ອງເຣເຊ. ຄວາມສາມາດທາງດ້ານ: ການລາຍການ volume, ການຝ່າງ mount, ຊ່ອງຄວາມຈື່ຮ່ວມ, ການແຍກຫຼາຍ, console ແລະ ສັນຍານ ກຳນົດເຂົ້າຜ່ານ hook ຕາມດ້ານທີ່ປຽບໄດ້ ໂດຍບໍ່ຈຳເປັນຈູງເຄື່ອງທຸກເຄື່ອງເຂົ້າໂຄງສະໜາດດຽວກັນ.

Driver ຂຶ້ນກັບ `core` ແລະ `alloc` ເທົ່ານັ້ນ, ສາມາດ compile ໄດ້ໂດຍກົງເທິງ `target_os = "none"`. Submission ຍັງຄົງເປັນຂອງ loop thread: runtime ເອີ້ນ descriptor ຈາກ submission queue ແລ້ວ program device, ຫຼັງຈາກ device ສຳເລັດ ກັບຄຶ້ນ `BareDoneItem` ໄປ completion ring ຂອງ hook, hook ເຮັດພຽງ interrupt-side ops ທີ່ບໍ່ allocate ແລະ ບໍ່ lock. Domain hooks ຖືກ execute ຢ່າງ sync ເທິງ owner core, ສາມາດ hold board-level lock ໄດ້ໜ້ວໜາ, ແຕ່ບໍ່ໄດ້ block ຫຼື sleep.

## ລັກສະນະຫຼັກ

- Submission ring ທັງສອງ ແລະ completion ring ທັງສອງ: ແຖບ request ຂອງ block device ແລະ network ຕັ້ງຮູ້ບໍລິສັດໃຫ້, board-level code ເອີ້ນ descriptor ຕາມ queue, ເບື້ອງ interrupt ເອີ້ນ completion ຕາມ slot key.
- Slot table ຂະຫຍາຍຕາມຄວາມຕ້ອງການ: ເວລາ driver ເລີ່ມຕົ້ນບໍ່ reserve slot, capacity ຂະຫຍາຍຕາມ page ເວລາ write ຄັ້ງທຳອິດ ຈົນເຖິງ `sq_cap` ຂີດເທິງ, slot address ຄົງທີ່ທົ່ວຊ່ວງຊີວິດຂອງ descriptor.
- Generation ປ້ອງກັນ reuse: ເວລາ release slot ເພີ່ມ generation, ຫຼັງຈາກ cancel task ທີ່ completion ເດີອັດ ຖືກຈັດເປັນ stale completion ເພາະ generation ບໍ່ກົງ, ບໍ່ມີທາງ hit slot ທີ່ຖືກ reuse.
- Zero lost wake: ກ່ອນ sleep ກວດໄຂ wake generation ແລະ completion count ໃນ critical section ແດ່ດຽວ, short wait ໃຊ້ `sevl`/`wfe`, long wait ໃຊ້ `wfi` ພ້ອມ inter-core interrupt.
- Orthogonal features: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` ຕ່າງເປັນຂອງຕົນເອງ; ໂດຍ default ທຸກວ່າປິດ, ສາມາດ combine ໄດ້ກັບ `aarch64-unknown-none` ແລະ `x86_64-unknown-none`.
- Domain hooks ທີ່ສາມາດແກ້ໄຂໄດ້: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` ສົມຜ່ານ `BareDriver::set_*_hook` (ຫຼື `with_*_hook`); ເວລາ hook ທ່າງຕົ້ນ, ຄວາມສາມາດທີ່ກ່ືກັບກັບຄຶ້ນ `Unsupported`, `cap()` ກໍປິດຄວາມສາມາດນັ້ນຕາມ.
- Handle ownership validation: mount watch ແລະ signal watch handle ມີ owner id, ຖ້າໃຫ້ driver ອື່ນໃຊ້ ກັບຄຶ້ນ `InvalidInput`, ບໍ່ມີທາງ operate slot ທີ່ບໍ່ກ່ຶກັບ.
- ບໍ່ມີການຕາມລັບມາດຕະຖານ: ການຜິດພາດພາຍໃນຂອງ driver ຄ່ງ `Display` ໂດຍມື ແລະ ປ່ຽນເປັນ `hio_trait::IoError`, ຮັກສາເລກສະຖານະຕັ້ງເດີມຂອງເຄື່ອງ; hook ຕາມດ້ານກັບຄືນ `IoResult` ຕັ້ງໜ້າ, ໂຄງສະໜາດບໍ່ສະແດງ enum ການຜິດພາດພາຍໃນ.

## ໂຄງສ້າງໄຟລ໌

| ໄຟລ໌ | ນາມ |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs` | Module export ແລະ public interface. |
| `src/hook.rs` | `BarePlatHook`, `BareDoneItem` ແລະ `BareNullHook` ທີ່ portable. |
| `src/driver.rs` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake` ແລະ slot table. |
| `src/future.rs` | Operation task ທີ່ຖ້າ completion: state, fixed-size result, read buffer ແລະ write buffer. |
| `src/error.rs` | Internal error classification ແລະ completion status decoding. |
| `src/event_queue.rs` | Event queue ທີ່ mount, directory ແລະ console ສ່ວນກັນໃຊ້. |
| `src/op.rs` | Descriptor opcodes, option bits ແລະ completion flags. |
| `src/fs.rs` | `FsDriver` implementation ແລະ `BareFile`. |
| `src/fs_bulk.rs` | `FsBulkDirDriver` implementation: bulk directory ແລະ volume info. |
| `src/net.rs` | `NetDriver` implementation, `BareSock`, `BareUnboundSock` ແລະ `BareBufPool`. |
| `src/watch.rs` | `WatchDriver` implementation, `BareDirWatch` ແລະ directory event queue. |
| `src/mount.rs` | `MountWatchDriver` implementation, `BareMountWatch` ແລະ hot-plug event queue. |
| `src/shm.rs` | `ShmDriver` implementation ແລະ `BareShmRegion`. |
| `src/proc.rs` | `ProcSpawnDriver` implementation ແລະ exit status query. |
| `src/tty.rs` | `TtyDriver` implementation, `BareRawGuard` ແລະ console event queue. |
| `src/signal.rs` | `SignalDriver` implementation, `BareSignal` ແລະ interrupt bitmap delivery. |
| `tests/bare_sim.rs` | Deterministic simulation: completion injection, inter-core interrupt, timeout ແລະ cancellation. |
| `tests/bare_ext_sim.rs` | Domain hooks simulation: volume enumeration, mount, shared page, task, console ແລະ signal. |

## ການໃຊ້ ແລະ interface

Board-level code ຕັດຕິ້ງ hooks ກ່ອນ, ຈາກນັ້ນກ້າວ driver ໃຫ້ loop thread:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// ສະແດງ board-level hooks: ຕົວກະທັດຖາມທຸກໆອ່ານ ຫຼື ດຳເນີນ hardware ທີ່ກ່ືກັບມັນ.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // ອ່ານ board-level timer
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // ຕັກເລີຍ sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // ກວດໄຂ wake generation ໃໝ່, ຫຼັງຈາກນັ້ນ wfi ຫຼື hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // ຕັກເລີຍ inter-core interrupt
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // ປ່ຽງ block completion ທີ່ຍັງຕົກຄຶ້ນໄປ out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // ປ່ຽງ network completion ທີ່ຍັງຕົກຄຶ້ນໄປ out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Loop thread ການ flush staged descriptor ກ່ອນ, ໃຊ້ມັນ program device, ການຖ້າ completion ຫຼື cross-core wake.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // ໃຊ້ item_li[..n] program block device.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` ຮັບ `Arc<dyn BarePlatHook>`, board-level code ສາມາດ hold handle ຂອງ hook ແດ່ດຽວສຳລັບ interrupt injection, ແຕ່ loop thread ຍັງຄົງ hold `Rc<BareDriver>`.

### Driver

- `new` / `new_on`: ຕັ້ງ driver ແລະ wake handle ຕາມ `DriverCfg`, logical processor ໂດຍ default ເປັນ 0.
- `with_shared_hook`: ຕັ້ງ driver ໂດຍໃຊ້ shared hook, ເພື່ອໃຫ້ board-level ຮັບຮູ້ interrupt entry.
- `now_ns`: ອ່ານ board-level monotonic clock, ຕອບສະໜອງ `Clock` ດ້ວຍ.
- `flush_submit`: ປ່ຽງ staged descriptor ໄປ submission queue ທີ່ສາມາດເອີ້ນໄດ້; ເວລາ `submit_all` ເປັນ false ກຳຈັດ move ຕາມ 32 ຕົວ.
- `drain_blk_submit_li` / `drain_net_submit_li`: ເອີ້ນ descriptor ຕາມ device class, ກັບຄຶ້ນຈຳນວນທີ່ຖືກຂຽນ.
- `submit_wait`: submit ກ່ອນ, ຈາກນັ້ນ drain completion ring ທັງສອງ; ເວລາບໍ່ມີ completion ເຂົ້າ short wait ຫຼື `wfi` ຕາມ timeout, ຖ້າຖືກ inter-core interrupt ເຕີນ ກັບຄຶ້ນ 0.
- `live_slot_cnt` / `stale_cnt` / `reaped_cnt` / `stage_cnt` / `submit_cnt`: ຈຳນວນ in-flight slots, stale completions, reaped completions, staged descriptors ແລະ pending descriptors.
- `local_wake`: ກັບຄຶ້ນ `BareWake` ທີ່ຊີ້ໃຫ້ loop ນີ້.

### Platform ແລະ Topology

- `BarePlatform<H>` ຕັ້ງ `Platform`: `probe_topo` ກັບຄຶ້ນ single-core `BareTopo`, `new_driver` ໃຊ້ `H::default()` ຕັ້ງ hook; board ທີ່ຕ້ອງ runtime parameters ໃຊ້ `BareDriver::new_on` ໂດຍກົງ.
- `BareTopo::with_core_cnt` ຕັ້ງ homogeneous performance cores, `with_cpu_li` ຮັບ processor table ທີ່ board ມີມາ; `pin_current` ຕັກໄວ້ core ທີ່ກຳລັງຢູ່, `pin_verify` ກວດໄພ record.
- `BareWake` ຕັ້ງ `RemoteWake`: `wake` ເພີ່ມ wake generation ແລະ ຕັກເລີ້ຍ inter-core interrupt, `wake_from_core` ເວລາ source core ແມ່ນ owner core ໃຊ້ `sev`.

### ລະບົບໄຟລ໌

ເມື່ອ enable `fs` ຕັ້ງ `FsDriver`, handle type ເປັນ `BareFile`, `Cap::direct_io` ເປັນ true.

- open, read, write, sync, adjust length, prealloc, access hint ແລະ close ທັງໝົດຜ່ານ block submission queue, buffer ແລະ path ຖືກ hold ໂດຍ task ກ່ອນ completion.
- `file_stat` ແລະ `fs_stat` ສ່ວນ `FileStat` ທີ່ device ຂຽນກັບ ຈາກ slot result buffer; result buffer ຄົງທີ່ 128 bytes.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` ແລະ `fs_sync_dir` ສ່ວນ status ເທົ່ານັ້ນ.
- `fs_read_dir` ກັບຄຶ້ນ `Unsupported`: directory record ໃຊ້ filename ທີ່ variable-length, fixed-size descriptor ABI ບໍ່ສາມາດ express ໄດ້, board ຕ້ອງມີ record format ຂອງຕົນເອງ.

### ໄລ້ແຜ່ນເຕັບ

ເມື່ອ enable `net` ຕັ້ງ `NetDriver`.

- `sock_open` ແບ່ງ socket pair id ແລະ ນຳ control descriptor ໄປ network submission queue, option bits ເບິ່ງໃນ `op` module; `sock_adopt` ປ່ຽນ unbound handle ເປັນ `BareSock` ທີ່ loop ມີ.
- `buf_pool_new` ກັບຄຶ້ນ `BareBufPool`, ຕັກໄວ້ chunk count ແລະ bytes per chunk; ຖ້າ chunk count ຫຼື bytes per chunk ເປັນ 0 ຄືນຈຳ. `ManagedBuf` ເປັນ `Vec<u8>`.
- `sock_close` ຜ່ານ network completion ring, ຫຼັງຈາກສຳເລັດ ກັບຄຶ້ນ handle.

### ການລະວັງ

ເມື່ອ enable `watch` ຕັ້ງ `WatchDriver`.

- `dir_watch_open` ຕັກໄວ້ path ແລະ filter bits, ຄືນຈຳ filter ເປັນແປະ; board ເມື່ອ loop thread ເອີ້ນ directory change ແລ້ວ ໃຊ້ `inject_dir_event`, driver latch event ແລ້ວ wake task ທີ່ກ່ືກັບ.
- ເວລາ watch handle drop ລ້າງ events ແລະ waiters ຂອງຕົນເອງ, ເຖິງບໍ່ໄດ້ `dir_watch_close` ຢ່າງ display ກໍບໍ່ມີ residue.
- `dir_watch_next` ຕັ້ງແຕ່ເອີ້ນ events ທັງໝົດຂອງ watch ນັ້ນ; ເວລາ task ຖືກ cancel ລ້າງພຽງ waiters, ບໍ່ມີ event ທີ່ຍັງຢູ່.
- `dir_watch_close` ເປັນ idempotent, events ຫຼັງຈາກ close ຖືກ discard, wait ຕໍ່ໄປກັບຄຶ້ນ `Closed`.
- `proc_wait_exit` ແລະ `raw_fd_wait` ຜ່ານ network completion ring, ແຍກ decode exit status ແລະ readiness flag; ຖ້າ enable `proc` ແລະ ມີ hook, `proc_wait_exit` ຖາມ `BareProcHook::wait_exit` ກ່ອນ, ເວລາ hook ກັບຄຶ້ນ `Unsupported` fallback ໄປ completion ring.

### Domain hooks

Domain hooks ທັງໝົດຖືກ preserve ໃນ driver ຕາມ `&'static dyn`, ສົມຜ່ານ `set_*_hook`, ກັບຄຶ້ນ driver ເອງຜ່ານ `with_*_hook`. ເວລາ hook ທ່າງຕົ້ນ ເວັ້ນແທ້ກັບກັບຄຶ້ນ `Unsupported`, `IoDriver::cap()` ກໍ clear bit ທີ່ກ່ືກັບ; `CAP` constant ຍັງສະທ້ອນ compile-time feature.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` ແລະ `volume_info` ສະໜັບສະໜູນ `FsBulkDirDriver`; `mount_list` ໃຫ້ initial snapshot ສຳລັບ mount watching. Directory records ຜ່ານ board-level read-only volume layer ເປັນ direct, ບໍ່ຜ່ານ block descriptor.
- `MountWatchDriver` (`watch`): `mount_watch_open` ຄັ້ງທຳອິດໃຊ້ hook seed snapshot; board ງາວ `inject_mount_event` ສຳລັບ hot-plug, driver ປັບ snapshot ແລ້ວ wake waiting task. ເວລາ backlog ຂອງ watch ເອກະສານເໜີກວ່າ 8 ຕົວ fold ເປັນ `Overflow` ເອກະສານ, caller ຕ້ອງອ່ານ `mount_list` ອີກຄັ້ງ. Handle ມີ owner id, ໃຫ້ driver ອື່ນ ກັບຄຶ້ນ `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` ກັບ direct-mapped base address ແລະ physical handle ຈາກ reserved physical page pool; driver ກວດ alignment ແລະ length, ເວລາ `BareShmRegion` drop ກັບຄຶ້ນ quota ຜ່ານ `shm_free`. Default alignment 4 KiB, `shm_create_aligned` ໃຊ້ໄດ້ຮອດ 16 KiB; `shm_from_raw` ຕັດຕິ້ງ transferred region ຜ່ານ `shm_adopt`, ໂດຍ default ກັບຄຶ້ນ `Unsupported`.
- `BareProcHook` (`proc`): `spawn` ກັບຄຶ້ນ pid ແລະ std stream pipe handles, `signal` ຕັກເລີ້ຍ `ProcSignal`, `wait_exit` ງາວ `ProcExitStatus`; `proc_wait_status` expose exit status query.
- `BareConsoleHook` (`tty`): `info` ກັບຄຶ້ນ `TtyInfo`, `set_raw` ກັບຄຶ້ນ raw state ກ່ອນ switch; ເວລາ `BareRawGuard` drop ກຳລັງ restore state ນັ້ນ, ສາມາດ nest ໄດ້ຢ່າງປອດໄພ. Board ງາວ `inject_tty_event` ສຳລັບ key press, abort key ຫຼື window size change, `tty_next_event` ຕັກເລີ້ຍ waiting task.
- `BareSignalHook` (`signal`): Interrupt handler ຕັ້ງແຕ່ set ໃນ atomic bitmap, `take_pending` ລ້ຽງອອກໃນ loop core; driver latch ທຸກ signal ຕົວໄປ watch ທີ່ request ມັນ ແລະ wake task, ສັນຍານຊ້ຳເໜືອຖືກ merge. `inject_signal`/`inject_signal_set` ໃຫ້ loop thread ຕັກເລີ້ຍໂດຍກົງ. Watch handle ກວດ owner ແດ່ດຽວ, external handle ກັບຄຶ້ນ `InvalidInput`.

## Descriptor ABI

`BareSubmitItem` ເປັນ `#[repr(C)]` 12-field descriptor (ມີ `_pad` ເປັນ explicit padding field), `slot_key` ເປັນ 0 ຄວາມໝາຍ control ເທົ່ານັ້ນ, ບໍ່ reclaim completion. `op` module ໃຫ້ stable opcodes:

- File operations 1 ຫາ 16, network operations 32 ແລະ 33, watch operations 48 ແລະ 49.
- `flag` ສຶງ open options, sync level, access hint ຫຼື readiness direction; `handle` ເປັນ file, socket, watch ຫຼື process handle; `off` ແລະ `arg0`, `arg1` ສຶງ offset ແລະ additional scalars; `addr` ແລະ `len` ທຳເນີ່ input, `out_addr` ແລະ `out_len` ທຳເນີ່ fixed-size output.

`BareDoneItem` ເປັນ `#[repr(C)]` 16-byte record: `slot_key` ກັບຄຶ້ນ slot, `res` ເປັນ byte count, handle ຫຼື negative status, `flag` ເປັນ readiness ຫຼື exit flag. Negative status ກັບຄຶ້ນເປັນ `IoError`, original code ຍັງຢູ່.

## ຄວາມຂຶ້ນກັບ ແລະ state

ຕາມລັບມາດຕະຖານ [hio_trait](https://crates.io/crates/hio_trait) ແລະ [hio_slab](https://crates.io/crates/hio_slab) ເທົ່ານັ້ນ, ທັງສອງປິດ default features。

ຕາຕະລາງ slot ສຳເລັດ ແຊ້ມື່ນໆ `hio_slab::PagedSlab` ແລະ `InFlightSlot`；slot ສັນຍານ ແຊ້ມື່ນໆ `SignalTable`；ຕາດັ່ງກິດຈະການ mount, console ແລະ directory ແຊ້ມື່ນໆ `GenSlab` ກວ່າ `VecDeque`。ການກວດສອບ generation ແລະ ການປ່ຽນ wake ຈຶ່ງ implement ໃນ shared layer ພຽງຄັ້ງດຽວ, ເງື່ອນໄຂ `no_std` ແລະ `alloc` ບໍ່ປ່ຽນ。
