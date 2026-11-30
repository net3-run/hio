[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio রানটাইমের macOS ব্যাকএন্ডটি সরাসরি `kqueue`-এর `kevent64` ইন্টারফেসের ভিত্তিতে প্রয়োগ করা হয়েছে এবং একক-কোর এক্সিকিউশন লুপকে টপোলজি ও পরিষেবার মান ব্যবস্থাপনা, ক্রস-থ্রেড ওয়েকআপ, সকেট রেডিনেস ক্যাশিং, TCP, UDP, Unix ডোমেইন সকেট এবং চাহিদা অনুযায়ী চালু হওয়া ফাইল পুল সরবরাহ করে।

macOS-এ `eventfd` নেই, সকেটে অ্যাসিঙ্ক্রোনাস অপারেশন সাবমিট করাও যায় না। `hio_mac` একটি `kqueue` ডেসক্রিপ্টরের মাধ্যমে লুপটি পরিচালনা করে; সাবমিশন, কমপ্লিশন সংগ্রহ ও ওয়েকআপ—সবই একই পথে মিলিত হয়। সাধারণ ফাইলগুলো `kqueue` দিয়ে পরিচালনা করা যায় না, তাই সেগুলো চাহিদা অনুযায়ী চালু হওয়া ফাইল পুল থ্রেডকে দেওয়া হয়।

## মূল বৈশিষ্ট্য

- সিঙ্গেল-ডেসক্রিপ্টর ইভেন্ট লুপ: সাবমিট, হার্ভেস্ট ও ওয়েকআপ মিলিয়ে একটি `kqueue` শেয়ার করা হয়; পরিবর্তনগুলো ১২৮টির ব্যাচে কার্নেলের কাছে পাঠানো হয় এবং `EV_ERROR` রিসিট পড়া হয়, ইভেন্ট ব্যাচের সর্বোচ্চ সীমাও ১২৮।
- এজ-ট্রিগার্ড রেডিনেস: প্রথমবার অ্যাডপ্ট করার সময় `EVFILT_READ` ও `EVFILT_WRITE` (`EV_CLEAR`) স্টেজ করা হয় এবং পরের `submit_wait` রাউন্ডের সঙ্গে ব্যাচে সাবমিট করে নিবন্ধন করা হয়; স্থিতিশীল অবস্থায় পাঠানো-গ্রহণের সময় আর কোনো পরিবর্তন সাবমিট করা হয় না। প্রতিটি সকেট সরাসরি `Rc<SockReady>` একক-কোর ক্যাশের সঙ্গে যুক্ত থাকে, তাই হট পথ লকমুক্ত।
- ক্রস-থ্রেড ওয়েকআপ: `MacWake` একটি শেয়ার্ড ওয়েক ফ্ল্যাগ এবং নিবন্ধিত `EVFILT_USER` ধারণ করে; লক্ষ্য লুপ চলমান থাকলে শুধু ফ্ল্যাগ পরিবর্তন করা হয়, লক্ষ্য স্লিপ করছে বা স্লিপের দোরাকালে থাকলে তবেই `NOTE_TRIGGER` দিয়ে কার্নেলে প্রবেশ করা হয়।
- কোয়ালিটি-অফ-সার্ভিস প্লেসমেন্ট: `MacTopo` `hw.perflevel*` থেকে পারফরম্যান্স কোর ও এফিশিয়েন্স কোর উত্তরন করে, প্লেসমেন্টের সময় `pthread` কোয়ালিটি-অফ-সার্ভিস ক্লাস সেট করে এবং Mach ক্যাশ অ্যাফিনিটি হিন্ট যুক্ত করে।
- ঐচ্ছিক ডিস্ক পুল: প্রথম ফাইল অপারেশনের সময় `FsPool` চালু হয় এবং কর্মী থ্রেডগুলো `QOS_CLASS_USER_INITIATED`-এ পারফরম্যান্স কোরে অবস্থান করে, যাতে সিঙ্ক্রোনাস বার্স্টের ক্ষেত্রে ক্রস-ক্লাস্টার ওয়েকআপ লেটেন্সির খরচ গুনতে না হয়; কোর ও কর্মী থ্রেড দুটি 128-বাইট-সারিবদ্ধ একক-প্রযোজক-একক-ভোক্তা রিংয়ের মাধ্যমে যোগাযোগ করে। প্রতিটি রিং স্লট একটি ক্যাশ লাইনের মধ্যে সীমাবদ্ধ (`FsOp` ≤ 48 বাইট, `SubJob` ও `DoneJob` ≤ 64 বাইট), এবং অলস `OpenPath` ও `IovSet` বক্সগুলো পুলে ফেরত দিয়ে পুনর্ব্যবহার করা হয়।
- সিঙ্ক্রোনাস ডিস্ট্রাকশন: `MacFile` ও `MacSock`-এর `Drop` ডিফল্ট `file_drop` / `sock_drop`-এর মাধ্যমে সরাসরি কলিং থ্রেডেই ডেসক্রিপ্টর মুক্ত করে এবং রেডিনেস রেজিস্ট্রেশন সরিয়ে দেয়; কোনো টাস্ক বরাদ্দ করে না এবং লুপ চালু থাকার ওপরও নির্ভর করে না।
- লম্বকূট ফিচার স্লাইস: `net`, `tcp`, `udp`, `uds`, `fs`—প্রতিটি আলাদাভাবে গেটেড, প্রয়োজনে সংশ্লিষ্ট প্রাইমিটিভ অন করায়।

## ফিচার গেটিং

| বৈশিষ্ট্যের নাম     | সহযোগে সক্রিয় | নতুন সক্ষমতা                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| ডিফল্ট খালি বৈশিষ্ট্য | নেই       | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net`      | নেই       | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、সকেট প্রস্তুতি তালিকা                                |
| `tcp`      | `net`    | `TcpDriver` বাস্তবায়ন、`connectx` সংযোগ স্থাপন、ভেক্টর I/O、`kevent64_s::data` নির্দেশিকায় ম্যানেজড রিসিভ                    |
| `udp`      | `net`    | `UdpDriver` বাস্তবায়ন、৬৪ প্যাকেট ব্যাচ I/O、ECN পৃথক-স্বীকার、সংযুক্ত সকেট গন্তব্য যাচাই                                        |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` একাধিক হ্যান্ডেল পারমাণবিক পাস）                                    |
| `fs`       | নেই       | `MacFile`、`FsOp`、`FsPool`、সম্পূর্ণ অসিংক্রোনাস ফাইল এবং `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）    |
| `watch`    | নেই       | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/পাইপ）এবং `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | নেই       | `ShmDriver` এবং `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | নেই       | `ProcSpawnDriver`（`posix_spawnp` হোয়াইটলিস্ট উত্তরাধিকার、`Suspend`/`Resume`/`Kill`）                            |
| `tty`      | নেই       | `TtyDriver` এবং `MacRawGuard`                                                                         |
| `signal`   | নেই       | `SignalDriver` এবং `MacSignal`（`EVFILT_SIGNAL`）                                                     |

`fs` ও `tcp` দুটি একসাথে চালু থাকলে, `MacDriver` অতিরিক্তভাবে `SendFileDriver` ইমপ্লিমেন্ট করে, Darwin-এর `sendfile` দিয়ে ফাইল রঞ্জকে সকেটে পাঠায়।

## ফাইল লেআউট

- `src/lib.rs`: মডিউল সংগঠন, ফিচার গেটিং এবং ক্রেট রুটের পাবলিক এক্সপোর্ট।
- `src/error.rs`: `MacError` এবং `io::Error`-তে রূপান্তর।
- `src/topo.rs`: `MacTopo` টপোলজি পার্সিং ও কোয়ালিটি-অফ-সার্ভিস প্লেসমেন্ট, `MacClock`, `mono_now_ns`।
- `src/wake.rs`: শেয়ার্ড ওয়েক ফ্ল্যাগ ও `EVFILT_USER` ওয়েকআপ ইমপ্লিমেন্টেশন `MacWake`।
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` এবং `kevent64` ইভেন্ট লুপ।
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, সকেট ঠিকানা এনকোডিং ও রেডি অপেক্ষা।
- `src/tcp.rs`: `TcpDriver`, `connectx` কানেকশন, ভেক্টর আইও, ম্যানেজড রিসিভ এবং `sendfile`।
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` ব্যাচ প্রসেসিং এবং প্যাকেট-ভিত্তিক ফলব্যাক।
- `src/uds.rs`: `UdsDriver`, Unix ডোমেইন ঠিকানা এনকোডিং ও পুরনো পথ উদ্ধার।
- `src/fs_pool.rs`: `FsPool`, সিঙ্গেল-প্রোডিউসার সিঙ্গেল-কনজিউমার রিং, `FsOp`, `FsFuture`, `FsOutcome`।
- `src/fs.rs`: `MacFile`, `FsDriver` এবং `SendFileDriver`।
- `examples/wake_cancel.rs`: ক্রস-থ্রেড ওয়েকআপ, অ্যাজিলিয়ারি ড্রেইন, স্টেজড সাবমিট এবং আইডল রিক্লেমের বিমূর্ত প্রদর্শন।

## ব্যবহার ও ইন্টারফেস

নিচের সম্পূর্ণ চালুযোগ্য উদাহরণ `examples/wake_cancel.rs`-এর সমতুল্য:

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

### মূল ড্রাইভার ও ক্রস-থ্রেড ওয়েকআপ

- `MacPlatform` `Platform` ইমপ্লিমেন্ট করে, `probe_topo` `MacTopo` প্রত্যাহার করে, `new_driver` বর্তমান থ্রেডে বাঁধাই করা `Rc<MacDriver>` এবং ক্রস-থ্রেড পাসযোগ্য `MacWake` তৈরি করে। `MacDriver::new` সমতুল্যভাবে ব্যবহারযোগ্য।
- `MacDriver` `IoDriver` ইমপ্লিমেন্ট করে, `flush_submit`, `submit_wait`, `reclaim_idle` এবং `local_wake` প্রদান করে। `submit_wait(None)` সম্পূর্ণতা, ওয়েকআপ বা সিগনাল পর্যন্ত অপেক্ষা করে, `Some(d)` অপেক্ষার সময়সীমা নির্ধারণ করে; `i32::MAX` সেকেন্ডের বেশি টাইমআউট কুটে ফেলা হয়।
- `MacDriver`-এর আলাদা করে `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` এবং `register_aux_drain` রয়েছে। `net` চালু করলে `ready_live_cnt`, `ready_seg_cnt` পাওয়া যায়; `fs` চালু করলে `fs_pool_started` ও `fs_pool` পাওয়া যায়।
- `AuxDrain::drain` এই রাউন্ডে প্রক্রিাজাত আইটেমের সংখ্যা প্রত্যাহার করে। `submit_wait` স্লিপের আগে এবং রিটার্নের পরে নিবন্ধিত সোর্স থেকে একটি করে ড্রেইন করে, ফলে কোর থ্রেডের পুশ করা আইটেমের জন্য টাইমারের অপেক্ষা করতে হয় না, অন্য থ্রেডের পুশ করা আইটেম ওয়েকআপের সাথেই পৌঁছায়।
- `MacWake` `RemoteWake` ইমপ্লিমেন্ট করে, `wake` যেকোনো থ্রেড থেকে কল করা যায়। হ্যান্ডেল বন্ধ হলে কলটি নো-অপ হয়ে যায়; লক্ষ্য লুপ চলমান থাকলে শুধু শেয়ার্ড ফ্ল্যাগ সেট হয়, লক্ষ্য আইডল অবস্থায় থাকলে তবেই `EVFILT_USER` ট্রিগার হয়।

### টপোলজি প্রোবিং ও ক্লক

- `MacTopo` `Topology` ইমপ্লিমেন্ট করে, `hw.nperflevels` এবং `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` পড়ে, লেভেল জিরোকে পারফরম্যান্স কোর, বাকিগুলোকে এফিশিয়েন্স কোর হিসেবে চিহ্নিত করে; এই ট্রি অনুপস্থিত থাকলে `hw.logicalcpu`, `hw.ncpu` ও `hw.physicalcpu`-তে ফলব্যাক করা হয়।
- `pin_current` কোর টাইপ অনুসারে `QOS_CLASS_USER_INTERACTIVE` অথবা `QOS_CLASS_UTILITY` সেট করে এবং `thread_affinity_policy` দিয়ে ক্যাশ অ্যাফিনিটি ট্যাগ লেখে; `pin_verify` অ্যাফিনিটি পলিসি পড়ে আনে, কার্নেল কোয়েরি সমর্থন না করলে থ্রেডটির নিজস্ব কোয়ালিটি-অফ-সার্ভিস হিন্ট ব্যবহার করা হয়।
- `MacClock` `Clock` ইমপ্লিমেন্ট করে, `now_ns` ও `mono_now_ns` দুটোই `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` পড়ে। এই ক্লক commpage-এর মাধ্যমে সরবরাহিত, স্যাম্পলিং সিস্টেম কলের ভেতরে যায় না এবং প্রসেসের জীবনকাল জুড়ে মনোটনিক থাকে।
- `platform` মডিউল শুধুমাত্র macOS বিল্ডে থাকে, `IS_NATIVE` সর্বদা সত্য।

### জেনেরিক সকেট ও বুফার

`net` ফিচার চালু হতে হবে।

- `UnboundSock` কোনো লুপের অধীন না-হওয়া ডেসক্রিপ্টরকে এনক্যাপসুলেট করে, `AsRawFd` ও `AsFd` ইমপ্লিমেন্ট করে, `domain`, `sock_type` দিয়ে প্রটোকল ফ্যামিলি ও টাইপ দেখা যায়, এবং কোরগুলোর মধ্যে ভ্যালু-আস-ভ্যালুতে স্থানান্তর সম্ভব।
- `MacSock` হল লুপের দ্বারা গ্রহিত সকেট, যা `raw_fd`, `domain`, `sock_type` ও `AsRawFd` প্রদান করে। এই টাইপ ক্রস-থ্রেড যায় না, ডিস্ট্রাক্টর চলাকালে রেডি স্লট ফেরত দেওয়া হয়।
- `MacBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ও `mapped_byte_cnt` প্রদান করে; `MacManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` প্রদান করে এবং `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` ও `SetLen` ইমপ্লিমেন্ট করে।
- `MacDriver` `NetDriver` প্রয়োগ করে এবং `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ও ডিফল্ট `sock_drop` সরবরাহ করে। নতুন তৈরি সব ডেসক্রিপ্টর নন-ব্লকিং করা হয় এবং সেগুলোতে `FD_CLOEXEC` ও `SO_NOSIGPIPE` সেট করা হয়; এছাড়া `SockCfg` অনুযায়ী অ্যাড্রেস রিইউজ, `TCP_NODELAY`, প্রেরণ ও গ্রহণের বাফার এবং `IPV6_V6ONLY` প্রয়োগ করা হয়।
- ঠিকানা এনকোডিং `sin_len` বা `sin6_len` লেখে; ডিকোডের সময় প্রথমে দৈর্ঘ্য ঠিকানা ফ্যামিলি ও সংশ্লিষ্ট ভ্যারিয়েন্ট কভার করার যথেষ্ট কিনা যাচাই করা হয়, তারপর ফিল্ড পড়া হয়।

### TCP ট্রান্সপোর্ট ও ফাইল পাঠানো

- `tcp` ফিচার চালু করলে, `MacDriver` `TcpDriver` ইমপ্লিমেন্ট করে: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ও `tcp_shutdown`।
- `tcp_connect_with` প্রথমে `connectx` কল করে এবং প্রথম প্যাকেট SYN-এর সাথে পাঠিয়ে দেয়; কার্নেল সেই কল প্রত্যাখ্যান করলে সাধারণ `connect` + সেন্ডে ফলব্যাক করা হয়। অ্যাসিঙ্ক কানেকশন সম্পন্ন হলে `SO_ERROR` দিয়ে সফলতা ও প্রত্যাখ্যান আলাদা করা হয়।
- ভেক্টর আইও-তে `readv` ও `writev` ব্যবহার করা হয়; ১৬টির কম `iovec` স্ট্যাকের ওপর রাখা হয়, এর বেশি হলে হিপে সরানো হয় এবং `IOV_MAX` সীমাবদ্ধ। Darwin-এ `tcp_send_zc`-এর কোনো জিরো-কপি পাথ নেই, তা `tcp_send`-এর মতোই।
- `tcp_recv_managed` রেডি ইভেন্টের সাথে জমা দেওয়া বাইট-হিন্ট পড়ে, প্রয়োজনে `FIONREAD` ও একটি `MSG_PEEK` দিয়ে পুনরায় যাচাই করে, তারপর হিন্ট অনুসারে ন্যূনতম আকারের পুল ব্লক খেয়াল করা হয়; হিন্ট না মিললে পুল ব্লক ফেরত দেওয়া হয়ে পুনরায় স্লিপ করা হয়।
- `fs` ও `tcp` দুটি একসাথে চালু থাকলে, `MacDriver::send_file_fd` ও `SendFileDriver::send_file_raw` `sendfile` দিয়ে ফাইল রঞ্জ সরানো হয়। কার্নেল `EAGAIN` বা সিগনাল ইন্টারজাপশনেও ইতিমধ্যে এগিয়ে-যাওয়া বাইটের সংখ্যা লেখে, লুপ সেই অনুসারে অফসেট এগোয়; জিরো-দৈর্ঘ্য অনুরোধ কলের আগেই সরাসরি রিটার্ন করে।

### UDP ব্যাচ প্রসেসিং ও ECN

`udp` ফিচার চালু হতে হবে।

- `MacDriver` `UdpDriver` ইমপ্লিমেন্ট করে, যাতে সিঙ্ক্রোনাস কনফিগ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), অ্যাসিঙ্ক সিঙ্গেল-প্যাকেট ও ব্যাচ আইও (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) এবং নন-ব্লোকিং ফাস্ট পাথ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) রয়েছে।
- এক ব্যাচে সর্বোচ্চ ৬৪টি ডেটাগ্রাম। `recvmsg_x` ও `sendmsg_x` প্রথম ব্যবহারে `dlsym(RTLD_DEFAULT, ...)` দিয়ে রেজলভ করা হয় এবং প্রসেস-পর্যায়ে ক্যাশ রাখা হয়; সিম্বল অনুপস্থিত থাকলে বা `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` রিটার্ন করলে প্যাকেট-ভিত্তিক `recvmsg` ও `sendmsg`-এ ফলব্যাক করা হয়। ডিবাগ বিল্ডে `HIO_MAC_UDP_NO_MSG_X` সেট করলে ফলব্যাক পাথে বাধ্যতামূলকভাবে যাওয়া যায়।
- `MsghdrX` XNU-এর `struct msghdr_x` অনুযায়ী ঘোষিত, কম্পাইল-টাইম অ্যাসারশন পাবলিক `msghdr`-এর প্রতিটি ফিল্ড অফসেট এবং সামগ্রিক সাইজ, অ্যালাইনমেন্ট ঐ স্ট্রাকচারের সাথে ধরা দেয়।
- রিসিভার পাশে `IP_RECVTOS` বা `IPV6_RECVTCLASS` দিয়ে প্রতি-প্যাকেট ট্রাফিক ক্লাস পড়া হয়, নিচের দুই বিটকে ECN কোডপয়েন্ট হিসেবে নেওয়া হয়; `set_tos_ecn` আলাদাভাবে `IP_TOS` ও `IPV6_TCLASS`-এ লেখে।
- কানেক্টেড সকেটের ব্যাচ সেন্ড-এ প্রথমে `getpeername` দিয়ে পিয়ার বের করে প্রতি-প্যাকেট তুলনা করা হয়, মিল না পেলে `EISCONN` রিপোর্ট করা হয়, যাতে `sendmsg_x` কানেক্টেড ফাস্ট পাথে গন্তব্য ঠিকানা নীরবে উপেক্ষা করুক না।
- `set_gro` অনুরোধ গ্রহণ করে কিন্তু কোয়ালেশন করে না, `gso_max_seg` ১ রিটার্ন করে; `udp_send_gso` প্রতিটি সেকশনকে স্বাধীন ডেটাগ্রাম হিসেবে ব্যাচ কলে দেয়।

### Unix ডোমেইন সকেট

`uds` ফিচার চালু হতে হবে।

- `MacDriver` `UdsDriver` ইমপ্লিমেন্ট করে, যা `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ও `uds_shutdown` প্রদান করে।
- পথ অবশ্যই অ-খালি ফাইল-সিস্টেম পথ হতে হবে: প্রথম বাইট NUL-যুক্ত অ্যাবস্ট্রাক্ট নাম প্রত্যাখ্যাত, অভ্যন্তরীণ NUL ও পথ সহ শেষ NUL-সহ `sun_path`-এর দৈর্ঘ্যে ঝুঁকে না-পড়াও ত্রুটি দেয়; এনকোডিং-তে `sun_len` লেখা হয়, দৈর্ঘ্য ঠিকানা ফ্যামিলি, পথ ও শেষ NUL কভার করে।
- `uds_bind`-এ `EADDRINUSE` দেখলে আগে ডেটাগ্রাম প্রোব দিয়ে সেই পথে কানেক্ট করা হয়: শুধু যে পুরনো এন্ট্রি এখনও সকেট ফাইল হিসেবেই আছে এবং `ECONNREFUSED` রিটার্ন করছে, তাকে মুছে পুনরায় চেষ্টা করা হয়; সক্রিয় লিস্টনার, সাধারণ ফাইল, ডিরেক্টরি ও সিম্বলিক লিংক অপরিবর্তিত থাকে।

### ফাইল অপারেশন ও ডিস্ক পুল

`fs` ফিচার চালু হতে হবে।

- `MacFile` `raw_fd`, `AsRawFd` ও `Debug` প্রদান করে। ডেসক্রিপ্টর `Rc<OwnedFd>` হিসেবে সংরক্ষিত, চলমান অপারেশন নিজের ক্লোন ধরে রাখে; ফিউচার বাতিল করে হ্যান্ডেল ফেলে দিলেও শেষ হোল্ডার সেটি বন্ধ করে।
- `FsPool` `MacDriver::fs_pool`-এর মাধ্যমে অন-ডিমান্ড সক্রিয় হয়। `submit` `FsFuture` রিটার্ন করে, `submit_batch` ইনপুট ক্রমে সাজানো `Vec<FsFuture<R>>` রিটার্ন করে, যার আউটপুট সবই `(FsOutcome, R)`; পর্যবেক্ষণের জন্য `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ও `worker_qos` ব্যবহৃত।
- `FsOp` `nop`, `callback` প্রদান করে, এবং কলারকে ডেসক্রিপ্টর ও বুফারের জীবনধারণ নিশ্চিত করার শর্তে অসেফ কনস্ট্রাক্টর `read_at`, `write_at`। ফিউচার আগেই ফেলে দেওয়া হলে রিং-স্লটের ক্যানসেল ফ্ল্যাগে শর্ট-সার্কিট হয়, পরিত্যক্ত পেইলোড স্লটের পাশে পার্ক থাকে, কোর থ্রেড সম্পূর্ণ ইভেন্ট ড্রেইন করার সময় তা মুক্তি দেয়।
- কোর ও উয়ার্কার থ্রেডের মধ্যে দুটি ২৫৬-স্লট সিঙ্গেল-প্রোডিউসার সিঙ্গেল-কনজিউমার রিং, দুটি ইনডেক্স প্রতিটি ১২৮ বাইট ক্যাশ লাইন দখল করে; উয়ার্কার থ্রেড স্লিপের আগে এবং কোর থ্রেড বেল বাজানোর আগে দুটোতেই `SeqCst` ফেন্স চলে, ARM64-এ স্টোর ও লোডের রিঅর্ডারিংয়ে ওয়েকআপ হারিয়ে যাওয়া থেকে রক্ষা করে। উয়ার্কার থ্রেড অপারেশন প্যানিক ক্যাচ করে এরর কমপ্লিশন পব্লিশ করে, যাতে রিং-স্লট চিরতরে না হারায়।
- `MacDriver` `FsDriver` প্রয়োগ করে: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ডিফল্ট `file_drop`, পাশাপাশি `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` ও `fs_read_dir` সরবরাহ করে।
- Darwin-এ `O_DIRECT` নেই, `direct_supported` সত্য রিটার্ন করে, ওপেনের সময় `F_NOCACHE` দিয়ে ডেসক্রিপ্টরের ইউনিফাইড বুফার ক্যাশ বন্ধ করা হয়, এই হিন্ট প্রত্যাখ্যান করলে ওপেন ব্যর্থ হয়; `no_cache` শুধু সর্বোচ্চ চেষ্টায় ক্যাশ বন্ধ করে। সাধারণ রিড ও রাইট যথাক্রমে `pread` ও `pwrite` দিয়ে উয়ার্কার থ্রেডে দেওয়া হয়, একবারের দৈর্ঘ্য `i32::MAX`-এর বেশি হয় না; `O_APPEND`-যুক্ত হ্যান্ডলে `write` ব্যবহার করা হয়, কারণ XNU `pwrite`-এ অ্যাপেন্ড সেম্যান্টিক্স ড্রপ করে।
- `file_sync`-এর `SyncMode::Data` ও `SyncMode::Barrier` `F_BARRIERFSYNC` ব্যবহার করে, `SyncMode::Full` `F_FULLFSYNC` ব্যবহার করে; ভলুম সংশ্লিষ্ট কমান্ড সমর্থন না করলে `fsync`-এ ফলব্যাক হয়। `fs_sync_dir` `O_DIRECTORY` দিয়ে ডিরেক্টরি ওপেন করে তারপর `F_FULLFSYNC` চালায়।
- `file_alloc` `F_PREALLOCATE` ও `F_PEOFPOSMODE` দিয়ে লক্ষ্য শেষ পর্যন্ত রিজার্ভ করে, প্রথমে কন্টিগুয়াসিটি চাওয়া হয়, ব্যর্থ হলে কন্টিগুয়াসিটি বাদ দিয়ে আবার চেষ্টা করা হয়; `file_advise` `F_RDAHEAD` দিয়ে সিকোয়েন্শিয়াল প্রি-রিড অন/অফ করে, `Advise::DontNeed` সরাসরি রিটার্ন করে।

### নন-macOS ক্রস-বিল্ড

নন-macOS টার্গেটে ড্রাইভার, নেটওয়ার্ক ও ফাইল মডিউল কম্পাইল হয় না, শুধুমাত্র `MacError` ও `From<MacError> for io::Error` এক্সপোর্ট করা হয়, `platform` মডিউলও থাকে না। ফলে উপরের ওয়ার্কস্পেস Linux, Windows ইত্যাদি পরিবেশে ক্রস-প্ল্যাটফর্ম কম্পাইল ও চেক সম্পন্ন করতে পারে।
