[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio नेटवर्क स्टॅकचा सामायिक आधार. तो प्रत्येक ट्रान्समिशन बॅकएंडमध्ये सामायिक असलेल्या घटकांना एकाच स्तरावर ठेवतो: पत्ते लिटरलची on-the-spot व्याख्या, कोर-निष्ठ lazy बफर पूल, सोकेट ऑप्शन बिल्डर, आणि अद्याप कोणत्याही कोरकडे transfer केलेले नसलेले रेषीय सोकेट हँडल.

इंटरफेस single-core event loop च्या आसूदीने रचलेले आहे. `NetCore<D>` मध्ये एक driver आणि एक बफर पूल असते, `Unbound<D>` हे configuration केलेले पण register केलेले नसलेले सोकेट दर्शवते, `ToSockAddr` केवळ नंबर पत्ते parse करते, domain name query करत नाही.

## मुख्य वैशिष्ट्ये

- Zero-allocation पत्ते parse: `ToSockAddr` च्या `to_sock_addr` आणि `first_sock_addr` हे टेक्स्टला on-the-spot `SocketAddr` मध्ये parse करतात, domain name resolve करत नाहीत. `SingleAddrIter` हा निकाल stack वरच्या `Option<SocketAddr>` मध्ये साठवतो, `size_hint`, `count` आणि `ExactSizeIterator::len` हे या एका फील्डमधूनच मिळतात. `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` आणि `&T` यांसाठी implement केले आहे; टेक्स्ट अवैध असल्यास `NetError::InvalidAddr` परतते, source रिकामे असल्यास `NetError::EmptyAddr` परतते.
- Lazy बफर पूल: `NetBufPool<D>` हे दोन `OnceCell` वापरून driver-managed pool आणि local arena pool वेगळे साठवते. `NetBufPool::new` आणि `NetCore::new` केवळ रिकामी slot तयार करतात, बफर allocate करत नाहीत; `driver_pool` पहिल्यांदा call केल्यावर `NetDriver::buf_pool_new` कडे request करते, नक्कल तर cache करत नाही, पुढील call मध्ये पुन्हा प्रयत्न करतो; `local_pool` पहिल्यांदा call केल्यावर `BufPool::with_cfg` वापरून pool तयार करते. `alloc(size)` हा `size` जाऊ शकेल अशा सर्वात लहान `SizeClass` निवडतो, `alloc_class(class)` थेट तितळ्या size class घेतो.
- 1 Hz reclaim hook: local pool तयारीच्यावेळी जर `hio_exec::CoreContext` मध्ये आले असते, तर `hio_exec::try_register_reclaim` द्वारे `ReclaimHook` म्हणून register करते, executor चा प्रत्येक-सेकंद reclaim tick नंतर `on_reclaim` call करून idle arena free करते. `is_reclaim_registered` register निकाल सांगतो; context मध्ये नसल्यास pool register नसलेला राहतो, startup loop आधीच pool तयार करता येते. `trim_idle_rss(now_ns)` pool आधीच अस्तित्वात असल्यास manual पणे तेच reclaim प्रक्रिया सुरू करते, तयार नसलेले pool त्यामुळे तयार होत नाही; `NetBufPool` destroy झाल्यावर hook unregister होते.
- रेषीय unbound हँडल: `Unbound<D>` हे `NetDriver::UnboundSock` wrap करते, `Domain` आणि `SockType` साठवते, by-value cross-thread move होते. `adopt` हँडल consume करते आणि target core वर `NetDriver::sock_adopt` call करते, त्यामुळे त्याच descriptor ला दोनदा register करता येत नाही. `SockOpt` हे `SockCfg` च्या copy-able बिल्डर आहे, `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` आणि `with_v6_only` देते. `NetCore<D>` हे दोन `Rc` वापरून driver आणि pool share करते, `clone` केवळ reference count वाढवतो.
- Low-coupling आणि thread synchronization नसणे: crate मध्ये `thiserror` व्यतिरिक्त केवळ `hio_trait`, `hio_buf` आणि `hio_exec` वर dependency आहे, `hio_sync`, `hio_dns` किंवा protocol crate वर नाही. `NetBufPool` हे `PhantomData<*mut ()>` वापरून `!Send + !Sync` ठेवते, `NetCore<D>` हे त्यातील `Rc<NetBufPool<D>>` द्वारे तेच constraint उत्तर करतो; cross-thread फक्त `Unbound<D>` च्या ownership move करतो. pool मधील state `Rc`, `Cell` आणि `RefCell` ने organize केले आहे, atomic instructions आणि locks नाहीत.

## मॉड्यूल रचना

- `src/lib.rs`: module declarations, crate-level documentation, global lint constraints आणि crate root re-exports.
- `src/error.rs`: `NetError` चे failure branches, `Result<T>` alias आणि `std::io::Error` मध्ये conversion.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` आणि सर्व पत्ते source implement.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` आणि `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` आणि `NetCore<D>`.
- `examples/net_base.rs`: पत्ते parse, lazy बफर पूल आणि unbound सोकेट चा complete demo.

## वापर उदाहरण

खालील complete runnable उदाहरण `examples/net_base.rs` ला corresponding करते:

```rust
//! Parse socket addresses in place, borrow lazily created pool buffers and
//! adopt a linear unbound socket on one core.

use std::{
  error::Error,
  net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use hio_buf::SizeClass;
use hio_exec::CoreContext;
use hio_mock::MockDriver;
use hio_net::{DEFAULT_DRIVER_BUF_CAP, DEFAULT_DRIVER_BUF_LEN, NetCore, SockOpt, ToSockAddr};
use hio_trait::{Domain, DriverCfg, SockType};

/// Parses text and value sources without touching the heap.
fn parse_demo() -> Result<(), Box<dyn Error>> {
  // A text literal is parsed in place: no DNS lookup and no intermediate
  // string. IPv4 and IPv6 literals share the same entry point.
  let v4 = "127.0.0.1:8080".first_sock_addr()?;
  let v6 = "[::1]:443".first_sock_addr()?;
  assert_eq!(v4.to_string(), "127.0.0.1:8080");
  assert_eq!(v6.to_string(), "[::1]:443");

  // An address value plus a port is already in memory, so the tuple source
  // only wraps it into a `SocketAddr`.
  let pair4 = (IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 9000).first_sock_addr()?;
  let pair6 = (IpAddr::V6(Ipv6Addr::LOCALHOST), 9001).first_sock_addr()?;
  assert_eq!(pair4.to_string(), "10.0.0.1:9000");
  assert_eq!(pair6.to_string(), "[::1]:9001");

  println!("v4={v4} v6={v6} pair4={pair4} pair6={pair6}");
  Ok(())
}

/// Creates both pools on first use and adopts one unbound socket.
fn core_demo() -> Result<(), Box<dyn Error>> {
  let cfg = DriverCfg::new();
  let (driver, _wake) = MockDriver::new(&cfg)?;
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  let core = NetCore::new(driver);

  // `NetCore::new` wraps an uninitialised pool: neither backing pool exists
  // yet, so constructing the core allocates no buffer storage.
  assert!(!core.pool().is_driver_init());
  assert!(!core.pool().is_local_init());
  assert!(!core.pool().is_reclaim_registered());

  // The first local borrow creates the arena pool. Because this runs inside an
  // entered core context, the pool also registers its 1 Hz reclaim hook.
  let block = core.pool().alloc_class(SizeClass::K1);
  assert_eq!(block.class(), SizeClass::K1);
  assert_eq!(block.cap(), SizeClass::K1.block_size());
  assert_eq!(block.len(), 0);
  assert!(core.pool().is_local_init());
  assert!(core.pool().is_reclaim_registered());

  // `alloc` picks the smallest class that holds the requested size.
  let sized = core.pool().alloc(3000).expect("3000 fits a size class");
  assert_eq!(sized.class(), SizeClass::K4);
  assert_eq!(sized.cap(), SizeClass::K4.block_size());

  // The driver-owned receive pool is created by the backend on its first
  // borrow and cached afterwards; a failed creation would not be cached.
  let pool = core.pool().driver_pool(core.driver())?;
  assert_eq!(pool.total_cap(), usize::from(DEFAULT_DRIVER_BUF_CAP));
  assert_eq!(pool.buf_len(), DEFAULT_DRIVER_BUF_LEN as usize);
  assert!(core.pool().is_driver_init());

  // Options are a copyable builder over the contract's `SockCfg`.
  let opt = SockOpt::new()
    .with_reuse_addr_port()
    .with_nodelay(true)
    .with_buf_size(64 * 1024, 32 * 1024);
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &opt)?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);

  // `Unbound` is a linear handle: adoption consumes it and registers it on
  // this core, so the same descriptor cannot be adopted twice.
  let sock = unbound.adopt(core.driver())?;
  println!("adopted socket: {sock:?}");
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  parse_demo()?;
  core_demo()?;
  Ok(())
}
```

## डिझाइन पार्श्वभूमी

standard library चे `ToSocketAddrs` टेक्स्टला domain name resolution ला देते, allocate होऊ शकते, block होऊ शकते, आणि numeric parsing आणि name parsing एकाच path मध्ये बांधले आहे. `hio_net` केवळ numeric पत्ते जबाबदार: टेक्स्ट on-the-spot `SocketAddr::parse` ला देतो, domain name strings वरल्या `hio_dns` ला सोडतो. `ToSockAddr` हे trait वापरून टेक्स्ट, `SocketAddr`, address-port tuples आणि arrays सारख्या सगळ्या sources एकत्रित करते, protocol code ला caller ने किण्येक दिले ते वेगळे करायला लागत नाही; `SingleAddrIter` एका result ला iterator form मध्ये परतवू शकते, box किंवा `Vec` allocate करायची गरज नाही.

बफर पूल निवड connection ने प्रत्यक्षात managed receive वापरत का यावर अवलंबून असते. केवळ normal सोकेट वापरणारा program ला driver pool ची गरज नसते, फक्त लहान protocol parsing करणारा program ला मोठ्या arena ची गरज नसते. दोन `OnceCell` निर्मिती timing पहिल्या borrow पर्यंत पुसून ठेवतात, `NetBufPool::new` स्वतः heap allocation करत नाही, `NetCore::new` shared handle साठी एक `Rc` allocate करतो; `driver_pool` ची failure result slot मध्ये लिहिले जात नाही, एक transient error ने pool permanent अप्रयोगिक करू नये. driver pool backend ने fixed block count ने allocate करते, local pool size class नुसार arena map करते, दोनदा वेगळ्या उपयोगांसाठी, त्यामुळे एकमेकांना trigger करत नाहीत.

arena traffic burst दरम्यान extend होते, burst संपल्यावर idle blocks map केलेल्या pages घेऊन राहतात. प्रत्येक core ला executor चा reclaim tick आधीच आहे, pool ला केवळ `ReclaimHook` म्हणून register करायचे आहे, स्वतः timer किंवा background thread ठेवायची गरज नाही; एक-सेकंदाचा granularity idle memory reclaim करण्यास पुरेशी आहे, आणि reclaim स्वतः burden होत नाही. reclaim executor वर आहे pool वर नाही: idle निर्णयाला unified clock source असतो, pool ला स्वतः timer ठेवायची गरज नाही, नसलेले pool स्वतः कुठल्याही running loop मध्ये असल्याचा expect करण्याची गरज नाही.

सोकेट descriptor फक्त एकदा register होऊ शकतो, `Unbound` हे consumption-based `adopt` वापरून ही constraint type system मध्ये लिहितो: हँडल by-value move होते, adopt केल्यावर original value पुढचे नसते. pool state single-core साठी आहे, `NetBufPool` चे `!Send + !Sync` cross-thread sharing ला compile error करते; cross-core फक्त `Unbound` move होते, त्यातले raw हँडल `Send` आहे. यात atomic counts किंवा locks लागत नाहीत, correctness ownership ने guarantee होते synchronization primitives ने नाही.
