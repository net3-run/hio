[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio रनटाइमचे Linux बॅकएंड, जे थेट `io_uring` मूळ कर्नल इंटरफेसवर आधारित आहे, एकल-कोर एक्झिक्यूशन लूपला टोपोलॉजी डिटेक्शन, मिक्स्ड वकअप, फिक्स्ड फाइल स्लॉट्स, TCP, कर्नल TLS, UDP बॅच प्रोसेसिंग व सेगमेंटेशन ऍग्रिगेशन, Unix डोमेन सॉकेट्स आणि फाइल असिंक्रोनस प्रिमिटिव्ह प्रदान करते.

कम्प्लीशन-टाइप कर्नल रिक्वेस्ट परतण्यापूर्वी नेहमी बफर व डिस्क्रिप्शन स्टेट धरून ठेवते, तर साधे सिस्टम थ्रेड्स कोणत्याही रिंगशी संबंधित नसतात. `hio_linux` रिंग इन्स्टन्स, इन-फ्लाइट स्लॉट्स व बफर पूल एकाच वर्क कोरला फिक्स करतो, फक्त क्रॉस-थ्रेड शेअर्ड वकअप हँडल `LinuxWake` शेअर करतो; वकअप प्राधान्यने शेअर्ड अटॉमिक वॉकी फ्लॅग वापरतो, सॅम-प्रॉसेस वर्क कोर थेट मॅसेज रिंगमधून कम्प्लीशन इव्हेंट देऊ शकतो.

## मुख्य वैशिष्ट्ये

- शून्य-रॅपिंग कर्नल इंटरफेस: सबमिट क्यू इटम्स, कम्प्लीशन क्यू इटम्स व शेअर्ड रिंग हेड्स कर्नल ABI नुसार बाइट-बा-बाइट मॅप होतात, कॉम्पायल-टाइम साइझ व ऑफसेट अ‍ॅरेशनने तपासले जातात, तृतीयक र‍ॅपिंग लायब्ररीने न करता.
- प्रगतिशील फीचर नेगोशिएशन: रिंग इनिशियलायझेशन कर्नल आवृत्तीच्या सपोर्टनुसार `EINVAL` फ्लॅग्सवर फॉलबॅक करते, ऑपकोड डिटेक्शन व रिंग डिस्क्रिप्टर रजिस्ट्रेशन संपूर्ण प्रयत्नांनी सक्षम करतो व उपलब्ध नसल्यास जनरल पाथवर परततो.
- मिक्स्ड क्रॉस-कोर वकअप: `LinuxWake` वॉकी फ्लॅग, `eventfd` व टार्गेट रिंग डिस्क्रिप्टर धरून असतो; टार्गेट कोर स्लिपिंगमध्ये नसेल तर सिस्टम कॉल टरिगर होत नाही, क्रॉस-वर्क-कोर प्राधान्यने `IORING_OP_MSG_RING` शून्य-हँडल डिस्पॅच वापरतो, साधे थ्रेड्स `eventfd` वर फॉलबॅक करतात.
- असिंक्रोनस कॅन्सेल व ऑर्फन रीक्लेम: `OpFuture` इन-फ्लाइट स्थितीत वार्षत केल्यास बफर ऑनरशाप स्लॉट कन्टेक्स्टला हस्तांतरित करून असिंक्रोनस कॅन्सेल क्यू करते, कर्नल लेट रिटर्ननंतर बफर, बफर रिंग लोन ब्लॉक किंवा नवीन रिसेव्ह डिस्क्रिप्टर मुक्त करतो.
- एकच सबमिट-प्रतीक्षा: वेकअप पोलिंग आणि स्थगित सबमिशन एकाच `submit_and_wait(1, ...)` द्वारे कर्नलमध्ये प्रवेश करतात; त्यामुळे प्रतीक्षेच्या फेरीत सबमिशनसाठी आता एक अतिरिक्त सिस्टम कॉल करावा लागत नाही.
- तात्पुरत्या बफरचा पुनर्वापर: लहान पथांसाठीचे ओपन आणि लहान स्कॅटर-गॅदर ऑपरेशन ड्राइव्हरमधील `ScratchPool` सामायिक करतात; पथ बफर आणि `iovec` सारणी प्रत्येक फेरीत पुन्हा वापरली जातात आणि निष्क्रिय असताना राखीव मर्यादेनुसार थ्रॉटल करून पुनःप्राप्त केली जातात.
- एकच स्लॉट शोध: पूर्णतेची घटना एकाच `get_checked_mut` ने जनरेशन सत्यापित करते आणि स्लॉट मिळवते; आधीच मुक्त केलेले किंवा कालबाह्य कंप्लीशन थेट टाकून दिले जातात, सारणीत पुन्हा शोध घेतला जात नाही.
- समकालिक डिस्ट्रक्शन: `LinuxFile` आणि `LinuxSock` सिंगल-कोर `Rc<OwnedFd>` सामायिक करतात; प्रगतीपथावरील ऑपरेशन्स प्रत्येकी क्लोन धारण करतात; `Drop` डीफॉल्ट `file_drop` / `sock_drop` मार्फत कॉल करणाऱ्या थ्रेडवर रद्दीकरणासह सुरक्षितपणे रिलीज करते आणि कोणतेही टास्क रांगेत टाकत नाही.
- अटींनुसार निष्क्रिय पुनःप्राप्ती: slab मध्ये पुनःप्राप्त करता येणारे पृष्ठ दिसले, पुनःप्राप्ती हुक नोंदणीकृत असला किंवा तात्पुरता बफर राखीव मर्यादेपेक्षा जास्त असल्यासच `has_dirty_reclaim` सत्य धारण करते; त्यामुळे निष्क्रिय लूप अनिर्बंध काळ ब्लॉक होऊ शकतो आणि निरर्थक फिरत नाही.
- ऑर्थोगोनल फीचर स्लाइस: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` एकमेकांपासून स्वतंत्र गेटेड कंपाइलेशन; नॉन-Linux टार्गेट्स सामान्यपणे कंपाइल होऊ शकतात, फक्त `LinuxError` निर्यात होते.

## फीचर गेटिंग

| फीचर नाव         | सह-सक्षम                     | नवीन क्षमता                                                                                                         |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| डिफॉल्ट रिक फीचर | नाही                         | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                |
| `net`            | नाही                         | स्पार्स फिक्स्ड फाइल स्लॉट टेबल, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                      |
| `tcp`            | `net`                        | `TcpDriver` इम्प्लिमेंटेशन, बफर रिंग मॅनेज्ड रिसेप्शन (सह `ENOBUFS` रिफिल) व `SEND_ZC` ज़يرو-कॉपि राइट फॉलबॅक       |
| `ktls`           | नाही (`tcp` सह सक्षम आवश्यक) | `SOL_TLS` / `TCP_ULP` की इंस्टॉलेशन व `AsKtlsFd`                                                                    |
| `udp`            | `net`                        | `UdpDriver` इम्प्लिमेंटेशन, 64-पॅकेट बॅच रिसेप्ट/सेंड, GSO/GRO सेगमेंटेशन ऍग्रिगेशन व नॉन-ब्लॉकिंग बर्स्ट फास्ट-पाथ |
| `uds`            | `net`                        | `UdsDriver` इम्प्लिमेंटेशन, `AF_UNIX` पाथ व अब्स्ट्रॅक्ट सॉकेट असिंक्रोनस कनेक्ट रिसेप्ट/सेंड                       |
| `fs`             | नाही                         | `LinuxFile`, `FsDriver` पॉइंट रिड/राइट, `O_DIRECT`, `fsync`/`fdatasync`, प्री-अ‍लॉकेशन व डायरेक्टरी मॅनेजमेंट       |

`fs` व `tcp` एकत्र सक्षम केल्यास, `LinuxDriver` `SendFileDriver` अतिरिक्त इम्प्लिमेंट करते, पायप पूलद्वारे `splice` मधून फाइल-ला-सॉकेट ज़يرو-कॉपि ट्रांसफर पूर्ण करते.

## फाइल लेआउट

- `src/lib.rs`: मॉड्यूल संघटना, फीचर गेटिंग व crate रुट पब्लिक एक्सपोर्ट्स.
- `src/error.rs`: `LinuxError` व `io::Error` मध्ये रूपांतरण.
- `src/topo.rs`: `LinuxTopo` टोपोलॉजी पार्सिंग (cgroup/cpuset क्वॉट्सा पालन करून) व `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` कर्नल स्ट्रक्चर, कॉन्स्टंट्स, `op_code` व सिस्टम कॉल र‍ॅपर्स.
- `src/uring/ring.rs`: रिंग मेमरी मॅपिंग, सबमिट व कम्प्लीशन कर्सर प्रगती.
- `src/uring/mod.rs`: `LinuxPlatform` व `LinuxDriver` इव्हेंट लूप इम्प्लिमेंटेशन.
- `src/wake.rs`: अटॉमिक वॉकी फ्लॅग, `eventfd` व मॅसेज रिंग वकअप इम्प्लिमेंटेशन `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` कॅन्सेल रीक्लेम स्टेट मशीन व टाइमआउट प्रिमिटिव्ह.
- `src/net.rs`: स्पार्स फिक्स्ड फाइल स्लॉट्स, `LinuxSock`, `UnboundSock`, `LinuxBufPool` व `NetDriver`.
- `src/bufring.rs`: कर्नल-रजिस्टर बफर रिंग `PbufRing` व स्लॉट रीक्लेमेशन.
- `src/tcp.rs`: `TcpDriver`, वेक्टर रिड/राइट व `MSG_FASTOPEN` कनेक्शन.
- `src/tcp_zc.rs`: मॅनेज्ड रिसेप्शन, बफर रिंग `ENOBUFS` सेल्फ-हेलिंग व `SEND_ZC` ज़يرو-कॉपि सेंड.
- `src/ktls.rs`: `SOL_TLS` की स्ट्रक्चर व `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO कंट्रोल मॅसेज कोडिंग/डेकोडिंग व असाध्य कर्नल ऑटो फॉलबॅक.
- `src/uds.rs`: `UdsDriver` व ऑर्फन कनेक्शन रिसेव्ह डिस्क्रिप्टर रीक्लेमेशन.
- `src/fs.rs`: `LinuxFile` व `FsDriver` संपूर्ण असिंक्रोनस फाइल, डायरेक्टरी व सिंक्रोनायझेशन प्रिमिटिव्ह.
- `src/splice.rs`: पायप पूल मॅनेजमेंट व `SendFileDriver`.
- `examples/wake_cancel.rs`: क्रॉस-थ्रेड वकअप, असिंक्रोनस नॉप व टाइमआउट बफर रिटर्न डेमो.

## वापर व इंटरफेस

खालील संपूर्ण चालू-योग्य उदाहरण `examples/wake_cancel.rs` शी संबंधित आहे:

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

### बेसिक ड्रायव्हर व क्रॉस-कोर वकअप

- `LinuxPlatform` `Platform` इम्प्लिमेंट करते, `new_driver` द्वारे सध्याच्या थ्रेडशी बद्ध `Rc<LinuxDriver>` व क्रॉस-थ्रेड व्हायन करू शकणारा `LinuxWake` तयार करते.
- `LinuxDriver`, `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) ची अंमलबजावणी करतो आणि `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` तसेच स्थिती निरीक्षण पद्धती (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) उपलब्ध करून देतो.
- `LinuxWake` `RemoteWake` इम्प्लिमेंट करते, `wake` साध्या थ्रेड्ससाठी, `wake_from_core` कॉलिंग थ्रेडने ड्रायव्हर धरून असताना प्राधान्यने मॅसेज रिंग डायरेक्ट डिस्पॅच वापरतो.
- `op_code` इनर्नल प्रोब्स वापरणाऱ्या `io_uring` ऑपकोड कॉन्स्टंट्स प्रकट करते.

### टोपोलॉजी डिटेक्शन व क्लॉक

- `LinuxTopo` `Topology` इम्प्लिमेंट करते, सिस्टम CPU, NUMA नोड्स, हायपरथ्रेडिंग ग्रुप्स व cpuset/cgroup मर्यादा वाचून कोर अ‍ॅफिनिटि बंधन प्रदान करतो.
- `LinuxClock` `Clock` इम्प्लिमेंट करते, `mono_now_ns` मोनोटोनिक नॅनोसेकंड टाइमस्टॅम्प परतवतो.
- `platform::IS_NATIVE` सध्याचे बिल्ड Linux प्लॅटफॉर्मसाठी आहे की नाही हे दर्शवते.

### जनरल सॉकेट व फिक्स्ड फाइल टेबल

`net` फीचर सक्षम असणे आवश्यक.

- `UnboundSock` विशिष्ट `io_uring` रिंगशी बद्ध न केलेले बेसिक सॉकेट डिस्क्रिप्टर एंक्‍लोज करते (`AsRawFd` व `AsFd` इम्प्लिमेंट करते, `domain` / `sock_type` प्रोटोकॉल फॅमिली व टाइप पाहण्यासाठी), व `sock_adopt` द्वारे टार्गेट कोरला हस्तांतरित करता येते.
- `LinuxSock` पर्यायी फिक्स्ड फाइल स्लॉट इंडेक्ससह जोडले जाते (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), ऑनरशाप डिस्ट्रक्शनवेळी स्लॉट आपोआप डीरजिस्टर करून डिस्क्रिप्टर बंद करते.
- `LinuxBufPool` व `LinuxManagedBuf` पेज-आर्नेना मॅनेजमेंट आधारित रिसेप्शन बफर्स प्रदान करतात; कर्नल बफर रिंग रजिस्ट्रेशन सपोर्ट करते (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver`, `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, डीफॉल्ट `sock_drop`) ची अंमलबजावणी करतो आणि फिक्स्ड फाइल सारणीचे निरीक्षण व पोलिंग इंटरफेस (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`) उपलब्ध करून देतो.

### TCP ट्रान्सफर व कर्नल एन्क्रिप्शन

- `tcp` फीचर सक्षम केल्यास, `LinuxDriver` `TcpDriver` इम्प्लिमेंट करते, ज्यात `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO कनेक्शन सपोर्ट), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` व `tcp_shutdown` यांचा समावेश आहे.
- `tcp` व `ktls` एकत्र सक्षम केल्यास, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` कॉन्स्टंट्स व `TlsCryptoInfo` स्ट्रक्चर सिरीज निर्यात होतात, `LinuxSock` कर्नलमध्ये TX/RX कीज इंजेक्ट करण्यासाठी उपलब्ध `AsKtlsFd` इम्प्लिमेंट प्रदान करतो.

### UDP बॅच प्रोसेसिंग व सेगमेंटेशन ऍग्रिगेशन

`udp` फीचर सक्षम असणे आवश्यक.

- `LinuxDriver` `UdpDriver` इम्प्लिमेंट करते, ज्यात सिंक्रोनस कन्फिगुरेशन (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), असिंक्रोनस सिंगल-पॅकेट व बॅच रिसेप्ट/सेंड (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) व नॉन-ब्लॉकिंग फास्ट-पाथ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) यांचा समावेश आहे.
- एक बॅचची मर्यादा 64 डेटाग्राम्स, GSO सिंगल-पॅकेट पेलोड मर्यादा प्रोटोकॉल फॅमिलीनुसार IPv4 साठी 65507 बाइट्स / नेटिव्ह IPv6 साठी 65487 बाइट्स वर कन्व्हर्ज होते (`gso_max_seg` प्रोब फेल असल्यास किंवा डीग्रेड झाल्यास 1 परतवतो); कर्नल `UDP_SEGMENT` सपोर्ट करत नाही किंवा लिमिट-ओवर एरर आल्यास आपोआप सॅप करून किंवा `sendmmsg` पाथवर उडी मारून सेंड होते.

### Unix डोमेन सॉकेट्स

`uds` फीचर सक्षम असणे आवश्यक.

- `LinuxDriver` `UdsDriver` इम्प्लिमेंट करते, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` व `uds_shutdown` प्रदान करतो, पाथ व अब्स्ट्रॅक्ट नेमस्पेस सॉकेट्स सपोर्ट करतो.

### फाइल ऑपरेशन्स व ज़يرو-कॉपि सेंड

- `fs` वैशिष्ट्य सक्षम केल्यावर `LinuxFile` (`raw_fd` व `AsRawFd`) निर्यात केला जातो; `LinuxDriver`, `FsDriver` ची अंमलबजावणी करून `direct_supported` तपासणी, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` व `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` मार्गे जातात), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, डीफॉल्ट `file_drop` तसेच `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` उपलब्ध करून देतो.
- `fs` व `tcp` एकत्र सक्षम केल्यास, `LinuxDriver` `SendFileDriver::send_file_raw` इम्प्लिमेंट करते, कोर-लोकल पेयर्ड पायप्स कॅश करून `splice` द्वारे फाइल रीजन ते स्ट्रीमिंग सॉकेट असिंक्रोनसपणे हलवते.

### नॉन-Linux क्रॉस बिल्ड

नॉन-Linux टार्गेट्समध्ये ड्रायव्हर, नेटवर्किंग व फाइल टाइप्स निर्यात होत नाहीत, फक्त `LinuxError` व `From<LinuxError> for io::Error` ठेवले जातात, त्यामुळे वरच्या वर्कस्पेसमध्ये macOS, Windows इत्यादी वातावरणात क्रॉस-प्लॅटफॉर्म कंपाइलेशन व तपासणी पूर्ण करता येते.
