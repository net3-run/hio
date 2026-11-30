[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio ցանցային շաբլոնի ընդհանուր հիմքը։ Դա բոլոր փոխանցման ցանկալայինների ընդհանուր մասերը տեղադրում է մեկ մակարդակում. գտացեռների խնդիրների ճիշտ տեղում գոյացնում, միջուկներից ճիշտ ստեղծված բուֆերային խմբեր, զոքետների հարուստ կառուցողներ և դեռևս որևէ միջուկի կողմից ընդունված չլինող գծային զոքետների նշաններ։

Տեղեկատվությունները ձևավորված են մեկ միջուկի իրադարձային ցիկլի շուրջ։ `NetCore<D>`-ը պահպանում է մեկ շարժիչ և մեկ բուֆերային խմբեր, `Unbound<D>`-ը ներկայացնում է կարգավորված, բայց գրանցված չլինող զոքետ, `ToSockAddr`-ը գոյացնում է միայն թվային գտացեռներ՝ առանց տիրացանցի հարցումների։

## Կենսական հատկանիշներ

- Զերո ինքնափոխանցման գտացեռների գոյացում. `ToSockAddr`-ի `to_sock_addr`-ն և `first_sock_addr`-ը տեքստը ճիշտ տեղում գոյացնում է որպես `SocketAddr`, առանց տիրացանցի գոյացման։ `SingleAddrIter`-ը արդյունքը պահում է ստեքի `Option<SocketAddr>`-ում, `size_hint`-ը, `count`-ը և `ExactSizeIterator::len`-ը բոլորն արտածվում են այս մեկ ինքնափոխանցումից։ Ինքնափոխանցված են `str`-ը, `String`-ը, `SocketAddr`-ը, `SocketAddrV4`-ը, `SocketAddrV6`-ը, `(IpAddr, u16)`-ը, `(Ipv4Addr, u16)`-ը, `(Ipv6Addr, u16)`-ը, `([u8; 4], u16)`-ը, `([u8; 16], u16)`-ը, `(&str, u16)`-ը, `(String, u16)`-ը, `[SocketAddr; N]`-ը և `&T`-ը. անիրավունք տեքստի դեպքում վերադարձվում է `NetError::InvalidAddr`, իսկ ինքնափոխանցման բացակայության դեպքում՝ `NetError::EmptyAddr`։
- Ճիշտ բուֆերային խմբեր. `NetBufPool<D>`-ը երկու `OnceCell`-ով առանձնացնում է շարժիչի խնամքի խմբերը և տեղական arena խմբերը։ `NetBufPool::new`-ը և `NetCore::new`-ը ստեղծում են ինքնափոխանցված ճանճեր, բուֆերներ չեն նշանակում. `driver_pool`-ը առաջին կանչի ժամանակ խնդրում է `NetDriver::buf_pool_new`-ից, ձախողումը չի պահվում, հաջորդական կանչը վերաճանճում է. `local_pool`-ը առաջին կանչի ժամանակ ստեղծում է խմբերը `BufPool::with_cfg`-ով։ `alloc(size)`-ը ընտրում է `size`-ը կարողանալու ամենափոքր `SizeClass`-ը, `alloc_class(class)`-ը ուղղակիորեն ստանում է նշանակված չափի դասը։
- 1 Hz վերադարձի կանչ. Եթե տեղական խմբերի ստեղծման պահին արդեն մուտք է գործած `hio_exec::CoreContext`-ում, այն գրանցվում է որպես `ReclaimHook` `hio_exec::try_register_reclaim`-ի միջոցով, և կատարողի ամենական վերադարձի tick-ը հետո կանչում է `on_reclaim`-ը՝ ազատ arena-ն ազատելու համար։ `is_reclaim_registered`-ը հաղորդում է գրանցման արդյունքը. վերլուծության բացակայության դեպքում խմբերը մնում է անգրանցված, կարելի է խմբեր ստեղծել ծրագրի շարժմաննից առաջ։ `trim_idle_rss(now_ns)`-ը ձեռքով ակտիվացնում է նույն վերադարձի ցանցը, եթե խմբերն արդեն գոյություն ունի, չստեղծված խմբերը չեն ստեղծվում այդ պատճառով. `NetBufPool`-ի փլուզման դեպքում կանչը ջնջվում է։
- Գծային անհատուկ նշաններ. `Unbound<D>`-ը փաթաթվում է `NetDriver::UnboundSock`-ից, պահպանում է `Domain`-ը և `SockType`-ը, փոխանցվում է ինքնափոխանցման իմաստով թելերի միջև։ `adopt`-ը սպառում է նշանը և նպատակային միջուկում կանչում է `NetDriver::sock_adopt`-ը, ինչի շնորհիվ նույն ներշնչումը չի կարող գրանցվել երկու անգամ։ `SockOpt`-ը `SockCfg`-ի վերաճանճվող կառուցող է, ապահովում է `with_reuse_addr`-ը, `with_reuse_port`-ը, `with_reuse_addr_port`-ը, `with_nodelay`-ը, `with_snd_buf`-ը, `with_rcv_buf`-ը, `with_buf_size`-ը և `with_v6_only`-ը։ `NetCore<D>`-ը երկու `Rc`-ով ընդհանուրացնում է շարժիչը և խմբերը, `clone`-ը միայն մեծացնում է հղումների հաշվիչը։
- Ցածլի զուգահեռություն և թելերի չկայունություն. crate-ը, բացի `thiserror`-ից, կախված է միայն `hio_trait`-ից, `hio_buf`-ից և `hio_exec`-ից, չի կախված `hio_sync`-ից, `hio_dns`-ից կամ արհեստական crate-ից։ `NetBufPool`-ը `PhantomData<*mut ()>`-ով պահպանում է `!Send + !Sync`-ը, `NetCore<D>`-ը նույն սահմանափակումը արտահայտում է ներառյալ `Rc<NetBufPool<D>>`-ի միջոցով. թելերի միջև փոխանցվում է միայն `Unbound<D>`-ի իրավունքը։ Խմբերի ներսում դրամատիվը կազմվում է `Rc`-ով, `Cell`-ով և `RefCell`-ով, առանց ինքնափոխանցման արհեստականների և փակիչների։

## Մոդուլների կառուցվածք

- `src/lib.rs`. մոդուլների հայտարարություններ, crate մակարդակի փաստաթղթեր, ամենայն lint սահմանափակումներ և crate արմատի վերակենսացումներ։
- `src/error.rs`. `NetError`-ի ձախողման ճյուղեր, `Result<T>` կարճատեսություն և `std::io::Error`-ի փոխանցումներ։
- `src/addr.rs`. `ToSockAddr`, `SingleAddrIter` և բոլոր գտացեռների փոխանցումների ինքնափոխանցումներ։
- `src/pool.rs`. `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` և `DEFAULT_DRIVER_BUF_LEN`։
- `src/sock.rs`. `SockOpt`, `Unbound<D>` և `NetCore<D>`։
- `examples/net_base.rs`. գտացեռների գոյացման, ճիշտ բուֆերային խմբերի և անհատուկ զոքետների ամբողջական ցուցադրություն։

## Օգտագործման օրինակներ

Ցանցի լիարժեք կատարելի օրինակը համապատասխանում է `examples/net_base.rs`-ին.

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

## Տեղեկատվության հիմք

Ստանդարտ գրադարարանի `ToSocketAddrs`-ը տեքստը փոխանցում է տիրացանցի գոյացման, կարող է ինքնափոխանցել, կարող է փակել, և թվային գոյացումը ու անունների գոյացումը կապում է մեկ ուղիով։ `hio_net`-ը ստանում է միայն թվային գտացեռներ. տեքստը ճիշտ տեղում փոխանցվում է `SocketAddr::parse`-ին, տիրացանցի համատեքստը թողնվում է վերին մակարդակի `hio_dns`-ին։ `ToSockAddr`-ը trait-ով միավորում է տեքստը, `SocketAddr`-ը, գտացեռ-պորտի քանցիներն ու ճյուղերը ինքնափոխանցումներ, արհեստական կոդը չի պետք իմանալ, որ ինքնափոխանցում է տրված. `SingleAddrIter`-ը թույլ է տալիս մեկ արդյունքը վերադարձնել իտերատորի ձևով, առանց փաթաթելու կամ `Vec` ինքնափոխանցելու։

Բուֆերային խմբերի ընտրությունը կախված է նրանից, թե հարմարումը իսկապես օգտագործում է խնամքից ընդունում։ Պարզ զոքետներից միայն փոխանցվող և ընդունվող ծրագրերը չեն անհրաժեշտ շարժիչի խմբեր, հարուստ արհեստական գոյացում անող ծրագրերը չեն անհրաժեշտ մեծ arena։ Երկու `OnceCell`-ը ստեղծման պահը հետաձգում է առաջին միջնորդի ժամանակ, `NetBufPool::new`-ը ինքնին չի ստեղծում խոստումանի ինքնափոխանցում, `NetCore::new`-ը միայն ընդհանուր նշանի համար ինքնափոխանցում է մեկ `Rc`. `driver_pool`-ի ձախողման արդյունքը չի գրվում ճանճում, մեկ անհաստատ թույլատրություն չի հանգեցնում խմբերի մշտական անօգտակարությանը։ Շարժիչի խմբերը ցանկալայինը ինքնափոխանցում է որոշակի բլոկների թվով, տեղական խմբերը չափի դասերով arena քարտեզագրում են, երկուսի նպատակները տարբեր են, հետևաբար չեն խանգարում իրար։

Arena-ն թափանցումների ցանցի ժամանակ ընդլայնվում է, իսկ ցանցի ավարտից հետո ազատ բլոկները միտք է գործում քարտեզագրված էջերը։ Յուրաքանչյուր միջուկն արդեն ունի կատարողի վերադարձի tick, խմբերը պետք է միայն գրանցվի որպես `ReclaimHook`, ժամացույցի կամ հետտալ թելի անհրաժեշտություն չկա. մեկ վայրկյանի մանրամասնությունը բավարար է ազատ հիշողության վերադարձի համար, չի հանգեցնում վերադարձի ինքնին ճնշմանը։ Վերադարձը կապված է կատարողի հետ, ոչ թե խմբերի հետ. ազատ որոշումն ունի մեկնակի ժամանակի աղբյուր, խմբերը ինքնին չեն պետք պահել ժամացույց, չեն պետք ենթադրել, որ գտնվում են մեկ շարժվող ցիկլում։

Զոքետի ներշնչումը կարող է գրանցվել միայն մեկ անգամ, `Unbound`-ը սպառողական `adopt`-ով այս սահմանափակումը գրում է տիպերի համակարգ. նշանը փոխանցվում է ինքնափոխանցման իմաստով, ընդունումից հետո բնօրինակ արժեքը չի գոյություն ունենում։ Խմբերի դրամատիվը պատկանում է մեկ միջուկի, `NetBufPool`-ի `!Send + !Sync`-ը թելերի միջև ընդհանուրացումը վերածում է հավաքման սխալի. միջուկների միջև փոխանցվում է միայն `Unbound`-ը, որի պահված բնօրինակ նշանը `Send` է։ Այսպես անհրաժեշտ չեն ինքնափոխանցման հաշվիչներ կամ փակիչներ, ճիշտությունը երաշխավորվում է իրավունքով, ոչ թե կայունացման հարմարավորությամբ։
