[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

باکئەندی macOS بۆ کاتی ڕاکردنی hio، کە بە شێوەیەکی ڕاستەوخۆ لەسەر بنەمای ڕووکاری `kevent64`ـی `kqueue` جێبەجێکراوە، بۆ لوولەی جێبەجێکردنی تاک‌ناوک، بەڕێوەبردنی تۆپۆلۆجی و کوالێتی خزمەتگوزاری، خەبەرکردنەوەی نێوان تێڵەکان، کاشی ئامادەبوونی سۆکێت، TCP و UDP و سۆکێتە دۆمەینەکانی Unix و حەوزەی فایلی بەپێی داواکاری دەستپێدەکرێت دابین دەکات.

macOS `eventfd`ـی نییە و ناتوانێت پێشکەشکردنی ناهەمکات بۆ سۆکێتەکانیش دەستپێبکات. `hio_mac` لوولەکە بە وەسفکەرێکی `kqueue` دەگرێتە ئەستۆ؛ پێشکەشکردن و کۆکردنەوە و خەبەرکردنەوە هەموو لە هەمان ڕێڕەودا کۆدەبنەوە؛ فایلە ئاساییەکان ناتوانرێت بە `kqueue` بخەنە جوڵاوە، بۆیە دەسپێردنە تێڵەکانی حەوزەی فایلی کە بەپێی داواکاری دەستپێدەکرێت.

## تایبەتمەندیە سەرەکییەکان

- لۆپی ڕویدانی ڕووماژەیەکی تاک: پەسندکردن، کۆکردنەوە و هەستارکردن هەموو بە `kqueue`یەکی هاوبێش کار دەکەن؛ گۆڕانکارییەکان بە گروپی 128 بۆ کەرێنلەسەری دەنێردرێن و `EV_ERROR` بەڕووماژە دەکرێت، سنووری ژمارەی ڕویدان هەروەها 128ە.
- ئامادەبوونی هەستیار بە لێواری ڕووداو: لە یەکەمین جاری وەرگرتندا، `EVFILT_READ` و `EVFILT_WRITE` (`EV_CLEAR`) بە کاتی کاش دەکرێن و لەگەڵ خولی داهاتووی `submit_wait` تۆمارکردنیان بە کۆمەڵ پێشکەش دەکرێت؛ لە دۆخی جێگیردا، ناردن و وەرگرتن چیتر هیچ گۆڕانکارییەک پێشکەش ناکەن؛ هەر سۆکێتێک بە ڕاستەوخۆ پەیوەندی بە کاشی تاک‌ناوکی `Rc<SockReady>`ـەوە هەیە و ڕێڕەوی گەرم بەبێ قوفڵە.
- هەستارکردنی نێوان تڕێدەکان: `MacWake` نیشانەی ڕووناکییەکی هاوبێش و `EVFILT_USER`ی تۆمارکراو دەگرێتەوە؛ کاتێک لۆپی ئامانج ڕاگرتووە تەنها نیشانەکە دەگۆڕێت، تەنیا کاتێک ئامانج نیشتەجێ یان دێت بێت نیشتەجێ بێتە ناو کەرێنلەسەری بە `NOTE_TRIGGER`.
- جێگیرکردنی کوالیتی خزمەتگوزاری: `MacTopo` هێزی کاریگەری و هێزی کارای لە `hw.perflevel*` بڵاودەبەخوڕێتەوە، لە کاتی جێگیرکردندا پۆلی کوالیتی خزمەتگوزاریی `pthread` دێتە دیاریکردن، و هەمانگۆیەری کاشی Mach زیاد دەکرێت.
- حەوزەی دیسکی ئیختیاری: `FsPool` لە یەکەمین کرداری فایلدا دەستپێدەکرێت و تێڵە کرێکارەکان بە `QOS_CLASS_USER_INITIATED` لە ناوکە توانا بەرزەکاندا دەمێننەوە، بۆ ئەوەی تەقینەوە هەمکاتەکان نەچنە بەر تێچوونی دواکەوتنی خەبەرکردنەوەی نێوان کڵاستەرەکان؛ ناوک و تێڵە کرێکارەکان لە ڕێگەی دوو بازنەی تاک‌بەرهەمهێنەر-تاک‌وەرگری هاوستوونی 128 بایتەوە پەیوەندی دەکەن و شوێنەکانی بازنەکە تەنها لە یەک هێڵی کاشدا سنووردارکراون (`FsOp` ≤ 48 بایت، `SubJob` و `DoneJob` ≤ 64 بایت)، سندوقە بێکارەکانی `OpenPath` و `IovSet` بۆ حەوزەکە دەگەڕێندرێنەوە و دووبارە بەکاردێن.
- تێکشکاندنی هەمکات: `Drop`ـی `MacFile` و `MacSock` بە ڕاستەوخۆ لە ڕێگەی `file_drop` / `sock_drop`ـی بنەڕەتەوە، وەسفکەرەکان و تۆمارەکانی ئامادەبوون لە تێڵی بانگکەرەوە ئازاد دەکات، هیچ ئەرکێک دابەش ناکات و پشت بە کارکردنی لوولەکەش نابەستێت.
- تایبەتمەندییە سەربەخۆکان: `net`، `tcp`، `udp`، `uds`، `fs` هەر یەک بە ڕێکخستنەکی سەربەخۆ دایە، و ئارەستەییەکانی گونجاو بەپێی داواکاری دەنێردرێن.

## ڕێکخستنی تایبەتمەندی

| ناوی تایبەتمەندی | بە هاوسەنگی کرایەوە | توانا نوێیەکان |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| تایبەتمەندی بەتاڵی بنەڕەتی | نەما | `MacPlatform`، `MacDriver`، `MacWake`، `MacTopo`، `MacClock`، `mono_now_ns`، `AuxDrain`، `MacError` |
| `net`      | نەما | `UnboundSock`، `MacSock`، `MacBufPool`، `MacManagedBuf`، خشتەی ئامادەبوونی سۆکێت |
| `tcp`      | `net`    | جێبەجێکردنی `TcpDriver`، پەیوەندیکردنی `connectx`، ناردن و وەرگرتنی ڤێکتۆری، وەرگرتنی پاکێت بە چاودێری بەپێی ڕایگەیاندنی `kevent64_s::data` |
| `udp`      | `net`    | جێبەجێکردنی `UdpDriver`، ناردن و وەرگرتنی 64 پاکێت بەبۆمەل، ناردن و وەرگرتنی ECN، پشکنینی نۆرەی سۆکێتی پەیوەست |
| `uds`      | `net`    | `UdsDriver`، `UdsHandlePassDriver` (هەڵگرتنی ئاتۆمی چەند هاندلێک بە `SCM_RIGHTS`) |
| `fs`       | نەما | `MacFile`، `FsOp`، `FsPool`، هەموو فایڵە ئەسنکڕۆنییەکان و `FsExtDriver`، `FsBulkDirDriver` (فایلی هەموو-دێرێک بە `getattrlistbulk`) |
| `watch`    | نەما | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/پیپ) و `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | نەما | `ShmDriver` و `MacShm` (`shm_open` + `mmap`) |
| `proc`     | نەما | `ProcSpawnDriver` (میراتی لیستەی سپی بە `posix_spawnp`، `Suspend`/`Resume`/`Kill`) |
| `tty`      | نەما | `TtyDriver` و `MacRawGuard` |
| `signal`   | نەما | `SignalDriver` و `MacSignal` (`EVFILT_SIGNAL`) |

کاتێک `fs` و `tcp` ھەردووکیان دەکرێنەوە، `MacDriver` هەروەها `SendFileDriver` جێبەجێ دەکات، بە `sendfile`ی Darwin ناوچەی فایلی بۆ سۆکێت دەنێرێت.

## ڕێکخستنی فایلەکان

- `src/lib.rs`: ڕێکخستنی مۆدوولەکان، ڕێکخستنی تایبەتمەندی و دەرکردنی ئاشکرای ڕەگی crate.
- `src/error.rs`: `MacError` و گۆڕینەوە بۆ `io::Error`.
- `src/topo.rs`: بڵاوکردنەوەی توپۆلۆژیای `MacTopo` و جێگیرکردنی کوالیتی خزمەتگوزاری، `MacClock`، `mono_now_ns`.
- `src/wake.rs`: نیشانەی ڕووناکییەکی هاوبێش و جێبەجێکردنی هەستارکردنی `EVFILT_USER` وەک `MacWake`.
- `src/kqueue.rs`: `MacPlatform`، `MacDriver`، `AuxDrain` و لۆپی ڕویدانی `kevent64`.
- `src/net.rs`: `UnboundSock`، `MacSock`، `MacBufPool`، `MacManagedBuf`، کۆدکردنەوەی ناونیشانی سۆکێتەکان و چاوەڕوانی ئامادەیی.
- `src/tcp.rs`: `TcpDriver`، بەستنەوەی `connectx`، کەردن و ناردنی ڤێکتۆر، وەرگرتنی بەڕێوەدراو و `sendfile`.
- `src/udp.rs`: `UdpDriver`، `MsghdrX`، کارگێڕانی گروپی `recvmsg_x`/`sendmsg_x` و گەڕانەوەی پاکێج بە پاکێج.
- `src/uds.rs`: `UdsDriver`، کۆدکردنەوەی ناونیشانی دۆمەینی Unix و گەڕاندنەوەی ڕێڕەوەی کۆن.
- `src/fs_pool.rs`: `FsPool`، ژەنگی یەک دروستکەر-یەک کەرتکەر، `FsOp`، `FsFuture`، `FsOutcome`.
- `src/fs.rs`: `MacFile`، `FsDriver` و `SendFileDriver`.
- `examples/wake_cancel.rs`: نموونەی هەستارکردنی نێوان تڕێدەکان، خاڵیکردنەوەی یارمەتیدەر، پەسندکردنی ڕاکێشان و گەڕاندنەوەی بەتاڵ.

## بەکارهێنان و ڕووکار

نموونەی تەواو و جێبەجێکراوی خوارەوە بۆ `examples/wake_cancel.rs`ە:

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

### ڕەگەزی بنەڕەتی و هەستارکردنی نێوان تڕێدەکان

- `MacPlatform` `Platform` جێبەجێ دەکات، `probe_topo` `MacTopo` دەگەڕێنێتەوە، `new_driver` `Rc<MacDriver>`ی بەستنراو بە تڕێدی ئێستا دروست دەکات و `MacWake`ی کە دەکرێت نێوان تڕێدەکان بگەڕێتەوە. `MacDriver::new` بە هەمان شێوە بەکاردێت.
- `MacDriver` `IoDriver` جێبەجێ دەکات، `flush_submit`، `submit_wait`، `reclaim_idle` و `local_wake` پیشانی دەدات. `submit_wait(None)` چاوەڕوو دەکات تا تەواوبوون، هەستارکردن یان سیگناڵ، `Some(d)` ڕەوشی چاوەڕوانی دیاری دەکات؛ ڕەوایی زۆرتر لە `i32::MAX` چرکە دەبڕدرێت.
- `MacDriver` هەروەها `cfg`، `kq_fd`، `wake_event_cnt`، `pending_change_cnt` و `register_aux_drain` هەیە. لە کاتی کردنەوەی `net`، `ready_live_cnt` و `ready_seg_cnt` پیشان دەدات؛ لە کاتی کردنەوەی `fs`، `fs_pool_started` و `fs_pool` پیشان دەدات.
- `AuxDrain::drain` ژمارەی ئەنقەستەکانی کارگێڕکراو لەم خولە دەگەڕێنێتەوە. `submit_wait` پێش نیشتەجێبوون و دوای گەڕانەوە، چرای تۆمارکراوەکان خاڵی دەکات، بۆیە ئەنقەستەکانی لۆپی ناوەندی چاوەڕوانی تاییمەر ناکات، ئەنقەستەکانی تڕێدەکانی تر لەگەڵ هەستارکردنەوە دەگەن.
- `MacWake` `RemoteWake` جێبەجێ دەکات، `wake` لە هەر تڕێدێکدا دەکرێتەوە. دوای داخستنی دەستکە، ڕاوێژکردن بۆ کرداری بەتاڵ دەبێت؛ کاتێک لۆپی ئامانج لە کاردا تەنها نیشانەی هاوبێش دەگیرێتەوە، تەنیا کاتێک ئامانج بەتاڵە `EVFILT_USER` هەڵدەگیرێت.

### دۆزینەوەی توپۆلۆژیا و کاتژمێر

- `MacTopo` `Topology` جێبەجێ دەکات، `hw.nperflevels` و `hw.perflevel{level}.logicalcpu`، `hw.perflevel{level}.physicalcpu` دەخوێنێتەوە، ئاستی سifir وەک هێزی کاریگەری، و ماوەکە وەک هێزی کارای دیاری دەکات؛ لە کاتی نەبوونی ئەم درەختە گەڕانەوە بۆ `hw.logicalcpu`، `hw.ncpu` و `hw.physicalcpu`.
- `pin_current` بەپێی جۆری هێز `QOS_CLASS_USER_INTERACTIVE` یان `QOS_CLASS_UTILITY` دیاری دەکات، و بە `thread_affinity_policy` نیشانەی هاوسەنگی کاشی نووسدەکات؛ `pin_verify` پڕۆتۆکۆڵی هاوسەنگی دەخوێنێتەوە، کاتێک کەرێنلەسەر پشکنین پشتگیری ناکات، نیشانەی کوالیتی خزمەتگوزاریی تڕێدی ئێستا بەکار دەهێنێت.
- `MacClock` `Clock` جێبەجێ دەکات، `now_ns` و `mono_now_ns` هەردووکیان `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` دەخوێننەوە. ئەم کاتژمێرە لەلایەن commpage پیشان دەدراوە، گرتنەوەی نموونە بۆ ڕاوێژکردنی سیستەم نایە، و لە تەماڵی ژیانی پرۆسەکە یەکدەستە دەمێنێتەوە.
- مۆدوولی `platform` تەنها لە گونجاوکردنی macOS دەبێت، `IS_NATIVE` هەمیشە ڕاستە.

### سۆکێتی گشتی و ڕووماژە

پێویستە تایبەتمەندی `net` بکرێتەوە.

- `UnboundSock` ڕووماژەی نەبەستنراو هەڵدەگرێت، `AsRawFd` و `AsFd` جێبەجێ دەکات، بە `domain` و `sock_type` دەکرێت خەڵاتی پرۆتۆکۆڵ و جۆر ببینرێت، و لە نێوان لۆپەکان بە بەها گواستدەوترێتەوە.
- `MacSock` سۆکێتێکە کە لۆپەکە دایگرتووە، `raw_fd`، `domain`، `sock_type` و `AsRawFd` پیشانی دەدات. ئەم جۆرە ناکرێت نێوان تڕێدەکان بگەڕێتەوە، لە کاتی بڕیکردندا جێگەی ئامادەیی دەگەڕێنێتەوە.
- `MacBufPool` `buf_cap`، `buf_len`، `live_block_cnt`، `total_arena_cnt` و `mapped_byte_cnt` پیشانی دەدات؛ `MacManagedBuf` `len`، `cap`، `is_empty`، `class`، `as_slice` پیشانی دەدات، و `Deref<[u8]>`، `AsRef<[u8]>`، `IoBuf`، `IoBufMut` و `SetLen` جێبەجێ دەکات.
- `MacDriver` `NetDriver` جێبەجێ دەکات و `sock_open` و `sock_adopt` و `sock_from_std_tcp` و `sock_from_std_udp` و `buf_pool_new` و `sock_close` و `sock_drop`ـی بنەڕەت دابین دەکات. هەموو وەسفکەرە نوێیەکان بە شێوەی نا-بلۆککەر دادەنرێن و `FD_CLOEXEC` و `SO_NOSIGPIPE`ـیشیان بۆ چالاک دەکرێت و، بەپێی `SockCfg`، بەکارهێنانەوەی ناونیشان و `TCP_NODELAY` و بافەرەکانی ناردن و وەرگرتن و `IPV6_V6ONLY` جێبەجێ دەکرێت.
- کۆدکردنەوەی ناونیشان لە `sin_len` یان `sin6_len` نووسدەکرێتەوە؛ لە کاتی دیکۆدکردندا سەرەتا پشکنین دەکرێت کە درێژی بۆ دواکەوتنی خەڵات و گۆڕاوی بەرپێوی بەس بێت، پاشان فیلدەکان دەخرێنەوە.

### گواستنەوەی TCP و ناردنی فایل

- دوای کردنەوەی تایبەتمەندی `tcp`، `MacDriver` `TcpDriver` جێبەجێ دەکات: `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` و `tcp_shutdown`.
- `tcp_connect_with` سەرەتا `connectx` ڕاوێژ دەکات و یەکەم پاکێج لەگەڵ SYN دەنێرێت؛ کاتێک کەرێنلەسەر ئەم ڕاوێژە ڕەتی دەکاتەوە، گەڕانەوە بۆ `connect`ی ئاسایی پلەس ناردن. دوای تەواوبوونی بەستنەوەی نەدۆناو، `SO_ERROR` جیاوازی ڕازیبوون و ڕەتکردنەوە دەکات.
- کەردن و ناردنی ڤێکتۆر `readv` و `writev` بەکاردەهێنن؛ 16 یان کەمتر `iovec` لەسەر stack دانراون، زۆرتر لەوە بۆ heap گواستدەوێن و لەسەر `IOV_MAX` سنووردارن. `tcp_send_zc` لە Darwin ڕێگای کۆپی سفر نییە، وەک `tcp_send`ە.
- `tcp_recv_managed` نیشانەی بایتەکانی ڕویدانی ئامادەیی دەخوێنێتەوە، لە کاتی پێویستیدا بە `FIONREAD` و یەک `MSG_PEEK` دووبارەپشکنین دەکات، پاشان بەپێی نیشانە بچووکترین قۆناغی هۆڵ دەگرێت؛ کاتێک نیشانە نەگونجاو بێت قۆناغەکان دەگەڕێنێتەوە و دووبارە نیشتەجێ دەبێت.
- کاتێک `fs` و `tcp` ھەردووکیان دەکرێنەوە، `MacDriver::send_file_fd` و `SendFileDriver::send_file_raw` بە `sendfile` ناوچەی فایلی دەگوازێنەوە. کەرێنلەسەر لە کاتی `EAGAIN` یان ڕاگرتن بە سیگناڵ هەروەها ژمارەی بایتەکانی پێشکەوتووی دەنووسێت، لۆپکە بەپێی ئەمە ڕووماوەی دەپێشەوەتێنێت؛ داواکاری درێژی سفر پێش ڕاوێژ ڕاستەوخۆ دەگەڕێتەوە.

### کارگێڕانی گروپی UDP و ECN

پێویستە تایبەتمەندی `udp` بکرێتەوە.

- `MacDriver` `UdpDriver` جێبەجێ دەکات، لەخۆدەگرێت: ڕێکخستنی هاوکاتی (`udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`)، کەردن و ناردنی پاکێجە تاکە و گروپی نەدۆناو (`udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch`، `udp_send_gso`) و ڕێگای خێرای نە-تێکەڵ (`try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch`، `try_send_gso`).
- سنووری هەر گروپێک 64 datagramە. `recvmsg_x` و `sendmsg_x` بە `dlsym(RTLD_DEFAULT, ...)` لە یەکەم بەکارهێناندا دەنێردرێنەوە و بەپێی پرۆسە کاش کەدەکرێن؛ کاتێک نیشانە نەبوو یان `ENOSYS`، `ENOTSUP`، `EOPNOTSUPP` دەگەڕێنێتەوە، گەڕانەوەی پاکێج بە پاکێج بۆ `recvmsg` و `sendmsg`. لە گونجاوکردنی دڵکەوینیدا، دینامکردنی `HIO_MAC_UDP_NO_MSG_X` دەتوانێت ڕێگای گەڕانەوەی ڕادەست بکات.
- `MsghdrX` بەپێی `struct msghdr_x`ی XNU دیاری کراوە، جێگیرکردنی کاتی کۆمپایل نیشانە هەر فیلدێکی `msghdr`ی ئاشکرا و گۆڕانکاری گشتی، هاوسەنگی و جۆری گشتی بۆ ئەو سێکترە دێتە زەب.
- لای وەرگرتن بە `IP_RECVTOS` یان `IPV6_RECVTCLASS` پۆلی جاریایی هەر پاکێجێک دەخوێنێتەوە، دوو بیتی نزمینە وەک خاڵی کۆدی ECN دەگرێت؛ `set_tos_ecn` بە ڕادەست `IP_TOS` و `IPV6_TCLASS` دەنووسێت.
- ناردنی گروپی سۆکێتی بەستراوە سەرەتا بە `getpeername` هەژاریی دژبەند دەخوێنێتەوە و پاکێج بە پاکێج بڕیکاردەکات، لە کاتی نەگونجاویدا `EISCONN` ڕاپۆرت دەکات، بۆ ئەوەی `sendmsg_x` لە ڕێگای خێرای بەستنەوەدا بە بێ ئاگاداری نیشانەی ئامانج ڕەت نەکاتەوە.
- `set_gro` داواکاری وەردەگرێت بەڵام تێکەڵکردن جێبەجێ ناکات، `gso_max_seg` 1 دەگەڕێنێتەوە؛ `udp_send_gso` هەر قسەگە وەک datagramی سەربەخۆ بۆ ڕاوێژکردنی گروپی دەنێرێت.

### سۆکێتی دۆمەینی Unix

پێویستە تایبەتمەندی `uds` بکرێتەوە.

- `MacDriver` `UdsDriver` جێبەجێ دەکات، `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send` و `uds_shutdown` پیشانی دەدات.
- ڕێڕەوە دەبێت ڕێڕەوەی فایل سستەمی نەتاڵ بێت: ناوی سترۆکراو کە یەکەم بایتی NULە ڕەت دەکرێتەوە، NULی ناوەکی و درێژی ڕێڕەوە لەگەڵ NULی کۆتایی گونجاو لە `sun_path` نەماوە هەمان هەڵە دەگەڕێنێتەوە؛ لە کاتی کۆدکردنەوەدا `sun_len` نووسدەکرێتەوە، درێژی خەڵات، ڕێڕەوە و NULی کۆتایی دەگرێتەوە.
- `uds_bind` لە کاتی `EADDRINUSE` بە datagramی پشکنین ڕاستەوخۆ بۆ ڕێڕەوەکە بەس دەکات: تەنها ئەو نوسینە کۆنەیە کە هێشتا فایلێکی سۆکێتە و `ECONNREFUSED` دەگەڕێنێتەوە، دواتر دەسڕدرێت و دووبارە ڕوودەخرێتەوە، گوێگرە چالاکەکان، فایلە ئاساییەکان، فۆڵدەرەکان و لینکی سترۆکەکان وەک خۆی دەمێننەوە.

### کردارەکانی فایل و هۆڵی دیسک

پێویستە تایبەتمەندی `fs` بکرێتەوە.

- `MacFile` `raw_fd`، `AsRawFd` و `Debug` پیشانی دەدات. ڕووماژە بە `Rc<OwnedFd>` پاشەکەوت دەکرێت، کردارە لە ڕێگایەکاندا کۆپی خۆیان هەڵدەگرن، دوای هەڵوەشاندنەوەی future و لابردنی دەستکە، هێشتا لەلایەن دوایین هەڵگریەوە دەخوڕدرێتەوە.
- `FsPool` بە `MacDriver::fs_pool` بەپێی داواکاری دەست پێدەکات. `submit` `FsFuture` دەگەڕێنێتەوە، `submit_batch` `Vec<FsFuture<R>>` بە ڕیزخستن بۆ ئێستای ڕووماژە دەگەڕێنێتەوە، دەرکەوتنی هەموو `(FsOutcome, R)`ە؛ `live_slot_cnt`، `in_flight_cnt`، `skipped_cancel_cnt` و `worker_qos` بۆ وێنەکێشی.
- `FsOp` `nop` و `callback` پیشانی دەدات، هەروەها دروستکەری نە-سەلامەتی `read_at` و `write_at` کە پێویستە کاربەری ڕووماژە دڵنیابوونی ژیانی ڕووماژە و ڕووماژەی ڕووماژە دەرخێت. کاتێک future زوو لابردرا، بە نیشانەی هەڵوەشاندنەوەی ژەنگی ژەنگ ڕاستەوخۆ دەکرێتەوە، بارگەی هەڵوەشێندراو لەتەکڵ ڕووماژەکە دەوەستێت، لۆپی ناوەندی لە کاتی خاڵیکردنەوەی ڕویدانی تەواوبوونی دەخاتە ئازادی.
- لە نێوان لۆپی ناوەندی و تڕێدی کارگێریکە دوو ژەنگی 256 جێگای یەک دروستکەر-یەک کەرتکەر هەیە، هەر دوو ئامارێک یەک ڕووماژەی کاشی 128 بایتی لەخۆدەگرێت؛ تڕێدی کارگێریکە پێش نیشتەجێبوون و لۆپی ناوەندی پێش دڵکەوتنی زەنگ، هەردووکیان `SeqCst` دەبڕن، بۆ ئەوەی لەسەر ARM64 ڕیزکردنەوەی نووسین و خوێندنەوە ڕەت نەکاتەوە هەستارکردن. تڕێدی کارگێریکە panicی کردار دەگرێتەوە و تەواوبوونی هەڵە بڵاو دەکاتەوە، بۆ ئەوەی ژەنگەکان هەمیشە ڕەت نەکەن.
- `MacDriver` `FsDriver` جێبەجێ دەکات: `direct_supported` و `file_open` و `file_read_at` و `file_write_at` و `file_sync` و `file_set_len` و `file_alloc` و `file_advise` و `file_stat` و `file_close` و `file_drop`ـی بنەڕەت، هەروەها `fs_stat` و `fs_mkdir` و `fs_mkdir_all` و `fs_unlink` و `fs_rmdir` و `fs_rename` و `fs_sync_dir` و `fs_read_dir`.
- Darwin `O_DIRECT` نییە، `direct_supported` ڕاست دەگەڕێنێتەوە، لە کاتی کردنەوەدا بە `F_NOCACHE` کاشی ڕووماژەی یەکدەستەمی ڕووماژەکە دادەخرێت، ڕەتکردنەوەی ئەم نیشانەیە کردنەوە هەڵدەخاتە خوارەوە؛ `no_cache` تەنها بە توانای خۆی کاشی دادەخات. خوێندنەوە و نووسینی ئاسایی بە ڕادەست بە `pread` و `pwrite` بۆ تڕێدی کارگێریکە دەنێردرێن، درێژی تاکە ڕاوێژ لەسەر `i32::MAX` نییە؛ دەستکەکانی `O_APPEND` بە `write` گۆڕدەکرێن، چونکە XNU لەسەر `pwrite` ڕەخنەی زەدەکردن ڕەتدەکاتەوە.
- `SyncMode::Data` و `SyncMode::Barrier`ی `file_sync` بە `F_BARRIERFSYNC` دەڕۆن، `SyncMode::Full` بە `F_FULLFSYNC` دەڕۆت؛ کاتێک ڕووماژەکە فەرمانی گونجاو پشتگیری ناکات، گەڕانەوە بۆ `fsync`. `fs_sync_dir` دوای کردنەوەی فۆڵدەر بە `O_DIRECTORY`، `F_FULLFSYNC` جێبەجێ دەکات.
- `file_alloc` بە `F_PREALLOCATE` و `F_PEOFPOSMODE` بەردەستی بۆ کۆتایی ئامانج، سەرەتا پێویستی بەردەوامی هەیە، دوای شکست، بەردەوامی لابردن و دووبارە هەوڵدان؛ `file_advise` بە `F_RDAHEAD` خوێندنەوەی پێش-ڕیز خاڵی دەکات، `Advise::DontNeed` ڕاستەوخۆ دەگەڕێتەوە.

### گونجاوکردنی کرۆسی نە macOS

لە ئامانجە نە macOSەکاندا ڕەگەز، تۆڕ و مۆدوولی فایل کۆمپایل ناکرێن، تەنها `MacError` و `From<MacError> for io::Error` دەردەکرێن، مۆدوولی `platform` هەروەها نییە. کارگێریکی سەرهەڵکێشە دەتوانێت لە ژوورەکانی Linux، Windows و هتد ڕاستەوخۆ کۆمپایل و پشکنینی نێوان پلاتفۆرەکان تەواو بکات.
