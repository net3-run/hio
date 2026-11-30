[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio नेटवर्क स्टैक की सार्वजनिक नींव। यह विभिन्न ट्रांसमिशन बैकएंड के साझा हिस्सों को एक ही परत में रखता है: पता-लैटरल की ऑन-सिज़ पार्सिंग, पर-कॉर लैज़ी-निर्मित बफ़र पूल, सॉकेट ऑप्शन बिल्डर, और रैखिक सॉकेट हैंडल जो अभी तक किसी कॉर द्वारा स्वीकार न किए गए हों।

इंटरफ़ेस एकल-कॉर इवेंट लूप के चारों ओर डिज़ाइन किया गया है। `NetCore<D>` एक ड्राइवर और एक बफ़र पूल धारण करता है, `Unbound<D>` कन्फ़िगर किए पर अनामांकृत सॉकेट का प्रतिनिधित्व करता है, `ToSockAddr` केवल संख्यात्मक पते पार्स करता है, डोमेन-नेम क्वेरी नहीं करता।

## मुख्य विशेषताएँ

- शून्य-अलॉकेशन पता-पार्सिंग: `ToSockAddr` की `to_sock_addr` और `first_sock_addr` टेक्स्ट को ऑन-सिज़ `SocketAddr` में पार्स करती है, डोमेन-नेम रेज़ॉल्यूशन नहीं करती। `SingleAddrIter` परिणाम को स्टैक पर `Option<SocketAddr>` में संग्रहीत करता है, `size_hint`, `count` और `ExactSizeIterator::len` सभी इसी एक फ़ील्ड से प्राप्त होते हैं। `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` और `&T` का कार्यान्वयन किया गया है; अमान्य टेक्स्ट पर `NetError::InvalidAddr` लौटता है, खाली स्रोत पर `NetError::EmptyAddr` लौटता है।
- लैज़ी बफ़र पूल: `NetBufPool<D>` दो `OnceCell` के माध्यम से ड्राइवर-मैनेज्ड पूल और लोकल एरीना पूल को अलग-अलग स्टोर करता है। `NetBufPool::new` और `NetCore::new` केवल खाली स्लॉट बनाते हैं, बफ़र नहीं अलॉक करते; `driver_pool` पहली कॉल पर ही `NetDriver::buf_pool_new` से अनुरोध करता है, असफलता कैश नहीं होती, अगली कॉल दोबारा प्रयास करती है; `local_pool` पहली कॉल पर `BufPool::with_cfg` से पूल बनाता है। `alloc(size)` वह सबसे छोटा `SizeClass` चुनता है जो `size` को समाहित कर सके, `alloc_class(class)` सीधे निर्दिष्ट साइज़-क्लास प्राप्त करता है।
- 1 Hz रीक्लेम हुक: लोकल पूल निर्माण के समय यदि पहले से `hio_exec::CoreContext` में प्रवेश हो चुका हो, तो `hio_exec::try_register_reclaim` के माध्यम से `ReclaimHook` के रूप में पंजीकृत किया जाता है, एग्ज़ीकुटर का प्रति-सेकंड रीक्लेम टिक उसके बाद `on_reclaim` कॉल करके आइडल एरीना रिलीज़ करता है। `is_reclaim_registered` पंजीकरण परिणाम रिपोर्ट करता है; संदर्भ के बाहर पूल अनामांकृत रहता है, स्टार्टअप लूप से पहले पूल बनाना संभव है। `trim_idle_rss(now_ns)` पूल पहले से मौजूद होने पर मैन्युअल रूप से समान रीक्लेम प्रक्रिया ट्रिगर करता है, अभी तक निर्मित नहीं हुए पूल इससे नहीं बनते; `NetBufPool` के डिस्ट्रक्ट के समय हुक रद्द किया जाता है।
- रैखिक अनामांकृत हैंडल: `Unbound<D>` `NetDriver::UnboundSock` को रैपर करता है, `Domain` और `SockType` स्टोर करता है, मान-आधारित क्रॉस-थ्रेड स्थानांतरण करता है। `adopt` हैंडल को खपत करता है और लक्ष्य कॉर पर `NetDriver::sock_adopt` कॉल करता है, इसी विवरणक का दो बार रजिस्ट्रेशन संभव नहीं होता। `SockOpt` `SockCfg` का कॉपिएबल बिल्डर है, जो `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` और `with_v6_only` प्रदान करता है। `NetCore<D>` दो `Rc` द्वारा ड्राइवर और पूल साझा करता है, `clone` केवल रेफ़रेंस-काउंट बढ़ाता है।
- कम कपलिंग और बिना थ्रेड-सिंक: क्रेट `thiserror` के अलावा केवल `hio_trait`, `hio_buf` और `hio_exec` पर निर्भर करता है, `hio_sync`, `hio_dns` या प्रोटोकॉल क्रेट पर नहीं। `NetBufPool` `PhantomData<*mut ()>` का उपयोग करके `!Send + !Sync` बनाए रखता है, `NetCore<D>` उसके भीतर के `Rc<NetBufPool<D>>` के माध्यम से समान संवर्धन उत्तराधिकृत करता है; क्रॉस-थ्रेड में केवल `Unbound<D>` की स्वामित्व स्थानांतरण होती है। पूल का आंतरिक स्टेट `Rc`, `Cell` और `RefCell` द्वारा संगठित है, कोई एटमिक इंस्ट्रक्शन या लॉक नहीं।

## मॉड्यूल संरचना

- `src/lib.rs`: मॉड्यूल घोषणा, क्रेट-लेवल दस्तावेज़ीकरण, ग्लोबल लिंट संवर्धन और क्रेट-रूट रि-एक्सपोर्ट।
- `src/error.rs`: `NetError` के विफलता भेद, `Result<T>` एलियास और `std::io::Error` में रूपांतरण।
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` और सभी पता-स्रोत कार्यान्वयन।
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` और `DEFAULT_DRIVER_BUF_LEN`।
- `src/sock.rs`: `SockOpt`, `Unbound<D>` और `NetCore<D>`।
- `examples/net_base.rs`: पता-पार्सिंग, लैज़ी बफ़र पूल और अनामांकृत सॉकेट का पूर्ण प्रदर्शन।

## उपयोग उदाहरण

निम्नलिखित पूर्ण चालू उदाहरण `examples/net_base.rs` के अनुरूप है:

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

## डिज़ाइन पृष्ठभूमि

स्टैंडर्ड लाइब्ररी का `ToSocketAddrs` टेक्स्ट को डोमेन-नेम रेज़ॉल्यूशन के हाथ में सौंपता है, जो अलॉकेशन कर सकता है, ब्लॉक कर सकता है, और संख्यात्मक पार्सिंग को नाम-रेज़ॉल्यूशन के साथ एक ही पथ में बंधा देता है। `hio_net` केवल संख्यात्मक पते संभालता है: टेक्स्ट को ऑन-सिज़ `SocketAddr::parse` के हाथ में दिया जाता है, डोमेन-नेम स्ट्रिंग को ऊपरी स्तर के `hio_dns` को छोड़ा जाता है। `ToSockAddr` ट्रेट के माध्यम से टेक्स्ट, `SocketAddr`, पता-और-पोर्ट ट्यूपल और एरे जैसे स्रोतों को एकसंगता देता है, प्रोटोकॉल कोड को यह भेद करनी नहीं पड़ती कि पुनरावृत्ति कौन सा स्रोत मिला; `SingleAddrIter` एकल परिणाम को भी इटेरेटर रूप में लौटाने देता है, बॉक्सिंग या `Vec` अलॉकेशन के बिना।

बफ़र पूल का चयन इस बात पर निर्भर करता है कि कनेक्शन वास्तव में मैनेज्ड रिसीविंग का उपयोग करता है या नहीं। केवल साधारण सॉकेट संदेश भेजने वाला प्रोग्राम ड्राइवर पूल की आवश्यकता नहीं रखता, और केवल थोड़ा प्रोटोकॉल पार्सिंग करने वाला प्रोग्राम भी बड़े एरीना की आवश्यकता नहीं रखता। दो `OnceCell` निर्माण समय को पहले उपभोग तक टाल देते हैं, `NetBufPool::new` स्वयं हीस्टिक अलॉकेशन नहीं करता, `NetCore::new` केवल साझा हैंडल के लिए एक `Rc` अलॉक करता है; `driver_pool` की विफलता परिणाम स्लॉट में नहीं लिखी जाती, ताकि एक क्षणिक त्रुटि पूल को स्थायी रूप से अनुपलब्ध न बना दे। ड्राइवर पूल बैकएंड द्वारा स्थिर ब्लॉक-संख्या के अनुसार अलॉक होता है, लोकल पूल साइज़-क्लास के अनुसार एरीना मैप करता है, दोनों के उद्देश्य भिन्न हैं, इसलिए एक-दूसरे को ट्रिगर नहीं करते।

एरीना ट्रैफ़िक सपाट पर विस्तृत होता है, सपाट समाप्त होने के बाद आइडल ब्लॉक अभी भी मैप्ड पेज पर मौजूद रहते हैं। हर कॉर के पास एग्ज़ीकुटर का रीक्लेम टिक पहले से मौजूद है, पूल को केवल `ReclaimHook` के रूप में पंजीकृत होने की आवश्यकता है, स्वयं टाइमर या बैकग्राउंड थ्रेड की नहीं; एक सेकंड का ग्रान्युलैरिटी आइडल मेमोरी रीक्लेम के लिए पर्याप्त है, और रीक्लेम स्वयं बोझ नहीं बनता। रीक्लेम पूल पर नहीं बल्कि एग्ज़ीकुटर पर लटका है: आइडल निर्णय का एक समान घड़ी-स्रोत होता है, पूल स्वयं टाइमर धारण नहीं करता, और यह भी मानता नहीं है कि यह किसी चलती लूप के अंदर है।

सॉकेट विवरणक केवल एक बार रजिस्टर किया जा सकता है, `Unbound` उपभोग-आधारित `adopt` के माध्यम से यह संवर्धन टाइप सिस्टम में उतार देता है: हैंडल मान-आधारित स्थानांतरित होता है, ग्रहण के बाद मूल मान का अस्तित्व समाप्त हो जाता है। पूल स्टेट एकल-कॉर का होना चाहिए, `NetBufPool` का `!Send + !Sync` क्रॉस-थ्रेड साझा करना संवादात्मक त्रुटि बना देता है; क्रॉस-कॉर में केवल `Unbound` का स्वामित्व स्थानांतरित होता है, जो धारण किया गया मूल हैंडल `Send` है। इस प्रकार एटमिक काउंट या लॉक की आवश्यकता नहीं होती, शुद्धता स्वामित्व द्वारा संवर्धन-प्राधान्य के बजाय गारंटी होती है।
