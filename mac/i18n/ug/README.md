[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio رەنتىمىنىڭ macOS ئارقا تەرەپى، بىۋاسىتە `kqueue` نىڭ `kevent64` ئارپىسى ئاساسىدا قۇرۇلغان، بىر يادرودىكى ئىجرا ھالقىغا توپولوگىيە ۋە مۇلازىمەت سۈپىتى مەشغۇلاتى، يانتار ئارچىسى ئويغىتىش، سوكت ھازىرلىق كېشىسى، TCP، UDP، Unix دائىرىسى سوكتلىرى ۋە ئېھتىياجىغا قاراب قوزغىتىلىدىغان ھۆججەت دەرلىكىنى تەمىنلەيدۇ.

macOS نىڭ `eventfd` يوق، سوكتلار ئۈچۈن ئاسىنخرون يوللاشنىمۇ قىلالماس. `hio_mac` بىر دانە `kqueue` تەسۋىرچە تومۇرى ئارقىلىق ھالقنى ئالدىن ئالغان، يوللاش، يىغىش ۋە ئويغىتىش ھەممىسى بىر يولغا يىغىلغان؛ ئادەتتىكى ھۆججەتلەرنى `kqueue` بىلەن سوقالمايدۇ، ئېھتىياجىغا قاراب قوزغىتىلىدىغان ھۆججەت دەرلىكى يانتارلىرىغا قالدۇرىدۇ.

## ئاساسىي ئالاھىدىلىكلەر

- يەككە تەسۋىرلىگۈچى ئىشارەت ھالىقى: تاپشۇرۇش، تۈپۈن ۋە قوزغىتىش بىر `kqueue` نى ئورتاق ئىشلىتىدۇ؛ ئۆزگىرىشلەر 128 دىن پارچە پارچە يادروغا تاپشۇرۇلىدۇ ۋە `EV_ERROR` جاۋابى ئوقۇلىدۇ، ئىشارەت پارتىسى يۇقىرى چەكلىمىسىمۇ 128.
- چەك-چۈرۈك ھەرىكەتلەندۈرۈش ھازىرلىقى: بىرىنچى قوبۇل قىلىشتا `EVFILT_READ` ۋە `EVFILT_WRITE` (`EV_CLEAR`) مۇقتىدەن ساقلىنىدۇ، كېيىنكى `submit_wait` ھالقىدا توپچە تەسلىمە تىزىملىتىلىدۇ، مۇستەھكەم ھالەتتىكى ئۆز-ئارا يوللاشتا ئۆزگىرىش تەسلىمى قىلىنمايدۇ؛ ھەر بىر سوكت بىۋاسىتە `Rc<SockReady>` بىر يادرو كېشىسى بىلەن بىرلەشتۈرۈلگەن، قۇرۇق يول بېكەلسىز.
- خەتچى ئارىلىق قوزغىتىش: `MacWake` ئورتاق ئۈيرگۈن بەلگىسى بىلەن تىزىملىتىلغان `EVFILT_USER` نى ساقلايدۇ؛ نىشان ھالقى جارىانلاشتىغاندا پەقەت بەلگىنى ئۆزگەرتىدۇ، نىشان يۇتۇقلىنىدۇ ياكى يۇتۇقلىنىش ئالدىدا بولغاندىلا `NOTE_TRIGGER` بىلەن يادروغا كىرىدۇ.
- مۇلازىمەت سۈپىتى ئورنىلاشتۇرۇش: `MacTopo` `hw.perflevel*` تىن ئۈنۈملىك چوڭلار ۋە ئىقتىسادىي چوڭلارنى ھەل قىلىدۇ، ئورنىلاشتۇرغاندا `pthread` مۇلازىمەت سۈپىتى تىپىنى بەلگىلەيدۇ، شۇنداقلا Mach كېشمە يېقىنلىق كۆرسىتىشى قوشىدۇ.
- ئارزى قىلىنغان دىسك دەرلىكى: `FsPool` بىرىنچى ھۆججەت مەشغۇلاتىدا قوزغىتىلىدۇ، خىزمەت يانتارلىرى `QOS_CLASS_USER_INITIATED` بىلەن ئىقتىدار يادروسىدا توختىتىلىدۇ، ئوخشاش ۋاقىتتۇرۇش يىغىنچىقىدا كۈشتە ئويغىتىش كىچىكىلىكىنى ئۆتۈۋەتكۈزىدۇ؛ مەركىز ۋە خىزمەت يانتارلىرى ئىككى 128 بىت سىزىقلىغۇن تاللاش يالغۇز-ئالتاقا يالغۇز ھالق ئارقىلىق ماسلىشىدۇ، ھالق يۆلىكلىرى بىر كېشە قاتارىغا بولۇنغان (`FsOp` ≤ 48 بىت، `SubJob` ۋە `DoneJob` ≤ 64 بىت)، بوش `OpenPath` ۋە `IovSet` تەكلىكلىرى دەرلىككە قايتۇرۇلۇپ قايتا ئىشلىتىلىدۇ.
- ئوخشاش ۋاقىتتۇرۇش پارچىلاش: `MacFile` ۋە `MacSock` نىڭ `Drop` ى بىۋاسىتە بۆلۈنمىگەن `file_drop` / `sock_drop` ئارقىلىق چاقىرىش يانتارىدا تەسۋىرچە تومۇر ۋە ھازىرلىق تىزىملىنىشىنى ئازادى قىلىدۇ، مەشغۇلات بەلگىلىنمەيدۇ، ھالق ئىشلىنىشىگەمۇ تايانمايدۇ.
- ئۆزئارا ئالاھىلىك پارتىلىرى: `net`، `tcp`، `udp`، `uds`، `fs` ھەر بىرى ئۆزىنىڭ بۆگىلىمىدە تەڭشەلگەن، ئېھتىياجغا قاراپ ماس بولىقلار كىرىدۇ.

## ئالاھىلىك بۆگىلىمى

| ئالاھىدىلىك ئاتى | ماس قىلىپ ئېچىلىدىغان | يېڭى ئىمكانىيەت                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| بۆلۈم بوش ئالاھىدىلىك | يوق       | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net`      | يوق       | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、سوكت ئامادە جەدۋىلى                                |
| `tcp`      | `net`    | `TcpDriver` نىڭ ئەمەلىيەتلەشتۈرۈشى、`connectx` ئۇلاش、ۋېكتور يوللامىسى、`kevent64_s::data` كۆرسىتىشى بويىچە باشقۇرۇلغان قوبۇل قىلىش                    |
| `udp`      | `net`    | `UdpDriver` نىڭ ئەمەلىيەتلەشتۈرۈشى、64 پاكېتلىق توپلاملىق يوللاش ۋە قوبۇل قىلىش、ECN يوللاش ۋە قوبۇل قىلىش、ئۇلانغان سوكت نىشان تەكشۈرۈش                                        |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` كۆپ دەلىل ئاتوم ئۆتكۈزۈش）                                    |
| `fs`       | يوق       | `MacFile`、`FsOp`、`FsPool`、تولۇق ئاسينخرون ھۆججەت ۋە `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）    |
| `watch`    | يوق       | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/بۇرۇقلۇق）ۋە `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | يوق       | `ShmDriver` ۋە `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | يوق       | `ProcSpawnDriver`（`posix_spawnp` ئاق رەسمىيە تىزىملىك ئىراستى、`Suspend`/`Resume`/`Kill`）                            |
| `tty`      | يوق       | `TtyDriver` ۋە `MacRawGuard`                                                                         |
| `signal`   | يوق       | `SignalDriver` ۋە `MacSignal`（`EVFILT_SIGNAL`）                                                     |

`fs` بىلەن `tcp` بىرلىكتە ئېچىلغاندا، `MacDriver` قوشۇمچە `SendFileDriver` نى ئىجرا قىلىدۇ، Darwin `sendfile` ئارقىلىق ھۆججەت دائىرىسىنى سوكېتكە يولغايدۇ.

## ھۆججەت تەقسىماتى

- `src/lib.rs`: مودۇل تەشكىلاتى، ئالاھىلىك بۆگىلىمى ۋە crate تۈپ ئېكسپورتى.
- `src/error.rs`: `MacError` ۋە `io::Error` غا ئايلاندۇرۇش.
- `src/topo.rs`: `MacTopo` توپولوگىيە ھەل قىلىش ۋە مۇلازىمەت سۈپىتى ئورنىلاشتۇرۇش، `MacClock`، `mono_now_ns`.
- `src/wake.rs`: ئورتاق ئۈيرگۈن بەلگىسى ۋە `EVFILT_USER` قوزغىتىش ئىجرا قىلىش `MacWake`.
- `src/kqueue.rs`: `MacPlatform`، `MacDriver`، `AuxDrain` ۋە `kevent64` ئىشارەت ھالىقى.
- `src/net.rs`: `UnboundSock`، `MacSock`، `MacBufPool`، `MacManagedBuf`، سوكېت ئادرېس كودلاش ۋە تەييارلىق ساقلاش.
- `src/tcp.rs`: `TcpDriver`، `connectx` ئۇلىنىش، ۋېكتورلىق يولۇش-قىلىش، باشقۇرۇلغان قوبۇل ۋە `sendfile`.
- `src/udp.rs`: `UdpDriver`، `MsghdrX`، `recvmsg_x`/`sendmsg_x` پارتىلاش ۋە ھەر پاكەتتىن قايتما.
- `src/uds.rs`: `UdsDriver`، Unix دائىرىسى ئادرېس كودلاش ۋە كونا يول ئاددىرلاشتۇرۇش.
- `src/fs_pool.rs`: `FsPool`، يەككە ھازىرلىغۇچ-يەككە سىغىدىق ھالقا، `FsOp`، `FsFuture`، `FsOutcome`.
- `src/fs.rs`: `MacFile`، `FsDriver` ۋە `SendFileDriver`.
- `examples/wake_cancel.rs`: خەتچى ئارىلىق قوزغىتىش، ياردەمچى بوشىتىش، مۇقەددەم تاپشۇرۇش ۋە بوش قېيىم ئاددىرلاشتۇرۇش كۆرسىتىش.

## ئىشلىتىش ۋە ئارخىۋېك

تۆۋەندىكى تولۇق ئىجرا بولىدىغان مىسال `examples/wake_cancel.rs` غا ماس كېلىدۇ:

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

### ئاساسىي ھەيدىگۈچ ۋە خەتچى ئارىلىق قوزغىتىش

- `MacPlatform` `Platform` نى ئىجرا قىلىدۇ، `probe_topo` `MacTopo` قايتۇرىدۇ، `new_driver` جارىيان قاتارغا باغلانغان `Rc<MacDriver>` ۋە خەتچى ئارىلىق يەتكۈزۈلىدىغان `MacWake` يارىتىدۇ. `MacDriver::new` تەڭ قىممەتتە ئىشلىتىلىدۇ.
- `MacDriver` `IoDriver` نى ئىجرا قىلىدۇ، `flush_submit`، `submit_wait`، `reclaim_idle` ۋە `local_wake` نى تەمىنلەيدۇ. `submit_wait(None)` تاماملىنىش، قوزغىتىش ياكى سىگنالغا ساقلايدۇ، `Some(d)` ساقلاش ۋاقتىنى چەكلەيدۇ؛ `i32::MAX` سېكۇنتتىن ئېشىپ كەتكەن ۋاقىت ۋاقتى كېسىلىدۇ.
- `MacDriver` دا `cfg`، `kq_fd`، `wake_event_cnt`، `pending_change_cnt` ۋە `register_aux_drain` بار. `net` ئېچىلغاندىن كېيىن `ready_live_cnt`، `ready_seg_cnt`؛ `fs` ئېچىلغاندىن كېيىن `fs_pool_started` ۋە `fs_pool` تەمىنلەيدۇ.
- `AuxDrain::drain` بۇ ھەيدەشتە بىرەم تەھلىك قىلىنغان بىرەم سانىنى قايتۇرىدۇ. `submit_wait` يۇتۇقلىنىشتىن بۇرۇن ۋە قايتقۇندىن كېيىن ئىككى قېتىم تىزىملىتىلگەن مەنبەلەرنى بوشىتىدۇ، شۇڭا ئاساسىي قاتاردىن تىتتىلگەن بىرەملەر ۋاقىت ئېلىپ بەرمەيدۇ، باشقا قاتارلاردىن تىتتىلگەن بىرەملەر قوزغىتىش بىلەن بىرلىكتە يېتىپ كېلىدۇ.
- `MacWake` `RemoteWake` نى ئىجرا قىلىدۇ، `wake` ھەر قانداق قاتاردا چاقىرغىلى بولىدۇ. ھۆججەت تۇتۇش ئاخىرلاشقاندىن كېيىن چاقىرىش بوش ئامالغا ئايلانىدۇ؛ نىشان ھالقى جارىانلاشتىغاندا پەقەت ئورتاق بەلگىنى بەلگىلەيدۇ، نىشان بوش ھالەتتە بولغاندىلا `EVFILT_USER` نى قوزغىتىدۇ.

### توپولوگىيە بايقاش ۋە سائەت

- `MacTopo` `Topology` نى ئىجرا قىلىدۇ، `hw.nperflevels` ۋە `hw.perflevel{level}.logicalcpu`، `hw.perflevel{level}.physicalcpu` نى ئوقۇيدۇ، ئالدىنقى دەرىجىنى ئۈنۈملىك چوڭ، قالغانلىرىنى ئىقتىسادىي چوڭ دەپ بەلگىلەيدۇ؛ بۇ دەختاق يوقتا `hw.logicalcpu`، `hw.ncpu` ۋە `hw.physicalcpu` غا قايتىدۇ.
- `pin_current` چوڭ تىپى بويىچە `QOS_CLASS_USER_INTERACTIVE` ياكى `QOS_CLASS_UTILITY` نى بەلگىلەيدۇ، ۋە `thread_affinity_policy` ئارقىلىق كېشمە يېقىنلىق ئىپادىسىنى يازىدۇ؛ `pin_verify` يېقىنلىق سىياسىتىنى ئوقۇپ قايتۇرىدۇ، يادرو سوراقلارنى قوللامىسا بۇ قاتاردىكى مۇلازىمەت سۈپىتى كۆرسىتىشىدىن ئىشلىتىدۇ.
- `MacClock` `Clock` نى ئىجرا قىلىدۇ، `now_ns` ۋە `mono_now_ns` ھەر ئىككىسى `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` نى ئوقۇيدۇ. بۇ سائەت commpage تىن تەمىنلەنىدۇ، سىلىقلاش سىستېما قاتلاشىغا كىرمىدۇ، ۋە جەريان ھاياتى بويىچە مونوتون ساقلىنىدۇ.
- `platform` مودۇلى پەقەت macOS قۇرۇلمىسىدا مەۋجۇت، `IS_NATIVE` ھەمىشە ھەق.

### ئومۇمىي سوكېت ۋە بۇففېر

`net` ئالاھىلىكى ئېچىلىشى كېرەك.

- `UnboundSock` ھالىدە بىر ھالقىغا تەۋە ئەمەس تەسۋىرلىگۈچىنى قاپلايدۇ، `AsRawFd` ۋە `AsFd` نى ئىجرا قىلىدۇ، `domain`، `sock_type` بىلەن پروتوكول ئائىلىسى ۋە تىپىنى كۆرگىلى بولىدۇ، ۋە چوڭلار ئارىسىدا قىممەت بويىچە يۆتكىلىدۇ.
- `MacSock` ھالق تەرىپىدىن قوبۇل قىلىنغان سوكېت، `raw_fd`، `domain`، `sock_type` ۋە `AsRawFd` نى تەمىنلەيدۇ. بۇ تىپ خەتچى ئارىلىقىغا يۆتكىلمەيدۇ، قۇرۇلما بوشىتىلغاندا تەييارلىق ئورنى قايتۇرۇلىدۇ.
- `MacBufPool` `buf_cap`، `buf_len`، `live_block_cnt`، `total_arena_cnt` ۋە `mapped_byte_cnt` نى تەمىنلەيدۇ؛ `MacManagedBuf` `len`، `cap`، `is_empty`، `class`، `as_slice` نى تەمىنلەيدۇ، شۇنداقلا `Deref<[u8]>`، `AsRef<[u8]>`، `IoBuf`، `IoBufMut` ۋە `SetLen` نى ئىجرا قىلىدۇ.
- `MacDriver` `NetDriver` نى ھەققىيەتلەيدۇ، `sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new`، `sock_close` ۋە بۆلۈنمىگەن `sock_drop` نى تەمىنلەيدۇ. يېڭى تەسۋىرچە تومۇرلار بىخاتەر ھالەت، `FD_CLOEXEC` ۋە `SO_NOSIGPIPE` غا بىرلەشتۈرۈلگەن ھالەتتە قۇيۇلۇنىدۇ، `SockCfg` ئاساسىدا ئادرېس قايتا ئىشلىتىش، `TCP_NODELAY`، يوللاش-ئالدىن ئېلىش بۇفەرى ۋە `IPV6_V6ONLY` قوللىنىلىدۇ.
- ئادرېس كودلاش `sin_len` ياكى `sin6_len` غا يېزىلىدۇ؛ دېكودلاشتا ئالدى بىلەن ئۇزۇنلۇق ئادرېس ئائىلىسى ۋە ماس ۋارىيانتنى قاپلايدۇ-قاپلىمايدۇ دەلىللەيدۇ، ئاندىن ئارگۇمېنتلارنى ئوقۇيدۇ.

### TCP يەتكۈزۈش ۋە ھۆججەت يوللاش

- `tcp` ئالاھىلىكى ئېچىلغاندىن كېيىن، `MacDriver` `TcpDriver` نى ئىجرا قىلىدۇ: `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` ۋە `tcp_shutdown`.
- `tcp_connect_with` ئالدى بىلەن `connectx` نى چاقىرىدۇ ۋە بىرىنچى پاكەتنى SYN بىلەن يولغايدۇ؛ يادرو بۇ چاقىرىشنى رەت قىلغان ئادەتتە ئادەتتىكى `connect` ۋە يوللاشقا قايتىدۇ. ئاسىڭخرون ئۇلىنىش تاماملىنغاندا `SO_ERROR` بىلەن مۇۋەپپەقىيەت ۋە رەتلىنىش پەرقى قىلىنىدۇ.
- ۋېكتورلىق يولۇش-قىلىش `readv` ۋە `writev` نى ئىشلىتىدۇ؛ 16 دىن ئاز `iovec` ستېكتا، ئېشىپ كەتكەندە ھەمبەدەن ۋە `IOV_MAX` چەكلەشكە يۆتكىلىدۇ. `tcp_send_zc` Darwin دا نۆل كوپىلاش يولى يوق، `tcp_send` بىلەن ئوخشاش.
- `tcp_recv_managed` تەييارلىق ئىشارىسى بىلەن يوللانغان بېيت كۆرسىتىشىنى ئوقۇيدۇ، كېرەك بولغاندا `FIONREAD` ۋە بىر قېتىملىق `MSG_PEEK` بىلەن تەكرار دەلىللەيدۇ، ئاندىن كۆرسىتىش بويىچە ئەڭ كىچىك ھەجىمدىكى مەيدان بلىكىنى قاراچاق بېرىدۇ؛ كۆرسىتىش پۈتۈنمىگەندە مەيدان بلىكى قايتۇرۇلىدۇ ۋە قايتا يۇتۇقلىنىدۇ.
- `fs` بىلەن `tcp` بىرلىكتە ئېچىلغاندا، `MacDriver::send_file_fd` ۋە `SendFileDriver::send_file_raw` `sendfile` ئارقىلىق ھۆججەت دائىرىسىنى يۆتكەيدۇ. يادرو `EAGAIN` ياكى سىگنال بۇزۇلغاندامۇ ئالدىنى بېرىلگەن بېيت سانىنى يازىدۇ، ھالق بۇنى ئاساس قىلىپ ئۆزگىرىشنى ئىلگىرىلىيدۇ؛ نۆل ئۇزۇنلۇق تەلەپ چاقىرىشتىن بۇرۇن بىۋاسىتە قايتىدۇ.

### UDP پارتىلاش ۋە ECN

`udp` ئالاھىلىكى ئېچىلىشى كېرەك.

- `MacDriver` `UdpDriver` نى ئىجرا قىلىدۇ، سىڭخرون تەڭشەكلىرى (`udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`)، ئاسىڭخرون يەككە پاكەت ۋە پارتىلىق يولۇش-قىلىش (`udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch`، `udp_send_gso`) ۋە ھەم كاتىپلىق تېز يول (`try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch`، `try_send_gso`) كىرگۈزۈلگەن.
- بىر پارتا 64 دېگراممادىن ئېشىپ بولمايدۇ. `recvmsg_x` ۋە `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)` ئارقىلىق بىرىنچى ئىشلىتىشتە ھەل قىلىنىدۇ ۋە جەريان سەۋىيەسىدە كېشلىنىدۇ؛ سىمۋول يوق ياكى `ENOSYS`، `ENOTSUP`، `EOPNOTSUPP` قايتۇرغاندا ھەر پاكەت بويىچە `recvmsg` ۋە `sendmsg` قا قايتىدۇ. سىناق قۇرۇلمىدا `HIO_MAC_UDP_NO_MSG_X` بەلگىلەش قايتما يولنى ئۈرۈنلۈك قىلىدۇ.
- `MsghdrX` XNU نىڭ `struct msghdr_x` بويىچە ئېلان قىلىنغان، تىل قۇرۇلما قەدىمى ئاۋازى ئومۇمىي `msghdr` نىڭ ھەر ئارگۇمېنت ئورنىنى ۋە پۈتۈن ھەجىم، تەڭشىمىنى بۇ قۇرۇلمىغا مۇستەھكەم بېكىتىدۇ.
- قوبۇل تەرەپ `IP_RECVTOS` ياكى `IPV6_RECVTCLASS` ئارقىلىق ھەر پاكەت ئاقىم كلاسسىنى ئوقۇيدۇ، تۆۋەن ئىككى بىت ECN كود ئورنى دەپ ئېلىنىدۇ؛ `set_tos_ecn` `IP_TOS` ۋە `IPV6_TCLASS` غا ئايرىم ئايرىم يازىدۇ.
- ئۇلىنىپ بولغان سوكېتنىڭ پارتىلىق يوللاشتىن بۇرۇن `getpeername` بىلەن قارشى تەرەپنى ئوقۇپ ھەر پاكەت بويىچە سېلىشتۇرىدۇ، ماس كەلمىگەندە `EISCONN` خاتالىق قىلدۇرىدۇ، `sendmsg_x` نىڭ ئۇلىنىش تېز يولىدا نىشان ئادرېسنى ساقچى تەسىرسىز يوقىتىشىدىن ساقلايدۇ.
- `set_gro` تەلەپنى قوبۇل قىلىدۇ ئەمما بىرلەشتۈرمەيدۇ، `gso_max_seg` 1 قايتۇرىدۇ؛ `udp_send_gso` ھەر بۆلەكنى مۇستەقىل دېگراممە سۈپىتىدە پارتىلىق چاقىرىشقا بېرىدۇ.

### Unix دائىرىسى سوكېتلىرى

`uds` ئالاھىلىكى ئېچىلىشى كېرەك.

- `MacDriver` `UdsDriver` نى ئىجرا قىلىدۇ، `uds_bind`، `uds_listen`، `uds_accept_unbound`，`uds_connect`، `uds_recv`، `uds_send` ۋە `uds_shutdown` نى تەمىنلەيدۇ.
- يول بوش ئەمەس ھۆججەت سىستېمىسى يولى بولۇشى كېرەك: بىرىنچى بېيت NUL بولغان ئېستەبلىق نام رەت قىلىنىدۇ، ئىچىدە NUL بولغان ۋە يول بىلەن ئاخىرقى NUL `sun_path` ئۇزۇنلۇقىغا سىغمايدىغاندا خاتالىق قايتۇرۇلىدۇ؛ كودلاشتا `sun_len` يېزىلىدۇ، ئۇزۇنلۇق ئادرېس ئائىلىسى، يول ۋە ئاخىرقى NUL نى قاپلايدۇ.
- `uds_bind` `EADDRINUSE` ئۇچرىغاندا ئالدى بىلەن دېگراممە تەكلىك ئارقىلىق بۇ يولغا ئۇلىنىدۇ: پەقەت سوكېت ھۆججىتى ھالىدە ۋە `ECONNREFUSED` قايتۇرىدىغان كونا بىرەم ئۆچۈرۈلۈپ قايتا تېرىلىدۇ، جارىان ۋاقۇلغۇچى، ئادەتتىكى ھۆججەت، قاتار ۋە سىملبول ئالماشتۇرغۇچ ئورنىدا ساقلىنىدۇ.

### ھۆججەت ئاماللىرى ۋە دىسك مەيدانى

`fs` ئالاھىلىكى ئېچىلىشى كېرەك.

- `MacFile` `raw_fd`، `AsRawFd` ۋە `Debug` نى تەمىنلەيدۇ. تەسۋىرلىگۈچ `Rc<OwnedFd>` ساقلىنىدۇ، يولدا بولغان ئاماللار ئۆزىنىڭ كوپىسىنى ساقلايدۇ، future ئەرتىلگەندە ۋە ھۆججەت تاشلانغاندىن كېيىنمۇ ئاخىرقى ھازىرلىغۇچ تۇتۇش ئاخىرلاشتۇرىدۇ.
- `FsPool` `MacDriver::fs_pool` ئارقىلىق ئېھتىياجغا قاراپ قوزغاتىلىدۇ. `submit` `FsFuture` قايتۇرىدۇ، `submit_batch` كىرگۈزۈش تەرتىپى بويىچە تەرتىپلىك `Vec<FsFuture<R>>` قايتۇرىدۇ، چىقىشلىرى ھەممىسى `(FsOutcome, R)`؛ `live_slot_cnt`، `in_flight_cnt`، `skipped_cancel_cnt` ۋە `worker_qos` كۆزىتىش ئۈچۈن.
- `FsOp` `nop`، `callback`، شۇنداقلا چاقىرىغۇچنىڭ تەسۋىرلىگۈچ ۋە بۇففېرنىڭ ھاياتلىقىنى كاپالەتلەندۈرۈشنى تەلەپ قىلىدىغان بىخەتەر بولمىغان قۇرغۇچ `read_at`، `write_at`. Future ئەگىز تاشلانغاندا ھالقا ئورنى ئەرتىلگەنلىك بەلگىسى بويىچە قىسقىرايدۇ، تاشلانغان يۈك ئورنى يېنىدا توختايدۇ، ئاساسىي قاتار تامام ئىشارىتى بوشىتىلغاندا بوشىتىلىدۇ.
- ئاساسىي ۋە ئىش قاتارلىرى ئارىسىدا ئىككى 256 ئورنۇلۇق يەككە ھازىرلىغۇچ-يەككە سىغىدىق ھالقا، ئىككى ئىندېكس ھەر بىرى 128 بېيت كېشمە قاتارىنى ئىگىلەيدۇ؛ ئىش قاتارى يۇتۇقلىنىشتىن بۇرۇن ۋە ئاساسىي قاتار قول ۋۇغۇشىدىن بۇرۇن `SeqCst` بارسىزلىق قىلىنىدۇ، ARM64 تا ساقلاش ۋە يۈكلىش قايتا تەقسىمى سەۋەبىدىن قوزغىتىش يوقىلىشىدىن ساقلىنىدۇ. ئىش قاتار ئامال panic نى تۇتۇپ خاتالىق تامامىنى ئېلان قىلىدۇ، ھالقا ئورنى مەڭگۈ بوشىمايدۇ.
- `MacDriver` `FsDriver` نى ھەققىيەتلەيدۇ: `direct_supported`، `file_open`، `file_read_at`، `file_write_at`، `file_sync`، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، بۆلۈنمىگەن `file_drop`، شۇنداقلا `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`.
- Darwin دا `O_DIRECT` يوق، `direct_supported` ھەق قايتۇرىدۇ، ئېچىلغاندا `F_NOCACHE` بىلەن بۇ تەسۋىرلىگۈچنىڭ بىرلەشتۈرۈلگەن بۇففېر كېشمىسى تاقىلىدۇ، بۇ كۆرسىتىشنى رەت قىلىش ئېچىشنى يوقىتىدۇ؛ `no_cache` پەقەت ئىمكانى بويىچە كېشمىنى تاقايدۇ. ئادەتتىكى ئوقۇش-يېزىش ئايرىم ئايرىم `pread` ۋە `pwrite` بىلەن ئىش قاتارلىرىغا بېرىلىدۇ، بىر قېتىم ئۇزۇنلۇقى `i32::MAX` تىن ئېشىپ كەتمەيدۇ؛ `O_APPEND` بىلەن ئېچىلغان قوللاش `write` غا ئالماشتۇرۇلىدۇ، چۈنكى XNU `pwrite` تە ئېقىم مەنىسىنى يوقىتىدۇ.
- `file_sync` نىڭ `SyncMode::Data` ۋە `SyncMode::Barrier` `F_BARRIERFSYNC` بىلەن، `SyncMode::Full` `F_FULLFSYNC` بىلەن يۈزلىدۇ؛ دىسك ماس بۇيرۇقنى قوللىمىسا `fsync` قا قايتىدۇ. `fs_sync_dir` قاتارنى `O_DIRECTORY` بىلەن ئېچىپ `F_FULLFSYNC` ئىجرا قىلىدۇ.
- `file_alloc` `F_PREALLOCATE` ۋە `F_PEOFPOSMODE` بىلەن نىشان ئاخىرىغىچە ئورۇن بوشىتىدۇ، ئالدى بىلەن ئۈزلۈكسىزلىك تەلەپ قىلىدۇ، مەغلۇپ بولغاندا ئۈزلۈكسىزلىكنى بېسىپ قايتا سىنايدۇ؛ `file_advise` `F_RDAHEAD` بىلەن رەتلىك ئالدىن ئوقۇشنى ئېچىدۇ-تاقاش، `Advise::DontNeed` بىۋاسىتە قايتىدۇ.

### macOS بۇلمىغان كىرس قۇرۇلما

macOS بۇلمىغان نىشاندا ھەيدىگۈچ، تور ۋە ھۆججەت مودۇللىرى قۇرۇلما قىلىنمايدۇ، پەقەت `MacError` ۋە `From<MacError> for io::Error` ئېكسپورت قىلىنىدۇ، `platform` مودۇلىمۇ مەۋجۇت ئەمەس. يۇقىرى قاتلام ئىشلىتىش مۇھىتى شۇنىڭغا ئاساسەن Linux، Windows قاتارلىق مۇھىتلاردا كرىس پلاتفورما قۇرۇلما ۋە تەكشۈرۈشنى تاماملىيەلەيدۇ.
