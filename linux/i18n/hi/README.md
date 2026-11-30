[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio रनटाइम का Linux बैकएंड, जो सीधे `io_uring` मूल कर्नेल इंटरफ़ेस पर आधारित है, सिंगल-कोर एक्जिक्यूशन लूप को टोपोलॉजी डिटेक्शन, मिश्रित विज़, फिक्स्ड फाइल स्लॉट, TCP, कर्नेल TLS, UDP बैच प्रोसेसिंग एवं सेशन एग्रीगेशन, Unix डोमेन सोकेट तथा फाइल एसिंक्रोनस प्राइमिटिव्स प्रदान करता है।

कंप्लीशन-टाइप कर्नेल रिक्वेस्ट वापसी से पूर्व बफ़र एवं डिस्क्रिप्टर स्टेट को पकड़े रहती हैं, जबकि सामान्य सिस्टम थ्रेड किसी भी रिंग से संबद्ध नहीं होते। `hio_linux` रिंग इंस्टेंस, इन-फ्लॉट स्लॉट तथा बफ़र पूल को एकल वर्क कोर पर पिन करता है, केवल क्रॉस-थ्रेड शेयर्ड विज़ हैंडल `LinuxWake` साझा करता है; विज़ प्राथमिकता शेयर्ड अटोमिक वेक-फ्लैग से होती है, समप्रक्रिया वर्क कोर सीधे मैसेज रिंग के जरिए कंप्लीशन इवेंट डिलीवर कर सकते हैं।

## कोर फीचर

- ज़ीरो-वैप्ड कर्नेल इंटरफ़ेस: सबमिशन क्यू इटम, कंप्लीशन क्यू इटम एवं शेयर्ड रिंग हेड को कर्नेल ABI के अनुसार बाइट-बाइट मैप किया गया है, कम्पाइल-टाइम साइज़ एवं ऑफ़सेट एसेर्शन द्वारा सत्यापित, किसी थर्ड-पार्टी वैपिंग लाइब्रेरी के बिना।
- प्रगतिशील फीचर नेगोशिएशन: रिंग इनिशियलाइज़ेशन कर्नेल वर्शन की सपोर्ट के अनुसार `EINVAL` फ्लैग को फ़ॉलबैक करता है, ऑपकोड डिटेक्शन एवं रिंग डिस्क्रिप्टर रजिस्ट्रेशन दोनों बेस्ट-एफ़ॉर्ट एनबल होते हैं और अनुपलब्धता पर जेनरिक पाथ पर वापस आ जाते हैं।
- मिश्रित क्रॉस-कोर विज़: `LinuxWake` वेक-फ्लैग, `eventfd` एवं टार्गेट रिंग डिस्क्रिप्टर को पकड़े हुए है; टार्गेट कोर स्लीपिंग में न हो तो सिस्टम कॉल ट्रिगर नहीं होती, क्रॉस-वर्क-कोर प्राथमिकता से `IORING_OP_MSG_RING` ज़ीरो-हैंडल डिलीवरी जाती है, सामान्य थ्रेड `eventfd` पर फ़ॉलबैक करते हैं।
- एसिंक्रोनस कैंसलेशन एवं ऑरफ़न रिक्लेम: `OpFuture` इन-फ्लॉट स्टेट में ड्रॉप होने पर बफ़र ऑनर्सिप शीप को स्लॉट कॉन्टेक्स्ट को हांसल करती है और एसिंक्रोनस कैंसलेशन क्यू करती है, कर्नेल में देरी से वापसी के पश्चात बफ़र, बफ़र-रिंग लोन ब्लॉक या नए रिसीव डिस्क्रिप्टर को रिलीज़ किया जाता है।
- एकल सबमिट वेट: वेक पोलिंग व स्टेज्ड सबमिट एक ही `submit_and_wait(1, ...)` के ज़रिए कर्नेल में प्रवेश करते हैं; प्रतीक्षा राउंड अब सबमिट के लिए एक अतिरिक्त सिस्टम कॉल का खर्च नहीं करता।
- स्क्रैच बफर का पुनर्भोग: शॉर्ट-पथ ओपन व छोटे scatter-gather ड्राइवर के भीतर `ScratchPool` साझा करते हैं; पाथ बफर व `iovec` टैबल राउंड के साथ पुनर्भोगित होते हैं, idle पर retain cap के अनुसार थ्रॉटल्ड रीक्लेम होता है।
- एकल स्लॉट लुकअप: कंप्लीशन इवेंट एक ही `get_checked_mut` से एक साथ जनरेशन सत्यापित कर स्लॉट प्राप्त करता है; free या expired कंप्लीशन सीधे डिसकार दिए जाते हैं, बार-बार टैबल लुकअप नहीं होता।
- सिंक्रोनस डीस्ट्रक्शन: `LinuxFile` व `LinuxSock` एकल-कोर `Rc<OwnedFd>` साझा करते हैं, in-flight ऑपरेशन प्रत्येक एक क्लोन धारण करते हैं; `Drop` डिफ़ॉल्ट `file_drop` / `sock_drop` के ज़रिए कॉलिंग थ्रेड में cancel-safe रूप से रिलीज़ करता है, टास्क क्यू नहीं करता।
- शर्तानुसार idle reclaim: `has_dirty_reclaim` केवल slab में reclaimable पेज मिलने पर, reclaim hook पंजीकृत होने पर, या staged buffer retain cap से ऊपर होने पर सत्य होता है; इसलिये idle-spin लूप अनंतकाल तक ब्लॉक कर सकता है बिना spin किए।
- ऑर्थोगनल फीचर स्लाइस: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` प्रत्येक स्वतंत्र रूप से गेटेड कम्पाइल होते हैं; गैर-Linux टार्गेट पर सामान्य कम्पाइल होता है, केवल `LinuxError` एक्सपोर्ट होती है।

## फीचर गेटिंग

| फीचर नाम           | सह-एनबल                       | नवीन क्षमता                                                                                                      |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| डिफ़ॉल्ट खाली फीचर | कोई नहीं                      | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                             |
| `net`              | कोई नहीं                      | संपीर्ण फिक्स्ड फाइल स्लॉट टेबल, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                   |
| `tcp`              | `net`                         | `TcpDriver` इम्प्लीमेंशन, बफ़र-रिंग मैनेज्ड रिसीव (सहित `ENOBUFS` रीफिल) एवं `SEND_ZC` ज़ीरो-कॉपी राइट फ़ॉलबैक   |
| `ktls`             | कोई नहीं (`tcp` एक साथ चाहिए) | `SOL_TLS` / `TCP_ULP` की इंसटॉलेशन एवं `AsKtlsFd`                                                                |
| `udp`              | `net`                         | `UdpDriver` इम्प्लीमेंशन, 64-पैकेट बैच सेंड/रिसीव, GSO/GRO सेशन एग्रीगेशन एवं नॉन-ब्लॉकिंग बर्स्ट फ़ास्ट-पाथ     |
| `uds`              | `net`                         | `UdsDriver` इम्प्लीमेंशन, `AF_UNIX` पाथ एवं अब्सट्रैक्ट सोकेट एसिंक्रोनस कनेक्ट/सेंड/रिसीव                       |
| `fs`               | कोई नहीं                      | `LinuxFile`, `FsDriver` फिक्स्ड रीड/राइट, `O_DIRECT`, `fsync`/`fdatasync`, प्री-एलॉकेशन एवं डायरेक्टरी मैनेजमेंट |

`fs` एवं `tcp` एक साथ एनबल होने पर, `LinuxDriver` अतिरिक्त रूप से `SendFileDriver` इम्प्लीमेंट करता है, पाइप पूल के सहारे `splice` के जरिए फाइल से सोकेट तक ज़ीरो-कॉपी ट्रांसफ़र पूर्ण होता है।

## फाइल लेआउट

- `src/lib.rs`: मॉड्यूल संगठन, फीचर गेटिंग एवं क्रेट रूट पब्लिक एक्सपोर्ट।
- `src/error.rs`: `LinuxError` एवं `io::Error` में कन्वर्सन।
- `src/topo.rs`: `LinuxTopo` टोपोलॉजी पार्सिंग (cgroup/cpuset कोटा का पालन) एवं `LinuxClock`।
- `src/uring/abi.rs`: `io_uring` कर्नेल स्ट्रक्चर, कन्स्टेंट, `op_code` एवं सिस्टम कॉल वैप।
- `src/uring/ring.rs`: रिंग मेमरी मैपिंग, सबमिशन एवं कंप्लीशन कर्सर एडवांसमेंट।
- `src/uring/mod.rs`: `LinuxPlatform` एवं `LinuxDriver` इवेंट लूप इम्प्लीमेंशन।
- `src/wake.rs`: अटोमिक वेक-फ्लैग, `eventfd` एवं मैसेज-रिंग विज़ इम्प्लीमेंशन `LinuxWake`।
- `src/cancel.rs`: `UringOp`, `OpFuture` कैंसलेशन रिक्लेम स्टेट मशीन एवं टाइमाउट प्राइमिटिव।
- `src/net.rs`: संपीर्ण फिक्स्ड फाइल स्लॉट, `LinuxSock`, `UnboundSock`, `LinuxBufPool` एवं `NetDriver`।
- `src/bufring.rs`: कर्नेल-रजिस्टर्ड बफ़र रिंग `PbufRing` एवं स्लॉट रिक्लेम।
- `src/tcp.rs`: `TcpDriver`, वेक्टर सेंड/रिसीव एवं `MSG_FASTOPEN` कनेक्ट।
- `src/tcp_zc.rs`: मैनेज्ड रिसीव, बफ़र-रिंग `ENOBUFS` सिलियंस एवं `SEND_ZC` ज़ीरो-कॉपी सेंड।
- `src/ktls.rs`: `SOL_TLS` की स्ट्रक्चर एवं `install_ktls_key`।
- `src/udp.rs`: `UdpDriver`, GSO/GRO कंट्रोल मैसेज कोडिंग/डिकोडिंग एवं अनुपलब्ध कर्नेल ऑटो-फ़ॉलबैक।
- `src/uds.rs`: `UdsDriver` एवं ऑरफ़न कनेक्शन रिसीव डिस्क्रिप्टर रिक्लेम।
- `src/fs.rs`: `LinuxFile` एवं `FsDriver` पूर्ण एसिंक्रोनस फाइल, डायरेक्टरी एवं सिंक प्राइमिटिव।
- `src/splice.rs`: पाइप पूल मैनेजमेंट एवं `SendFileDriver`।
- `examples/wake_cancel.rs`: क्रॉस-थ्रेड विज़, एसिंक्रोनस नॉप एवं टाइमाउट बफ़र रिटर्न डेमो।

## उपयोग एवं इंटरफ़ेस

निम्नलिखित पूर्ण चालू उदाहरण `examples/wake_cancel.rs` से मेल खाता है:

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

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

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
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

### बेसिक ड्राइवर एवं क्रॉस-कोर विज़

- `LinuxPlatform` `Platform` को इम्प्लीमेंट करता है, `new_driver` के जरिए करंट थ्रेड से बंधित `Rc<LinuxDriver>` एवं क्रॉस-थ्रेड ट्रांसफ़र योग्य `LinuxWake` बनाता है।
- `LinuxDriver` `IoDriver` implement करता है (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), व `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` तथा स्टेट ऑब्जरवेशन मीथड्स (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) प्रदान करता है।
- `LinuxWake` `RemoteWake` को इम्प्लीमेंट करता है, `wake` सामान्य थ्रेड के लिए है, `wake_from_core` कॉलिंग थ्रेड ड्राइवर पकड़े होने पर मैसेज-रिंग डायरेक्ट डिलीवरी की प्राथमिकता देता है।
- `op_code` इनर्नल प्रोब द्वारा उपयोग की गई `io_uring` ऑपकोड कन्स्टेंट एक्सपोज़ करता है।

### टोपोलॉजी डिटेक्शन एवं क्लॉक

- `LinuxTopo` `Topology` को इम्प्लीमेंट करता है, सिस्टम CPU, NUMA नोड, हाइपरथ्रेडिंग ग्रुप एवं cpuset/cgroup लिमिट पढ़ता है तथा कोर एफ़िनिटी बाइंडिंग प्रदान करता है।
- `LinuxClock` `Clock` को इम्प्लीमेंट करता है, `mono_now_ns` मोनोटोनिक नैनोसेकंड टाइमस्टैम्प लौटता है।
- `platform::IS_NATIVE` वर्तमान बिल्ड का Linux प्लेटफ़ॉर्म पर टार्गेटेड है या नहीं, इंगित करता है।

### जेनरिक सोकेट एवं फिक्स्ड फाइल टेबल

`net` फीचर एनबल करना आवश्यक है।

- `UnboundSock` किसी विशिष्ट `io_uring` रिंग से अबाउंड्ड मूल सोकेट डिस्क्रिप्टर को कैप्सूल करता है (`AsRawFd` एवं `AsFd` इम्प्लीमेंट, `domain` / `sock_type` से प्रोटोकॉल फैमिली एवं टाइप व्यहार), `sock_adopt` के जरिए टार्गेट कोर पर माइग्रेट किया जा सकता है।
- `LinuxSock` वैकल्पिक फिक्स्ड फाइल स्लॉट इंडेक्स (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`) को माउंट करता है, ऑनर्सिप डीस्ट्रक्शन पर स्लॉट ऑटो-डिस्रीजिस्टर एवं डिस्क्रिप्टर क्लोज़ होता है।
- `LinuxBufPool` एवं `LinuxManagedBuf` पेज-एरिना-आधारित रिसीव बफ़र मैनेजमेंट प्रदान करते हैं; कर्नेल बफ़र-रिंग रजिस्ट्रेशन सपोर्ट (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`)।
- `LinuxDriver` `NetDriver` implement करता है (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, डिफ़ॉल्ट `sock_drop`), व फिक्स्ड फाइल टैबल ऑब्जरवेशन व पोलिंग इंटरफेस (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`) प्रदान करता है।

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

- `fs` feature सक्षम करने पर `LinuxFile` (`raw_fd` व `AsRawFd`) एक्सपोर्ट होता है, `LinuxDriver` `FsDriver` implement करता है व `direct_supported` प्रोब, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` व `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` से जाते हैं), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, डिफ़ॉल्ट `file_drop`, तथा `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` प्रदान करता है।
- `fs` एवं `tcp` एक साथ एनबल होने पर, `LinuxDriver` `SendFileDriver::send_file_raw` को इम्प्लीमेंट करता है, कोर-इनटो पायप्स को कैश करता है तथा `splice` के जरिए फाइल रेंज को स्ट्रीमिंग सोकेट पर एसिंक्रोनसली ट्रांसफ़र करता है।

### गैर-Linux क्रॉस-बिल्ड

गैर-Linux टार्गेट पर ड्राइवर, नेटवर्क एवं फाइल टाइप एक्सपोर्ट नहीं होते, केवल `LinuxError` एवं `From<LinuxError> for io::Error` रहता है, जिससे उपरोक्त वर्कस्पेस macOS, Windows आदि पर क्रॉस-प्लेटफ़ॉर्म कम्पाइल एवं चेक पूरा कर सकें।
