# hio_idle

hio का हाई-डेंसिटी इडल TCP कनेक्शन बैच-मॉनिटरिंग लेयर, जो भारी लॉन्ग-कनेक्शन इडल प्रतीक्षा को "प्रति-कनेक्शन एक एसिंक टास्क" से एकल पेजड टेबल व OS बैच मल्टीप्लेक्सिंग में संकुचित करता है।

सामान्य व्यस्त कनेक्शन के `TcpStream` हॉट-पाथ में कोई भी फीचर-गेटिंग या अतिरिक्त बाइट नहीं लगी; केवल तभी जब मौन कनेक्शन को `IdleTcpSet<D, T>` में खिसकाया जाए, तब पेज-दर-पेज पैकेजिंग में नेटिव सॉकेट व वैकल्पिक इनलाइन मेटाडेटा `T` संग्रहीत होता है, और अन-पार्किंग-मुक्त, शून्य-टास्क-असाइनमेंट वाले `try_recv` / `try_send` / `rearm` शॉर्ट-फ्रेम फास्ट-पाथ सपोर्ट होते हैं।

## मेमोरी एक्टुअल-टेस्ट तुलना

स्वतंत्र एलिसलेटेड प्रोसेस सूट [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) का उपयोग किया गया (जिसमें `CountingAlloc` ग्लोबल हिप सांख्यिकी व OS RSS सैंपलिंग शामिल हैं, सभी रनटाइम में समान द्वि-दिशीय इको XOR सारांश सत्यापित):

Linux x86_64 (`sea` Ubuntu, 20,000 इडल कनेक्शन, 8 लिस्टन पोर्ट):

| रनटाइम मॉडल | इडल हिप इंक्रीमेंट (KiB) | पीक हिप इंक्रीमेंट (KiB) | प्रति-कनेक्शन हिप उपयोग (B) | इडल RSS इंक्रीमेंट (KiB) | सारे बंद होने पर हिप रिक्लेमेशन |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (प्रति-कनेक्शन टास्क + 4 KiB बफर) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (प्रति-कनेक्शन बिना-बफर `readable`) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (प्रति-कनेक्शन बिना-बफर टास्क) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`, बिना प्रति-कनेक्शन टास्क)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (यन्त्र, 2,000 इडल कनेक्शन, 8 लिस्टन पोर्ट):

| रनटाइम मॉडल | इडल हिप इंक्रीमेंट (KiB) | पीक हिप इंक्रीमेंट (KiB) | प्रति-कनेक्शन हिप उपयोग (B) | इडल RSS इंक्रीमेंट (KiB) | सारे बंद होने पर हिप रिक्लेमेशन |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

20,000 कनेक्शन स्केल पर, `hio-idle` का यूज़र-स्टेट इडल हिप केवल `tokio-buf` का 1/305, `tokio-readable` का 1/48 है; पीक हॉस्ट का स्टेटिक इडल में वापसी पर 98% से ज़्यादा ट्रांसिएंट हिप मेमोरी रिहा कर दी गई।

## कोर डिज़ाइन

- कॉम्पैक्ट स्लॉट स्टोरेज: `ParkedUnix<()>` फिक्स्ड 8 बाइट, `ParkedWin<()>` 40 बाइट से कम; `PagedGenSlab<T>` के डिस्क्रिमिनेटर-मुक्त `[MaybeUninit<T>; 64]` व `hole_li` $O(1)$ होल-रीयूज़ पर निर्भर, कनेक्शन बैच पार्क होने के बाद टास्क फ्रेम या रिसीव बफर नहीं रखे जाते।
- Linux (`epoll_ctl_mod`): इन-बिल्ट `epoll` डिस्क्रिप्टर का उपयोग करके `EPOLLONESHOT` के साथ, `clear_read_ready` केवल तब सेकंड-पेस ड्रेन ट्रिगर करता है जब वास्तव में कैश्ड रेडी-बिट साफ़ की गई हो; सामान्य कनेक्शन `io_uring` व `epoll` मेन-पाथ में शून्य परिवर्तन, शून्य चेक।
- macOS (`EV_ONESHOT` पिकअप-रीआर्म): इन-बिल्ट `kqueue` रजिस्ट्रेशन एक-ट्रिगर के रूप में, इवेंट ट्रिगर होते ही कर्नेल स्वतः निकाल देता है; `rearm` चेंज बैच में जोड़ा जाता है और अगली `kevent64` पुल में एक-बार पिकअप सबमिट होता है; `close` पर सीधे fd बंद करके `EV_DELETE` सिस्टम कॉल से बचा जाता है।
- Windows (512 बाइट एलाइन `WakePage` + शून्य-बाइट प्रोब): IOCP बिना-बफर शून्य-बाइट `WSARecv` का उपयोग (`ZeroRecvArm` / `ZeroRecvOwner`), नॉन-पेज्ड मेमोरी पूल लॉक नहीं; हर 64 स्लॉट एक 512 बाइट एलाइन `WakePage` साझा करते हैं, `RawWaker` कड़ी पॉइंटर-ट्रेसिंग से निचले 9 बिट मास्क करके पेज बेस-एड्रेस पर सीधे पहुँचता है व जनरेशन सत्यापन करता है, जिससे `Waker` डंगिंग व ABA रोके जाते हैं।
- इनलाइन फास्ट-पाथ: `try_recv`, `try_send`, `rearm` सीधे पार्क्ड स्लॉट पर नॉन-ब्लॉकिंग रिसीव/सैंड व इन-प्लेस रीआर्म करते हैं; शॉर्ट-रिक्वेस्ट रिप्लाई अनपार्क, रीसैंपलिंग व रीरजिस्ट्रेशन ट्रिगर नहीं करता।
- पेज-लेवल रिटर्न: `close` या `unpark` पूरा पेज खाली करने के बाद, `reclaim_idle()` कॉल करके सारे खाली `Slab` पेज व Windows `WakePageHandle` को एलोकेशन में सैम-टाइम रिहा किया जाता है।

## फीचर-गेटिंग

- डिफ़ॉल्ट बिल्ड: केवल वर्तमान होस्ट प्लेटफॉर्म व `PagedGenSlab` सपोर्ट कंपाइल होता है।
- `mock`: डिटर्मिनिस्टिक मेमोरी बैकएंड `MockIdleSet` सक्रिय, क्रॉस-प्लेटफॉर्म बिना-कर्नेल टेस्ट व उदाहरणों के लिए।

## फाइल लेआउट

- `src/lib.rs`: `IdleKey`, `IdleEvent`, `IdlePollDriver` कॉन्ट्रैक्ट व यूनिफाइड एंट्री `IdleTcpSet<D, T>`।
- `src/unix.rs`: Linux व macOS साझा 8-बाइट `ParkedUnix<T>`, स्टेट-बिट व `UnixPoller` मेन-लूप।
- `src/linux.rs`: नेस्टेड `epoll` पर आधारित `LinuxIdleSet<T>`।
- `src/macos.rs`: `EV_ONESHOT` व बैच-पिकअप क्यू पर आधारित `MacIdleSet<T>`।
- `src/windows.rs`: 512B एलाइन `WakePage`, `ZeroRecvOwner` कैंसल-गार्ड व `WinIdleSet<T>`।
- `src/mock.rs`: `mock` फीचर के अंतर्गत `MockIdleSet<T>`।
- `examples/basic.rs`: पार्किंग, रेडी प्रतीक्षा, अनपार्क रीडिंग व पेज रिक्लेमेशन का पूरा चालू-रुन उदाहरण।

## उपयोग व इंटरफ़ेस

निम्नलिखित पूरा चालू-रुन उदाहरण `examples/basic.rs` से मेल खाता है:

```rust
//! इडल TCP कनेक्शन को `IdleTcpSet` में पार्क करने का न्यूनतम उदाहरण।

use std::{net::SocketAddr, rc::Rc};

use hio_exec::{Executor, spawn_local, yield_now};
use hio_idle::{IdleEvent, IdleKey, idle_set};
use hio_mock::MockDriver;
use hio_net::{NetCore, Unbound};
use hio_tcp::TcpStream;
use hio_trait::{
  AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, NetDriver, SockCfg, SockType, TcpDriver,
};

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let core = NetCore::new(driver);

  exec.block_on(async move {
    let listener = {
      let unbound = core
        .driver()
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open listener");
      let sock = core.driver().sock_adopt(unbound).expect("adopt listener");
      let addr: SocketAddr = "127.0.0.1:0".parse().expect("loopback");
      core.driver().tcp_bind(&sock, addr).expect("bind");
      core.driver().tcp_listen(&sock, 16).expect("listen");
      sock
    };
    let addr = core.driver().tcp_local_addr(&listener).expect("local addr");

    let mut client = TcpStream::connect(core.clone(), addr)
      .await
      .expect("connect");
    let (raw, _) = core
      .driver()
      .tcp_accept_unbound(&listener)
      .await
      .expect("accept");
    let server = TcpStream::from_unbound(core.clone(), Unbound::from_raw(raw)).expect("adopt");

    let mut set = idle_set(core).expect("idle set");
    let key = set.park(server).map_err(|(_, err)| err).expect("park");

    let waiter = spawn_local(async move {
      let mut out = [IdleEvent {
        key: IdleKey::from_u64(0),
        hup: false,
      }; 4];
      let cnt = set.wait_ready(&mut out).await.expect("wait_ready");
      assert_eq!(cnt, 1);
      assert_eq!(out[0].key, key);
      let mut sock = set.unpark(out[0].key).expect("unpark");
      let (res, buf) = sock.read(vec![0u8; 4]).await;
      let n = res.expect("read");
      assert_eq!(&buf[..n], b"hi");
      set.reclaim_idle();
    });

    yield_now().await;
    let (res, _) = client.write(b"hi".to_vec()).await;
    res.expect("write");
    waiter.await.expect("join");
  });
}
```
