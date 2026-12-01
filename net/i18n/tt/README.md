[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio челтәр стегының уртак нигезе. Ул төрле тапшыру аркаларында уртак кулланыла торган өлешләрне бер катламга җыя: адрес либралларын урында аңлау, чәк буенча әкреннән иҗат ителгән буфер пулы, сокет опцияләре төзүчесе, һәм әлегә бер чәк тә кабул итмәгән сызыклы сокет кулланмасы.

Интерфейсләр бер чәк вакыйка дошкычы тирәсендә төзелгән. `NetCore<D>` бер драйвер һәм бер буфер пулын тотый, `Unbound<D>` көйләнгән, ләкин теркәлмәгән сокетны аңлата, `ToSockAddr` санлы адресларны гына аңлый, домен исеме эзләве ясамый.

## Нигези үзенчәлекләр

- Нөлдән бүленмә адрес аңлау: `ToSockAddr`-ның `to_sock_addr` һәм `first_sock_addr` матбугатны урында `SocketAddr` итеп аңлый, домен аңламавы ясамый. `SingleAddrIter` нәтиҗәне стаканның `Option<SocketAddr>` урынында саклый, `size_hint`, `count` һәм `ExactSizeIterator::len` — барысы да бер фält итеп чыгарыла. `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` һәм `&T` өчен ясалган; матбугат дөрес булмаса `NetError::InvalidAddr` кайтыра, чыганак буш булса `NetError::EmptyAddr` кайтыра.
- Әкреннән буфер пулы: `NetBufPool<D>` ике `OnceCell` аша драйвер пулын һәм урынындагы арена пулын аерым саклый. `NetBufPool::new` һәм `NetCore::new` буш урыннар гына ясап, буфер бүленмә ясамый; `driver_pool` беренче чакыруда гына `NetDriver::buf_pool_new` аша сорау бирә, уңай булмаса кэшләми, икенче чакыруда яңадан тырыша; `local_pool` беренче чакыруда гына `BufPool::with_cfg` аша пул ясый. `alloc(size)` `size` тәэмин итә ала торган иң кечкенә `SizeClass` сайлый, `alloc_class(class)` билгеләнгән зурлыкны турыдан-туры ала.
- 1 Hz кире алу хуке: урынындагы пул иҗат ителгәндә, әгәр ул инде `hio_exec::CoreContext`-та булса, `hio_exec::try_register_reclaim` аша `ReclaimHook` итеп теркәлә, дошкычның һәр секундлыгы кире алу тике `on_reclaim` чакырып буш ареналарны ирекле итә. `is_reclaim_registered` теркәлү нәтиҗәсен хәбәр итә; контекстка кермәгәндә пул теркәлмәгән кала, ишле дошкычтан алда пулны алдыннан ясап була. `trim_idle_rss(now_ns)` пул бар булганда шул ук кире алу процессын кулдан чакыра, иҗат ителмәгән пул шуңа күрә иҗат ителми; `NetBufPool` юкка чыкканда хук кире алына.
- Сызыклы бәйлеми булмаган кулланма: `Unbound<D>` `NetDriver::UnboundSock`-ны корыта, `Domain` һәм `SockType` саклый, кыйммәт буларак чәкләр аша күчә. `adopt` кулланманы үзләштерә һәм максат чәгендә `NetDriver::sock_adopt` чакыра, шуңа күрә бер үк тасвирлама ике тапкыр теркәлә алмый. `SockOpt` — `SockCfg` өчен күчерелә торган төзүче, `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` һәм `with_v6_only` бирә. `NetCore<D>` ике `Rc` аша драйвер һәм пулны уртак кыла, `clone` бары тик чыгарыу санын арттыра.
- Төп бәйләнешсезлек һәм чәк бәйләнешсезлеге: crate `thiserror`-дан тыш бары тик `hio_trait`, `hio_buf` һәм `hio_exec`-ка таяна, `hio_sync`, `hio_dns` яки протокол crate-ларына таянмый. `NetBufPool` `PhantomData<*mut ()>` аша `!Send + !Sync` калдыра, `NetCore<D>` аның эчендәге `Rc<NetBufPool<D>>` аша шул ук чикләнешне мирас итә; чәкләр аша бары тик `Unbound<D>` үзлеген күчерәләр. Пул эчендәге халәт `Rc`, `Cell` һәм `RefCell` аша оештырыла, атомлы инструкцияләр яки килләр юк.

## Модуль оешмасы

- `src/lib.rs`: модуль аңлатмалары, crate дәрәҗәсендәге документация, гомуми lint чикләүләре һәм crate тамыр чыгармалары.
- `src/error.rs`: `NetError` үрлелек тармаклары, `Result<T>` псевдонимы һәм `std::io::Error`-га әйләнергә.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` һәм барлык адрес чыганакларының үтәлүе.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` һәм `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` һәм `NetCore<D>`.
- `examples/net_base.rs`: адрес аңлау, әкреннән буфер пулы һәм бәйлеми булмаган сокетларның тулы дэмоны.

## Куллану мисаллары

Түбәндәге тулы эшкә китерелә алучы мисал `examples/net_base.rs`-ка туры килә:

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

## Дизайн фонлары

Стандарт китапханәнең `ToSocketAddrs` матбугатны домен аңлауга бирә, бүлү мөмкин, блокташу мөмкин, һәм санлы аңлауны исем аңлау белән бер юлга бәйли. `hio_net` бары тик санлы адресларга җаваплы: матбугат урында `SocketAddr::parse`-ка бирелә, домен исемнәре өсте тәвәләнгән `hio_dns`-ка калдырыла. `ToSockAddr` trait аша матбугат, `SocketAddr`, адрес һәм порт кортыны, һәм массивлар кебек чыганакларны берләштерә, протокод коды чакыручы нинди биргәнен айырмауны таләп итми; `SingleAddrIter` бер нәтиҗәне итератор формасында кайтарырга мөмкинлек бирә, туптамалаштыру яки `Vec` бүлү таләп итмичә.

Буфер пулын сайлау тотынычлар чыннан да идаралы кабул ишләнгәненә бәйле. Адәти сокетлар гына җибәрү-алучы программаларга драйвер пулы киресез, аз гына протокол аңлавы ясаучы программаларга да зур ареналар киресез. Ике `OnceCell` иҗат вакытын беренче буынуга чикли, `NetBufPool::new` үзе җир бүленмә ясамый, `NetCore::new` уртак кулланма өчен бер `Rc` гына бүләнә; `driver_pool` үрлелек нәтиҗәсе урынга язылмый, бер вакытлы хаталык пулны мәңге эшләмәскә әйләнергә иртәрәк булмас өчен. Драйвер пулы арка фиксән блок саны буенча бүләнә, урынындагы пул зурлык класслары буенча аренага тапкырлана, икесе төрле максатлы, шуңа күрә бер-берсен чакырмай.

Арена киләшлек вакытында киңәя, киләшлек тәмамланганнан соң буш блоклар һаман карталарны тутыра. Үз чәгендә дошкычның кире алу тике бар, пул бары тик `ReclaimHook` итеп теркәлүе кирәк, үз сааты яки фоны чәге юк; бер секунд дәрәҗәсе буш җирне кире алырга җитә, һәм кире алу үзе йокы булып ясамый. Кире алу дошкычка, пулга түгел тотыла: бушлыкны аныклау бердәнбер сааттан алына, пул үзе саат тотырга мәҗбүр түгел, һәм үзе кайсы да булса эшләүче дошкычта икәнен фараз итми.

Сокет тасвирламасы бары тик бер тапкыр теркәлә ала, `Unbound` үзлек килгереюче `adopt` аша бу чикләнешне тип системасына яза: кулланма кыйммәт буларак тапшырыла, кабыл ителгәннән соң баштагы кыйммәт аралмый. Пул халәте бер чәккә карый, `NetBufPool`-ның `!Send + !Sync` чәкләр аша уртаклауны төпкәлеш хатасына әйләндерә; чәкләр аша бары тик `Unbound` күчерелә, аның тоткан баштагы кулланмасы `Send`. Шуңа атомлы санагыч яки килләр киресез, дөреслек үзлек бәйләнеше белән, бәйләнеш прымәләре белән тәэмин ителә.
