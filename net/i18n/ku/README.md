[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Bingeha giştî ya nêrîna torê ya hio. Ew beşên hevpar ên hemû pelên veguhastinê li heman rêzê dihêle: analîza cihî ya nûnerên adresa, çêkirina derbasî ya havûza buferan li gorî her core, çêkererê vebijarkên socket, û destpêkên socketê xêzikî ku hîn ji hêrî core nehatin girtin.

Rûkar li dora xula bûyerê ya core-î yek hatî sêwirandin. `NetCore<D>` yek driver û yek havûza buferan hildigire, `Unbound<D>` socketekî veavakirî lê neqeydkirî nîşan dide, `ToSockAddr` tenê adresa hejmarî analîz dike, pirsên navê dêmê nake.

## Taybetmendiyên bingehîn

- Analîza adresa bi bê-allokasyonê: `to_sock_addr` û `first_sock_addr` yên `ToSockAddr` metnê cihî wekî `SocketAddr` analîz dikin, analîza navê dêmê nake. `SingleAddrIter` encamê di `Option<SocketAddr>` li ser stêkê de dihêle, `size_hint`, `count` û `ExactSizeIterator::len` hemû ji vê qata yek derdikevin. `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` û `&T` hatine domandin; heger metn bêçare be `NetError::InvalidAddr` vedigere, heger çavkanî vala be `NetError::EmptyAddr` vedigere.
- Havûza buferan a derbasî: `NetBufPool<D>` du `OnceCell` bikar tîne da ku havûza birêvebirî ya driver û havûza arena ya herêmî cuda bihêle. `NetBufPool::new` û `NetCore::new` tenê cihên vala çêdikin, bufer namînin; `driver_pool` tenê di bîrîna yekem de ji `NetDriver::buf_pool_new` daxwaz dike, bi şikestinê cache nake, di bîrîna paşîn de dîsa dicihazir e; `local_pool` tenê di bîrîna yekem de bi `BufPool::with_cfg` havuzê çêdike. `alloc(size)` `SizeClass`ê herî biçûk ê ku `size` dihewîne hilbijêre, `alloc_class(class)` rasterast qata mezinahiyê ya diyarkirî digire.
- Kêliya vegerandina 1 Hz: Heger havûza herêmî dema çêkirinê di nav `hio_exec::CoreContext` de bête, ew bi `hio_exec::try_register_reclaim` wekî `ReclaimHook` diqeyde, ticka vegerandina her çirkeyî ya bikêrker paşê `on_reclaim` bixebitîne da ku arena vala berde. `is_reclaim_registered` encama qeydkirinê ragihîne; heger di nav kontekst de nabe, havuz bêqeydkirin dimîne, di navbera xula destpêkirinê de paşê havuz dikare were çêkirin. `trim_idle_rss(now_ns)` heger havuz hebe, heman rêbaza vegerandinê bi dest destpêk dike, havûzên neçêbûyî ji ber vê yê nayên çêkirin; dema `NetBufPool` diqewime, kêlî tê qebarekirin.
- Destpêkên nebûyî yên xêzikî: `Unbound<D>` `NetDriver::UnboundSock` pêxeşk dike, `Domain` û `SockType` dihêle, û bi nirxê di nav xulên navberê de tê veguhastin. `adopt` destpêkê dike û li core-ê armanc `NetDriver::sock_adopt` bixebitîne, heman deskriptor ji ber vê yê nikare du caran bê qeydkirin. `SockOpt` çêkererekî `SockCfg` ê berfireh e, `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` û `with_v6_only` pêşkêş dike. `NetCore<D>` bi du `Rc` driver û havuzê parve dike, `clone` tenê jimartina referansê zêde dike.
- Girêdana nizm û bê-sinkronîzasyonê: crate ji bilî `thiserror` tenê serê `hio_trait`, `hio_buf` û `hio_exec` e, ne serê `hio_sync`, `hio_dns` an crateên protokola. `NetBufPool` bi `PhantomData<*mut ()>` `!Send + !Sync` digire, `NetCore<D>` bi `Rc<NetBufPool<D>>` tê de heman sînor mîr digire; di navbera xulê de tenê xwedîtiya `Unbound<D>` tê veguhastin. Rewşa nav havuzê bi `Rc`, `Cell` û `RefCell` rêkûpêk e, fermanên atomîk û qelibeyan nîn in.

## Struktura modulan

- `src/lib.rs`: balînkirina modulan, belgeyên crate-astê, sînorkirinên lint giştî û nûvekirina crate-kok.
- `src/error.rs`: cûdahiya meylkirina `NetError`, navbera `Result<T>` û veguhastina bo `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` û hemû domandina çavkanîyên adresa.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` û `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` û `NetCore<D>`.
- `examples/net_base.rs`: nîşandana temam a analîza adresa, havûza buferan a derbasî û socketên nebûyî.

## Nimûneyên bikaranînê

Nimûneya temam a herikbar a jêr li gorî `examples/net_base.rs` e:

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

## Paşdêra sêwiranê

`ToSocketAddrs` a standard library metnê ji analîza navê dêmê re didigihîne, dibe ku allokasyon bike, dibe ku bisekine, û analîza hejmarî û analîza navê di heman rê de girêdide. `hio_net` tenê berpirsiyariya adresa hejmarî digire: metn cihî ji `SocketAddr::parse` re tê dayîn, navê dêmê ji bo `hio_dns` ya astê jorê tê hêştirin. `ToSockAddr` bi trait metn, `SocketAddr`, qumûleyên adresa û portê û rêzkirinan yekdeng dike, koda protokolê nakeve hewcedariya cudakirina ka çavkanîya kîjan e; `SingleAddrIter` dihêle ku encamek tenê jî bi şêweya iterator bê vegerandin, bêyî boxkirin an allokasyona `Vec`.

Hilbijartina havûza buferan bi ser vê yekê ye ka girêdan bi rastî dîtina bi birêvebirî bikar tîne. Programên ku tenê socketên asayî dipeyivin û digirin havûza driver naçin, programên ku tenê analîza protokola biçûk dikin jî arena mezin naçin. Du `OnceCell` dema çêkirinê derbasî bîrîna yekem digirin, `NetBufPool::new` bi xwe allokasyona stûkê nake, `NetCore::new` tenê yek `Rc` ji bo destpêka hevpar dide; encema şikestina `driver_pool` di cihê de nayê nivîsîn, da ku xeleta demkîrîyek havuzê ji bo hemî caran neçar neke. Havûza driverê ji hêla pelê ve bi hejmarê xalên sabit tê dayîn, havûza herêmî ji bo qatên mezinahiyê arena naskirî ye, armanc wan cuda ne, ji ber vê yê cuda nake.

arena dema zêdekirina trafikê mezin dibe, piştî dawîbûna zêdekirinê qatên vala hîn jî rûpelên naskirî digirin. Her core-ê xwedî ticka vegerandina bikêrker e, havuz tenê wekî `ReclaimHook` qeyd bike, xwedî timer an xula paşxaneyê nabe; granuliya çirkeyekê bes e ku bîra vala vegerîne, û vegerandina xwe bîst nabe. Vegerandin li ser bikêrker e ne li ser havuzê: destpêka valayîtiyê xwedî çavkaniya saetê ya hevpar e, havuz bi xwe timer naxe, û nakeve hewcedariya ku di xulek herikbar de be.

Deskriptora socketê tenê carekê dikare were qeydkirin, `Unbound` bi `adopt` a bikêrî sînora vê yekê di sîstema tiştan de dinivîse: destpêk bi nirxê tê veguhastin, piştî girtinê nirxa asayî tune ye. Rewşa havuzê ji bo core-î yek e, `!Send + !Sync` ya `NetBufPool` parvekirina navber-xulî dike xeleya kompilekirinê; navber-core tenê `Unbound` tê veguhastin, destpêka rawestokî ya ku ew digire `Send` e. Bi vê awayî hejmartina atomîk an qelibeyan nayê hewcedarîkirin, rastbûn bi xwedîtîtiyê ne bi elementên sînorkirinê tê gerdûnkirin.
