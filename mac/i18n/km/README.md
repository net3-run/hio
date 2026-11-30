[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

ប្រព័ន្ធបាត macOS សម្រាប់ runtime នៃ hio ដែលអនុវត្តផ្ទាល់ដោយផ្អែកលើ interface `kevent64` របស់ `kqueue` ផ្តល់មុខងារគ្រប់គ្រង topology និងគុណភាពសេវា ការរញ៉ែកឆ្លងឈ្នាប់ cache រួចរាល់នៃ socket TCP UDP socket ដែន Unix និងអាវាហារឯកសារដែលដំណើរការតាមតម្លៃ ទៅកាន់ loop ប្រតិបត្តិការលើគ្រាប់តែមួយ។

macOS មិនមាន `eventfd` ហើយមិនអាចបញ្ជូនការស្នើមករដ្ឋសិក្ខាសម្រាប់ socket នោះទេ។ `hio_mac` ប្រើអ្នកពណ៌នា `kqueue` មួយដើម្បីទ្រទ្រ loop ការបញ្ជូន ការប្រមូល និងការរញ៉ែកសុទ្ធតែប្រមូលផ្តុំទៅផ្លូវតែមួយ ចំណែកឯកសារធម្មតាមិនអាចដំណើរការដោយ `kqueue` បានទេ ដូច្នេះទុកឱ្យខ្សែអ្នកប្រើប្រាស់អាវាហារឯកសារដែលដំណើរការតាមតម្លៃច្រក។

## លក្ខណៈសំខាន់ៗ

- រង្វិលជុំព្រឹត្តិការណ៍ descriptor តែមួយ៖ ការដាក់ស្នើ ការប្រមូល និងការដាស់ ប្រើ `kqueue` រួមគ្នា; ការផ្លាស់ប្តូរត្រូវបានដាក់ជាក្រុម 128 ធាតុហើយបញ្ជូនទៅ kernel ព្រមទាំងអានការឆ្លើយតប `EV_ERROR`; ដែនកំណត់សម្រាប់បាច់ព្រឹត្តិការណ៍ក៏ 128 ដែរ។
- ការរួចរាល់ដែលជំហាន (edge-triggered readiness)៖ ពេល adopt ដំបូង រក្សាទុកជាទីប្រឹក្សា `EVFILT_READ` និង `EVFILT_WRITE` (ជាមួយ `EV_CLEAR`) បញ្ជូនជាមូលពេល `submit_wait` រង្វាន់បន្ទាប់ ពេលស្ថិតក្នុងស្ថានភាពស្ថិរភាព មិនបញ្ជូនការផ្លាស់ប្តូរទៀត ដូច្នេះ socket មួយនីមួយៗភ្ជាប់ផ្ទាល់នឹង cache គ្រាប់តែមួយ `Rc<SockReady>` ផ្លូវក្តៅមិនមាន lock។
- ការដាស់ឆ្លង thread៖ `MacWake` កាន់ទង់ភ្ញាក់ដែលចែករំលែក និង `EVFILT_USER` ដែលបានចុះបញ្ជីរួច; ពេលរង្វិលជុំគោលដៅកំពុងដំណើរការ វាគ្រាន់តែផ្លាស់ប្តូរទង់ប៉ុណ្ណោះ ហើយមានតែពេលគោលដៅកំពុងដេក ឬជិតដេកទេ ទើបចូលទៅ kernel ដោយ `NOTE_TRIGGER`។
- ការដាក់គុណភាពសេវា៖ `MacTopo` ញែកស្នូលដំណើរការខ្ពស់ និងស្នូលសន្សំសំចៃពី `hw.perflevel*`; ពេលដាក់ វាកំណត់ class គុណភាពសេវារបស់ `pthread` ព្រមទាំងបន្ថែមតម្រុយ cache affinity របស់ Mach។
- អាវាហារឌីសដែលជម្រើសបាន៖ `FsPool` ដំណើរការនៅពេលប្រតិបត្តិការឯកសារដំបូង ខ្សែអ្នកប្រើប្រាស់ស្ថិតស្ថិតលើគ្រាប់ប្រសិទ្ធភាពដោយ `QOS_CLASS_USER_INITIATED` ដើម្បីជៀសវាងការបង់ពេលវេលារង្វង់នៃការរញ៉ែកឆ្លងក្រុមពេលមានការប្រព្រួតស្រប គ្រាប់គ្រឹះ និងខ្សែអ្នកប្រើប្រាស់ទំនាក់ទំនងគ្នាដោយ ring SPSC ចំនួនពីរដែលស្ម័ង្ស 128 byte កន្លែង ring កំណត់ក្នុង cache line តែមួយ (`FsOp` ≤ 48 byte `SubJob` និង `DoneJob` ≤ 64 byte) ប្រអប់ `OpenPath` និង `IovSet` ទទេត្រងត្រឡប់ទៅអាវាហារដើម្បីប្រើឡើងវិញ។
- ការរៀបចំដោយស្រប (synchronous drop)៖ `Drop` របស់ `MacFile` និង `MacSock` ដោះលែងអ្នកពណ៌នា និងការចុះបញ្ជីរួចរាល់នៅខ្សែអ្នកហៅដោយផ្ទាល់តាមរយៈ `file_drop` / `sock_drop` ដោយមិនបង្កើតงาน និងមិនពឹងផ្អែកលើ loop ដំណើរការនោះទេ។
- ការកាត់លក្ខណៈពិសេសបែប orthogonal៖ `net`, `tcp`, `udp`, `uds`, `fs` នីមួយៗមាន gate ដោយឡែក ហើយនាំចូល primitive ដែលពាក់ព័ន្ធតាមតម្រូវការ។

## ការគ្រប់គ្រងលក្ខណៈពិសេស

| ឈ្មោះលក្ខណៈ | បើកតាមមកជាមួយ | លក្ខណៈថ្មី                                                                                     |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| លក្ខណៈទទេដើម | គ្មាន | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net`      | គ្មាន | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、តារាង readiness នៃ socket                    |
| `tcp`      | `net`    | ការអនុវត្ត `TcpDriver`、ការបង្កើតការតភ្ជាប់ `connectx`、ការផ្ញើ/ទទួលវ៉ិចទ័រ、ការទទួលដំណាក់ដោយគ្រប់គ្រងតាមសញ្ញា `kevent64_s::data` |
| `udp`      | `net`    | ការអនុវត្ត `UdpDriver`、ការផ្ញើ/ទទួលបាច់ 64 កញ្ចប់、ការផ្ញើ/ទទួល ECN、ការផ្ទៀងផ្ទាត់អាសយដ្ឋានគោលដៅនៃ socket ដែលបានតភ្ជាប់ |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（ការផ្ទេរ handle ច្រើនដោយអាតូមតាម `SCM_RIGHTS`）                    |
| `fs`       | គ្មាន | `MacFile`、`FsOp`、`FsPool`、ឯកសារ async ពេញសំណង និង `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`） |
| `watch`    | គ្មាន | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/បំពង់） និង `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | គ្មាន | `ShmDriver` និង `MacShm`（`shm_open` + `mmap`）                                                      |
| `proc`     | គ្មាន | `ProcSpawnDriver`（ការ kế thừa danh sách trắng `posix_spawnp`、`Suspend`/`Resume`/`Kill`）            |
| `tty`      | គ្មាន | `TtyDriver` និង `MacRawGuard`                                                                          |
| `signal`   | គ្មាន | `SignalDriver` និង `MacSignal`（`EVFILT_SIGNAL`）                                                     |

នៅពេលបើកទាំង `fs` និង `tcp` ក្នុងពេលតែមួយ `MacDriver` អនុវត្តបន្ថែម `SendFileDriver` ដោយបញ្ជូនចន្លោះឯកសារទៅ socket តាម `sendfile` របស់ Darwin។

## ប្លង់ឯកសារ

- `src/lib.rs`៖ ការរៀបចំ module, ការគ្រប់គ្រងលក្ខណៈពិសេស និងការនាំចេញសាធារណៈនៅ root របស់ crate។
- `src/error.rs`៖ `MacError` និងការបម្លែងទៅជា `io::Error`។
- `src/topo.rs`៖ ការញែក topology និងការដាក់គុណភាពសេវារបស់ `MacTopo`, `MacClock`, `mono_now_ns`។
- `src/wake.rs`៖ ការអនុវត្ត `MacWake` សម្រាប់ទង់ភ្ញាក់ដែលចែករំលែក និងការដាស់ដោយ `EVFILT_USER`។
- `src/kqueue.rs`៖ `MacPlatform`, `MacDriver`, `AuxDrain` និងរង្វិលជុំព្រឹត្តិការណ៍ `kevent64`។
- `src/net.rs`៖ `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, ការអ៊ិនកូដអាសយដ្ឋាន socket និងការរង់ចាំភាពរួចរាល់។
- `src/tcp.rs`៖ `TcpDriver`, ការបង្កើតការតភ្ជាប់ដោយ `connectx`, ការផ្ញើ/ទទួលជាវ៉ិចទ័រ, ការទទួលដែលគ្រប់គ្រង និង `sendfile`។
- `src/udp.rs`៖ `UdpDriver`, `MsghdrX`, ការដំណើរការជាបាច់ដោយ `recvmsg_x`/`sendmsg_x` និងការត្រឡប់ទៅធ្វើម្តងមួយ packet។
- `src/uds.rs`៖ `UdsDriver`, ការអ៊ិនកូដអាសយដ្ឋាន Unix domain និងការប្រមូលឡើងវិញនូវ path ចាស់។
- `src/fs_pool.rs`៖ `FsPool`, ring single-producer single-consumer, `FsOp`, `FsFuture`, `FsOutcome`។
- `src/fs.rs`៖ `MacFile`, `FsDriver` និង `SendFileDriver`។
- `examples/wake_cancel.rs`៖ ការបង្ហាញពីការដាស់ឆ្លង thread, ការបង្ហូរជំនួយ, ការដាក់ស្នើបណ្តោះអាសន្ន និងការប្រមូលឡើងវិញពេលទំនេរ។

## ការប្រើប្រាស់ និងចំណុចប្រទាក់

ឧទាហរណ៍ដែលអាចដំណើរការបានពេញលេញខាងក្រោមត្រូវនឹង `examples/wake_cancel.rs`៖

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### ដ្រាយមូលដ្ឋាន និងការដាស់ឆ្លង thread

- `MacPlatform` អនុវត្ត `Platform`; `probe_topo` ត្រឡប់ `MacTopo`; `new_driver` បង្កើត `Rc<MacDriver>` ដែលភ្ជាប់ទៅ thread បច្ចុប្បន្ន និង `MacWake` ដែលអាចផ្ទេរឆ្លង thread បាន។ `MacDriver::new` មានន័យស្មើគ្នា ហើយអាចប្រើបាន។
- `MacDriver` អនុវត្ត `IoDriver` ដោយផ្តល់ `flush_submit`, `submit_wait`, `reclaim_idle` និង `local_wake`។ `submit_wait(None)` រង់ចាំរហូតដល់បញ្ចប់ មានការដាស់ ឬមាន signal; `Some(d)` កំណត់រយៈពេលរង់ចាំ; timeout លើសពី `i32::MAX` វិនាទី នឹងត្រូវបានកាត់ឱ្យខ្លី។
- `MacDriver` ក៏មាន `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` និង `register_aux_drain` ផងដែរ។ បន្ទាប់ពីបើក `net` វាផ្តល់ `ready_live_cnt`, `ready_seg_cnt`; បន្ទាប់ពីបើក `fs` វាផ្តល់ `fs_pool_started` និង `fs_pool`។
- `AuxDrain::drain` ត្រឡប់ចំនួនធាតុដែលបានដំណើរការក្នុងវដ្តនេះ។ `submit_wait` បង្ហូរប្រភពដែលបានចុះបញ្ជីម្តងមុនពេលដេក និងម្តងទៀតបន្ទាប់ពីត្រឡប់មកវិញ ដូច្នេះធាតុដែល thread ស្នូលរុញចូលមិនចាំបាច់រង់ចាំ timer ទេ ហើយធាតុដែល thread ផ្សេងរុញចូលនឹងមកដល់ព្រមជាមួយការដាស់។
- `MacWake` អនុវត្ត `RemoteWake` ហើយ `wake` អាចហៅបានពី thread ណាមួយ។ បន្ទាប់ពី handle ត្រូវបានបិទ ការហៅនឹងក្លាយជាប្រតិបត្តិការទទេ; នៅពេលរង្វិលជុំគោលដៅកំពុងដំណើរការ វាគ្រាន់តែកំណត់ទង់ដែលចែករំលែក ហើយនឹងបង្ក `EVFILT_USER` តែពេលគោលដៅទំនេរប៉ុណ្ណោះ។

### ការរកឃើញ topology និងនាឡិកា

- `MacTopo` អនុវត្ត `Topology` ដោយអាន `hw.nperflevels` ព្រមទាំង `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`; វាសម្គាល់ level សូន្យជាស្នូលដំណើរការខ្ពស់ និង level ដទៃទៀតជាស្នូលសន្សំសំចៃ; បើខ្វះ tree នេះ វានឹងថយក្រោយទៅប្រើ `hw.logicalcpu`, `hw.ncpu` និង `hw.physicalcpu`។
- `pin_current` កំណត់ `QOS_CLASS_USER_INTERACTIVE` ឬ `QOS_CLASS_UTILITY` តាមប្រភេទស្នូល ហើយសរសេរស្លាក cache affinity ដោយប្រើ `thread_affinity_policy`; `pin_verify` អានត្រឡប់ពីគោលនយោបាយ affinity ហើយប្រសិនបើ kernel មិនគាំទ្រការសាកសួរ វានឹងប្តូរទៅប្រើតម្រុយគុណភាពសេវារបស់ thread នេះជំនួសវិញ។
- `MacClock` អនុវត្ត `Clock`; ទាំង `now_ns` និង `mono_now_ns` អាន `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`។ នាឡិកានេះផ្តល់ដោយ commpage; ការយកគំរូមិនចូលទៅ system call ទេ ហើយរក្សាភាព monotonic ក្នុងរយៈពេលជីវិតរបស់ process។
- module `platform` មានតែក្នុងការសាងសង់សម្រាប់ macOS ប៉ុណ្ណោះ ហើយ `IS_NATIVE` គឺពិតជានិច្ច។

### socket ទូទៅ និង buffer

ត្រូវបើកលក្ខណៈពិសេស `net`។

- `UnboundSock` រុំ descriptor ដែលមិនទាន់ជាកម្មសិទ្ធិរបស់រង្វិលជុំណាមួយ អនុវត្ត `AsRawFd` និង `AsFd`; អាចប្រើ `domain`, `sock_type` ដើម្បីមើល protocol family និងប្រភេទ ហើយអាចផ្លាស់ទីរវាងស្នូលដោយតម្លៃ។
- `MacSock` គឺជា socket ដែលត្រូវបានរង្វិលជុំទទួលយករួចហើយ ផ្តល់ `raw_fd`, `domain`, `sock_type` និង `AsRawFd`។ ប្រភេទនេះមិនអាចឆ្លង thread បានទេ ហើយនៅពេល destruct វានឹងប្រគល់ slot ត្រៀមរួចជាស្រេចវិញ។
- `MacBufPool` ផ្តល់ `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` និង `mapped_byte_cnt`; `MacManagedBuf` ផ្តល់ `len`, `cap`, `is_empty`, `class`, `as_slice` ហើយអនុវត្ត `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` និង `SetLen`។
- `MacDriver` អនុវត្ត `NetDriver` ផ្តល់ `sock_open` `sock_adopt` `sock_from_std_tcp` `sock_from_std_udp` `buf_pool_new` `sock_close` និង `sock_drop` តាមលក្ខណៈមូលដ្ឋាន។ អ្នកពណ៌នាថ្មីសុទ្ធតែកំណត់ជា non-blocking `FD_CLOEXEC` និង `SO_NOSIGPIPE` ហើយអនុវត្តការប្រើសំណាត់ឡើងវិញ `TCP_NODELAY` buffer ទទួល-ផ្ញើ និង `IPV6_V6ONLY` តាម `SockCfg`។
- ការអ៊ិនកូដអាសយដ្ឋានសរសេរទៅ `sin_len` ឬ `sin6_len`; ពេលឌិកូដ ដំបូងផ្ទៀងផ្ទាត់ថាប្រវែងគ្រប់គ្រាន់គ្របដណ្តប់ address family និង variant ដែលពាក់ព័ន្ធ សិននោះទើបអាន field។

### ការផ្ទេរ TCP និងការផ្ញើឯកសារ

- បន្ទាប់ពីបើកលក្ខណៈពិសេស `tcp` `MacDriver` អនុវត្ត `TcpDriver`៖ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` និង `tcp_shutdown`។
- `tcp_connect_with` ហៅ `connectx` ជាអាទិភាព ហើយផ្ញើ packet ដំបូងទៅជាមួយ SYN; ប្រសិនបើ kernel បដិសេធការហៅនេះ វានឹងថយក្រោយទៅប្រើ `connect` ធម្មតាបូករួមការផ្ញើ។ បន្ទាប់ពីការបង្កើតការតភ្ជាប់បែប async បញ្ចប់ វាប្រើ `SO_ERROR` ដើម្បីបែងចែករវាងជោគជ័យ និងការបដិសេធ។
- ការផ្ញើ/ទទួលជាវ៉ិចទ័រប្រើ `readv` និង `writev`; បើមាន `iovec` មិនលើសពី 16 វាត្រូវដាក់លើ stack ហើយបើលើសពីនោះ វាត្រូវផ្លាស់ទៅ heap និងកំណត់ដោយ `IOV_MAX`។ `tcp_send_zc` នៅលើ Darwin មិនមានផ្លូវ zero-copy ទេ ដូច្នេះវាដូចគ្នានឹង `tcp_send`។
- `tcp_recv_managed` អានតម្រុយ byte ដែលភ្ជាប់មកជាមួយព្រឹត្តិការណ៍ភាពរួចរាល់; បើចាំបាច់ វាផ្ទៀងផ្ទាត់ឡើងវិញដោយ `FIONREAD` និង `MSG_PEEK` ម្តង បន្ទាប់មកខ្ចី pool block ដែលមានទំហំតូចបំផុតតាមតម្រុយ; បើតម្រុយមិនត្រូវ វានឹងប្រគល់ pool block វិញ ហើយដេកឡើងវិញ។
- នៅពេលបើកទាំង `fs` និង `tcp` ក្នុងពេលតែមួយ `MacDriver::send_file_fd` និង `SendFileDriver::send_file_raw` ប្រើ `sendfile` ដើម្បីផ្ទេរចន្លោះឯកសារ។ ទោះបី kernel ជួប `EAGAIN` ឬ signal រំខានក៏ដោយ វានឹងសរសេរចំនួន byte ដែលបានរុញហើយ ហើយរង្វិលជុំប្រើវាដើម្បីរុញ offset ទៅមុខ; សំណើដែលមានប្រវែងសូន្យត្រូវត្រឡប់ភ្លាមៗមុនពេលហៅ។

### ការដំណើរការជាបាច់ UDP និង ECN

ត្រូវបើកលក្ខណៈពិសេស `udp`។

- `MacDriver` អនុវត្ត `UdpDriver` ដែលរួមមានការកំណត់បែប synchronous (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ការផ្ញើ/ទទួលមួយ packet និងជាបាច់បែប asynchronous (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) និងផ្លូវលឿន non-blocking (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)។
- ដែនកំណត់ក្នុងមួយបាច់គឺ 64 datagram។ `recvmsg_x` និង `sendmsg_x` ត្រូវបាន resolve តាមរយៈ `dlsym(RTLD_DEFAULT, ...)` នៅពេលប្រើលើកដំបូង ហើយ cache តាម process; ប្រសិនបើ symbol បាត់ ឬត្រឡប់ `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` វានឹងថយក្រោយទៅ `recvmsg` និង `sendmsg` ម្តងមួយ packet។ ការសាងសង់ debug អាចកំណត់ `HIO_MAC_UDP_NO_MSG_X` ដើម្បីបង្ខំឱ្យប្រើផ្លូវថយក្រោយ។
- `MsghdrX` ត្រូវបានប្រកាសតាម `struct msghdr_x` របស់ XNU ហើយការអះអាងនៅ compile-time ត្រូវបានធ្វើឡើងដើម្បីដាក់ offset នៃគ្រប់ field ក្នុង `msghdr` សាធារណៈ ព្រមទាំងទំហំ និងការតម្រឹមទាំងមូល ឱ្យស៊ីគ្នាជាប់នឹង structure នេះ។
- ផ្នែកទទួលអាន traffic class នៃ packet នីមួយៗតាមរយៈ `IP_RECVTOS` ឬ `IPV6_RECVTCLASS` ហើយយក bit ពីរតូចជាងគេធ្វើជា ECN codepoint; `set_tos_ecn` សរសេរទៅ `IP_TOS` និង `IPV6_TCLASS` ដោយឡែកពីគ្នា។
- ការផ្ញើជាបាច់លើ connected socket ជាដំបូងអានភាគីម្ខាងដោយ `getpeername` ហើយប្រៀបធៀបម្តងមួយ packet; បើមិនត្រូវគ្នា វារាយការណ៍ `EISCONN` ដើម្បីជៀសវាងកុំឱ្យ `sendmsg_x` មិនអើពើនឹងអាសយដ្ឋានគោលដៅដោយស្ងាត់ៗ នៅលើ fast path នៃ connection។
- `set_gro` ទទួលសំណើ ប៉ុន្តែមិនធ្វើការរួមបញ្ចូលទេ; `gso_max_seg` ត្រឡប់ 1; `udp_send_gso` បញ្ជូនផ្នែកនីមួយៗជា datagram ឯករាជ្យទៅកាន់ការហៅជាបាច់។

### Unix domain socket

ត្រូវបើកលក្ខណៈពិសេស `uds`។

- `MacDriver` អនុវត្ត `UdsDriver` ដោយផ្តល់ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` និង `uds_shutdown`។
- path ត្រូវតែជា filesystem path មិនទទេ៖ ឈ្មោះ abstract ដែល byte ដំបូងជា NUL ត្រូវបានបដិសេធ; NUL នៅខាងក្នុង និងករណីដែល path រួមជាមួយ NUL បញ្ចប់មិនអាចដាក់ក្នុងប្រវែង `sun_path` បាន ក៏រាយកំហុសដូចគ្នា; ពេលអ៊ិនកូដ វាសរសេរទៅ `sun_len` ដោយប្រវែងគ្របដណ្តប់ address family, path និង NUL បញ្ចប់។
- នៅពេល `uds_bind` ជួប `EADDRINUSE` ជាដំបូងវាភ្ជាប់ទៅ path នោះដោយប្រើ datagram probe៖ មានតែធាតុចាស់ដែលនៅតែជា socket file ហើយត្រឡប់ `ECONNREFUSED` ប៉ុណ្ណោះដែលនឹងត្រូវលុប រួចព្យាយាមឡើងវិញ; អ្នកស្តាប់ដែលកំពុងសកម្ម ឯកសារធម្មតា directory និង symlink នឹងរក្សាដើមដដែល។

### ប្រតិបត្តិការឯកសារ និងអាងឌីស

ត្រូវបើកលក្ខណៈពិសេស `fs`។

- `MacFile` ផ្តល់ `raw_fd`, `AsRawFd` និង `Debug`។ descriptor ត្រូវបានរក្សាទុកជា `Rc<OwnedFd>`; ប្រតិបត្តិការដែលកំពុងដំណើរការកាន់ clone ផ្ទាល់ខ្លួន ហើយបន្ទាប់ពីបោះបង់ future និងទម្លាក់ handle វានៅតែត្រូវបានបិទដោយអ្នកកាន់ចុងក្រោយ។
- `FsPool` ត្រូវបានចាប់ផ្តើមតាមតម្រូវការដោយ `MacDriver::fs_pool`។ `submit` ត្រឡប់ `FsFuture`; `submit_batch` ត្រឡប់ `Vec<FsFuture<R>>` ដែលរៀបតាមលំដាប់ input ហើយ output របស់ពួកវាទាំងអស់ជា `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` និង `worker_qos` ត្រូវបានប្រើសម្រាប់ការសង្កេត។
- `FsOp` ផ្តល់ `nop`, `callback` ព្រមទាំង constructor មិនមានសុវត្ថិភាព `read_at`, `write_at` ដែលតម្រូវឱ្យអ្នកហៅធានាថា descriptor និង buffer នៅរស់។ នៅពេល future ត្រូវបានបោះបង់មុនកាលកំណត់ វានឹង short-circuit តាមទង់ cancel របស់ ring slot; payload ដែលត្រូវបានបោះបង់នឹងឈប់នៅក្បែរ slot ហើយត្រូវបានដោះលែងដោយ thread ស្នូល នៅពេលបង្ហូរព្រឹត្តិការណ៍បញ្ចប់។
- រវាង thread ស្នូល និង thread ការងារ មាន ring single-producer single-consumer ពីរ ដែលមាន 256 slot; index ទាំងពីរនីមួយៗកាន់កាប់ 128 byte cache line មួយ; thread ការងារអនុវត្ត fence `SeqCst` មុនពេលចូលដេក ហើយ thread ស្នូលក៏អនុវត្ត fence `SeqCst` មុនពេលគោះកណ្តឹង ដើម្បីជៀសវាងការបំប្លែងលំដាប់ store និង load នៅលើ ARM64 ធ្វើឱ្យបាត់ការដាស់។ thread ការងារចាប់ panic នៃប្រតិបត្តិការ ហើយផ្សព្វផ្សាយការបញ្ចប់ជាកំហុស ដើម្បីជៀសវាងការបាត់បង់ ring slot ជាអចិន្ត្រៃយ៍។
- `MacDriver` អនុវត្ត `FsDriver`៖ `direct_supported` `file_open` `file_read_at` `file_write_at` `file_sync` `file_set_len` `file_alloc` `file_advise` `file_stat` `file_close` `file_drop` តាមលក្ខណៈមូលដ្ឋាន រួមទាំង `fs_stat` `fs_mkdir` `fs_mkdir_all` `fs_unlink` `fs_rmdir` `fs_rename` `fs_sync_dir` និង `fs_read_dir`។
- Darwin មិនមាន `O_DIRECT` ទេ; `direct_supported` ត្រឡប់ពិត; ពេលបើក វាបិទ unified buffer cache សម្រាប់ descriptor នោះដោយ `F_NOCACHE`; ការបដិសេធតម្រុយនេះនឹងធ្វើឱ្យការបើកបរាជ័យ; `no_cache` គ្រាន់តែព្យាយាមបិទ cache តាមលទ្ធភាពប៉ុណ្ណោះ។ ការអាន/សរសេរធម្មតាត្រូវបានប្រគល់ទៅ thread ការងារតាម `pread` និង `pwrite` រៀងគ្នា ដោយប្រវែងក្នុងមួយដងមិនលើស `i32::MAX`; handle ដែលមាន `O_APPEND` ត្រូវប្តូរទៅប្រើ `write` វិញ ព្រោះ XNU នឹងបោះបង់អត្ថន័យនៃការបន្ថែមនៅលើ `pwrite`។
- `SyncMode::Data` និង `SyncMode::Barrier` របស់ `file_sync` ប្រើ `F_BARRIERFSYNC`; `SyncMode::Full` ប្រើ `F_FULLFSYNC`; ប្រសិនបើ volume មិនគាំទ្រពាក្យបញ្ជាដែលត្រូវគ្នា វានឹងថយក្រោយទៅ `fsync`។ `fs_sync_dir` បើក directory ដោយ `O_DIRECTORY` រួចអនុវត្ត `F_FULLFSYNC`។
- `file_alloc` ប្រើ `F_PREALLOCATE` និង `F_PEOFPOSMODE` ដើម្បីកក់ទុករហូតដល់ចុងគោលដៅ; ដំបូងវាទាមទារភាពបន្តបន្ទាប់ ប្រសិនបើបរាជ័យ វានឹងដកលក្ខខណ្ឌបន្តបន្ទាប់ចេញ រួចព្យាយាមម្តងទៀត; `file_advise` បើក/បិទការអានជាមុនតាមលំដាប់ដោយ `F_RDAHEAD`; `Advise::DontNeed` ត្រឡប់ភ្លាមៗ។

### ការសាងសង់ឆ្លងប្រព័ន្ធមិនមែន macOS

នៅលើ target ដែលមិនមែន macOS ម៉ូឌុល driver, network និង file មិនត្រូវបាន compile ទេ; មានតែ `MacError` និង `From<MacError> for io::Error` ប៉ុណ្ណោះដែលត្រូវបាន export; ម៉ូឌុល `platform` ក៏មិនមានដែរ។ ដោយសារហេតុនេះ workspace ថ្នាក់លើអាចបញ្ចប់ការចងក្រង និងការត្រួតពិនិត្យ cross-platform នៅលើបរិស្ថានដូចជា Linux, Windows ជាដើម។
