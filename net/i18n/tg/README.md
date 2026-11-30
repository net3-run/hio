[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

ئاساسێکی گشتیی ستوکی réseau-ی hio. ئەم بەشە هاوبەشەکانی کۆتاپەکانی گواستنەوەی جیاواز لەیەک ڕەقەدا دەخاتەڕوو:شیکاری دۆخی ئەباتی مانستن بەخۆی، ڕەغدەی کەرتەکان بە چالاکییەوە دروست دەکرێن، دروستکەری ڕێگای هێڵە و کەرەستەی هێڵی نەبەست، کە هێشتا لە لای هیچ کۆرەکە وەرنەگیراون.

ڕووکاری لە تێڕوانینی خولانەوەی ڕووداری کۆڕێکی تاکەتەوە دیزاین کراوە. `NetCore<D>` 纷ایەک درایڤ و ڕەغدەیەک هەڵدەگرێت، `Unbound<D>` socketێکی دەستنیشانکراو بەڵام ناوپێناکراو دەکاتەوە، و `ToSockAddr` تەنیا ئەباتی ژمارەیی شی دەکاتەوە و پرسی ناو کەمەکە ناکات.

## تایبەتمەندییە سەرەکییەکان

- شیکاری ئەبات بەبێ دابەشکاری: `to_sock_addr` و `first_sock_addr`-ی `ToSockAddr` دەق دەخەنە دۆخێک بۆ شیکردنەوەی بەخۆی بۆ `SocketAddr`، و پرسی ناو کەمەکە ناکەن. `SingleAddrIter` ئەنجامەکە لەسەر کێڵەکە دەهێڵێتەوە لە ناو `Option<SocketAddr>`، و `size_hint` و `count` و `ExactSizeIterator::len` هەموویان لەو یەک خانەیەوە دەردەهێنرێن. Implementکراوە بۆ `str`، `String`، `SocketAddr`، `SocketAddrV4`، `SocketAddrV6`، `(IpAddr, u16)`، `(Ipv4Addr, u16)`، `(Ipv6Addr, u16)`، `([u8; 4], u16)`، `([u8; 16], u16)`، `(&str, u16)`، `(String, u16)`، `[SocketAddr; N]` و `&T`؛ دەقێکی نایاسایی `NetError::InvalidAddr` دەگەڕێنێتەوە، و سەرچاوەیەکی بەتاڵ `NetError::EmptyAddr` دەگەڕێنێتەوە.
- ڕەغدەی کەرتی خولانەوە: `NetBufPool<D>` بە دوو `OnceCell` ڕەغدەی درایڤ-بەخشەر و ڕەغدەی arena-ی خۆماڵی بە شێوەی دابەش هەڵدەگرێت. `NetBufPool::new` و `NetCore::new` تەنیا چەکێکی بەتاڵ دروست دەکەن و ڕەغدە دابەش ناکەن؛ `driver_pool` تەنیا لە یەکەم بانگکردنیدا داوا لە `NetDriver::buf_pool_new` دەکات، و لە ڕوودانی شكستدا نەهەڵدەگرێت و لە بانگکردنی دواتر دووبارە هەوڵ دەداتەوە؛ `local_pool` تەنیا لە یەکەم بانگکردنیدا بە `BufPool::with_cfg` ڕەغدە دروست دەکات. `alloc(size)` لە `SizeClass`-ی بچووکترین دەست دەکات کە `size` لەخۆبگرێت، و `alloc_class(class)` بە ڕاستەوخۆ لە ژمارەی دیاریکراو وەردەگرێت.
- کەوانەی گەڕانەوەی 1 Hz: ڕەغدەی خۆماڵی لە کاتی دروستکردنیدا، ئەگەر بچێتە ناو `hio_exec::CoreContext`، بە ڕێگای `hio_exec::try_register_reclaim` وەک `ReclaimHook` ناودێر دەکرێت، و tickی گەڕانەوەی چاوەڕوانکراوی ڕەوانەکەر لە هەر چرکەیەکدا دواتر `on_reclaim` بانگ دەکات بۆ ڕزگارکردنی arena-ی بەتاڵ. `is_reclaim_registered` ئەنجامی ناودێرکردن ڕەوانە دەکات؛ کاتێک لە چەمکدا نەبوو، ڕەغدە وەک ناوپێناکراو دەمێنێتەوە و دەکرێت پێش دەستپێکردنی خولانەوە ڕەغدە دروست بکرێت. `trim_idle_rss(now_ns)` کاتێک ڕەغدە هەیە بە دەستکاری خۆی پرۆسەی گەڕانەوەی هاوشێوە دە جوڵێنێت، و ڕەغدەی دروستنەکراو لە بەهۆی ئەمەوە دروست نابێت؛ لە کاتی تێکداندا `NetBufPool` کەوانەکە دەسڕێتەوە.
- کەرەستەی هێڵی نەبەست: `Unbound<D>` `NetDriver::UnboundSock` دەਪۆشێت، `Domain` و `SockType` هەڵدەگرێت، و بە بەها لە کۆرەکەکانی تردا دەگوازرێتەوە. `adopt` کەرەستەکە بەکاردەهێنێت و لە کۆرەکەی ئامانجدا `NetDriver::sock_adopt` بانگ دەکات، و لەبەر ئەمە هەمان شیکار نتوانرێت دوو جار ناودێر بکرێت. `SockOpt` دروستکەری کۆپیکراویی `SockCfg`-ە و پێشکەشکەرەکانی `with_reuse_addr`، `with_reuse_port`، `with_reuse_addr_port`، `with_nodelay`، `with_snd_buf`، `with_rcv_buf`، `with_buf_size` و `with_v6_only` هەیە. `NetCore<D>` بە دوو `Rc` درایڤ و ڕەغدە هاوبەش دەکات، و `clone` تەنیا ژمارەی وەرگرتنەکان زیاد دەکات.
- پەیوەندی نزیک و بێ هاوسەنگکردنی کۆرەکە: crate لە除了 `thiserror` تەنیا لەسەر `hio_trait` و `hio_buf` و `hio_exec` پشت دەبەستێت، و لەسەر `hio_sync`، `hio_dns` یان crate-ی پرۆتۆکۆل پشت نابەستێت. `NetBufPool` بە `PhantomData<*mut ()>` باڵاکەی `!Send + !Sync` بەهێز دەکات، و `NetCore<D>` لە ڕێگای `Rc<NetBufPool<D>>`-ی ناوەکەی هەمان سنوور وەردەگرێت؛ لە کۆرەکەکانی تردا تەنیا مافی خاوەندارێتی `Unbound<D>` دەگوازرێتەوە. دۆخی ناو ڕەغدە بە `Rc` و `Cell` و `RefCell` رێکخراوە، و ڕێنمایی 아تمۆنی و کڵاف نییە.

## ڕێکخراوەی مودۆڵ

- `src/lib.rs`: ڕاگەیاندنی مودۆڵەکان، بەڵگەنامەی ئاستی crate، سنوورەکانی lint-ی گشتی و دووبارە ڕەوانەکردنی بنکی crate.
- `src/error.rs`: بەشی شكستیی `NetError`، ناوەຈاویی `Result<T>` و گۆڕینی بۆ `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`، `SingleAddrIter` و جێبەجێکردنی هەموو سەرچاوەکانی ئەبات.
- `src/pool.rs`: `NetBufPool`، `NetBufPoolCfg`، `DEFAULT_DRIVER_BUF_CAP` و `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`، `Unbound<D>` و `NetCore<D>`.
- `examples/net_base.rs`: دەستنیشانێکی تەواو لە شیکاری ئەبات، ڕەغدەی کەرتی خولانەوە و socket-ە نەبەستەکان.

## بەڵگەنامەی بەکارهێنانی

دەستنیشانێکی تەواو و کارپێکراو لە خوارەوە پێشکەشکراوە و بە `examples/net_base.rs` یەوە بەستێوە:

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

## پسۆژەی دیزاین

`ToSocketAddrs`-ی libraryی ئاستی ستاندار دەق دەدات بە شیکردنەوەی ناو کەمەکە، و دەکرێت دابەشکردن یان بوستانی لێ بکەوێتەوە، و هەروەها شیکردنەوەی ژمارەیی و شیکردنەوەی ناو بەیەک ڕێگایەوە بەستێوە. `hio_net` تەنیا ئەباتی ژمارەیی لە ئەستۆ دەگرێت: دەق بەخۆی دەدات بە `SocketAddr::parse`، و دەقەکانی ناو کەمەکە بەجیر دەدرێتە `hio_dns`-ی ئاستی بانتر. `ToSockAddr` بە trait بە یەکەوە بەستێوەی دەق، `SocketAddr`، تەنیکەکانی ئەبات و پورتی و ڕێڕەوی وەک Array و سەرچاوەکانی تر دەکات، و کۆدی پرۆتۆکۆل پێویست نییە جیاوازی بکات لە نێوان جۆری دامەزراندن لەلایەن بانگکەرەوە; `SingleAddrIter` ڕێگایەک دەدات یەک ئەنجام وەک ڕەنجدەرێک بگەڕێتەوە بەبێ ئەوەی لە قەوریش بەستێوە بکرێت یان `Vec` دابەش بکرێت.

هەڵبژاردنی ڕەغدەی کەرتی لەسەر بنەمای بەکارهێنانیจริงی بەستێوەی بەستراوی لەلایەن بەستێوەکەوە وایە. بەرناراکەی تەنیا دەنگی و ڕیسیڤی socketی ئاستی Pێویستیان بە ڕەغدەی درایڤ نییە، و بەرناراکەی تەنیا کەمێک شیکردنەوەی پرۆتۆکۆل دەکات هەروەها پێویستیان بە arena-ی گەورە نییە. دوو `OnceCell` کاتی دروستکردنیان دەخاتە دواتر بۆ یەکەم جار بەکارهێنان، `NetBufPool::new` خۆی هیچ دابەشکارییەکی قەوریش ناکات، و `NetCore::new` تەنیا یەک `Rc` بۆ کەرەستەی هاوبەش دابەش دەکات؛ ئەنجامی شکستی `driver_pool` نانووسرێتە ناو خانەکە، بۆ ئەوەی یەک هەڵەی کاتیی نەکات بەهۆی ڕەغدە بۆ هەمیشە بەکارنەهێنرێت. ڕەغدەی درایڤ لەلایەن ڕاستەوە بە ژمارەی دیاریکراو لە کوتێر دابەش دەکرێت، و ڕەغدەی خۆماڵی arena بە پێی جۆری قەبارە شی دەکاتەوە. بەکارهێنانیان جیاوازە، لەبەر ئەمە یەکێک یەکەکەیتر جوڵاندن نادات.

arena لە کاتی تێڕۆیی ڕەوانەی پچڕ پچڕدا فراوان دەبێت، و لە کۆتایی هاتنی پچڕەکە کوتێرە بەتاڵەکان هێشتا کەوانەی شیکراوە دەگرن. هەر کۆرەکەیەک tickی گەڕانەوەی ڕەوانەکەر هەیە، و ڕەغدە تەنیا پێویستە وەک `ReclaimHook` ناودێر بکرێت، پێویست نییە خۆی کاتژمێر یان کۆرەکەی پێشەوە هەڵبگرێت؛ پێوانەی یەک چرکە بۆ گەڕانەوەی بیری بەتاڵ تەواوە و گەڕانەوەی خۆی وەک باری حەمل ناکات. پرۆسەی گەڕانەوە لەسەر ڕەوانەکەر بەستراوی، نەک لەسەر ڕەغدەکە: دیاریکردنی بەتاڵبوون لەسەر یەک سەرچاوەی کات هەیە، ڕەغدەکە خۆی پێویست نییە کاتژمێر هەڵبگرێت یان وەک بێت پێشبینی بکات لە ناو خولانەوەیەکی کارپێکراودا بێت.

شيکاریی socket تەنیا دەکرێت یەک جار ناودێر بکرێت، و `Unbound` بە بەکارهێنانی `adopt` ئەم سنوورە دەنووسێتە ناو ڕێکخراوەی جۆر: کەرەستە بە بەها دەگوازرێتەوە، و دوای وەرگرتنەوە بەهای ڕەسەن نامێنێت. دۆخی ڕەغدە دەگەڕێتەوە بۆ کۆرەکەی تاکە، و `!Send + !Sync`-ی `NetBufPool` هاوبەشی لە نێوان کۆرەکەکان دەکات بە هەڵەی کۆمپایڵ؛ لە نێوان کۆرەکەکاندا تەنیا `Unbound` دەگوازرێتەوە، و کەرەستەی ڕەسەنی هەڵگرتووی `Send`-ە. بەم شێوەیە پێویست نییە بە ژمارەی ئاتۆمی یان کڵاف، و ڕاستی لەڕێی مافی خاوەندارێتیەوە، نەک لەڕێی دابەشکاری هاوسەنگ، دابین دەکرێت.
