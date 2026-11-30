[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio tinklinio staklo bendroji pamata. Ji visoms perdavimo galams bendras dalis išdėsto į tą patį lygmenį: adreso literalių vietoje atliekamas aiškinimas, buferių base vėluotai sukuriamas pagal branduolį, pado parinkčių konstruotojas ir tiesinio pado ženkliukas, dar neprijungtas jokiam branduoliui.

Intefasas projektuotas aplink vienbranduolį įvykių ciklą. `NetCore<D>` laiko vieną variklį ir vieną buferių base, `Unbound<D>` reiškia sukonfigūruotą, bet neužregistruotą padą, `ToSockAddr` aiškina tik skaitmeninius adresus, nevykdo domeno užklausų.

## Pagrindinės savybės

- Nulinio priskyrimo adreso aiškinimas: `ToSockAddr` metodai `to_sock_addr` ir `first_sock_addr` tiesiogiai aiškina tekstą į `SocketAddr`, nevykdo domeno aiškinimo. `SingleAddrIter` rezultatą saugo stative esančiame `Option<SocketAddr>` lauke, `size_hint`, `count` ir `ExactSizeIterator::len` išvedami iš to vieno lauko. Įgyvendinta `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` ir `&T`; neteisingas tekstas grąžina `NetError::InvalidAddr`, tuščias šaltinis grąžina `NetError::EmptyAddr`.
- Vėluotas buferių base: `NetBufPool<D>` du `OnceCell` atskirai saugo variklio valdomą base ir vietinę arenos base. `NetBufPool::new` ir `NetCore::new` sukuria tik tuščias vietas, nepriskiria buferių; `driver_pool` pirmą kartą kreipiasi į `NetDriver::buf_pool_new`, nesėkmė nekšuojama, kitas šaukimas bando iš naujo; `local_pool` pirmą kartą sukuriamas per `BufPool::with_cfg`. `alloc(size)` pasirenka mažiausią `SizeClass`, talpinantį `size`, `alloc_class(class)` tiesiog paima nurodytą dydžio klasę.
- 1 Hz atkūrimo kabė: sukūrus vietinę base, jei jau įstota į `hio_exec::CoreContext`, ji per `hio_exec::try_register_reclaim` registruojama kaip `ReclaimHook`, vykdymo aparato kas sekundės atkūrimo tikas vėliau šaukia `on_reclaim` laisvai arenai atleisti. `is_reclaim_registered` praneša registracijos rezultatą; nesant konteksto base lieka neregistruota, base galima sukurti prieš paleidimo ciklą. `trim_idle_rss(now_ns)` rankiniu būdu suaktyvina tą patį atkūrimo procesą, kai base jau egzistuoja; nesukurta base dėl to nesusikurs; `NetBufPool` destruktyvo metu kabė atregistruojama.
- Tiesinis neprijungtas ženkliukas: `Unbound<D>` apgaubia `NetDriver::UnboundSock`, saugo `Domain` ir `SockType`, pernešamas per gyslės pagal reikšmę. `adopt` suvartoja ženkliuką ir tiksliniame branduolyje šaukia `NetDriver::sock_adopt`, todėl tas pats deskriptorius negali būti registruotas du kartus. `SockOpt` yra `SockCfg` kopijuojamas konstruktorius, teikiantis `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` ir `with_v6_only`. `NetCore<D>` dviem `Rc` bendrina variklį ir base, `clone` tik didina nuorodų skaitiklį.
- Mažas sujungimas ir be gyslių sinchronizavimo: crate be `thiserror` priklauso tik nuo `hio_trait`, `hio_buf` ir `hio_exec`, nepriklauso nuo `hio_sync`, `hio_dns` ar protokolo crate. `NetBufPool` su `PhantomData<*mut ()>` išlaiko `!Send + !Sync`, `NetCore<D>` per jos vidinį `Rc<NetBufPool<D>>` paveldi tą patį apribojimą; per gyslės tik perkeliamas `Unbound<D>` nuosavybė. Base būsena organizuojama per `Rc`, `Cell` ir `RefCell`, be atominių įsakymų ir raktų.

## Modulių struktūra

- `src/lib.rs`: modulių deklaracijos, crate lygio dokumentacija, globalūs tikrinimo apribojimai ir crate šaknies perkraipymai.
- `src/error.rs`: `NetError` klaidos šakos, `Result<T>` alias ir konversija į `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` ir visų adreso šaltinių įgyvendinimai.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` ir `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` ir `NetCore<D>`.
- `examples/net_base.rs`: pilnas demonstravimas adreso aiškinimo, vėluotos buferių base ir neprijungto pado.

## Naudojimo pavyzdys

Žemiau pateiktas pilnas veikiantis pavyzdys atitinka `examples/net_base.rs`:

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

## Projektavimo kontekstas

Standartinės bibliotekos `ToSocketAddrs` tekstą perduoda domeno aiškinimui, tai gali priskirti, gali užstrigti, ir sujungia skaitmeninį aiškinimą su vardų aiškinimu tame pačiame kelyje. `hio_net` tvarko tik skaitmeninius adresus: tekstas tiesiogiai perduodamas `SocketAddr::parse`, domeno eilutės paliekamos aukštesnio lygio `hio_dns`. `ToSockAddr` per trait unifikuoja tekstą, `SocketAddr`, adresų ir prievadų poras bei masyvus ir kitus šaltinius, protokolo kodas nereikalauja skirioti, kurį šaltinį davė šaukiantis; `SingleAddrIter` leidžia vieną rezultatą grąžinti itikliausioje formoje, be dėžio ar `Vec` priskyrimo.

Buferių base pasirinkimas priklauso nuo to, ar ryšys iš tikrųjų naudoja valdomą priėmimą. Programos, siunčiančios ir gaunančios tik per paprastus padus, neturi variklio base reikalo, o programos, atliekančios tik nedidelį protokolo aiškinimą, nereikia ir didelės arenos. Dvi `OnceCell` sukūrimo laiką atideda iki pirmojo skolinio, `NetBufPool::new` pats sukelia ne stotelės priskyrimo, `NetCore::new` priskiria tik vieną `Rc` bendram ženkliukui; `driver_pool` nesėkmingas rezultatas neįrašomas į vietą, kad vienas laikinas klaida neatimtų base amžinai. Variklio base backendas priskiria pagal fiksuotą blokų skaičių, vietinė base atvaizduoja areną pagal dydžio klases, jų paskirtys skiriasi, todėl viena kitos nesukelia.

Arena plečiasi srauto smūgio metu, o smūgiui pasibaigus laisvi blokinukai vis dar užima atvaizduotus puslapius. Kiekvienas branduolys turi vykdytojo atkūrimo tiką, base tereikia registruotis kaip `ReclaimHook`, nereikia savo laiko arba fone veikiančios gyslos; sekundės granuliavimas pakanka laisvai atmintinai atkurti, ir pats atkūrimas nebūna našta. Atkūrimas kabama ant vykdytojo, o ne ant base: laisvumo nustatymas turi vieną laiko šaltinį, pati base neturi turėti laiko ir neturi priimti, kad yra veikiančiame cikle.

Padų deskriptorius gali būti registruotas tik vieną kartą; `Unbound` per vartojamąjį `adopt` šį apribojimą įrašo į tipų sistemą: ženkliukas perduodamas pagal reikšmę, paimus – pradinė reikšmė nebebūna. Base būsena priklauso vienam branduoliui; `NetBufPool` `!Send + !Sync` paversia per gyslių bendrinimą kompiliavimo klaida; per branduolius tik perkeliamas `Unbound`, jo laikomas pirminis ženkliukas yra `Send`. Taip nereikia jokių atominių skaitiklių ar raktų – teisingumą garantuoja nuosavybė, o ne sinchronizavimo pirminiai dalykai.
