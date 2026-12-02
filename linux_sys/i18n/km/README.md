# hio_linux_sys

មូលដ្ឋានពន្លឹកប្រព័ន្ធខាស Linux នៃ hio ដែលដើរការ ដែល backend ប្រភេទ completion នៃ `io_uring` និង backend ប្រភេទ readiness នៃ `epoll` រួមប្រើគ្នា៖ ការស្វែងរក topology ម៉ោង monotonic កូរ TLS ការស្កេន directory ជាច្រើន ការបង្កើត process shared memory ទេនិម ម៉ាស៊ីនសញ្ញា និងការតាមដាន file និង process ដោយផ្អែកលើ `inotify` និង `pidfd` ។

ការយុត្តិវិធី completion របស់ backend ទាំងពីរ Linux ខុសគ្នា ប៉ុន្តែការហៅប្រព័ន្ធជាក់ជាស្ទើរតែដូចគ្នា។ ការប្រមូលផ្តុំពន្លឹកទាំងនេះនៅកន្លែងតែមួយ backend រក្សាត្រឹមតែ event loop និងការតភ្ជាក់ contract ខណៈពេលភាពខុសគ្នារបស់ kernel ត្រូវបានបង្ហាញដោយ `cfg` និង feature gate។

## ពណ៌នាសំខាន់

- ការស្វែងរក topology ម្ដងរួច៖ `probe_cpu_li` តែងតែអាន affinity mask ដែល kernel បានរាយការណ៍ និង sysfs attributes ព្រមទាំង cpuset នៃ container និង `taskset` restrictions ធ្វើឱ្យប្រព័ន្ធរាល។ ការបកស្រាយ large-core NUMA nodes និង SMT same-core groups រួមគ្នា `LinuxTopo` និង `LinuxClock` អនុវត្ត `Topology` និង `Clock` ផ្ទាល់។
- ការបិទ CPU និងម៉ោងឃ្លាផ្តាច់៖ `pin_current` កំណត់ affinity mask និង memory policy `confine_current` កំណត់ thread ក្នុងក្រុម CPU មួយ និងរក្សា flexibility នៃ scheduling `pin_verify` ពិនិត្យមើលថា thread បច្ចុប្បន្នត្រូវបានបិទទៅ CPU គោលដៅប៉ុន្មាន `mono_now_ns` អាន `CLOCK_MONOTONIC` នៅកម្រិត nanosecond។
- កូរ TLS គោលនៃ kernel ABI៖ `TlsCryptoInfo` និង record key structures បីប្រភេទ ត្រូវបាន mapping តាម byte-by-byte layout នៃ `linux/tls.h` ទំហំ alignment និង offset ត្រូវបាន validate ដោយ compile-time assertions 字节 key ត្រូវបាន clear ដោយ volatile write នៅពេល destruct។ `probe_kernel_tls` cache ការស្វែងរកម្ដងមួយក្នុង process បន្ទាប់ពី key បាន install ជោគជ័យ ព្យាយាមបើក `TLS_TX_ZEROCOPY_RO` (5.19+) និង `TLS_RX_EXPECT_NO_PAD` (6.0+) kernel ចាស់ reject មិនរំខានការ install។
- ម៉ាស៊ីនសញ្ញាកម្រិត process៖ handler `sigaction` គ្រាន់តែ increment ក្រិតមិនមាន lock ដូចជា generation count ហើយ write ទៅ wake-up descriptor ដែលបាន register រួចហើយ។ `LinuxSignalState` តាម generation កំណត់ delivery ទៅ pending bit `0 -> 1` install និង `1 -> 0` restore ចែករំលែក process disposition មួយ។
- ការស្កេន directory ម្តងគត់៖ `read_dir_bulk` មួយ directory វិសោធិសញ្ញា បង្វិល `getdents64` គ្រប់ entry មួយប្រើ `statx` នៅក្នុងវិសោធិសញ្ញាដើម ដើម្បីបំពេញ metadata kernel ចាស់ fallback `fstatat`។ `volume_info` ដោយ `statfs` និង `FS_IOC_GETFLAGS` កំណត់ទំហំនិង case-folding។
- ការបង្កើត process គ្មាន race៖ ការស្វែងរក path ការរួមបញ្ចូល environment ការ encode parameters ការ validate inherited វិសោធិសញ្ញា និងការភ្ជាប់ standard វិសោធិសញ្ញា ទាំងអស់បំពេញមុន `fork`។ កូន process ត្រឹមតែដំណើរការសាបសូរ signal-safe system calls `execve` បរាជ័យ ត្រូវបាន relay តាម close-on-exec error វិសោធិសញ្ញា និង recycle កូន process។
- ការសោ shared memory ទេនិម៖ `shm_create` ប្រើ `memfd_create` ដើម្បី allocate និងសោដោយ `F_SEAL_SHRINK` ជៀសវាង conflict នៃ `/dev/shm` naming និង residue នៃ crash។ `shm_from_raw` ត្រឹមតែ probe វិសោធិសញ្ញា validity មុន takeover ownership។
- តាមដានមួយ វិសោធិសញ្ញា៖ `LinuxDirWatch` គ្រាន់តែរក្សាមួយ non-blocking `inotify` វិសោធិសញ្ញា និងមួយ kernel watch identifier ការស្វែងរក event names តាម original bytes។ `open_pidfd` និង `reap_pidfd` រង់ចាំកូន process termination ដោយ `pidfd` kernel ចាស់ fallback `waitpid`។

## ការបិទ feature

| ឈ្មោះ feature    | បើកតាម          | សមត្ថភាពថ្មី                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| feature ទទេតាមលំនាំដើម | គ្មាន              | `LinuxSysError` ម៉ូឌុល `topo` (topology pinning ម៉ោង monotonic)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk` `volume_info`                                                                  |
| `ktls`    | គ្មាន               | feature ទទេ `SOL_TLS` `TCP_ULP` `TLS_*` constants record key structs និង `install_ktls_key` តែងតែ compile នៅ Linux |
| `proc`    | គ្មាន               | `proc_spawn` `proc_kill`                                                                       |
| `shm`     | គ្មាន               | `LinuxShm` `shm_create` `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal` `LinuxSignalState` និង re-export `POSIX_SUPPORTED`                                |
| `watch`   | គ្មាន               | `LinuxDirWatch` `open_pidfd` `reap_pidfd` `try_reap_pid` `raw_poll_mask` `decode_poll_ready` |

គោលដៅមិនមែន Linux គ្រាន់តែ compile error ម៉ូឌុល និង `LinuxSysError` ម៉ូឌុលផ្សេងទៀតទាំងអស់ត្រូវបាន exclude ដោយ `cfg` crate នៅតែ build បានត្រឹមត្រូវ ងាយស្រួលសំយោគកែច្នៃសរុប workspace។

## រចនាសម្ព័ន្ធ file

- `src/lib.rs`៖ ការរៀបរាប់ module និងការបិទ feature។
- `src/error.rs`៖ `LinuxSysError` និងការ transform ទៅ `IoError`។
- `src/topo.rs`៖ affinity mask sysfs large-small-core និង NUMA ការបកស្រាយ pinning `parse_cpu_list` បច្ចុប្បន្ន CPU `LinuxTopo` `LinuxClock` និង `mono_now_ns`។
- `src/eventfd.rs`៖ ការបង្កើត និងការ drain wake-up counter ដែល backend ទាំងពីរ Linux រួមប្រើ។
- `src/volume.rs`៖ volume block geometry និង case-folding probe រួមប្រើសម្រាប់ directory ក្រើនសម្គាល់ និង mount snapshot។
- `src/ktls.rs`៖ កូរ TLS constants record key structs `probe_kernel_tls` និង `install_ktls_key` (តែងតែ compile នៅ Linux `ktls` feature នៅតែទទេដើម្បីរក្សា dependency graph ឈរដោយខ្លួនឯង)។
- `src/signal.rs`៖ `sigaction` handler wake-up descriptor រង់ចាំ slots process-level registry និង signal handles (feature `signal`)។
- `src/fs_bulk.rs`៖ `getdents64` ក្រើនសម្គាល់ជាច្រើន និង `statx` metadata (feature `fs`)។
- `src/proc.rs`៖ ការបង្កើត `fork`/`execve` គ្មាន race វិសោធិសញ្ញា whitelist និង signal ការបញ្ជាផ្តល់ (feature `proc`)។
- `src/shm.rs`៖ `memfd` ការសោ shared memory ការ allocate ការ import និង mapping (feature `shm`)។
- `src/watch.rs`៖ ការតាមដានថតឯកសារដោយ `inotify`、ការរង់ចាំការចាកចេញរបស់ដំណើរការដោយ `pidfd` និងរបាំងស្ទង់មតិឧបករណ៍ពិពណ៌នាដើម (លក្ខណៈពិសេស `watch`); `drive_dir_watch`、`wait_proc_exit` និង `wait_raw_fd` បង្រួមភាពខុសគ្នានៃលំហូររង់ចាំដែលនៅសល់តែមួយគត់រវាងផ្នែកខាងក្រោយ Linux ទាំងពីរ។
- `src/mount.rs`៖ `/proc/self/mountinfo` snapshot sorted diff និង mount តាមដាន (feature `watch`)។

## ការប្រើ និង interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // ត្រឡាតែ logical cores ដែល kernel affinity mask អនុញ្ញាត បង្រួបង្រួម cpuset និង taskset ទន់ខ្ជាយ។
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // បិទ thread បច្ចុប្បន្ន ហើយក្រឡាឆ្អែតពិនិត្យ។
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // ម៉ោង monotonic នៅកម្រិត nanosecond ដើមដៃតែងដៃ អាតែប្រៀបធៀបទៅនឹងការអានពីម៉ោងដូចគ្នា។
  let _now = mono_now_ns();
  Ok(())
}
```

### Topology និងម៉ោង

`probe_cpu_li` ត្រឡា logical cores ដែលអនុញ្ញាត `LinuxTopo` និង `LinuxClock` អនុវត្ត `Topology` និង `Clock` តាមៗ។ `pin_current` បិទ thread `confine_current` កំណត់ thread ក្នុងក្រុម cores មួយ និងរក្សា scheduling flexibility `pin_verify` ក្រឡាឆ្អែតពិនិត្យ។

### កូរ TLS

`TlsCryptoInfo` និង TX/RX record keys តាម `linux/tls.h` layout `probe_kernel_tls` cache ការស្វែងរកម្ដងមួយ `install_ktls_key` install keys នៅ socket។

### ការតាមដាន directory និង process

`LinuxDirWatch::open` បង្កើត `inotify` watch `drain_event_li` បកស្រាយ events តាម original bytes។ `open_pidfd` និង `reap_pidfd` រង់ចាំកូន process termination kernel ចាស់ fallback `waitpid`។

### Shared Memory

`shm_create` ប្រើ `memfd_create` ដើម្បី allocate និងសោដោយ `F_SEAL_SHRINK` `shm_from_raw` ពិនិត្យវិសោធិសញ្ញា validity មុន takeover។
