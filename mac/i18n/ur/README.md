[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio رن ٹائم کا macOS بیک اینڈ، براہِ راست `kqueue` کے `kevent64` انٹرفیس پر مبنی، جو سنگل کوآرڈ ایگزیکشن لوپ کو ٹوپالوجی اور سروِس کی کوالٹی مینجمنٹ، کراس تھریڈ ویک ایپ، سوکیٹ رڈی کیش، TCP، UDP، یونیکس ڈومین سوکیٹس اور آن ڈیمانڈ اسٹارٹ فائل پول فراہم کرتا ہے۔

macOS میں `eventfd` موجود نہیں، نہ ہی سوکیٹس کے لیے اسیںکرونس سبمِشن شروع کی جا سکتی ہے۔ `hio_mac` ایک `kqueue` ڈیسکرپٹر کے ذریعے لوپ دھار کرتا ہے؛ سبمِشن، گارونجنگ اور ویک ایپ سب ایک ہی راستے پر کونوڑن ہو جاتے ہیں؛ عام فائلز کو `kqueue` سے چلا نہیں جا سکتا، لہٰذا انہیں آن ڈیمانڈ اسٹارٹ فائل پول تھریڈ پر چھوڑ دیا جاتا ہے۔

## بنیادی خصوصیات

- یک ڈیسکریپٹر ایونٹ لوپ: جمع کاری، تکمیلات کی وصولی اور بیداری کے لیے ایک ہی `kqueue` استعمال ہوتا ہے؛ تبدیلیاں 128 اندراجات کے بیچز میں کرنل کو دی جاتی ہیں اور `EV_ERROR` کی رسیدیں پڑھی جاتی ہیں، جب کہ ایونٹ بیچ کی حد بھی 128 ہے۔
- ایج ٹریگرڈ رڈینیس: پہلی بار اپنائی کے وقت `EVFILT_READ` اور `EVFILT_WRITE` (`EV_CLEAR`) عارضی طور پر محفوظ کیے جاتے ہیں، اگلے راؤنڈ کے `submit_wait` کے ساتھ بیلچ سبمِشن رجسٹریشن ہو جاتی ہے، اسٹیٹی اسٹیٹ ٹرانسمٹ/ریسیو میں مزید تبدیلیاں سبمِٹ نہیں ہوتیں؛ ہر سوکیٹ براہِ راست `Rc<SockReady>` سنگل کوآرڈ کیش سے جڑا ہوتا ہے، ہات پاتھ پر کوئی لاک نہیں۔
- کراس-تھریڈ بیداری: `MacWake` کے پاس مشترکہ بیداری پرچم اور رجسٹر شدہ `EVFILT_USER` ہوتا ہے؛ ہدف کا لوپ چل رہا ہو تو صرف پرچم تبدیل کیا جاتا ہے، اور جب ہدف سو رہا ہو یا سونے والا ہو تب ہی `NOTE_TRIGGER` کے ذریعے کرنل میں داخل ہوتا ہے۔
- کوالٹی آف سروس کے مطابق تقرر: `MacTopo`، `hw.perflevel*` سے پرفارمنس کورز اور ایفیشینسی کورز کا تجزیہ کرتا ہے، تقرر کے وقت `pthread` کی کوالٹی آف سروس کلاس مقرر کرتا ہے، اور Mach کیشے افینٹی کا اشارہ بھی شامل کرتا ہے۔
- آپشنل ڈسک پول: `FsPool` پہلی فائل آپریشن پر شروع ہوتا ہے، ورکر تھریڈ `QOS_CLASS_USER_INITIATED` کے ساتھ پرفارمنس کور پر رہتا ہے، تاکہ سنکرونس بربسٹ میں کراس کلسٹر ویک ایپ لےٹ کے اخراجات سے بچا جا سکے؛ کور اور ورکر تھریڈ دو 128 بائٹ ایلائنڈ سنگل پروڈیوسر سنگل کونسمر رنگ کے ذریعے کمیونیکیشن کرتے ہیں، رنگ اسلاٹس کو سنگل کیش لائن میں محدود کیا گیا ہے (`FsOp` ≤ 48 بائٹ، `SubJob` اور `DoneJob` ≤ 64 بائٹ)، فریق `OpenPath` اور `IovSet` باکسز کو پول میں واپس استعمال کے لیے بھیج دیا جاتا ہے۔
- سنکرونس ڈیسٹرکشن: `MacFile` اور `MacSock` کا `Drop` براہِ راست ڈیفالٹ `file_drop` / `sock_drop` کے ذریعے کالنگ تھریڈ میں ڈیسکرپٹر اور رڈی رجسٹری رہا کر دیتا ہے، کوئی ٹاسک اٹریبیوٹ نہیں کرتا، نہ ہی لوپ کی چلت پر انحصار کرتا ہے۔
- باہم آزاد فیچر حصے: `net`، `tcp`، `udp`، `uds` اور `fs` کی الگ الگ گیٹنگ ہوتی ہے، تاکہ متعلقہ پرائمٹوز صرف ضرورت کے مطابق شامل کیے جائیں۔

## فیچر گیٹنگ

| خصوصیت کا نام | متعارف فعالی | نئی صلاحیتیں |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| معیاری خالی خصوصیت | کوئی نہیں | `MacPlatform`، `MacDriver`، `MacWake`، `MacTopo`، `MacClock`، `mono_now_ns`، `AuxDrain`، `MacError` |
| `net` | کوئی نہیں | `UnboundSock`، `MacSock`، `MacBufPool`، `MacManagedBuf`، سوکیٹ ریڈینیس ٹیبل |
| `tcp` | `net` | `TcpDriver` ایپلیکیشن، `connectx` کنکشن، ویکٹرڈ سینڈ/ریسیو، `kevent64_s::data` پر مبنی منیجڈ ریسیو |
| `udp` | `net` | `UdpDriver` ایپلیکیشن، 64 پیکیج بیچ سینڈ/ریسیو، ECN سینڈ/ریسیو، کنکٹڈ سوکیٹ ڈسٹینیشن ویلیڈیشن |
| `uds` | `net` | `UdsDriver`، `UdsHandlePassDriver` (`SCM_RIGHTS` ملٹی ہینڈل ایٹامک پاسنگ) |
| `fs` | کوئی نہیں | `MacFile`، `FsOp`، `FsPool`، مکمل ایسنک فائل اور `FsExtDriver`، `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | کوئی نہیں | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/پائپ) اور `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | کوئی نہیں | `ShmDriver` اور `MacShm` (`shm_open` + `mmap`) |
| `proc` | کوئی نہیں | `ProcSpawnDriver` (`posix_spawnp` وائٹ لسٹ ورثہ، `Suspend`/`Resume`/`Kill`) |
| `tty` | کوئی نہیں | `TtyDriver` اور `MacRawGuard` |
| `signal` | کوئی نہیں | `SignalDriver` اور `MacSignal` (`EVFILT_SIGNAL`) |

`fs` اور `tcp` ایک ساتھ فعال ہوں تو `MacDriver` اضافی طور پر `SendFileDriver` بھی نافذ کرتا ہے، جو Darwin `sendfile` کے ذریعے فائل کے کسی حصے کو ساکٹ میں بھیجتا ہے۔

## فائلوں کی ترتیب

- `src/lib.rs`: ماڈیولز کی تنظیم، فیچر گیٹنگ اور crate روٹ کی عوامی برآمدات۔
- `src/error.rs`: `MacError` اور `io::Error` میں تبدیلی۔
- `src/topo.rs`: `MacTopo` کی ٹوپولوجی تجزیہ کاری اور کوالٹی آف سروس کے مطابق تقرر، `MacClock`، `mono_now_ns`۔
- `src/wake.rs`: مشترکہ بیداری پرچم اور `EVFILT_USER` پر مبنی بیداری، `MacWake` کا نفاذ۔
- `src/kqueue.rs`: `MacPlatform`، `MacDriver`، `AuxDrain` اور `kevent64` ایونٹ لوپ۔
- `src/net.rs`: `UnboundSock`، `MacSock`، `MacBufPool`، `MacManagedBuf`، ساکٹ ایڈریس انکوڈنگ اور تیاری کا انتظار۔
- `src/tcp.rs`: `TcpDriver`، `connectx` سے کنکشن قائم کرنا، ویکٹر وصولی و ارسال، منیجڈ پیکٹ وصولی اور `sendfile`۔
- `src/udp.rs`: `UdpDriver`، `MsghdrX`، `recvmsg_x`/`sendmsg_x` بیچ پروسیسنگ اور فی پیکٹ فال بیک۔
- `src/uds.rs`: `UdsDriver`، Unix ڈومین ایڈریس انکوڈنگ اور باسی راستوں کی بازیافت۔
- `src/fs_pool.rs`: `FsPool`، سنگل پروڈیوسر سنگل کنزیومر رنگز، `FsOp`، `FsFuture`، `FsOutcome`۔
- `src/fs.rs`: `MacFile`، `FsDriver` اور `SendFileDriver`۔
- `examples/wake_cancel.rs`: کراس-تھریڈ بیداری، معاون ڈرین، اسٹیجڈ جمع کاری اور فارغ وسائل کی بازیافت کا مظاہرہ۔

## استعمال اور انٹرفیس

ذیل کا مکمل قابلِ عمل نمونہ `examples/wake_cancel.rs` سے مطابقت رکھتا ہے:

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

### بنیادی ڈرائیور اور کراس-تھریڈ بیداری

- `MacPlatform`، `Platform` نافذ کرتا ہے، `probe_topo`، `MacTopo` لوٹاتا ہے، اور `new_driver` موجودہ تھریڈ سے بندھا `Rc<MacDriver>` اور تھریڈز کے درمیان منتقل کیا جا سکنے والا `MacWake` بناتا ہے۔ `MacDriver::new` بھی اسی مقصد کے لیے استعمال کیا جا سکتا ہے۔
- `MacDriver`، `IoDriver` نافذ کرتا ہے اور `flush_submit`، `submit_wait`، `reclaim_idle` اور `local_wake` فراہم کرتا ہے۔ `submit_wait(None)` تکمیل، بیداری یا سگنل تک انتظار کرتا ہے، جب کہ `Some(d)` انتظار کی مدت مقرر کرتا ہے؛ `i32::MAX` سیکنڈ سے تجاوز کرنے والے ٹائم آؤٹ کو مختصر کر دیا جاتا ہے۔
- `MacDriver` کے پاس مزید `cfg`، `kq_fd`، `wake_event_cnt`، `pending_change_cnt` اور `register_aux_drain` بھی ہیں۔ `net` فعال کرنے پر `ready_live_cnt` اور `ready_seg_cnt` دستیاب ہوتے ہیں؛ `fs` فعال کرنے پر `fs_pool_started` اور `fs_pool` دستیاب ہوتے ہیں۔
- `AuxDrain::drain` اس چکر میں پراسیس کیے گئے اندراجات کی تعداد لوٹاتا ہے۔ `submit_wait` سونے سے پہلے اور واپس آنے کے بعد رجسٹر شدہ ماخذ کو ایک ایک بار ڈرین کرتا ہے، اس لیے کور تھریڈ کے شامل کیے گئے اندراجات کو ٹائمر کا انتظار نہیں کرنا پڑتا، جب کہ دیگر تھریڈز کے شامل کیے گئے اندراجات بیداری کے ساتھ پہنچتے ہیں۔
- `MacWake`، `RemoteWake` نافذ کرتا ہے، اور `wake` کو کسی بھی تھریڈ سے پکارا جا سکتا ہے۔ ہینڈل بند ہونے کے بعد یہ کال بے عمل ہو جاتی ہے؛ ہدف کا لوپ چل رہا ہو تو صرف مشترکہ پرچم مقرر کیا جاتا ہے، اور ہدف فارغ ہو تو ہی `EVFILT_USER` متحرک کیا جاتا ہے۔

### ٹوپولوجی کی کھوج اور گھڑی

- `MacTopo`، `Topology` نافذ کرتا ہے، `hw.nperflevels` اور `hw.perflevel{level}.logicalcpu`، `hw.perflevel{level}.physicalcpu` پڑھتا ہے، لیول صفر کو پرفارمنس کورز اور باقی کو ایفیشینسی کورز قرار دیتا ہے؛ یہ درخت دستیاب نہ ہو تو `hw.logicalcpu`، `hw.ncpu` اور `hw.physicalcpu` پر فال بیک کرتا ہے۔
- `pin_current` کور کی قسم کے مطابق `QOS_CLASS_USER_INTERACTIVE` یا `QOS_CLASS_UTILITY` مقرر کرتا ہے، اور `thread_affinity_policy` کے ذریعے کیشے افینٹی لیبل لکھتا ہے؛ `pin_verify` افینٹی پالیسی واپس پڑھتا ہے، اور اگر کرنل استفسار کی حمایت نہ کرے تو موجودہ تھریڈ کے کوالٹی آف سروس اشارے کو استعمال کرتا ہے۔
- `MacClock`، `Clock` نافذ کرتا ہے، اور `now_ns` اور `mono_now_ns` دونوں `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` پڑھتے ہیں۔ یہ گھڑی commpage فراہم کرتی ہے، نمونہ لینے کے لیے سسٹم کال کی ضرورت نہیں ہوتی، اور یہ پروسیس کی پوری زندگی میں مونوٹونک رہتی ہے۔
- `platform` ماڈیول صرف macOS بلڈز میں موجود ہوتا ہے، اور `IS_NATIVE` ہمیشہ سچ ہوتا ہے۔

### عمومی ساکٹس اور بفرز

`net` فیچر فعال ہونا ضروری ہے۔

- `UnboundSock` ایسے ڈیسکریپٹر کو سمیٹتا ہے جو اب تک کسی لوپ سے منسلک نہیں ہوا، یہ `AsRawFd` اور `AsFd` نافذ کرتا ہے، `domain` اور `sock_type` سے پروٹوکول خاندان اور قسم دیکھی جا سکتی ہے، اور یہ کورز کے درمیان قدر کے لحاظ سے منتقل ہو سکتا ہے۔
- `MacSock` ایسا ساکٹ ہے جسے لوپ نے اپنا لیا ہے، اور یہ `raw_fd`، `domain`، `sock_type` اور `AsRawFd` فراہم کرتا ہے۔ یہ قسم تھریڈز کے درمیان منتقل نہیں ہو سکتی، اور destruct ہونے پر تیاری سلاٹ واپس کر دیتی ہے۔
- `MacBufPool`، `buf_cap`، `buf_len`، `live_block_cnt`، `total_arena_cnt` اور `mapped_byte_cnt` فراہم کرتا ہے؛ `MacManagedBuf`، `len`، `cap`، `is_empty`، `class`، `as_slice` فراہم کرتا ہے، اور `Deref<[u8]>`، `AsRef<[u8]>`، `IoBuf`، `IoBufMut` اور `SetLen` نافذ کرتا ہے۔
- `MacDriver`، `NetDriver` کو اِپلائے کرتا ہے، `sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new`، `sock_close` اور ڈیفالٹ `sock_drop` فراہم کرتا ہے۔ نئے بنائے گئے ڈیسکرپٹرز کو یکساں طور پر نان بلاکنگ، `FD_CLOEXEC` اور `SO_NOSIGPIPE` پر سیٹ کیا جاتا ہے، اور `SockCfg` کے مطابق ایڈریس ری یوز، `TCP_NODELAY`، ٹرانسمٹ/ریسیو بفر اور `IPV6_V6ONLY` اطلاق کیے جاتے ہیں۔
- ایڈریس انکوڈنگ میں `sin_len` یا `sin6_len` لکھا جاتا ہے؛ ڈی کوڈنگ کے وقت پہلے تصدیق کی جاتی ہے کہ لمبائی ایڈریس خاندان اور متعلقہ ویرینٹ کو ڈھکنے کے لیے کافی ہے، پھر فیلڈز پڑھے جاتے ہیں۔

### TCP ٹرانسمیشن اور فائل بھیجنا

- `tcp` فیچر فعال کرنے کے بعد `MacDriver`، `TcpDriver` نافذ کرتا ہے: `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` اور `tcp_shutdown`۔
- `tcp_connect_with` ترجیحاً `connectx` کو پکارتا ہے اور پہلا پیکٹ SYN کے ساتھ بھیج دیتا ہے؛ کرنل اس کال کو مسترد کرے تو یہ عام `connect` اور پھر ارسال پر واپس آ جاتا ہے۔ غیر مطابقت پذیر کنکشن مکمل ہونے پر `SO_ERROR` سے کامیابی اور مسترد ہونے میں فرق کیا جاتا ہے۔
- ویکٹر وصولی و ارسال کے لیے `readv` اور `writev` استعمال ہوتے ہیں؛ 16 تک `iovec` اسٹیک پر رکھے جاتے ہیں، اس سے زیادہ ہو تو ہیپ پر منتقل کر دیے جاتے ہیں اور `IOV_MAX` کی حد لاگو ہوتی ہے۔ Darwin پر `tcp_send_zc` کے پاس زیرو کاپی راستہ نہیں ہے، اور یہ `tcp_send` جیسا ہی ہے۔
- `tcp_recv_managed` تیاری کے ایونٹ کے ساتھ آنے والا بائٹس کا اشارہ پڑھتا ہے، ضرورت ہو تو `FIONREAD` اور ایک `MSG_PEEK` سے دوبارہ جانچتا ہے، پھر اشارے کے مطابق سب سے چھوٹے مناسب سائز کا پول بلاک حاصل کرتا ہے؛ اشارہ بے سود نکلے تو پول بلاک واپس کر کے دوبارہ سو جاتا ہے۔
- `fs` اور `tcp` ایک ساتھ فعال ہوں تو `MacDriver::send_file_fd` اور `SendFileDriver::send_file_raw` فائل کا حصہ منتقل کرنے کے لیے `sendfile` استعمال کرتے ہیں۔ کرنل `EAGAIN` یا سگنل کی رکاوٹ کی صورت میں بھی آگے بڑھے ہوئے بائٹس کی تعداد واپس کرتا ہے، اور لوپ اسی کے مطابق آفسیٹ آگے بڑھاتا ہے؛ صفر لمبائی والی درخواست کال سے پہلے ہی واپس کر دی جاتی ہے۔

### UDP بیچ پروسیسنگ اور ECN

`udp` فیچر فعال ہونا ضروری ہے۔

- `MacDriver`، `UdpDriver` نافذ کرتا ہے، جس میں ہم وقت ساز ترتیب (`udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`)، غیر مطابقت پذیر یک پیکٹ اور بیچ وصولی و ارسال (`udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch`، `udp_send_gso`) اور نان بلاکنگ فاسٹ پاتھ (`try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch`، `try_send_gso`) شامل ہیں۔
- ایک بیچ میں زیادہ سے زیادہ 64 ڈیٹاگرام ہو سکتے ہیں۔ `recvmsg_x` اور `sendmsg_x` کو پہلے استعمال پر `dlsym(RTLD_DEFAULT, ...)` کے ذریعے حل کیا جاتا ہے اور فی پروسیس کیشے کیا جاتا ہے؛ علامت غائب ہو یا `ENOSYS`، `ENOTSUP`، `EOPNOTSUPP` واپس آئے تو `recvmsg` اور `sendmsg` پر فی پیکٹ فال بیک کیا جاتا ہے۔ ڈیبگ بلڈز میں `HIO_MAC_UDP_NO_MSG_X` مقرر کر کے فال بیک راستہ لازمی کیا جا سکتا ہے۔
- `MsghdrX` کو XNU کے `struct msghdr_x` کے مطابق declared کیا گیا ہے، اور کمپائل ٹائم دعوے عوامی `msghdr` کے ہر فیلڈ کا آفسیٹ اور مجموعی سائز و سیدھ اسی ڈھانچے سے مطابق طے کرتے ہیں۔
- وصول کرنے والا سرا `IP_RECVTOS` یا `IPV6_RECVTCLASS` کے ذریعے ہر پیکٹ کی ٹریفک کلاس پڑھتا ہے، اور نچلے دو بٹس کو ECN کوڈ پوائنٹ کے طور پر لیتا ہے؛ `set_tos_ecn` بالترتیب `IP_TOS` اور `IPV6_TCLASS` میں لکھتا ہے۔
- منسلک ساکٹس کے بیچ ارسال میں پہلے `getpeername` سے پیر پڑھا جاتا ہے اور ہر پیکٹ سے اس کا موازنہ کیا جاتا ہے، مماثلت نہ ہونے پر `EISCONN` رپورٹ کیا جاتا ہے، تاکہ `sendmsg_x` کنکشن فاسٹ پاتھ پر منزل کا ایڈریس خاموشی سے نظر انداز نہ کرے۔
- `set_gro` درخواست قبول کرتا ہے مگر کوئی انضمام نہیں کرتا، اور `gso_max_seg`، 1 لوٹاتا ہے؛ `udp_send_gso` ہر سیگمنٹ کو الگ ڈیٹاگرام کے طور پر بیچ کال کے سپرد کرتا ہے۔

### Unix ڈومین ساکٹس

`uds` فیچر فعال ہونا ضروری ہے۔

- `MacDriver`، `UdsDriver` نافذ کرتا ہے اور `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send` اور `uds_shutdown` فراہم کرتا ہے۔
- راستہ لازماً غیر خالی فائل سسٹم راستہ ہونا چاہیے: پہلا بائٹ NUL ہونے والا تجریدی نام مسترد کر دیا جاتا ہے؛ اندرونی NUL، اور ایسا راستہ جس کی لمبائی اختتامی NUL سمیت `sun_path` میں سما نہیں سکتی، بھی خرابی دیتے ہیں؛ انکوڈنگ کے وقت `sun_len` لکھا جاتا ہے، اور اس لمبائی میں ایڈریس خاندان، راستہ اور اختتامی NUL شامل ہوتے ہیں۔
- `uds_bind` کو `EADDRINUSE` ملے تو پہلے ڈیٹاگرام پروب سے اس راستے سے کنکشن کیا جاتا ہے: صرف وہ باسی اندراج حذف کر کے دوبارہ کوشش کی جاتی ہے جو اب بھی ساکٹ فائل ہو اور `ECONNREFUSED` لوٹائے؛ فعال سننے والے، عام فائلیں، ڈائریکٹریز اور سمبلک لنکس جوں کے توں رہتے ہیں۔

### فائل آپریشنز اور ڈسک پول

`fs` فیچر فعال ہونا ضروری ہے۔

- `MacFile`، `raw_fd`، `AsRawFd` اور `Debug` فراہم کرتا ہے۔ ڈیسکریپٹر `Rc<OwnedFd>` میں محفوظ ہوتا ہے، جاری آپریشنز اپنے الگ کلون رکھتے ہیں، اس لیے فیوچر منسوخ اور ہینڈل ضائع کرنے کے بعد بھی اسے آخری مالک ہی بند کرتا ہے۔
- `FsPool` کو `MacDriver::fs_pool` ضرورت کے مطابق شروع کرتا ہے۔ `submit`، `FsFuture` لوٹاتا ہے، اور `submit_batch` ان پٹ کی ترتیب کے مطابق ترتیب شدہ `Vec<FsFuture<R>>` لوٹاتا ہے، جن سب کا آؤٹ پٹ `(FsOutcome, R)` ہوتا ہے؛ `live_slot_cnt`، `in_flight_cnt`، `skipped_cancel_cnt` اور `worker_qos` مشاہدے کے لیے ہیں۔
- `FsOp`، `nop`، `callback`، اور غیر محفوظ تعمیر کنندگان `read_at` اور `write_at` فراہم کرتا ہے، جن میں کال کرنے والے کو ڈیسکریپٹرز اور بفرز کے زندہ رہنے کی ضمانت دینی ہوتی ہے۔ فیوچر جلدی ضائع کر دیا جائے تو رنگ سلاٹ کے منسوخی پرچم کے مطابق شارٹ سرکٹ کیا جاتا ہے، چھوڑا گیا پیلوڈ سلاٹ کے پاس ٹھہرتا ہے، اور کور تھریڈ تکمیل ایونٹس ڈرین کرتے وقت اسے رہا کرتا ہے۔
- کور اور ورکر تھریڈز کے درمیان دو 256 سلاٹ سنگل پروڈیوسر سنگل کنزیومر رنگز ہیں، اور دونوں انڈیکسز میں سے ہر ایک الگ 128 بائٹ کیشے لائن پر ہے؛ ورکر تھریڈ کے سونے سے پہلے اور کور تھریڈ کے ڈور بیل بجانے سے پہلے `SeqCst` باڑ نافذ کی جاتی ہے، تاکہ ARM64 پر اسٹورز اور لوڈز کی دوبارہ ترتیب کی وجہ سے بیداریاں ضائع نہ ہوں۔ ورکر تھریڈ آپریشن کا panic پکڑ کر خرابی والی تکمیل شائع کرتا ہے، تاکہ رنگ سلاٹ مستقل طور پر ضائع نہ ہو۔
- `MacDriver`، `FsDriver` کو اِپلائے کرتا ہے: `direct_supported`، `file_open`، `file_read_at`، `file_write_at`، `file_sync`، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، ڈیفالٹ `file_drop`، اور `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`۔
- Darwin میں `O_DIRECT` نہیں ہے، `direct_supported` سچ لوٹاتا ہے، اور کھولتے وقت `F_NOCACHE` سے اس ڈیسکریپٹر کا unified buffer cache بند کر دیا جاتا ہے، اس اشارے کی مسترد ہونے پر کھولنا ناکام ہو جاتا ہے؛ `no_cache` صرف بہترین کوشش کے طور پر کیشے بند کرتا ہے۔ عام پڑھنے اور لکھنے کے کام بالترتیب `pread` اور `pwrite` کے ذریعے ورکر تھریڈز کو دیے جاتے ہیں، اور ایک بار کی لمبائی `i32::MAX` سے زیادہ نہیں ہوتی؛ `O_APPEND` والے ہینڈلز کے لیے `write` استعمال ہوتا ہے، کیونکہ XNU، `pwrite` پر append semantics ضائع کر دیتا ہے۔
- `file_sync` میں `SyncMode::Data` اور `SyncMode::Barrier` کے لیے `F_BARRIERFSYNC`، جب کہ `SyncMode::Full` کے لیے `F_FULLFSYNC` استعمال ہوتا ہے؛ والیوم متعلقہ کمانڈ کی حمایت نہ کرے تو `fsync` پر فال بیک کیا جاتا ہے۔ `fs_sync_dir` ڈائریکٹری کو `O_DIRECTORY` کے ساتھ کھولنے کے بعد `F_FULLFSYNC` چلاتا ہے۔
- `file_alloc`، `F_PREALLOCATE` اور `F_PEOFPOSMODE` کے ذریعے ہدف کے اختتام تک جگہ مخصوص کرتا ہے، پہلے مسلسل مختص کاری کی شرط رکھتا ہے، ناکامی پر یہ شرط ہٹا کر دوبارہ کوشش کرتا ہے؛ `file_advise`، `F_RDAHEAD` سے ترتیب وار پیشگی پڑھائی آن یا آف کرتا ہے، اور `Advise::DontNeed` براہِ راست واپس آ جاتا ہے۔

### غیر macOS کراس بلڈز

غیر macOS اہداف کے لیے ڈرائیور، نیٹ ورکنگ اور فائل ماڈیولز کمپائل نہیں کیے جاتے، صرف `MacError` اور `From<MacError> for io::Error` برآمد کیے جاتے ہیں، اور `platform` ماڈیول بھی موجود نہیں ہوتا۔ اس لیے اعلیٰ سطحی ورک اسپیس Linux، Windows اور دیگر ماحول میں کراس پلیٹ فارم کمپائلیشن اور جانچ مکمل کر سکتا ہے۔
