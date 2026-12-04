# hio_epoll

ផ្នែកខាងក្រោយប្រភេទជ្រុងរួចសម្រាប់ Linux នៃ hio រន់ន័យ។ វាប្រើវិណ្ណនិករណ៍ `epoll` តែមួយដើម្បីដឹកនាំវ៉ែនតាព្រឹត្តិការណ៍មួយខ្លួន ផ្តល់ការកម្មងើងឆ្លងខ្សែ តូបូឡូជី និងម៉ោង ការគ្រប់គ្រងស្រក្តុកជ្រុងរួច TCP UDP ស្រក្តុក Unix ឌូមែន ប្រតិបត្តិការឯកសារ ការតាមដានសញ្ញា និងការបញ្ជូន `sendfile`។

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) អាចប្រើប្រាស់ crate ដ៏នេះបានផ្ទាល់ ឬក៏អាចធ្វើការថយក្រោយមកប្រើ crate ដ៏នេះនៅក្នុងម៉ូដស្វ័យប្រវត្តិ នៅពេល kernel មិនគាំទ្រ `io_uring` (ដូចជាទាបជាង 5.1) ឬនៅពេលសិទ្ធិ container មានការក្រិត។ ទាំងពីរចែករំលែកប្រភេទសាធារណ៍មួយស៊េរី និងកិច្ចព្រមព្រៀង driver របស់ [hio_trait](https://docs.rs/hio_trait) ដូចគ្នា ពិធីការស៊ុនកម្រិតខាងលើមិនចាំបាច់ដឹងពី backend ជាក់ស្តែងទេ។

`epoll` មិនអាចដឹកនាំឯកសារធម្មតា។ ការរក្សាដែលពាក់ព័ន្ធនឹងផ្លាស ត្រូវបានផ្តល់ទៅខ្សែអាងផ្លាសចែករំលែកដែលកម្មងើងតាមត្រូវ ព្រឹត្តិការណ៍បញ្ចប់ត្រឡប់ទៅវ៉ែនតាព្រឹត្តិការណ៍តាមការកម្មងើង។

## ពិសេសមូលដ្ឋាន

- វ៉ែនតាព្រឹត្តិការណ៍វិណ្ណនិករណ៍តែមួយ៖ `epoll_create1` បង្កើតវ៉ែនតា `epoll_pwait2` រក្សាជ្រុងរួចដោយសុពលភាពណាណ៉ូវិនាទី (ក្នុងស្នូលចាស់ត្រឡប់ទៅ `epoll_wait` ជាមួយមីលីវិនាទីកែងលើ) វិចិត្រមួយច្រើនបំផុត 128 ព្រឹត្តិការណ៍ បន្ទាប់ពីទទួលខ្សែទទេ រក្សា 32 តំបែក។
- ជក់ដោយគែម៖ ពេលយកស្រក្តុកមកចុះ ចុះក្តីប្រាស្រ័យអាន `EPOLLIN | EPOLLET | EPOLLRDHUP` ម្តង គែមខាងអានរាយការណ៍តែការផ្លាស់ប្តូរភាពពិតប្រាកដ។ `HIO_EPOLL_ET=0` អាចត្រឡប់ទៅជក់ដោយរាងក្តោងពេលបង្កើតវ៉ែនតា។ `EPOLLOUT` រក្សាជក់ដោយរាងក្តោង ហើយកំណត់តែពេលអ្នកសរសេរឈប់ ជៀសវាងភាពសរសេរបានជិតតែងពិតធ្វើឱ្យវ៉ែនតាមិនអាចគេង។ ក្នុងមួយស្រក្តុក កត់ត្រូវការបង់របស់ក្នុងស្នូល បញ្ជាក់ `EPOLL_CTL_MOD` តែពេលការបង់ផ្លាស់ប្តូរ។ បរាជ័យកែតម្រូវ នឹងលុបម្ជុយជ្រុងរួច ហើយផ្តល់កំហុសទៅការរង់ចាំខ្លះ មិនដែលចាត់ទុកជាជ្រុងរួច។
- ការគ្រប់គ្រងម្ជុយជ្រុងរួចខាងអាន៖ នៅពេលអានមួយម្តងខ្លីជាងសមត្ថភាពម្ជុយ ប្រកាន់ស្រក្តុកបានបញ្ចុបប្ចង់ លុប `RD_READY` / `RD_ASSUMED` ភ្លាម ការទទួលក្រោយឈប់នៅ `epoll_pwait2`។ អានពេញវិសាលវីនដូ រក្សាបីតម្ជុយ ក្នុងស្នូលជក់ដោយគែមមិនរាយការណ៍ឡើងវិញសម្រាប់ភាពអានបានដដែល បីតម្ជុយធ្វើឱ្យការទទួលក្រោចូលក្នុងស្នូលផ្ទាល់ មិនឈប់អស់មាត់។ លទ្ធផលសូន្យប្រេក់ (ភាគីឆ្ងាយបិទពាក់កណ្តាល) ក៏រក្សាបីតម្ជុយដែរ អានបន្តត្រឡាប់ 0 ផ្ទាល់។ ឯកសារម៉ូឌុលបានសរសេររចនាសម្ព័ន្ធមិនប្តូរ "បញ្ចុបប្ចង់ដល់ `EAGAIN` ឬរក្សាពេញវីនដូ" នេះ។
- ម្ជុយជ្រុងរួច និងការពិនិត្យជំនាន់៖ កែងរួមប្រភេទ `Sock` នៃម៉ូទ័រចែករំលែក [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) រក្សា `Rc<SockReady>` ផ្ទាល់ ផ្លូវក្តៅអានបីតម្ជុយ មិនយកបង្វឹក មិនស្វែងតាមតារាងឡើយ។ `SockReadyTable` ពិនិត្យ `ReadyKey` ជំនាន់សម្រាប់តំបែកមួយៗ ព្រឹត្តិការណ៍ក្នុងស្នូលយឺតមិនប៉ះតំបែកដែលបានដោះ ឬប្រើវិញ។
- ការអែងស្របបិទពាក់កណ្តាល និងកំហុសកំណត់សម័យ៖ `EPOLLRDHUP` កត់ជា `RD_EOF` តែបង្ហាញថាភាគីឆ្ងាយបិទខាងសរសេរ មិនកម្មងើងអ្នករង់ចាំសរសេរ។ ជួប `WouldBlock` លុបបីតម្ជុយ និង `RD_ERR` កំណត់សម័យ កំហុសដែលនៅសល់រាយការណ៍ដោយ `EPOLLERR` ក្រោយ។
- បញ្ជូនដោយគ្មានសញ្ញា៖ ផ្លូវ `send` ទាំងអស់យក `MSG_NOSIGNAL` ការកំណត់វិញពីភាគីឆ្ងាយត្រឡាប់ជាសម្រាក មិនបង្កើត `SIGPIPE`។
- រំពៀបវាយសកម្មស្រក្តុក៖ នៅពេល `DriverCfg.net_busy_poll_us` មិនសូន្យ ក្តីប្រាស្រ័យស្រក្តុក (រួមទាំង `sock_from_std_tcp` / `sock_from_std_udp`) កំណត់ `SO_BUSY_POLL` ម្តង ហើយកំណត់ `SO_INCOMING_CPU` តាមខ្លួនដែលខ្សែកើតសំឡេងស្ថិតនៅ ធ្វើឱ្យបណ្តាញរក្សាដកហុកខ្ស័សទទួលកញ្ជប់ស្រក្តុកនេះនៅខ្លួនដដែល។ ក្នុងស្នូលមិនគាំទ្រ ឬបដិសេធថ្នីមួយណា គ្រាន់រក្សាផ្លូវដកហុកទំនើប ក្តីប្រាស្រ័យនៅតែជោគវ័យ។
- ការកម្មងើងឆ្លងខ្សែ៖ `EpollWake` កកើតដោយ `eventfd` និង `AwakeFlag` ចែករំលែក។ វ៉ែនតាគោលដៅកំពុងដើម្បង់ កំណត់តមើត្បាត វ៉ែនតាគោលដៅជិតគេង ទើបសរសេរសម្ភារៈ។ កម្មងើងបន្ទាប់ពីបិទវ៉ែនតាគឺសកម្មភាពទទេ។
- វិចិត្រស្អាតមិនយក៖ ស្ថានភាពដាក់ទីតាំងសញ្ញាម្ជុយលើ `EpollDriver` គ្មានអ្នកស្តាប់ វិចិត្រទាំងមូលលើសកម្មវិធីសញ្ញា។ ជួរការដោះស្រាយយឺតក្នុងខ្សែមួយៗ ប្រឡងទទេជាមុន វិចិត្រទទេមិនធ្វើបច្ចេកទេសយកតិច មិនយកជួរកើតសំឡេង។
- ការប្រើវិញតារាងតំបែកជំនាន់៖ តំបែកសម្រាប់ការតាមដានដំឡាក់ / កម្មវិធី / វិណ្ណនិករណ៍ដើម និងការតាមដានភ្ជាប់ គឺ [hio_slab](https://docs.rs/hio_slab) `GenSlab` គ្រប់គ្រង កំណត់ទីតាំងតាមសរិទ្ធិ និងជំនាន់ O(1) ព្រឹត្តិការណ៍ក្នុងស្នូលយឺតមិនប៉ះតំបែកដែលបានដោះ ឬប្រើវិញ។
- ការប្រើវិញមូលដ្ឋានចែករំលែក៖ [hio_posix](https://docs.rs/hio_posix) ផ្តល់ជួរខ្សែឯកសារ និងជំនួយស្រក្តុក [hio_linux_sys](https://docs.rs/hio_linux_sys) ផ្តល់តូបូឡូជី ម៉ោង ម៉ូទ័រសញ្ញា ស្កេនដំឡាក់បង្ករ កើតកម្មវិធី អ័ព្ទចែករំលែក ការតាមដានឯកសារ និងរំពៀបវាយវិណ្ណនិករណ៍ដើម ផ្នែកខាងក្រោយ Linux ទាំងពីរចែករំលែកការអនុវត្តតែមួយ។
- គ្មានចម្លងក្នុងក្នុងស្នូល៖ ពេលបើក `fs` និង `tcp` ក៏អនុវត្ត `SendFileDriver` ដែរ តាមរយៈ `libc::sendfile` ដឹកចន្លោះឯកសារចូលស្រក្តុកស្ត្រីម ម្តងច្រើនបំផុត 1 MiB ពេលម្ជុយបញ្ជូនពេញ ឈប់នៅជ្រុងរួចសរសេរបានដើម្បីបញ្ជូនបន្ត។
- បំផ្លាញក្ដៅ៖ `Drop` នៃ `EpollSock` ក្នុងខ្សែកើតសំឡេង លុបការបង់ ត្រឡប់តំបែក បិទវិណ្ណនិករណ៍ និងកម្មងើងការងារដែលឈប់ ដោយមិនប៉ះពាល់ដោយលទល់។ `EpollFile` ចែករំលែកវិណ្ណនិករណ៍ដោយ `Rc<OwnedFd>` ការប្រតិបត្តិក្នុងដងរក្សាចម្លង ម្ចាស់ចុងក្រោយបិទ។ ជាន់ខ្ពស់តាម `sock_drop` / `file_drop` ទំនើប បោះកែងផ្ទាល់ ការដោះមិនចែកការងារ។
- ផ្នែកលក្ខណៈដាច់ដោយឡែក: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` បិទបើករៀងៗខ្លួន បង្កើតប្រ័តិករណ៍សមស្របតាមតម្រូវការ; គោលដៅមិនមែន Linux ក៏នៅអាចបកកម្មវិធីបាន។

## ការគ្រប់គ្រងលក្ខណៈ

| ឈ្មោះលក្ខណៈ | បើកតាម | សមត្ថភាពថ្មី |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| លក្ខណៈទំនើបទទេ | គ្មាន | `EpollPlatform` `EpollDriver` `EpollWake` |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, ស្ថានភាពត្រៀមខ្លួនរបស់ស៊ុក និង `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | ការអនុវត្ត `TcpDriver`, ការផ្ញើ-ទទួលវ៉ិចតូរ, ការទទួលកញ្ចប់ដោយគ្រប់គ្រងតាមប្រភេទទំហំប្រកែកដោយស្វ័យបរិបទ                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | ការអនុវត្ត `UdpDriver`, ការផ្ញើ-ទទួលចំណងជើង 64 កញ្ចប់, ការផ្ញើ-ទទួល ECN និងការផ្ញើបែបកាត់ផ្តាច់                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | ការអនុវត្ត `UdsDriver`, ស៊ុក namespace ផ្លូវ និងអប្បរគមនិយម                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, ម៉ាស៊ីន [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) ចែករំលែក                              |
| `ktls`     | `hio_linux_sys/ktls` | នៅពេលបើក `tcp` ដូចគ្នា `EpollSock` អនុវត្ត `AsKtlsFd`: `ktls_supported` រាយការណ៍លទ្ធផលសាកល្បង `install_ktls` តាមរយៈ `install_ktls_stream` ដាក់គន្លឹះផ្ញើ-ទទួល |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver` ដៃគូសញ្ញាគឺ `LinuxSignal` របស់ hio_linux_sys                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` និង `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` និង `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` និង `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, ការតាមដានថតិម្រាស, ការរង់ចាំចុងដំណើរការ, ការរង់ចាំអ្នកពណ៌នាដើម និងការតាមដានតារាង mount `EpollMountWatch`            |

ពេលបើក `fs` និង `tcp` ក៏ `EpollDriver` អនុវត្ត `SendFileDriver` បន្ថែម។

## របៀបរៀបឯកសារ

- `src/lib.rs`៖ ការរៀបម៉ូឌុល ការគ្រប់គ្រងលក្ខណៈ និងការចេញសាធារណៈកំពូល crate។
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, វដ្តព្រឹត្តិការណ៍ `epoll`, ស្ថានភាពត្រៀមខ្លួនចែករំលែក `ReactorInner`, ការដោះស្រាយជំនួយ និងជួរពន្យារពេល `hio_slab::DeferQueue` (ការផ្លាស់ប្តូរចំណាប់អារម្មណ៍សរសេរ, ការដកស៊ុក/ការព្យាបាល)។
- `src/wake.rs`៖ `EpollWake` កកើតដោយ `eventfd` និង `AwakeFlag`។
- `src/net.rs`៖ `UnboundSock` `EpollSock` `EpollBufPool` `EpollManagedBuf` ការអនុវត្ត `ReactorHost` ការបញ្ជូន `NetDriver` / `NetStdDriver` ទៅម៉ូទ័រចែករំលែក និងការគ្រប់គ្រងម្ជុយជ្រុងរួចខាងអាន (`note_stream_read`)។
- `src/tcp.rs`៖ ការបញ្ជូន `TcpDriver` និងការបញ្ជូនសាទរ `MSG_NOSIGNAL` នៃ `StreamVecHost`។
- `src/udp.rs`៖ ការបញ្ជូន `UdpDriver` និងការត្រឡប់មួយកញ្ជប់ម្តងនៃ `UdpBatchHost`។
- `src/uds.rs`៖ ការបញ្ជូន `UdsDriver`។ ផ្លូវ និងនាមស្ថានឆ្លងត្រូវបានកូដដោយម៉ូទ័រចែករំលែក។
- `src/fs.rs`៖ កែង `EpollFile` មិនច្បាស់ ស្ថិត `FsBlockHost` និងការបញ្ជូន `FsDriver`។ ប្រតិបត្តិការទូទៅផ្តល់ដោយ `hio_fsblock::op`។
- `src/fs_ext.rs`៖ `FsExtDriver` អាន-សរសេរ scatter-gather ក្បៀងចន្លោះ តំណ និងសញ្ញាម៉ោង។
- `src/fs_bulk.rs`៖ ផ្តល់ការស្កេនដំឡាក់បង្ករ និងព័ត៌មានវ៉ុលរបស់ hio_linux_sys ទៅអាងផ្លាស។
- `src/signal.rs`៖ `SignalDriver` ភ្ជាប់តារាងចុះសញ្ញាកម្មវិធី hio_linux_sys។
- `src/watch.rs`៖ `WatchDriver` និងតារាងតំបែក token ផ្អែក `GenSlab`។ ការតាមដានដំឡាក់ ការរង់ចាំសន្ទស្សកម្មវិធី និងការរង់ចាំវិណ្ណនិករណ៍ដើម។
- `src/mount.rs`៖ ការតាមដានត
- `src/proc.rs`៖ `ProcSpawnDriver` ភ្ជាប់ការអនុវត្តកើតកម្មវិធីរបស់ hio_linux_sys។
- `src/shm.rs`៖ `ShmDriver` និង `EpollShm`។
- `src/splice.rs`៖ `SendFileDriver` ដឹកចន្លោះឯកសារតាមរយៈ `libc::sendfile`។
- `src/net_ext.rs`៖ ការបំព្រួញស្រក្តុក និងការចេញកែងដើមរបស់ `NetExtDriver`។
- `src/uds_pass.rs`៖ ការបញ្ជូនវិណ្ណនិករណ៍ម៉ាស ជំនួយទទួល-បញ្ជូន និង `MAX_PASS_FD` មកពីម៉ូទ័រចែករំលែក។
- `src/tty.rs`៖ របៀបដើមស្ដីម និងការអាន-សរសេរទំហំ។
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` និង `epoll.rs` គ្របបង្អាំងការបិទបើកត្រៀមខ្លួន, តារាងស្លឹត និងជួរពន្យារពេល; ការតេស្តរួមស្ថិតនៅថតិម្រាសឫស `tests/`។
- តូបូឡូជី និងម៉ោងផ្តល់ដោយ hio_linux_sys ប្រព័ន្ធនេះមិនចេញឡើងវិញទេ។

## ការប្រើ និងចម្តារ

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // ខ្សែដទៃអាចចម្លង EpollWake រួចហៅ wake។
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### បង្វឹកមូលដ្ឋាន និងការកម្មងើងឆ្លងខ្សែ

- `EpollPlatform` អនុវត្ត `Platform`៖ `probe_topo` ត្រឡប់ `LinuxTopo` នៃ hio_linux_sys `new_driver` បង្កើត `Rc<EpollDriver>` ភ្ជាប់ខ្សែបច្ចុប្បន្ន និង `EpollWake` អាចចម្លងឆ្លងខ្សែ។ `EpollDriver::new` ជាឯកជន ការបង្កើតគឺតាមច្បាប់ចូលតែមួយ។
- `EpollDriver` អនុវត្ត `IoDriver`៖ `flush_submit` (ម៉ូដឺលជ្រុងរួចគ្មានជួរដាក់ ត្រឡាប់ចំនួនការដឹកសញ្ញាបានឈុតវិចិត្រនេះ) `submit_wait` `reclaim_idle` `has_dirty_reclaim` `raw_poll_handle` (ត្រឡាប់វិណ្ណនិករណ៍ `epoll`) និង `local_wake`។
- `EpollDriver::cfg()` ត្រឡាប់ `DriverCfg` ពេលបង្កើត។ `register_aux_drain` ចុះកំណាក់រន្ធតរៀបរយជំនួយប្រភពយកតិច។ បើក `fs` ហើយ `fs_pool_started` និង `fs_pool` រាយការណ៍ និងកម្មងើងអាងផ្លាសវ៉ែនតានេះរៀងៗខ្លួន។
- `EpollWake` អនុវត្ត `RemoteWake` `wake` អាចហៅក្នុងខ្សែណាមួយ។ កែងបង្កើតដោយ `new_driver` ចម្លងចែករំលែក `eventfd` តែមួយ។ ក្រោយបិទវ៉ែនតា ការហៅក្លាយជាការរស់ទទេ។
- `hio_posix::aux::AuxDrain::drain` ត្រឡាប់ចំនួនធាតុដែលបានដំណើរការវិចិត្រនេះ។ `submit_wait` ត្រឹមត្រូវការរក្សាបានចុះស្នង់មុនគេង និងបន្ទាប់ពីត្រឡាប់ នីមួយៗម្តង ធាតុដែលខ្សែកូនចិត្យរុចចូលមិនចាំបាច់រង់ចាំកាលវិនិច្ឆ័យទេ។

### តូបូឡូជី និងម៉ោង

- `LinuxTopo` នៃ hio_linux_sys អនុវត្ត `Topology` អាន CPU ហ្វូហ្គិកដែលអនុញ្ញាត និងផ្តល់ `pin_current` `pin_verify` ភ្ជាប់ខ្លួន។
- `LinuxClock` នៃ hio_linux_sys អនុវត្ត `Clock` `now_ns` អានម៉ោងឯកត្រង់៖ `mono_now_ns` ត្រឡាប់សញ្ញាម៉ោងណាណ៉ូវិនាទីនៃម៉ោងដដែល។
- `platform::IS_NATIVE` បង្ហាញថាការរៀបបច្ចុប្បន្នត្រងតាមប្លាតហ្វូរម Linux ឬមិនទេ។

### ស្រក្តុក និងម្ជុយ

ត្រូវបើកលក្ខណៈ `net`។

- `UnboundSock` សរសេរវិណ្ណនិករណ៍ដែលមិនទាន់ចូលវ៉ែនតាណាមួយ អនុវត្ត `AsRawFd` និង `AsFd` អាចមើលគ្រួសារប្រតិបត្តិ និងប្រភេទដោយ `domain` `sock_type` ហើយប្តូរទៅខ្លួនគោលដៅតាមតម្លៃ។
- `EpollSock` ជាស្រក្តុកដែលវ៉ែនតាបានយកមករួច ផ្តល់ `raw_fd` `domain` `sock_type` និង `AsRawFd`។ ប្រភេទនេះមិនអាចឆ្លងខ្សែទេ៖ ក្រោយបិទ `raw_fd` ត្រឡាប់ `-1`។
- `EpollBufPool` និង `EpollManagedBuf` ជាឈ្មោះអ្នរ័នរបស់ `ManagedBufPool` និង `ManagedBuf` ក្នុង [hio_buf](https://docs.rs/hio_buf) រៀងៗខ្លួន ចែករំលែកការអនុវត្តតែមួយជាមួយផ្នែកខាងក្រោយផ្សេងទៀត។
- `EpollDriver` អនុវត្ត `NetDriver`៖ `sock_open` `sock_adopt` `buf_pool_new` `sock_close` និង `sock_drop` ទំនើប។ ក៏អនុវត្ត `NetStdDriver` ផ្តល់ `sock_from_std_tcp` និង `sock_from_std_udp` ដែរ។
- វិណ្ណនិករណ៍ថ្មីទាំងអស់កំណត់ជាមិនសរសេរចាក់ និង `FD_CLOEXEC` ហើយតាម `SockCfg` អនុវត្តជម្រើសប្រើសាធារណៈអាសយដ្ឋាន ម្ជុយទទួល-បញ្ជូន និង `IPV6_V6ONLY` ជាដើម។

### TCP និងការបញ្ជូនឯកសារ

ត្រូវបើកលក្ខណៈ `tcp`។

- `EpollDriver` អនុវត្ត `TcpDriver`៖ `tcp_bind` `tcp_listen` `tcp_local_addr` `tcp_peer_addr` `tcp_set_nodelay` `tcp_accept_unbound` `tcp_connect` `tcp_connect_with` `tcp_recv` `tcp_recv_managed` `tcp_recv_vec` `tcp_send` `tcp_send_zc` `tcp_send_vec` និង `tcp_shutdown`។
- `tcp_connect_with` បញ្ចប់បង្កើតសម្ព័ន្ធដាច់ រួចបញ្ជូនកញ្ជប់ដំបូង។ សម្ព័ន្ធឆ្លាស់រលកប្រើជ្រុងរួចសរសេរបានជាសញ្ញា និងប្រើ `SO_ERROR` បែងចែកជោគវ័យពីបដិសេធ។
- `tcp_recv_managed` យកតែជ្រុងរួចអានដែលក្នុងស្នូលដាក់ តាមជម្រើសទំហំស្វ័យប្រវត្តិ 3 បីតក្នុងមួយស្រក្តុក (K1/K2/K4/K16/K64 ដំបូង K4) ខ្ចីក្តារអាង៖ អានពេញកំណត់ក្តារ ឡើងមួយជម្រាល អានខ្លីជាប់ៗ ចុះមួយជម្រាល `EAGAIN` រក្សាជម្រាល។ ផ្លូវក្តៅមិនហៅ `FIONREAD` ទៀតហើយ មិនត្រូវការ `MSG_PEEK` ពិនិត្យគែមចាស់ទៀតទេ។ `FIONREAD` រក្សាតែជាចម្តារសួរសមត្ថភាពសាធារណៈ `NetExtDriver::sock_fionread`។
- ការទទួលវ៉ិកទ័រប្រើ `readv` ការបញ្ជូនវ៉ិកទ័រប្រើ `sendmsg` មាន `MSG_NOSIGNAL` `iovec` មិនលើស 16 ដាក់លើ stack លើសពីនេះប្តូរទៅ heap ហើយកំណត់ដោយ `UIO_MAXIOV`។ `tcp_send_zc` លើ `epoll` គ្មានផ្លូវគ្មានចម្លង ដូច `tcp_send` ដែរ។
- ពេលបើក `fs` និង `tcp` ក៏ `SendFileDriver::send_file_raw` ដឹកចន្លោះឯកសារដោយ `sendfile`។ កន្លាតលើសជួរដែល `i64` បង្ហាញបាន រាយកំហុស ប្រវែងកាត់តាមចន្លោះដែលនៅអាចបង្ហាញបាន ការសំណើប្រវែងសូន្យត្រឡាប់ផ្ទាល់។
- បន្ទាប់ពីបើក `ktls` ការអនុវត្ត `AsKtlsFd` នៃ `EpollSock` រាយការណ៍លទ្ធផលរក្សាទុករបស់ `probe_kernel_tls` តាមរយៈ `ktls_supported` `install_ktls` តាមរយៈ `install_ktls_stream` បដិសេធដៃគូ non-stream មុនពេលដាក់គន្លឹះផ្ញើ-ទទួល; បើមិនបើកលក្ខណៈនេះ `AsKtlsFd` ជាការអនុវត្តទទេ ខ្សែភាពសមត្ថភាពគឪ false។

### ដឹកជញ្ជូន UDP

ត្រូវបើកលក្ខណៈ `udp`។

- `EpollDriver` អនុវត្ត `UdpDriver`: ការកំណត់រូបកម្មសមកាលករ `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; ការផ្ញើ-ទទួលមិនសមកាលករ `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; ផ្លូវលឿនមិនបាំង `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`។
- កំណត់បំផុតបង្ករមួយគឺ 64 កញ្ជប់។ ទទួល-បញ្ជូនបង្ករ អាទិភាពប្រើ `recvmmsg` `sendmmsg` ម្តង ដំណើរការពេញបង្ករ ក្នុងស្នូលមិនទាន់អនុវត្ត ត្រឡប់ទៅទទួល-បញ្ជូនមួយកញ្ជប់ម្តង `recvmsg` `sendmsg`។
- `set_gro` កំណត់ `UDP_GRO`។ `gso_max_seg` ដាក់សាកម្តង ពិនិត្យការគាំទ្រ `UDP_SEGMENT` ត្រឡាប់កំណត់បំផុតនំផ្ទុកតាមគ្រួសារអាសយដ្ឋាន (IPv4 65507 IPv6 65487) ពេលសាកបរាជ័យ ឬកំណត់វិញបរាជ័យ ត្រឡាប់ 1។ `udp_send_gso` បញ្ចូលកែងច្រើនបំផុត 64 ចូល `sendmsg` ម្តងមាន `UDP_SEGMENT`។
- អាសយដ្ឋានគោលដៅស្រក្តុកដែលភ្ជាប់រួច ពិនិត្យដោយភាគីឆ្ងាយដែលកំណត់ពេលយកមករួច និង `udp_connect` ការបញ្ជូនបង្ករមិនហៅ `getpeername` បង្ករម្តងទេ។ អាសយដ្ឋានគោលដៅមិនត្រូវគ្នា មិនប្រក្រាយតាម `EISCONN` ដដែល។

### ស្រក្តុកឌូមែន Unix

ត្រូវបើកលក្ខណៈ `uds`។

- `EpollDriver` អនុវត្ត `UdsDriver`៖ `uds_bind` `uds_listen` `uds_accept_unbound` `uds_connect` `uds_recv` `uds_send` និង `uds_shutdown` គាំទ្រផ្លូវប្រព័ន្ធវិក្កេត និងឈ្មោះឆ្លងដែលប្រេក់ដំបូងជា NUL។
- `uds_bind` ជួប `EADDRINUSE` ពិនិត្យផ្លូវជាមុន៖ តែធាតុចាស់ដែលនៅជាឯកសារស្រក្តុក ហើយបដិសេធការភ្ជាប់ ទើបលុបរួចសាកវិញ អ្នកស្តាប់សកម្ម និងឯកសារធម្មតាទុកដដែល។

### ប្រតិបត្តិការឯកសារ

ត្រូវបើកលក្ខណៈ `fs`។

- `EpollFile` ផ្តល់ `raw_fd` `AsRawFd` និង `Debug`។ ក្រោយបិទ `raw_fd` ត្រឡាប់ `-1`។
- `EpollDriver` អនុវត្ត `FsDriver`៖ `file_open` `file_read_at` `file_write_at` `file_sync` `file_set_len` `file_alloc` `file_advise` `file_stat` `file_close` `file_drop` ទំនើប និង `fs_stat` `fs_mkdir` `fs_mkdir_all` `fs_unlink` `fs_rmdir` `fs_rename` `fs_sync_dir` `fs_read_dir`។
- `file_open` គាំទ្រ `O_DIRECT` និងការបង្ហាញបិទម្ជុយ។ អាន-សរសេរកំណត់ទីតាំងប្រើ `pread` និង `pwrite` មិនប្តូរដូច្ន៍ឯកសារចែករំលែកទេ។ `file_sync` របស់ `SyncMode::Data` និង `Barrier` ដំណើរការតាម `fdatasync` `Full` តាម `fsync`។
- `EpollDriver` អនុវត្ត `FsExtDriver`៖ `file_from_raw` `file_readv_at` `file_writev_at` `file_try_lock_range` `file_unlock_range` `fs_read_link` `fs_symlink` `fs_hard_link` និង `fs_set_time`។

### សញ្ញា

ត្រូវបើកលក្ខណៈ `signal`។

- `EpollDriver` អនុវត្ត `SignalDriver` `Cap::signal` ជា `POSIX_SUPPORTED` ហើយផ្តល់ `signal_open` `signal_next` និង `signal_close`។ កែងសញ្ញាគឺ `hio_linux_sys::signal::LinuxSignal` ប្រើរួមជាមួយផ្នែកខាងក្រោយ `io_uring` ចុះសញ្ញាកម្មវិធី និងកម្មវិធីដំណើរការសញ្ញាតែមួយ។
- ស្ថានភាពដាក់ទីតាំងម្ជុយលើបង្វឹក។ `signal_open` ដាក់ពិត `signal_close` និងបិទវ៉ែនតា រើសថាមពលតាមស្ថានភាពពិតប្រាកដ។ វិចិត្ធគ្មានអ្នកស្តាប់ មិនយកស្ថានភាពសញ្ញាទេ។

### ការរៀបឆ្លងប្លាតហ្វូរម

គោលដៅមិនមែន Linux ប្រព័ន្ធនេះទទេ ប្រភេទបង្វឹក បណ្តាញ ឯកសារ និងសញ្ញាមិនមានទេ។ វឡ្វែកជាន់ខ្ពស់ដូច្នេះអាចបញ្ចប់ការរៀប និងពិនិត្យឆ្លងប្លាតហ្វូរមក្នុង macOS Windows ជាដើម។
