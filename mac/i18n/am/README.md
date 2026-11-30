[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

የhio ሪዋይም የmacOS ኋላ ገጽ፣ በቀጥታ በ`kqueue` የ`kevent64` መተግበሪያ ላይ የተገነባ፤ ለገለልተኛ ኮር የስራ ዙሪያ ቶፖሎጂ እና የአገልግሎት ጥራት አስተዳደር፣ በተጣመሩ ዘፈቃዎች መፈተን፣ የቶቆፍ ቅጥያ ካሽ፣ TCP፣ UDP፣ የUnix ወረፋ ቶቆፎች እና በፍላጎት የሚነሳ የፋይል ጣቢያ ይሰጣል

macOS `eventfd` የላይ ስሪት የለውም፣ ለቶቆፎች ያለመጠበቅ ጥያቄ ማስገባትም አይችል። `hio_mac` ዙሪያውን በአንድ `kqueue` መገለጫ ያሳድጋል፤ መግባት፣ ውጤት ማግኘት እና መፈተን ሁሉ ወደ አንድ መንገድ ይገባሉ፤ አቀራረባዊ ፋይሎች በ`kqueue` አይንቀሳቀሱ፣ ወደ በፍላጎት የሚነሱ የፋይል ጣቢያ ዘፈቃዎች ይሰጣሉ

## መሠረታዊ ባህሪያት

- ሁፃ ዲስክሪፕተር የፍጥን ግብጻት፤ ግብጻት፣ ማግኘት እና መቀባበብ ሁሉም አንድ `kqueue` ይጋራሉ፤ ለውጦች በ 128 ርብሻዎች ወደ ከርኔል ይሰጣሉ እና `EV_ERROR` መልስ ይነባል፣ የፍጥን ርብሻ ላይ-ገደብም 128 ነው።
- የጫፍ ተነሳሽ ቅጥያ፡ በመጀመሪያ ማረጋገጥ ጊዜ `EVFILT_READ` እና `EVFILT_WRITE` (`EV_CLEAR`) በእጥፍ ይቆማሉ፣ በቀጣይ የ`submit_wait` ዙሪያ በጥረት መግቢያ ይመዝገባሉ፤ በረጅም ጊዜ ውስጥ የመላኪያ/የተቀባይ ሂደት ለውጥ ማስገባት አይሳራም፤ ማንኛውም ቶቆፍ በቀጥታ በ`Rc<SockReady>` ገለልተኛ ኮር ካሽ ጋር ይገናኛል፣ ቁጥቃ ጊዜ መንገድ ያለሕጹፍ ነው
- በገጾች መካከል መቀባበብ፤ `MacWake` ጋራ መቀባበብ ምልክትን እና የተመዘገበ `EVFILT_USER` ይይዛል፤ ግብጻቱ ሲሥራ ምልክቱ ብቻ ይቀያየራል፣ ግብጻቱ ሲተኛ ወይም ሲያደብቅ `NOTE_TRIGGER` በከርኔሉ ውስጥ ይገባል።
- የግብር ጥራት ምስክር፤ `MacTopo` ከ `hw.perflevel*` የፍጥን ኮሮችን እና የኢፊሸን ኮሮችን ይገላታል፣ ምስክር ጊዜ `pthread` የግብር ጥራት ክፍል ይገልጻል፣ Mach ካሽ ፍጥን-መስመርንም ያቀርባል።
- አማራጭ የዲስክ ጣቢያ፡ `FsPool` በመጀመሪያ የፋይል እርምጃ ጊዜ ይነሳል፣ የስራ ዘፈቃዎች በ`QOS_CLASS_USER_INITIATED` በፍጥነት ኮሮች ላይ ይኖራሉ፣ የተመጣጠነ ውጥረት የወረፋ መፈተን ጥዋት እንዳይከፍሉ ያድጋሉ፤ ማከረኛውና የስራ ዘፈቃዎች በሁለት 128 ባይት ተመሳሳይ የአንድ አቅርቦታችን/አንድ ወጥታችን ዘይቤ ይገናኛሉ፣ ዘይቤ ሕጃ በአንድ የካሽ ረድፍ ይገደባል (`FsOp` ≤ 48 ባይት፣ `SubJob` እና `DoneJob` ≤ 64 ባይት)፣ ነፃ `OpenPath` እና `IovSet` ሳጥኖች ወደ ጣቢያ ተመልሰው ይጠቀሙ
- የተመጣጠነ መበስበስ፡ የ`MacFile` እና `MacSock` `Drop` በቀጥታ በጥሬ `file_drop` / `sock_drop` በሚሞክር ዘፈቃ መገለጫዎችን እና ቅጥያ መዝገብ ይልቀቃል፣ ስራ አያከፋፍል፣ ለዙሪያ ሥራም አይተላሳፋ
- ዕጋጋ-ነጻ ባህሪ ሁከሎች፤ `net`፣ `tcp`፣ `udp`፣ `uds`፣ `fs` ሁሉም በራሳቸው ይገደባሉ፣ በፍጥን-መጀመሪያ ተግባራዊነቶች ይሳታፋሉ።

## ባህሪ ግባ-ገዢ

| የባህሪ ስም     | ተከታትከተ የሚጠገን | አዳዲስ ችሎታዎች                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| በነፃነት ባዶ ልጥፍ | የለም       | `MacPlatform`፣ `MacDriver`፣ `MacWake`፣ `MacTopo`፣ `MacClock`፣ `mono_now_ns`፣ `AuxDrain`፣ `MacError`  |
| `net`      | የለም       | `UnboundSock`፣ `MacSock`፣ `MacBufPool`፣ `MacManagedBuf`፣ የሶኬት ዝግጅት ሰንጠረዥ                                |
| `tcp`      | `net`    | `TcpDriver` ምህናት፣ `connectx` ግንኙነት ፍጠር፣ ቫክተር ላኪያ/ቀበላ፣ በ `kevent64_s::data` መመሪያ መሠረት ጠብቃ የቀበላ ጥቅሎች                    |
| `udp`      | `net`    | `UdpDriver` ምህናት፣ 64 ጥቅል ጊዜያዊ ላኪያ/ቀበላ፣ ECN ላኪያ/ቀበላ፣ የተገናኘ ሶኬት የመድረሻ ግብ ማረጋገጫ                                        |
| `uds`      | `net`    | `UdsDriver`፣ `UdsHandlePassDriver` (የ `SCM_RIGHTS` ብዙ ህንጻዎችን በአቶም ልውጥ)                                    |
| `fs`       | የለም       | `MacFile`፣ `FsOp`፣ `FsPool`፣ ሙሉ ወረቀታዊ ፋይል ከ `FsExtDriver`፣ `FsBulkDirDriver` (`getattrlistbulk`)    |
| `watch`    | የለም       | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/ፓይፕ) ከ `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | የለም       | `ShmDriver` ከ `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | የለም       | `ProcSpawnDriver` (የ `posix_spawnp` ቀዳሚ ዝርዝር ገደብ፣ `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | የለም       | `TtyDriver` ከ `MacRawGuard`                                                                         |
| `signal`   | የለም       | `SignalDriver` ከ `MacSignal` (`EVFILT_SIGNAL`)                                                     |

`fs` እና `tcp` በአንድ ጊዜ ሲገፈቱ፣ `MacDriver` ጣሪ `SendFileDriver` ይገንባል፣ በ Darwin `sendfile` ፋይል ገደብ ወደ ሶጅት ይላካል።

## ፋይል አቀማመጥ

- `src/lib.rs`፤ ሞዱል አቀማመጥ፣ ባህሪ ግባ-ገዢ እና ክሬይት መሠረት ጋራ ወጪ።
- `src/error.rs`፤ `MacError` እና ወደ `io::Error` መለወጥ።
- `src/topo.rs`፤ `MacTopo` ቶፕሎጂ ማንቆጸር፣ የግብር ጥራት ምስክር፣ `MacClock`፣ `mono_now_ns`።
- `src/wake.rs`፤ ጋራ መቀባበብ ምልክት እና `EVFILT_USER` መቀባበብ ግንባታ `MacWake`።
- `src/kqueue.rs`፤ `MacPlatform`፣ `MacDriver`፣ `AuxDrain` እና `kevent64` ሥሪት ግብጻት።
- `src/net.rs`፤ `UnboundSock`፣ `MacSock`፣ `MacBufPool`፣ `MacManagedBuf`፣ ሶጅት አድራሻ መጻጫ እና ግብጻት ጠባብ።
- `src/tcp.rs`፤ `TcpDriver`፣ `connectx` ግንባታ፣ ቬክተር ላም/ወረዳ፣ ሚዛን ግብጻት እና `sendfile`።
- `src/udp.rs`፤ `UdpDriver`፣ `MsghdrX`፣ `recvmsg_x`/`sendmsg_x` ርብሻ-ፍጥን እና ጥቅስ-በ-ጥቅስ መመለስ።
- `src/uds.rs`፤ `UdsDriver`፣ የ Unix ወሰን አድራሻ መጻጫ እና ያረገ መንገድ ማስመልስ።
- `src/fs_pool.rs`፤ `FsPool`፣ የአንድ-ገቢ አንድ-ወጪ ክሮች፣ `FsOp`፣ `FsFuture`፣ `FsOutcome`።
- `src/fs.rs`፤ `MacFile`፣ `FsDriver` እና `SendFileDriver`።
- `examples/wake_cancel.rs`፤ በገጾች መካከል መቀባበብ፣ ማገጃ ማጸፈገፍ፣ ጊዜ-መቆም ግብጻት እና ነፃ ማግኘት ዘርፊ።

## መጠቀም እና ኢንተርፌስ

በታች ባለው ሙሉ ለሥራ የሚችል ዘርፊ `examples/wake_cancel.rs` ይመሰላል፤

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

### መሠረታዊ ግንባታ እና በገጾች መካከል መቀባበብ

- `MacPlatform` `Platform` ይገንባል፣ `probe_topo` `MacTopo` ይመልሳል፣ `new_driver` ለአሁኑ ገጽ የተያያዘ `Rc<MacDriver>` እና በገጾች መካከል ሊላካ `MacWake` ይፍጠራል። `MacDriver::new` እኩል ይጠቀማል።
- `MacDriver` `IoDriver` ይገንባል፣ `flush_submit`፣ `submit_wait`፣ `reclaim_idle` እና `local_wake` ይቀርባል። `submit_wait(None)` ለግብጻት፣ ማቀባበብ ወይም ምልክት ይጠብቃል፣ `Some(d)` ጠባብ ርጅም ይገልጻል፤ ከ `i32::MAX` ሰከንድ በላይ ግብጻት ይቆራል።
- `MacDriver` ጣሪ `cfg`፣ `kq_fd`፣ `wake_event_cnt`፣ `pending_change_cnt` እና `register_aux_drain` አሉት። `net` ሲገፈት `ready_live_cnt`፣ `ready_seg_cnt` ይቀርባል፤ `fs` ሲገፈት `fs_pool_started` እና `fs_pool` ይቀርባል።
- `AuxDrain::drain` በዚህ ዙር የተቀለጠ ቁጥርን ይመልሳል። `submit_wait` ከመተኛ በፊት እና ከመመለስ በኋላ የተመዘገቡን ምንጮች ሁለት ጊዜ ያጸፋል፣ ስለዚህ ግብጻቱ ገጽ የሚግፋ ነገሮች ለጠባብ አይጠበቁም፣ ሌሎች ገጾች የሚግፉ ነገሮች ከማቀባበብ ጋር ይደርሳሉ።
- `MacWake` `RemoteWake` ይገንባል፣ `wake` በማንኛውም ገጽ ሊጠበቅ ይችላል። መሣሪያ ሲዝጋ ጥያቄው ባዶ ይሆናል፤ ግብጻቱ ሲሥራ ምልክቱ ብቻ ይቀያየራል፣ ግብጻቱ ነፃ ሲሆን `EVFILT_USER` ይነቀቃል።

### ቶፕሎጂ ማግኘት እና ሰዓት

- `MacTopo` `Topology` ይገንባል፣ `hw.nperflevels` እና `hw.perflevel{level}.logicalcpu`፣ `hw.perflevel{level}.physicalcpu` ይነባል፤ ደረጃ ዜሮ ግብር-ኮር ተብሎ ይጠራል፣ ሌሎቹ ኢፊሸን-ኮር፤ ይህ ቅጂ ሲጠፋ ወደ `hw.logicalcpu`፣ `hw.ncpu` እና `hw.physicalcpu` ይመለሳል።
- `pin_current` ከኮር ዓይነት ጋር `QOS_CLASS_USER_INTERACTIVE` ወይም `QOS_CLASS_UTILITY` ይገልጻል፣ `thread_affinity_policy` ማረኪያ-ፍጥን-መስመርን ይጽፋል፤ `pin_verify` ፍጥን-መስመርን ይነባል፣ ከርኔሉ ጥያቄን ሲያግዝ ገጹ የግብር ጥራት ምልክት ይጠቀማል።
- `MacClock` `Clock` ይገንባል፣ `now_ns` እና `mono_now_ns` ሁሉም `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` ይነባሉ። ይህ ሰዓት በ commpage ይሰጣል፣ ውሂብ-መሳብ ወደ ሥር-ጥያቄ አይገባም፣ ከፕሮሰስ መኖሪያ-ጊዜ ውስጥ አይደለም ይቆያል።
- `platform` ሞዱል በ macOS ግንባታ ብቻ አለ፣ `IS_NATIVE` ሁልጊዜ ትክክል ነው።

### ጋራ ሶጅቶች እና ቡፎሮች

`net` ባህሪ ግብጻት ያስፈልጋል።

- `UnboundSock` ወደ ማንኛውም ግብጻት ያልተመሠረተ ዲስክሪፕተርን ይሸፍናል፣ `AsRawFd` እና `AsFd` ይገንባል፣ `domain`፣ `sock_type` በፕሮቶኮል ስምዋይ እና ዓይነት ይመለከታሉ፣ በግብጻቶች መካከል በቁጥር ይገዛሉ።
- `MacSock` በግብጻቱ የተሳፈነ ሶጅት ነው፣ `raw_fd`፣ `domain`፣ `sock_type` እና `AsRawFd` ይቀርባል። ይህ ዓይነት በገጾች መካከል አይጓዝም፣ ሲጠፋ ግብጻት ክፍሉን ይመልሳል።
- `MacBufPool` `buf_cap`፣ `buf_len`፣ `live_block_cnt`፣ `total_arena_cnt` እና `mapped_byte_cnt` ይቀርባል፤ `MacManagedBuf` `len`፣ `cap`፣ `is_empty`፣ `class`፣ `as_slice` ይቀርባል፣ `Deref<[u8]>`፣ `AsRef<[u8]>`፣ `IoBuf`፣ `IoBufMut` እና `SetLen` ይገንባል።
- `MacDriver` `NetDriver` ያስፈርጣል፣ `sock_open`፣ `sock_adopt`፣ `sock_from_std_tcp`፣ `sock_from_std_udp`፣ `buf_pool_new`፣ `sock_close` እና ጥሬ `sock_drop` ይሰጣል። አዳዲስ መገለጫዎች በአንድነት ያለመጠበቅ፣ `FD_CLOEXEC` እና `SO_NOSIGPIPE` ይገባሉ፣ በ`SockCfg` መሠረት የአድራሻ ማጠቃለል፣ `TCP_NODELAY`፣ የመላኪያ/የተቀባይ ዋህ እና `IPV6_V6ONLY` ይተገበራሉ
- አድራሻ መጻጫ ወደ `sin_len` ወይም `sin6_len` ይጻፋል፤ ማንቀስጣጅ ጊዜ ርጅም ይቆጠባል ከአድራሻ ስምዋይ እና ተገባው ቅጂ ጋር፣ ከዚያ ግለ-ገጽ ይነባል።

### TCP ግብጻት እና ፋይል ማስተላለፍ

- `tcp` ባህሪ ሲገፈት፣ `MacDriver` `TcpDriver` ይገንባል፤ `tcp_bind`፣ `tcp_listen`፣ `tcp_local_addr`፣ `tcp_peer_addr`፣ `tcp_set_nodelay`፣ `tcp_accept_unbound`፣ `tcp_connect`፣ `tcp_connect_with`፣ `tcp_recv`፣ `tcp_recv_managed`፣ `tcp_recv_vec`፣ `tcp_send`፣ `tcp_send_zc`፣ `tcp_send_vec` እና `tcp_shutdown`።
- `tcp_connect_with` መጀመሪያ `connectx` ይጠቀማል እና መጀመሪያ ጥቅሱን ለ SYN ይላካል፤ ከርኔሉ ጥያቄውን ሲገደብ ወደ ቀላል `connect` ግብጻት ይመለሳል። ኤሲንክሮነስ ግንባታ ሲጨርስ `SO_ERROR` በግብጻት እና በግብጻት መካከል ይለያል።
- ቬክተር ላም/ወረዳ `readv` እና `writev` ይጠቀማል፤ 16 ውስጥ `iovec` በስፓቅ ላይ ይቆያል፣ ከዚያ በላይ በሂፕ ላይ ይጓዛል እና `IOV_MAX` ይገደባል። `tcp_send_zc` በ Darwin ላይ ዜሮ-ኮፒ መንገድ የለውም፣ ከ `tcp_send` ይመሳሳል።
- `tcp_recv_managed` ግብጻቱ ፍጥን የሚያስተላልፈውን ባይት ምልክት ይነባል፣ ከፈጣሪ `FIONREAD` እና አንድ `MSG_PEEK` ይጠቀማል፣ ከዚያ ምልክቱን በመጠቀም ከፍተኛ ሳይዝ ላይ ቡፎር ክፍል ይበዛል፤ ምልክቱ ሲያጣ ቡፎር ክፍሉን ይመልሳል እና ዳግም ይተኛል።
- `fs` እና `tcp` በአንድ ጊዜ ሲገፈቱ፣ `MacDriver::send_file_fd` እና `SendFileDriver::send_file_raw` `sendfile` በመጠቀም ፋይል ገደብ ያንቀሳቅሳሉ። ከርኔሉ `EAGAIN` ወይም ምልክት መቁረጸ ጊዜ የተሻገሩ ባይቶችን ይጽፋል፣ ግብጻቱ ከዚያ ውጭ-ጥገኛ ይሸይታል፤ ዜሮ-ረጅም ጥያቄ ከጥያቄ በፊት ይመለሳል።

### UDP ርብሻ-ፍጥን እና ECN

`udp` ባህሪ ግብጻት ያስፈልጋል።

- `MacDriver` `UdpDriver` ይገንባል፣ ሲንክሮነስ አማራጭ (`udp_bind`፣ `udp_connect`፣ `udp_local_addr`፣ `set_gro`፣ `gso_max_seg`፣ `set_tos_ecn`)፣ ኤሲንክሮነስ ቁጥር-ጥቅስ እና ርብሻ ላም/ወረዳ (`udp_recv_from`፣ `udp_send_to`፣ `udp_recv_batch`፣ `udp_send_batch`፣ `udp_send_gso`) እና ኤሲንክሮነስ ፈጥ-መንገድ (`try_recv_from`፣ `try_send_to`፣ `try_recv_batch`፣ `try_send_batch`፣ `try_send_gso`) ይካተታል።
- በአንድ ርብሻ ላይ-ገደብ 64 ጥቅሶች ናቸው። `recvmsg_x` እና `sendmsg_x` በ `dlsym(RTLD_DEFAULT, ...)` በመጀመሪያ ጊዜ ይገኛሉ እና በፕሮሰስ ይቀመጣሉ፤ ምልክት ሲጠፋ ወይም `ENOSYS`፣ `ENOTSUP`፣ `EOPNOTSUPP` ሲመለስ ቁጥር-ጥቅስ `recvmsg` እና `sendmsg` ይመለሳሉ። ምርመራ ግንባታ `HIO_MAC_UDP_NO_MSG_X` ሲገልጽ ወደ መመለስ መንገድ ይገፋል።
- `MsghdrX` ከ XNU `struct msghdr_x` ይገለጻል፣ ግንባታ-ጊዜ ማረጋገጫ ጋራ `msghdr` እያንዳንዱን ገጽ ማዕጫና ሙሉውን መጠን፣ ማዕጫና ቅርጽ ወደ ይህ ቅጂ ይያያዛል።
- ላማ ወጪ `IP_RECVTOS` ወይም `IPV6_RECVTCLASS` በመጠቀም ጥቅስ-በ-ጥቅስ የፍሰት ክፍል ይነባል፣ ከፍተኛ ሁለት ሳጥኖችን እንደ ECN ኮድ ይወስዳል፤ `set_tos_ecn` `IP_TOS` እና `IPV6_TCLASS` ይጻፋል።
- የተገናኘ ሶጅት ርብሻ ግብጻት መጀመሪያ `getpeername` በመጠቀም ግራ-ጫን ይነባል እና ጥቅስ-በ-ጥቅስ ይነጻጸራል፣ ሲተጣ `EISCONN` ይነግራል፣ `sendmsg_x` በግንባታ ፈጥ-መንገድ ላይ ዕድገት አድራሻን በማይገባ ማስወገድ ይከላከላል።
- `set_gro` ጥያቄውን ይቀበላል ነገር ግን ህልዋ አይገዛም፣ `gso_max_seg` 1 ይመልሳል፤ `udp_send_gso` እያንዳንዱን ቅጂ እንደ ነጻ ጥቅስ ለርብሻ ጥያቄ ይሰጣል።

### Unix ወሰን ሶጅቶች

`uds` ባህሪ ግብጻት ያስፈልጋል።

- `MacDriver` `UdsDriver` ይገንባል፣ `uds_bind`፣ `uds_listen`፣ `uds_accept_unbound`፣ `uds_connect`፣ `uds_recv`፣ `uds_send` እና `uds_shutdown` ይቀርባል።
- መንገድ ከፍተኛ ያልሆነ የፋይል-ስርዓት መንገድ መሆን አለበት፤ የመጀመሪያ ባይት NUL የሆነ አብስትራክት ስም ይገደባል፣ ውስጣዊ NUL እና መንገድ በ `sun_path` ርጅም ሲገባ ወይም መጨረሻ NUL ሲያጣ ግጠም ይገፋል፤ መጻጫ ጊዜ `sun_len` ይጻፋል፣ ርጅም ከአድራሻ ስምዋይ፣ መንገድ እና መጨረሻ NUL ጋር ይሸፍናል።
- `uds_bind` `EADDRINUSE` ሲገጣ ይህን መንገድ ጥቅስ ጠቅስ ግንባታ ያደርጋል፤ ጥቅስ-ፋይል ሆኖ `ECONNREFUSED` የሚመልስ ያረገ መዝገብ ብቻ ይሰረዝ እና ዳግም ይሞከራል፣ ንቁ ሰማሪ፣ ባዶ ፋይል፣ ዳይሬክቶሪ እና ሲም-ገዙይ በሆነበሉ ይቆያሉ።

### ፋይል ሥራ እና ዲስክ ጦር-ክፍፍል

`fs` ባህሪ ግብጻት ያስፈልጋል።

- `MacFile` `raw_fd`፣ `AsRawFd` እና `Debug` ይቀርባል። ዲስክሪፕተር በ `Rc<OwnedFd>` ይቆያል፣ በጊዜ ሥራ ጠባብ የራሱን ቅጂ ይይዛል፣ ፋዩር ሲሰረዝ እና መሣሪያ ሲገደብ ግን ልቀ ጠባብ በመጨረሻ ጠባብ ይዝጋል።
- `FsPool` በ `MacDriver::fs_pool` በፍጥን-መጀመሪያ ይነቀቃል። `submit` `FsFuture` ይመልሳል፣ `submit_batch` ማስገቢያ-ተራዊ `Vec<FsFuture<R>>` ይመልሳል፣ ውጤታቸው ሁሉ `(FsOutcome, R)` ነው፤ `live_slot_cnt`፣ `in_flight_cnt`፣ `skipped_cancel_cnt` እና `worker_qos` ለመሳያ ይጠቀማሉ።
- `FsOp` `nop`፣ `callback` ይቀርባል፣ ከተጠቃቀሚ ዲስክሪፕተር እና ቡፎር ማቆያ ማረጋገጫ ጋር የሚፈልግ ያልተጠበቀ ግንባታ `read_at`፣ `write_at`። ፋዩር ሲሸራረቅ በክፍሉ መሰረት ግብጻት መዝጋት ይገዳል፣ ያለቀ ነገር በክፍሉ ሸፋ ይቀርባል፣ ግብጻቱ ገጽ ማግኘት ፍጥን ሲያጸወት ይሰራል።
- በግብጻቱ እና በሥራ ገጾች መካከል በ 256 ገጽ አንድ-ገቢ አንድ-ወጪ ክሮች ናቸው፣ ሁለቱ ማርኬሮች ገጽ-ባይት ካሽ ሮች ይገድባሉ፤ ሥራ ገጽ ከመተኛ በፊት እና ግብጻቱ ገጽ ከመጫት በፊት `SeqCst` ጊዜ ለገጽ፣ በ ARM64 ላይ ማስገቢያ እና ማንቀስጣጅ ምትክነት ከመቀባበብ ጋር መጠፋት ይከላከላል። ሥራ ገጽ ሥራ ፓኒክ ሲያጋጥም ግጢ-ፍጥን መጨረሻ ይለቃል፣ ክፍሉ ቋሚ ማጣት ይከላከላል።
- `MacDriver` `FsDriver` ያስፈርጣል፡ `direct_supported`፣ `file_open`፣ `file_read_at`፣ `file_write_at`፣ `file_sync`፣ `file_set_len`፣ `file_alloc`፣ `file_advise`፣ `file_stat`፣ `file_close`፣ ጥሬ `file_drop`፣ እንዲሁም `fs_stat`፣ `fs_mkdir`፣ `fs_mkdir_all`፣ `fs_unlink`፣ `fs_rmdir`፣ `fs_rename`፣ `fs_sync_dir`፣ `fs_read_dir`
- Darwin ላይ `O_DIRECT` የለም፣ `direct_supported` ትክክል ይመልሳል፣ በመክፈት ጊዜ `F_NOCACHE` ዲስክሪፕተሩን የሁሉንም ቡፎር ካሽ ያጣፍጋል፣ ይህን ምልክት ሲገደብ መክፈት ይሸላል፤ `no_cache` ካሽን ማጣፈግ ብቻ ይሞከራል። ባዶ ላም/ወረዳ `pread` እና `pwrite` በሥራ ገጽ ይላካሉ፣ ነፍ-ጊዜ ርጅም ከ `i32::MAX` አይበልጥም፤ `O_APPEND` ያለው መሣሪያ `write` ይጠቀማል፣ ምክንያቱም XNU በ `pwrite` ላይ የመጨመር ስምንትን ያጣል።
- `file_sync` ላይ `SyncMode::Data` እና `SyncMode::Barrier` `F_BARRIERFSYNC` ይጠቀማሉ፣ `SyncMode::Full` `F_FULLFSYNC` ይጠቀማል፤ ማጎዳሻው ተገባውን ይዝግ በጊዜ ወደ `fsync` ይመለሳል። `fs_sync_dir` `O_DIRECTORY` በመክፈት ዳይሬክቶሩን ከፈቶ `F_FULLFSYNC` ያደርጋል።
- `file_alloc` `F_PREALLOCATE` እና `F_PEOFPOSMODE` በመጠቀም ወደ ዕድገት መጨረሻ ይያዛል፣ መጀመሪያ ቀጥ-መስመር ይጠይቃል፣ ሲሸላ ቀጥ-መስመርን በማስወገድ ዳግም ይሞከራል፤ `file_advise` `F_RDAHEAD` በመጠቀም ተከታታይ መቀዳመያ ይቆጣጠራል፣ `Advise::DontNeed` ወዲያውኑ ይመለሳል።

### ካ macOS ክፍል-ግንባታ

ካ macOS ዕድገት ላይ ግንባታ፣ ግንባታ፣ ኔት እና ፋይል ሞዱሎች አይገነባም፣ `MacError` እና `From<MacError> for io::Error` ብቻ ይላካሉ፣ `platform` ሞዱልም የለም። ላይ-ግንባታ ቦታ በ Linux፣ Windows ወዘተ አካባቢ ውስጥ ክፍ
