# hio_idle

hio चा उच्च-घनता निष्क्रिय TCP कनेक्शन्ससाठी बॅचेस प्रमाणे ऐकणारा थर, प्रचंड लांब कनेक्शन्सची निष्क्रिय प्रतीक्षा “प्रत्येक कनेक्शनासाठी एक असिंक्रोनस टास्क” वरून एकाच पेज्ड टेबल व OS बॅच मल्टिप्लेक्सिंगमध्ये एकत्रित करतो.

सामान्य व्यस्त कनेक्शन्सचा `TcpStream` हॉट पाथ कोणतेही फीचर गेटिंग किंवा अतिरिक्त बाइट आणत नाही; केवळ शांत कनेक्शन्स `IdleTcpSet<D, T>` मध्ये हलवल्यानंतरच, पानानुसार (पेजनुसार) नेटिव्ह सॉकेट आणि पर्यायी इनलाइन मेटाडेटा `T` पॅक करून साठवले जातात, आणि अनपार्क न करता, शून्य टास्क वाटपासह `try_recv` / `try_send` / `rearm` यांचा लघु-फ्रेम वेगवान मार्ग समर्थित होतो.

## मेमरी वास्तविक-मापन तुलना

स्वतंत्र पृथक प्रक्रिया सूट [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) वापरून (`CountingAlloc` ग्लोबल हीप आकडेवारी आणि OS RSS सॅम्पलिंगसह, सर्व रनटाइम्समध्ये समान द्वि-दिशात्मक इको XOR डायजेस्टची पडताळणी केली जाते):

Linux x86_64 (`sea` Ubuntu, 20,000 निष्क्रिय कनेक्शन्स, 8 ऐकणारे पोर्ट):

| रनटाइम मॉडेल | निष्क्रिय हीप वाढ (KiB) | शिखर हीप वाढ (KiB) | प्रत्येक कनेक्शनसाठी हीप वापर (B) | निष्क्रिय RSS वाढ (KiB) | सर्व बंद केल्यावर हीप पुनर्प्राप्ती |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (प्रत्येक कनेक्शनसाठी टास्क + 4 KiB बफर) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (प्रत्येक कनेक्शनसाठी बफरविरहित `readable`) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (प्रत्येक कनेक्शनसाठी बफरविरहित टास्क) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`, प्रत्येक कनेक्शनसाठी टास्क नाही)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (स्थानिक मशीन, 2,000 निष्क्रिय कनेक्शन्स, 8 ऐकणारे पोर्ट):

| रनटाइम मॉडेल | निष्क्रिय हीप वाढ (KiB) | शिखर हीप वाढ (KiB) | प्रत्येक कनेक्शनसाठी हीप वापर (B) | निष्क्रिय RSS वाढ (KiB) | सर्व बंद केल्यावर हीप पुनर्प्राप्ती |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

20,000 कनेक्शन्सच्या प्रमाणात, `hio-idle` चा युजर-स्पेस निष्क्रिय हीप `tokio-buf` च्या फक्त 1/305 आणि `tokio-readable` च्या 1/48 आहे; शिखराचा उच्चांक स्थिर निष्क्रियतेकडे घसरल्यानंतर 98% पेक्षा जास्त तात्कालिक हीप मेमरी सोडली गेली.

## मुख्य रचना

- संक्षिप्त स्लॉट साठवण: `ParkedUnix<()>` निश्चित 8 बाइट, `ParkedWin<()>` 40 बाइटपेक्षा जास्त नाही; `PagedGenSlab<T>` च्या विभेदक-विरहित `[MaybeUninit<T>; 64]` आणि `hole_li` $O(1)$ पोकळी-पुनर्वापरावर आधारित, कनेक्शन्स बॅचने पार्क केल्यानंतर टास्क फ्रेम किंवा रिसीव्ह बफर ठेवले जात नाहीत.
- Linux (`epoll_ctl_mod`): अंतर्भूत `epoll` डिस्क्रिप्टर `EPOLLONESHOT` सह वापरून, `clear_read_ready` फक्त कॅशे केलेला रेडीनेस बिट खरोखर साफ केला गेल्यावरच दुसऱ्यांदा ड्रेन करण्यास ट्रिगर करतो; सामान्य कनेक्शन्सचा `io_uring` आणि `epoll` मुख्य मार्ग शून्य बदल आणि शून्य तपासणीसह राहतो.
- macOS (`EV_ONESHOT` पिगीबॅक पुनःस्थापना): अंतर्भूत `kqueue` एक-वेळ ट्रिगर म्हणून नोंदवले जाते; इव्हेंट ट्रिगर झाल्यावर कर्नेलमध्ये आपोआप काढले जाते; `rearm` बदल बॅचमध्ये रांगेत ठेवले जातात आणि पुढील `kevent64` पुलमध्ये एकाच वेळी पिगीबॅक स्वरूपात सबमिट केले जातात; `close` करताना fd थेट बंद करून `EV_DELETE` सिस्टम कॉल टाळला जातो.
- Windows (512-बाइट संरेखित `WakePage` + शून्य-बाइट जीवंतता-तपासणी): IOCP बफरविरहित शून्य-बाइट `WSARecv` (`ZeroRecvArm` / `ZeroRecvOwner`) वापरून, नॉन-पेज्ड मेमरी पूल लॉक करत नाही; प्रत्येक 64 स्लॉट्स एक 512-बाइट संरेखित `WakePage` सामायिक करतात, `RawWaker` कठोर पॉइंटर-ट्रेसिंगनुसार कमी 9 बिट्स मास्क करून थेट पेज बेसपर्यंत पोहोचतो आणि जनरेशनची पडताळणी करतो, `Waker` डँगलिंग आणि ABA टाळतो.
- इनलाइन वेगवान मार्ग: `try_recv`, `try_send`, `rearm` थेट पार्क केलेल्या स्लॉटवर नॉन-ब्लॉकिंग रिसीव्ह/सेंड आणि जागेवरच पुनःस्थापना करतात; लघु विनंत्यांचा प्रतिसाद अनपार्क, पुनः-सॅम्पलिंग आणि पुनः-नोंदणी ट्रिगर करत नाही.
- पेज-स्तरीय परतावा: `close` किंवा `unpark` ने संपूर्ण पेज रिकामे केल्यानंतर, `reclaim_idle()` कॉल करून पूर्णपणे रिकामी `Slab` पेजेस आणि Windows `WakePageHandle` सिंक्रोनसपणे अलोकेटरला सोडले जातात.

## फीचर गेटिंग

- डीफॉल्ट बिल्ड: फक्त सध्याचा होस्ट प्लॅटफॉर्म आणि `PagedGenSlab` आधार संकलित केला जातो.
- `mock`: निर्धारक इन-मेमरी बॅकएंड `MockIdleSet` सक्षम करते, क्रॉस-प्लॅटफॉर्म कर्नेल-विरहित चाचण्या आणि उदाहरणांसाठी.

## फाइल लेआउट

- `src/lib.rs`: `IdleKey`, `IdleEvent`, `IdlePollDriver` करार आणि एकीकृत प्रवेशबिंदू `IdleTcpSet<D, T>`.
- `src/unix.rs`: Linux आणि macOS साठी सामायिक 8-बाइट `ParkedUnix<T>`, स्थिती बिट्स आणि `UnixPoller` मुख्य लूप.
- `src/linux.rs`: नेस्टेड `epoll` वर आधारित `LinuxIdleSet<T>`.
- `src/macos.rs`: `EV_ONESHOT` आणि बॅच पिगीबॅक रांगेवर आधारित `MacIdleSet<T>`.
- `src/windows.rs`: 512B संरेखित `WakePage`, `ZeroRecvOwner` रद्दीकरण गार्ड आणि `WinIdleSet<T>`.
- `src/mock.rs`: `mock` फीचरअंतर्गत `MockIdleSet<T>`.
- `examples/basic.rs`: पार्किंग, रेडीनेसची प्रतीक्षा, अनपार्क करून वाचन आणि पेज पुनर्प्राप्तीचे संपूर्ण चालणारे उदाहरण.

## वापर आणि इंटरफेस

खालील संपूर्ण चालणारे उदाहरण `examples/basic.rs` शी संबंधित आहे:

```rust
//! निष्क्रिय TCP कनेक्शन्स `IdleTcpSet` मध्ये पार्क करण्याचे किमान उदाहरण.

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
