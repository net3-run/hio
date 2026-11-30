[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio இயக்கநேரத்தின் macOS பின்வெல், `kqueue` இன் `kevent64` இடைமுகத்தை அடிப்படையாகக் கொண்டு நேரடியாக உருவாக்கப்பட்டுள்ளது; தனி-கோரு செயலாக்க சுழற்சியுக்கு வடிவியல் மற்றும் சேவைத் தர மேலாண்மை, குறுக்கு-நெழி எழிப்பித்தல், சோக்கெட் தயார்நிலை நினைவகம், TCP, UDP, யூனிக்ஸ் பகுதி சோக்கெட்கள், மற்றும் தேவைப்படும்போது துவக்கப்படும் கோப்புக் குழுவை வழங்குகிறது.

macOS இல் `eventfd` இல்லை; சோக்கெட்களுக்கு தொலைதூர் சமர்ப்பிப்புகளைத் தொடங்க முடியாது. `hio_mac` ஒரு `kqueue` விளக்கம் மூலம் சுழற்சியைத் தாங்குகிறது; சமர்ப்பிப்பு, அகர்வு, எழிப்பித்தல் ஆகிய மூன்றும் ஒரே பாதையில் ஒத்திசைகின்றன; வழக்கமான கோப்புகள் `kqueue` மூலம் இயக்க முடியாது, அவை தேவைப்படும்போது துவக்கப்படும் கோப்புக் குழுவின் நெழிக்கு ஒப்படைக்கப்படுகின்றன.

## முக்கிய அம்சங்கள்

- ஒற்றை-விளக்கி நிகழ்வு வளையம்: சப்மிட், சேகரிப்பு, எழுப்பல் ஆகியவை ஒரே `kqueue` ஐப் பகிர்ந்து கொள்கின்றன; மாற்றங்கள் 128-வரிசை தோறும் இன்கர்னுக்கு கொடுக்கப்பட்டு `EV_ERROR` ரிஸ்பான்ஸுகள் படிக்கப்படுகின்றன, நிகழ்வு மாதிரியின் மேல் வரம்பும் 128.
- விளிம்பு-தூண்டல் தயார்நிலை: முதல் நிரப்பலையின் போது `EVFILT_READ` மற்றும் `EVFILT_WRITE` (`EV_CLEAR`) தற்காலிகமாக சேமிக்கப்படுகிறது; அடுத்த `submit_wait` சுழற்சியில் தொகுப்பாகப் பதிவு செய்யப்படுகிறது; நிலையான நிலையிலான அனுப்பு/வாங்கு மாற்றங்களைத் தூண்டுவதில்லை; ஒவ்வொரு சோக்கெடும் நேரடியாக `Rc<SockReady>` தனி-கோரு நினைவகத்துடன் இணைக்கப்படுகிறது; சூடான பாதையில் பூட்டு இல்லை.
- குறையுருத்த எழுப்பல்: `MacWake` பகிர்வு விழிப்பு க்குறி மற்றும் பதிவு செய்யப்பட்ட `EVFILT_USER` ஐ வைத்திருக்கிறது; இலக்கு வளையம் இயங்கும்போது க்குறியை மட்டும் மாற்றுகிறது, இலக்கு தூக்கத்தில் இருக்கும்போது அல்லது தூக்கத்திற்குச் செல்லப் போகும்போது மட்டுமே `NOTE_TRIGGER` மூலம் இன்கர்னுக்குள் செல்கிறது.
- சர்விஸ் குவாலிட்டி நிலைநீக்கம்: `MacTopo` `hw.perflevel*` இலிருந்து செயல்திறன் கோர்களைமும் இஃபிஷியன்சி கோர்களைமும் பிரிவினை செய்கிறது, நிலைநீக்கத்தின் போது `pthread` சர்விஸ் குவாலிட்டி வகையை அமைக்கிறது, மேலும் Mach கேச் அஃபினிட்டி குறிப்புகளைச் சேர்க்கிறது.
- விருப்பமான ஊர்வுக் குழு: `FsPool` முதல் கோப்புச் செயலாட்டில் துவக்கப்படுகிறது; பணி நெழி `QOS_CLASS_USER_INITIATED` வகையில் செயல்திறன் கருவில் தங்குகிறது, இதனால் ஒத்திசைவு வெடிப்புக்குக் குறுக்குக்-கிளஸ்டர் எழிப்பித்தல் தாமதத்தைச் செலுத்த வேண்டியதில்லை; மையமும் பணி நெழியும் இரண்டு 128 பைட் சமப்படுத்தப்பட்ட ஒற்றை-உற்பத்திப்பாளர்-ஒற்றை-வாங்குபவர் வளையங்கள் மூலம் தொடர்பு கொள்கின்றன; வளையத் துணுக்குகள் ஒற்றை நினைவக வரி வரம்பில் (`FsOp` ≤ 48 பைட், `SubJob` மற்றும் `DoneJob` ≤ 64 பைட்); பயன்படுத்தப்படாத `OpenPath` மற்றும் `IovSet` பெட்டிகள் குழுவில் மீள்பயன்பாட்டிற்கு மீட்டளிக்கப்படுகின்றன.
- ஒத்திசைவு அழிப்பான்: `MacFile` மற்றும் `MacSock` இன் `Drop` நேரடியாக அழைப்பு நெழியில் இயல்புநிலை `file_drop` / `sock_drop` மூலம் விளக்கங்களைத் தயார்நிலை பதிவுகளுடன் விடுவிக்கிறது; பணிகள் ஒதுக்கப்படவில்லை, சுழற்சி இயங்குவதற்கும் சாராது.
- செங்குத்து அம்சப் பகுப்புகள்: `net`, `tcp`, `udp`, `uds`, `fs` ஒவ்வொன்றும் தனித்தனியாகக் கட்டுப்படுத்தப்படுகின்றன, தேவைக்கு ஏற்ப தொடர்புடைய அசைவுகள் நுழைக்கப்படுகின்றன.

## அம்சக் கட்டுப்பாடு

| பண்பு பெயர்     | இணைந்து திறக்கப்படும் | புதிய திறன்கள்                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| இயல்புநிலை காலி பண்பு | இல்லை       | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net`      | இல்லை       | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、சாக்கெட் தயார்நிலை அட்டவணை                                |
| `tcp`      | `net`    | `TcpDriver` செயல்பாடு、`connectx` இணைப்பு உருவாக்குதல்、வெக்டர் அனுப்பு/பெறு、`kevent64_s::data` குறிப்பின்படி மேலாண்மை பெற்றல்                    |
| `udp`      | `net`    | `UdpDriver` செயல்பாடு、64 பேக்கள் தொகுதி அனுப்பு/பெறு、ECN அனுப்பு/பெறு、இணைப்பு சாக்கெட் இலக்கு சரிபார்ப்பு                                        |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` பல ஹேண்டிள் அணு அனுப்புதல்）                                    |
| `fs`       | இல்லை       | `MacFile`、`FsOp`、`FsPool`、முழு ஒத்திசைவற்ற கோப்புக்கள் மற்றும் `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）    |
| `watch`    | இல்லை       | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/குழாய்）மற்றும் `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | இல்லை       | `ShmDriver` மற்றும் `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | இல்லை       | `ProcSpawnDriver`（`posix_spawnp` வெள்ளைப் பட்டியல் பாரம்பரியம்、`Suspend`/`Resume`/`Kill`）                            |
| `tty`      | இல்லை       | `TtyDriver` மற்றும் `MacRawGuard`                                                                         |
| `signal`   | இல்லை       | `SignalDriver` மற்றும் `MacSignal`（`EVFILT_SIGNAL`）                                                     |

`fs` மற்றும் `tcp` இரண்டும் ஒரே நேரத்தில் துவக்கப்படும்போது, `MacDriver` கூடுதலாக `SendFileDriver` ஐ செயல்படுத்துகிறது, Darwin `sendfile` மூலம் கோப்பு இடைவெளியை சாக்கெட்டில் செலுத்துகிறது.

## கோப்பு அமைப்பு

- `src/lib.rs`: தொகுப்புகளின் அமைப்பு, அம்சக் கட்டுப்பாடு மற்றும் கிரேட் மூல நேர பொதுவான ஏற்றுமதி.
- `src/error.rs`: `MacError` மற்றும் `io::Error` க்கான மாற்றம்.
- `src/topo.rs`: `MacTopo` டோப்பாலஜி பகுப்பாய்வு மற்றும் சர்விஸ் குவாலிட்டி நிலைநீக்கம், `MacClock`, `mono_now_ns`.
- `src/wake.rs`: பகிர்வு விழிப்பு க்குறி மற்றும் `EVFILT_USER` எழுப்பல் செயல்படுத்தல் `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` மற்றும் `kevent64` நிகழ்வு வளையம்.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, சாக்கெட் முகவரி குறியீடு மற்றும் தயார்நிலை எதிர்பார்ப்பு.
- `src/tcp.rs`: `TcpDriver`, `connectx` இணைப்பு, வெக்டர் பரிமாற்றம், நிர்வகிக்கப்பட்ட பெரிமல் மற்றும் `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` தொகுப்பு செயலாக்கம் மற்றும் பாக்கெட்-சுழி திரும்புதல்.
- `src/uds.rs`: `UdsDriver`, Unix டொமெய்ன் முகவரி குறியீடு மற்றும் பழைமையான பாதை மீட்டெடுப்பு.
- `src/fs_pool.rs`: `FsPool`, ஒற்றை-உற்பத்தியாளர்-ஒற்றை-செலுத்தி வளையம், `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` மற்றும் `SendFileDriver`.
- `examples/wake_cancel.rs`: குறையுருத்த எழுப்பல், துணை காலிசெய்தல், தற்காலிக சப்மிட் மற்றும் வெற்றிட மீட்டெடுப்பு விளக்கம்.

## பயன்பாடு மற்றும் இடைமுகம்

கீழே உள்ள முழுமையான இயக்கத்தக்க எடுத்துக்காட்டு `examples/wake_cancel.rs` க்குப் பொருந்தும்:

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

### அடிப்படை டிரைவர் மற்றும் குறையுருத்த எழுப்பல்

- `MacPlatform` `Platform` ஐ செயல்படுத்துகிறது, `probe_topo` `MacTopo` ஐ திருப்புகிறது, `new_driver` தற்போதைய நூலைப் பிணைத்த `Rc<MacDriver>` மற்றும் குறையுருத்த பரிமாற்றத்திற்குத் தகுதியான `MacWake` ஐ உருவாக்குகிறது. `MacDriver::new` சமமானதாக பயன்படுத்தலாம்.
- `MacDriver` `IoDriver` ஐ செயல்படுத்துகிறது, `flush_submit`, `submit_wait`, `reclaim_idle` மற்றும் `local_wake` ஐ வழங்குகிறது. `submit_wait(None)` முடிவு, எழுப்பல் அல்லது சிக்னல் வரையிலிருந்து காத்திருக்கிறது, `Some(d)` காத்திருப்பு காலத்தை வரம்புக்குள் வைக்கிறது; `i32::MAX` வினாடிகளை மீறிய சூப்பர்டைம் துண்டிக்கப்படும்.
- `MacDriver` இல் கூடுதலாக `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` மற்றும் `register_aux_drain` உள்ளன. `net` துவக்கப்பட்ட பிறகு `ready_live_cnt`, `ready_seg_cnt` வழங்கப்படுகின்றன; `fs` துவக்கப்பட்ட பிறகு `fs_pool_started` மற்றும் `fs_pool` வழங்கப்படுகின்றன.
- `AuxDrain::drain` இந்த சுற்றில் செயலாக்கப்பட்ட நுழைவுகளின் எண்ணிக்கையைத் திருப்புகிறது. `submit_wait` தூக்கத்திற்கு முன் மற்றும் திருப்பத்திற்குப் பிறகு பதிவு செய்யப்பட்ட மூலங்களை ஒவ்வொரு முறையும் காலிசெய்கிறது, எனவே மைய நூல் இட்ட நுழைவுகள் டைமரைக் காக்க வேண்டியதில்லை, மற்ற நூல்கள் இட்ட நுழைவுகள் எழுப்பலுடன் சேர்ந்து வரும்.
- `MacWake` `RemoteWake` ஐ செயல்படுத்துகிறது, `wake` எந்த நூலிலும் அழைக்கலாம். கண்டில் மூடப்பட்ட பிறகு அழைப்பு வெறுமையாக மாறும்; இலக்கு வளையம் இயங்கும்போது பகிர்வு க்குறியை மட்டும் அமைக்கிறது, இலக்கு விடுபட்ட நிலையில் இருக்கும்போது மட்டுமே `EVFILT_USER` ஐ தூண்டுகிறது.

### டோப்பாலஜி கண்டறிதல் மற்றும் கடிகாரம்

- `MacTopo` `Topology` ஐ செயல்படுத்துகிறது, `hw.nperflevels` மற்றும் `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` ஐ படிக்கிறது; நிலை சுழeros செயல்திறன் கோர் என அறிவுறுத்துகிறது, மீதமாயுள்ளவற்றை இஃபிஷியன்சி கோர் என அறிவுறுத்துகிறது; அந்த ஆக்கு இல்லையேல் `hw.logicalcpu`, `hw.ncpu` மற்றும் `hw.physicalcpu` க்குத் திரும்புகிறது.
- `pin_current` கோர் வகையின்படி `QOS_CLASS_USER_INTERACTIVE` அல்லது `QOS_CLASS_UTILITY` ஐ அமைக்கிறது, `thread_affinity_policy` மூலம் கேச் அஃபினிட்டி லேபிளை எழுதுகிறது; `pin_verify` அஃபினிட்டி புள்ளியை மீட்டெடுக்கிறது, இன்கர் விசாரணையை ஆதரிக்காதபோது தற்போதைய நூலின் சர்விஸ் குவாலிட்டி குறிப்பைப் பயன்படுத்துகிறது.
- `MacClock` `Clock` ஐ செயல்படுத்துகிறது, `now_ns` மற்றும் `mono_now_ns` இரண்டும் `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` ஐ படிக்கின்றன. இந்தக் கடிகாரம் commpage மூலம் வழங்கப்படுகிறது, மாதிரி எடுப்பு சிஸ்டம் அழைப்பில் செல்கிறது, ஊர்வாழ்நாள் உயிரடைய நேரத்தில் மோனோடோனிக் நிலையைப் பாதுகாக்கிறது.
- `platform` தொகுப்பு macOS கட்டிடத்தில் மட்டுமே இருக்கும், `IS_NATIVE` எப்போதும் உண்மை.

### பொது சாக்கெட் மற்றும் குவிப்பகம்

`net` அம்சம் துவக்கப்பட வேண்டும்.

- `UnboundSock` எந்த வளையத்திற்கும் இன்னும் தொடர்புபடுத்தப்படாத விளக்கியை ஆக்கி வைக்கிறது, `AsRawFd` மற்றும் `AsFd` ஐ செயல்படுத்துகிறது, `domain`, `sock_type` மூலம் ப்ரொட்டோகால் குடும்பமும் வகையும் பார்க்கலாம், மையங்களுக்கு இடையே மதிப்பின்படி நகர்த்தலாம்.
- `MacSock` வளையத்தால் ஏற்கனவே நகர்த்தப்பட்ட சாக்கெட், `raw_fd`, `domain`, `sock_type` மற்றும் `AsRawFd` ஐ வழங்குகிறது. இந்த வகை குறையுருத்தமாக முடியாது, அழிவு நேரத்தில் தயார்நிலை இடத்தை மீட்டெடுக்கிறது.
- `MacBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` மற்றும் `mapped_byte_cnt` ஐ வழங்குகிறது; `MacManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` ஐ வழங்குகிறது, மேலும் `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` மற்றும் `SetLen` ஐ செயல்படுத்துகிறது.
- `MacDriver` `NetDriver` ஐ செயல்படுத்துகிறது: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` மற்றும் இயல்புநிலை `sock_drop` ஐ வழங்குகிறது. புதிய விளக்கங்கள் அனைத்தும் ஒற்றைப்படியாக பூட்டு-இல், `FD_CLOEXEC`, `SO_NOSIGPIPE` ஆக அமைக்கப்படுகின்றன; `SockCfg` இன் படி முகவரி மீள்பயன்பாடு, `TCP_NODELAY`, அனுப்பு/வாங்கு முகவர்கள், மற்றும் `IPV6_V6ONLY` பயன்படுத்தப்படுகின்றன.
- முகவரி குறியீடு `sin_len` அல்லது `sin6_len` இல் எழுதப்படுகிறது; மீட்பீட்டல் போது முதலில் முகவரி குடும்பமும் தொடர்புடைய வடிவமும் ஆவணப்படுத்தும் போதே நீளம் போதாது என்று சரிபார்க்கப்படுகிறது, பிறகும் புலங்கள் படிக்கப்படுகின்றன.

### TCP பரிமாற்றம் மற்றும் கோப்பு அனுப்புதல்

- `tcp` அம்சம் துவக்கப்பட்ட பிறகு, `MacDriver` `TcpDriver` ஐ செயல்படுத்துகிறது: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` மற்றும் `tcp_shutdown`.
- `tcp_connect_with` முதலில் `connectx` ஐ அழைத்து முதல் பாக்கெட்டை SYN உடன் அனுப்புகிறது; இன்கர் அந்த அழைப்பை நிராகரித்தால் சாதாரண `connect` + அனுப்புதலுக்குத் திரும்புகிறது. ஆசின்க்ரோனஸ் இணைப்பு முடிந்த பிறகு `SO_ERROR` மூலம் வெற்றியையும் நிராகரிப்பையும் வேறுபடுத்துகிறது.
- வெக்டர் பரிமாற்றம் `readv` மற்றும் `writev` ஐப் பயன்படுத்துகிறது; 16-க்குள் `iovec` ஸ்டேக்கில் வைக்கப்படுகிறது, மீறும்போது ஹீபிக்கு நகர்த்தப்பட்டு `IOV_MAX` வரம்புக்குள் இருக்கும். `tcp_send_zc` Darwin-இல் zero-copy வழி இல்லை, `tcp_send` மாதிரியாகவே செயல்படுகிறது.
- `tcp_recv_managed` தயார்நிலை நிகழ்வு தரக்கிற பைட் குறிப்பைப் படிக்கிறது, தேவைப்பட்டால் `FIONREAD` மற்றும் ஒரு `MSG_PEEK` மூலம் மறுசரிபார்ப்பு, பின்னர் குறிப்பின்படி சிறிய பகுதியின் குளப் பிளாக்கை வாங்குகிறது; குறி தவறில் குளப் பிளாக்கைத் திருப்பித் தூக்கத்தில் மீண்டும் செல்கிறது.
- `fs` மற்றும் `tcp` இரண்டும் ஒரே நேரத்தில் துவக்கப்படும்போது, `MacDriver::send_file_fd` மற்றும் `SendFileDriver::send_file_raw` `sendfile` மூலம் கோப்பு இடைவெளிகளை நகர்த்துகின்றன. இன்கர் `EAGAIN` அல்லது சிக்னல் தடையீட்டில் கிளம்பிய பைட் எண்ணிக்கையையும் எழுதுகிறது, வளையம் அதன்படி ஓஃப்செட் ஐ முன்னேற்றுகிறது; பூஜ்ய நீளம் கோரிக்கை அழைப்பிற்கு முன் நேரடியாகத் திருப்புகிறது.

### UDP தொகுப்பு செயலாக்கம் மற்றும் ECN

`udp` அம்சம் துவக்கப்பட வேண்டும்.

- `MacDriver` `UdpDriver` ஐ செயல்படுத்துகிறது; சிங்க்ரோனஸ் அமைப்புகள் (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ஆசின்க்ரோனஸ் தனிபாக்கெட் மற்றும் தொகுப்பு பரிமாற்றம் (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), மற்றும் நோன்-பிளாக்கிங் விரைவு வழிகள் (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- ஒரு தொகுப்பின் அதிகபட்சம் 64 டேட்டாகிராம்கள். `recvmsg_x` மற்றும் `sendmsg_x` முதல் பயன்பாட்டில் `dlsym(RTLD_DEFAULT, ...)` மூலம் பார்க்கப்பட்டு ஊர்வாழ்நாள்-அடிப்படையில் கேச் செய்யப்படுகின்றன; சின்னம் இல்லையோ அல்லது `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` திருப்பத்திலோ பாக்கெட்-சுழி `recvmsg` மற்றும் `sendmsg` க்குத் திரும்புகிறது. டிபக் கட்டிடத்தில் `HIO_MAC_UDP_NO_MSG_X` அமைத்தால் திரும்புதல் வழியை நிர்பந்தமாகப் பயன்படுத்தலாம்.
- `MsghdrX` XNU இன் `struct msghdr_x` அறிவிப்பின்படி அமைக்கப்படுகிறது, கம்பைல்-டைம் ஆசிர்டியன்கள் பொது `msghdr` இன் ஒவ்வொரு புல்-ஓஃப்செட்டையும், ஒட்டுமொத்த அளவு மற்றும் அலைன்மெண்டையும் அந்தக் கட்டமைப்பில் பிணைக்கின்றன.
- பெறுபக்கம் `IP_RECVTOS` அல்லது `IPV6_RECVTCLASS` மூலம் ஒவ்வொரு பாக்கெட்டின் ஃப்ளோ வகையைப் படிக்கிறது, கீழ் இரண்டு பிட்களை ECN க்கோட்-போயண்ட் என எடுத்துக்கொள்கிறது; `set_tos_ecn` முறையே `IP_TOS` மற்றும் `IPV6_TCLASS` இல் எழுதுகிறது.
- இணைக்கப்பட்ட சாக்கெட்டின் தொகுப்பு அனுப்புதல் முதலில் `getpeername` மூலம் மறுபக்கத்தைப் படித்து ஒவ்வொரு பாக்கெட்டுக்கும் ஒப்பிடுகிறது, பொருந்தாதபோது `EISCONN` அறிவுறுத்துகிறது, `sendmsg_x` இணைப்பு விரைவுவழியில் நோக்க முகவரியை மௌனமாக மறக்காமல் காக்கிறது.
- `set_gro` கோரிக்கையை ஏற்கிறது ஆனால் இணைப்பை இயக்கவில்லை, `gso_max_seg` 1 ஐத் திருப்புகிறது; `udp_send_gso` ஒவ்வொரு பகுதியையும் தனி டேட்டாகிராமாக தொகுப்பு அழைப்பில் கொடுக்கிறது.

### Unix டொமெய்ன் சாக்கெட்கள்

`uds` அம்சம் துவக்கப்பட வேண்டும்.

- `MacDriver` `UdsDriver` ஐ செயல்படுத்துகிறது, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` மற்றும் `uds_shutdown` ஐ வழங்குகிறது.
- பாதை காலமற்ற கோப்பு முறைமையின் பாதையாக இருக்க வேண்டும்: முதல் பைட் NUL என இருந்தால் அப்ஸ்ட்ரெக்ட் பெயர் நிராகரிக்கப்படும், உள் NUL மற்றும் பாதை + முடிவு NUL `sun_path` இன் நீளத்தில் பொருந்தவில்லை என்றால் அதுவும் பிழை; குறியீடு எழுதும்போது `sun_len` எழுதப்படுகிறது, நீளம் முகவரி குடும்பம், பாதை மற்றும் முடிவு NUL ஆகியவற்றை உள்ளடக்கியதாக இருக்கும்.
- `uds_bind` `EADDRINUSE` ஐச் சந்தித்தால் முதலில் டேட்டாகிராமல் ப்ராப் அந்தப் பாதையை இணைக்க முயற்சிக்கிறது: சாக்கெட் கோப்பாக இன்னும் உள்ளதாகவும் `ECONNREFUSED` திருப்பும் பழைமையான நுழைவுகள் மட்டுமே அழிக்கப்பட்டு மீள்நோக்கம் செய்யப்படுகின்றன, செயலில் உள்ள லிஸ்ட்னர்கள், சாதாரண கோப்புகள், டிரக்டரிகள் மற்றும் சிம்போலிக் லின்குகள் மாறாமல் இருக்கும்.

### கோப்பு செயல்கள் மற்றும் டிஸ்க் குளம்

`fs` அம்சம் துவக்கப்பட வேண்டும்.

- `MacFile` `raw_fd`, `AsRawFd` மற்றும் `Debug` ஐ வழங்குகிறது. விளக்கிகள் `Rc<OwnedFd>` இல் சேமிக்கப்படுகின்றன, செல்க்கும் செயல்கள் தங்களுக்கான கிளோன்களை வைத்திருக்கின்றன, ஃபியூச்சர் ரத்துசெய்யப்பட்டு கண்டில் கைவிடப்பட்ட பிறகும் கடைசி வைத்திருப்பவரால் மூடப்படுகிறது.
- `FsPool` `MacDriver::fs_pool` மூலம் தேவைப்படி துவக்கப்படுகிறது. `submit` `FsFuture` ஐத் திருப்புகிறது, `submit_batch` உள்ளீட்டு வரிசையில் வரிசைப்படுத்தப்பட்ட `Vec<FsFuture<R>>` ஐத் திருப்புகிறது, அதன் வெளியீடு `(FsOutcome, R)` ஆகும்; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` மற்றும் `worker_qos` நோக்குதலுக்குப் பயன்படுகின்றன.
- `FsOp` `nop`, `callback` மற்றும் விளக்கிகள் மற்றும் குவிப்பகங்களின் உயிர்வாழ்வை அழைப்பாளர் உறுதிசெய்ய வேண்டிய அபத்தான (unsafe) உருவாக்குதிகள் `read_at`, `write_at` ஐ வழங்குகிறது. ஃபியூச்சர் முன்னமே கைவிடப்படும்போது வளைய இடத்தின் ரத்து குறிப்பின்படி சுருக்கப்படுகிறது, கைவிடப்பட்ட லோடு இடத்தின் பக்கம் தங்குகிறது, மைய நூல் முடிவு நிகழ்வுகளைக் காலிசெய்யும்போது விடுவிக்கிறது.
- மையக் கோர் மற்றும் வேலை நூல்களுக்கு இடையே இரண்டு 256-இட ஒற்றை-உற்பத்தியாளர்-ஒற்றை-செலுத்தி வளையங்கள் உள்ளன, இரண்டு நூல்களும் ஒவ்வொன்றும் 128-பைட் கேச் அடையாளத்தைத் தங்குகின்றன; வேலை நூல் தூக்கத்திற்கு முன் மற்றும் மைய நூல் மணி அடிப்பதற்கு முன் `SeqCst` ஃபென்ஸ் செயல்படுத்தப்படுகிறது, ARM64 இல் சேமிப்பு மற்றும் சேர்ப்பு மறுவரிசைப்படுத்தலால் எழுப்பல் இழப்பதைத் தடுக்கிறது. வேலை நூல் செயல் panic ஐப் பிடித்துப் பிழை முடிவை வெளியீடு செய்கிறது, வளைய இடம் நிரந்தரமாக இழக்கப்படாமல் இருக்க.
- `MacDriver` `FsDriver` ஐ செயல்படுத்துகிறது: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, இயல்புநிலை `file_drop`, மேலும் `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin-இல் `O_DIRECT` இல்லை, `direct_supported` உண்மையைத் திருப்புகிறது, திறக்கும்போது `F_NOCACHE` மூலம் அந்த விளக்கியின் யூனிஃபைட் பேட் கேச் ஐ மூடுகிறது, அந்தக் குறிப்பை நிராகரித்தால் திறப்பு தோல்வியடையும்; `no_cache` முடிவுரைக்குக் கவனமாக கேச் ஐ மூடுகிறது. சாதாரண படிப்பு/எழுதுதல் முறையே `pread` மற்றும் `pwrite` மூலம் வேலை நூலுக்குக் கொடுக்கப்படுகிறது, ஒற்றை நீளம் `i32::MAX` ஐ மீறாது; `O_APPEND` உடைய கண்டில் `write` பயன்படுத்தப்படுகிறது, ஏனெனில் XNU `pwrite` இல் append உண்மையைத் தள்ளுபடி செய்யும்.
- `file_sync` இன் `SyncMode::Data` மற்றும் `SyncMode::Barrier` `F_BARRIERFSYNC` வழியில் செல்கின்றன, `SyncMode::Full` `F_FULLFSYNC` வழியில் செல்கிறது; வாலுமம் தொடர்பான கட்டளையை ஆதரிக்காதபோது `fsync` க்குத் திரும்புகிறது. `fs_sync_dir` `O_DIRECTORY` மூலம் டிரக்டரியைத் திறந்த பிறகு `F_FULLFSYNC` ஐ இயக்குகிறது.
- `file_alloc` `F_PREALLOCATE` மற்றும் `F_PEOFPOSMODE` மூலம் இலக்கு முடிவுவரை இடம் ஒதுக்குகிறது, முதலில் தொடர்ச்சியாக்குதல் கோருகிறது, தோல்வியடைந்தால் தொடர்ச்சியை நீக்கி மீண்டும் முயற்சிக்கிறது; `file_advise` `F_RDAHEAD` மூலம் வரிசைப்படுத்தப்பட்ட முன்-படிப்பைத் திறக்கிறது, `Advise::DontNeed` நேரடியாகத் திருப்புகிறது.

### macOS அல்லாத குறியீட்டுக் கட்டிடம்

macOS அல்லாத இலக்குகளில் டிரைவர், நெட்வொர்க் மற்றும் கோப்பு தொகுப்புகள் கட்டிடப்படவில்லை, `MacError` மற்றும் `From<MacError> for io::Error` மட்டுமே ஏற்றுமதி செய்யப்படுகிறது, `platform` தொகுப்பும் இல்லை. மேல்நிலை வெர்க்ஸ்பேஸ் இதை வைத்து Linux, Windows போன்ற சூழல்களில் க்ரோஸ்-பிளாட்ஃபார்ம் கட்டிடம் மற்றும் பரிசோதனைகளை முடிக்க முடியும்.
