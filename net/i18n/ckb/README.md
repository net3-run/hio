[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

بنەمای هاوبەشی ستۆکی تۆڕی hio. ئەو بەشەیان کە هەموو دواپەی گەیاندن هاوبەشیانە لە یەک ڕەهەتدا جێگیر دەکات: شیکردنەوەی خۆماڵی ڕوونامەی ناونیشان، پۆلی بافەری کە بە شێوەی هەڵپاس لەسەر هەر کرێکە دروست دەکرێت، دروستکەری هەڵبژاردەی سووکێت، و دەستەی سووکێتی ڕاستخۆیی کە لای هیچ کرێکێک نەتۆمارکراوە.

دەرچەکان بە ڕێکخستنی خولی ڕووداوی یەک-کرێ دانراون. `NetCore<D>` ڕەسەنێک و پۆلێکی بافەر دەخایەنێت، `Unbound<D>` سووکێتێکی ڕێکخراو بەڵام نەتۆمارکراو دەڕووناندێت، `ToSockAddr` تەنها ناونیشانی ژمارەیی دەشکێنێت، پێویست بە گەڕان بە ناوی دەروەست نییە.

## تایبەتمەندییە سەرەکییەکان

- شیکردنەوەی ناونیشان بە بێ ڕیزگەری: `to_sock_addr` و `first_sock_addr` لە `ToSockAddr` دەقەکە بە خۆماڵی بۆ `SocketAddr` دەشکێنن، پێویست بە شیکردنەوەی دەروەست نییە. `SingleAddrIter` ئەنجامەکە لە `Option<SocketAddr>` لەسەر ستاک هەڵدەگرێت، `size_hint`، `count` و `ExactSizeIterator::len` هەموو لەو یەک خانەیەوە دێن. جێبەجێکراوە بۆ `str`، `String`، `SocketAddr`، `SocketAddrV4`، `SocketAddrV6`، `(IpAddr, u16)`، `(Ipv4Addr, u16)`، `(Ipv6Addr, u16)`، `([u8; 4], u16)`، `([u8; 16], u16)`، `(&str, u16)`، `(String, u16)`، `[SocketAddr; N]` و `&T`؛ ئەگەر دەقەکە نەگونجیدار بێت `NetError::InvalidAddr` دەگەڕێنێتەوە، ئەگەر سەرچاوەکە بەتاڵ بێت `NetError::EmptyAddr` دەگەڕێنێتەوە.
- پۆلی بافەری هەڵپاس: `NetBufPool<D>` دوو `OnceCell` بەکاردەهێنێت بۆ جێگرتنی جیاجیای پۆلی ڕەسەنی ڕێکخراو و پۆلی ئارێنای خۆماڵی. `NetBufPool::new` و `NetCore::new` تەنها خانە بەتاڵەکان دروست دەکەن، بافەر ڕیزگەری ناکەن؛ `driver_pool` یەکەمجار کە بانگەوازدەکرێت لە `NetDriver::buf_pool_new` داواکاری دەکات، شکست تۆمارنەکرێت، بانگەوازی داهاتو هەوڵی نوێ دەدات؛ `local_pool` یەکەمجار کە بانگەوازدەکرێت بە `BufPool::with_cfg` پۆل دروست دەکات. `alloc(size)` بچووکترین `SizeClass` هەڵدەژێنێت کە `size` تێیەوە دەگرێت، `alloc_class(class)` ڕاستەوخۆ ئەو جۆری قەبارەیە دەگرێت.
- هێڵی گەڕاندنەوەی ١ هەرچرک: ئەگەر پۆلی خۆماڵی لەکاتی دروستکردندا لەناو `hio_exec::CoreContext`دا بوو، بە `hio_exec::try_register_reclaim` وەک `ReclaimHook` تۆمار دەکرێت، تیکی گەڕاندنەوەی هەرچرکی ڕەسەنکەر دواتر `on_reclaim` بانگەوازدەکات بۆ بەردانانی ئارێنای بەتاڵ. `is_reclaim_registered` ئەنجامی تۆمارکردن ڕاپۆرت دەکات؛ ئەگەر لەناو ڕووماڵ نەچووبێت پۆلەکە تۆمارنەکراو دەمێنێت، دەتوانیت پێش دەستپێکردنی خول پۆل دروست بکەیت. `trim_idle_rss(now_ns)` ئەگەر پۆل لەمەوپێش دروستکراوبێت پرۆسەی هەمان گەڕاندنەوە بە دەستی دەستپێدەکات، پۆلێکی نەدروستکراو بەم ڕێگایە نادرەست دەکرێت؛ لە کاتی ڕاکردنی `NetBufPool` هێڵەکە لابرێت.
- دەستەی ڕاستخۆیی نەتۆمارکراو: `Unbound<D>` `NetDriver::UnboundSock` پێچدەکات، `Domain` و `SockType` دەگەڕێنێت، بە بەها لەنێوان هەڵمەتەکان دادەڕێت. `adopt` دەستەکە دەخایەنێت و لە کرێی مەبەستدا `NetDriver::sock_adopt` بانگەوازدەکات، هەمان دۆزەرەوە بۆیە دووجار تۆمار ناکرێت. `SockOpt` دروستکەری کۆپی-کران بۆ `SockCfg`ە، دابینکەری: `with_reuse_addr`، `with_reuse_port`، `with_reuse_addr_port`، `with_nodelay`، `with_snd_buf`، `with_rcv_buf`، `with_buf_size` و `with_v6_only`. `NetCore<D>` دوو `Rc` بەکاردەهێنێت بۆ هاوبەشکردنی ڕەسەن و پۆل، `clone` تەنها ژمارەی ڕەفتار زیاد دەکات.
- تێکەڵبوونی کەم و بێ ڕێکخستنەوەی هەڵمەت: کرایتەکە جگە لە `thiserror` تەنها پێویستی بە `hio_trait`، `hio_buf` و `hio_exec` هەیە، پێویستی بە `hio_sync`، `hio_dns` یان کرایەی پرۆتۆکۆڵ نییە. `NetBufPool` بە `PhantomData<*mut ()>` وەک `!Send + !Sync` دەمێنێتەوە، `NetCore<D>` لە ڕێگەی `Rc<NetBufPool<D>>`ی تێیدا ئەو خاسیەتی هەمان وەردەگرێت؛ تەنها دەسەڵاتی `Unbound<D>` لەنێوان هەڵمەتەکان دادەڕێت. بارودۆخی ناو پۆل لەلایەن `Rc`، `Cell` و `RefCell` ڕێک دەخرێتەوە، ئەمری ئەتۆمی یان قوفڵ نییە.

## پێکهاتەی مۆدوولەکان

- `src/lib.rs`: ڕایگەیاندنی مۆدوولەکان، بەڵگەنامەی کرایە-ئاسایی، سنوورەکانی ڕیکخستنەوەی گشتی و ڕەگرتنەوەی ڕیشەی کرایە.
- `src/error.rs`: قۆناغە شکستەکانی `NetError`، ڕوونامەی `Result<T>` و گۆڕینی بۆ `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`، `SingleAddrIter` و هەموو جێبەجێکردنەکانی سەرچاوەی ناونیشان.
- `src/pool.rs`: `NetBufPool`، `NetBufPoolCfg`، `DEFAULT_DRIVER_BUF_CAP` و `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`، `Unbound<D>` و `NetCore<D>`.
- `examples/net_base.rs`: نمایشی تەواوی شیکردنەوەی ناونیشان، پۆلی بافەری هەڵپاس و سووکێتی نەتۆمارکراو.

## نموونەی بەکارهێنان

نموونەی تەواوی جێبەجێکراوی خوارەوە ڕێکخراوە بۆ `examples/net_base.rs`:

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

## پسڕۆی دیزاین

`ToSocketAddrs`ی کتێبخانەی ستاندارد دەقەکە بۆ شیکردنەوەی دەروەست دەدات، ڕیزگەری دەکرێت، ڕاوەستانەوەی دەکرێت، و شیکردنەوەی ژمارەیی و شیکردنەوەی ناوی بە هەمان ڕێگا بۆدەسەپێنێت. `hio_net` تەنها ناونیشانی ژمارەیی لەسەرە: دەقەکە بە خۆماڵی بۆ `SocketAddr::parse` دەنێردرێت، دەری ناوی دەروەست بەردەستە بۆ `hio_dns`ی سەرەوە. `ToSockAddr` بە trait دەق، `SocketAddr`، جووتی ناونیشان و پۆرت و ڕیزراوە و هتد بە یەکدەخات، کۆدی پرۆتۆکۆڵ پێویستی بە جیاکردنەوەی جۆری ڕاگەیاندنی کە دەڵێت ناکات؛ `SingleAddrIter` ئەنجامی تاکڕهوش بە شێوەی ئیتەرەتۆر دەگەڕێنێتەوە بە بێ پێچینەوە یان ڕیزگەری `Vec`.

هەڵبژاردنی پۆلی بافەر پێوەستە لەوەی کە پەیوەندی ڕاستەقینە ڕەسەنی وەرگرتنی ڕێکخراو بەکاردەهێنێت یان نا. بەرنامەیەکی تەنها خولگرتنی و ناردنی سووکێتی ئاسایی پێویستی بە پۆلی ڕەسەن نییە، بەرنامەیەکی تەنها شیکردنەوەی بچووک لە پرۆتۆکۆڵیش پێویستی بە ئارێنای گەورە نییە. دوو `OnceCell` کاتی دروستکردن بۆ یەکەم وەرگرتن دەڕەخشن، `NetBufPool::new` بەخۆی ڕیزگەری ستاک ناکات، `NetCore::new` تەنها `Rc`ی یەک بۆ دەستەی هاوبەش ڕیزگەری دەکات؛ ئەنجامی شکستی `driver_pool` لە خانەکەدا تۆمارنەکرێت، بۆ ئەوەی هەڵەی تاکانەی ووقتیی نەپۆلێکی هەمیشەیی ناگونجاو بکات. پۆلی ڕەسەن لەلایەن دواپە بە بەشەکانی قەبارەیەکی نەجی بۆ دروست دەکرێت، پۆلی خۆماڵی ئارێنا بەپێی جۆری قەبارە ڕەوتدەبێت، مەبەستەکانی جیاوازن بۆیە یەکتری پێکناخەن.

arena لە کاتی سەرەقدا گەودەبێتەوە، دوای کۆتایی هاتنی سەرەق بلۆکەکانی بەتاڵ هێشتا پەڕگە ڕەوتکراوەکان جێگرتوون. هەر کرێکە تیکی گەڕاندنەوەی ڕەسەنکەر هەیە، پۆلەکە تەنها وەک `ReclaimHook` تۆمار دەبێت، پێویستی بە کاتژمێر یان هەڵمەتی پاشەڕۆژ نییە؛ وردەکاریی چرکێک بەرەو بەردانانی بافەری بەتاڵ بەسە، هەروەها خۆی گەڕاندنەوە بار ناکات. گەڕاندنەوە لەسەر ڕەسەنکەرە نەک لەسەر پۆل: کاتژمێری یەکگرتوو بۆ هەڵسەنگاندنی بەتاڵی هەیە، پۆلەکە پێویستی بە کاتژمێر نییە، هەروەها پێویستی نییە بڕوای بکات لەناو خولێکی کارلێکدایە.

دۆزەرەوەی سووکێت تەنها جارێک تۆمار دەکرێت، `Unbound` بە شێوەی خایاندنی `adopt` ئەو سنوورە لە سیستەمی جۆرەکاندا نووسدەکات: دەستەکە بە بەها دادەڕێت، دوای وەرگرتن بەهای ڕەسەن هەژووە. بارودۆخی پۆل سەروکاری هەر کرێکەیە، `!Send + !Sync`ی `NetBufPool` هاوبەشکردنی نێوان هەڵمەت بۆ هەڵەی کۆدەکردن دەکات؛ نێوان کرێکان تەنها `Unbound` دادەڕێت، دەستی ڕەسەنی تێدا `Send`ە. بۆیە پێویستی بە ژمارەگرانی ئەتۆمی یان قوفڵ نییە، ڕاستی بە دەسەڵات نەک بە توخمەکانی ڕێکخستنەوە دیمەنە.
