[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

የhio ኔትወርክ ስታክ ህብረተኛ መሠረት። የተለያዩ ትራንስፎርም በክ-ዶች በጋራ የሚጠቀሙትን ክፍሎች በአንድ ደረጃ ላይ ያስቀምጣል፦ አድራሻ ሊት-ረሉ ቦታ ላይ ትርጉም፣ በኮሪ በኮሪ በድንገት የሚፈጠሩ ቡፎር ፖች፣ ሶክ-ሶት አማራጭ ገንባቶች፣ እና ምንም ኮሪ ወሰኑን ያልረኘ ቀጥተኛ ሶክ-ሶት ሁንድሎች።

መገለጫው ለአንድ-ኮሪ ኢቨንት ሉፕ ቁርጠኝ ነው። `NetCore<D>` አንድ ድራይቨርና አንድ ቡፎር ፖች ይይዛል፣ `Unbound<D>` ዘርፋል እንጂ አልተመዘገበም የሚል ሶክ-ሶትን ይመሰክራል፣ `ToSockAddr` የቁጥር አድራሻዎችን ብቻ ያስታምሳል፣ የሴት-ሜይን ፍለጋ አይሠራም።

## ዋና ባህሪያት

- ዜሮ ምክሰብ አድራሻ ትርጉም፦ `ToSockAddr` ክፍል `to_sock_addr` እና `first_sock_addr` ጽሑፍን ቦታ ላይ ወደ `SocketAddr` ያቀይራሉ፣ የሴት-ሜይን ፍለጋ አይሠሩም። `SingleAddrIter` ውጤቱን በስታክ ላይ ያለው `Option<SocketAddr>` ውስጥ ያቆያል፤ `size_hint`፣ `count` እና `ExactSizeIterator::len` ሁሉም ከዚህ አንድ መስኮት ይወጣሉ። `str`፣ `String`፣ `SocketAddr`፣ `SocketAddrV4`፣ `SocketAddrV6`፣ `(IpAddr, u16)`፣ `(Ipv4Addr, u16)`፣ `(Ipv6Addr, u16)`፣ `([u8; 4], u16)`፣ `([u8; 16], u16)`፣ `(&str, u16)`፣ `(String, u16)`፣ `[SocketAddr; N]` እና `&T` ተገኝተዋል፤ ጽሑፉ ልክ ያልሆነ ወደ `NetError::InvalidAddr` ይመለሳል፣ ምንጩ ባዶ ከሆነ ወደ `NetError::EmptyAddr` ይመለሳል።
- በድንገት የሚፈጠር ቡፎር ፖች፦ `NetBufPool<D>` ሁለት `OnceCell` በመጠቀም ድራይቨር-ጣመራዊ ፖችንና ሱር አሬና ፖችን በጋራ ይጠብቃል። `NetBufPool::new` እና `NetCore::new` ባዶ ሴል ብቻ ይገነባሉ፣ ቡፎር አይምከሱም፤ `driver_pool` የመጀመሪያውን ጊዜ ሲጠራ ብቻ ወደ `NetDriver::buf_pool_new` ይጠይቃል፣ አድልጎ ካልተፈጠረ አይቀመጥም፣ የሚቀጥለው ጥሪ እንደገና ይሞክራል፤ `local_pool` የመጀመሪያውን ጊዜ ሲጠራ ብቻ በ `BufPool::with_cfg` ፖች ይገንባል። `alloc(size)` `size`ን የሚያስቀምጥን ትንሹን `SizeClass` ይምረጣል፣ `alloc_class(class)` ያዘጋጀውን መጠን-ቅጽፍ በቀጥታ ይቀበላል።
- 1 Hz ተመላሽ ሁክ፦ ሱር ፖች ሲፈጠሩ በ `hio_exec::CoreContext` ውስጥ ከገቡ፣ በ `hio_exec::try_register_reclaim` ወደ `ReclaimHook` ይመዘገባሉ፤ ኤክ-ኪውተሩን በሰከንድ ተመላሽ ስኬር ከድረ ወደ `on_reclaim` በመጠራት ነፃ አሬና ይተርቃል። `is_reclaim_registered` መመዝገቢያ ውጤትን ይረዳል፤ ወደ ኦንተክስት ያልገቡ ፖች ያልተመዘገቡ ሆነው ይቀራሉ፣ ጀምሮ-ሉፕ ከወጣ በፊት ፖች መገንባት ይቻላል። `trim_idle_rss(now_ns)` ፖች ካለ ተመላሽ ሂደት በጋሪ ያነሳ፣ ያልተፈጠረ ፖች በዚህ ምክንያት አይፈጠሩም፤ `NetBufPool` ሲጠፋ ሁክው ይሰረዝላል።
- ቀጥተኛ ያልተተሳሰበ ሁንድሎች፦ `Unbound<D>` `NetDriver::UnboundSock`ን ይጠቀማል፣ `Domain` እና `SockType`ን ያቆያል፣ በቫልዩ በጥገን-ሴት ገዛ ሊተላለፍ ይችላል። `adopt` ሁንድሉን ይጠፋል እና በዕራቀኛው ኮሪ ላይ `NetDriver::sock_adopt`ን ይጠራል፣ ተመሳሳይ ዴስክ-ሪፕተር በፍጹም ሁለት ጊዜ መመዝገብ አይችልም። `SockOpt` የ `SockCfg` ተባባይ-ሚያለማጥንት ገንባ ነው፣ `with_reuse_addr`፣ `with_reuse_port`፣ `with_reuse_addr_port`፣ `with_nodelay`፣ `with_snd_buf`፣ `with_rcv_buf`፣ `with_buf_size` እና `with_v6_only` ይሰጣል። `NetCore<D>` ሁለት `Rc` በመጠቀም ድራይቨር እና ፖች በጋራ ይይዛል፣ `clone` ሥርጭት-ቁጥርን ብቻ ያደርጋል።
- ዝቅተኛ ልጥፍ እና የጥገን-ሴት መስተጫት አይለካም፦ ጭርፉ ካልበቻ `thiserror`፣ `hio_trait`፣ `hio_buf` እና `hio_exec`ን ይጠቀማል፣ `hio_sync`፣ `hio_dns` ወይም ፕሮቶኮል ጭርፎችን አይጠቀምም። `NetBufPool` በ `PhantomData<*mut ()>` `!Send + !Sync` ይቆጥባል፣ `NetCore<D>` በውስጡ ያለው `Rc<NetBufPool<D>>` በመጠቀም ተመሳሳይ ሁረጋን ይተርቃል፤ በጥገን-ሴት መካከል `Unbound<D>` ባህሪን ብቻ ያንቀሳቅሳል። የፖች ከፊት በ `Rc`፣ `Cell` እና `RefCell` ይቆርጣል፣ አቶሚክ ሁረጋ እና ሌቅ የለም።

## ሞጁል ስርጭት

- `src/lib.rs`፦ ሞጁል ግለጻ፣ ጭርፍ-ደረጃ ሰነድ፣ ግሎባል ሊንት ሁረጋዎች እና ጭርፍ-ሩት መዳረስ።
- `src/error.rs`፦ `NetError` መስርጭት-ቅጽፍ፣ `Result<T>` ሌጊስ እና ወደ `std::io::Error` መቀየሪያ።
- `src/addr.rs`፦ `ToSockAddr`፣ `SingleAddrIter` እና ሁሉም አድራሻ ምንጭ ተግኝተዎች።
- `src/pool.rs`፦ `NetBufPool`፣ `NetBufPoolCfg`፣ `DEFAULT_DRIVER_BUF_CAP` እና `DEFAULT_DRIVER_BUF_LEN`።
- `src/sock.rs`፦ `SockOpt`፣ `Unbound<D>` እና `NetCore<D>`።
- `examples/net_base.rs`፦ አድራሻ ትርጉም፣ በድንገት የሚፈጠር ቡፎር ፖች እና ያልተተሳሰበ ሶክ-ሶት ሙሉ ውግድ።

## መጠቀሚያ ውግዶች

ከታች ያለው ሙሉ ግሪፊኛ ውግድ `examples/net_base.rs` ይወዳድራል፦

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

## ሙገቶ ታሪክ

ስታንዳርድ-ሉብሬሪያው `ToSocketAddrs` ጽሑፍን ወደ ሴት-ሜይን ፍለጋ ይሰጣል፣ ምክሰብ ሊያደርግ ይችላል፣ ሙገጥ ሊያደርግ ይችላል፣ እና የቁጥር ትርጉምንና የፊት ትርጉምን በአንድ መንገድ ይያያዛል። `hio_net` የቁጥር አድራሻዎችን ብቻ ይሸከማል፦ ጽሑፍ ቦታ ላይ ወደ `SocketAddr::parse` ይሰጣል፣ የሴት-ሜይን ሰምን ከላይው ደረጃ `hio_dns` ይተረፍ። `ToSockAddr` በትሬይት ጽሑፍ፣ `SocketAddr`፣ አድራሻ-እና-ፖርት ቱፕል እና አረፍቶችን በሚጠብቅ ምንጩ፣ ፕሮቶኮል ኮድ ጠቋሚው የምን አይነት እንደሰጠ አለመለየት ይችላል፤ `SingleAddrIter` ነጠላ ውጤት በኢተሬተር ቅጽ ይመለሳል ብሎ በበክስ ወይም `Vec` ምክሰብ አያስፈልግም።

የቡፎር ፖች ምርጫ በአገናኞች ተመላሽ ተጠቀሟል ከሚል ጋር ይወሰናል። ንፅፅራይ-ምላሽ ሶክ-ሶት ብቻ የሚሠሩ ፕሮግራሞች ድራይቨር-ፖች አያስፈልጋቸውም፣ የተራ-ፕሮቶኮል ትርጉም ብቻ የሚሠሩ ፕሮግራሞችም ትላልቅ አሬና አያስፈልጋቸውም። ሁለቱ `OnceCell` የፍጠረት ጊዜ ወደ የመጀመሪያው ተጠቃሚ ይዘጋጃሉ፣ `NetBufPool::new` ዛሬ ሄፕ ምክሰብ አያመጣም፣ `NetCore::new` ለኮሚ-ሁንድ ባህሪ አንድ `Rc` ብቻ ይምክሳል፤ `driver_pool` መስርጭት ውጤት ወደ ሴል አይጻፍም፣ አንድ ጊዜያዊ ስህተት ፖችን ምስክር አይያዘውም። ድራይቨር-ፖች በፒጭት በቋሚ ቁጥር ይምከሳሉ፣ ሱር-ፖች በመጠን-ቅጽፍ ወደ አሬና ይገናኛሉ፣ ሁለቱም ተለያየ ቁሳ ስላላቸው አንዱ ሌላውን አይቀስታም።

አሬና በትራፊክ ተፈጥሯ ጊዜ ይሰፋል፣ ተፈጥራ ሲያበቃ ነፃ ቁጥሮች ግን ጋራ-ገጽታ ሴሎችን ያይዛሉ። እያንዳንዱ ኮሪ ኤክ-ኪውተር ተመላሽ ስኬር አለው፤ ፖች በ `ReclaimHook` መመዝገብ ብቻ ያስፈልጋቸዋል፣ የራሱ ጊዜኛ ወይም በኋላ ጥገን-ሴት አያስፈልጋቸውም፤ በሰከንድ ጥገን-ሴት ነፃ መዝገብ ቁጠር ለሚፈጅ ይቻላል፣ ተመላሽ ሂደት ራሱ ግዴታ አይሆንም። ተመላሽ ከፖች ጋር ከምዘክት ኤክ-ኪውተር ጋር ነው፦ ነፃ-ወሳዝ ንፅፅረት አንድ ሰዓት-ምንጭ አለው፣ ፖች ራሳቸው ጊዜኛ ይይዛሉ፣ ከተግሥ-ሉፕ ውስጥ መሆን ይጠብቃሉ።

ሶክ-ሶት ዴስክ-ሪፕተር አንድ ጊዜ ብቻ መመዝገብ ይችላል፣ `Unbound` በመጠፊያ `adopt` ይህን ሁረጋ ወደ ወይ-ሲስተም ያስገባል፦ ሁንድሉ በቫልዩ ይላለፋል፣ ከተጠፋ በኋላ ዋና ባህሪ አይኖርም። የፖች ከፊት ለአንድ ኮሪ ስለሆነ፣ `NetBufPool` የ `!Send + !Sync` በጥገን-ሴት ክፍፈትን ወደ ገነ-ስፈል ስህተት ይቀይራል፤ ከኮሪ በኮሪ `Unbound` ባህሪ ብቻ ይንቀሳቀሳል፣ ያይዘው የመጀመሪያ ሁንድሉ `Send` ነው። በዚህ መንገድ አቶሚክ ቁጥር ወይም ሌቅ አያስፈልግም፣ ትክክለኝነት በባህሪ ካለበት እንጂ በሰነጠባ-አካል አይጠበቅም።
