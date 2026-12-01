# hio_mac

hio रनटाइमको macOS ब्याकएन्ड, क्युको `kqueue` को `kevent64` इन्टरफेसमा सिधै आधारित छ, एकल-कोर चलाइ लुपलाई टोपोलोजी र सेवा गुणस्तर व्यवस्थापन, क्रस-थ्रेड जगाउने, सकेट तयारी क्यास, TCP, UDP, यूनिकस डमेन सकेट र आवश्यकानुसार सुरु हुने फाइल पूल उपलब्ध गर्छ।

macOS मा `eventfd` छैन, र सकेटमा असिंक सिबमिसन गर्दैन। `hio_mac` ले एउटा `kqueue` डिस्क्रिप्टरबाट लुप धान्छ; सिबमिसन, कसाइ र जगाउने सबै एउटै बाटामा एकीकृत हुन्छ; साधारण फाइलहरू `kqueue` ले सञ्चालन गर्न सक्दैनन्, आवश्यकानुसार सुरु हुने फाइल पूल थ्रेडमा दिन्छ।

## मुख्य विशेषताहरू

- एकल-वर्णनकर्ता इभेन्ट लूप：सबमिसन, पूरा भएका कार्यको संकलन र वेकअपले एउटै `kqueue` साझा गर्छन्; परिवर्तनहरू 128 वटाका ब्याचमा कर्नेललाई दिइन्छन् र `EV_ERROR` रसिदहरू पढिन्छन्, इभेन्ट ब्याचको सीमा पनि 128 नै हुन्छ。
- किनार-ट्रिगर तयारी: पहिलो अवलोकनमा `EVFILT_READ` र `EVFILT_WRITE` (`EV_CLEAR`) राख्छ, अर्को `submit_wait` चक्रमा समूहबद्ध रूपमा दर्ता गर्छ, स्थिर अवस्थामा पढाइ-लेखनले अब परिवर्तन दर्ता गर्दैन; ह्यान्डल ब्र्यापेरले इन्जिनको `hio_reactor::Sock` साझा गर्छ, सिधै `Rc<SockReady>` एकल-कोर क्यासमा जोड्छ, ग्राही पाथमा लक हुँदैन। दर्ता सफल पछि खपत-पूर्वभाग अनुसार सिधै `set_registered(true)` लेख्छ, अब `udata` डिकोड वा टेबल खोज गर्दैन, जोडी फिल्टरको चिन्ह लागत र परिवर्तन लम्बाइ स्वतन्त्र हुन्छ; खपत-पूर्वभाग `change_head` संकेतकद्वारा अघि बढ्छ, पछाडि सार्दैन। पूर्वभाग जोडीबीचमा टुट्यो भने त्यो जोडी अनिर्णीत बन्छ र खपत संख्या मात्र घटाइन्छ; सकेट रिजर्नमा उसका परिवर्तनमा शव-चिन्ह मात्र राखेर सम्बन्धित अनिर्णीत हटाइन्छ, पछाडि अर्को दर्तामा एउटै पटक सङ्कुचित हुन्छ, हरेक सकेटका लागि बाँकी सूचक पुनर्व्यवस्थित गर्दैन।
- खण्डगत ढिला रिजर्न: डिस्क्रिप्टर जोडा खोल्दै गरेको लुपमा छँदा, रिजर्न घटक आफ्नो अन्तर्गतको लुपअनुसार समूहीकरण गरेर सङ्कलनमा राखिन्छ; हरेक चक्रमा त्यो लुपको समूह मात्र लिन्छ, अन्य लुपका अपेक्षित रिजर्न खोजमा सहभागी हुँदैनन्, हराएका लुपका समूहलाई कर्नल पूरा हुनुअघि यस थ्रेडले एकरूपमा रिजर्न गर्छ।
- आधार-पेज र एलाइनमेन्ट अनुकूलन: `getattrlistbulk` को ब्याच बफर `hio_buf::page_byte()` मा माथि तिर फर्किन्छ, भोल्युम जानकारी `statfs` ले ब्लक आकार रिपोर्ट गर्दा आधार-पेजमा फर्किन्छ; `F_PREALLOCATE` दायरा `hio_buf::io_align()` (4 KiB भन्दा कम नभएको आधार-पेज) बाहिरतिर फर्किन्छ, अब 4 KiB लाई एपल सिलिकनको पेज आकार मान्दैन।
- क्रस-थ्रेड वेकअप：`MacWake` ले साझ
- सेवा गुणस्तर प्रयोग: `MacTopo` ले `hw.perflevel*` बाट प्रफर्मान्स कोर र इफिसिएन्सी कोर पार्स गर्छ, प्रयोगमा `pthread` सेवा गुणस्तर क्लास सेट गर्छ, र मेक कस एफिनิตี้ सुझाव जोड्छ; इभेन्ट लुपले `QOS_CLASS_USER_INTERACTIVE` लिन्छ, ब्लकिङ काम थ्रेडहरू `background_worker_init` बाट `QOS_CLASS_UTILITY` लिन सक्छन्, कर्नलले अस्वीकार गर्दा वारिसा क्लास मात्र राखिन्छ; डिसक पूलको वर्कर क्लास `hio_fsblock` ले आफै पत्ता लगाउँछ।
- वैकल्पिक डिसक पूल: `hio_fsblock::FsPool` पहिलो फाइल संस्कृतिमा सुरु हुन्छ, काम थ्रेडहरू `QOS_CLASS_USER_INITIATED` लाई प्रफर्मान्स कोरमा बस्छन्, सिङ्क्रोन बर्स्टले क्रस-क्लसटर जगाउने ढिलाइ तिर्नबाट बचाउँछ; कोर र काम थ्रेडहरू दुईवटा 128 बाइट एलाइन्ड एक्स्ट-प्राड्युसर एक्स्ट-क्युम्स रिंगद्वारा सञ्चार गर्छन्, रिंग स्लट एउटा कस लाइनमा सीमित छ (`FsOp` ≤ 48 बाइट, `SubJob` र `DoneJob` ≤ 64 बाइट), खाली `OpenPath` र `IovSet` बक्सहरू पूलमा फर्काएर पुनः प्रयोग गरिन्छ।
- Sync destruct: `MacFile` र `MacSock` को `Drop` ले default `file_drop` / `sock_drop` मार्फे सिधै calling thread मा descriptor र तयता registration free गर्छ, task allocate गर्दैन, र loop चलिरहनु आवश्यक हुँदैन।
- परस्पर स्वतन्त्र फिचर खण्डहरू：`net`, `tcp`, `udp`, `uds`, `fs` प्रत्येक छुट्टै गेट गरिएका छन्, र आवश्यकतानुसार सम्बन्धित प्रिमिटिभहरू समावेश गरिन्छन्।

## फिचर गेटिङ

| विशेषता नाम | साथै सक्षम हुने | नयाँ क्षमता                                                                                           |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| डिफोल्ट खाली फिचर | कुनै छैन | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain` |
| `net` | कुनै छैन | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor` साझा तयारी टेबल |
| `tcp`      | `net`    | `TcpDriver` कार्यान्वयन, `connectx` संयोजन, सदिश प्रेषण-संदेश, `kevent64_s::data` सङ्केतमा आधारित प्रबन्धित पैकेट ग्राहण |
| `udp`      | `net`    | `UdpDriver` कार्यान्वयन, ६४-पैकेट बैच प्रेषण-संदेश, ECN प्रेषण-संदेश, जोडिएको सोकेट गन्तव्य सत्यापन      |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` बहु-ह्यान्डल एटमिक हस्तान्तरण)                    |
| `fs` | कुनै छैन | `MacFile`, `hio_fsblock` को `FsOp`/`FsPool`, सम्पूर्ण असिंक फाइल र `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | तोकिएन | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/पाइप) र `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | तोकिएन | `ShmDriver` र `MacShm` (`shm_open` + `mmap`)                                                         |
| `proc`     | तोकिएन | `ProcSpawnDriver` (`posix_spawnp` व्हाइटलिस्ट उत्तराधिकार, `Suspend`/`Resume`/`Kill`)               |
| `tty`      | तोकिएन | `TtyDriver` र `MacRawGuard`                                                                          |
| `signal`   | तोकिएन | `SignalDriver` र `MacSignal` (`EVFILT_SIGNAL`)                                                       |

`fs` र `tcp` दुवै सक्षम गर्दा, `MacDriver` ले थप रूपमा `SendFileDriver` कार्यान्वयन गर्छ र Darwin `sendfile` मार्फत फाइल खण्डलाई सकेटमा पठाउँछ।

## फाइल संरचना

- `src/lib.rs`：मोड्युल संगठन, फिचर गेटिङ र crate रूटका सार्वजनिक निर्यातहरू।
- `src/tune.rs`: प्लेटफर्म-स्वतन्त्र शुद्ध तर्क: सेवा गुणस्तर क्लास नक्सा, पर्वाउने टाइमआउट टिकमा फर्किने, `io_align` दायरा फर्किने र पत्ता-लगाउनमा फर्किने, डार्विन बाहेक हस्तमा एकल-टेस्ट गर्न सकिन्छ।
- `src/topo.rs`: `MacTopo` टोपोलोजी पार्स र सेवा गुणस्तर प्रयोग, आधार-पेज र कम-ब्याट्री पत्ता लगाउन, `MacClock`, `mono_now_ns`।
- `src/wake.rs`：साझा जाग्रत झन्डा र `EVFILT_USER` वेकअप कार्यान्वयन `MacWake`।
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` र `kevent64` इभेन्ट लुप, साझा तयारी अवस्था `ReactorInner`; राखी सूची `change_head` संकेतक र शव-चिन्हले सकेट-दर-सकेट सार्ने हटाउँछ, सहायक खाली-गर्ने दर्ता `hio_posix::aux` पुनः प्रयोग गर्छ।
- `src/watch.rs`: डाइरेक्टरी, प्रक्रिया-समाप्त र बेस डिस्क्रिप्टर नजर-सुन्ने `WatchDriver` कार्यान्वयन; स्लट टेबल `hio_slab::GenSlab` पुनः प्रयोग गर्छ, नजर-सुन्ने टोकनमा माथिल्लो बिटमा नजर चिन्ह राख्छ।
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` कार्यान्वयन, र `NetDriver` / `NetStdDriver` को साझा इन्जिनमा अग्रसरण।
- `src/tcp.rs`: `TcpDriver` अग्रसरण, `connectx` जोड, `sendfile` र `StreamVecHost` को `writev` प्रकीर्ण पठाउने।
- `src/udp.rs`: `UdpDriver` अग्रसरण र `UdpBatchHost` को `recvmsg_x`/`sendmsg_x` ब्याच प्रक्रिया र प्याकेट-दर-प्याकेट फर्किने।
- `src/uds.rs`: `UdsDriver` अग्रसरण; यूनिकस डमेन ठेगाना, बाँध र पुरानो बाटो सफाई साझा इन्जिन र `hio_posix::uds` ले प्रदान गर्छन्।
- `src/fs.rs`: अपाकृत `MacFile` ह्यान्डल, `FsBlockHost` बाँध, `FsDriver` र `SendFileDriver` अग्रसरण; `file_alloc` ले डिसक पूलमा दिनुअघि दायरा `io_align` मा फर्काउँछ, डिसक पूल र सामान्य फाइल संस्कृति `hio_fsblock` बाट, POSIX फाइल सहायक `hio_posix` बाट।
- `src/fs_bulk.rs`: `FsBulkDirDriver` को `getattrlistbulk` ब्याच स्क्यान र भोल्युम जानकारी पढ्ने; ब्याच बफर आधार-पेजमा माथि तिर फर्किन्छ।
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` माउन्ट टेबल स्न्यापसट र फरक मर्ज (`hio_trait::diff_mount_li` पुनः प्रयोग, शेष र कुल क्षमता परिवर्तन दुवै पुनः-माउन्ट मानिँदैन); ह्यान्डल स्लट `hio_slab::GenSlab` पुनः प्रयोग गर्छ, भोल्युम ब्लक आकार छैन भने `hio_buf::page_byte()` मा फर्किन्छ।
- `examples/wake_cancel.rs`：क्रस-थ्रेड वेकअप, सहायक ड्रेन, अस्थायी रूपमा राखिएको सबमिसन र निष्क्रिय पुनःप्राप्तिको प्रदर्शन।

## प्रयोग र इन्टरफेसहरू

तलको पूर्ण रूपमा चलाउन सकिने उदाहरण `examples/wake_cancel.rs` सँग सम्बन्धित छ：

```rust
//! एउटै macOS इभेन्ट लुपमा क्रस-थ्रेड जगाउने, सहायक खाली-गर्ने र राखी दर्ता।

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

  /// प्रेषकलाई चलाउन दिने समय।
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// प्रेषकद्वारा दुई जगाउने बीचको अन्तराल।
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// प्रदर्शन समापनको छोटो पर्वाउने सीमा।
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// उत्पादकले हरेक जगाउनेमा थप्ने प्रविष्टि संख्या।
  const ITEM_CNT: usize = 3;

  /// लुपले हरेक पर्वाउनेअगाडि-पछाडि खाली गर्ने सहायक स्रोत।
  struct DrainHook {
    /// उत्पादकले थपेको तर लुपले अझै रिजर्न नगरेको प्रविष्टि संख्या।
    pending: Arc<AtomicUsize>,
    /// यो हुकले लुपको जीवनकालभित्र रिजर्न गर्ने प्रविष्टि संख्या।
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// प्रदर्शन चलाउने।
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS ले थ्रेड id बन्द गर्न सक्दैन, प्रयोगमा छानिएको कोरको सेवा गुणस्तर क्लास फर्याल गर्छ,
    // र त्यसको जोडमा मेक कस एफिनิตี้ सुझाव जोड्छ।
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // लुपले कमजोर सन्दर्भ मात्र राख्छ, स्रोतले आफ्नो जीवनकाल आफै सञ्चालन गर्छ।
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // साधारण OS थ्रेड लुप राख्दैनन्, त्यसैले जगाउने गन्तर मात्र बढाउँछन्,
    // र सहायक खाली-गर्नेका लागि काम थप्छन्।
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
    // लुप खाली अवस्थामा फर्कनुअघि पुगेको जगाउनेले अर्को चक्रलाई कर्नल इभेन्ट नभएको
    // गै-ब्लकिङ स्क्यान बनाउँछ, त्यसैले प्रेषकले वास्तवमा एउटा जगाउने इभेन्ट कसाइन्जन्ति निरन्तर जगाउँछ।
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

    // मूल बिल्डले कुनै कर्नल परिवर्तन राख्दैन, त्यसैले सफाईले केही पनि पेश गर्दैन।
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // सीमित पर्वाउने पूरा नभए पनि टाइमर आउँदा फर्किन्छ।
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // खाली-गर्ने ब्यारिकोडले बर्स्टले छोडेको बफर रिजर्न गर्छ।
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

- `MacPlatform` ले `Platform` कार्यान्वयन गर्छ, `probe_topo` ले `MacTopo` फर्काउँछ, `new_driver` ले वर्तमान थ्रेडसँग बाँधिएको `Rc<MacDriver>` र क्रस-थ्रेड हस्तान्तरणयोग्य `MacWake` सिर्जना गर्छ, र वर्तमान थ्रेडलाई `QOS_CLASS_USER_INTERACTIVE` मा सेट गर्न प्रयास गर्छ। `MacDriver::new` समान रूपमा उपलब्ध छ; `new_with_tick` ले पर्वाउने टिक सिधै लिएर गर्छ।
- `MacDriver` ले `IoDriver` कार्यान्वयन गर्छ, `flush_submit`, `submit_wait`, `reclaim_idle` र `local_wake` प्रदान गर्छ। `submit_wait(None)` पूरा, जगाउने वा सिग्नलसम्म पर्वाउँछ, `Some(d)` ले पर्वाउने समय सीमित गर्छ; टिक लगाएपछि शून्य-भन्दा-माथिल्लो पर्वाउने त्यो टिकमा माथि तिर फर्किन्छ, टिक नभएको वा शून्य पर्वाउने मौलिक समयमा रहन्छ, `i32::MAX` सेकेन्ड भन्दा बढी टाइमआउट कटिन्छ।
- `MacDriver` मा `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` र `register_aux_drain` पनि छन्। `net` चालु गर्दा `ready_live_cnt`, `ready_seg_cnt` उपलब्ध हुन्छ; `fs` चालु गर्दा `fs_pool_started` र `fs_pool` उपलब्ध हुन्छ।
- `AuxDrain::drain` ले यस चरणमा प्रशोधन गरिएका प्रविष्टिहरूको सङ्ख्या फर्काउँछ। `submit_wait` ले सुत्नुअघि र फर्किएपछि दर्ता गरिएका स्रोतहरूलाई एक-एकपटक ड्रेन गर्छ, त्यसैले कोर थ्रेडले धकेलिएका प्रविष्टिहरूलाई टाइमरको प्रतीक्षा गर्नुपर्दैन, अन्य थ्रेडहरूले धकेलिएका प्रविष्टिहरू वेकअपसँगै आइपुग्छन्।
- `MacWake` ले `RemoteWake` कार्यान्वयन गर्छ र `wake` लाई कुनै पनि थ्रेडबाट कल गर्न सकिन्छ। ह्यान्डल बन्द भएपछि कल नो-अप हुन्छ; लक्ष्य लूप चलिरहेको बेला साझा झन्डा मात्र सेट गरिन्छ, लक्ष्य निष्क्रिय रहेको बेलामा मात्र `EVFILT_USER` ट्रिगर गरिन्छ।

### टोपोलोजी पत्ता लगाउने र घडी

- `MacTopo` ले `Topology` कार्यान्वयन गर्छ, `hw.nperflevels` तथा `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` पढ्छ, स्तर शून्यलाई प्रदर्शन कोर र बाँकीलाई दक्षता कोरका रूपमा चिन्ह लगाउँछ; त्यो ट्री नभएमा `hw.logicalcpu`, `hw.ncpu` र `hw.physicalcpu` मा फलब्याक गर्छ।
- `pin_current` ले कोरको प्रकारअनुसार `QOS_CLASS_USER_INTERACTIVE` वा `QOS_CLASS_UTILITY` सेट गर्छ र `thread_affinity_policy` मार्फत क्यास आफिनिटी ट्याग लेख्छ; `pin_verify` ले आफिनिटी नीति पढेर जाँच्छ, कर्नेलले क्वेरी समर्थन नगरेमा हालको थ्रेडको सेवा-गुणस्तर संकेत प्रयोग गर्छ।
- `probe_page_byte` ले पहिले `hw.pagesize` पढ्छ, असफलमा `hio_buf::page_byte()` मा फर्किन्छ, अर्का 4 KiB मा फर्किन्छ; `probe_low_power` ले `HIO_LOW_POWER` मात्र पढ्छ, छैन वा `0` भए `false` हुन्छ, पत्ता-लगाउन असफलमा व्यस्त-घुम्ने गल्तिले खोल्दैन।
- `profile_env` ले आधार-पेज, कम-ब्याट्री र प्रीसेटलाई `ProfileEnv` मा जोड्छ; macOS मा NUMA र cgroup छैनन्, दुवै बन्द रहन्छन्।
- `background_worker_init` लाई सिधै `hio_exec::BlockingCfg::with_worker_init` मा दिन सकिन्छ; `MacDriver` सिर्जना गर्दा उही मूलतत्त्वले वर्तमान थ्रेडलाई इन्टरएक्टिभ क्लासमा सेट गर्छ। दुवैले `pthread_set_qos_class_np` ले वर्तमान थ्रेड सेट गर्छन्, असफलमा वारिसा क्लास राखिन्छ।
- `MacClock` ले `Clock` कार्यान्वयन गर्छ, `now_ns` र `mono_now_ns` दुवैले `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` पढ्छन्। यो घडी commpage बाट उपलब्ध हुन्छ, नमुना लिँदा सिस्टम कलमा प्रवेश गर्दैन र प्रक्रियाको सम्पूर्ण आयुभर मोनोटोनिक रहन्छ।
- `platform` मोड्युल macOS बिल्डहरूमा मात्र हुन्छ र `IS_NATIVE` सधैँ सत्य हुन्छ।

### हार्डवेयर अनुकूलन तह

- पेज आकार `hw.pagesize` अनुसार हुन्छ, `io_align` ले `max(4 KiB, page_byte)` लिन्छ; एपल सिलिकनको 16 KiB पेजले सिधै I/O बफर र पूर्व-आरक्षण दायरा दुवैलाई बन्धन गर्छ।
- इभेन्ट लुपले डिफल्टमा बुलाउने पक्षको यथार्थ पर्वाउने राख्छ; `new_with_tick` ले शून्य-भन्दा-माथिल्लो टिक पाएमा, सीमित टाइमआउट त्यो टिकमा माथि तिर फर्किन्छ, शून्य टाइमआउटले अझै एउटा गै-ब्लकिङ स्क्यान मात्र गर्छ।
- P/E कोर `hw.perflevel*` ले निर्धारण गर्छ, छैन भने सबै प्रफर्मान्स कोरमा फर्किन्छ; इभेन्ट लुपले इन्टरएक्टिभ क्लास लिन्छ, ब्लकिङ थ्रेडले टुल क्लास लगाउन सक्छ, सेट गर्दा चलाउने क्रममा सुरक्षित असफल हुन सक्छ, पहिले नै कोरसँग बाँधिएको थ्रेड आफ्नो कोर क्लास राख्छ।
- कम-ब्याट्री सुरुवातकर्ताले `HIO_LOW_POWER` मा घोषणा गर्छ (खाली नभएको र `0` नभएको खण्डमा चालु); चालु पछि रनटाइमले `Interrupt` बाध्य गर्छ र NAPI बन्द गर्छ, macOS ब्याकएन्डले ब्याट्री अवस्था आफै अनुमान गर्दैन।

### सामान्य सकेट र बफरहरू

`net` फिचर सक्षम गर्नुपर्छ।

- `UnboundSock` ले अझै कुनै लूपको स्वामित्वमा नरहेको वर्णनकर्तालाई समेट्छ, `AsRawFd` र `AsFd` कार्यान्वयन गर्छ, `domain` र `sock_type` बाट प्रोटोकल परिवार तथा प्रकार हेर्न सकिन्छ, र यसलाई कोरहरूबीच मानअनुसार सार्न सकिन्छ।
- `MacSock` लूपले अपनाएको सकेट हो र यसले `raw_fd`, `domain`, `sock_type` तथा `AsRawFd` उपलब्ध गराउँछ। यो प्रकार थ्रेडहरूबीच सार्न मिल्दैन र नष्ट हुँदा तयारी स्लट फर्काउँछ।
- `MacBufPool` र `MacManagedBuf` क्रमशः `hio_buf::ManagedBufPool` र `ManagedBuf` को प्रकार-एलियस छन्, अन्य ब्याकएन्डसँग एउटै कार्यान्वयन साझा गर्छन्। पूलले `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` र `mapped_byte_cnt` प्रदान गर्छ; बफरले `len`, `cap`, `is_empty`, `class`, `as_slice` प्रदान गर्छ, र `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` र `SetLen` कार्यान्वयन गर्छ।
- `MacDriver` ले `NetDriver` implement गर्छ, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` र default `sock_drop` प्रदान गर्छ। नयाँ descriptor सबै non-blocking, `FD_CLOEXEC` र `SO_NOSIGPIPE` मा set गरिन्छ, र `SockCfg` अनुसार address reuse, `TCP_NODELAY`, send/receive buffer र `IPV6_V6ONLY` apply गरिन्छ।
- ठेगाना इन्कोडिङले `sin_len` वा `sin6_len` लेख्छ; डिकोड गर्दा लम्बाइले ठेगाना परिवार र सम्बन्धित भेरियन्टलाई छोप्न पर्याप्त छ कि छैन पहिले प्रमाणित गरिन्छ, त्यसपछि मात्र फिल्डहरू पढिन्छन्।

### TCP ट्रान्सपोर्ट र फाइल पठाउने

- `tcp` फिचर सक्षम गरेपछि `MacDriver` ले `TcpDriver` कार्यान्वयन गर्छ：`tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` र `tcp_shutdown`।
- `tcp_connect_with` ले पहिले `connectx` कल गर्छ र पहिलो प्याकेटलाई SYN सँगै पठाउँछ; कर्नेलले त्यो कल अस्वीकार गरेमा सामान्य `connect` र त्यसपछि पठाउने विधिमा फलब्याक गर्छ। एसिङ्क्रोनस जडान स्थापना पूरा भएपछि `SO_ERROR` बाट सफलता र अस्वीकार छुट्याइन्छ।
- भेक्टरयुक्त पठाउने र प्राप्त गर्ने काममा `readv` र `writev` प्रयोग गरिन्छ; 16 वटासम्मका `iovec` स्ट्याकमा राखिन्छन्, त्योभन्दा बढी भएमा हिपमा सारिन्छ र `IOV_MAX` को सीमा लागू हुन्छ। Darwin मा `tcp_send_zc` को शून्य-कपी मार्ग हुँदैन र यो `tcp_send` जस्तै हुन्छ।
- `tcp_recv_managed` ले तयारी इभेन्टसँग आएको बाइट संकेत पढ्छ, आवश्यक भएमा `FIONREAD` र एकपटक `MSG_PEEK` बाट पुनः जाँच्छ, अनि संकेतअनुसार सबैभन्दा सानो आकारको पूल ब्लक उधारो लिन्छ; संकेत अनुसार डेटा नभेटिएमा पूल ब्लक फर्काउँछ र फेरि सुत्छ।
- `fs` र `tcp` दुवै चालु गर्दा, `MacDriver::send_file_fd` र `SendFileDriver::send_file_raw` ले `sendfile` बाट फाइल दायरा सार्छन्। कर्नल `EAGAIN` वा सिग्नल विच्छेदनमा पनि आघाती बाइट संख्या लेख्छ, लुपले यसअनुसार अफसेट अघि बढाउँछ; शून्य-लम्बाइ अनुरोध विहस्तान्तरणअगाडि नै सिधै फर्किन्छ, गै-स्ट्रिमिङ सकेटले `InvalidInput` प्रतिवेदन गर्छ।

### UDP ब्याच प्रशोधन र ECN

`udp` फिचर सक्षम गर्नुपर्छ।

- `MacDriver` ले `UdpDriver` कार्यान्वयन गर्छ, जसमा सिङ्क्रोनस कन्फिगरेसन（`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`）, एसिङ्क्रोनस एकल-प्याकेट तथा ब्याच पठाउने-प्राप्त गर्ने（`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`）र ननब्लकिङ द्रुत मार्गहरू（`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`）समावेश छन्।
- एउटै ब्याचमा 64 डेटाग्राम सीमा छ। `recvmsg_x` र `sendmsg_x` ले `dlsym(RTLD_DEFAULT, ...)` द्वारा पहिलो प्रयोगमा रिजोल्व गर्छन् र प्रक्रिया-स्तरीय क्यास राख्छन्; चिन्ह छैन वा `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` फर्कियो भने प्याकेट-दर-प्याकेट फर्की `recvmsg` र `sendmsg` मा जान्छ। डिबग बिल्डमा `HIO_MAC_UDP_NO_MSG_X` सेट गरेर फर्किने बाटो बाध्य गर्न सकिन्छ, चलराशि प्रक्रिया-दर-प्रक्रिया एक पटक पढिन्छ।
- `udp_send_connected` र `try_send_connected` ले जोडिएको सकेटमा गन्तव्य ठेगाना छोड्छन्, XNU ले स्पष्ट ठेगाना `EISCONN` ले अस्वीकार गर्नबाट बचाउँछ।
- `MsghdrX` लाई XNU को `struct msghdr_x` अनुसार घोषणा गरिएको छ र कम्पाइल-समय दाबीहरूले सार्वजनिक `msghdr` को प्रत्येक फिल्ड अफसेट तथा समग्र आकार र एलाइनमेन्टलाई यस संरचनामा निश्चित गर्छन्।
- प्राप्त गर्ने पक्षले `IP_RECVTOS` वा `IPV6_RECVTCLASS` मार्फत प्रत्येक प्याकेटको ट्राफिक क्लास पढ्छ र तल्ला दुई बिटलाई ECN कोडपोइन्टका रूपमा लिन्छ; `set_tos_ecn` ले क्रमशः `IP_TOS` र `IPV6_TCLASS` मा लेख्छ।
- जडित सकेटहरूको ब्याच पठाउने काममा पहिले `getpeername` बाट पिएर पढिन्छ र प्रत्येक प्याकेटसँग तुलना गरिन्छ, नमिलेमा `EISCONN` रिपोर्ट गरिन्छ, जसले `sendmsg_x` ले जडानको द्रुत मार्गमा गन्तव्य ठेगाना मौन रूपमा बेवास्ता गर्ने सम्भावना हटाउँछ।
- `set_gro` ले अनुरोध स्वीकार गर्छ तर मर्जिङ कार्यान्वयन गर्दैन, `gso_max_seg` ले 1 फर्काउँछ; `udp_send_gso` ले प्रत्येक सेगमेन्टलाई स्वतन्त्र डेटाग्रामका रूपमा ब्याच कललाई दिन्छ।

### Unix डोमेन सकेट

`uds` फिचर सक्षम गर्नुपर्छ।

- `MacDriver` ले `UdsDriver` कार्यान्वयन गर्छ र `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` तथा `uds_shutdown` उपलब्ध गराउँछ।
- पथ खाली नभएको फाइलसिस्टम पथ हुनुपर्छ：पहिलो बाइट NUL भएका एब्स्ट्र्याक्ट नामहरू अस्वीकार गरिन्छन्, भित्री NUL तथा अन्त्यको NUL समेत राख्दा पथ `sun_path` भित्र नअटाउने लम्बाइहरूले पनि त्रुटि दिन्छन्; इन्कोड गर्दा `sun_len` लेखिन्छ र लम्बाइले ठेगाना परिवार, पथ तथा अन्त्यको NUL लाई समेट्छ।
- `uds_bind` लाई `EADDRINUSE` भेटिएमा पहिले डेटाग्राम प्रोबबाट त्यस पथमा जडान गरिन्छ：अझै पनि सकेट फाइल रहेका र `ECONNREFUSED` फर्काउने अप्रचलित प्रविष्टिहरू मात्र मेटाएर पुनः प्रयास गरिन्छ, सक्रिय सुन्ने प्रक्रियाहरू, सामान्य फाइलहरू, डाइरेक्टरीहरू र सिम्बोलिक लिङ्कहरू यथावत् राखिन्छन्।

### सुनेको ह्यान्डलको ढिला रिजर्न

- डाइरेक्टरी-सुने र माउन्ट-सुनेका ह्यान्डलहरू लुप अवस्था जोडा खोल्दा विघटित भए, स्लट र डिस्क्रिप्टर थ्रेड-स्थानीय ढिलाई कतुमा दिन्छन्, अर्को `submit_wait` मा बन्द हुन्छ; डिस्क्रिप्टर `EV_DELETE` पूरा हुन्जन्ति खुला रहन्छ, एउटै डिस्क्रिप्ट संकेतको नयाँ सुने हटाउने-पुनःप्रयोगबाट बचाउँछ।
- सकेट रिजर्न कतु खाली भएमा कमजोर सन्दर्ख निमार्जन र मालिक तुलना छुट्छ, खाली चक्रले यो भागको लागत तिर्दैन।

### फाइल अपरेसन र डिस्क पूल

`fs` फिचर सक्षम गर्नुपर्छ।

- `MacFile` ले `raw_fd`, `AsRawFd` र `Debug` उपलब्ध गराउँछ। वर्णनकर्ता `Rc<OwnedFd>` मा राखिन्छ, चलिरहेका अपरेसनहरूले आफ्नै क्लोन राख्छन्, future रद्द गरी ह्यान्डल फालिएपछि पनि अन्तिम स्वामिले नै यसलाई बन्द गर्छ।
- `hio_fsblock::FsPool` ले `MacDriver::fs_pool` बाट आवश्यकानुसार सुरु हुन्छ। `submit` ले `FsFuture` फर्काउँछ, `submit_batch` ले इनपुटक्रममा `Vec<FsFuture<R>>` फर्काउँछ, यसका निकास `(FsOutcome, R)` हुन्छन्; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` र `worker_qos` अवलोकनका लागि छ।
- `FsOp` ले `nop`, `callback` तथा वर्णनकर्ता र बफर जीवित रहने ग्यारेन्टी कलकर्ताले दिनुपर्ने असुरक्षित कन्स्ट्रक्टरहरू `read_at`, `write_at` उपलब्ध गराउँछ। future अगावै फालिएमा रिङ स्लटको रद्द झन्डाअनुसार शर्टसर्किट गरिन्छ, छोडिएको पेलोड स्लटको छेउमा राखिन्छ र कोर थ्रेडले पूर्णता इभेन्टहरू ड्रेन गर्दा यसलाई रिलिज गर्छ।
- कोर र कार्यकर्ता थ्रेडहरूबीच 256 स्लट भएका दुईवटा एकल-उत्पादक एकल-उपभोक्ता रिङ हुन्छन् र दुई इन्डेक्समध्ये प्रत्येकले छुट्टै 128-बाइट क्यास लाइन ओगट्छ; कार्यकर्ता थ्रेड सुत्नुअघि र कोर थ्रेड डोरबेल बजाउनुअघि दुवैले `SeqCst` फेन्स कार्यान्वयन गर्छन्, जसले ARM64 मा स्टोर र लोडको पुनःक्रमणका कारण वेकअप हराउन दिँदैन। कार्यकर्ता थ्रेडले अपरेसनको प्यानिक समात्छ र त्रुटिसहितको पूर्णता प्रकाशित गर्छ, जसले रिङ स्लट स्थायी रूपमा हराउन दिँदैन।
- `MacDriver` ले `FsDriver` कार्यान्वयन गर्छ: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, डिफल्ट `file_drop`, र `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- डार्विनमा `O_DIRECT` छैन, `Cap::direct_io` सत्य छ, खुल्दा `F_NOCACHE` ले त्यो डिस्क्रिप्टरको एकीकृत बफर क्यास बन्द गर्छ, त्यो सुझाव अस्वीकार गर्दा खुल्न असफल हुन्छ; `no_cache` ले भो-भोसम्म क्यास बन्द गर्छ। साधारण पढाइ-लेखन क्रमशः `pread` र `pwrite` ले काम थ्रेडमा दिन्छ, एकल लम्बाइ `i32::MAX` भन्दा बढी हुँदैन; `O_APPEND` भएका ह्यान्डल `write` मा किनार्छन्, किनकि XNU ले `pwrite` मा जोड्ने अर्थ हटाउँछ।
- `file_sync` को `SyncMode::Data` र `SyncMode::Barrier` ले `F_BARRIERFSYNC` प्रयोग गर्छन्, `SyncMode::Full` ले `F_FULLFSYNC` प्रयोग गर्छ; भोल्युमले सम्बन्धित आदेश समर्थन नगरेमा `fsync` मा फलब्याक गरिन्छ। `fs_sync_dir` ले `O_DIRECTORY` सहित डाइरेक्टरी खोलेपछि `F_FULLFSYNC` कार्यान्वयन गर्छ।
- `file_alloc` ले पहिले `[off, off + len)` लाई `io_align` मा बाहिर तिर फर्काउँछ, र `F_PREALLOCATE` र `F_PEOFPOSMODE` ले लक्ष्य अन्तसम्म आरक्षण गर्छ, पहिले निरन्तरता माग्छ, असफलमा निरन्तरता हटाएर पुनः प्रयास गर्छ; फर्काउनेले `i64::MAX` पार्यो भने मूल दायरा राखेर दायरा जाँचमा छोड्छ, पहिले नै दायराबाहिरको अनुरोधले अप्रमाणिक इनपुट फर्काउँछ, घुम्दैन।
- `F_NOCACHE` मा खुलेको डिस्क्रिप्टर एकीकृत क्यासबाट जान्दैन, पढाइ-लेखन बफर र फाइल दायरा `io_align` सीमामा पर्नुपर्छ; बफर तिर `hio_buf::AlignedBuf` ले पुर्छ्यो गर्छ, `file_advise` ले `F_RDAHEAD` बाट क्रमिक पूर्व-पढाइ चालू-बन्द गर्छ, `Advise::DontNeed` सिधै फर्किन्छ।

### गैर-macOS क्रस-बिल्ड

गै-macOS लक्ष्यमा ड्राइभर, नेटवर्क र फाइल मजुल कम्पाइल हुँदैनन्, `platform` मजुल पनि हुँदैन, क्रेट खाली जरा मजुल मात्र राख्छ। माथिल्लो वर्कस्पेसले यसरी लिनक्स, विन्डोज आदि वातावरणमा क्रस-प्लेटफर्म कम्पाइल र जाँच पूरा गर्न सक्छ।
