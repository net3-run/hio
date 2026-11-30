[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio रनटाइम का macOS बैकएंड, जो सीधे `kqueue` के `kevent64` इंटरफ़ेस पर आधारित है, सिंगल-कोर निष्पादन लूप को टोपोलॉजी और सेवा-गुणवत्ता प्रबंधन, क्रॉस-थ्रेड जगाव, सॉकेट तैयारी कैश, TCP, UDP, यूनिक्स डोमेन सॉकेट और ऑन-डीमंड शुरू होने वाले फाइल पूल प्रदान करता है।

macOS में `eventfd` उपलब्ध नहीं है, और सॉकेट पर असिंक्रनस सबमिशन शुरू नहीं किया जा सकता। `hio_mac` एक `kqueue` डिस्क्रिप्टर द्वारा लूप को संचालित करता है, सबमिशन, हार्वेस्टिंग और जगाव सभी एक ही पथ पर अभिसरित होते हैं; साधारण फाइलें `kqueue` द्वारा संचालित नहीं की जा सकतीं, इन्हें ऑन-डीमंड शुरू होने वाले फाइल पूल थ्रेड को सौंपा जाता है।

## मुख्य विशेषताएँ

- एक-डिस्क्रिप्टर इवेंट लूप: कंबिशन, हार्वस्ट और वेकअप सभी एक ही `kqueue` साझा करते हैं; परिवर्तन 128 के बंडल में कर्नेल को सौंपे जाते हैं और `EV_ERROR` रिसेप्शन पढ़ा जाता है, इवेंट बैच की भी अधिकतम सीमा 128 ही है।
- एज-ट्रिगर तैयारी: प्रथम अपनाने पर `EVFILT_READ` और `EVFILT_WRITE` (`EV_CLEAR`) को अस्थायी रूप से संग्रहीत किया जाता है, अगली `submit_wait` चक्र में बैच रजिस्ट्रेशन सबमिट किया जाता है, स्थिर अवस्था में प्रेषण-प्राप्ति पर कोई परिवर्तन सबमिट नहीं होता; प्रत्येक सॉकेट सीधे `Rc<SockReady>` सिंगल-कोर कैश से जुड़ा है, गर्म पथ में लॉक-मुक्त है।
- क्रॉस-थ्रेड वेकअप: `MacWake` एक साझा वेकफ्लैग और रजिस्टर्ड `EVFILT_USER` को धारण करता है; जब लक्षित लूप चल रहा हो तो केवल फ्लैग बदला जाता है, जब लक्षित स्लीप या स्लीप के करीब हो तो तब `NOTE_TRIGGER` के माध्यम से कर्नेल में प्रवेश किया जाता है।
- सर्विस क्वालिटी प्लेसमेंट: `MacTopo` `hw.perflevel*` से परफ़ॉर्मेंस कोर और इफिशिएंसी कोर का विश्लेषण करता है, प्लेसमेंट पर `pthread` सर्विस क्वालिटी क्लास सेट करता है, और Mach कैश एफिनिटी हिंट जोड़ता है।
- वैकल्पिक डिस्क पूल: `FsPool` प्रथम फाइल संचालन पर शुरू होता है, वर्क थ्रेड `QOS_CLASS_USER_INITIATED` के साथ प्रदर्शन कोर पर निवास करता है, ताकि सिंक बस्ट में क्रॉस-क्लस्टर जगाव विलंब भुगतान से बचा जा सके; कोर और वर्क थ्रेड दो 128-बाइट एलाइन्ड सिंगल-प्रोड्यूसर सिंगल-कन्ज़्यूमर रिंग के माध्यम से संचार करते हैं, रिंग स्लॉट एक कैश लाइन तक सीमित हैं (`FsOp` ≤ 48 बाइट, `SubJob` और `DoneJob` ≤ 64 बाइट), निष्क्रिय `OpenPath` और `IovSet` बॉक्स पूल में वापस उपयोग हेतु लौटाए जाते हैं।
- सिंक डिस्ट्रक्शन: `MacFile` और `MacSock` का `Drop` कॉलिंग थ्रेड में डिफ़ॉल्ट `file_drop` / `sock_drop` के माध्यम से सीधे डिस्क्रिप्टर और तैयारी पंजीकरण मुक्त करता है, कोई कार्य आवंटित नहीं करता, और लूप निष्पादन पर निर्भर भी नहीं करता।
- ओरтогоनल फीचर स्लाइस: `net`, `tcp`, `udp`, `uds`, `fs` प्रत्येक स्वतंत्र रूप से गेटेड हैं, आवश्यकतानुसार संबंधित प्राइमरीव का उपयोग किया जाता है।

## फीचर गेटिंग

| विशेषता का नाम | सह-सक्रियण | नवीन क्षमताएँ                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| डिफ़ॉल्ट खाली विशेषता | नहीं       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | नहीं       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, सॉकेट तैयारी सारणी                                |
| `tcp`      | `net`    | `TcpDriver` कार्यान्वयन, `connectx` कनेक्शन स्थापना, सारणी-आधारित आदान-प्रदान, `kevent64_s::data` द्वारा संकेतित प्रबंधित पैकेट प्राप्ति                    |
| `udp`      | `net`    | `UdpDriver` कार्यान्वयन, 64-पैकेट बैच आदान-प्रदान, ECN आदान-प्रदान, कनेक्टेड सॉकेट गंतव्य सत्यापन                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` बहु-हैंडल परमाणु स्थानांतरण)                                    |
| `fs`       | नहीं       | `MacFile`, `FsOp`, `FsPool`, पूर्ण अक्रियालंबी फ़ाइल सूट सहित `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)    |
| `watch`    | नहीं       | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/पाइप) और `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | नहीं       | `ShmDriver` और `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | नहीं       | `ProcSpawnDriver` (`posix_spawnp` व्हाइटलिस्ट उत्तराधिकार, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | नहीं       | `TtyDriver` और `MacRawGuard`                                                                         |
| `signal`   | नहीं       | `SignalDriver` और `MacSignal` (`EVFILT_SIGNAL`)                                                     |

जब `fs` और `tcp` दोनों एक साथ चालू हों, `MacDriver` अतिरिक्त रूप से `SendFileDriver` का इम्प्लिमेंशन करता है, Darwin `sendfile` के माध्यम से फ़ाइल रेंज को सॉकेट में भेजता है।

## फ़ाइल लेआउट

- `src/lib.rs`: मॉड्यूल संरचना, फीचर गेटिंग और crate रूट से पब्लिक एक्सपोर्ट।
- `src/error.rs`: `MacError` और `io::Error` में कन्वर्ज़न।
- `src/topo.rs`: `MacTopo` टोपोलॉजी पार्सिंग और सर्विस क्वालिटी प्लेसमेंट, `MacClock`, `mono_now_ns`।
- `src/wake.rs`: साझा वेकफ्लैग और `EVFILT_USER` वेकअप इम्प्लिमेंशन `MacWake`।
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` और `kevent64` इवेंट लूप।
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, सॉकेट एड्रेस एन्कोडिंग और रेडीनेस वेट।
- `src/tcp.rs`: `TcpDriver`, `connectx` कनेक्शन, वेक्टर I/O, मैनेज्ड रिसीव और `sendfile`।
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x` बैच प्रोसेसिंग और पैकेट-बाय-पैकेट फ़ॉलबैक।
- `src/uds.rs`: `UdsDriver`, Unix डोमेन एड्रेस एन्कोडिंग और ओल्ड पाथ रिकवरी।
- `src/fs_pool.rs`: `FsPool`, सिंगल-प्रोड्यूसर सिंगल-कन्ज़्यूमर रिंग, `FsOp`, `FsFuture`, `FsOutcome`।
- `src/fs.rs`: `MacFile`, `FsDriver` और `SendFileDriver`।
- `examples/wake_cancel.rs`: क्रॉस-थ्रेड वेकअप, ऑक्सिलियरी ड्रेन, स्टेज्ड सबमिशन और आइडल रिक्लेम का डेमो।

## उपयोग और इंटरफ़ेस

नीचे दिया गया पूर्ण रननेबल उदाहरण `examples/wake_cancel.rs` संगत है:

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

### बेसिक ड्राइवर और क्रॉस-थ्रेड वेकअप

- `MacPlatform` `Platform` को इम्प्लिमेंट करता है, `probe_topo` `MacTopo` रिटर्न करता है, `new_driver` वर्तमान थ्रेड से बाइंड किया गया `Rc<MacDriver>` और क्रॉस-थ्रेड पासिंग योग्य `MacWake` बनाता है। `MacDriver::new` समतुल्य रूप से उपलब्ध है।
- `MacDriver` `IoDriver` को इम्प्लिमेंट करता है, `flush_submit`, `submit_wait`, `reclaim_idle` और `local_wake` प्रदान करता है। `submit_wait(None)` पूर्णता, वेकअप या सिग्नल तक रुकता है, `Some(d)` वेट अवधि को प्रतिबंधित करता है; `i32::MAX` सेकंड से अधिक की टाइमआउट कट जाते हैं।
- `MacDriver` में अतिरिक्त `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` और `register_aux_drain` उपलब्ध हैं। `net` चालू होने पर `ready_live_cnt`, `ready_seg_cnt` उपलब्ध होते हैं; `fs` चालू होने पर `fs_pool_started` और `fs_pool` उपलब्ध होते हैं।
- `AuxDrain::drain` इस राउंड में प्रोसेस किए गए एंट्री की संख्या रिटर्न करता है। `submit_wait` स्लीप से पहले और रिटर्न के बाद दोनों पर रजिस्टर्ड स्रोतों को एक-एक करके खाली करता है, इसलिए कोर थ्रेड द्वारा धकेले गए एंट्री को टाइमर का इंतज़ार नहीं करना होता, अन्य थ्रेडों द्वारा धकेले गए एंट्री वेकअप के साथ पहुँचते हैं।
- `MacWake` `RemoteWake` को इम्प्लिमेंट करता है, `wake` किसी भी थ्रेड से कॉल किया जा सकता है। हैंडल बंद होने के बाद कॉल नॉप बन जाता है; जब लक्षित लूप चल रहा हो तो केवल साझा फ्लैग सेट होता है, जब लक्षित आइडल हो तब `EVFILT_USER` ट्रिगर होता है।

### टोपोलॉजी प्रोबिंग और क्लॉक

- `MacTopo` `Topology` को इम्प्लिमेंट करता है, `hw.nperflevels` और `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` पढ़ता है, लेवल शून्य को परफ़ॉर्मेंस कोर और बाकी को इफिशिएंसी कोर लेबल करता है; इन ट्री की अनुपस्थिति पर `hw.logicalcpu`, `hw.ncpu` और `hw.physicalcpu` पर फ़ॉलबैक होता है।
- `pin_current` कोर प्रकार के अनुसार `QOS_CLASS_USER_INTERACTIVE` या `QOS_CLASS_UTILITY` सेट करता है, और `thread_affinity_policy` से कैश एफिनिटी टैग लिखता है; `pin_verify` एफिनिटी पॉलिसी पुनः पढ़ता है, कर्नेल में क्वेरी सपोर्ट न होने पर वर्तमान थ्रेड का सर्विस क्वालिटी हिंट उपयोग करता है।
- `MacClock` `Clock` को इम्प्लिमेंट करता है, `now_ns` और `mono_now_ns` दोनों `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` पढ़ते हैं। यह क्लॉक commpage द्वारा प्रोवाइड किया जाता है, सैंपलिंग सिस्टम कॉल में नहीं जाती, और प्रोसेस लैफ़टाइम तक मोनोटोनिक रहती है।
- `platform` मॉड्यूल केवल macOS बिल्ड में उपलब्ध है, `IS_NATIVE` सदैव सत्य है।

### जनरल सॉकेट और बफ़र

`net` फीचर चालू होना आवश्यक है।

- `UnboundSock` किसी लूप से अभी जुड़ा नहीं हुआ डिस्क्रिप्टर को एन्कैप्सुलेट करता है, `AsRawFd` और `AsFd` इम्प्लिमेंट करता है, `domain`, `sock_type` से प्रोटोकॉल फैमिली और प्रकार देख सकते हैं, और कोर के बीच by-value ट्रांसफ़र संभव है।
- `MacSock` एक ऐसे सॉकेट को दर्शाता है जिसे लूप ने अदोप्ट कर लिया है, `raw_fd`, `domain`, `sock_type` और `AsRawFd` प्रदान करता है। यह प्रकार क्रॉस-थ्रेड नहीं हो सकता, डिस्ट्रक्शन पर रेडी स्लॉट लौटाया जाता है।
- `MacBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` और `mapped_byte_cnt` प्रदान करता है; `MacManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` प्रदान करता है, और `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` तथा `SetLen` इम्प्लिमेंट करता है।
- `MacDriver` `NetDriver` को प्रदर्शित करता है, जो `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` और डिफ़ॉल्ट `sock_drop` प्रदान करता है। नए डिस्क्रिप्टर को एकसंग रूप में non-blocking, `FD_CLOEXEC` और `SO_NOSIGPIPE` सेट किया जाता है, और `SockCfg` के अनुसार एड्रेस पुनः उपयोग, `TCP_NODELAY`, प्रेषण-प्राप्ति बफ़र और `IPV6_V6ONLY` लागू किए जाते हैं।
- एड्रेस एन्कोडिंग `sin_len` या `sin6_len` में लिखी जाती है; डिकोडिंग के समय पहले वेरिफ़ाई किया जाता है कि लंबाई एड्रेस फैमिली और संबंधित वेरिएंट को कवर करने के लिए पर्याप्त है, फिर फ़ील्ड पढ़ी जाती हैं।

### TCP ट्रांसफ़र और फ़ाइल सेंडिंग

- `tcp` फीचर चालू होने पर, `MacDriver` `TcpDriver` को इम्प्लिमेंट करता है: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` और `tcp_shutdown`।
- `tcp_connect_with` सर्वप्रथम `connectx` कॉल करता है और पहला पैकेट SYN के साथ भेजता है; कर्नेल द्वारा कॉल रीजेक्ट होने पर साधारण `connect` और सेंड पर फ़ॉलबैक होता है। असिंक कनेक्शन पूरा होने पर `SO_ERROR` से सफलता और रिजेक्शन का विभाजन किया जाता है।
- वेक्टर I/O के लिए `readv` और `writev` का उपयोग होता है; 16 या कम `iovec` स्टैक पर रखे जाते हैं, इससे अधिक होने पर हीप पर ले जाए जाते हैं और `IOV_MAX` सीमा लागू होती है। `tcp_send_zc` Darwin पर ज़ीरो-कोपी पथ नहीं रखता, यह `tcp_send` के समान है।
- `tcp_recv_managed` रेडी इवेंट द्वारा लाए बाइट हिंट को पढ़ता है, आवश्यकता पर `FIONREAD` और एक `MSG_PEEK` से पुनः सत्यापन करता है, फिर हिंट के अनुसार न्यूनतम आकार का पूल ब्लॉक बोल्ट करता है; हिंट असफल होने पर पूल ब्लॉक लौटाया जाता है और पुनः स्लीप होता है।
- जब `fs` और `tcp` दोनों एक साथ चालू हों, `MacDriver::send_file_fd` और `SendFileDriver::send_file_raw` `sendfile` का उपयोग करके फ़ाइल रेंज को ट्रांसफ़र करते हैं। कर्नेल `EAGAIN` या सिग्नल इंटररप्शन पर भी पहले से प्रोसेस किए गए बाइट्स की संख्या लिखता है, लूप इसी आधार पर ऑफ़सेट आगे बढ़ाता है; शून्य-लंबाई रिक्वेस्ट कॉल से पहले ही रिटर्न कर जाती है।

### UDP बैच प्रोसेसिंग और ECN

`udp` फीचर चालू होना आवश्यक है।

- `MacDriver` `UdpDriver` को इम्प्लिमेंट करता है, जिसमें सिंक कॉन्फ़िग (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), असिंक सिंगल-पैकेट और बैच I/O (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) तथा नॉन-ब्लॉकिंग फ़ास्ट-पथ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) शामिल हैं।
- एक बैच की अधिकतम सीमा 64 डेटाग्राम है। `recvmsg_x` और `sendmsg_x` को प्रथम उपयोग पर `dlsym(RTLD_DEFAULT, ...)` द्वारा रिज़ॉल्व किया जाता है और प्रोसेस-लेवल कैश किया जाता है; सिंबल अनुपलब्ध या `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` रिटर्न होने पर पैकेट-बाय-पैकेट `recvmsg` और `sendmsg` पर फ़ॉलबैक होता है। डीबग बिल्ड में `HIO_MAC_UDP_NO_MSG_X` सेट करके फ़ॉलबैक पथ को फोर्स किया जा सकता है।
- `MsghdrX` XNU के `struct msghdr_x` के अनुसार घोषित है, कम्पाइल-टाइम असर्टन पब्लिक `msghdr` के हर फ़ील्ड ऑफ़सेट, कुल साइज़ और एलाइनमेंट को इस स्ट्रक्चर से पिन करते हैं।
- रिसीवर `IP_RECVTOS` या `IPV6_RECVTCLASS` के माध्यम से प्रति-पैकेट ट्राफ़िक क्लास पढ़ता है, कम-निम्न दो बिट ECN कोडपॉइंट के रूप में लिए जाते हैं; `set_tos_ecn` क्रमशः `IP_TOS` और `IPV6_TCLASS` में लिखता है।
- कनेक्टेड सॉकेट के बैच सेंड में पहले `getpeername` से पीर पढ़कर प्रति-पैकेट तुलना की जाती है, मैच न होने पर `EISCONN` रिपोर्ट किया जाता है, ताकि `sendmsg_x` कनेक्टेड फ़ास्ट-पथ पर डेस्टिनेशन एड्रेस को चुपचाप नजरंदाज़ न करे।
- `set_gro` रिक्वेस्ट स्वीकार करता है लेकिन कोएलेसंस नहीं करता, `gso_max_seg` 1 रिटर्न करता है; `udp_send_gso` हर सेगमेंट को स्वतंत्र डेटाग्राम के रूप में बैच कॉल को सौंपता है।

### Unix डोमेन सॉकेट

`uds` फीचर चालू होना आवश्यक है।

- `MacDriver` `UdsDriver` को इम्प्लिमेंट करता है, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` और `uds_shutdown` प्रदान करता है।
- पाथ गैर-खाली फ़ाइल-सिस्टम पाथ होना चाहिए: पहला बाइट NUL वाले abstract नाम को रीजेक्ट किया जाता है, आंतरिक NUL या पाथ + ट्रेलिंग NUL जो `sun_path` में समाविष्ट न हो सके उसकी लंबाई भी एरर देती है; एन्कोडिंग पर `sun_len` लिखा जाता है, लंबाई एड्रेस फैमिली, पाथ और ट्रेलिंग NUL को कवर करती है।
- `uds_bind` को `EADDRINUSE` मिलने पर पहले डेटाग्राम प्रोब से उस पाथ पर कनेक्ट किया जाता है: केवल वही पुरानी एंट्री हटाकर पुनः प्रयास किया जाता है जो अभी भी सॉकेट फ़ाइल है और `ECONNREFUSED` रिटर्न करती है; सक्रिय लिस्नर, सामान्य फ़ाइल, डायरेक्टरी और सिम्बोलिक लिंक उन्हीं स्थिति में रहते हैं।

### फ़ाइल ऑपरेशन और डिस्क पूल

`fs` फीचर चालू होना आवश्यक है।

- `MacFile` `raw_fd`, `AsRawFd` और `Debug` प्रदान करता है। डिस्क्रिप्टर `Rc<OwnedFd>` में संग्रहीत होता है, इन-फ्लाइट ऑपरेशन अपने क्लॉन धारण करते हैं, future रद्द करके हैंडल फेंकने के बाद भी अंतिम होल्डर ही बंद करता है।
- `FsPool` को `MacDriver::fs_pool` ऑन-डिमान्ड स्टार्ट करता है। `submit` `FsFuture` रिटर्न करता है, `submit_batch` इनपुट क्रम में संरचित `Vec<FsFuture<R>>` रिटर्न करता है, इनके आउटपुट `(FsOutcome, R)` होते हैं; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` और `worker_qos` निरीक्षण हेतु उपयोग होते हैं।
- `FsOp` `nop`, `callback` प्रदान करता है, तथा कॉलर को डिस्क्रिप्टर और बफ़र की सांक्षेपिकता का ज़िम्मेदार बनाने वाले असुरक्षित कंस्ट्रक्टर `read_at`, `write_at`। future का प्रारंभिक वियोजन होने पर रिंग-स्लॉट कैंसलेशन फ्लैग से शॉर्ट-सर्किट होता है, छोड़ी गई लोड स्लॉट के पास रुकती है, कोर थ्रेड कंप्लीशन इवेंट ड्रेन करते समय उसे रिलीज करता है।
- कोर और वर्कर थ्रेड के बीच दो 256-स्लॉट सिंगल-प्रोड्यूसर सिंगल-कन्ज़्यूमर रिंग हैं, दोनों इंडेक्स क्रमशः एक 128-बाइट कैश लाइन का उपयोग करते हैं; वर्कर थ्रेड स्लीप में जाने से पहले और कोर थ्रेड डॉरबेल बजाने से पहले दोनों `SeqCst` फ़ेंस चलाते हैं, ताकि ARM64 पर स्टोर/लोड रीऑर्डरिंग से वेकअप न खो जाए। वर्कर थ्रेड ऑपरेशन का पैनिक कैप्चर कर एरर कंप्लीशन प्रकाशित करता है, जिससे रिंग-स्लॉट स्थायी रूप से न खो जाए।
- `MacDriver` `FsDriver` को प्रदर्शित करता है: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, डिफ़ॉल्ट `file_drop`, साथ ही `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- Darwin में `O_DIRECT` उपलब्ध नहीं है, `direct_supported` सत्य रिटर्न करता है, खोलते समय `F_NOCACHE` से उस डिस्क्रिप्टर का यूनिफाइड बफ़र कैश बंद किया जाता है, इस हिंट का अस्वीकरण खोलने को विफल कर देता है; `no_cache` केवल बेस्ट-एफ़ॉर्ट कैश बंद करता है। साधारण रीड/राइट क्रमशः `pread` और `pwrite` से वर्कर थ्रेड को सौंपे जाते हैं, एक बार की लंबाई `i32::MAX` से अधिक नहीं; `O_APPEND` वाले हैंडल के लिए `write` का उपयोग होता है, क्योंकि XNU `pwrite` पर एपेंड सेमैंटिक्स को छोड़ देता है।
- `file_sync` का `SyncMode::Data` और `SyncMode::Barrier` `F_BARRIERFSYNC` से चलते हैं, `SyncMode::Full` `F_FULLFSYNC` से चलता है; वॉलुम संबंधित कमांड का सपोर्ट न करे तो `fsync` पर फ़ॉलबैक होता है। `fs_sync_dir` `O_DIRECTORY` से डायरेक्टरी खोलकर `F_FULLFSYNC` चलाता है।
- `file_alloc` `F_PREALLOCATE` और `F_PEOFPOSMODE` का उपयोग कर लक्षित अंत तक प्री-ऑलोकेशन करता है, पहले कंटिग्यूसीटी मांगी जाती है, विफल होने पर कंटिग्यूसीटी हटाकर पुनः प्रयास किया जाता है; `file_advise` `F_RDAHEAD` से क्रमिक प्री-रीड चालू/बंद करता है, `Advise::DontNeed` सीधे रिटर्न कर देता है।

### नॉन-macOS क्रॉस-बिल्ड

नॉन-macOS टार्गेट पर ड्राइवर, नेटवर्क और फ़ाइल मॉड्यूल का कम्पाइलेशन नहीं होता, केवल `MacError` और `From<MacError> for io::Error` एक्सपोर्ट होते हैं, `platform` मॉड्यूल भी उपस्थित नहीं होता है। इस प्रकार उच्च-स्तरीय वर्कस्पेस Linux, Windows जैसे पर्यावरण में क्रॉस-प्लेटफ़ॉर्म कम्पाइलेशन और जाँच पूरा कर सकते हैं।
