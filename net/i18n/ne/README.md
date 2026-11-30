[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio नेटवर्क स्ट्याकको साझा आधार। यसले विभिन्न ट्रान्सफर ब्याकएण्डहरूले साझा गर्ने भागहरू एउटै तहमा राख्छ: ठेगाना लिटरलको ठाउमा पार्सिङ, पर-न्युक्लियर लेजलरी सिर्जना गरिने बफर पूल, सकेट विकल्प बिल्डर, र अहिलेसम्म कुनै पनि न्युक्लियरले ग्रहण गरेको नभएको रैखिक सकेट ह्यान्डल।

इन्टरफेस एउटै न्युक्लियर इभेन्ट लुपको परिक्रमा डिजाइन गरिएको छ। `NetCore<D>` ले एउटा ड्राइभर र एउटा बफर पूल राख्छ, `Unbound<D>` ले कन्फिग्युर्ड भए पनि रेजिस्टर्ड नभएको सकेटलाई जनाउँछ, `ToSockAddr` ले सङ्ख्यात्मक ठेगाना मात्र पार्स गर्छ, डमेन नेम खोज गर्दैन।

## मुख्य विशेषताहरू

- शून्य असाइनमेन्ट ठेगाना पार्सिङ: `ToSockAddr` को `to_sock_addr` र `first_sock_addr` ले टेक्स्टलाई ठाउमा `SocketAddr` मा पार्स गर्छन्, डमेन रिजालुसन गर्दैनन्। `SingleAddrIter` ले नतिजा स्ट्याकमा `Option<SocketAddr>` मा सङ्चय गर्छ, `size_hint`, `count` र `ExactSizeIterator::len` सबै यही एउटा फील्डबाट निकालिन्छन्। कार्यान्वयन गरिएका: `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` र `&T`; गलत टेक्स्टले `NetError::InvalidAddr` फर्काउँछ, खाली स्रोतले `NetError::EmptyAddr` फर्काउँछ।
- लेजलरी बफर पूल: `NetBufPool<D>` ले दुई `OnceCell` प्रयोग गरेर ड्राइभर-हेस्टेड पूल र सेल्युलर आरेना पूललाई छुट्टाछुट्टै सङ्चय गर्छ। `NetBufPool::new` र `NetCore::new` ले खाली स्लटहरू मात्र बनाउँछन्, बफर असाइन गर्दैनन्; `driver_pool` पहिलो पटक कल गर्दा मात्र `NetDriver::buf_pool_new` मा अनुरोध गर्छ, असफलता क्यास हुँदैन, अर्को कलमा पुनः प्रयास गर्छ; `local_pool` पहिलो पटक कल गर्दा मात्र `BufPool::with_cfg` ले पूल बनाउँछ। `alloc(size)` ले `size` समावेश गर्न सक्ने न्युनतम `SizeClass` छान्छ, `alloc_class(class)` ले निर्दिष्ट साइज क्लास सिधै लिन्छ।
- 1 Hz रिकलेम हुक: सेल्युलर पूल सिर्जना गर्दा यदि `hio_exec::CoreContext` मा पहिले नै प्रवेश गरिइसकेको छ भने, `hio_exec::try_register_reclaim` द्वारा `ReclaimHook` को रूपमा रेजिस्टर्स हुन्छ, र एक्जिक्युटरको प्रतिसेकेण्ड रिकलेम टिक पछि `on_reclaim` को सल्लाह गरेर खाली आरेना रिहा गर्छ। `is_reclaim_registered` ले रेजिस्ट्रेसन नतिजा रिपोर्ट गर्छ; कन्टेक्स्टमा प्रवेश नगर्दा पूल अरजेिस्टर्ड रहन्छ, बटम लुप सुरु हुनु अघि नै पूल बनाउन सकिन्छ। `trim_idle_rss(now_ns)` ले पूल अवस्थित भएमा सोही रिकलेम प्रक्रियालाई हातले सञ्चालन गर्छ, सिर्जना नभएको पूल यसरी सिर्जना हुँदैन; `NetBufPool` बिस्र्ज हुँदा हुक रद्द हुन्छ।
- रैखिक अबाउन्डेड ह्यान्डल: `Unbound<D>` ले `NetDriver::UnboundSock` लेपिन्छ, `Domain` र `SockType` राख्छ, भ्यालु अनुसार थ्रेड-क्रोस मोभ हुन्छ। `adopt` ले ह्यान्डल खपत गर्छ र लक्षित न्युक्लियरमा `NetDriver::sock_adopt` को सल्लाह गर्छ, त्यसैले एउटै डिस्क्रिप्टर दुई पटक रेजिस्टर्ड हुन सक्दैन। `SockOpt` ले `SockCfg` को क्लोनेबल बिल्डर हो, `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` र `with_v6_only` प्रदान गर्छ। `NetCore<D>` ले दुई `Rc` प्रयोग गरेर ड्राइभर र पूल साझा गर्छ, `clone` ले मात्र रेफरेन्स काउन्ट बढाउँछ।
- कम कपलिंग र थ्रेड सिन्क्रोनाइजेसन नै नहुने: crate ले `thiserror` को अलावा मात्र `hio_trait`, `hio_buf` र `hio_exec` मा निर्भर गर्छ, `hio_sync`, `hio_dns` वा प्रोटोकल crate मा निर्भर गर्दैन। `NetBufPool` ले `PhantomData<*mut ()>` प्रयोग गरेर `!Send + !Sync` कायम राख्छ, `NetCore<D>` ले यसभित्रको `Rc<NetBufPool<D>>` मार्फत सोही कन्स्ट्रेन्ट विरास लिन्छ; थ्रेड-क्रोस मात्र `Unbound<D>` को स्वामित्व हर्साएर। पूलभित्रको अवस्था `Rc`, `Cell` र `RefCell` द्वारा सङ्गठित छ, कुनै एटमिक इन्स्ट्रक्सन वा लक छैन।

## मोड्युल संरचना

- `src/lib.rs`: मोड्युल घोषणा, crate-स्तरका फुटनोट, समग्र lint कन्स्ट्रेन्ट र crate मूल रि-एक्सपोर्ट।
- `src/error.rs`: `NetError` को असफल शाखा, `Result<T>` एलिय्यास र `std::io::Error` मा रूपान्तरण।
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` र सम्पूर्ण ठेगाना स्रोत कार्यान्वयन।
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` र `DEFAULT_DRIVER_BUF_LEN`।
- `src/sock.rs`: `SockOpt`, `Unbound<D>` र `NetCore<D>`।
- `examples/net_base.rs`: ठेगाना पार्सिङ, लेजलरी बफर पूल र अबाउन्डेड सकेटको सम्पूर्ण प्रदर्शन।

## प्रयोग उदाहरण

तलको सम्पूर्ण चलाउन-योग्य उदाहरण `examples/net_base.rs` सँग मेल खान्छ:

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

## डिजाइन पृष्ठभूमि

स्ट्याण्डर्ड लाइब्रेरीको `ToSocketAddrs` ले टेक्स्टलाई डमेन रिजालुसनमा दिन्छ, जसले असाइन गर्न सक्छ, ब्लक गर्न सक्छ, र सङ्ख्यात्मक पार्सिङ र नाम पार्सिङ एउटै पाथमा बाँध्छ। `hio_net` ले सङ्ख्यात्मक ठेगाना मात्र संभाल्छ: टेक्स्टलाई ठाउमा `SocketAddr::parse` मा दिइन्छ, डमेन स्ट्रिङ माथिल्लो तहको `hio_dns` मा छोडिन्छ। `ToSockAddr` ले trait प्रयोग गरेर टेक्स्ट, `SocketAddr`, ठेगाना-पोर्ट ट्युपल र एरेजस्ता स्रोतहरू एकीकृत गर्छ, प्रोटोकल कोडले कलकर्ताले कुन दियो छ भन्ने छुट्ट्याउन सक्दैन; `SingleAddrIter` ले एउटै नतिजालाई पनि इटेरेटर रूपमा फर्काउन सक्छ, बक्सिङ वा `Vec` असाइन नगरी।

बफर पूलको चयन कनेक्सनले वास्तवमै हेस्टेड रिसेप्शन प्रयोग गर्छ कि गर्दैन भन्नेमा निर्भर छ। मात्र साधारण सकेटमै पठाउने-लिनने प्रोग्रामको ड्राइभर पूल आवश्यक पर्दैन, मात्र थोरै प्रोटोकल पार्सिङ गर्ने प्रोग्रामको ठूलो आरेना पनि आवश्यक पर्दैन। दुई `OnceCell` ले सिर्जना समय पहिलो बार-उपयोगसम्म सार्छ, `NetBufPool::new` ले आफैँ हेप असाइनमेन्ट गर्दैन, `NetCore::new` ले साझा ह्यान्डलको लागि एउटा `Rc` मात्र असाइन गर्छ; `driver_pool` को असफल नतिजा स्लटमा लेखिँदैन, एकपटकको अस्थायी त्रुटिले पूल स्थायी रूपमा अनुपलब्ध नबन्ने गरी। ड्राइभर पूल ब्याकएण्डले स्थिर ब्लक गणनामा असाइन गर्छ, सेल्युलर पूल साइज क्लास अनुसार आरेना मैप गर्छ, दुवैको प्रयोजन फरक भएकाले एकअर्कालाई टिङ्गर गर्दैनन्।

आरेना ट्रयाफिक बर्स्टम बढ्छ, बर्स्ट结束后 खाली ब्लकहरू अझै मैप गरिएका पेजहरू राख्छ। हरेक न्युक्लियरमा एक्जिक्युटरको रिकलेम टिक पहिले नै छ, पूलले मात्र `ReclaimHook` को रूपमा रेजिस्टर्ड हुन पर्छ, आफैँ टाइमर वा ब्याकग्राउण्ड थ्रेड राख्नु पर्दैन; एक सेकेण्डको ग्रानुलरी खाली मेमोरी रिक्लेम गर्न पर्याप्त छ, र रिक्लेम आफैँ बोझ नबनोस्। रिक्लेम एक्जिक्युटरमा राखिएको छ पूलमा होइन: खाली-निर्णयमा एकीकृत क्लोक स्रोत छ, पूलले आफैँ टाइमर राख्नु पर्दैन, न त आफैँ कुनै चल्दै गरेको लुपभित्र छ भन्ने मान्नु पर्दैन।

सकेट डिस्क्रिप्टर एउटापटक मात्र रेजिस्टर्ड हुन सक्छ, `Unbound` ले खपत-आधारित `adopt` प्रयोग गरेर यो कन्स्ट्रेन्टलाई टाइप सिस्टममा लेख्छ: ह्यान्डल भ्यालु अनुसार पठाइन्छ, ग्रहण पछि मूल भ्यालु अर्को अवस्थित रहँदैन। पूल अवस्था एउटा न्युक्लियरको हो, `NetBufPool` को `!Send + !Sync` ले थ्रेड-क्रोस साझा गर्नु कम्पाइल त्रुटि बनाउँछ; न्युक्लियर-क्रोस मात्र `Unbound` हर्साएर, जसको मूल ह्यान्डल `Send` हो। यसरी एटमिक काउन्टर वा लक आवश्यक पर्दैन, सहीपन स्वामित्वद्वारा हुन्छ सिन्क्रोनेसन प्रिमिटीवद्वारा होइन।
