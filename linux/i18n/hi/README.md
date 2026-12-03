# hio_linux

hio रनटाइम का Linux बैकएंड, जो `io_uring` पूरता-आधारित इवेंट लूप और `epoll` तैयारी-आधारित इवेंट लूप दोनों प्रदान करता है; एकल-कोर निष्पादन लूप को टोपोलॉजी जाँच, क्रॉस-थ्रेड जागृति, निश्चित फ़ाइल स्लॉट, TCP, कर्नेल TLS, UDP बैच प्रोसेसिंग और सेगमेंट एग्रीगेशन, Unix डोमेन सोकेट तथा फ़ाइल असिंक्रोनस प्रिमिटिव प्रदान करता है।

एक रिलीज़ रनटाइम परिवेश के अनुसार बैकएंड स्वतः चुनती है: नया कर्नेल `io_uring` चलाता है, पुराना कर्नेल या प्रतिबंधित कंटेनर `epoll` पर फ़ॉलबैक करता है। दोनों लूप एक ही सार्वजनिक टाइप सेट साझा करते हैं, `LinuxDriver` और सभी हैंडल कम्पाइल-टाइम बैकएंड के एन्यूम हैं, प्रोटोकॉल स्तर को वास्तविक क्रियान्वयन के बारे में जानने की आवश्यकता नहीं होती।

पूरता-आधारित कर्नेल अनुरोध लौटने तक बफ़र और वर्णक स्थिति का समाधान बनाए रखते हैं, और साधारण सिस्टम थ्रेड किसी भी रिंग का हिस्सा नहीं होते। `hio_linux` रिंग इंस्टेंस, इन-फ्लाइट स्लॉट और बफ़र पूल को एकल वर्क कोर पर स्थिर करता है, केवल क्रॉस-थ्रेड जागृति हैंडल `LinuxWake` साझा करता है; जागृति प्राथमिकता से साझा परमाणु जागृति निशान से होती है, समान प्रक्रिया के वर्क कोर सीधे संदेश रिंग के माध्यम से पूर्णता इवेंट डिलीवर कर सकते हैं।

## कोर फीचर

- डुअल-बैकएंड ऑटो-एडैप्टेशन: `LinuxBackend` स्वतः, बलपूर्वक `io_uring` और बलपूर्वक `epoll` में अंतर करता है; स्वतः मोड जाँच का परिणाम प्रक्रिया-स्तरीय त्रि-अवस्था कैश में सहेजता है (अज्ञात, उपलब्ध, अनुपलब्ध)। अज्ञात होने पर पहले `io_uring_disabled` की जाँच करती है फिर वास्तविक रिंग बनाती है, सफलता को उपलब्ध दर्ज करता है, क्षमता अस्वीकृति को अनुपलब्ध दर्ज करता है; उपलब्ध होने पर सीधे रिंग बनाती है, रनटाइम में निष्क्रिय होने पर अनुपलब्ध में परिवर्तित करता है; अनुपलब्ध होने पर सीधे `epoll` पर जाती है। तुरंत संसाधन कमी केवल फ़ॉलबैक करती है, कैश नहीं बदलती।
- विफलता पर तुरंत फ़ॉलबैक: जब `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` या `EINVAL` लौटाता है तो स्थायी रूप से अनुपलब्ध दर्ज किया जाता है और `epoll` पर ट्रांसफ़र किया जाता है; `io_uring_disabled=2` वाले सिस्टम पर जाँच नहीं की जाती। तुरंत कमी के अलावा अन्य त्रुटियाँ जैसी हैं वैसे ही ऊपर प्रेषित होती हैं और कैश नहीं होतीं।
- हैंडल क्रॉस-बैकएंड तुरंत त्रुटि: `epoll` लूप का सोकेट या फ़ाइल `io_uring` ड्राइवर को सौंपने पर `InvalidInput` प्राप्त होगा, इस लूप से अनुरुद्ध वर्णक छुए नहीं जाएंगे।
- ज़ीरो-वैप्ड कर्नेल इंटरफ़ेस: सबमिशन क्यू इटम, कंप्लीशन क्यू इटम एवं शेयर्ड रिंग हेड को कर्नेल ABI के अनुसार बाइट-बाइट मैप किया गया है, कम्पाइल-टाइम साइज़ एवं ऑफ़सेट एसेर्शन द्वारा सत्यापित, किसी थर्ड-पार्टी वैपिंग लाइब्रेरी के बिना।
- प्रगतिशील फीचर नेगोशिएशन: रिंग इनिशियलाइज़ेशन कर्नेल वर्शन की सपोर्ट के अनुसार `EINVAL` फ्लैग को फ़ॉलबैक करता है, ऑपकोड डिटेक्शन एवं रिंग डिस्क्रिप्टर रजिस्ट्रेशन दोनों बेस्ट-एफ़ॉर्ट एनबल होते हैं और अनुपलब्धता पर जेनरिक पाथ पर वापस आ जाते हैं।
- मिश्रित क्रॉस-कोर विज़: `LinuxWake` वेक-फ्लैग, `eventfd` एवं टार्गेट रिंग डिस्क्रिप्टर को पकड़े हुए है; टार्गेट कोर स्लीपिंग में न हो तो सिस्टम कॉल ट्रिगर नहीं होती, क्रॉस-वर्क-कोर प्राथमिकता से `IORING_OP_MSG_RING` ज़ीरो-हैंडल डिलीवरी जाती है, सामान्य थ्रेड `eventfd` पर फ़ॉलबैक करते हैं।
- एसिंक्रोनस कैंसलेशन एवं ऑरफ़न रिक्लेम: `OpFuture` इन-फ्लॉट स्टेट में ड्रॉप होने पर बफ़र ऑनर्सिप शीप को स्लॉट कॉन्टेक्स्ट को हांसल करती है और एसिंक्रोनस कैंसलेशन क्यू करती है, कर्नेल में देरी से वापसी के पश्चात बफ़र, बफ़र-रिंग लोन ब्लॉक या नए रिसीव डिस्क्रिप्टर को रिलीज़ किया जाता है।
- एकल सबमिट वेट: वेक पोलिंग व स्टेज्ड सबमिट एक ही `submit_and_wait(1, ...)` के ज़रिए कर्नेल में प्रवेश करते हैं; प्रतीक्षा राउंड अब सबमिट के लिए एक अतिरिक्त सिस्टम कॉल का खर्च नहीं करता।
- स्क्रैच बफर का पुनर्भोग: शॉर्ट-पथ ओपन व छोटे scatter-gather ड्राइवर के भीतर `ScratchPool` साझा करते हैं; पाथ बफर व `iovec` टैबल राउंड के साथ पुनर्भोगित होते हैं, idle पर retain cap के अनुसार थ्रॉटल्ड रीक्लेम होता है।
- एकल स्लॉट लुकअप: कंप्लीशन इवेंट एक ही `get_checked_mut` से एक साथ जनरेशन सत्यापित कर स्लॉट प्राप्त करता है; free या expired कंप्लीशन सीधे डिसकार दिए जाते हैं, बार-बार टैबल लुकअप नहीं होता।
- सिंक्रोनस डीस्ट्रक्शन: `LinuxFile` व `LinuxSock` एकल-कोर `Rc<OwnedFd>` साझा करते हैं, in-flight ऑपरेशन प्रत्येक एक क्लोन धारण करते हैं; `Drop` डिफ़ॉल्ट `file_drop` / `sock_drop` के ज़रिए कॉलिंग थ्रेड में cancel-safe रूप से रिलीज़ करता है, टास्क क्यू नहीं करता।
- शर्तानुसार idle reclaim: `has_dirty_reclaim` केवल slab में reclaimable पेज मिलने पर, reclaim hook पंजीकृत होने पर, या staged buffer retain cap से ऊपर होने पर सत्य होता है; इसलिये idle-spin लूप अनंतकाल तक ब्लॉक कर सकता है बिना spin किए।
- लंबकोणीय फ़ीचर स्लाइस: `uring`, `poll` तथा `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` प्रत्येक स्वतंत्र गेटेड कम्पाइल; गैर-Linux टार्गेट खाली लाइब्रेरी में कम्पाइल होता है, यह सुनिश्चित करता है कि ऊपरी वर्कस्पेस क्रास-प्लेटफ़ॉर्म जाँच पूर्ण कर सके।
- हार्डवेयर और पर्यावरण जाँच: `tune` मॉड्यूल `topology/core_type` और `cpu_capacity` पढ़कर Perf/Eff कोर का विभाजन करता है (फ़ाइल अनुपस्थित या मान अज्ञात होने पर सभी Perf माने जाते हैं), इस प्रक्रिया के cgroup v2 की `cpu.max` (या v1 `cpu,cpuacct` माउंट के तहत `cpu.cfs_quota_us`) पूर्ववर्ती शृंखला से CPU कोटा का निर्णय करता है, तथा ACPI प्लेटफ़ॉर्म टियर या बैटरी स्थिति से लो-पावर मोड का निर्णय करता है; `profile_env` परिणामों को `ProfileEnv` में संचयित करता है। `probe_eff_cpu_li` एक ही जाँच में एनर्जी-इफ़िशिएंसी कोर सूची प्रदान करता है, `confine_eff_cpu` ब्लॉकिंग वर्कर्स को उस सेट पर सीमित करता है, `bind_local_numa` प्रथम अनुमत कोर के NUMA नोड के लिए `MPOL_PREFERRED` सेट करता है, पहले से टोपोलॉजी धारण करने वाले कॉलर `bind_local_numa_node` से सीधे नोड निर्दिष्ट करते हैं; कर्नेल समर्थन न होने, अधिकार कमी या नोड सीमा से बाहर होने पर `false` लौटता है और विफल नहीं होता।
- साझा Linux प्रिमिटिव: टोपोलॉजी, क्लॉक, सिग्नल इंजन, बैच डायरेक्टरी स्कैन, प्रक्रिया उत्पत्ति, साझा मेमोरी, फ़ाइल वॉचिंग और कर्नेल TLS [hio_linux_sys](https://docs.rs/hio_linux_sys) द्वारा केंद्रित रूप से क्रियान्वित; इस crate केवल अनुबंध बाइंडिंग और पुनरः-निर्यात करता है।

## फीचर गेटिंग

| फ़ीचर नाम | सह-सक्रिय | नई क्षमता |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| डिफ़ॉल्ट फ़ीचर | `uring`, `poll` | डुअल-बैकएंड चयन योग्य |
| `uring` | कोई नहीं | `io_uring` पूरता-आधारित लूप, क्राउंट रिंग ऑपकोड `op_code` |
| `poll` | `hio_epoll` | `epoll` तैयारी-आधारित लूप |
| `net` | कोई नहीं | दोनों बैकएंड साझा `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`; `io_uring` निश्चित फ़ाइल स्लॉट टेबल |
| `tcp` | `net` | `TcpDriver`; `io_uring` बफ़र रिंग द्वारा होस्ट रिसीव (सहित `ENOBUFS` पुनः-पूरण) और `SEND_ZC`, `epoll` तैयारी-ड्रिवन ट्रांसमिट/रिसीव |
| `ktls` | कोई नहीं | `SOL_TLS` / `TCP_ULP` की-इंस्टॉल; समान `tcp` सक्रिय होने पर `LinuxSock` `AsKtlsFd` क्रियान्वित करता है |
| `udp` | `net` | `UdpDriver`, 64 पैकेट बैच ट्रांसमिट/रिसीव और नॉन-ब्लॉकिंग बर्स्ट फ़ैस्ट-पाथ; `io_uring` में अतिरिक्त GSO/GRO सेगमेंट एग्रीगेशन |
| `uds` | `net` | `UdsDriver` क्रियान्वयन, `AF_UNIX` पाथ और एब्सट्रैक्ट सोकेट असिंक्रोनस कनेक्ट/रिसीव-ट्रांसमिट |
| `fs` | कोई नहीं | `LinuxFile`, `FsDriver` निर्दिष्ट-स्थान रीड/राइट, `O_DIRECT`, `fsync`/`fdatasync`, प्री-एलोकेशन और डायरेक्टरी प्रबंधन |
| `signal` | कोई नहीं | `SignalDriver`, `LinuxSignal`; दोनों बैकएंड साझा `sigaction` हैंडलर और जागृति वर्णक स्लॉट |
| `shm` | कोई नहीं | `ShmDriver` और `LinuxShm` |
| `proc` | कोई नहीं | `ProcSpawnDriver`, `proc_spawn` और `proc_kill` |
| `tty` | कोई नहीं | `TtyDriver` और `LinuxRawGuard` |
| `watch` | कोई नहीं | `WatchDriver`, डायरेक्टरी वॉचिंग, प्रक्रिया समाप्ति प्रतीक्षा और क्राउंट वर्णक प्रतीक्षा |

न्यूनतम रूप से `uring` या `poll` में से एक आवश्यक है, अन्यथा Linux टार्गेट कम्पाइल विफल होगा। `fs` और `tcp` दोनों एक साथ सक्रिय होने पर, `LinuxDriver` अतिरिक्त `SendFileDriver` क्रियान्वित करता है: `io_uring` पाइप पूल `splice` से, `epoll` `sendfile` से।

## फाइल लेआउट

इस crate केवल बैकएंड चयन और पोर्टेबल हैंडल स्तर रखा है, दोनों इवेंट लूपों का क्रियान्वयन उनके अपने बैकएंड crate में स्थित है।

- `src/lib.rs`: मॉड्यूल संगठन, फीचर गेटिंग एवं क्रेट रूट पब्लिक एक्सपोर्ट।
- `src/tune.rs`: P/E कोर टाइप और एनर्जी-इफ़िशिएंसी कोर सूची, cgroup CPU कोटा, लो-पावर स्थिति तथा NUMA लोकल बाइंडिंग जाँच।
- `src/select/mod.rs`: `LinuxBackend` चयन, एक-बार जाँच, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` तथा सभी हैंडल एन्यूम का अनुबंध पुनर्प्रेषण।
- `src/select/net.rs`: दोनों बैकएंड साझा `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, तथा `LinuxSock` का `AsKtlsFd` की-इंस्टॉल।
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: वर्तमान बैकएंड के अनुसार सभी ड्राइवर अनुबंध `io_uring` या `epoll` में पुनःप्रेषित करते हैं।
- टोपोलॉजी, क्लॉक, सिग्नल इंजन, बैच डायरेक्टरी स्कैन, प्रक्रिया उत्पत्ति, साझा मेमोरी, फ़ाइल वॉचिंग और कर्नेल TLS hio_linux_sys द्वारा क्रियान्वित; crate मूल केवल पुनः-निर्यात करता है `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` तथा kTLS इंटरफ़ेस।
- `io_uring` पूरता-आधारित क्रियान्वयन (कर्नेल ABI, रिंग, रद्दीकरण, जागृति, सोकेट, बफ़र रिंग तथा फ़ाइल प्रिमिटिव) [hio_uring](https://docs.rs/hio_uring) में स्थित है।
- `epoll` तैयारी-आधारित क्रियान्वयन [hio_epoll](https://docs.rs/hio_epoll) में स्थित है।
- `examples/wake_cancel.rs`: क्रॉस-थ्रेड विज़, एसिंक्रोनस नॉप एवं टाइमाउट बफ़र रिटर्न डेमो।

## उपयोग एवं इंटरफ़ेस

निम्नलिखित पूर्ण चालू उदाहरण `examples/wake_cancel.rs` से मेल खाता है:

```rust
//! एकल Linux इवेंट लूप पर मिश्रित जागृति, असिंक्रोनस नॉप और टाइमआउट बफ़र वापसी।

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  //// चालू डेमो।
  pub fn run() -> io::Result<()> {
    // क्राउंट नॉप और टाइमआउट स्लॉट केवल पूरता-आधारित बैकएंड में मौजूद हैं।
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // साधारण सिस्टम थ्रेड रिंग नहीं धारण करते, इसलिए केवल इवेंट गिनती बढ़ा सकते हैं।
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // असिंक्रोनस नॉप उसी लूप द्वारा पूर्ण होता है।
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // टाइमआउट बफ़र को सजीव रखता है, समाप्ति पर मूल रूप से वापस कर देता है।
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### बैकएंड चयन

- `LinuxBackend::Auto` डिफ़ॉल्ट रूप से स्वतः जाँच करता है: परिवेश चर `HIO_LINUX_BACKEND` प्राथमिकता से, फिर `/proc/sys/kernel/io_uring_disabled` पढ़ता है, अंत में एक वास्तविक `io_uring_setup` से सत्यापन करता है; सफलतापूर्वक बनाई गई रिंग सीधे उपयोग में ली जाती है, अतिरिक्त जाँच रिंग नहीं बनाई जाती।
- `HIO_LINUX_BACKEND` `auto`, `uring`, `io_uring`, `epoll` और `poll` स्वीकार करता है, अन्य मानों पर `InvalidInput` लौटता है।
- `LinuxDriver::with_backend` स्पष्ट रूप से बैकएंड बाध्य कर सकता है; संकलित न किए गए बैकएंड के अनुरोध पर `Unsupported` लौटता है।
- `LinuxDriver::backend` वास्तव में उपयोग किए गए `IoUring` या `Epoll` लौटता है।
- `LinuxPlatform::new_driver` `LinuxDriver::new` के समतुल्य है, स्वतः मोड का उपयोग करता है।

### बेसिक ड्राइवर एवं क्रॉस-कोर विज़

- `LinuxPlatform` `Platform` को इम्प्लीमेंट करता है, `new_driver` के जरिए करंट थ्रेड से बंधित `Rc<LinuxDriver>` एवं क्रॉस-थ्रेड ट्रांसफ़र योग्य `LinuxWake` बनाता है।
- `LinuxDriver` `IoDriver` क्रियान्वित करता है (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), तथा प्रदान करता है `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` और स्थिति अवलोकन विधियाँ (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`)। `epoll` बैकएंड में क्राउंट रिंग स्लॉट नहीं होते, ये अवलोकन विधियाँ शून्य या `false` लौटाती हैं, सबमिट विधियाँ `Unsupported` लौटाती हैं।
- `LinuxWake` `RemoteWake` क्रियान्वित करता है, `wake` साधारण थ्रेडों के लिए, `wake_from_core` कॉलिंग थ्रेड ड्राइवर धारित करता हो और दोनों सिरों `io_uring` हों तो संदेश रिंग से सीधा डिलीवरी प्राथमिकता से, अन्यथा `eventfd` पर फ़ॉलबैक।
- `op_code` इनर्नल प्रोब द्वारा उपयोग की गई `io_uring` ऑपकोड कन्स्टेंट एक्सपोज़ करता है।

### टोपोलॉजी डिटेक्शन एवं क्लॉक

- `LinuxTopo` `Topology` को इम्प्लीमेंट करता है, सिस्टम CPU, NUMA नोड, हाइपरथ्रेडिंग ग्रुप एवं cpuset/cgroup लिमिट पढ़ता है तथा कोर एफ़िनिटी बाइंडिंग प्रदान करता है।
- `LinuxClock` `Clock` को इम्प्लीमेंट करता है, `mono_now_ns` मोनोटोनिक नैनोसेकंड टाइमस्टैम्प लौटता है।
- `platform::IS_NATIVE` वर्तमान बिल्ड का Linux प्लेटफ़ॉर्म पर टार्गेटेड है या नहीं, इंगित करता है।

### जेनरिक सोकेट एवं फिक्स्ड फाइल टेबल

`net` फीचर एनबल करना आवश्यक है।

- `UnboundSock` किसी विशिष्ट इवेंट लूप से अबाद्ध बेसिक सोकेट वर्णक का इंक्लोप्स (क्रियान्वित `AsRawFd` और `AsFd`, `domain` / `sock_type` से प्रोटोकॉल फैमिली और टाइप देखें), `sock_adopt` द्वारा लक्ष्य कोर पर स्थानांतरित किया जा सकता है।
- `LinuxSock` `io_uring` या `epoll` वेंज़िएंट से बने हैं, प्रदान करता है `raw_fd`, `domain`, `sock_type` और `detach_fd`; `io_uring` वेंज़िएंट में निश्चित फ़ाइल स्लॉट इंडेक्स `fixed_idx` भी है, स्वामित्व विनाशा पर स्लॉट स्वतः निकलन और वर्णक बंद होता है।
- `LinuxBufPool` और `LinuxManagedBuf` पेज-अरेना प्रबंधन के आधार पर रिसीव बफ़र प्रदान करते हैं, अवलोकन `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; `io_uring` वेंज़िएंट में अतिरिक्त `pbuf_active`, `enobuf_cnt` तथा प्रत्यक्ष `alloc`, `epoll` वेंज़िएंट कर्नेल बाइट संकेत से आवश्यकता अनुसार किराए पर लेता है।
- `LinuxDriver` के दोनों बैकएंड `NetDriver` क्रियान्वित करते हैं (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, डिफ़ॉल्ट `sock_drop`); निश्चित फ़ाइल टेबल अवलोकन (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll` में शून्य लौटता है।

### TCP ट्रांसफ़र एवं कर्नेल एनक्रिप्शन

- `tcp` फीचर एनबल होने पर, `LinuxDriver` `TcpDriver` को इम्प्लीमेंट करता है, जिसमें `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO कनेक्ट सपोर्ट), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` एवं `tcp_shutdown` शामिल हैं।
- `tcp` एवं `ktls` एक साथ एनबल होने पर, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` कन्स्टेंट एवं `TlsCryptoInfo` स्ट्रक्चर फैमिली एक्सपोर्ट होते हैं, `LinuxSock` उपलब्ध `AsKtlsFd` इम्प्लीमेंशन प्रदान करता है जिससे कर्नेल में सेंड/रिसीव की इंसटॉल की जा सकती है।

### UDP बैच प्रोसेसिंग एवं सेशन एग्रीगेशन

`udp` फीचर एनबल करना आवश्यक है।

- `LinuxDriver` `UdpDriver` को इम्प्लीमेंट करता है, जिसमें सिंक कॉन्फ़िगरेशन (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), एसिंक्रोनस सिंगल-पैकेट एवं बैच सेंड/रिसीव (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) तथा नॉन-ब्लॉकिंग फ़ास्ट-पाथ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) शामिल हैं।
- सिंगल बैच अधिकतम 64 डेटाग्राम, GSO सिंगल-पैकेट पैलेड अधिकतम प्रोटोकॉल फैमिली अनुसार IPv4 65507 बाइट / नेटिव IPv6 65487 बाइट तक समायोजित होता है (`gso_max_seg` प्रोब फेल या डीग्रेड होने पर 1 लौटता है); कर्नेल `UDP_SEGMENT` सपोर्ट न करे या ओवरलिमिट एरर पर ऑटो-स्प्लिट या `sendmmsg` पाथ पर चालू होता है।

### Unix डोमेन सोकेट

`uds` फीचर एनबल करना आवश्यक है।

- `LinuxDriver` `UdsDriver` को इम्प्लीमेंट करता है, जिसमें `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` एवं `uds_shutdown` शामिल हैं, पाथ एवं अब्सट्रैक्ट नेमस्पेस सोकेट सपोर्ट।

### फाइल ऑपरेशन एवं ज़ीरो-कॉपी सेंड

- `fs` फ़ीचर सक्रिय करने पर `LinuxFile` (`raw_fd` और `AsRawFd`) निर्यात होता है, `LinuxDriver` `FsDriver` क्रियान्वित करता है, `Cap::direct_io` सत्य, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring` में `SyncMode::Data` और `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` से, `epoll` में संगत `fdatasync`, `SyncMode::Full` `fsync` से), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, डिफ़ॉल्ट `file_drop`, तथा `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- `fs` और `tcp` एक साथ सक्रिय होने पर, `LinuxDriver` `SendFileDriver::send_file_raw` क्रियान्वित करता है: `io_uring` कोर-आंतरिक युग्मित पाइप कैश करता है और `splice` द्वारा फ़ाइल अंतराल को स्ट्रीमिंग सोकेट पर असिंक्रोनस रूप से स्थानांतरित करता है, `epoll` `sendfile(2)` का उपयोग कर समान शून्य-कॉपी प्रेषण पूर्ण करता है।
- `io_uring` निश्चित बफ़र का समर्थन करता है: `register_buf_li` `IoSliceRaw` सूची से `IORING_REGISTER_BUFFERS` पंजीकृत करता है, `file_read_fixed_at` और `file_write_fixed_at` स्लॉट इंडेक्स से `READ_FIXED` / `WRITE_FIXED` चलते हैं, हर ट्रांसफ़र का पेज-लॉक ओवरहेड बचा जाता है; `unregister_buf_li` निकलन करता है, ड्राइवर विनाश पर रिंग बंद करने से पहले स्वतः निकलन होता है।
- `register_buf_li` एक `unsafe` विधि है: पंजीकरण अवधि में बफ़र पता और लंबाई वैध रहनी चाहिए, रिलीज़ या पुनर्विन्यास नहीं किया जा सकता। `epoll` बैकएंड में निश्चित बफ़र टेबल नहीं है, पंजीकरण `Unsupported` लौटता है, निकलन खाली संक्रिया है।

### गैर-Linux क्रॉस-बिल्ड

गैर-Linux टार्गेट पर ड्राइवर, नेटवर्क और फ़ाइल टाइप निर्यात नहीं होते, crate मुख्यशरीर खाली होता है, यह सुनिश्चित करता है कि ऊपरी वर्कस्पेस macOS, Windows आदि पर्यावरण में क्रास-प्लेटफ़ॉर्म कम्पाइलेशन और जाँच पूर्ण कर सके।
