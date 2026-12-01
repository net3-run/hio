[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio sare-stalkako oinarri orokorra. Trasmisuio-atzeko guztien artean partekatutako zatiak maila berean jartzen ditu: helbide-literalen tokiko lerrota, nukleo bakoitzeko atzeratuta sortutako bufere-tokia, socket aukera-egileak, eta nukleorik onartu ez dituen lineal socket eskainiak.

Interfazeak nukleo baten ziklo-gertaera baten inguruan diseinatuta daude. `NetCore<D>` kontrolatzaile bat eta bufere-toki bat ditu, `Unbound<D>` konfiguratua baina ezregistroztatutako socket bat adierazten du, eta `ToSockAddr` zenbaki-helbideak soilik lerratzen ditu, domeinu-bilaketa egin gabe.

## Ezaugarri nagusiak

- Zenbaki-helbiden lerrota banakarpenik gabe: `ToSockAddr`-ren `to_sock_addr` eta `first_sock_addr` testua tokiko `SocketAddr` gisa lerratzen dute, domeinu-lerrota egin gabe. `SingleAddrIter` emaitza stackeko `Option<SocketAddr>` batean gordetzen du, eta `size_hint`, `count` eta `ExactSizeIterator::len` denak eremu horretik eratorri dira. `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` eta `&T`-rako inplementazioak daude; testu baliogabeak `NetError::InvalidAddr` itzultzen du, iturria hutsa bada `NetError::EmptyAddr`.
- Atzeratutako bufere-tokia: `NetBufPool<D>` bi `OnceCell` erabiltzen ditu kontrolatzailearen tokiko tokia eta tokiko arena-tokia bereizi eta gordetzeko. `NetBufPool::new` eta `NetCore::new` huts slotak soilik sortzen dituzte, buferek ez; `driver_pool` lehen deialdian `NetDriver::buf_pool_new`-eri eskatu orduan, porrota ez da kaxetuan gordetzen, hurrengo deialdian berriro saiakera egiten du; `local_pool` lehen deialdian `BufPool::with_cfg`-rek tokia sortzen du. `alloc(size)` `size` kontena dezakeen txiki `SizeClass` aukeratu egiten du, eta `alloc_class(class)` zuzenean emandako tamaina-klasea hartzen du.
- 1 Hz berreskuratzeko kanka: tokiko tokiak sortzean `hio_exec::CoreContext`-an sartu bada, `hio_exec::try_register_reclaim` bidez `ReclaimHook` gisa erregistratzen da, eta exekutzailearen segundoko berreskuratze-tick-ek `on_reclaim` deitu eta hutsaren arena askatzen du. `is_reclaim_registered` erregistro-emaitza jakinarazten du; testuingurua ez badu sartu, tokia erregistratu gabe geratzen da, abiadura-zikloa abiarazi aurretok tokiak sor daitezke. `trim_idle_rss(now_ns)` tokia badagoenean bereskuratze-prozesu bera eskuiztatik abiarazten du, sortu gabeko tokiak ez dira horregatik sortzen; `NetBufPool`-en desgarrailek kanak ezabatzen du.
- Lineal lotu gabeko eskainiak: `Unbound<D>`-k `NetDriver::UnboundSock` bultzkatu egiten du, `Domain` eta `SockType` gordetzen ditu, balioz hiri-hiri mugitzen du. `adopt` eskainia kontsumitzen du eta helburu nukleoan `NetDriver::sock_adopt` deitzen du, beraz deskribatzaile bera ezin da birrregistratu. `SockOpt` `SockCfg`-ren kopia-daitekeko egilea da, eta `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` eta `with_v6_only` eskaintzen ditu. `NetCore<D>` bi `Rc` erabiltzen ditu kontrolatzailea eta tokia partekatuz, `clone`-k erreferentzia-zenbaketa handitzen du soilik.
- Koplotu txikia eta hiri-hiri sinkronizaziorik gabe: crate-ak `thiserror`-tik gainera `hio_trait`, `hio_buf` eta `hio_exec`-ra soilik menperatzen du, `hio_sync`, `hio_dns` edo protokolo crate-rik ez. `NetBufPool`-k `PhantomData<*mut ()>` erabiltzen du `!Send + !Sync` mantentzeko, eta `NetCore<D>`-k bertako `Rc<NetBufPool<D>>` bidez murrizketa bera jasotzen du; hiri-hiri mugimendua `Unbound<D>` jabetza mugitu soilik da. Tokiko egoera `Rc`, `Cell` eta `RefCell` antolatzen dute, atomiko agindurik ez eta segururik ez.

## Modulu-egitura

- `src/lib.rs`: modulu-deklarazioak, crate-mailako dokumentazioa, globall lint murrizketa eta crate erroren berriro esportak.
- `src/error.rs`: `NetError`-ren porrota adarreak, `Result<T>` aliasa eta `std::io::Error`-ra bihurketa.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` eta helbide-iturri guztien inplementazioak.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` eta `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` eta `NetCore<D>`.
- `examples/net_base.rs`: helbide-lerrota, atzeratutako bufere-tokia eta lotu gabeko socketen adibide osatu bat.

## Erabilera-adibidea

Hona hemen `examples/net_base.rs`-ekin bat datorren adibide osatu eta egin daitekeena:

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

## Diseinu-oinarrizko testuingurua

Standar liburutegiko `ToSocketAddrs` testua domeinu-lerrotari ematen dio, banakarpenak egin ditzake, blokeatu egin dezake, eta zenbaki-lerrota izen-lerrorekin bide berean lotzen du. `hio_net` zenbaki-helbideak soilik betetzen ditu: testua tokiko `SocketAddr::parse`-ri ematen zaio, domeinu-kateak goiko mailako `hio_dns`-ri utzita. `ToSockAddr` trait-ak testua, `SocketAddr`, helbide-portu tupluak eta matrizeak bezalako iturriak batzen ditu, protokolo-kodera deitzen dena zein motakoa den bereizitu beharrik ez du; `SingleAddrIter` emaitza bakarra iteratzaile moduan itzultzeko aukera ematen du, kaxan sartze edo `Vec` banakarpenik gabe.

Bufere-tokiaren aukerak konektioek erabat jasangarri jasotzen duten ala ez ardatzen du. Socket arruntak bidaltzen eta jasotzen dituzten programen ez dute kontrolatzaile-tokia behar, eta protokolo-lerrota txikiak egiten dituztenek ere ez dute arena handiak behar. Bi `OnceCell`-ek sortze-unea lehen erabilera-ra atzeratzen dute, `NetBufPool::new`-k berberik ez du banakarpenik sortzen, eta `NetCore::new`-k partekatutako eskaini baterako `Rc` bat soilik banatzen du; `driver_pool`-ren porrota ez da slotera idazten, aldi bereko akats batek tokia etengabe erabilgarri ez ezartzeko. Kontrolatzaile-tokia atzekoak bloke finkoetan banatzen du, eta tokiko tokia tamaina-klausetara arena maletzen du; biek helburu desberdinak dituzte, beraz elkarren eragiten ez dute.

Arena traffic-pikartu batean handitzen da, pikartua amaitu ondoren hutsak blokeak oraindik orri-mapatuta daude. Nukleo bakoitzak exekutzailearen berreskuratze-tick-a du, tokia soilik `ReclaimHook` gisa erregistratu behar da, kronometro berezia edo atzeko hiri-beharkik ez; segundoko granularitatea hutsaren memori-a berreskuratzera nahikoa da, eta berreskuratzeak bera ez da karga bihurtzen. Berreskuratzea exekutzaileari lotzen zaio, tokiar ez: hutsaren xedapena erloju-iturri batzua du, eta tokia bera ez du kronometerik behar, ez du bere burua ziklo martxan dagoelako suposatzen behar.

Socket deskribatzailea behin soilik erregistratu daiteke, `Unbound`-k kontsumo-estilo `adopt`-rek murrizketa hori sistematikara idazten du: eskainia balioz pasatzen da, onartu ondoren balio jatorria ez da geratzen. Tokiko egoera nukleo batera dagokio, `NetBufPool`-en `!Send + !Sync` hiri-hiri partekatzea konpilazio-akatsa bihurtzen du; nukleo-hiriko mugimendua `Unbound` soilik da, eta jasangarri duen jatorrizko eskainia `Send` da. Horrela atomiko-zenbaketa edo segururik beharrik ez, zuzentasuna jabetzak eta sinkronizazio-primitibek ez dakar.
