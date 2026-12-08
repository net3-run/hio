# hio_idle

hio को उच्च-घनत्व ब्यौटी TCP कनेक्सन ब्याच मनिटरिङ तह, जसले विशाल सङ्ख्याको दीर्घ कनेक्सनहरूको ब्यौटी प्रतीक्षालाई "प्रति कनेक्सन एउटा एसिंक टास्क" बाट एउटो पेजेड टेबल र OS ब्याच मल्टिप्लेक्सिङमा संक्षिप्त पार्छ।

सामान्य व्यस्त कनेक्सनको `TcpStream` हट पथमा कुनै पनि फिचर गेटिङ वा थप बाइट प्रयोग हुँदैन; मौन कनेक्सन `IdleTcpSet<D, T>` मा सार्िएपछि मात्र पृष्ठअनुसार native सकेट र वैकल्पिक इनलाइन मेटाडेटा `T` प्याकेज भई भण्डारण हुन्छ, र अनपार्क विना, शून्य टास्क एलोकेशनसहित `try_recv` / `try_send` / `rearm` छोटो फ्रेम फास्ट पथ समर्थन गर्छ।

## मेमोरी वास्तविक-माप तुलना

स्वतन्त्र अलग प्रक्रिया किट [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (जसमा `CountingAlloc` ग्लोबल ह्याप गणना र OS RSS स्याम्पलिङ छ, सम्पूर्ण चलाउने समयमा एउटै दुईतिरै इको XOR सारांश अनुमोदन गरिन्छ):

Linux x86_64 (`sea` Ubuntu, 20,000 ब्यौटी कनेक्सन, 8 मनिटरिङ पोर्ट):

| राणटाइम मोडेल | ब्यौटी ह्याप वृद्धि (KiB) | चरम ह्याप वृद्धि (KiB) | प्रति कनेक्सन ह्याप प्रयोग (B) | ब्यौटी RSS वृद्धि (KiB) | सम्पूर्ण बन्द भएपछि ह्याप रिक्लेम |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf`(प्रति कनेक्सन टास्क + 4 KiB बफर) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable`(प्रति कनेक्सन बफर-विना `readable`) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable`(प्रति कनेक्सन बफर-विना टास्क) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle`(`IdleTcpSet`, प्रति कनेक्सन टास्क-विना)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (यसै मेसिन, 2,000 ब्यौटी कनेक्सन, 8 मनिटरिङ पोर्ट):

| राणटाइम मोडेल | ब्यौटी ह्याप वृद्धि (KiB) | चरम ह्याप वृद्धि (KiB) | प्रति कनेक्सन ह्याप प्रयोग (B) | ब्यौटी RSS वृद्धि (KiB) | सम्पूर्ण बन्द भएपछि ह्याप रिक्लेम |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

20,000 कनेक्सन स्केलमा, `hio-idle` को युजर-स्टेट ब्यौटी ह्याप `tokio-buf` को 1/305 मात्र छ र `tokio-readable` को 1/48 मात्र छ; चरम चोताङ्गो स्थिर ब्यौटीमा फर्किएपछि 98% भन्दा बढी तत्कालीन ह्याप मेमोरी रिजर्भ गरिएको छ।

## मुख्य डिजाइन

- संक्षिप्त स्लट भण्डारण: `ParkedUnix<()>` स्थिर 8 बाइट, `ParkedWin<()>` 40 बाइटभन्दा बढी हुँदैन; `PagedGenSlab<T>` को डिस्क्रिमिनेटर-विना `[MaybeUninit<T>; 64]` र `hole_li` $O(1)$ खाली ठाउँ पुन:प्रयोगमा आधारित, कनेक्सन ब्याच पार्किङ पछि टास्क फ्रेम वा रिसेभ बफर राखिँदैन।
- Linux (`epoll_ctl_mod`): इम्बेडेड `epoll` डिस्क्रिप्टर `EPOLLONESHOT` संग प्रयोग, `clear_read_ready` ले केवल वास्तवमै क्यास-रिडी बिट साफ गरेमा दोस्रो ड्रेन ट्रिगर गर्छ; सामान्य कनेक्सन `io_uring` र `epoll` मुख्य पथमा शून्य परिवर्तन, शून्य निर्णय।
- macOS (`EV_ONESHOT` साथै रियाम): इम्बेडेड `kqueue` ले एकपटक ट्रिगर दर्ता गर्छ, इभेन्ट ट्रिगर भएमा कर्नेलले आफैँ हटाउँछ, `rearm` परिवर्तन ब्याचमा राखेर अन्तरिम `kevent64` पुलमा एकपटक साथै सार्वभौमिक गरिन्छ, `close` मा fd सिधै बन्द गरेर `EV_DELETE` सिस्टम कल बचत हुन्छ।
- Windows (512 बाइट एलाइन `WakePage` + शून्य-बाइट प्रोब-लाइभ): IOCP बफर-विना शून्य-बाइट `WSARecv`(`ZeroRecvArm` / `ZeroRecvOwner`) प्रयोग, नन-पेजेड मेमोरी पूल लक हुँदैन; 64 स्लटले एउटो 512-बाइट एलाइन `WakePage` साझा गर्छ, `RawWaker` ले कडा पोइन्टर स्रोत-पनिक्षण अनुसार तल्ला 9 बिट मास्केर गरेर सिधै पृष्ठ आधार-पते पुग्छ
- इनलाइन छिटो-पथ: `try_recv`, `try_send`, `rearm` ले पार्क गरिएको स्लॉटमा प्रत्यक्ष नॉन-ब्लोकिङ रिसीभ/सेन्ड र इन-प्लेस रीअर्मिङ गर्दछन्; छोटो अनुरोध-प्रतिक्रियाले डेपार्किङ, रीपोल र पुनर्निर्धारणलाई ट्रिगर गर्दैन।
- पेज-स्तरीय फिर्ता: `close` वा `unpark` ले पूरै पेज खाली पारेपछि, `reclaim_idle()` बुलाएर सम्पूर्ण खाली `Slab` पेज र Windows `WakePageHandle` लाई एलोकएटरमा सिन्क्रोनस रूपमा रिजर्न गर्दछ।

## फीचर गेटिङ

- डिफाल्ट बिल्ड: मात्र वर्तमान होस्ट प्लेटफर्म र `PagedGenSlab` समर्थन संकलन गर्दछ।
- `mock`: निर्धार्इकृत मेमोरी ब्याकएन्ड `MockIdleSet` सक्षम गर्दछ, क्रस-प्लेटफर्म कर्नल-रहित टेस्ट र उदाहरणका लागि।

## फाइल लेआउट

- `src/lib.rs`: `IdleKey`, `IdleEvent`, `IdlePollDriver` सन्धि र एकिकृत एन्ट्रिपॉइन्ट `IdleTcpSet<D, T>`।
- `src/unix.rs`: Linux र macOS साझा गर्ने 8-बाइट `ParkedUnix<T>`, अवस्था-बिट र `UnixPoller` मुख्य-लूप।
- `src/linux.rs`: नेस्टेड `epoll` मा आधारित `LinuxIdleSet<T>`।
- `src/macos.rs`: `EV_ONESHOT` र ब्याच साइडबान्ड क्युमा आधारित `MacIdleSet<T>`।
- `src/windows.rs`: 512B एलाइन गरिएको `WakePage`, `ZeroRecvOwner` क्युन्सल-गार्ड र `WinIdleSet<T>`।
- `src/mock.rs`: `mock` फीचर अन्तर्गतको `MockIdleSet<T>`।
- `examples/basic.rs`: पार्किङ, रेडी पर्नु, डेपार्किङ-पढाइ र पेज-रिक्लेमको सम्पूर्ण कार्यशील उदाहरण।

## प्रयोग र इन्टरफेस

तलको सम्पूर्ण कार्यशील उदाहरण `examples/basic.rs` सँग मेल खान्छ:

```rust
//! खाली TCP कनेक्सनलाई `IdleTcpSet` मा पार्क गर्ने न्यूनतम उदाहरण।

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
