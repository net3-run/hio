[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio ජාලක තට්ටුවේ පොදු පදමයි. එය සම්ප්‍රේෂණ පසුපසු සියල්ලටම පොදු කොටස් එකම තලයේ රඳවා දේ: ලක්ෂණ අනුක්‍රමවල පිහිටා-පරිණාමි කිරීම, කෝර්-පරිච්ඡේදීය දෘඪව බෆර් පෝලුව, සොකට් විකල්ප ඉදිකිරුම්කරු, සහ තවම ඕනෑම කෝර් එකකට අත ඉල්ලා නොගත් රේඛීය සොකට් අතින්.

අතුරුමුහුණුව තනි-කෝර් සිද්ධි චක්‍රයක් වටා නිර්මාණය කර ඇත. `NetCore<D>` ධාවකයක් සහ බෆර් පෝලුවක් රඳවා ගනී; `Unbound<D>` වින්‍යාසිත නමුත් ලියවිල්ලට නොගත් සොකට් එකකි; `ToSockAddr` සංඛ්‍යාත්මක ලක්ෂණ පමණක් පරිණාමි කරයි, භූමි නාම විචාර නොකරයි.

## ප්‍රධාන ලක්ෂණ

- ශුන්‍ය-වාස්තාවික ලක්ෂණ පරිණාමි කිරීම: `ToSockAddr` හි `to_sock_addr` සහ `first_sock_addr` පෙළය පිහිටා-පරිණාමි කර `SocketAddr` බවට පත් කරයි, භූමි නාම විචාර නොකරයි. `SingleAddrIter` ප්‍රතිඵලය ස්ටැක්-පතන `Option<SocketAddr>` තුළ සුරැකේ; `size_hint`, `count` සහ `ExactSizeIterator::len` මෙම එකම ක්ෂේත්‍රයෙන් ප්‍රවේණිගත වේ. `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` සහ `&T` සඳහා සම්පූර්ණ කර ඇත; අවලංගු පෙළය `NetError::InvalidAddr` ට ප්‍රතිඵල දේ, මූලය හිස් නම් `NetError::EmptyAddr` ට ප්‍රතිඵල දේ.
- දෘඪ බෆර් පෝලුව: `NetBufPool<D>` ධාවක-පාලිත පෝලුව සහ ස්ථානීය arena පෝලුව වෙන්ව දෙකුල `OnceCell` හි සුරැකේ. `NetBufPool::new` සහ `NetCore::new` හිස් කොටස් පමණක් සාදයි, බෆර් වාස්තාවික නොකරයි; `driver_pool` පළමු උරමාවේදී පමණක් `NetDriver::buf_pool_new` හි සේවාවක් ඉල්ලයි, අපාහතය මතකයට නොගෙන ඊළඟ උරමාවේදී නැවත උරමායි; `local_pool` පළමු උරමාවේදී පමණක් `BufPool::with_cfg` මගින් පෝලුවක් සාදයි. `alloc(size)` `size` අඩංගු අඩුම `SizeClass` තෝරා ගනී; `alloc_class(class)` නියමිත වේදිකා වර්ගය කෙළින් ගනී.
- 1 Hz ප්‍රතිසංචයන හැකුනුම: ස්ථානීය පෝලුව සාදන විට දැනටමත් `hio_exec::CoreContext` තුළ පවතින්නේ නම්, `hio_exec::try_register_reclaim` හරහා `ReclaimHook` ලෙස ලියවිල්ලට ගනී; ධාවකයාගේ තත්පරයකට ප්‍රතිසංචයන tick එක ඉන්පසුව `on_reclaim` කැඳවා හිස් arena විමෝචනය කරයි. `is_reclaim_registered` ලියවිල්ලේ ප්‍රතිඵලය වාර්තා කරයි; සන්දර්භය තුළ නොමැති විට පෝලුව ලියවිල්ලට නොගතව පවතියි, ආරම්භ චක්‍රයට පෙර පෝලුව මුලින් සාදා හැක. `trim_idle_rss(now_ns)` පෝලුව දැනටමත් පවතින විට එම ප්‍රතිසංචයන ගමනාගමය අතයෙන් ආරම්භ කරයි; සෑදුණු නොමැති පෝලුවක් එමගින් නොසාදයි; `NetBufPool` විනාශ වන විට හැකුනුම ඉවත් කරයි.
- රේඛීය අබන්ධිත අතින්: `Unbound<D>` `NetDriver::UnboundSock` ආවරණය කරයි, `Domain` සහ `SockType` රඳවා ගනී, අගය මගින් තන්තු අතරින් මාරු වේ. `adopt` අතින් භාවිතා කර ඉලක්ක කෝර් එකේදී `NetDriver::sock_adopt` කැඳවයි, එමගින් එකම විස්තාරකය දෙවරක් ලියවිල්ලට ගත නොහැක. `SockOpt` යනු `SockCfg` හි පිටපත්-කළ-හැකි ඉදිකිරුම්කරුවකි; `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` සහ `with_v6_only` සපයයි. `NetCore<D>` ධාවකය සහ පෝලුව බෙදා ගැනීමට දෙකුල `Rc` භාවිතා කරයි; `clone` මුල්පෙළ ගණන වැඩි කිරීම පමණක් කරයි.
- අඩු-සංයෝජන සහ තන්තු සමමුතු නොමැත: crate එක `thiserror` හැර `hio_trait`, `hio_buf` සහ `hio_exec` ට පමණක් ආවිශ්‍යයි; `hio_sync`, `hio_dns` හෝ ප්‍රතිපත්ති crate වලට ආවිශ්‍ය නොවේ. `NetBufPool` `PhantomData<*mut ()>` භාවිතා කර `!Send + !Sync` පවත්වා ගනී; `NetCore<D>` ඊතල `Rc<NetBufPool<D>>` හරහා එම සීමාව උරමායි. තන්තු-අතර මාරුවීම `Unbound<D>` අයිතිය පමණි. පෝලුව තුළ තත්ත්වය `Rc`, `Cell` සහ `RefCell` මගින් ඒකඥය කර ඇත; පරමාණුක අණ හෝ බන්ධන නොමැත.

## මොඩියුල ව්‍යුහය

- `src/lib.rs`: මොඩියුල ප්‍රකාශ, crate මට්ටම් ලේඛන, සමස්ත lint සීමා සහ crate මූලයේ නැවත-නිකුත් කිරීම්.
- `src/error.rs`: `NetError` හි අපාහත විභාග, `Result<T>` විකල්විත සහ `std::io::Error` වෙත පරිවර්තනය.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` සහ ලක්ෂණ මූල සියල්ලේ ක්‍රියාකාරිත්ව.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` සහ `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` සහ `NetCore<D>`.
- `examples/net_base.rs`: ලක්ෂණ පරිණාමි කිරීම, දෘඪ බෆර් පෝලුව සහ අබන්ධිත සොකට් සඳහා සම්පූර්ණ ඔත්තේ.

## භාවිතා උදාහරණ

පහත සම්පූර්ණ චලනය-කළ-හැකි උදාහරණය `examples/net_base.rs` ට අනුරූපයි:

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

## නිර්මාණ පසුබිම

ප්‍රමිත ගබඩාවේ `ToSocketAddrs` පෙළය භූමි නාම විචාරයට පවරයි; වාස්තාවික කිරීමක් සිදු විය හැක, අහිමි වීමක් සිදු විය හැක, සංඛ්‍යාත්මක පරිණාමි කිරීම සහ නාම විචාර එකම ගමනාගමයේ බැඳී තිබේ. `hio_net` සංඛ්‍යාත්මක ලක්ෂණ පමණක් වගබර ගනී: පෙළය පිහිටා-මින් `SocketAddr::parse` ට පවරයි, භූමි නාම අනුපිළිවෙල ඉහළ-තලයේ `hio_dns` ට ඉතිරි කරයි. `ToSockAddr` trait එකකින් පෙළ, `SocketAddr`, ලක්ෂණ-විෂම ටිපිල් සහ නිර්මාණ ඇතයන් වගේ මූල ඒකආකාරී කරයි; ප්‍රතිපත්ති කේතය අමතන්නා ලබා දුන්නේ කුමන ආකාරයක් ද යන්න වෙන් කළ නොවමින භාවිතා කළ හැක. `SingleAddrIter` තනි ප්‍රතිඵලයක් ඉතරේටර් ආකාරයෙන් ප්‍රතිදානය කිරීමට ඉඩ දේ, මුවුම් කිරීම හෝ `Vec` වාස්තාවික කිරීමක් නොකර.

බෆර් පෝලුව තෝරා ගැනීම සම්බන්ධය සැබවින්ම පාලිත ලැබුම් භාවිතා කරයි ද යන්න මත රඳා පවතී. සාමාන්‍ය සොකට් පමණක් යවන/ලැබෙන ව්‍යාපෘතීන්ට ධාවක පෝලුවක් අවශ්‍ය නොවේ; අඩු ප්‍රතිපත්ති විශ්ලේෂණය පමණක් කරන ව්‍යාපෘතීන්ට විශාල arena කිහිපයක් අවශ්‍ය නොවේ. දෙකුල `OnceCell` වලින් සාදා ගැනීමේ කාලය පළමු භාවිතාවට විලාසී කරයි; `NetBufPool::new` ටිකක් හිස් වාස්තාවික කිරීමක් නිපදවේ, `NetCore::new` බෙදා ගැනුම් අතින් සඳහා `Rc` එකක් පමණක් වාස්තාවික කරයි. `driver_pool` හි අපාහත ප්‍රතිඵලය කොටසට ලියන නොවේ; තත්පර-තාව අපාහතයක් පෝලුව ස්ථිරව අප්‍රමාණය වන බව වළක්වයි. ධාවක පෝලුව පසුපසු පර්තලයක් මගින් නිශ්චිත ඉතර්ත ගණනකින් වාස්තාවික කරයි; ස්ථානීය පෝලුව වේදිකා වර්ගයෙන් arena ඡේදන කරයි. දෙකේම භාවිතා ආකාරය වෙනස් බැවින් එකිනෙක උරමායි නොකරයි.

arena සංචාර චුම්බිත තුළ ප්‍රසාරණය වේ; චුම්බිතය අවසන් වූ පසු හිස් ඉතර්ත තවමත් මැප්පිත පිටිපිටු ගනී. ඕනෑම කෝර් එකකට ධාවකයාගේ ප්‍රතිසංචයන tick එක දැනටමත් ඇත; පෝලුව `ReclaimHook` ලෙස ලියවිල්ලට ගත යුතු පමණි, ටිකරයක් හෝ පසුපසු-පර්තල තන්තු අවශ්‍ය නොවේ. තත්පරයක ටිකයක් හිස් මතක විමෝචනයට ප්‍රමාණවත්ව, ප්‍රතිසංචයනයම බරක් නොවන සේ සමතුලිතයි. ප්‍රතිසංචයනය ධාවකයාට බැඳී තිබේ, පෝලුවට නොවේ: හිස්-ප්‍රතිමානයට ඒකආකාරී කාල මූලයක් ඇත; පෝලුව ටිකරයක් රඳවා ගත යුතු නොවේ, යම් චලනය-වන චක්‍රයක පවතින බවත් උමතුවේ යුතු නොවේ.

සොකට් විස්තාරකයක් එකවර පමණක් ලියවිල්ලට ගත හැක; `Unbound` භාවිතා-ශ්‍යාමීය `adopt` මගින් මෙම සීමාව වර්ග ඛණ්ඩයට ලියයි: අතින් අගය මගින් මාරු වේ, අත ඉල්ලා ගත් පසු මුල් අගය තවදුරටත් නොපවතී. පෝලුව තත්ත්වය තනි-කෝර් එකට අයි; `NetBufPool` හි `!Send + !Sync` තන්තු-අතර බෙදා-ගැනීම සංස්කරණ අපාහතයක් බවට කරයි. කෝර්-අතර `Unbound` පමණක් මාරු වේ; එය රඳවා ගන්නා මූලික අතින් `Send` ය. එමගින් පරමාණුක ගණන් හෝ බන්ධන අවශ්‍ය නොවී, නිවැරදිතාවය අයිතිය මගින් — සමමුතු මූලධර්ම නොව — සහතික වේ.
