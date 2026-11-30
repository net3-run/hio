# hio_bare

ផ្នែកខាងក្រោយ bare metal និង unikernel របស់ hio។ វាជំនួសការហៅប្រព័ន្ធប្រតិបត្តិការដោយ `BarePlatHook` មួយដែលផ្តល់ដោយកូដកម្រិតបន្ទះ៖ នាឡិកាម៉ូណូតូនិក ការរង់ចាំខ្លី `sevl`/`wfe` ការដេកវែង `wfi` និងការរំខានរវាងស្នូល ព្រមទាំងចិញ្ចៀនបញ្ចប់ចំនួនពីរសម្រាប់ឧបករណ៍ប្លុក និងកាតបណ្តាញ។ សមត្ថភាពដែនដូចជា ការចុះបញ្ជីវ៉ុល ការត្រួតពិនិត្យការម៉ោន អង្គចងចាំចែករំលែក ការញែកដាច់ភារកិច្ច កុងសូល និងសញ្ញា ត្រូវបានភ្ជាប់តាមរយៈហ៊ុកដែនដែលអាចដោតបាន ដោយមិនចាំបាច់ច្រកឧបករណ៍ទាំងអស់ទៅក្នុងចំណុចប្រទាក់តែមួយ។

Driver អាស្រ័យតែ `core` ហើយ `alloc` ប៉ុណ្ណោះ អាច compile ផ្ទាល់នៅលើ `target_os = "none"`។ ការ submit នៅតែ loop thread គ្រប់គ្រង: runtime យក descriptor ពី submit queue រួច program ឧបករណ៍, ពេលឧបករណ៍បញ្ចប់វា backfill `BareDoneItem` ទៅ completion ring នៃ hook, hook ធ្វើត្រឹមប្រតិបត្តិការ interrupt-side ដែលគ្មាន allocation ហើយគ្មាន blocking lock។ Domain hook ប្រើសមកាលកម្មនៅលើ owning core, អាចកាន់ board-level lock មួយពេលខ្លីបាន ប៉ុន្តែមិនឱ្យ block ឬ sleep ទេ។

## លក្ខណៈសំខាន់

- Submit ring ពីរ និង completion ring ពីរ: សំណើ block device និង network រៀបជួររាល់ដាច់ដោយឡែក, កូដ board-level យក descriptor តាម queue, ខាង interrupt side backfill ការបម្រុងតាម slot key។
- Slot table ពង្រីកតាមតម្រូវការ: ពេល driver ចាប់ផ្តើមមិន reserve slot ទេ, capacity ពង្រីកតាមការសរសេរដំបូង តាម page រហូតដល់ upper limit `sq_cap`, slot address រក្សាស្ថេរជារលោក ពេញពេល descriptor lifecycle ទាំងមូល។
- ការការពារ reuse ដោយ代号: ពេល slot ត្រូវ release 代号 ត្រូវ increment; បន្ទាប់ពី task cancel, ការបម្រុងដែលមកដល់យឺត ព្រោះ代号 មិនត្រូវគ្នា ត្រូវ count ថា stale ការបម្រុង, មិន hit slot ដែល reuse ទេ។
- ការ wake ដែលគ្មាន loss: មុនពេល sleep ត្រូវ verify ការ wake 代号 និង completion count នៅក្នុង critical section តែមួយ; ការរង់ចាំខ្លីប្រើ `sevl`/`wfe`, ការរង់ចាំយូរប្រើ `wfi` បន្ថែម inter-core interrupt។
- លក្ខណៈ orthogonal: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` រាល់តែមួយឯករាជ្យ; តាមព្រឹត្តិការណ៍ទាំងអស់បិទ, អាច combine compile ទៅ `aarch64-unknown-none` និង `x86_64-unknown-none` តាមចេតនា។
- Domain hook ដែលអាចដកដូសបាន: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` ត្រូវ mount តាមរយៈ `BareDriver::set_*_hook` (ឬ `with_*_hook`); ពេលគ្មាន hook, លទ្ធភាពដែលត្រូវគ្នានឹង return `Unsupported`, `cap()` ក៏នឹងបិទលទ្ធភាពនោះដែរ។
- ការ verify handle ownership: mount watch និង signal watch handle កាន់ owning identity, ផ្តល់ឱ្យ driver ផ្សេងប្រើពេល វានឹង return `InvalidInput`, មិន mis-operate slot ដែលមិនពាក់ព័ន្ធ។
- គ្មានការពឹងផ្អែកលើ std៖ កំហុសខាងក្នុងរបស់កម្មវិធីបញ្ជាអនុវត្ត `Display` ដោយដៃ ហើយបម្លែងទៅជា `hio_trait::IoError` ដោយរក្សាកូដស្ថានភាពដើមរបស់ឧបករណ៍។ ហ៊ុកដែនត្រឡប់ `IoResult` ដោយផ្ទាល់ ហើយចំណុចប្រទាក់សាធារណៈមិនបង្ហាញ enum កំហុសខាងក្នុងឡើយ។

## ការរៀបចំឯកសារ

| ឯកសារ                     | ខ្លឹមសារ                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Module export និង public interface។                                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` និង `BareNullHook` ដែល portable។           |
| `src/driver.rs`          | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake` និង slot table។        |
| `src/future.rs`          | Operation task ដែលរង់ចាំការបម្រុង: កាលានុវត្តភាព, fixed-length result, read buffer និង write buffer។                 |
| `src/error.rs`           | ការកែច្នៃ internal error និង completion status decode។                                         |
| `src/event_queue.rs`     | Event queue ដែល mount, directory និង console ប្រើរួមគ្នា។                                   |
| `src/op.rs`              | Descriptor operation code, option bit និង completion flag bit។                                   |
| `src/fs.rs`              | `FsDriver` implementation និង `BareFile`។                                       |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` implementation: bulk directory និង volume info។                           |
| `src/net.rs`             | `NetDriver` implementation, `BareSock`, `BareUnboundSock` និង `BareBufPool`។    |
| `src/watch.rs`           | `WatchDriver` implementation, `BareDirWatch` និង directory event queue។                  |
| `src/mount.rs`           | `MountWatchDriver` implementation, `BareMountWatch` និង hotplug event queue។         |
| `src/shm.rs`             | `ShmDriver` implementation និង `BareShmRegion`។                                 |
| `src/proc.rs`            | `ProcSpawnDriver` implementation និង exit status query។                               |
| `src/tty.rs`             | `TtyDriver` implementation, `BareRawGuard` និង console event queue។                  |
| `src/signal.rs`          | `SignalDriver` implementation, `BareSignal` និង interrupt bitmap delivery។                   |
| `tests/bare_sim.rs`      | Deterministic simulation: ការបញ្ចូល completion, inter-core interrupt, timeout និង cancel។                         |
| `tests/bare_ext_sim.rs`  | Domain hook simulation: volume enumeration, mount, shared page, process, console និង signal។             |

## ការប្រើប្រាស់ និង interface

កូដ board-level ត្រូវ implement hook ជាមុនសិន រួចផ្តល់ driver ទៅ loop thread:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// board-level hook skeleton: រាល់ method អាន ឬ drive ឧបករណ៍ដែលត្រូវគ្នា។
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // អាន board-level timer
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // trigger sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // verify ការ wake 代号 ម្តងទៀត រួច wfi ឬ hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // trigger inter-core interrupt
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // ដាក់ block completion ដែលរង់ចាំ ទៅ out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // ដាក់ network completion ដែលរង់ចាំ ទៅ out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // loop thread ត្រូវ flush staged descriptor ជាមុនសិន, ប្រើវា program ឧបករណ៍, រួចរង់ចាំការបម្រុង ឬ cross-core wake។
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // ប្រើ item_li[..n] program block device។
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` ទទួល `Arc<dyn BarePlatHook>`, កូដ board-level អាចរក្សា handle នៃ hook តែមួយសម្រាប់ interrupt injection, ខណៈ loop thread បន្តកាន់ `Rc<BareDriver>`។

### Driver

- `new` / `new_on`: បង្កើត driver និង wake handle តាម `DriverCfg`, logical processor default ជា zero។
- `with_shared_hook`: បង្កើត driver ដោយ shared hook, ងាយស្រួលសម្រាប់ board side រក្សា interrupt entry។
- `now_ns`: អាន board-level monotonic clock, ពេលពេញ `Clock` ផងដែរ។
- `flush_submit`: ដាក់ staged descriptor ទៅ submit queue ដែលអាចយកបាន; ពេល `submit_all` ជា false រាល់ពេលដាក់ច្រើនត្រឹម 32 ទិន្នន័យ។
- `drain_blk_submit_li` / `drain_net_submit_li`: យក descriptor តាម device ក្នុងកម្រិត, return ចំនួនដែលបានសរសេរ។
- `submit_wait`: ជាមុនសិន submit, រួច drain completion ring ទាំងពីរ; ពេលគ្មាន completion តាម timeout ចូល short wait ឬ `wfi`, ពេលត្រូវ wake ដោយ inter-core interrupt ក៏ return zero។
- `live_slot_cnt` / `stale_cnt` / `reaped_cnt` / `stage_cnt` / `submit_cnt`: ចំនួន in-flight slot, stale ការបម្រុង, reaped ការបម្រុង, staged descriptor និង pending descriptor។
- `local_wake`: return `BareWake` ដែលចង្អុលទៅ loop នេះ។

### ផ្ទាំង និង topology

- `BarePlatform<H>` អនុវត្ត `Platform`: `probe_topo` return single-core `BareTopo`, `new_driver` ប្រើ `H::default()` construct hook; board ដែលត្រូវការ runtime parameter ប្រើ `BareDriver::new_on` ផ្ទាល់។
- `BareTopo::with_core_cnt` construct homogeneous performance core, `with_cpu_li` ទទួល processor table ដែល board ផ្តល់; `pin_current` ចងក្រាម current core, `pin_verify` verify ចងក្រាម។
- `BareWake` អនុវត្ត `RemoteWake`: `wake` increment ការ wake 代号 ហើយ trigger inter-core interrupt, `wake_from_core` ពេល source core គឺជា owning core ត្រូវប្រើ `sev`។

### ប្រព័ន្ធសំណងផ្ទាំង

ពេលបើក `fs` អនុវត្ត `FsDriver`, handle type ជា `BareFile`, `Cap::direct_io` ជា true។

- ការ open, read, write, sync, កែទំហាន, prealloc, access hint និង close ទាំងអស់ go តាម block submit queue, buffer និង path ត្រូវ task កាន់ដល់ពេល completion។
- `file_stat` និង `fs_stat` គឿល `FileStat` ដែល device សរសេរត្រឡប់ ពី slot result buffer; result buffer fixed 128 bytes។
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` និង `fs_sync_dir` គ្រាន់ backfill status។
- `fs_read_dir` return `Unsupported`: directory record មាន variable-length file name, fixed-length descriptor ABI មិនអាច express បាន, board ត្រូវការ record format ផ្ទាល់។

### បណ្តាញ

ពេលបើក `net` អនុវត្ត `NetDriver`។

- `sock_open` ចែក socket number រួច submit control descriptor ទៅ network submit queue, option bit ឃើញក្នុង `op` module; `sock_adopt` convert unbound handle ទៅ loop-owned `BareSock`។
- `buf_pool_new` return `BareBufPool`, ចងក្រាម ចំនួន chunk និង bytes ក្នុងរាល់ chunk; ចំនួន chunk ឬ bytes ក្នុងរាល់ chunk ជា zero ពេល reject។ `ManagedBuf` ជា `Vec<u8>`។
- `sock_close` go តាម network completion ring, បន្ទាប់ពីបញ្ចប់ return handle។

### ការ monitor

ពេលបើក `watch` អនុវត្ត `WatchDriver`។

- `dir_watch_open` កាន់ path និង filter bit, reject empty filter; board ពេល loop thread បាន directory change ត្រូវ call `inject_dir_event`, driver កាន់ event និង wake task ដែលត្រូវគ្នា។
- Watch handle drop ពេល clear ខ្លួនឯងនិង waiters, មិនមាន `dir_watch_close` ក៏មិន remaining ទេ។
- `dir_watch_next` single take យក event ទាំងអស់នៃ monitor នេះ; ពេល task cancel គ្រាន់ clear waiters, មិន remaining event។
- `dir_watch_close` idempotent, កាលបិទរួច event ត្រូវ discard, ការរង់ចាំបន្ទាប់ return `Closed`។
- `proc_wait_exit` និង `raw_fd_wait` go តាម network completion ring, រាល់តែមួយ decode exit status និង readiness flag; បើបើក `proc` ព្រមទាំង hook តែមួយ, `proc_wait_exit` ជាមុនសិន ask `BareProcHook::wait_exit`, ពេល hook return `Unsupported` fallback ទៅ completion ring។

### Domain hook

Domain hook ទាំងអស់ រក្សាទុកជា `&'static dyn` ក្នុង driver, ប្រើ `set_*_hook` mount, ប្រើ `with_*_hook` chain return driver ខ្លួន។ Hook ដែលមិនមើកឡើង ធ្វើឱ្យ call ដែលត្រូវគ្នា return `Unsupported`, `IoDriver::cap()` នឹង clear bit ដែលត្រូវគ្នា; `CAP` constant នៅតែ reflect compile-time feature។

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` និង `volume_info` support `FsBulkDirDriver`; `mount_list` ផ្តល់ initial snapshot សម្រាប់ mount watch។ Directory record ត្រូវ board-level read-only volume layer ផ្តល់ផ្ទាល់, មិន go តាម block descriptor។
- `MountWatchDriver` (`watch`): `mount_watch_open` ពេល open ដំបូង ប្រើ hook seed snapshot; board ប្រើ `inject_mount_event` report hotplug, driver update snapshot និង wake waiting task។ បើ backlog នៃ monitor តែមួយ លើស 8 ពេល ត្រូវ fold ជារាល់តែមួយ `Overflow`, caller គួរ read `mount_list` ម្តងទៀត។ Handle កាន់ owning identity, ផ្តល់ទៅ driver ផ្សេង return `InvalidInput`។
- `BareShmHook` (`shm`): `shm_alloc` ពី reserved physical page pool return direct-mapped base ទំនាក់ទំនង និង physical handle; driver verify alignment និង length, `BareShmRegion` drop ពេល return quota តាម `shm_free`។ តាមព្រឹត្តិការណ៍ align 4 KiB, `shm_create_aligned` support ដល់ 16 KiB; `shm_from_raw` តាម `shm_adopt` គ្រប់ region ដែល transfer រួច, តាមព្រឹត្តិការណ៍ return `Unsupported`។
- `BareProcHook` (`proc`): `spawn` return pid និង std stream pipe handle, `signal` ដាក់ `ProcSignal`, `wait_exit` report `ProcExitStatus`; `proc_wait_status` expose exit status query។
- `BareConsoleHook` (`tty`): `info` return `TtyInfo`, `set_raw` return កាលានុវត្តភាព raw មុន switch; `BareRawGuard` drop ពេល exact ក្រោក កាលានុវត្តភាពនោះ, អាច nest បានសុវត្ថិភាព។ Board ប្រើ `inject_tty_event` report key press, ចុច cancel ឬ window size change, `tty_next_event` wake waiting task។
- `BareSignalHook` (`signal`): Interrupt handler គ្រាន់ set atomic bitmap, `take_pending` ត្រូវ drain នៅ loop core; driver ត្រូវ latch signal រាល់មួយទៅ monitor ដែល request វា និង wake task, signal ដែល repeated ត្រូវ coalesce។ `inject_signal`/`inject_signal_set` សម្រាប់ loop thread ផ្ទាល់ send។ Watch handle ក៏ verify ម្ចាស់ដូចគ្នា, external handle return `InvalidInput`។

## Descriptor ABI

`BareSubmitItem` ជា `#[repr(C)]` 12 វត្ថុធាតុរូប descriptor (រួមមាន `_pad` explicit padding field), `slot_key` ជា zero មានន័យគ្រាន់ control, មិន recycle completion។ `op` module ផ្តល់ stable operation code:

- ការ操សម្រាប់ file 1 ដល់ 16, ការ操សម្រាប់ network 32 និង 33, ការ操សម្រាប់ watch 48 និង 49។
- `flag` កាន់ open option, sync ក្នុងកម្រិត, access hint ឬ readiness direction; `handle` ជា file, socket, watch ឬ process handle; `off` និង `arg0`, `arg1` កាន់ offset និង additional scalar; `addr` និង `len` ពិពណ៌នា input, `out_addr` និង `out_len` ពិពណ៌នា fixed-length output។

`BareDoneItem` ជា `#[repr(C)]` 16 បាយតូច record: `slot_key` ចង្អុលត្រឡប់ slot, `res` ជា byte ចំនួន, handle ឬ negative status, `flag` ជា readiness ឬ exit flag។ Negative status ត្រូវ map ទៅ `IoError`, រក្សា original code។

## Dependency និង កាលានុវត្តភាព

ពឹងផ្អែកតែលើ [hio_trait](https://crates.io/crates/hio_trait) និង [hio_slab](https://crates.io/crates/hio_slab) ប៉ុណ្ណោះ ដែលទាំងពីរបានបិទមុខងារលំនាំដើម។

តារាងរន្ធបញ្ចប់ប្រើឡើងវិញ `hio_slab::PagedSlab` និង `InFlightSlot`; រន្ធសញ្ញាប្រើឡើងវិញ `SignalTable`; ជួរព្រឹត្តិការណ៍ម៉ោន កុងសូល និងថតឯកសារ ប្រើឡើងវិញ `GenSlab` បូក `VecDeque`។ ដូច្នេះ ការផ្ទៀងផ្ទាត់ជំនាន់ និងការជំនួសការភ្ញាក់ ត្រូវបានអនុវត្តតែម្តងគត់នៅក្នុងស្រទាប់រួម ហើយការរឹតបន្តឹង `no_std` និង `alloc` មិនផ្លាស់ប្តូរ។
