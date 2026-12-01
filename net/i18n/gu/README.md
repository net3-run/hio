[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio નેટવર્ક સ્ટેકનો સામાન્ય પાયો. તે દરેક ટ્રાન્સપોર્ટ બેકએન્ડમાં સામાન્ય ભાગોને એક જ સ્તરે રાખે છે: ઍડ્રેસ લિટરલનું ઓન-સ્પોટ પાર્સિંગ, કોર-પ્રમાણે લેઝી બનતો બફર પૂલ, સોકેટ ઓપ્શન બિલ્ડર, તથા કોઈ કોરે હજી સુધી ગ્રહણ ન કરેલું રેખીય સોકેટ હેન્ડલ.

ઇન્ટરફેસ એક-કોર ઇવેન્ટ લૂપ આસપાસ ડિઝાઇન કરાયેલું છે. `NetCore<D>` એક ડ્રાઇવર અને એક બફર પૂલ ધરાવે છે, `Unbound<D>` સંરચિત પણ નોંધાયેલ ન હોયેલા સોકેટને દર્શાવે છે, અને `ToSockAddr` માત્ર સંખ્યાત્મક ઍડ્રેસ પાર્સ કરે છે, ડોમેઇન નામનો પુછાપછી કરતું નથી.

## મુખ્ય લક્ષણો

- શૂન્ય-એલોકેશન ઍડ્રેસ પાર્સિંગ: `ToSockAddr` નો `to_sock_addr` અને `first_sock_addr` ટેક્સ્ટને ઓન-સ્પોટ `SocketAddr` માં રૂપાંતરિત કરે છે, ડોમેઇન રિઝોલ્યુશન કરતું નથી. `SingleAddrIter` પરિણામને સ્ટેક પરના `Option<SocketAddr>` માં સુરક્ષિત રાખે છે, અને `size_hint`, `count` તથા `ExactSizeIterator::len` એ ત્રણેય આ એક જ ફીલ્ડમાંથી નીકળે છે. `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` અને `&T` માટે ઈમ્પ્લિમેન્ટેશન અમલમાં છે; અમાનક ટેક્સ્ટ માટે `NetError::InvalidAddr` અને ખાલી સ્રોત માટે `NetError::EmptyAddr` પરત થાય છે.
- લેઝી બફર પૂલ: `NetBufPool<D>` બે `OnceCell` વડે ડ્રાઇવર-હોસ્ટેડ પૂલ અને લોકલ એરેના પૂલ અલગ-અલગ સુરક્ષિત રાખે છે. `NetBufPool::new` અને `NetCore::new` માત્ર ખાલી સ્લોટ્સ બનાવે છે, બફર અલોકેટ કરતા નથી; `driver_pool` પહેલીવાર કૉલ થાય ત્યારે જ `NetDriver::buf_pool_new` માં વિનંતી કરે છે, નિષ્ફળતા કૅશ કરાતી નથી, નેમંદ વારા ફરી પ્રયાસ થાય છે; `local_pool` પહેલીવાર કૉલ થાય ત્યારે જ `BufPool::with_cfg` વડે પૂલ બનાવે છે. `alloc(size)` એ `size` યોગ્ય રાખી શકાય તેવું સૌથી નાનું `SizeClass` પસંદ કરે છે, અને `alloc_class(class)` સીધું નિર્દિષ્ટ સાઇઝ-ક્લાસ લઈ લે છે.
- 1 Hz રિક્લેમ હૂક: લોકલ પૂલનું સર્જન થતી વેળાએ જો `hio_exec::CoreContext` પ્રવેશી ચૂક્યું હોય, તો `hio_exec::try_register_reclaim` દ્વારા `ReclaimHook` તરીકે નોંધાય છે, અને એક્ઝિક્યુટરનો દર-સેકન્ડ રિક્લેમ ટિક બાદમાં `on_reclaim` કૉલ કરીને ઇડલ એરેના મુકત કરે છે. `is_reclaim_registered` નોંધણીના પરિણામનો અહેવાલ આપે છે; કોન્ટેક્સ્ટમાં પ્રવેશ્યા વગર પૂલ અનોંધાયેલ રહે છે, એટલે સ્ટાર્ટઅપ લૂપ પહેલાં પૂલ બનાવી શકાય છે. `trim_idle_rss(now_ns)` પૂલ સર્જિત હોય ત્યારે રિક્લેમ પ્રક્રિયાનું મનસિક ટ્રિગર કરે છે, અસર્જિત પૂલ એના કારણે બનતો નથી; `NetBufPool` ના ડિસ્પોઝિશન વખતે હૂક અન-નોંધાય છે.
- રેખીય અબાઉન્ડેડ હેન્ડલ: `Unbound<D>` એ `NetDriver::UnboundSock` નું વ્રેપ કરે છે, `Domain` અને `SockType` સુરક્ષિત રાખે છે, અને મૂલ્ય-બાય-વેલ્યુ ત્રાંસ-થ્રેડ મૂવ કરે છે. `adopt` હેન્ડલને સેવ્યા કરીને ટાર્ગેટ કોર પર `NetDriver::sock_adopt` કૉલ કરે છે, એટલે એક જ ડેસ્ક્રિપ્ટર બાર વાર નોંધાઈ શકતો નથી. `SockOpt` એ `SockCfg` નો કોપિ-એબલ બિલ્ડર છે, જે `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` અને `with_v6_only` પૂર પાડે છે. `NetCore<D>` બે `Rc` વડે ડ્રાઇવર અને પૂલ શેર કરે છે, અને `clone` માત્ર રિફરન્સ કાઉન્ટ વધારે છે.
- નીચો કપ્લિંગ અને થ્રેડ સિંક્રોનાઇઝેશન ન હોય: ક્રેટ `thiserror` ના ઉપરાંત માત્ર `hio_trait`, `hio_buf` અને `hio_exec` પર આધાર રાખે છે, `hio_sync`, `hio_dns` કે પ્રોટોકોલ ક્રેટ પર નહીં. `NetBufPool` એ `PhantomData<*mut ()>` વડે `!Send + !Sync` રાખે છે, અને `NetCore<D>` એ વાચેલા `Rc<NetBufPool<D>>` દ્વારા એ જ સાયન્સ્ટ્રેઇન્ટ વારસામાં લે છે; ત્રાંસ-થ્રેડ માત્ર `Unbound<D>` ની માલિકી-હક મૂવ કરે છે. પૂલ-અંદરની સ્થિતિ `Rc`, `Cell` અને `RefCell` વડે સંગઠિત છે, કોઈ એટમિક ઇન્સ્ટ્રક્શન કે લોક નથી.

## મોડ્યુલ માળખું

- `src/lib.rs`: મોડ્યુલ ઘોષણા, ક્રેટ-સ્તરની ડોક્યુમેન્ટેશન, ગ્લોબલ લિન્ટ સાયન્સ્ટ્રેઇન્ટ અને ક્રેટ-રૂટ રિ-એક્સપોર્ટ.
- `src/error.rs`: `NetError` ની નિષ્ફળતા-શાખાઓ, `Result<T>` એલિયાસ અને `std::io::Error` તરફનો કન્વર્ઝિયન.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` અને બધા ઍડ્રેસ સ્રોત ઈમ્પ્લિમેન્ટેશન.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` અને `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` અને `NetCore<D>`.
- `examples/net_base.rs`: ઍડ્રેસ પાર્સિંગ, લેઝી બફર પૂલ અને અબાઉન્ડેડ સોકેટનો સંપૂર્ણ ડેમો.

## વપરાશ ઉદાહરણ

નીચેનું સંપૂર્ણ ચલાવી શકાય તેવું ઉદાહરણ `examples/net_base.rs` ને અનુરૂપ છે:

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

## ડિઝાઇન પૃષ્ઠભૂમિ

સ્ટાન્ડર્ડ લાઇબ્રેરીનું `ToSocketAddrs` ટેક્સ્ટને ડોમેઇન રિઝોલ્યુશનને સોંપે છે, જે એલોકેટ કરી શકે છે, બ્લોક કરી શકે છે, અને સંખ્યાત્મક પાર્સિંગને નામ-રિઝોલ્યુશન સાથે એક જ રસ્તા પર બાંધે છે. `hio_net` માત્ર સંખ્યાત્મક ઍડ્રેસ ધરાવે છે: ટેક્સ્ટ ઓન-સ્પોટ `SocketAddr::parse` ને આપવામાં આવે છે, અને ડોમેઇન નામ ઉપરના સ્તરના `hio_dns` ને ખાલી છોડવામાં આવે છે. `ToSockAddr` એ ટ્રેઇટ વડે ટેક્સ્ટ, `SocketAddr`, ઍડ્રેસ-એન્ડ-પોર્ટ ટ્યુપલ અને એરે જેવા બધા સ્રોતોને એકંકરિત કરે છે, જેથી પ્રોટોકોલ કોડને બોડ કોને કઈ પ્રકારનો સ્રોત આપ્યો તે જાહે કરવાની જરૂર નથી; `SingleAddrIter` એકલા પરિણામને પણ ઇટરેટર સ્વરૂપે પરત કરવા દે છે, બોક્સિંગ કે `Vec` એલોકેશન વિના.

બફર પૂલની પસંદગી જોડાણ ખરેખરે હોસ્ટેડ રિસિપિંગ વાપરે છે કે નહીં એના પર આધાર રાખે છે. માત્ર સામાન્ય સોકેટ મોકલ-પ્રાપ્ત કરતો પ્રોગ્રામ ડ્રાઇવર પૂલ ધરાવતો નથી, અને માત્ર થોડું પ્રોટોકોલ પાર્સિંગ કરતો પ્રોગ્રામ પણ મોટા એરેનાની જરૂર નથી. બે `OnceCell` એ સર્જનનો સમય પ્રથમ ઓછી દફારીને સૂચવી દે છે, `NetBufPool::new` પોતે હીપ એલોકેશન ઉત્પન્ન કરતું નથી, અને `NetCore::new` માત્ર શેરેડ હેન્ડલ માટે એક `Rc` અલોકેટ કરે છે; `driver_pool` ની નિષ્ફળતા સ્લોટમાં લખાતી નથી, જેથી એક ક્ષણિક ભૂલ પૂલને કાયમી રીતે અઉપયોગી બનાવતી નથી. ડ્રાઇવર પૂલ બેકએન્ડ દ્વારા નિશ્ચિત બ્લોક-કાઉન્ટ પ્રમાણે અલોકેટ થાય છે, અને લોકલ પૂલ સાઇઝ-ક્લાસ પ્રમાણે એરેના માપે છે—બંનેના ઉપયોગ અલગ છે, એટલે એકબીજાને ટ્રિગર કરતા નથી.

એરેના ટ્રાફિક-સ્પાઇક વખતે વિસ્તરે છે, અને સ્પાઇક પૂરું થ્યા પછી ઇડલ બ્લોક્સ મેપ્ડ પેજ ધરાવ્યાં રહે છે. દરેક કોર પાસે એક્ઝિક્યુટરનો રિક્લેમ ટિક હોય છે, પૂલને માત્ર `ReclaimHook` તરીકે નોંધવું પડે છે—પોતાની ગાડિયમીટર કે બેકગ્રાઉન્ડ થ્રેડ નહીં; એક સેકન્ડનું વર્ગીકરણ ઇડલ મેમરી રિક્લેમ માટે પૂરતું છે, અને રિક્લેમ પોતે ભાર બનતું નથી. રિક્લેમ એ પૂલ પર નહીં, એક્ઝિક્યુટર પર લગાવવામાં આવ્યું છે: ઇડલ નિર્ણયનો એકસમાન ક્લોક સ્રોત હોય છે, પૂલ પોતે ગાડિયમીટર ધરાવતું નથી, નેમંદ પોતે કોઈ ચાલતા લૂપમાં છે એ ધારતું નથી.

સોકેટ ડેસ્ક્રિપ્ટર માત્ર એકવાર નોંધાયેલો હોઈ શકે, `Unbound` એ વાદ-વિવાદ-પ્રારૂપ `adopt` વડે આ સાયન્સ્ટ્રેઇન્ટને ટાઇપ સિસ્ટમમાં લખે છે: હેન્ડલ મૂલ્ય-બાય-વેલ્યુ પસાર થાય છે, અને ગ્રહણ પછી મૂળ મૂલ્ય વધુ ન રહે. પૂલની સ્થિતિ એક-કોરની છે, `NetBufPool` નું `!Send + !Sync` ત્રાંસ-થ્રેડ શેરિંગને કંપાઇલ-ટાઇમ ભૂલ બનાવે છે; ત્રાંસ-કોર માત્ર `Unbound` નું મૂવ કરે છે, અને તે ધરાવતું મૂળભૂત હેન્ડલ `Send` છે. આમ કોઈ એટમિક કાઉન્ટ કે લોકની જરૂર નથી, સાચાઈ માલિકી-હક દ્વારા છે—સિંક્રોનાઇઝેશન પ્રાથમિકો દ્વારા નહીં.
