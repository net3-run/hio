# hio_epoll

hio चालत्या वेळीचे Linux सज्जता-आधारित बॅकएंड. ही एकल `epoll` वर्णकद्वारे एकल-कोर इव्हेंट लूप वहन करते, थ्रेड-पार जाग्या, टोपोलॉजी व घड्याळ, सॉकेट सज्जता व्यवस्थापन, TCP, UDP, Unix डोमेन सॉकेट, फाइल क्रिया, संकेत निरीक्षण व `sendfile` पाठवणुकीचे प्रदान करते.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) या crate चा थेट वापर करता येतो, किंवा स्वयंस्वी मोडमध्ये कर्णेल `io_uring` समर्थित करत नसल्यास (उदा. 5.1 पेक्षा जुने) किंवा कंटेनर परवानग्या मर्यादित असल्यास या crate वर परत जाते. दोन्ही एकाच सार्वजनिक प्रकार-संचाचा व [hio_trait](https://docs.rs/hio_trait) ड्राइवर कराराचा वाटावा घेतात; वरच्या प्रोटोकॉलना खऱ्या बॅकएंडची जाणीव लागत नाही.

`epoll` ने साधारण फाइल्स चालवता येत नाही; डिस्कशी संबंधित कॉल लागू सुरू होणाऱ्या सामायिक डिस्क-पूल थ्रेडना देतात, पूर्णते इव्हेंट जाग्यासह इव्हेंट लूपमध्ये परततात.

## मुख्य वैशिष्ट्ये

- एकल-वर्णक इव्हेंट लूप: `epoll_create1` ने लूप तयार, `epoll_pwait2` ने नॅनोसेकंद-पर्ययाने सज्जता गोळा (जुने कर्णेल मॅरकंड-पूर्णांकनसह `epoll_wait` वर परत); एका फेरीत जास्तीत जास्त 128 इव्हेंट, मोकळीक विलगीकरणानंतर 32 स्लॉट ठेवलेले.
- कडा-ट्रिगर्ड: सॉकेट गोडवणीच्या वेळी `EPOLLIN | EPOLLET | EPOLLRDHUP` वाचन-लगाव एकदाच नोंद; वाचन-कडा केवळ खऱ्या स्थिती-उडींचे सूचित करते. `HIO_EPOLL_ET=0` ने लूपनिर्मितीवेळी क्षितिज-ट्रिगर्डवर परतता येते. `EPOLLOUT` क्षितिज-ट्रिगर्डच राहते व केवळ लेखक थांबला असताच लावले जाते, जवळपास नेहमी-खरे लेख्य-स्थितीमुळे लूप झोपू नये यासाठी. प्रत्येक सॉकेटकडे कर्णेलने नोंदलेला लगाव-पॅटर्न ठेवला जातो; पॅटर्न बदलला असताच `EPOLL_CTL_MOD` पाठवले जाते; बदल अपयशी ठरल्यास कॅश्हड सज्जता-बिट काढून टाकून त्रुटी पुढच्या वाटचे देतात, तिला कधीही सज्ज मानत नाहीत.
- वाचन-बाजूची सज्जता-कॅश नियंत्रण: एकदा वाचलेले बफर क्षमतेपेक्षा कमी आल्यास सॉकेट खाली निघाले हे सिद्ध होते, `RD_READY` / `RD_ASSUMED` लगेच काढले जातात, पुढील ग्रहण `epoll_pwait2` वर थांबते; संपूर्ण विंडो भरून वाचले असता कॅश-बिट ठेवले जातात, कडा-ट्रिगर्ड कर्णेल एकाच वाच्य-स्थितीसाठी पुन्हा सूचित करत नाही, कॅश-बिटमुळे पुढील ग्रहण थेट कर्णेलमध्ये जाते व कायम थांबत नाही. शून्य-बाइट निकळ (विरोधी अर्धा बंद) हेही कॅश-बिट ठेवते, पुढील वाचनातून पुन्हा थेट 0 परतते. मोड्यूल दस्तऐवजात "EAGAIN पर्यंत खाली किंवा भरलेली विंडो ठेवा" ही अपरिवर्तनीय अट नमूद आहे.
- सज्जता-कॅश व पिढी-तपासणी: हँडल सामायिक इंजिनचा [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock` वळखून धरतो, थेट `Rc<SockReady>` मालक; हॉट-पाथ कॅश-बिट वाचतो, ड्राइवर उभा घेत नाही, तालिकाही नसून पाहू शकतो; `SockReadyTable` प्रत्येक स्लॉटला `ReadyKey` पिढी तपासतो, उशीराने आलेला कर्णेल इव्हेंट मुक्त किंवा पुनर्वापर केलेल्या स्लॉटवर पडत नाही.
- अर्धा-बंद व जुनी त्रुटी विभक्ती: `EPOLLRDHUP` ला `RD_EOF` म्हणून नोंद; हे केवळ विरोधीने लेखन-बाजू बंद केल्याचे दर्शवते, लेखन-प्रतीक्षेत जाग्या देत नाही. `WouldBlock` भेटल्यास कॅश-बिट व जुने `RD_ERR` काढले जातात, अद्यावत त्रुटी पुढील `EPOLLERR` ने सूचित होते.
- नोंद नसलेली पाठवण: `send` पाथ सारखीच `MSG_NOSIGNAL` ने; विरोधी reset त्रुटी म्हणून परतते, `SIGPIPE` निर्माण होत नाही.
- सॉकेट-बॅसी पोलिंग: `DriverCfg.net_busy_poll_us` शून्य नसल्यास, गोडवलेले सॉकेट (मागे `sock_from_std_tcp` / `sock_from_std_udp` सह) एकदाच `SO_BUSY_POLL` लावतात व कॉल करणाऱ्या थ्रेडकडे असलेल्या कोरनुसार `SO_INCOMING_CPU` सेट करतात, नेटवर्क स्टॅकला त्या सॉकेटच्या पाकिट-स्वीकृतीची सॉफ्ट-इंटरअरप्ट सगळी त्याच कोरवर ठेवण्यासाठी. कर्णेल एखादा पर्याय समर्थित करत नसल्यास किंवा नाकारला असता फक्त मूळ इंटरअरप्ट-पाथ राहतो; गोडवण यशस्वी राहते.
- थ्रेड-पार जाग्या: `EpollWake` हे `eventfd` व सामायिक `AwakeFlag` यांचे. लक्षित लूप चालू असताना फक्त झेंडा लावले जाते, लक्षित लूप झोपण्यापूर्वीच काउंटर लिहिले जाते; लूप बंद झाल्यावर जाग्या रिकामी क्रिया ठरते.
- स्वच्छ फेरी शून्य उभारी: संकेत प्रसूती-स्थिती `EpollDriver` वर कॅश्हड असते; कोणीही ऐकत नसल्यास संपूर्ण फेरी संकेत-स्थिती उभारी वगळते; चार थ्रेड-स्थानिक विलंबित-मुक्ती पत्रिका आधी रिकामी तपासतात, रिकामी फेरी दुर्बल-रेफरन्स डग्रेडेशन करत नाही, पत्रिकेची उभारीही घेत नाही.
- पिढी-स्लॉट-तालिका पुनर्वापर: डिरेक्टरी / प्रक्रिया / कच्चा वर्णक निरीक्षण व माउंट निरीक्षणाची स्लॉट [hio_slab](https://docs.rs/hio_slab) ची `GenSlab` व्यवस्थापित करते; निर्देशांक व पिढीनुसार O(1) सापडते, उशीराने आलेला कर्णेल इव्हेंट मुक्त किंवा पुनर्वापर केलेल्या स्लॉटवर पडत नाही.
- सामायिक पाया पुनर्वापर: [hio_posix](https://docs.rs/hio_posix) फाइल-थ्रेड-पूल व सॉकेट सहाय्य देते, [hio_linux_sys](https://docs.rs/hio_linux_sys) टोपोलॉजी, घड्याळ, संकेत इंजिन, घटक-डिरेक्टरी स्कॅन, प्रक्रिया-उत्पत्ती, सामायिक स्मरण, फाइल निरीक्षण व कच्चा वर्णक पोलिंग देते; दोन्ही Linux बॅकएंड एकाच अमलाचा वापर करतात.
- कर्णेल-अंतर्गत शून्य-कॉपी: `fs` व `tcp` दोन्ही सुरू असताना `SendFileDriver` अमलावत; `libc::sendfile` ने फाइल-अंतराल स्ट्रीमिंग सॉकेटमध्ये पाठवले जाते, एका वेळी जास्तीत जास्त 1 MiB; पाठवण-बफर भरला असता लेख्य-सज्जतेवर थांबून पुढे पाठवतं.
- समवय-विनाश: `EpollSock` च्या `Drop` मध्ये कॉल करणाऱ्या थ्रेडवर सुरक्षितपणे लगाव अननोद, स्लॉट परत, वर्णक बंद व थांबलेली कामे जागवली जातात; `EpollFile` ले `Rc<OwnedFd>` ने वर्णक सामायिक करतो, प्रगतीतील क्रिया प्रत्येकी क्लोन धरतात, शेवटचा मालक बंद करतो. वरचा पायरी एकाग्रिक `sock_drop` / `file_drop` ने हँडल थेट फेकतो, मुक्ती काम पाठवत नाही.
- ऑर्थोगोनल वैशिष्ट्य-विभागनी: `net`、`tcp`、`udp`、`uds`、`fs`、`ktls`、`signal`、`shm`、`proc`、`tty`、`watch` प्रत्येकाचे स्वतंत्र गेटिंग केलेले आहे आणि गरजेनुसार संबंधित प्रिमिटिव्ह्ज समाविष्ट केले जातात; Linux नसलेली टार्गेट्सही कंपाइल करता येतात।

## वैशिष्ट्य-गेट

| वैशिष्ट्य-नाव     | सोबत सुरू | नवीन क्षमता                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| एकाग्रिक रिकामी वैशिष्ट्य | नाही       | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net` | `hio_posix/net`、`hio_reactor/net`、`hio_buf` | `UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`, सॉकेट रेडिनेस-स्थिती आणि `NetDriver` / `NetStdDriver` |
| `tcp` | `net`、`hio_posix/tcp`、`hio_reactor/tcp` | `TcpDriver` अंमलबजावणी, व्हेक्टर प्रेषण-प्राप्ती, अ‍ॅडॅप्टिव्ह आकार-वर्गांनुसार ब्लॉक्सच्या लीजवर आधारित व्यवस्थापित पॅकेट-प्राप्ती |
| `udp` | `net`、`hio_posix/udp`、`hio_reactor/udp` | `UdpDriver` अंमलबजावणी, 64-पॅकेट बॅच प्रेषण-प्राप्ती, ECN प्रेषण-प्राप्ती व सेगमेंटेड प्रेषण |
| `uds` | `net`、`hio_posix/uds`、`hio_reactor/uds` | `UdsDriver` अंमलबजावणी, पाथ व अॅब्स्ट्रॅक्ट नेमस्पेस सॉकेट्स |
| `fs` | `hio_posix/fs`、`hio_linux_sys/fs`、`hio_fsblock` | `EpollFile`、`FsDriver`、`FsExtDriver`, सामायिक [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) इंजिन |
| `ktls` | `hio_linux_sys/ktls` | `tcp` देखील सक्षम असताना `EpollSock`, `AsKtlsFd` ची अंमलबजावणी करतो: `ktls_supported` तपासणीच्या निकालाची माहिती देते, `install_ktls`, `install_ktls_stream` मार्फत प्रेषण-प्राप्ती कीज स्थापित करते |
| `signal` | `hio_posix/signal`、`hio_linux_sys/signal` | `SignalDriver`, सिग्नल हँडल हा hio_linux_sys चा `LinuxSignal` आहे |
| `shm` | `hio_linux_sys/shm` | `ShmDriver` आणि `EpollShm` |
| `proc` | `hio_linux_sys/proc` | `ProcSpawnDriver`、`proc_spawn` आणि `proc_kill` |
| `tty` | `hio_posix/tty` | `TtyDriver` आणि `EpollRawGuard` |
| `watch` | `hio_linux_sys/watch` | `WatchDriver`, डिरेक्टरी निरीक्षण, प्रक्रिया-समाप्तीची प्रतीक्षा, कच्च्या डिस्क्रिप्टरची प्रतीक्षा आणि माउंट-टेबल निरीक्षणासाठी `EpollMountWatch` |

`fs` व `tcp` दोन्ही सुरू असताना, `EpollDriver` तसेच `SendFileDriver` अमल करते.

## फाइल-रचना

- `src/lib.rs`: मोड्यूल रचना, वैशिष्ट्य-गेट व crate मुळावरील सार्वजनिक निर्यात.
- `src/epoll/`: `EpollPlatform`、`EpollDriver`、`epoll` इव्हेंट लूप, सामायिक रेडिनेस-स्थिती `ReactorInner`, सहाय्यक ड्रेनिंग आणि `hio_slab::DeferQueue` विलंबित रांग (लेखन-इंटरेस्ट बदल, सॉकेट/लिसनर रिलीज)।
- `src/wake.rs`: `eventfd` व `AwakeFlag` यांनी तयार झालेले `EpollWake`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` अमल, `NetDriver` / `NetStdDriver` पासून सामायिक इंजिनकडे वळवणी, व वाचन-बाजूची सज्जता-कॅश नियंत्रण (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` वळवणी व `StreamVecHost` चे `MSG_NOSIGNAL` ब्रेक-पाठवण.
- `src/udp.rs`: `UdpDriver` वळवणी व `UdpBatchHost` चे पेकीट-दर-पेकीट परत.
- `src/uds.rs`: `UdsDriver` वळवणी; पाथ व अमूर्त-नामरूप-निकर सामायिक इंजिन कोड करते.
- `src/fs.rs`: अपारदर्शी `EpollFile` हँडल, `FsBlockHost` जोडणी व `FsDriver` वळवणी; सामान्य क्रिया `hio_fsblock::op` ने.
- `src/fs_ext.rs`: `FsExtDriver`, विखुरले-गुटले वाचन/लेखन, अंतराल-लॉक, लिंक व टाइमस्टॅम्प.
- `src/fs_bulk.rs`: hio_linux_sys ची घटक-डिरेक्टरी स्कॅन व व्हॉल्यूम माहिती-पुच्छी डिस्क-पूलकडे देते.
- `src/signal.rs`: `SignalDriver`, hio_linux_sys ची प्रक्रिया-स्तरावरील संकेत-नोंदणीत वळवणी.
- `src/watch.rs`: `WatchDriver` व `GenSlab`-आधारित टोकन-स्लॉट-तालिका; डिरेक्टरी, प्रक्रिया-निर्गम व कच्चा वर्णक प्रतीक्षा.
- `src/mount.rs`: माउंट-तालिका निरीक्षण `EpollMountWatch` व `GenSlab`-आधारित प्रतीक्षा-स्लॉट-तालिका.
- `src/proc.rs`: `ProcSpawnDriver`, hio_linux_sys च्या प्रक्रिया-उत्पत्ती अमलाला जोडलेले.
- `src/shm.rs`: `ShmDriver` व `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, `libc::sendfile` ने फाइल-अंतराल हलवते.
- `src/net_ext.rs`: `NetExtDriver` चे सॉकेट-सुधारण व मुळ हँडल निर्यात.
- `src/uds_pass.rs`: बहु-वर्णक हस्तांतर, `MAX_PASS_FD` व पाठवण-ग्रहण सहाय्य सामायिक इंजिनातून.
- `src/tty.rs`: टर्मिनल-कच्चा-मोड व आकार वाचन/लेखन.
- `tests/unit/`: `net.rs`、`mount.rs`、`watch.rs` आणि `epoll.rs` यामध्ये रेडिनेस गेटिंग, स्लॉट-टेबल्स व विलंबित रांगा यांचा समावेश आहे; एकीकरण चाचण्या `tests/` रूट निर्देशिकेत आहेत।
- टोपोलॉजी व घड्याळ hio_linux_sys ने; या crate ने पुनः निर्यात करत नाही.

## वापर व इंटरफेस

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // इतर थ्रेड EpollWake क्लोन करून wake पाठवू शकतात.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### मूलभूत ड्राइवर व थ्रेड-पार जाग्या

- `EpollPlatform` हे `Platform` अमल करते: `probe_topo` hio_linux_sys चे `LinuxTopo` परतवते, `new_driver` सध्याच्या थ्रेडशी जोडलेले `Rc<EpollDriver>` व थ्रेड-पार क्लोन होणारे `EpollWake` तयार करते. `EpollDriver::new` खाजगी आहे, निर्माण करणे हेच एकमात्र प्रवेशद्वार.
- `EpollDriver` हे `IoDriver` अमल करते: `flush_submit` (सज्जता-मॉडेलमध्ये पाठव-पत्रिका नाही, सध्याच्या फेरीत बंद केलेले संकेत-हस्तांतरांची संख्या परतवतो), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (`epoll` वर्णक परतवतो) व `local_wake`.
- `EpollDriver::cfg()` निर्मितीवेळीचे `DriverCfg` परतवतो; `register_aux_drain` ने दुर्बल-रेफरन्स सहाय्यक-खालीगळती हुक नोंदवले जाते; `fs` सुरू केल्यावर, `fs_pool_started` व `fs_pool` अनुक्रमे या लूपच्या डिस्क-पूलची रचना व सुरूवात.
- `EpollWake` हे `RemoteWake` अमल करते, `wake` कोणत्याही थ्रेडवरून पाठवता येते. हँडल `new_driver` ने तयार केले जाते, क्लोन एकाच `eventfd` सामायिक करतात; लूप बंद झाल्यावर कॉल रिकामी क्रिया ठरते.
- `hio_posix::aux::AuxDrain::drain` सध्याच्या फेरीत हाताळलेल्या प्रवेशांची संख्या परतवतो. `submit_wait` झोपण्यापूर्वी व परताव्यानंतर नोंदवलेल्या स्रोतांचा एकदा खाली करतो; मुख्य-थ्रेडने टाकलेले प्रवेश टाइमरची वाट पाहत नाहीत.

### टोपोलॉजी व घड्याळ

- hio_linux_sys चे `LinuxTopo` हे `Topology` अमल करते; परवानगी असलेले लॉजिकल CPU वाचते व `pin_current`, `pin_verify` कोर-बंधन देते.
- hio_linux_sys चे `LinuxClock` हे `Clock` अमल करते; `now_ns` एकतर-घड्याळ वाचते; `mono_now_ns` त्याच घड्याळाचे नॅनोसेकंद टाइमस्टॅम्प परतवते.
- `platform::IS_NATIVE` सध्याच्या संकलन Linux प्लॅटफॉर्मसाठी आहे का ते दर्शवते.

### सॉकेट व बफर

`net` वैशिष्ट्य सुरू असणे आवश्यक.

- `UnboundSock` हे अद्याप एखाद्या लूपकडे न जोडलेल्या वर्णकाचे घेते, `AsRawFd` व `AsFd` अमल करते; `domain`, `sock_type` ने प्रोटोकॉल-कुळध व प्रकार पाहता येतो, व मूल्यानुसार लक्षित कोरकडे हलवता येते.
- `EpollSock` म्हणजे लूपकडे गोडवलेले सॉकेट; `raw_fd`, `domain`, `sock_type` व `AsRawFd` देते. हा प्रकार थ्रेड-पार नेता येत नाही; बंद केल्यावर `raw_fd` `-1` परतवतो.
- `EpollBufPool` व `EpollManagedBuf` हे अनुक्रमे [hio_buf](https://docs.rs/hio_buf) मधील `ManagedBufPool` व `ManagedBuf` चे प्रकार-विलेखन; इतर बॅकएंडसोबत एकाच अमलाचा वापर.
- `EpollDriver` हे `NetDriver` अमल करते: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` व एकनिश्चित `sock_drop`; तसेच `NetStdDriver` अमल करून `sock_from_std_tcp` व `sock_from_std_udp` देतो.
- नवीन वर्णकांना एकनिश्चित अ-अवरोधक व `FD_CLOEXEC` लावले जाते, `SockCfg` ने पत्ता-पुनर्वापर, पाठवण-ग्रहण बफर व `IPV6_V6ONLY` इत्यदी पर्याय लागू.

### TCP व फाइल-पाठवणी

`tcp` वैशिष्ट्य सुरू असणे आवश्यक.

- `EpollDriver` हे `TcpDriver` अमल करते: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` व `tcp_shutdown`.
- `tcp_connect_with` आधी साधारण जोडणी पूर्ण करून पहिले पेकीट पाठवते; असंघत जोडणी लेख्य-सज्जतेला संकेत म्हणून वापरते व `SO_ERROR` ने यश व नाकारणी वेगळ्या करतो.
- `tcp_recv_managed` केवळ कर्णेलने दिलेली वाचन-सज्जता स्वीकारते; प्रत्येक सॉकेटाला 3-बिट स्वयंस्वी-आकार-वर्ग (K1/K2/K4/K16/K64, सुरुवातीला K4) ने पूल-ब्लॉक किरायावर घेतले जाते: ब्लॉक-क्षमता भरून वाचले असता एक पायरी वर, सलग कमी वाचनानंतर एक पायरी खाली, `EAGAIN` पातळी तशीच. हॉट-पाथवर आता `FIONREAD` वापरत नाही, जुनी कडा पुन्हा तपासण्यासाठी `MSG_PEEK` ची गरजही नाही; `FIONREAD` फक्त `NetExtDriver::sock_fionread` सार्वजनिक क्षमता-पुच्छी म्हणून ठेवले आहे.
- वेक्टर ग्रहणात `readv`, वेक्टर पाठवणत `MSG_NOSIGNAL` सोबत `sendmsg`; 16 पर्यंतचे `iovec` स्टॅकवर, त्यानंतर वळणावर व `UIO_MAXIOV` मर्यादेखाल. `tcp_send_zc` `epoll` वर शून्य-कॉपी पाथ नाही, `tcp_send` सारखेच.
- `fs` व `tcp` दोन्ही सुरू असताना, `SendFileDriver::send_file_raw` ने `sendfile` ने फाइल-अंतराल हलवले जाते; ऑफसेट `i64` मर्यादेपेक्षा जास्त असल्यास त्रुटी, लांबी उरलेल्या मापन-अंतरालानुसार कापली जाते, शून्य-लांबी विनंती थेट परतते.
- `ktls` सक्षम केल्यावर, `EpollSock` ची `AsKtlsFd` अंमलबजावणी `ktls_supported` द्वारे `probe_kernel_tls` च्या कॅश केलेल्या निकालाची माहिती देते; `install_ktls`, `install_ktls_stream` मार्फत स्ट्रीम-विरहित हँडल्स नाकारल्यानंतर प्रेषण-प्राप्ती कीज स्थापित करते; हे वैशिष्ट्य सक्षम नसताना `AsKtlsFd` ची अंमलबजावणी रिकामी असते आणि क्षमता-बिट असत्य असते।

### UDP हस्तांतर

`udp` वैशिष्ट्य सुरू असणे आवश्यक.

- `EpollDriver`, `UdpDriver` ची अंमलबजावणी करतो: समकालिक कॉन्फिगरेशन `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`; असिंक्रोनस प्रेषण-प्राप्ती `udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`; नॉनब्लॉकिंग जलद मार्ग `try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`।
- एका घटकाच्या कमालीत 64 डेटाग्रॅम. घटक-पाठवण/ग्रहण आधी एकदा `recvmmsg`, `sendmmsg` ने संपूर्ण घटक पूर्ण करते; कर्णेलमध्ये अमल नसल्यास पेकीट-दर-पेकीट `recvmsg`, `sendmsg` वर परत.
- `set_gro` ने `UDP_GRO` लावले जाते; `gso_max_seg` ने एकदा प्रयत्न-सेटिंगने `UDP_SEGMENT` समर्थन तपासले जाते, पत्ता-कुळधनुसार Payload कमाल परतवतो (IPv4 65507, IPv6 65487), प्रयत्न अपयशी किंवा रीसेट अपयशी असल्यास 1 परतवतो; `udp_send_gso` ने जास्तीत जास्त 64 विभाग एका `UDP_SEGMENT`-सह `sendmsg` मध्ये मिळवले जाते.
- जोडलेल्या सॉकेटचे लक्षित-पत्ता गोडवणी व `udp_connect` कॅश्हड विरोधीने तपासले जाते; घटक-पाठवणीत प्रत्येक घटकासाठी `getpeername` घेतला जात नाही; लक्षित-पत्ता जुळला नाही असताही `EISCONN` ने नाकारले जाते.

### Unix डोमेन सॉकेट

`uds` वैशिष्ट्य सुरू असणे आवश्यक.

- `EpollDriver` हे `UdsDriver` अमल करते: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` व `uds_shutdown`; फाइल-सिस्टम पाथ व पहिला बाइट NUL असलेला अमूर्त नाव समर्थित.
- `uds_bind` ला `EADDRINUSE` भेटली असता आधी पाथ तपासले जाते; सुरू सॉकेट-फाइल असूनही जोडणी नाकारणाऱ्या जुन्या प्रवेशाच काढून पुन्हा प्रयत्न केला जातो, चालू ऐकणारे व साधारण फाइल्स तशाच राहतात.

### फाइल क्रिया

`fs` वैशिष्ट्य सुरू असणे आवश्यक.

- `EpollFile` ने `raw_fd`, `AsRawFd` व `Debug` दिले. बंद केल्यावर `raw_fd` `-1` परतवतो.
- `EpollDriver` हे `FsDriver` अमल करते: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, एकनिश्चित `file_drop`, तसेच `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` ला `O_DIRECT` व कॅश बंद करणाऱ्या संकेत समर्थित; ठिकाणी वाचन/लेखन साठी `pread` व `pwrite` वापरले जाते, सामायिक फाइल-कर्सर हलवत नाही; `file_sync` मध्ये `SyncMode::Data` व `Barrier` साठी `fdatasync`, `Full` साठी `fsync`.
- `EpollDriver` हे `FsExtDriver` अमल करते: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` व `fs_set_time`.

### संकेत

`signal` वैशिष्ट्य सुरू असणे आवश्यक.

- `EpollDriver` हे `SignalDriver` अमल करते; `Cap::signal` म्हणजे `POSIX_SUPPORTED`; `signal_open`, `signal_next` व `signal_close` देतो. संकेत-हँडल म्हणजे `hio_linux_sys::signal::LinuxSignal`; `io_uring` बॅकएंडसोबत एकाच प्रक्रिया-स्तरावरील संकेत-नोंदणी व प्रकृतीचे वापर.
- प्रसूती-स्थिती ड्राइवरवर कॅश्हड; `signal_open` खरे लावतो, `signal_close` व लूप बंद करताना खऱ्या स्थितीनुसार पुन्हा भरले जाते; कोणी ऐकत नसलेल्या फेरी संकेत-स्थिती उभारत नाही.

### प्लॅटफॉर्म-पार संकलन

न-Linux लक्ष्येखाली crate ची मुख्य रचना रिकामी असते; ड्राइवर, नेटवर्क, फाइल व संकेत-प्रकार यांचे अस्तित्वच नाही. वरच्या वर्कस्पेसला त्यामुळे macOS, Windows इत्यादी वातावरणांमध्ये प्लॅटफॉर्म-पार संकलन व तपासणी पूर्ण करता येते.
