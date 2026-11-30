[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio ৰাণ্টাইমৰ macOS ব্যাকএণ্ড, যি প্ৰত্যক্ষভাৱে `kqueue` ৰ `kevent64` ইণ্টাৰফেচৰ ওপৰত নিৰ্মিত, এক-কোৰে চলা-লুপলৈ টপ'ল'জী আৰু সেৱা-গুণত্ব প্ৰশাসন, ক্ৰছ-থ্ৰেড জাগোৱা, ছ'কেট প্ৰস্তুতি-কেচ, TCP, UDP, Unix ড'মেইন ছ'কেট আৰু প্ৰয়োজনমতে সঞ্চালিত ফাইল-প'ল প্ৰদান কৰে।

macOS-ত `eventfd` নাই, আৰু ছ'কেটৰ বাবে অসমন্বয় submission কৰিব নোৱাৰি। `hio_mac` এ `kqueue` বৰ্ণনাপত্ৰকে চলা-লুপ বহন কৰে; submission, গ্ৰহণ আৰু জাগোৱা সকলো একেটা পথত সংকীৰ্ণ হয়; সাধাৰণ ফাইল `kqueue`-ৰ জৰিয়তে চালিত কৰিব নোৱাৰি, সেয়ে প্ৰয়োজনমতে সঞ্চালিত ফাইল-প'ল থ্ৰেডলৈ দিয়া হয়।

## মুখ্য বৈশিষ্ট্য

- একক-ডেস্ক্ৰিপ্টৰ ইভেণ্ট চক্ৰ: চাবমিট, হেৰষ্ট আৰু ওকেই এটাই `kqueue` ভাগ কৰে; পৰিৱৰ্তনবোৰ 128 টাৰ ভাগত কৰ্নেললৈ দিয়া হয় আৰু `EV_ERROR` প্ৰতিদান পঢ়া হয়, ইভেণ্ট ব্যাচৰ সৰ্বোচ্চ সীমাও 128।
- এজ-ট্ৰিগাৰ প্ৰস্তুতি: প্ৰথমবাৰৰ পৰিয়োগৰ সময়ত `EVFILT_READ` আৰু `EVFILT_WRITE` (`EV_CLEAR`) সংৰক্ষিত ৰখা হয়, পৰৱৰ্তী `submit_wait` চক্ৰত গোট submission-ৰ সৈতে নিবন্ধন কৰা হয়; স্থিৰ-অৱস্থাত প্ৰেৰণ-গ্ৰহণত সলনি কৰা submission নকৰা হয়; প্ৰতিটো ছ'কেট `Rc<SockReady>` এক-কোৰে কেচৰ সৈতে প্ৰত্যক্ষভাৱে সংযোগিত, গৰম পথত lock-বিহীন।
- ক্ৰস-থ্ৰেড ওকেই: `MacWake` shared ওকে-ফ্লগ আৰু ৰজিষ্টাৰ কৰা `EVFILT_USER` ধৰি ৰাখে; লক্ষ্য চক্ৰ চলি থকাৰ সময়ত ফ্লগটোকে পৰিৱৰ্তন কৰা হয়, লক্ষ্য থ্ৰেড স্লিপত বা স্লিপ হোৱাৰ আগত হ'লেহে `NOTE_TRIGGER` ৰে কৰ্নেললৈ প্ৰৱেশ কৰা হয়।
- চাৰ্ভিজ ক'ৱালিটি প্লেচমেণ্ট: `MacTopo`-য়ে `hw.perflevel*` ৰ পৰা পেৰফৰ্মাংস কেৰ্েল আৰু এফিচিয়েন্চী কেৰ্েল নিৰ্ণয় কৰে, প্লেচমেণ্টৰ সময়ত `pthread` চাৰ্ভিজ ক'ৱালিটি শ্ৰেণী স্থাপন কৰে, আৰু Mach কেচ এফিনেটিটি প্ৰম্পট যোগ কৰে।
- বিকল্প ডিছ্ক প'ল: `FsPool` প্ৰথম ফাইল ক্ৰিয়াৰ সময়ত আৰম্ভ হয়, কাৰ্য-থ্ৰেডবোৰে `QOS_CLASS_USER_INITIATED` পৰমৱৈ পৰফৰ্মেন্স কোৰত নিবাস ৰাখে, সিংক্ৰ'নেচ'চ বৰ্ধনৰ বাবে ক্ৰছ-ক্লাষ্টাৰ জাগোৱা বিলম্ব এৰাই চোৱা হয়; কোৰ আৰু কাৰ্য-থ্ৰেডে দুটা 128-বাইট সজোঁৰা এক-প্ৰেৰক এক-উপভোক্তা ৰিংৰ জৰিয়তে তথ্য বিনিময় কৰে, ৰিং-ছ'ট এক কেচ-লাইনত সীমাবদ্ধ (`FsOp` ≤ 48 বাইট, `SubJob` আৰু `DoneJob` ≤ 64 বাইট), নিশ্চল `OpenPath` আৰু `IovSet` বক্স প'ললৈ পুনৰ্গতন কৰা হয়।
- সিংক্ৰ'নেচ'চ বিশ্লেষ্টন: `MacFile` আৰু `MacSock` ৰ `Drop`-এ প্ৰত্যক্ষভাৱে নিৰ্ধাৰিত `file_drop` / `sock_drop`-ৰ জৰিয়তে কল-কৰা থ্ৰেডত বৰ্ণনাপত্ৰক আৰু প্ৰস্তুতি নিবন্ধন মুক্ত কৰে, task নিয়োগ নকৰে, আৰু চলা-লুপত নাস্তিতা নহয়।
- সমভাৱী ফীচাৰ ছ্লাইচ: `net`、`tcp`、`udp`、`uds`、`fs` প্ৰতিটোৰে পৃথকেই গেট কৰা হয়, প্ৰয়োজন অনুসৰি সংশ্লিষ্ট প্ৰাইমেৰি অন্তৰ্গত কৰা হয়।

## ফীচাৰ গেটিং

| ফীচৰৰ নাম | লগত চালু হোৱা | নতুন সক্ষমতা |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| মূলীত্বৰ ৰিক্‌ট ফীচ | নাই | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError` |
| `net` | নাই | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、ছ'কেট প্ৰস্তুত তালিকা |
| `tcp` | `net` | `TcpDriver` বাস্তবায়ন, `connectx` ৰে সংযোগ স্থাপন, ভেক্টৰ প্ৰেৰণ-গ্ৰহণ, `kevent64_s::data` ৰ সূচনাত অধিভুক্ত পেকেট গ্ৰহণ |
| `udp` | `net` | `UdpDriver` বাস্তবায়ন, ৬৪ পেকেটৰ ঝিনাকী প্ৰেৰণ-গ্ৰহণ, ECN প্ৰেৰণ-গ্ৰহণ, সংযোগকৃত ছ'কেটৰ গন্তব্য প্ৰমাণন |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` ৰে বহু হেণ্ডলৰ অ'ষ্ট'মিক পৰিবহণ) |
| `fs` | নাই | `MacFile`, `FsOp`, `FsPool`, সম্পূৰ্ণ অসিংক্ৰোনাৰস ফাইল আৰু `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | নাই | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/পাইপ) আৰু `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | নাই | `ShmDriver` আৰু `MacShm` (`shm_open` + `mmap`) |
| `proc` | নাই | `ProcSpawnDriver` (`posix_spawnp` হোৱাইটলিষ্ট উত্তৰাধিকাৰ, `Suspend`/`Resume`/`Kill`) |
| `tty` | নাই | `TtyDriver` আৰু `MacRawGuard` |
| `signal` | নাই | `SignalDriver` আৰু `MacSignal` (`EVFILT_SIGNAL`) |

একেলগে `fs` আৰু `tcp` সক্ৰিয় কৰিলে, `MacDriver`-এ প্ৰেৰ্ণত `SendFileDriver` অস্তিত্ব কৰে, Darwin `sendfile` ৰে ফাইল পৰিসৰ স'কেটলৈ পঠিয়ায়।

## ফাইল ব্যৱস্থা

- `src/lib.rs`: ম'ডিউল সংগঠন, ফীচাৰ গেটিং আৰু ক্ৰেট ৰুটৰ পাবলিক এক্সপ'ৰ্ট।
- `src/error.rs`: `MacError` আৰু `io::Error`-লৈ ৰূপান্তৰ।
- `src/topo.rs`: `MacTopo` টপ'ল'জি বিশ্লেষণ আৰু চাৰ্ভিজ ক'ৱালিটি প্লেচমেণ্ট, `MacClock`, `mono_now_ns`।
- `src/wake.rs`: shared ওকে-ফ্লগ আৰু `EVFILT_USER` ওকেই অস্তিত্ব `MacWake`।
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` আৰু `kevent64` ইভেণ্ট চক্ৰ।
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, স'কেট ঠিকনা এনক'ডিং আৰু ৰেডি অপেক্ষা।
- `src/tcp.rs`: `TcpDriver`, `connectx` সংযোগ, ভেক্টৰ প্ৰাপ্তি-প্ৰেৰণ, মেনেজড ৰেছিভিং আৰু `sendfile`।
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` ব্যাচ চলাচল আৰু পেকেট-পৰ-পেকেট ফলবেক।
- `src/uds.rs`: `UdsDriver`, Unix ডমেইন ঠিকনা এনক'ডিং আৰু পুৰনো পাথ ৰিকোৱাৰি।
- `src/fs_pool.rs`: `FsPool`, এক-প্ৰ'ডুছাৰ এক-কনচিউমাৰ ৰিং, `FsOp`, `FsFuture`, `FsOutcome`।
- `src/fs.rs`: `MacFile`, `FsDriver` আৰু `SendFileDriver`।
- `examples/wake_cancel.rs`: ক্ৰস-থ্ৰেড ওকেই, সহায়কাৰী ড্ৰেইন, স্টেজড চাবমিট আৰু আইডল ৰিক্লেইমেছন প্ৰেজাৰেচন।

## প্ৰয়োগ আৰু ইণ্টাৰফেছ

তলৰ সম্পূৰ্ণ চলনোযোৱা উদাহৰণটো `examples/wake_cancel.rs`-ৰ সৈতে সংশ্লিষ্ট:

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

### ভিত্তীয় ড্ৰাইভাৰ আৰু ক্ৰস-থ্ৰেড ওকেই

- `MacPlatform`-এ `Platform` অস্তিত্ব কৰে, `probe_topo`-য়ে `MacTopo` ঘূৰাই আনে, `new_driver`-এ বৰ্তমান থ্ৰেডৰ সৈতে সংযুক্ত `Rc<MacDriver>` আৰু ক্ৰস-থ্ৰেড হস্তাৰ্হণযোগ্য `MacWake` সৃষ্টি কৰে। `MacDriver::new` সমতুল্যভাৱে উপলব্ধ।
- `MacDriver`-এ `IoDriver` অস্তিত্ব কৰে, `flush_submit`, `submit_wait`, `reclaim_idle` আৰু `local_wake` প্ৰদান কৰে। `submit_wait(None)` সমাপ্তি, ওকেই বা চিগনাৰলৈ অপেক্ষা কৰে, `Some(d)` অপেক্ষাৰ সময় সীমাবদ্ধ কৰে; `i32::MAX` ছেকেণ্ডতকৈ বেছি টাইম-আউট ট্ৰিঞ্চড কৰা হয়।
- `MacDriver`-ত `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` আৰু `register_aux_drain`ও আছে। `net` সক্ৰিয় কৰিলে `ready_live_cnt`, `ready_seg_cnt` প্ৰদান কৰে; `fs` সক্ৰিয় কৰিলে `fs_pool_started` আৰু `fs_pool` প্ৰদান কৰে।
- `AuxDrain::drain` বৰ্তমান ৰাউণ্ডত প্ৰ'ছেছ কৰা এণ্ট্ৰিৰ সংখ্যা ঘূৰাই আনে। `submit_wait`-এ স্লিপৰ আগত আৰু ঘূৰি অহাৰ পিছত ক্ৰমে এবাৰকৈ ৰজিষ্টাৰ কৰা স'ৰ্সবোৰ ড্ৰেইন কৰে, সেয়ে কেৰ্েল থ্ৰেডে পুষ কৰা এণ্ট্ৰিবোৰে টাইমাৰৰ বাবে অপেক্ষা নকৰে, আন থ্ৰেডে পুষ কৰা এণ্ট্ৰিবোৰ ওকেইৰ সৈতে একেলগে পায়।
- `MacWake`-এ `RemoteWake` অস্তিত্ব কৰে, `wake` যিকোনো থ্ৰেডত কল কৰিব পাৰি। হেণ্ডেল বন্ধ কৰি দিলে কলটো ন'অপ কৰি যায়; লক্ষ্য চক্ৰ চলি থাকিলে shared ফ্লগটোকে ছেট কৰা হয়, লক্ষ্য আইডল অৱস্থাত হ'লেহে `EVFILT_USER` ট্ৰিগাৰ কৰা হয়।

### টপ'ল'জি প্ৰ'বেছ আৰু ক্ল'ক

- `MacTopo`-এ `Topology` অস্তিত্ব কৰে, `hw.nperflevels` আৰু `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` পঢ়ে, লেভেল চাৰক পেৰফৰ্মাংস কেৰ্েল আৰু বাকীসমূহক এফিচিয়েন্চী কেৰ্েল বুলি চিহ্নিত কৰে; উক্ত ট্ৰী নথাকিলে `hw.logicalcpu`, `hw.ncpu` আৰু `hw.physicalcpu`-লৈ ফলবেক কৰা হয়।
- `pin_current`-এ কেৰ্েলৰ প্ৰকাৰ অনুসৰি `QOS_CLASS_USER_INTERACTIVE` বা `QOS_CLASS_UTILITY` ছেট কৰে, আৰু `thread_affinity_policy` ৰে কেচ এফিনেটিটি টেগ লিখে; `pin_verify`-এ এফিনেটিটি পলিচি পুনৰ পঢ়ে, কৰ্নেলে কুৱাৰী সমৰ্থন নকৰিলে বৰ্তমান থ্ৰেডৰ চাৰ্ভিজ ক'ৱালিটি প্ৰম্পট ব্যৱহাৰ কৰা হয়।
- `MacClock`-এ `Clock` অস্তিত্ব কৰে, `now_ns` আৰু `mono_now_ns` দুটাই `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` পঢ়ে। উক্ত ক্ল'ক commpage-ৰ পৰা প্ৰদান কৰা হয়, ছেম্পলিংয়ে চিষ্টেম কলত প্ৰৱেশ নকৰে, আৰু প্ৰ'চেষৰৰ জীৱনকালৰ ধাৰাসৰলভাৱে সৰল ক্ৰম ৰক্ষা কৰে।
- `platform` ম'ডিউল কেৱল macOS বিল্ডতহে থাকে, `IS_NATIVE` সদায় সত্য।

### সাধাৰণ স'কেট আৰু বাফাৰ

`net` ফীচাৰ সক্ৰিয় কৰিব লাগিব।

- `UnboundSock`-এ কোনো চক্ৰত অৱহিত নহোৱা ডেস্ক্ৰিপ্টৰ ৰেপ কৰে, `AsRawFd` আৰু `AsFd` অস্তিত্ব কৰে, `domain`, `sock_type` ৰে প্ৰ'ট'ক'ল পৰিবাৰ আৰু প্ৰকাৰ চাব পাৰি, আৰু কেৰ্েলৰ মাজত ভেলিউ-বাই-ভেলিউ পলনি কৰিব পাৰি।
- `MacSock` হ'ল চক্ৰে গ্ৰহণ কৰা স'কেট, `raw_fd`, `domain`, `sock_type` আৰু `AsRawFd` প্ৰদান কৰে। উক্ত প্ৰকাৰ ক্ৰস-থ্ৰেড নহয়, ডিষ্ট্ৰাক্টৰৰ সময়ত ৰেডি ছ্ল'ট ঘূৰাই দিয়ে।
- `MacBufPool`-এ `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` আৰু `mapped_byte_cnt` প্ৰদান কৰে; `MacManagedBuf`-এ `len`, `cap`, `is_empty`, `class`, `as_slice` প্ৰদান কৰে, আৰু `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` আৰু `SetLen` অস্তিত্ব কৰে।
- `MacDriver`-এ `NetDriver` বাস্তৱায়ন কৰে, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` আৰু নিৰ্ধাৰিত `sock_drop` প্ৰদান কৰে। নতুন বৰ্ণনাপত্ৰবোৰ একধৰ্মেৰে non-blocking, `FD_CLOEXEC` আৰু `SO_NOSIGPIPE` হিচাপে নিৰ্ধাৰিত কৰা হয়, আৰু `SockCfg` অনুসৰি ঠিকনা পুনৰ্ব্যৱহাৰ, `TCP_NODELAY`, প্ৰেৰণ-গ্ৰহণ বুফাৰ আৰু `IPV6_V6ONLY` প্ৰয়োগ কৰা হয়।
- ঠিকনা এনক'ডিঙত `sin_len` বা `sin6_len` লিখা হয়; ডিক'ড কৰোঁতে প্ৰথমে দৈৰ্ঘ্যৰ যথেষ্টতা চোৱা হয় (ঠিকনা পৰিবাৰ আৰু সংশ্লিষ্ট ভেৰিয়েণ্টৰ কভাৰেজ), তাৰ পিছত ফীল্ডবোৰ পঢ়া হয়।

### TCP ট্ৰেন্সফাৰ আৰু ফাইল প্ৰেৰণ

- `tcp` ফীচাৰ সক্ৰিয় কৰিলে, `MacDriver`-এ `TcpDriver` অস্তিত্ব কৰে: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` আৰু `tcp_shutdown`।
- `tcp_connect_with`-এ প্ৰথমে `connectx` কল কৰি প্ৰথম পেকেট SYN-ৰ সৈতে পঠিয়াই দিব বিচাৰে; কৰ্নেলে উক্ত কল অস্বীকাৰ কৰিলে সাধাৰণ `connect` + ছেণ্ডলৈ ফলবেক কৰা হয়। এছিনক্ৰনাচ সংযোগ সমাপ্ত হোৱাত `SO_ERROR` ৰে সফলতা আৰু অস্বীকাৰ পৃথক কৰা হয়।
- ভেক্টৰ প্ৰাপ্তি-প্ৰেৰণত `readv` আৰু `writev` ব্যৱহাৰ কৰে; 16 বা তাতকৈ কম `iovec` স্টেকত ৰাখা হয়, ইতকৈ বেছি হ'লে হীপলৈ পলনি কৰা হয় আৰু `IOV_MAX` ৰ সীমাত থাকে। `tcp_send_zc`-ত Darwin-ত জেৰ'-ক'পী পথ নাই, `tcp_send`-ৰ সৈতে সমান।
- `tcp_recv_managed`-এ ৰেডি ইভেণ্ট-ত থকা বাইট-প্ৰম্পট পঢ়ে, প্ৰয়োজনে `FIONREAD` আৰু এটা `MSG_PEEK` ৰে পুনৰীক্ষা কৰে, তাৰ পিছত প্ৰম্পটৰ ভিত্তিত নূন্যতম সাইজৰ প'ল ব্লক খজুৱাই লয়; প্ৰম্পট মিছা হ'লে প'ল ব্লক ঘূৰাই দিয়ে আৰু পুনৰ স্লিপলৈ যায়।
- একেলগে `fs` আৰু `tcp` সক্ৰিয় কৰিলে, `MacDriver::send_file_fd` আৰু `SendFileDriver::send_file_raw`-এ `sendfile` ৰে ফাইল পৰিসৰ স'কেটলৈ পাঠায়। কৰ্নেলে `EAGAIN` বা চিগনাৰ ইণ্টাৰাপ্তিৰ সময়তও আগবঢ়া বাইটৰ সংখ্যা লিখে, চক্ৰে তেতিয়া অফছেট আগবঢ়ায়; জেৰ' দৈৰ্ঘ্যৰ অনুরোধ কলৰ আগতেই পোনপটীয়াকৈ ঘূৰি আহে।

### UDP ব্যাচ চলাচল আৰু ECN

`udp` ফীচাৰ সক্ৰিয় কৰিব লাগিব।

- `MacDriver`-এ `UdpDriver` অস্তিত্ব কৰে, সিংকৰনেচ চিন্যাগেছন (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), এছিনক্ৰনাচ চিংগেল-পেকেট আৰু ব্যাচ প্ৰাপ্তি-প্ৰেৰণ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) আৰু নন-ব্লকিং ফাস্ট-পথ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) অন্তৰ্ভুক্ত।
- এক ব্যাচৰ সৰ্বোচ্চ সীমা 64 ডেটাগ্ৰাম। `recvmsg_x` আৰু `sendmsg_x`-ক `dlsym(RTLD_DEFAULT, ...)` ৰে প্ৰথম ব্যৱহাৰৰ সময়ত ৰিজলভ কৰি প্ৰ'চেষ-লেভেলত কেচ কৰা হয়; ছিম্ব'ল অনুপস্থিত বা `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` ঘূৰাই দিলে পেকেট-পৰ-পেকেট `recvmsg` আৰু `sendmsg`-লৈ ফলবেক কৰা হয়। ডিবাগিং বিল্ডত `HIO_MAC_UDP_NO_MSG_X` ছেট কৰিলে ফলবেক পথক পোনপটীয়াকৈ ব্যৱহাৰ কৰিব পাৰি।
- `MsghdrX`-ক XNU-ৰ `struct msghdr_x` অনুসৰি প্ৰকাশ কৰা হয়, কম্পাইল-টাইম এছাৰচনে পাবলিক `msghdr`-ৰ প্ৰতিটো ফীল্ড অফছেট আৰু সামগ্ৰিক সাইজ, এলাইনমেণ্ট উক্ত স্ট্রাক্টৰত ক'লি কৰি ৰাখে।
- ৰেছিভাৰে `IP_RECVTOS` বা `IPV6_RECVTCLASS` ৰে পেকেট-পৰ-পেকেট ট্ৰেফিক ক্লাছ পঢ়ে, তাৰ নিম্ন দুটা বিট ECN ক'ডপ'ইন হিচাপে লোৱা হয়; `set_tos_ecn`-এ পৃথকভাৱে `IP_TOS` আৰু `IPV6_TCLASS`-ত লিখে।
- সংযোগসজ্জিত স'কেটৰ ব্যাচ ছেণ্ডৰ আগত `getpeername` ৰে পেয়াৰ পঢ়ি পেকেট-পৰ-পেকেট তুলনা কৰা হয়, মিল নপালে `EISCONN` ৰিপ'ৰ্ট কৰা হয়, যাতে `sendmsg_x`-এ সংযোগ ফাস্ট-পথত ডেস্টিনেচন ঠিকনা নীরৱভাৱে উপেক্ষা নকৰে।
- `set_gro`-এ অনুরোধ গ্ৰহণ কৰে কিন্তু মেৰ্জিং নচলে, `gso_max_seg` 1 ঘূৰাই দিয়ে; `udp_send_gso`-এ প্ৰতিটো ছেগমেন্টক স্বতন্ত্ৰ ডেটাগ্ৰাম হিচাপে গ্ৰহণ কৰি ব্যাচ কলৰ সন্মুখত স্থাপন কৰে।

### Unix ডমেইন স'কেট

`uds` ফীচাৰ সক্ৰিয় কৰিব লাগিব।

- `MacDriver`-এ `UdsDriver` অস্তিত্ব কৰে, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` আৰু `uds_shutdown` প্ৰদান কৰে।
- পাথটো খালী নথাকৈ ফাইল-চিষ্টেম পাথ হ'ব লাগিব: প্ৰথম বাইট NUL থকা এবেষ্ট্ৰেক্ট নাম বাতিল কৰা হয়, মাজৰ NUL আৰু পাথ + শেষ NUL `sun_path`-ত নাখাই পৰা দৈৰ্ঘ্য একেদৰে ত্ৰুটি; এনক'ডিঙত `sun_len` লিখা হয়, দৈৰ্ঘ্যে ঠিকনা পৰিবাৰ, পাথ আৰু শেষ NUL কভাৰ কৰে।
- `uds_bind`-ত `EADDRINUSE` পালে প্ৰথমে ডেটাগ্ৰাম প্ৰ'ব ৰে উক্ত পাথলৈ সংযোগ কৰা হয়: কেৱল স'কেট ফাইলহে যাক আৰু `ECONNREFUSED` ঘূৰাই দিছে আৰু পুৰনো এণ্ট্ৰি হিচাপে চিনাক্ত কৰা হয়, সেইটো মোচন কৰি পুনৰ চেষ্টা কৰা হয়; সক্ৰিয় লিছেনাৰ, সাধাৰণ ফাইল, ডিৰেক্টৰী আৰু চিম্বলিক লিংকৰ প্ৰতি অবিচল থাকে।

### ফাইল অপাৰেশ্যন আৰু ডিচ্ক প'ল

`fs` ফীচাৰ সক্ৰিয় কৰিব লাগিব।

- `MacFile`-এ `raw_fd`, `AsRawFd` আৰু `Debug` প্ৰদান কৰে। ডেস্ক্ৰিপ্টৰ `Rc<OwnedFd>`-ত ৰখা হয়, চলি থকা অপাৰেশ্যনে নিজৰ ক্ল'ণ ধৰি ৰাখে, ফিউচাৰ বাতিল কৰি হেণ্ডেল পেলোৱাৰ পিছতো শেষৰ হোলাডাৰে বন্ধ কৰে।
- `FsPool` `MacDriver::fs_pool` ৰে প্ৰয়োজন অনুসৰি প্ৰাৰম্ভ হয়। `submit`-এ `FsFuture` ঘূৰাই দিয়ে, `submit_batch`-এ ইনপুটৰ ক্ৰম অনুসৰি সাজু `Vec<FsFuture<R>>` ঘূৰাই দিয়ে, যাৰ আউটপুটবোৰ `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` আৰু `worker_qos` পৰ্যবেক্ষণৰ বাবে।
- `FsOp`-এ `nop`, `callback`, আৰু ডেস্ক্ৰিপ্টৰ আৰু বাফাৰৰ জীয়াই থকাৰ নিশ্চয়তা কল কৰি থকাৰ অসমতলক প্ৰতিষ্ঠাৰক `read_at`, `write_at` প্ৰদান কৰে। ফিউচাৰ আগতীয়াকৈ পেলোৱা হ'লে ৰিং ছ্ল'টৰ বাতিল ফ্লগত শৰ্ট-চিৰ্কট কৰা হয়, ত্যাগ কৰা পেলড ছ্ল'টৰ সন্মুখত ৰখা হয়, কেৰ্েল থ্ৰেডে ড্ৰেইন অপাৰেশ্যন সম্পূৰ্ণ কৰাৰ সময়ত মুকলি কৰে।
- কেৰ্েল আৰু ৱৰ্কাৰ থ্ৰেডৰ মাজত দুটা 256-ছ্ল'ট এক-প্ৰ'ডুছাৰ এক-কনচিউমাৰ ৰিং আছে, দুটা ইণ্ডেক্স প্ৰতিটো 128-বাইট কেচলাইনত থাকে; ৱৰ্কাৰ থ্ৰেড স্লিপৰ আগত আৰু কেৰ্েল থ্ৰেড দৰৱাণ কৰাৰ আগত দুয়োটা `SeqCst` ফেন্স চলে, ARM64-ত ষ্ট'ৰ আৰু ল'ডৰ ৰিঅ'ৰ্ডাৰিংৰে ওকেই হেৰোৱাৰ পৰা বাৰন কৰে। ৱৰ্কাৰ থ্ৰেডে অপাৰেশ্যন পানিক ক'৬াৰি ত্ৰুটি-সম্পূৰ্ণ ঘূৰাই দিয়ে, যাতে ৰিং ছ্ল'ট শাশ্বতমুখীভাৱে হেৰোৱা নহয়।
- `MacDriver`-এ `FsDriver` বাস্তৱায়ন কৰে: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, নিৰ্ধাৰিত `file_drop`, আৰু `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- Darwin-ত `O_DIRECT` নাই, `direct_supported` সত্য ঘূৰাই দিয়ে, খোলোঁতে `F_NOCACHE` ৰে উক্ত ডেস্ক্ৰিপ্টৰৰ ইউনিফাৰ্মড বাফাৰিং কেচ বন্ধ কৰা হয়, উক্ত প্ৰম্পট অস্বীকাৰ কৰিলে খোলা ব্যৰ্থ হ'ব; `no_cache` কেৱল চেষ্টা-কৰি বাফাৰিং বন্ধ কৰে। সাধাৰণ পঢ়া-লিখা পৃথকভাৱে `pread` আৰু `pwrite` ৰে ৱৰ্কাৰ থ্ৰেডলৈ দিয়া হয়, এবাৰৰ দৈৰ্ঘ্য `i32::MAX`-তকৈ বেছি নহয়; `O_APPEND` থকা হেণ্ডেলৰ বাবে `write` ব্যৱহাৰ কৰা হয়, কাৰণ XNU-য়ে `pwrite`-ত এপেণ্ড সেমেক্সিক পেলুৱাই দিয়ে।
- `file_sync`-ৰ `SyncMode::Data` আৰু `SyncMode::Barrier` `F_BARRIERFSYNC` ৰে যায়, `SyncMode::Full` `F_FULLFSYNC` ৰে যায়; ভ'লিউমে সংশ্লিষ্ট কমাণ্ড সমৰ্থন নকৰিলে `fsync`-লৈ ফলবেক কৰা হয়। `fs_sync_dir`-এ `O_DIRECTORY` ৰে ডিৰেক্টৰী খুলি `F_FULLFSYNC` চলে।
- `file_alloc`-এ `F_PREALLOCATE` আৰু `F_PEOFPOSMODE` ৰে লক্ষ্য শেষলৈ সংৰক্ষণ কৰে, প্ৰথমে ক্ৰমিকতা চাওঁ, ব্যৰ্থ হ'লে ক্ৰমিকতা আঁতৰাই পুনৰ চেষ্টা কৰে; `file_advise`-এ `F_RDAHEAD` ৰে ছিউচিয়েন্শিয়েল প্ৰী-ৰিড অন-অফ কৰে, `Advise::DontNeed` পোনপটীয়াকৈ ঘূৰি আহে।

### নন-macOS ক্ৰছ-বিল্ড

নন-macOS টাইগৰত ড্ৰাইভাৰ, নেটৱৰ্ক আৰু ফাইল ম'ডিউল কম্পাইল নহয়, কেৱল `MacError` আৰু `From<MacError> for io::Error` এক্সপ'ৰ্ট কৰা হয়, `platform` ম'ডিউলো নথাকে। তলৰ ৱৰ্কচেইনে সেয়ে Linux, Windows আদি পৰিৱেশত ক্ৰস-প্ল্যাটফৰ্ম কম্পাইল আৰু পৰীক্ষা সম্পূৰ্ণ কৰিব পাৰে।
