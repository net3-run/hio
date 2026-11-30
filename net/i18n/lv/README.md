[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio tīkla steka kopīgā pamatne. Tas visos transports apakšslāņos kopīgo komponentu izvieto vienā līmenī: adreses literālu vietejā izvirzīšana, kodolam atlikti veidojami buferu pulki, ligzdas opciju konstruktors un lineāri ligzdas rokturi, kurus vēl neviena kodola nav pārņēmuši.

Saskarne ir izstrādota ap vienkodola notikumu ciklu. `NetCore<D>` satur vienu dzinīti un vienu buferu pulku, `Unbound<D>` apzīmē iestatītu, bet vēl neregistrētu ligzdu, `ToSockAddr` izvirza tikai skaitliskās adreses, neveidojot domēna vārdu meklēšanu.

## Pamatīpašības

- Nulles alokācijas adreses izvirzīšana: `ToSockAddr` metodes `to_sock_addr` un `first_sock_addr` vietejā pārvērš tekstu par `SocketAddr`, neveidojot domēna vārdu izvirzīšanu. `SingleAddrIter` saglabā rezultātu uz steka esošajā `Option<SocketAddr>` laukā; `size_hint`, `count` un `ExactSizeIterator::len` tiek izvesti no šī viena lauka. Implementēts `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` un `&T`; nederīgs teksts dod `NetError::InvalidAddr`, tukšs avots dod `NetError::EmptyAddr`.
- Atliktā buferu pulka: `NetBufPool<D>` ar diviem `OnceCell` atsevišķi saglabā dzinīti vadošo pulku un vietējo arena pulku. `NetBufPool::new` un `NetCore::new` tikai izveido tukšas vietas, nepiešķīruši buferi; `driver_pool` pirmreizējā izsaukumā pieprasa no `NetDriver::buf_pool_new`, kļūdas gadījumā nesaglabā kešos, un nākamajā izsaukumā mēģina vēlreiz; `local_pool` pirmreizējā izsaukumā izveido pulku ar `BufPool::with_cfg`. `alloc(size)` izvēla mazākais `SizeClass`, kas ietilpina `size`; `alloc_class(class)` tieši ņem norādīto lielumklassu.
- 1 Hz atgūšanas atplete: vietējais pulks, ja tā izveides brīdī jau atradies `hio_exec::CoreContext`, reģistrējas kā `ReclaimHook` caur `hio_exec::try_register_reclaim`, un izpildītāja sekundes atgūšanas tiklens pēc tam izsauc `on_reclaim`, lai atbrīvotu brīvo arena. `is_reclaim_registered` ziņo reģistrācijas rezultātu; ja nav iekš konteksta, pulks paliek neregistrēts, un var izveidot pulku pirms starta cikla. `trim_idle_rss(now_ns)` manuāli izpilda to pašu atgūšanas plūsmu, ja pulks jau pastāv; nepateikts pulks netiek izveidots; `NetBufPool` iznīcināšanas laikā atplete tiek noņemta.
- Lineārs nesaistīts rokturis: `Unbound<D>` ietin `NetDriver::UnboundSock`, saglabā `Domain` un `SockType`, pārvietojams pa pavedieniem pēc vērtības. `adopt` patērē rokturi un mērķa kodolā izsauk `NetDriver::sock_adopt`, tāpēc tā pats aprakstītājs nevar tikt reģistrēts divreiz. `SockOpt` ir `SockCfg` kopējais konstruktors, kas sniedz `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` un `with_v6_only`. `NetCore<D>` ar diviem `Rc` koplieto dzinīti un pulku; `clone` tikai palielina atsaucēs skaitītāju.
- Zema saistošanās un bez pavedienu sinhronizācijas: krate, izņemot `thiserror`, ir atkarīga tikai no `hio_trait`, `hio_buf` un `hio_exec`, nevis no `hio_sync`, `hio_dns` vai protokola krates. `NetBufPool` ar `PhantomData<*mut ()>` saglabā `!Send + !Sync`; `NetCore<D>` caur `Rc<NetBufPool<D>>` manto to pašu ierobežojumu. Starppavedienu pārvieto tikai `Unbound<D>` īpašums. Pulkā esošais stāvoklis ir organizēts ar `Rc`, `Cell` un `RefCell`, bez atomārām komandām un slēdzēm.

## Moduļu struktūra

- `src/lib.rs`: moduļu deklarācijas, krates līmeņa dokumentācija, globālie lint ierobežojumi un krates saknes pārizvirzīšana.
- `src/error.rs`: `NetError` kļūdu zarus, `Result<T>` pseidonīmi un pārvēršana uz `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` un visas adreses avotu implementācijas.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` un `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` un `NetCore<D>`.
- `examples/net_base.rs`: adreses izvirzīšanas, atliktā buferu pulkā un nesaistītas ligzdas pilns demonstrējums.

## Lietošanas piemērs

Šis pilns izpildāms piemērs atbilst `examples/net_base.rs`:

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

## Projektēšanas pamatojums

Standartbibliotēkas `ToSocketAddrs` nodod tekstu domēna vārdu izvirzīšanai, kas var piešķirt un bloķēt, un saista skaitlisko izvirzīšanu ar vārda izvirzīšanu vienā ceļā. `hio_net` uzņemas tikai skaitliskās adreses: tekstu vietejā nodod `SocketAddr::parse`, bet domēna vārda virknes atstāj augstāka līmeņa `hio_dns`. `ToSockAddr` ar trait vienoto tekstu, `SocketAddr`, adreses un porta pārus un masīvu avotus — protokola kods nav jāšķiro, kādu avotu izsaukums dod; `SingleAddrIter` ļauj vienu rezultātu atgriezt arī kā iteratoru, neiespējojot iepakojumu vai `Vec` piešķiršanu.

Buferu pulkas izvēle ir atkarīga no tā, vai savienojums patiešām izmanto vadošo saņemšanu. Programma, kas tikai nosūta un saņem parastas ligzdas, nepieciešams dzinīti pulks, un programma, kas veic tikai mazām protokola analīzēm, nepieciešama liela arena. Divi `OnceCell` atliek izveidošanas laiku līdz pirmajai aizpumpēšanai; `NetBufPool::new` pats nerada kaudes piešķiršanu, `NetCore::new` tikai koplietošanai rokturim piešķir vienu `Rc`; `driver_pool` kļūdu rezultātu nesaglabā vietā, lai viena pagaidu kļūda nepadara pulku pastāvīgi nederīgu. Dzinīti pulks backend piešķir ar fiksētu bloku skaitu, vietējais pulks kartē arena pēc lielumklassa — abu mērķi atšķiras, tāpēc tie nav savstarpēji izsaukami.

Arena paplašinās plūsmas plūsuma laikā, bet pēc plūnuma beigām brīvie bloki joprojām aiztur kartēšanas lapas. Katram kodolam jau ir izpildītāja atgūšanas tiklens, pulkam tikai jāreģistrējas kā `ReclaimHook`, nav nepieciešams savs laika mērs vai fona pavediens; sekundes precizitāte ir pietiekama brīvas atmiņas atgūšanai, un atgūšana pati nekļūst par brīdi. Atgūšana pielaista izpildītājam, nevis pulkam: brīvības noteikšanai ir vienots laika avots, pulkam nav jātur laika mērs, un nav jāpieņem, ka tas atrodas kādā darbojošā ciklā.

Ligzdas aprakstītājs var tikt reģistrēts tikai vienu reizi; `Unbound` ar patēra tipa `adopt` ievieto šo ierobežojumu tipu sistēmā: rokturis tiek nodots pēc vērtības, un pēc pārņemšanas sākotnējā vērtība vairs neeksistē. Pulkā stāvoklis pieder viena kodolam; `NetBufPool` `!Send + !Sync` pārvērš starppavedienu koplietošanu par kompilācijas kļūdu. Starpkodolu pārvieto tikai `Unbound`, kura iekšējais sākotnējais rokturis ir `Send`. Nav nepieciešama atomāra skaitītāja vai slēdzes — pareizību garantē īpašums, nevis sinhronizācijas primitīvi.
