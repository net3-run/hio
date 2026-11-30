[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio تارماق ستېكىنىڭ ئورتاق ئاساسى. ئۇ ھەر قايسى يوللىتىش كەينىلىرىنىڭ ئورتاق ئىشلىتىدىغان قىسىملارنى بىر قەۋەتكە جەملىگەن: ئادرېس ھەرپ-سىزىقىنى يېرىلىك ئېنىقلاش، ھەر ھاسىلغا كېچىككەن ھاسىل قىلىنغان بۇفر پولى، سوكېت تاللاش قۇرغۇچىسى، ۋە ھېچ قانداق ھاسىل تەرىپىدىن ئالىۋېلىنمىغان سىزىقلىق سوكېت ۋاكالىتى.

ئارائۈزى بىر ھاسىل ھادىسە ھالقىسى ئەتراپىدا لايىھەلەنگەن. `NetCore<D>` بىر يېتەكچى ۋە بىر بۇفر پولىنى ساقلايدۇ، `Unbound<D>` تەرتىپلىك بولغان ئەمما تىزىملانمىغان سوكېتنى كۆرسىتىدۇ، `ToSockAddr` پەقەت سان ئادرېسلىرىنىلا ئېنىقلايدۇ، دۆمەن ئىزدىشىشىنى ئەمەس.

## ئاساسىي ئالاھىدىلىكلەر

- نۆل بۆلۈش ئادرېس ئېنىقلاش: `ToSockAddr` نىڭ `to_sock_addr` ۋە `first_sock_addr` ھەرپ-سىزىقنى يېرىلىك `SocketAddr` شەكلىگە ئېنىقلايدۇ، دۆمەن ئېنىقلاشنى ئەمەس. `SingleAddrIter` نەتىجىنى يۈپىكتىكى `Option<SocketAddr>` دا ساقلايدۇ، `size_hint`، `count` ۋە `ExactSizeIterator::len` ھەممىسى بۇ بىر ئۆلچەمدىن كەلتۈرۈلىدۇ. `str`، `String`، `SocketAddr`، `SocketAddrV4`، `SocketAddrV6`، `(IpAddr, u16)`، `(Ipv4Addr, u16)`، `(Ipv6Addr, u16)`، `([u8; 4], u16)`، `([u8; 16], u16)`، `(&str, u16)`، `(String, u16)`، `[SocketAddr; N]` ۋە `&T` ئۈنۈملەندۈرۈلگەن؛ ھەرپ-سىزىق ئىنچىگە بولسا `NetError::InvalidAddr` قايتۇرۇلىدۇ، مەنبە بوش بولسا `NetError::EmptyAddr` قايتۇرۇلىدۇ.
- كېچىككەن بۇفر پولى: `NetBufPool<D>` ئىككى `OnceCell` دا يېتەكچى باشقۇرىدىغان پول ۋە يەرلىك ھارېنا پولىنى ئايرىم-ئايرىم ساقلايدۇ. `NetBufPool::new` ۋە `NetCore::new` پەقەت بوش ئورۇنلارنى قۇرىدۇ، بۇفر بۆلۈپ بەرمەيدۇ؛ `driver_pool` بىرىنچى قېتىم ئاتالغاندا `NetDriver::buf_pool_new` تەرىپىدىن ئىزدىنىدۇ، مەغلۇپ بولسا ساقلىمايدۇ، كېيىنكى قېتىم قايتا سىنايدۇ؛ `local_pool` بىرىنچى قېتىم ئاتالغاندا `BufPool::with_cfg` بىلەن پول قۇرىدۇ. `alloc(size)` `size` سىغدۇرالايدىغان ئەڭ كىچىك `SizeClass` نى تاللايدۇ، `alloc_class(class)` بىۋاسىتە بەلگىلەنگەن چوڭلۇق توپلىمىنى ئالىدۇ.
- 1 Hz قايتۇرۇش قۇيرۇقى: يەرلىك پول قۇرۇلغاندا ئەگەر `hio_exec::CoreContext` كىرگەن بولسا، `hio_exec::try_register_reclaim` ئارقىلىق `ReclaimHook` قىلىپ تىزىملىتىدۇ، ئىجراچىنىڭ ھەر سېكۇنتلىق قايتۇرۇش ئاتلىشى ئانان `on_reclaim` نى چاقىرىپ بوشار ھارېنانى قايتۇرىدۇ. `is_reclaim_registered` تىزىملاشتۇرۇش نەتىجىسىنى خەۋەرلىىدۇ؛ كۆزىتىش مۇھىتىغا كىرمىگەن بولسا پول تىزىملانمىغان ھالدا قالىدۇ، قوزغىتىش ھالقىسىدىن بۇرۇن پول قۇرغىلى بولىدۇ. `trim_idle_rss(now_ns)` پول مەۋجۇت بولغاندا شۇ قايتۇرۇش ئۇسسۇلىنى قولدا ئاكتىپلايدۇ، قۇرۇلمىغان پول شۇنىڭدىن قۇرۇلمايدۇ؛ `NetBufPool` يوقىتىلغاندا قۇيرۇق بىكار قىلىنىدۇ.
- سىزىقلىق باغلانمىغان ۋاكالىتى: `Unbound<D>` `NetDriver::UnboundSock` نى راپلايدۇ، `Domain` ۋە `SockType` نى ساقلايدۇ، قىممەت بويىچە سىزىق ئارلىق يۆتكىلىدۇ. `adopt` ۋاكالىتى سەرپ قىلىپ نىشان ھاسىلدا `NetDriver::sock_adopt` نى چاقىرىدۇ، ئوخشاش تەۋسيفچى بىر قېتىم بىرلا قېتىم تىزىملانالمايدۇ. `SockOpt` `SockCfg` نىڭ كۆچۈرۈشچان قۇرغۇچىسى بولۇپ، `with_reuse_addr`، `with_reuse_port`، `with_reuse_addr_port`، `with_nodelay`، `with_snd_buf`، `with_rcv_buf`، `with_buf_size` ۋە `with_v6_only` نى تەمىنلەيدۇ. `NetCore<D>` ئىككى `Rc` بىلەن يېتەكچى ۋە پولنى ئورتاقلىشىدۇ، `clone` پەقەت ئىشارە سانىنى ئاشۇرىدۇ.
- تۆۋەن باغلىنىش ۋە سىزىق ماسلىشىشى يوق: crate `thiserror` تىن باشقا پەقەت `hio_trait`، `hio_buf` ۋە `hio_exec` قا باغلانىدۇ، `hio_sync`، `hio_dns` ياكى پروتوكول crate لىرىغا باغلانمايدۇ. `NetBufPool` `PhantomData<*mut ()>` بىلەن `!Send + !Sync` ساقلايدۇ، `NetCore<D>` ئۇنىڭدىكى `Rc<NetBufPool<D>>` ئارقىلىق شۇ چەكلىمىنى مىراسلىنىدۇ؛ سىزىق ئارلىق پەقەت `Unbound<D>` نىڭ مەخسۇر مەنبەسىنى يۆتكەيدۇ. پول ئىچى ھالىتى `Rc`، `Cell` ۋە `RefCell` بىلەن تەشكىللىنىدۇ، ئاتوم بۇيرۇقلار ۋە قۇلۇپ يوق.

## مودۇل قۇرۇلمىسى

- `src/lib.rs`: مودۇل ئېلانلىرى، crate دەرىجىدەكى ھۆججەت، پۈتۈنكېرى لىنت چەكلىمىلىرى ۋە crate يۇقىرى چۈشۈرۈشلەر.
- `src/error.rs`: `NetError` نىڭ مەغلۇپ بۆلەكلىرى، `Result<T>` ئالت يېزىق ۋە `std::io::Error` غا ئايلاندۇرۇش.
- `src/addr.rs`: `ToSockAddr`، `SingleAddrIter` ۋە بارلىق ئادرېس مەنبە ئۈنۈملەندۈرۈشلىرى.
- `src/pool.rs`: `NetBufPool`، `NetBufPoolCfg`، `DEFAULT_DRIVER_BUF_CAP` ۋە `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`، `Unbound<D>` ۋە `NetCore<D>`.
- `examples/net_base.rs`: ئادرېس ئېنىقلاش، كېچىككەن بۇفر پولى ۋە باغلانمىغان سوكېتنىڭ تولۇق كۆرسىتىشى.

## ئىشلىتىش مىسالى

تۆۋەندىكى تولۇق ئىجرا قىلىنالايدىغان مىسال `examples/net_base.rs` بىلەن ماس كېلىدۇ:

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

## لايىھەلىنىش تارىخى

ستاندارت كىتابخانىنىڭ `ToSocketAddrs` ھەرپ-سىزىقىنى دۆمەن ئېنىقلاشقا بېرىدۇ، بۆلۈش بولۇشى مۇمكىن، توخلىشىشىمۇ مۇمكىن، ۋە سان ئېنىقلاش بىلەن ئات ئېنىقلاشنى بىر خىل يولغا باغلايدۇ. `hio_net` پەقەت سان ئادرېسنى ئەكىلىدۇ: ھەرپ-سىزىق يېرىلىك `SocketAddr::parse` غا بېرىلىدۇ، دۆمەن ھەرپ-سىزىقى يۇقىرى قەۋەتتىكى `hio_dns` غا قويۇپ قىلىنىدۇ. `ToSockAddr` trait ئارقىلىق ھەرپ-سىزىق، `SocketAddr`، ئادرېس بىلەن پورت توپلىمى ۋە ئارېزى قاتارلىق مەنبەلەرنى بىرلەشتۈرىدۇ، پروتوكول كودلىرى چاقۇرغۇچى قانداق بېرگەننى پەرقلەندۈرمەيدۇ؛ `SingleAddrIter` بىر نەتىجىنىمۇ ئىتېراتور شەكلىدە قايتۇرالايدۇ، ساندۇققا قويۇش ياكى `Vec` بۆلۈشمەسلىك.

بۇفر پولى تاللىنىشى ئۇلانما ھەقىقەتەن باشقۇرۇلغان قوبۇلنى ئىشلىتىدىغان يوقلۇقىغا باغلىق. پەقەت ئادەتتىكى سوكېت بىلەن يوللىتىپ قوبۇل قىلىدىغان پروگراممىلار يېتەكچى پولى تۇتۇپ ئەمەس، ئاز مىقداردا پروتوكول ئېنىقلاش قىلىدىغان پروگراممىلارمۇ چوڭ ھارېنا تۇتۇپ ئەمەس. ئىككى `OnceCell` قۇرۇش ۋاقتىنى بىرىنچى قېتىم ئىشلىتىلگەندە كېچىكتۈرىدۇ، `NetBufPool::new` ئۆزى كۆپۈر بۆلۈشمەيدۇ، `NetCore::new` پەقەت ئورتاق ۋاكالىتى ئۈچۈن بىر `Rc` بۆلۈيدۇ؛ `driver_pool` نىڭ مەغلۇپ نەتىجىسى ئورۇنغا يېزىلمايدۇ، بىر قېتىملىق ۋاقىتلىق خاتالىق پولنى مەڭگۈ بولىپ كەتمەسلىك ئۈچۈن. يېتەكچى پولى كەينىلەر بەلگىلەنگەن تۈمۈر سانى بىلەن بۆلۈيدۇ، يەرلىك پول چوڭلۇق توپلىمى بويىچە ھارېنغا خەرىجلىنىدۇ، ئىككىسىنىڭ ئىشلىتىلىشى ئوخشىمايدۇ، شۇڭا بىر-بىرىنى باشقۇرمايدۇ.

ھارېنا تۇماندا كېڭىيىدۇ، تۇمان تاقانغاندىن كېيىن بوشار تۈمۈرلەر ماپلىنىش بېتىنى يەنە ئىگەزىپ تۇرىدۇ. ھەر ھاسىل ئىجراچىنىڭ قايتۇرۇش ئاتلىشى بار، پول پەقەت `ReclaimHook` قىلىپ تىزىملانسا بولىدۇ، ئۆزى ساۋات قېتىلىق ياكى كەينى سىزىق تۇتۇپ ئەمەس؛ بىر سېكۇنت ئېگىزىلىكى بوشار ھافىزىنى قايتۇرۇشقا يېتەرلىك، قايتۇرۇشنىڭ ئۆزى بۇرنى ئەمەس بولىدۇ. قايتۇرۇش پولغا ئەمەس، ئىجراچىغا ئېلىنىدۇ: بوشار بەلگىلەش بىر خىل ۋاقىت مەنبەسىگە ئاساسلىنىدۇ، پول ئۆزى ساۋات قېتىلىق ساقلاش شەرتى يوق، بىر ئىجرا ھالقىسى ئىچىدە ئىكەنلىكىنى پەرەز قىلىشمۇ كېرەك ئەمەس.

سوكېت تەۋسيفچى پەقەت بىر قېتىم تىزىملانالايدۇ، `Unbound` سەرپ قىلىش ئۇسۇللىق `adopt` بۇ چەكلىمىنى كود سىستېمىسىغا يېزىدۇ: ۋاكالىت قىممەت بويىچە ئۆتۈلىدۇ، ئالىۋېلىندىن كېيىن ئەسلى قىممەت يوق بولىدۇ. پول ھالىتى بىر ھاسىلغا تەۋە، `NetBufPool` نىڭ `!Send + !Sync` سىزىق ئارلىق ئورتاقلىشىشنى تىزىملەش خاتالىقىغا ئايلاندۇرىدۇ؛ سىزىق ئارلىق پەقەت `Unbound` نى يۆتكەيدۇ، ئۇنىڭ ساقلايدىغان ئەسلى ۋاكالىت `Send`. بۇنىڭ بىلەن ئاتوم ھېسابلاش ياكى قۇلۇپ كېرەك ئەمەس، تۈزلىك مەخسۇر مەنبە بىلەن كاپالەتلىنىدۇ، ماسلىشىش ئېلېمېنتى بىلەن ئەمەس.
