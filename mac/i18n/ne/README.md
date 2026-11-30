[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio रनटाइमको macOS ब्याकएन्ड, सिधै `kqueue` को `kevent64` इन्टरफेसमा आधारित, एकल-कोर निष्पादन लूपलाई टोपोलोजी र सेवा गुणस्तर प्रचालन, क्रास-थ्रेड जागेको, सकेट तयता cache, TCP, UDP, Unix डमेन सकेट र आवश्यकमार्फे सुरु हुने फाइल पूल प्रदान गर्छ।

macOS मा `eventfd` उपलब्ध छैन, र सकेटमा asynchronous submission सुरु गर्न सकिँदैन। `hio_mac` ले `kqueue` descriptor द्वारा लूप carry गर्छ; submission, harvest र जागेक सबै एउटै पथमा converge हुन्छन्; साधारण फाइलहरू `kqueue` द्वारा drive गर्न सकिँदैनन्, त्यसैले आवश्यकमार्फे सुरु हुने फाइल पूल thread मा handoff गरिन्छ।

## मुख्य विशेषताहरू

- एकल-वर्णनकर्ता इभेन्ट लूप：सबमिसन, पूरा भएका कार्यको संकलन र वेकअपले एउटै `kqueue` साझा गर्छन्; परिवर्तनहरू 128 वटाका ब्याचमा कर्नेललाई दिइन्छन् र `EV_ERROR` रसिदहरू पढिन्छन्, इभेन्ट ब्याचको सीमा पनि 128 नै हुन्छ。
- Edge-triggered तयता: पहिलो पटक adopt गर्दा `EVFILT_READ` र `EVFILT_WRITE` (`EV_CLEAR`) stage गर्ने, अर्को `submit_wait` batch मा submit register गर्ने, steady-state I/O मा पुनः change submit गर्दैन; प्रत्येक सकेट सिधै `Rc<SockReady>` एकल-कोर cache सँग direct link गर्छ, hot path lock-free हुन्छ।
- क्रस-थ्रेड वेकअप：`MacWake` ले साझ
- सेवा-गुणस्तर प्लेसमेन्ट：`MacTopo` ले `hw.perflevel*` बाट प्रदर्शन कोर र दक्षता कोर पार्स गर्छ, प्लेसमेन्ट गर्दा `pthread` सेवा-गुणस्तर वर्ग सेट गर्छ, र Mach क्यास आफिनिटी संकेत थप्छ।
- वैकल्पिक disk pool: `FsPool` पहिलो फाइल operation मा सुरु हुन्छ, worker thread `QOS_CLASS_USER_INITIATED` QoS लेवलमा performance core मा निवास गर्छ, sync burst को cross-cluster जागेक latency टाल्छ; core र worker thread दुई 128-byte aligned SPSC ring मार्फे communicate गर्छन्, ring slot एक cache line मा सीमित (`FsOp` ≤ 48 bytes, `SubJob` र `DoneJob` ≤ 64 bytes), idle `OpenPath` र `IovSet` box pool मा फर्काएर reuse हुन्छ।
- Sync destruct: `MacFile` र `MacSock` को `Drop` ले default `file_drop` / `sock_drop` मार्फे सिधै calling thread मा descriptor र तयता registration free गर्छ, task allocate गर्दैन, र loop चलिरहनु आवश्यक हुँदैन।
- परस्पर स्वतन्त्र फिचर खण्डहरू：`net`, `tcp`, `udp`, `uds`, `fs` प्रत्येक छुट्टै गेट गरिएका छन्, र आवश्यकतानुसार सम्बन्धित प्रिमिटिभहरू समावेश गरिन्छन्।

## फिचर गेटिङ

| विशेषता नाम | साथै सक्षम हुने | नयाँ क्षमता                                                                                           |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| डिफोल्ट खाली विशेषता | तोकिएन | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | तोकिएन | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, सोकेट तयारी तालिका                        |
| `tcp`      | `net`    | `TcpDriver` कार्यान्वयन, `connectx` संयोजन, सदिश प्रेषण-संदेश, `kevent64_s::data` सङ्केतमा आधारित प्रबन्धित पैकेट ग्राहण |
| `udp`      | `net`    | `UdpDriver` कार्यान्वयन, ६४-पैकेट बैच प्रेषण-संदेश, ECN प्रेषण-संदेश, जोडिएको सोकेट गन्तव्य सत्यापन      |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` बहु-ह्यान्डल एटमिक हस्तान्तरण)                    |
| `fs`       | तोकिएन | `MacFile`, `FsOp`, `FsPool`, सम्पूर्ण असमकालीन फाइल र `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | तोकिएन | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/पाइप) र `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | तोकिएन | `ShmDriver` र `MacShm` (`shm_open` + `mmap`)                                                         |
| `proc`     | तोकिएन | `ProcSpawnDriver` (`posix_spawnp` व्हाइटलिस्ट उत्तराधिकार, `Suspend`/`Resume`/`Kill`)               |
| `tty`      | तोकिएन | `TtyDriver` र `MacRawGuard`                                                                          |
| `signal`   | तोकिएन | `SignalDriver` र `MacSignal` (`EVFILT_SIGNAL`)                                                       |

`fs` र `tcp` दुवै सक्षम गर्दा, `MacDriver` ले थप रूपमा `SendFileDriver` कार्यान्वयन गर्छ र Darwin `sendfile` मार्फत फाइल खण्डलाई सकेटमा पठाउँछ।

## फाइल संरचना

- `src/lib.rs`：मोड्युल संगठन, फिचर गेटिङ र crate रूटका सार्वजनिक निर्यातहरू।
- `src/error.rs`：`MacError` र `io::Error` मा रूपान्तरण।
- `src/topo.rs`：`MacTopo` टोपोलोजी पार्सिङ र सेवा-गुणस्तर प्लेसमेन्ट, `MacClock`, `mono_now_ns`।
- `src/wake.rs`：साझा जाग्रत झन्डा र `EVFILT_USER` वेकअप कार्यान्वयन `MacWake`।
- `src/kqueue.rs`：`MacPlatform`, `MacDriver`, `AuxDrain` र `kevent64` इभेन्ट लूप।
- `src/net.rs`：`UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, सकेट ठेगाना इन्कोडिङ र तयारीको प्रतीक्षा।
- `src/tcp.rs`：`TcpDriver`, `connectx` मार्फत जडान स्थापना, भेक्टरयुक्त पठाउने र प्राप्त गर्ने, व्यवस्थापित प्याकेट प्राप्ति र `sendfile`।
- `src/udp.rs`：`UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` ब्याच प्रशोधन र प्रति-प्याकेट फलब्याक।
- `src/uds.rs`：`UdsDriver`, Unix डोमेन ठेगाना इन्कोडिङ र अप्रचलित पथ पुनःप्राप्ति।
- `src/fs_pool.rs`：`FsPool`, एकल-उत्पादक एकल-उपभोक्ता रिङ, `FsOp`, `FsFuture`, `FsOutcome`।
- `src/fs.rs`：`MacFile`, `FsDriver` र `SendFileDriver`।
- `examples/wake_cancel.rs`：क्रस-थ्रेड वेकअप, सहायक ड्रेन, अस्थायी रूपमा राखिएको सबमिसन र निष्क्रिय पुनःप्राप्तिको प्रदर्शन।

## प्रयोग र इन्टरफेसहरू

तलको पूर्ण रूपमा चलाउन सकिने उदाहरण `examples/wake_cancel.rs` सँग सम्बन्धित छ：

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

### आधारभूत ड्राइभर र क्रस-थ्रेड वेकअप

- `MacPlatform` ले `Platform` कार्यान्वयन गर्छ, `probe_topo` ले `MacTopo` फर्काउँछ, र `new_driver` ले हालको थ्रेडसँग बाँधिएको `Rc<MacDriver>` तथा थ्रेडहरूबीच पठाउन सकिने `MacWake` सिर्जना गर्छ। `MacDriver::new` समकक्ष रूपमा प्रयोग गर्न सकिन्छ।
- `MacDriver` ले `IoDriver` कार्यान्वयन गर्छ र `flush_submit`, `submit_wait`, `reclaim_idle` तथा `local_wake` उपलब्ध गराउँछ। `submit_wait(None)` ले काम पूरा हुने, वेकअप हुने वा सिग्नल आउँञ्जेल पर्खिन्छ, `Some(d)` ले प्रतीक्षा अवधि सीमित गर्छ; `i32::MAX` सेकेन्डभन्दा लामो टाइमआउट काटिन्छ।
- `MacDriver` मा थप `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` र `register_aux_drain` छन्। `net` सक्षम गरेपछि `ready_live_cnt` र `ready_seg_cnt` उपलब्ध हुन्छन्; `fs` सक्षम गरेपछि `fs_pool_started` र `fs_pool` उपलब्ध हुन्छन्।
- `AuxDrain::drain` ले यस चरणमा प्रशोधन गरिएका प्रविष्टिहरूको सङ्ख्या फर्काउँछ। `submit_wait` ले सुत्नुअघि र फर्किएपछि दर्ता गरिएका स्रोतहरूलाई एक-एकपटक ड्रेन गर्छ, त्यसैले कोर थ्रेडले धकेलिएका प्रविष्टिहरूलाई टाइमरको प्रतीक्षा गर्नुपर्दैन, अन्य थ्रेडहरूले धकेलिएका प्रविष्टिहरू वेकअपसँगै आइपुग्छन्।
- `MacWake` ले `RemoteWake` कार्यान्वयन गर्छ र `wake` लाई कुनै पनि थ्रेडबाट कल गर्न सकिन्छ। ह्यान्डल बन्द भएपछि कल नो-अप हुन्छ; लक्ष्य लूप चलिरहेको बेला साझा झन्डा मात्र सेट गरिन्छ, लक्ष्य निष्क्रिय रहेको बेलामा मात्र `EVFILT_USER` ट्रिगर गरिन्छ।

### टोपोलोजी पत्ता लगाउने र घडी

- `MacTopo` ले `Topology` कार्यान्वयन गर्छ, `hw.nperflevels` तथा `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` पढ्छ, स्तर शून्यलाई प्रदर्शन कोर र बाँकीलाई दक्षता कोरका रूपमा चिन्ह लगाउँछ; त्यो ट्री नभएमा `hw.logicalcpu`, `hw.ncpu` र `hw.physicalcpu` मा फलब्याक गर्छ।
- `pin_current` ले कोरको प्रकारअनुसार `QOS_CLASS_USER_INTERACTIVE` वा `QOS_CLASS_UTILITY` सेट गर्छ र `thread_affinity_policy` मार्फत क्यास आफिनिटी ट्याग लेख्छ; `pin_verify` ले आफिनिटी नीति पढेर जाँच्छ, कर्नेलले क्वेरी समर्थन नगरेमा हालको थ्रेडको सेवा-गुणस्तर संकेत प्रयोग गर्छ।
- `MacClock` ले `Clock` कार्यान्वयन गर्छ, `now_ns` र `mono_now_ns` दुवैले `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` पढ्छन्। यो घडी commpage बाट उपलब्ध हुन्छ, नमुना लिँदा सिस्टम कलमा प्रवेश गर्दैन र प्रक्रियाको सम्पूर्ण आयुभर मोनोटोनिक रहन्छ।
- `platform` मोड्युल macOS बिल्डहरूमा मात्र हुन्छ र `IS_NATIVE` सधैँ सत्य हुन्छ।

### सामान्य सकेट र बफरहरू

`net` फिचर सक्षम गर्नुपर्छ।

- `UnboundSock` ले अझै कुनै लूपको स्वामित्वमा नरहेको वर्णनकर्तालाई समेट्छ, `AsRawFd` र `AsFd` कार्यान्वयन गर्छ, `domain` र `sock_type` बाट प्रोटोकल परिवार तथा प्रकार हेर्न सकिन्छ, र यसलाई कोरहरूबीच मानअनुसार सार्न सकिन्छ।
- `MacSock` लूपले अपनाएको सकेट हो र यसले `raw_fd`, `domain`, `sock_type` तथा `AsRawFd` उपलब्ध गराउँछ। यो प्रकार थ्रेडहरूबीच सार्न मिल्दैन र नष्ट हुँदा तयारी स्लट फर्काउँछ।
- `MacBufPool` ले `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` र `mapped_byte_cnt` उपलब्ध गराउँछ; `MacManagedBuf` ले `len`, `cap`, `is_empty`, `class`, `as_slice` उपलब्ध गराउँछ र `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` तथा `SetLen` कार्यान्वयन गर्छ।
- `MacDriver` ले `NetDriver` implement गर्छ, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` र default `sock_drop` प्रदान गर्छ। नयाँ descriptor सबै non-blocking, `FD_CLOEXEC` र `SO_NOSIGPIPE` मा set गरिन्छ, र `SockCfg` अनुसार address reuse, `TCP_NODELAY`, send/receive buffer र `IPV6_V6ONLY` apply गरिन्छ।
- ठेगाना इन्कोडिङले `sin_len` वा `sin6_len` लेख्छ; डिकोड गर्दा लम्बाइले ठेगाना परिवार र सम्बन्धित भेरियन्टलाई छोप्न पर्याप्त छ कि छैन पहिले प्रमाणित गरिन्छ, त्यसपछि मात्र फिल्डहरू पढिन्छन्।

### TCP ट्रान्सपोर्ट र फाइल पठाउने

- `tcp` फिचर सक्षम गरेपछि `MacDriver` ले `TcpDriver` कार्यान्वयन गर्छ：`tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` र `tcp_shutdown`।
- `tcp_connect_with` ले पहिले `connectx` कल गर्छ र पहिलो प्याकेटलाई SYN सँगै पठाउँछ; कर्नेलले त्यो कल अस्वीकार गरेमा सामान्य `connect` र त्यसपछि पठाउने विधिमा फलब्याक गर्छ। एसिङ्क्रोनस जडान स्थापना पूरा भएपछि `SO_ERROR` बाट सफलता र अस्वीकार छुट्याइन्छ।
- भेक्टरयुक्त पठाउने र प्राप्त गर्ने काममा `readv` र `writev` प्रयोग गरिन्छ; 16 वटासम्मका `iovec` स्ट्याकमा राखिन्छन्, त्योभन्दा बढी भएमा हिपमा सारिन्छ र `IOV_MAX` को सीमा लागू हुन्छ। Darwin मा `tcp_send_zc` को शून्य-कपी मार्ग हुँदैन र यो `tcp_send` जस्तै हुन्छ।
- `tcp_recv_managed` ले तयारी इभेन्टसँग आएको बाइट संकेत पढ्छ, आवश्यक भएमा `FIONREAD` र एकपटक `MSG_PEEK` बाट पुनः जाँच्छ, अनि संकेतअनुसार सबैभन्दा सानो आकारको पूल ब्लक उधारो लिन्छ; संकेत अनुसार डेटा नभेटिएमा पूल ब्लक फर्काउँछ र फेरि सुत्छ।
- `fs` र `tcp` दुवै सक्षम गर्दा `MacDriver::send_file_fd` र `SendFileDriver::send_file_raw` ले फाइल खण्ड सार्न `sendfile` प्रयोग गर्छन्। `EAGAIN` वा सिग्नलले अवरोध गरेको अवस्थामा पनि कर्नेलले अगाडि बढिसकेका बाइटहरूको सङ्ख्या लेख्छ र लूपले त्यसैका आधारमा अफसेट अगाडि बढाउँछ; शून्य-लम्बाइ अनुरोधहरू कल गर्नुअघि नै सीधै फर्किन्छन्।

### UDP ब्याच प्रशोधन र ECN

`udp` फिचर सक्षम गर्नुपर्छ।

- `MacDriver` ले `UdpDriver` कार्यान्वयन गर्छ, जसमा सिङ्क्रोनस कन्फिगरेसन（`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`）, एसिङ्क्रोनस एकल-प्याकेट तथा ब्याच पठाउने-प्राप्त गर्ने（`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`）र ननब्लकिङ द्रुत मार्गहरू（`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`）समावेश छन्।
- एउटा ब्याचको सीमा 64 डेटाग्राम हुन्छ। `recvmsg_x` र `sendmsg_x` लाई पहिलो प्रयोगमा `dlsym(RTLD_DEFAULT, ...)` मार्फत रिजोल्भ गरिन्छ र प्रक्रियागत रूपमा क्यास गरिन्छ; सिम्बल नभेटिएमा वा `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` फर्किएमा प्रति-प्याकेट `recvmsg` र `sendmsg` मा फलब्याक गरिन्छ। डिबग बिल्डमा `HIO_MAC_UDP_NO_MSG_X` सेट गरेर फलब्याक मार्ग अनिवार्य गर्न सकिन्छ।
- `MsghdrX` लाई XNU को `struct msghdr_x` अनुसार घोषणा गरिएको छ र कम्पाइल-समय दाबीहरूले सार्वजनिक `msghdr` को प्रत्येक फिल्ड अफसेट तथा समग्र आकार र एलाइनमेन्टलाई यस संरचनामा निश्चित गर्छन्।
- प्राप्त गर्ने पक्षले `IP_RECVTOS` वा `IPV6_RECVTCLASS` मार्फत प्रत्येक प्याकेटको ट्राफिक क्लास पढ्छ र तल्ला दुई बिटलाई ECN कोडपोइन्टका रूपमा लिन्छ; `set_tos_ecn` ले क्रमशः `IP_TOS` र `IPV6_TCLASS` मा लेख्छ।
- जडित सकेटहरूको ब्याच पठाउने काममा पहिले `getpeername` बाट पिएर पढिन्छ र प्रत्येक प्याकेटसँग तुलना गरिन्छ, नमिलेमा `EISCONN` रिपोर्ट गरिन्छ, जसले `sendmsg_x` ले जडानको द्रुत मार्गमा गन्तव्य ठेगाना मौन रूपमा बेवास्ता गर्ने सम्भावना हटाउँछ।
- `set_gro` ले अनुरोध स्वीकार गर्छ तर मर्जिङ कार्यान्वयन गर्दैन, `gso_max_seg` ले 1 फर्काउँछ; `udp_send_gso` ले प्रत्येक सेगमेन्टलाई स्वतन्त्र डेटाग्रामका रूपमा ब्याच कललाई दिन्छ।

### Unix डोमेन सकेट

`uds` फिचर सक्षम गर्नुपर्छ।

- `MacDriver` ले `UdsDriver` कार्यान्वयन गर्छ र `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` तथा `uds_shutdown` उपलब्ध गराउँछ।
- पथ खाली नभएको फाइलसिस्टम पथ हुनुपर्छ：पहिलो बाइट NUL भएका एब्स्ट्र्याक्ट नामहरू अस्वीकार गरिन्छन्, भित्री NUL तथा अन्त्यको NUL समेत राख्दा पथ `sun_path` भित्र नअटाउने लम्बाइहरूले पनि त्रुटि दिन्छन्; इन्कोड गर्दा `sun_len` लेखिन्छ र लम्बाइले ठेगाना परिवार, पथ तथा अन्त्यको NUL लाई समेट्छ।
- `uds_bind` लाई `EADDRINUSE` भेटिएमा पहिले डेटाग्राम प्रोबबाट त्यस पथमा जडान गरिन्छ：अझै पनि सकेट फाइल रहेका र `ECONNREFUSED` फर्काउने अप्रचलित प्रविष्टिहरू मात्र मेटाएर पुनः प्रयास गरिन्छ, सक्रिय सुन्ने प्रक्रियाहरू, सामान्य फाइलहरू, डाइरेक्टरीहरू र सिम्बोलिक लिङ्कहरू यथावत् राखिन्छन्।

### फाइल अपरेसन र डिस्क पूल

`fs` फिचर सक्षम गर्नुपर्छ।

- `MacFile` ले `raw_fd`, `AsRawFd` र `Debug` उपलब्ध गराउँछ। वर्णनकर्ता `Rc<OwnedFd>` मा राखिन्छ, चलिरहेका अपरेसनहरूले आफ्नै क्लोन राख्छन्, future रद्द गरी ह्यान्डल फालिएपछि पनि अन्तिम स्वामिले नै यसलाई बन्द गर्छ।
- `FsPool` लाई `MacDriver::fs_pool` ले आवश्यकतानुसार सुरु गर्छ। `submit` ले `FsFuture` फर्काउँछ, `submit_batch` ले इनपुट क्रमअनुसार मिलाइएको `Vec<FsFuture<R>>` फर्काउँछ र तिनीहरू सबैको आउटपुट `(FsOutcome, R)` हुन्छ; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` र `worker_qos` अवलोकनका लागि प्रयोग गरिन्छन्।
- `FsOp` ले `nop`, `callback` तथा वर्णनकर्ता र बफर जीवित रहने ग्यारेन्टी कलकर्ताले दिनुपर्ने असुरक्षित कन्स्ट्रक्टरहरू `read_at`, `write_at` उपलब्ध गराउँछ। future अगावै फालिएमा रिङ स्लटको रद्द झन्डाअनुसार शर्टसर्किट गरिन्छ, छोडिएको पेलोड स्लटको छेउमा राखिन्छ र कोर थ्रेडले पूर्णता इभेन्टहरू ड्रेन गर्दा यसलाई रिलिज गर्छ।
- कोर र कार्यकर्ता थ्रेडहरूबीच 256 स्लट भएका दुईवटा एकल-उत्पादक एकल-उपभोक्ता रिङ हुन्छन् र दुई इन्डेक्समध्ये प्रत्येकले छुट्टै 128-बाइट क्यास लाइन ओगट्छ; कार्यकर्ता थ्रेड सुत्नुअघि र कोर थ्रेड डोरबेल बजाउनुअघि दुवैले `SeqCst` फेन्स कार्यान्वयन गर्छन्, जसले ARM64 मा स्टोर र लोडको पुनःक्रमणका कारण वेकअप हराउन दिँदैन। कार्यकर्ता थ्रेडले अपरेसनको प्यानिक समात्छ र त्रुटिसहितको पूर्णता प्रकाशित गर्छ, जसले रिङ स्लट स्थायी रूपमा हराउन दिँदैन।
- `MacDriver` ले `FsDriver` implement गर्छ: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, र `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- Darwin मा `O_DIRECT` हुँदैन, `direct_supported` ले सत्य फर्काउँछ र खोल्दा `F_NOCACHE` बाट त्यस वर्णनकर्ताको युनिफाइड बफर क्यास बन्द गरिन्छ, यो संकेत अस्वीकार भएमा खोल्ने काम असफल हुन्छ; `no_cache` ले क्यास बन्द गर्ने सर्वोत्तम प्रयास मात्र गर्छ। सामान्य पढाइ र लेखाइ क्रमशः `pread` र `pwrite` मार्फत कार्यकर्ता थ्रेडलाई दिइन्छ र एकपटकको लम्बाइ `i32::MAX` भन्दा बढी हुँदैन; `O_APPEND` भएका ह्यान्डलहरूमा `write` प्रयोग गरिन्छ, किनकि XNU ले `pwrite` मा एपेन्ड सेमान्टिक्स हटाइदिन्छ।
- `file_sync` को `SyncMode::Data` र `SyncMode::Barrier` ले `F_BARRIERFSYNC` प्रयोग गर्छन्, `SyncMode::Full` ले `F_FULLFSYNC` प्रयोग गर्छ; भोल्युमले सम्बन्धित आदेश समर्थन नगरेमा `fsync` मा फलब्याक गरिन्छ। `fs_sync_dir` ले `O_DIRECTORY` सहित डाइरेक्टरी खोलेपछि `F_FULLFSYNC` कार्यान्वयन गर्छ।
- `file_alloc` ले `F_PREALLOCATE` र `F_PEOFPOSMODE` प्रयोग गरी लक्ष्यको अन्त्यसम्म स्थान आरक्षित गर्छ, पहिले निरन्तरता अनिवार्य गर्छ र असफल भएमा निरन्तरता हटाएर पुनः प्रयास गर्छ; `file_advise` ले `F_RDAHEAD` बाट अनुक्रमिक रिडअहेड सुरु वा बन्द गर्छ, `Advise::DontNeed` भने सीधै फर्किन्छ।

### गैर-macOS क्रस-बिल्ड

गैर-macOS लक्ष्यहरूमा ड्राइभर, नेटवर्क र फाइल मोड्युलहरू कम्पाइल गरिँदैनन्, केवल `MacError` र `From<MacError> for io::Error` निर्यात गरिन्छ र `platform` मोड्युल पनि हुँदैन। त्यसैले माथिल्लो वर्कस्पेसले Linux, Windows जस्ता वातावरणमा क्रस-प्लेटफर्म कम्पाइलेसन र जाँच पूरा गर्न सक्छ।
