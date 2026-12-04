# hio_bare

ផ្នែកខាងក្រោយ bare metal និង unikernel របស់ hio។ វាជំនួសការហៅប្រព័ន្ធប្រតិបត្តិការដោយ `BarePlatHook` មួយដែលផ្តល់ដោយកូដកម្រិតបន្ទះ៖ នាឡិកាម៉ូណូតូនិក ការរង់ចាំខ្លី `sevl`/`wfe` ការដេកវែង `wfi` និងការរំខានរវាងស្នូល ព្រមទាំងចិញ្ចៀនបញ្ចប់ចំនួនពីរសម្រាប់ឧបករណ៍ប្លុក និងកាតបណ្តាញ។ សមត្ថភាពដែនដូចជា ការចុះបញ្ជីវ៉ុល ការត្រួតពិនិត្យការម៉ោន អង្គចងចាំចែករំលែក ការញែកដាច់ភារកិច្ច កុងសូល និងសញ្ញា ត្រូវបានភ្ជាប់តាមរយៈហ៊ុកដែនដែលអាចដោតបាន ដោយមិនចាំបាច់ច្រកឧបករណ៍ទាំងអស់ទៅក្នុងចំណុចប្រទាក់តែមួយ។

Driver អាស្រ័យតែ `core` ហើយ `alloc` ប៉ុណ្ណោះ អាច compile ផ្ទាល់នៅលើ `target_os = "none"`។ ការ submit នៅតែ loop thread គ្រប់គ្រង: runtime យក descriptor ពី submit queue រួច program ឧបករណ៍, ពេលឧបករណ៍បញ្ចប់វា backfill `BareDoneItem` ទៅ completion ring នៃ hook, hook ធ្វើត្រឹមប្រតិបត្តិការ interrupt-side ដែលគ្មាន allocation ហើយគ្មាន blocking lock។ Domain hook ប្រើសមកាលកម្មនៅលើ owning core, អាចកាន់ board-level lock មួយពេលខ្លីបាន ប៉ុន្តែមិនឱ្យ block ឬ sleep ទេ។

## លក្ខណៈសំខាន់

- Submit ring ពីរ និង completion ring ពីរ: សំណើ block device និង network រៀបជួររាល់ដាច់ដោយឡែក, កូដ board-level យក descriptor តាម queue, ខាង interrupt side backfill ការបម្រុងតាម slot key។
- Slot table ពង្រីកតាមតម្រូវការ: ពេល driver ចាប់ផ្តើមមិន reserve slot ទេ, capacity ពង្រីកតាមការសរសេរដំបូង តាម page រហូតដល់ upper limit `sq_cap`, slot address រក្សាស្ថេរជារលោក ពេញពេល descriptor lifecycle ទាំងមូល។
- ការារាមិនឆ្លងប្រើវិញ: ពេល slot ត្រូវបានដោះ ឱ្យបង្កើន generation; ការបញ្ចប់ពេលវេលាដែលយកពេលវេលាបន្ទាប់ពី task ត្រូវបានបោះបង់ ដោយសារ generation មិនត្រូវគ្នា ត្រូវបានគណនាថាជាការបញ្ចប់រហូត មិនអាចប្រើ slot ដែលបានប្រើវិញបានទេ។
- ការដាស់ដោយមិនបាត់បង់៖ លេខសម្គាល់ការដាស់ និងចំនួនបញ្ចប់ត្រូវបានបង្រួមចូលទៅក្នុង `AtomicU64` មួយ ដើម្បីទាមទារការជូនដំណឹងដោយ CAS តែម្ដង និងរុញជំនាន់បន្ត；មុនពេលដេក ត្រូវផ្ទៀងផ្ទាត់ក្នុងតំបន់សំខាន់តែមួយ ការរង់ចាំខ្លីប្រើ `sevl`/`wfe` ការរង់ចាំយូរប្រើ `wfi` រួមនឹងការរំខានរវាងស្នូល。
- លក្ខណៈ orthogonal: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` រាល់តែមួយឯករាជ្យ; តាមព្រឹត្តិការណ៍ទាំងអស់បិទ, អាច combine compile ទៅ `aarch64-unknown-none` និង `x86_64-unknown-none` តាមចេតនា។
- ហ្គុកដែនដែលអាចដុលចូលបាន៖ `BareBlkVolumeHook` រហូតដល់ `BareSignalHook` ត្រូវបានភ្ជាប់តាម `BareDriver::set_*_hook` ។ ពេលខ្វះហ្គុក សមត្ថភាពដែលត្រូវគ្នានឹងវានឹងត្រឡប់ `Unsupported` ហើយ `cap()` ក៏បិទសមត្ថភាពនោះផងដែរ។
- ការ verify handle ownership: mount watch និង signal watch handle កាន់ owning identity, ផ្តល់ឱ្យ driver ផ្សេងប្រើពេល វានឹង return `InvalidInput`, មិន mis-operate slot ដែលមិនពាក់ព័ន្ធ។
- គ្មានការពឹងផ្អែកលើ std៖ កំហុសខាងក្នុងរបស់កម្មវិធីបញ្ជាអនុវត្ត `Display` ដោយដៃ ហើយបម្លែងទៅជា `hio_trait::IoError` ដោយរក្សាកូដស្ថានភាពដើមរបស់ឧបករណ៍។ ហ៊ុកដែនត្រឡប់ `IoResult` ដោយផ្ទាល់ ហើយចំណុចប្រទាក់សាធារណៈមិនបង្ហាញ enum កំហុសខាងក្នុងឡើយ។

## ការគ្រប់គ្រងលក្ខណៈពិសេស

| ឈ្មោះលក្ខណៈ   | បើកជាមួយ     | សមត្ថភាពបន្ថែម                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| លំនាំដើមទទេ   | គ្មាន           | `BareDriver`、`BarePlatform`、`BareQueue`、`BareSubmitItem`、`BareDoneItem`、`BarePlatHook`、`BareNullHook`、`BareTopo`、`BareWake`、`slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`、`BareSock`、`BareUnboundSock`、`BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`、`BareFile`、`FsBulkDirDriver` និង `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`、`MountWatchDriver`、`BareDirWatch`、`BareMountWatch`、`BareRawHandle` |
| `shm`    | គ្មាន           | `ShmDriver`、`BareShmRegion`、`BareShmHook` និងថេរតម្រឹម                    |
| `proc`   | គ្មាន           | `ProcSpawnDriver`、`BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`、`BareRawGuard`、`BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`、`BareSignal`、`BareSignalHook`                            |

`hio_slab` ត្រូវបានណែនាំតែនៅក្នុងផ្នែកដែលត្រូវការតារាងរន្ធដែលអាចយកមកវិញបានប៉ុណ្ណោះ；`shm` និង `proc` ត្រូវបានទទួលខុសត្រូវទាំងស្រុងដោយហុកដែន ហើយមិនទាញយកភាពអាស្រ័យនេះទេ。

## ការរៀបចំឯកសារ

| ឯកសារ                     | ខ្លឹមសារ                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Module export និង public interface។                                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` និង `BareNullHook` ដែល portable។           |
| `src/driver/`            | `BareDriver`、`BarePlatform`、`BareTopo`、`BareWake`、ជួរវិវរណ៍ និងតារាងរន្ធដែលរីកតាមតម្រូវការ。 |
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
    spin_loop() // ពិនិត្យមើល generation ការដាច់ឡើងវិញ បន
  }

  fn ipi_wake(&self, _core: CoreId) {
    // ជំរុញការដកដង្គុលរវាងស៊ីក្យុល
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
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`៖ ចំនួនរន្ធដែលកំពុងដំណើរការ ចំនួនការបញ្ចប់ចាស់ ចំនួនកំព្រាដែលការបញ្ចប់ដោះលែងបន្ទាប់ពីលុបចោល ចំនួនវិវរណ៍បណ្ដោះអាសន្ន និងចំនួនវិវរណ៍ដែលរង់ចាំទាញយក。
- `local_wake`: return `BareWake` ដែលចង្អុលទៅ loop នេះ។
- `BareQueue` បែងចែកជួរដាក់ស្នើរបស់ឧបករណ៍ប្លុក និងឧបករណ៍បណ្ដាញ；`slot_leak_cnt` រាយការណ៍រន្ធដែលមិនទាន់បានត្រឡប់មកវិញនៅពេលកម្មវិធីបញ្ជាត្រូវបានបំផ្លាញ សម្រាប់ការធ្វើតេស្តកម្រិតបន្ទះដើម្បីផ្ទៀងផ្ទាត់ការលេចធ្លាយ。

### ផ្ទាំង និង topology

- `BarePlatform<H>` អនុវត្ត `Platform`: `probe_topo` return single-core `BareTopo`, `new_driver` ប្រើ `H::default()` construct hook; board ដែលត្រូវការ runtime parameter ប្រើ `BareDriver::new_on` ផ្ទាល់។
- `BareTopo::new`（និង `Default`）បង្កើតតូប៉ូឡូហ្សីសមត្ថភាពស្នូលតែមួយបែបដូចគ្នា `with_cpu_li` ទទួលតារាងប្រូសេសឺដែលមកជាមួយបន្ទះ；`pin_current` កត់ត្រាស្នូលបច្ចុប្បន្ន `pin_verify` ផ្ទៀងផ្ទាត់កំណត់ត្រា。
- `BareWake` អនុវត្ត `RemoteWake`៖ `wake` បង្កើនលេខសម្គាល់ការដំណើរ និងជំរុញការដកដង្គុលរវាងស៊ីក្យុល ចំណែកឯ `wake_from_core` នៅពេលស៊ីក្យុលប្រភពគឺជាស៊ីក្យុលម្ចាស់ គឺប្តូរមកប្រើ `sev`។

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
- `proc_wait_exit` និង `raw_fd_wait` ដើរតាមរង្វង់បញ្ចប់បណ្ដាញ ដោយឌិកូដស្ថានភាពចេញ និងទង់រួចរាល់រៀងៗខ្លួន；ហេនដលតាមដានវិវរណ៍ដើមគឺ `BareRawHandle`។ ប្រសិនបើបើក `proc` ក្នុងពេលតែមួយ ហើយបានភ្ជាប់ហុក `proc_wait_exit` នឹងសួរ `BareProcHook::wait_exit` ជាមុន ពេលហុកត្រឡប់ `Unsupported` វានឹងត្រឡប់ទៅរង្វង់បញ្ចប់វិញ。

### Domain hook

ហុកដែនទាំងអស់ត្រូវបានរក្សាទុកក្នុងកម្មវិធីបញ្ជាក្នុងទម្រង់ `&'static dyn` ហើយភ្ជាប់ដោយ `set_*_hook`។ ហុកដែលមិនបានភ្ជាប់ធ្វើឱ្យការហៅដែលពាក់ព័ន្ធត្រឡប់ `Unsupported` `IoDriver::cap()` នឹងសម្អាតប៊ីតដែលពាក់ព័ន្ធ；ថេរ `CAP` នៅតែឆ្លុះបញ្ចាំងលក្ខណៈពិសេសនៅពេលចងក្រង។ `BareNullHook` គឺជាការអនុវត្តទទេទាំងស្រុងនៃហុកវេទិកា សម្រាប់ការធ្វើតេស្ត និងការចាប់ផ្តើមកម្រិតបន្ទះដែលមិនទាន់ភ្ជាប់ផ្នែករឹង。

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` និង `volume_info` support `FsBulkDirDriver`; `mount_list` ផ្តល់ initial snapshot សម្រាប់ mount watch។ Directory record ត្រូវ board-level read-only volume layer ផ្តល់ផ្ទាល់, មិន go តាម block descriptor។
- `MountWatchDriver` (`watch`): `mount_watch_open` ពេល open ដំបូង ប្រើ hook seed snapshot; board ប្រើ `inject_mount_event` report hotplug, driver update snapshot និង wake waiting task។ បើ backlog នៃ monitor តែមួយ លើស 8 ពេល ត្រូវ fold ជារាល់តែមួយ `Overflow`, caller គួរ read `mount_list` ម្តងទៀត។ Handle កាន់ owning identity, ផ្តល់ទៅ driver ផ្សេង return `InvalidInput`។
- `BareShmHook`（`shm`）៖ `shm_alloc` ត្រឡប់មូលដ្ឋានផែនទីផ្ទាល់ និងហេនដលរូបវន្តពីអាងទំព័ររូបវន្តបម្រុង；កម្មវិធីបញ្ជាផ្ទៀងផ្ទាត់ការតម្រឹម និងប្រវែង ពេល `BareShmRegion` ត្រូវបំផ្លាញ វាត្រឡប់កូតាតាមរយៈ `shm_free`។ ការតម្រឹមលំនាំដើម 4 KiB（`BARE_SHM_ALIGN`） `shm_create_aligned` គាំទ្ររហូតដល់ 16 KiB（`BARE_SHM_ALIGN_MAX`）；`shm_from_raw` កាន់កាប់តំបន់ដែលបានផ្ទេររួចតាមរយៈ `shm_adopt` លំនាំដើមត្រឡប់ `Unsupported`。
- `BareProcHook` (`proc`): `spawn` return pid និង std stream pipe handle, `signal` ដាក់ `ProcSignal`, `wait_exit` report `ProcExitStatus`; `proc_wait_status` expose exit status query។
- `BareConsoleHook`（`tty`）៖ `info` ត្រឡប់ `TtyInfo` `set_raw` ត្រឡប់ស្ថានភាពដើមមុនពេលប្តូរ；ពេល `BareRawGuard` ត្រូវបំផ្លាញ វាស្តារស្ថានភាពនោះឡើងវិញយ៉ាងជាក់លាក់ ហើយអាចដាក់ជាន់គ្នាដោយសុវត្ថិភាព។ បន្ទះប្រើ `inject_tty_event` ដើម្បីរាយការណ៍ការចុចគ្រាប់ចុច គ្រាប់ចុចផ្អាក ឬការផ្លាស់ប្តូរទំហំបង្អួច `tty_next_event` ដាស់ភារកិច្ចដែលកំពុងរង់ចាំ；ដែនកំណត់ព្រឹត្តិការណ៍ក្នុងមួយដងគឺ `BARE_TTY_EVENT_MAX` ប្រភេទព្រឹត្តិការណ៍គឺ `BareTtyEvent` / `BareTtyEventKind`。
- `BareSignalHook` (`signal`): Interrupt handler គ្រាន់ set atomic bitmap, `take_pending` ត្រូវ drain នៅ loop core; driver ត្រូវ latch signal រាល់មួយទៅ monitor ដែល request វា និង wake task, signal ដែល repeated ត្រូវ coalesce។ `inject_signal`/`inject_signal_set` សម្រាប់ loop thread ផ្ទាល់ send។ Watch handle ក៏ verify ម្ចាស់ដូចគ្នា, external handle return `InvalidInput`។

## Descriptor ABI

`BareSubmitItem` ជា `#[repr(C)]` 12 វត្ថុធាតុរូប descriptor (រួមមាន `_pad` explicit padding field), `slot_key` ជា zero មានន័យគ្រាន់ control, មិន recycle completion។ `op` module ផ្តល់ stable operation code:

- ប្រតិបត្តិការឯកសារ 1 ទៅដល់ 16 ប្រតិបត្តិការបណ្តាញ 32 និង 33 ប្រតិបត្តិការស្តាប់ 48 និង 49។
- `flag` កាន់ open option, sync ក្នុងកម្រិត, access hint ឬ readiness direction; `handle` ជា file, socket, watch ឬ process handle; `off` និង `arg0`, `arg1` កាន់ offset និង additional scalar; `addr` និង `len` ពិពណ៌នា input, `out_addr` និង `out_len` ពិពណ៌នា fixed-length output។

`BareDoneItem` ជា `#[repr(C)]` 16 បាយតូច record: `slot_key` ចង្អុលត្រឡប់ slot, `res` ជា byte ចំនួន, handle ឬ negative status, `flag` ជា readiness ឬ exit flag។ Negative status ត្រូវ map ទៅ `IoError`, រក្សា original code។

