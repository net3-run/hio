[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio च्या runtime ची macOS backend, जो थेट `kqueue` च्या `kevent64` interface वर आधारित आहे; single-core execution loop ला topology व QoS management, cross-thread wakeup, socket ready cache, TCP, UDP, Unix domain socket व on-demand file pool प्रकल्पित करते.

macOS वर `eventfd` उपलब्ध नाही, व sockets वर async submit करता येत नाही. `hio_mac` एक `kqueue` descriptor वापरून loop carry करते; submit, reap व wakeup सर्व एकच path वर converge होतात; regular files `kqueue` ने drive करता येत नाहीत, त्या on-demand file pool threads ला सोपवल्या जातात.

## मुख्य वैशिष्ट्ये

- एकल-डिस्क्रिप्टर इव्हेंट लूप: सबमिशन, हार्वेस्ट व जागारे हे एकाच `kqueue` वर चालतात; बदल 128 वींचनेत कर्नेलकडे पाठवले जातात आणि `EV_ERROR` उत्तर वाचले जातात, इव्हेंट बॅच मर्यादाही 128 आहे.
- Edge-triggered readiness: पहिल्या adoption वेळी `EVFILT_READ` व `EVFILT_WRITE` (`EV_CLEAR`) stage केले जातात, पुढच्या `submit_wait` round शी batch registration submit होते; steady-state I/O मध्ये changes submit केले जात नाहीत; प्रत्येक socket थेट `Rc<SockReady>` single-core cache ला connect केला जातो, hot path मध्ये locks नाहीत.
- क्रॉस-थ्रेड जागारे: `MacWake` सामायिक जागरुक फ्लॅग व नोंदवलेले `EVFILT_USER` धारण करते; लक्ष्य लूप सुरू असताना फक्त फ्लॅग बदलवला जातो, लक्ष्य सुट्टीवर असल्यास किंवा सुट्टीकडे जात असल्यासच `NOTE_TRIGGER` ने कर्नेलमध्ये प्रवेश केला जातो.
- सेवा-गुणवत्ता प्लेसमेंट: `MacTopo` `hw.perflevel*` मधून परफॉrmance कोअर व इफिशिएंसी कोअर शोधतो, प्लेसमेंटवेळी `pthread` सेवा-गुणवत्ता वर्ग सेट करतो, तसेच Mach कॅश अफिनिटी सूचना जोडतो.
- Optional disk pool: `FsPool` पहिल्या file operation वेळी start करते; worker threads `QOS_CLASS_USER_INITIATED` ने performance cores वर reside करतात, synchronous bursts मधील cross-cluster wakeup latency टाळण्यासाठी; core व worker threads दोन 128-byte aligned single-producer single-consumer rings द्वारे communicate करतात, ring slots single cache line मध्ये restricted (`FsOp` ≤ 48 bytes, `SubJob` व `DoneJob` ≤ 64 bytes); idle `OpenPath` व `IovSet` boxes pool ला reuse साठी परत केले जातात.
- Sync drop: `MacFile` व `MacSock` चे `Drop` थेट default `file_drop` / `sock_drop` द्वारे calling thread वर descriptor व readiness registration free करतात; task allocate केले जात नाही, loop च्या चालू असण्यावर अवलंबून नाही.
- ऑर्थोगनल फिचर स्लाइस: `net`, `tcp`, `udp`, `uds`, `fs` हे प्रत्येक स्वतंत्रपणे गेटेड आहेत, आवश्यकताप्रमाणे संबंधित प्राइमरीव्ज आणले जातात.

## फिचर गेटिंग

| वैशिष्ट्य नाव | एकत्र सुरू | नवीन क्षमता |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| डफॉल्ट रिक्त वैशिष्ट्य | नाही | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net` | नाही | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, सोकेट रेडीनेस टेबल |
| `tcp` | `net` | `TcpDriver` अंतर्भूती, `connectx` जॉक्शन, व्हेक्टर I/O, `kevent64_s::data` सूचनानुसार व्यवस्थापित पॅकेट प्राप्ती |
| `udp` | `net` | `UdpDriver` अंतर्भूती, 64-पॅकेट बॅच I/O, ECN पठन-प्राप्ती, जॉक्टेड सोकेट डेस्टिनेशन पडताळणी |
| `uds` | `net` | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` बहु-हॅंडल अटॉमिक हस्तांतरण) |
| `fs` | नाही | `MacFile`, `FsOp`, `FsPool`, संपूर्ण असिंक फाइल आणि `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | नाही | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/पाइप) आणि `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | नाही | `ShmDriver` आणि `MacShm` (`shm_open` + `mmap`) |
| `proc` | नाही | `ProcSpawnDriver` (`posix_spawnp` व्हाइटलिस्ट वारसा, `Suspend`/`Resume`/`Kill`) |
| `tty` | नाही | `TtyDriver` आणि `MacRawGuard` |
| `signal` | नाही | `SignalDriver` आणि `MacSignal` (`EVFILT_SIGNAL`) |

`fs` व `tcp` दोन्ही एकाच वेळी सुरू असताना, `MacDriver` अधिक `SendFileDriver` अंमलबजावणी करतो, Darwin `sendfile` द्वारे फाइल क्षेत्र सॉकेटमध्ये पाठवतो.

## फाइल रचना

- `src/lib.rs`: मॉड्यूल संघटना, फिचर गेटिंग व crate मुळावरील सार्वजनिक एक्सपोर्ट.
- `src/error.rs`: `MacError` व `io::Error` मध्ये रूपांतर.
- `src/topo.rs`: `MacTopo` टोपोलॉजी विश्लेषण व सेवा-गुणवत्ता प्लेसमेंट, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: सामायिक जागरुक फ्लॅग व `EVFILT_USER` जागारे अंमलबजावणी `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` व `kevent64` इव्हेंट लूप.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, सॉकेट पत्ता एन्कोडिंग व रेडीनेस वाट.
- `src/tcp.rs`: `TcpDriver`, `connectx` कनेक्शन, वेक्टर सेंड/रिसीव्ह, व्यवस्थापित रिसीव्ह व `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` बॅच प्रोसेसिंग व पॅकेट-दर-पॅकेट बॅकफॉल.
- `src/uds.rs`: `UdsDriver`, यूनिक्स डोमेन पत्ता एन्कोडिंग व पुरन्या पाथ वसुल.
- `src/fs_pool.rs`: `FsPool`, सिंगल-प्रोड्युसर सिंगल-कन्झ्युमर रिंग, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` व `SendFileDriver`.
- `examples/wake_cancel.rs`: क्रॉस-थ्रेड जागारे, ऑक्स ड्रेन, स्टेज्ड सबमिशन व आलोकडी वसुल डेमो.

## वापर व इंटरफेस

खालील पूर्ण चालू करता येणारे उदाहरण `examples/wake_cancel.rs` शी संबंधित आहे:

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

### मूलभूत ड्रायव्हर व क्रॉस-थ्रेड जागारे

- `MacPlatform` `Platform` अंमलबजावणी करतो, `probe_topo` `MacTopo` परत करतो, `new_driver` सध्याच्या थ्रेडशी बद्ध `Rc<MacDriver>` व क्रॉस-थ्रेड हस्तांतरणायोग्य `MacWake` तयार करतो. `MacDriver::new` समतुल्य उपलब्ध आहे.
- `MacDriver` `IoDriver` अंमलबजावणी करतो, `flush_submit`, `submit_wait`, `reclaim_idle` व `local_wake` प्रदान करतो. `submit_wait(None`) पूर्णता, जागारे किंवा सिग्नलपर्यंत वाटते, `Some(d`) वाटची कालावधी मर्यादित करतो; `i32::MAX` सेकंडपेक्षा जास्त टाइमआउट कापले जाते.
- `MacDriver` मध्ये तसेच `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` व `register_aux_drain` आहेत. `net` सुरू केल्यावर `ready_live_cnt`, `ready_seg_cnt` उपलब्ध होतात; `fs` सुरू केल्यावर `fs_pool_started` व `fs_pool` उपलब्ध होतात.
- `AuxDrain::drain` या टप्प्यात प्रक्रिया केलेल्या एंट्रींची संख्या परत करतो. `submit_wait` सुट्टीपूर्वी व परतनंतर नोंदवलेल्या स्रोतांवर प्रत्येकी एकदा ड्रेन करते, त्यामुळे कोअर थ्रेडने पुश केलेल्या एंट्रींसाठी टाइमरची वाट पाहण्याची गरज नसते, इतर थ्रेड्सने पुश केलेल्या एंट्री जागरासोबत पोहोचतात.
- `MacWake` `RemoteWake` अंमलबजावणी करतो, `wake` कोणत्याही थ्रेडवरून कॉल करता येते. हैंडल बंद केल्यावर कॉल रिक्त क्रिया होतो; लक्ष्य लूप सुरू असताना फक्त सामायिक फ्लॅग सेट केला जातो, लक्ष्य सुट्टीवर असतानाच `EVFILT_USER` ट्रिगर केला जातो.

### टोपोलॉजी पत्ता व घड्याळ

- `MacTopo` `Topology` अंमलबजावणी करतो, `hw.nperflevels` तसेच `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` वाचतो, लेव्हल शून्यला परफॉrmance कोअर म्हणून व इतरांना इफिशिएंसी कोअर म्हणून चिन्हांकित करतो; हा ट्री उपलब्ध नसल्यास `hw.logicalcpu`, `hw.ncpu` व `hw.physicalcpu` वर बॅकफॉल.
- `pin_current` कोअर प्रकारानुसार `QOS_CLASS_USER_INTERACTIVE` किंवा `QOS_CLASS_UTILITY` सेट करते, तसेच `thread_affinity_policy` ने कॅश अफिनिटी टॅग लिहते; `pin_verify` अफिनिटी पॉलिसी पुन्हा वाचते, कर्नेल तपासणी समर्थित नसल्यास या थ्रेडच्या सेवा-गुणवत्ता सूचना वापरली जातात.
- `MacClock` `Clock` अंमलबजावणी करतो, `now_ns` व `mono_now_ns` दोन्ही `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` वाचतात. हे घड्याळ commpage द्वारे प्रदान केले जाते, सॅम्पलिंग सिस्टम कॉलमध्ये जात नाही, व प्रक्रिया आयुष्यात एकानक राहते.
- `platform` मॉड्यूल फक्त macOS बिल्डमध्ये असते, `IS_NATIVE` नेहमी खरे असते.

### सामान्य सॉकेट व बफर

`net` फिचर सुरू असणे आवश्यक आहे.

- `UnboundSock` अजून एखाद्या लूपशी संबंधित नसलेला डिस्क्रिप्टर आवळतो, `AsRawFd` व `AsFd` अंमलबजावणी करतो, `domain`, `sock_type` ने प्रोटोकॉल फॅमिली व प्रकार पाहता येतो, व कोअर मध्ये मूल्यानुसार हलवता येतो.
- `MacSock` हे लूपद्वारे स्वीकारलेले सॉकेट आहे, `raw_fd`, `domain`, `sock_type` व `AsRawFd` प्रदान करते. हा प्रकार क्रॉस-थ्रेड करता येत नाही, नष्ट होताना रेडी स्लॉट परत दिला जातो.
- `MacBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` व `mapped_byte_cnt` प्रदान करतो; `MacManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` प्रदान करतो, तसेच `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` व `SetLen` अंमलबजावणी करतो.
- `MacDriver` `NetDriver` implement करते; `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` व default `sock_drop` प्रकल्पित करते. नवीन descriptors uniformly non-blocking, `FD_CLOEXEC` व `SO_NOSIGPIPE` set केले जातात, व `SockCfg` नुसार address reuse, `TCP_NODELAY`, send/receive buffers व `IPV6_V6ONLY` apply केले जातात.
- पत्ता एन्कोडिंगमध्ये `sin_len` किंवा `sin6_len` लिहिले जाते; डीकोडिंगवेळी आधी लांबी पत्ता कुळासह संबंधित व्हेरिएंट कव्हर करते का ते तपासले जाते, नंतर फील्ड वाचली जातात.

### TCP ट्रान्सफर व फाइल पाठवणे

- `tcp` फिचर सुरू केल्यावर, `MacDriver` `TcpDriver` अंमलबजावणी करतो: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` व `tcp_shutdown`.
- `tcp_connect_with` प्रथम `connectx` कॉल करून पहिला पॅकेट SYN सह पाठवतो; कर्नेलने हा कॉल नाकारल्यास साध्या `connect` व सेंडवर बॅकफॉल. असिंक कनेक्शन पूर्ण झाल्यावर `SO_ERROR` ने यश व नकार वेगळे केले जातात.
- वेक्टर सेंड/रिसीव्ह `readv` व `writev` वापरतात; 16 पर्यंतच्या `iovec` स्टॅकवर ठेवले जातात, त्यापेक्षा जास्त झाल्यास हीपवर हलवले जातात व `IOV_MAX` मर्यादेखाली असतात. `tcp_send_zc` Darwin वर zero-copy मार्ग नाही, `tcp_send` सारखेच आहे.
- `tcp_recv_managed` रेडीनेस इव्हेंटशी जाणवलेले बाइट संकेत वाचतो, आवश्यक असल्यास `FIONREAD` व एकदा `MSG_PEEK` ने पुन्हा तपासतो, नंतर संकेतानुसार कमीत कमी साइझचा पूल ब्लॉक कर्ज घेतो; संकेत चुकल्यास पूल ब्लॉक परत करून पुन्हा सुट्टीवर जातो.
- `fs` व `tcp` दोन्ही एकाच वेळी सुरू असताना, `MacDriver::send_file_fd` व `SendFileDriver::send_file_raw` `sendfile` वापरून फाइल क्षेत्र पाठवतात. कर्नेल `EAGAIN` किंवा सिग्नल इंटरप्शनवरही आधी पुढे गेलेली बाइट संख्या लिहितो, लूप त्यानुसार ऑफसेट पुढे सरकवतो; शून्य लांबीची विनंती कॉलआधीच परत करते.

### UDP बॅच प्रोसेसिंग व ECN

`udp` फिचर सुरू असणे आवश्यक आहे.

- `MacDriver` `UdpDriver` अंमलबजावणी करतो, सिंक कॉन्फिगरेशन (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), असिंक सिंगल-पॅकेट व बॅच सेंड/रिसीव्ह (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) व नॉन-ब्लॉकिंग फास्ट पाथ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) समावेश.
- एक बॅचमधील मर्यादा 64 डेटाग्राम आहे. `recvmsg_x` व `sendmsg_x` `dlsym(RTLD_DEFAULT, ...)` द्वारे पहिल्या वापरवेळी रिझॉल्व्ह होतात व प्रक्रिया-आधारित कॅश करतात; चिन्ह गहाळ असल्यास किंवा `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` परतल्यास पॅकेट-दर-पॅकेट `recvmsg` व `sendmsg` वर बॅकफॉल. डिबग बिल्डमध्ये `HIO_MAC_UDP_NO_MSG_X` सेट करून बॅकफॉल पाथला तसेच लावता येते.
- `MsghdrX` XNU च्या `struct msghdr_x` नुसार घोषित आहे, कम्पाइल-टाइम अॅसर्शन सार्वजनिक `msghdr` चे प्रत्येक फील्ड ऑफसेट व एकूण साइज, अलाइनमेंट या रचनेशी बांधून ठेवते.
- रिसीव्ह एंड `IP_RECVTOS` किंवा `IPV6_RECVTCLASS` ने पॅकेट-दर-पॅकेट ट्रॅफिक वर्ग वाचतो, खालील दोन बिट्स ECN कोडपॉईंट म्हणून घेतो; `set_tos_ecn` `IP_TOS` व `IPV6_TCLASS` मध्ये वेगळे लिहितो.
- कनेक्टेड सॉकेटच्या बॅच सेंडमध्ये आधी `getpeername` ने पीर नोंदवून पॅकेट-दर-पॅकेट तुलना केली जाते, जुळले नाही तर `EISCONN` रिपोर्ट केले जाते, `sendmsg_x` कनेक्टेड फास्ट पाथवर लक्ष्य पत्ता खेप्याने दुर्लक्ष करू नये यासाठी.
- `set_gro` विनंती स्वीकारतो पण मर्ज करत नाही, `gso_max_seg` 1 परत करतो; `udp_send_gso` प्रत्येक सेगमेंट स्वतंत्र डेटाग्राम म्हणून बॅच कॉलकडे सोपवतो.

### यूनिक्स डोमेन सॉकेट

`uds` फिचर सुरू असणे आवश्यक आहे.

- `MacDriver` `UdsDriver` अंमलबजावणी करतो, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` व `uds_shutdown` प्रदान करतो.
- पाथ अरित्याचा फाइल सिस्टम पाथ असणे आवश्यक आहे: पहिला बाइट NUL असलेले बстракт नाव नाकारले जाते, आतील NUL व पाथ एकत्र शेवटच्या NUL सह `sun_path` लांबीत सामावत नाही असे असल्यास तशाच त्रुटी दिली जाते; एन्कोडिंगवेळी `sun_len` लिहिले जाते, लांबी पत्ता कुळ, पाथ व शेवटचा NUL कव्हर करते.
- `uds_bind` ला `EADDRINUSE` आल्यास आधी डेटाग्राम प्रोबने त्या पाथशी कनेक्ट करतो: अजूनही सॉकेट फाइल असून `ECONNREFUSED` परत करणारे पुरन्ये एंट्रीचेच हटवून पुन्हा प्रयत्न केले जाते, सक्रिय लिसनर, साधारण फाइल्स, डायरेक्टरी व सिम्बॉलिक लिंक तसेच ठेवले जातात.

### फाइल ऑपरेशन व डिस्क पूल

`fs` फिचर सुरू असणे आवश्यक आहे.

- `MacFile` `raw_fd`, `AsRawFd` व `Debug` प्रदान करतो. डिस्क्रिप्टर `Rc<OwnedFd>` मध्ये ठेवला जातो, इन-फ्लाइट ऑपरेशन आपले क्लोन धारण करतात, फ्यूचर रद्द करून हैंडल फेकून दिल्यावरही शेवटचा पकडणारा बंद करतो.
- `FsPool` `MacDriver::fs_pool` द्वारे आवश्यकताप्रमाणे सुरू केला जातो. `submit` `FsFuture` परत करतो, `submit_batch` इनपुट क्रमाने रेटलेले `Vec<FsFuture<R>>` परत करतो, त्यांचा आउटपुट `(FsOutcome, R)` असतो; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` व `worker_qos` निरीक्षणासाठी वापरले जातात.
- `FsOp` `nop`, `callback`, तसेच कॉलरकडून डिस्क्रिप्टर व बफर जिवंत असण्याची हमी आवश्यक असलेले असुरक्षित कंस्ट्रक्टर `read_at`, `write_at` प्रदान करतो. फ्यूचर लवकर फेकून देण्यात आल्यास रिंग स्लॉट कॅन्सेल फ्लॅगनुसार शॉर्टसर्किट केले जाते, तुटलेला लोड स्लॉटजवळ थांबतो, कोअर थ्रेड कमाली इव्हेंट ड्रेन करताना तो सोडतो.
- कोअर व वर्क थ्रेड यांच्यात दोन 256-स्लॉट सिंगल-प्रोड्युसर सिंगल-कन्झ्युमर रिंग आहेत, दोन्ही इंडेक्स प्रत्येकी 128-बाइट कॅश लाइन व्यापतात; वर्क थ्रेड सुट्टीत जाण्यापूर्वी व कोअर थ्रेड बेल वाजवण्यापूर्वी दोन्ही `SeqCst` फेंस चालवतात, ARM64 वर स्टोअर व लोड रिओर्डरिंगमुळे जागारे गमावले जाऊ नये यासाठी. वर्क थ्रेड ऑपरेशन panic कॅप्चर करून एरर कमाली जाहीर करतो, रिंग स्लॉट कायमचे गमावले जाऊ नये यासाठी.
- `MacDriver` `FsDriver` implement करते: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, तसेच `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin वर `O_DIRECT` नाही, `direct_supported` खरे परत करतो, उघडताना `F_NOCACHE` ने त्या डिस्क्रिप्टरचे युनायटेड बफर्ड कॅश बंद केले जाते, ही सूचना नाकारली तर उघडणेच अपयशी ठरते; `no_cache` फक्त शक्यतेनुसार कॅश बंद करतो. साधारण वाचन/लेखन अनुक्रमे `pread` व `pwrite` ने वर्क थ्रेडकडे सोपवले जाते, एका वेळीची लांबी `i32::MAX` पेक्षा जास्त नसते; `O_APPEND` असलेल्या हैंडलसाठी `write` वापरले जाते, कारण XNU `pwrite` वर अपेन्ड सिमॅंटिक्स टाकून देतो.
- `file_sync` च्या `SyncMode::Data` व `SyncMode::Barrier` `F_BARRIERFSYNC` वापरतात, `SyncMode::Full` `F_FULLFSYNC` वापरतो; व्हॉलमने संबंधित कमांड समर्थित नसल्यास `fsync` वर बॅकफॉल. `fs_sync_dir` `O_DIRECTORY` ने डायरेक्टरी उघडून `F_FULLFSYNC` चालवतो.
- `file_alloc` `F_PREALLOCATE` व `F_PEOFPOSMODE` ने लक्ष्य शेवटपर्यंत आरक्षण करतो, आधी सलगता आवश्यक ठेवून, अपयशावर सलगता काढून पुन्हा प्रयत्न करतो; `file_advise` `F_RDAHEAD` ने क्रमिक प्री-रीड टॉगल करतो, `Advise::DontNeed` थेट परत करतो.

### macOS-व्यतिरिक्त क्रॉस बिल्ड

non-macOS टार्गेटवर ड्रायव्हर, नेटवर्क व फाइल मॉड्यूल कम्पाइल केले जात नाहीत, फक्त `MacError` व `From<MacError> for io::Error` एक्सपोर्ट केले जातात, `platform` मॉड्यूलही नाही. वरच्या व्हॉर्कस्पेसमुळे Linux, Windows इत्यादी माहितीमध्यमांत क्रॉस-प्लॅटफॉर्म कम्पाइलेशन व तपासणी पूर्ण करता येते.
