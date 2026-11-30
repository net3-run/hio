# hio_bare

hio හි bare-metal සහ unikernel backend. එය බෝඩ-මට්ටම් කේතයෙන් සැපයෙන `BarePlatHook` එකක් මගින් OS system calls වෙනුවට භාවිතා කරයි: monotonic clock, `sevl`/`wfe` කෙටි wait, `wfi` දිගු sleep සහ core-to-core interrupts, එසේම block device සහ NIC සඳහා completion rings දෙක. volume එලැඹීම, mount monitoring, shared memory, task isolation, console සහ signals යන domain capabilities plugin-able domain hooks හරහා සම්බන්ධ කරන අතර, සියලු devices එකම interface එකට ආදානය කරන අවශ්‍යතාවයක් නොමැත.

Driver `core` සහ `alloc` වලට පමණක් dependency ඇති අතර, `target_os = "none"` මත සෘජුව compile වේ. Submission loop thread විසින් පාලනය වේ: runtime submission queue එකෙන් descriptor ලබා ගනී සහ device programming කරයි; device complete වන විට hook completion ring වෙත `BareDoneItem` පුරවයි; hook allocation-free, blocking-lock-free interrupt-side operations පමණක් කරයි. Domain hooks owning core මත synchronously execute වන අතර, board-level lock කෙටි කාලයක් සතුව තබා ගත හැක, නමුත් block හෝ sleep නොකළ යුතුය.

## මූලික ලක්ෂණ

- Submission rings දෙක සහ completion rings දෙක: block device සහ network requests වෙනස්ව queue වන අතර, board-level code queue වලින් descriptor ලබා ගනී, interrupt side slot key අනුව completion පුරවයි.
- On-demand slot table expansion: driver start වන විට slots reserve නොකරයි, initial write අනුව capacity page-wise `sq_cap` limit දක්වා වර්ධනය වන අතර, slot address සම්පූර්ණ descriptor lifecycle තුළ stable පවතී.
- Generation number anti-reuse: slot free වන විට generation increment වන අතර, task cancellation පසු late completion generation mismatch නිසා stale completion ලෙස count වන අතර, reused slot වලට hit නොවේ.
- Zero-loss wakeup: sleep පෙර එකම critical section මඟින් wakeup generation සහ completion count verify කරයි, කෙටි wait සඳහා `sevl`/`wfe`, දිගු wait සඳහා `wfi` සහ inter-core interrupt.
- Orthogonal features: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` සෑම එකක්ම independent; default එක සියල්ල off, arbitrary combinations `aarch64-unknown-none` සහ `x86_64-unknown-none` වෙත compile කළ හැක.
- Pluggable domain hooks: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` `BareDriver::set_*_hook` (හෝ `with_*_hook`) මඟින් attach වේ; hook නොමැති විට අදාළ capability `Unsupported` ට්‍රිකර් වන අතර, `cap()` ද අදාළ capability off කරයි.
- Handle ownership verification: mount watch සහ signal watch handles owner identifier දරන අතර, වෙනත් driver වෙත hand-off කළ විට `InvalidInput` ට්‍රිකර් වන අතර, අදාළ නොවන slots වලට misoperation නොවේ.
- ප්‍රමිති පුස්තකාලය යිෆිහන්ඩන්ට්සය: ධාවක අභ්‍යන්තර දෝෂ සඳහා අතකින් ලියූ `Display` ක්‍රියාකාරීත්වයක් සකසා `hio_trait::IoError` වෙත පරිවර්තනය කරයි, උපාංගයේ මුල් ප්‍රතිඵල කේතයන් රැකගනිමින්; ක්ෂේත්‍ර හුක්ස් සෘජුව `IoResult` වේ; පොදු මුහුණත අභ්‍යන්තර දෝෂ enum වි නිරූපණය නොකරයි.

## File layout

| File                     | Content                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Module exports සහ public interfaces.                                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` සහ portable `BareNullHook`.           |
| `src/driver.rs`          | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake` සහ slot table.        |
| `src/future.rs`          | Completion wait operations: state, fixed-length results, read buffer සහ write buffer.                 |
| `src/error.rs`           | Internal error classification සහ completion status decoding.                                         |
| `src/event_queue.rs`     | Mount, directory සහ console සඳහා common event queue.                                   |
| `src/op.rs`              | Descriptor opcodes, option bits සහ completion flag bits.                                   |
| `src/fs.rs`              | `FsDriver` implementation සහ `BareFile`.                                       |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` implementation: batch directory සහ volume info.                           |
| `src/net.rs`             | `NetDriver` implementation, `BareSock`, `BareUnboundSock` සහ `BareBufPool`.    |
| `src/watch.rs`           | `WatchDriver` implementation, `BareDirWatch` සහ directory event queue.                  |
| `src/mount.rs`           | `MountWatchDriver` implementation, `BareMountWatch` සහ hot-plug event queue.         |
| `src/shm.rs`             | `ShmDriver` implementation සහ `BareShmRegion`.                                 |
| `src/proc.rs`            | `ProcSpawnDriver` implementation සහ exit status query.                               |
| `src/tty.rs`             | `TtyDriver` implementation, `BareRawGuard` සහ console event queue.                  |
| `src/signal.rs`          | `SignalDriver` implementation, `BareSignal` සහ interrupt bitmap delivery.                   |
| `tests/bare_sim.rs`      | Deterministic simulation: completion injection, inter-core interrupts, timeout සහ cancellation.                         |
| `tests/bare_ext_sim.rs`  | Domain hook simulation: volume enumeration, mount, shared page, task, console සහ signal.             |

## Usage and interfaces

Board-level code initial hook implement කර, driver loop thread වෙත hand-off කරයි:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Board-level hook skeleton: each method reads or drives corresponding hardware.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Read board-level timer
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Trigger sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Re-verify wakeup generation, then wfi or hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Trigger inter-core interrupt
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Move pending block completions to out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Move pending network completions to out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Loop thread initial flushes staged descriptors, uses them to program the device, then waits for completion or cross-core wakeup.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Use item_li[..n] to program the block device.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` `Arc<dyn BarePlatHook>` ට්‍රිකර් කරන අතර, board-level code hook එකම handle interrupt injection සඳහා preserve කරන අතර, loop thread `Rc<BareDriver>` දිගටම holds.

### Driver

- `new` / `new_on`: `DriverCfg` අනුව driver සහ wakeup handle create කරයි, logical processor default zero.
- `with_shared_hook`: shared hook මඟින් driver create කරයි, board-level side interrupt entry preserve කිරීමට පහසුවයි.
- `now_ns`: board-level monotonic clock කියවයි, `Clock` ද සපුරයි.
- `flush_submit`: staged descriptors available submission queue වෙත move කරයි; `submit_all` false විට each time maximum 32 items move කරයි.
- `drain_blk_submit_li` / `drain_net_submit_li`: device category අනුව descriptor ලබා ගනී, written count ට්‍රිකර් කරයි.
- `submit_wait`: initial submit කර, completion rings දෙක drain කරයි; no completion විට timeout අනුව short wait හෝ `wfi` වෙත enter, inter-core interrupt wakeup විට zero ට්‍රිකර් කරයි.
- `live_slot_cnt` / `stale_cnt` / `reaped_cnt` / `stage_cnt` / `submit_cnt`: in-flight slots, stale completions, reaped completions, staged descriptors සහ pending descriptors count.
- `local_wake`: current loop වෙත pointer `BareWake` ට්‍රිකර් කරයි.

### Platform and topology

- `BarePlatform<H>` `Platform` implement කරයි: `probe_topo` single-core `BareTopo` ට්‍රිකර් කරයි, `new_driver` `H::default()` මඟින් hook construct කරයි; runtime parameters අවශ්‍ය boards සඳහා සෘජුව `BareDriver::new_on` භාවිතා කරයි.
- `BareTopo::with_core_cnt` homogeneous performance cores construct කරයි, `with_cpu_li` board processor table ට්‍රිකර් කරයි; `pin_current` current core record කරයි, `pin_verify` record verify කරයි.
- `BareWake` `RemoteWake` implement කරයි: `wake` wakeup generation increment කර inter-core interrupt trigger කරයි, `wake_from_core` source core owner core විට `sev` භාවිතා කරයි.

### Filesystem

`fs` enable කර විට `FsDriver` implement කරයි, handle type `BareFile`, `Cap::direct_io` true.

- Open, read, write, sync, truncate, preallocate, access hint සහ close සියල්ල block submission queue හරහා යයි, buffers සහ paths completion පෙර task විසින් holds.
- `file_stat` සහ `fs_stat` device write-back `FileStat` slot result buffer මෙන් copy කරයි; result buffer fixed 128 bytes.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` සහ `fs_sync_dir` status පමණක් backfill කරයි.
- `fs_read_dir` `Unsupported` ට්‍රිකර් කරයි: directory records variable-length filename දරන අතර, fixed-length descriptor ABI නිවැරදිව express නොකළ හැක, board own record format අවශ්‍යයි.

### Network

`net` enable කර විට `NetDriver` implement කරයි.

- `sock_open` socket number pair allocate කර network submission queue වෙත control descriptor post කරයි, option bits `op` module මඟින් බලන්න; `sock_adopt` unbound handle loop-owned `BareSock` වෙත convert කරයි.
- `buf_pool_new` `BareBufPool` ට්‍රිකර් කරන අතර, chunk count සහ per-chunk bytes record කරයි; chunk count හෝ per-chunk bytes zero විට reject කරයි. `ManagedBuf` `Vec<u8>`.
- `sock_close` network completion ring හරහා යයි, completion අනුප්‍රාප්ත handle ට්‍රිකර් කරයි.

### Watching

`watch` enable කර විට `WatchDriver` implement කරයි.

- `dir_watch_open` path සහ filter bits store කරයි, empty filter reject කරයි; board loop thread මඟින් directory changes ලබා ගත් පසු `inject_dir_event` call කරයි, driver events latch කර corresponding task wakeup කරයි.
- Watch handle drop විට own events සහ waiters clear කරයි, explicit `dir_watch_close` නොකළත් residue නොවේ.
- `dir_watch_next` single-shot දාත්තම watch events සියල්ල ලබා ගනී; task cancellation විට waiters පමණක් clear කර events residue නොකරයි.
- `dir_watch_close` idempotent, close අනුප්‍රාප්ත events discard වේ, subsequent waits `Closed` ට්‍රිකර් කරයි.
- `proc_wait_exit` සහ `raw_fd_wait` network completion ring හරහා යයි, respectively exit status සහ ready flags decode කරයි; `proc` simultaneously enabled සහ hook attached විට, `proc_wait_exit` initial `BareProcHook::wait_exit` query කරයි, hook `Unsupported` ට්‍රිකර් විට completion ring වෙත fallback.

### Domain hooks

Domain hooks සියල්ල `&'static dyn` form driver internal save කරන අතර, `set_*_hook` මඟින් attach, `with_*_hook` chain driver itself ට්‍රිකර් කරයි. Attached නොවූ hooks corresponding calls `Unsupported` ට්‍රිකර් කරන අතර, `IoDriver::cap()` corresponding bits clear කරයි; `CAP` constants compile-time features reflect කරයි.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` සහ `volume_info` `FsBulkDirDriver` support කරයි; `mount_list` mount watch initial snapshot supply කරයි. Directory records board-level read-only volume layer මඟින් direct produce වන අතර, block descriptors හරහා නොයයි.
- `MountWatchDriver` (`watch`): `mount_watch_open` initial open විට hook snapshot seed කරයි; board `inject_mount_event` මඟින් hot-plug report කරයි, driver snapshot update කර waiting tasks wakeup කරයි. Single watch backlog 8 items ඉක්මවන විට single `Overflow` fold කරයි, caller `mount_list` re-read කළ යුතුය. Handle owner identifier දරන අතර, other driver වලට hand-off විට `InvalidInput` ට්‍රිකර් කරයි.
- `BareShmHook` (`shm`): `shm_alloc` reserved physical page pool වෙත directly-mapped base address සහ physical handle ට්‍රිකර් කරයි; driver alignment සහ length verify කරයි, `BareShmRegion` drop විට `shm_free` මඟින් quota return කරයි. Default alignment 4 KiB, `shm_create_aligned` 16 KiB දක්වා support කරයි; `shm_from_raw` `shm_adopt` මඟින් transferred regions adopt කරයි, default `Unsupported` ට්‍රිකර් කරයි.
- `BareProcHook` (`proc`): `spawn` pid සහ stdio pipe handles ට්‍රිකර් කරයි, `signal` `ProcSignal` post කරයි, `wait_exit` `ProcExitStatus` report කරයි; `proc_wait_status` exit status query expose කරයි.
- `BareConsoleHook` (`tty`): `info` `TtyInfo` ට්‍රිකර් කරයි, `set_raw` switch prior raw state ට්‍රිකර් කරයි; `BareRawGuard` drop විට precise එම state restore කරයි, safe nested use. Board `inject_tty_event` මඟින් key presses, abort key හෝ window size changes report කරයි, `tty_next_event` waiting tasks wakeup කරයි.
- `BareSignalHook` (`signal`): interrupt handler atomic bitmap bits set කරයි පමණක්, `take_pending` loop core මත drain කරයි; driver each signal type corresponding watches වලට latch කර tasks wakeup කරයි, duplicate signals coalesce වේ. `inject_signal`/`inject_signal_set` loop thread direct posting සඳහා. Watch handles owner verify කරන අතර, external handles `InvalidInput` ට්‍රිකර් කරයි.

## Descriptor ABI

`BareSubmitItem` `#[repr(C)]` 12-field descriptor (含 `_pad` explicit padding field), `slot_key` zero විට control only, completion reclaim නොකරයි. `op` module stable opcodes provide කරයි:

- File operations 1 සිට 16, network operations 32 සහ 33, watch operations 48 සහ 49.
- `flag` open options, sync level, access hint හෝ ready direction hold කරයි; `handle` file, socket, watch හෝ process handle; `off` සහ `arg0`, `arg1` offsets සහ additional scalars hold කරයි; `addr` සහ `len` input describe කරයි, `out_addr` සහ `out_len` fixed-length output describe කරයි.

`BareDoneItem` `#[repr(C)]` 16-byte record: `slot_key` slot ට්‍රිකර් කරයි, `res` byte count, handle හෝ negative status, `flag` ready හෝ exit flag. Negative status `IoError` වෙත map වේ, original code preserve වේ.

## Dependencies and status

[hio_trait](https://crates.io/crates/hio_trait) සහ [hio_slab](https://crates.io/crates/hio_slab) පමණක් යිෆිහන්ඩන්ට්ස්, දෙකම default features අවහිත කළ.

සම්පූර්ණ කිරීමේ slot ධාවකය `hio_slab::PagedSlab` සහ `InFlightSlot` නැවත භාවිතා කරයි; සංඥා slots `SignalTable` නැවත භාවිතා කරයි; මව්ල්ලාගේ, කන්සෝල් සහ ඩිරිකටරි සිසිලය ඉව්වුන්ටු `GenSlab` සහ `VecDeque` නැවත භාවිතා කරයි. ජනීය වලංගු කිරීම සහ ආවේක්ෂණ වෙනත් කිරීම එබැවින් බෙදාගත් ස්තරයේ පමණක් එකවර ක්‍රියාමානුක්‍රියා කෙරේ, `no_std` සහ `alloc` සීමාවන් නොමිනි.
