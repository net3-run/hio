[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Sameiginlegur gundur hio netstuks. Hann leggur þau hluti sem flutningsbakarnir deila í sömu útfærslu: staðbundin túlkun á netfangastörum, seigjölfærðar munnfallsgrófur skápuðar varstefnandi eftir kjarna, soketvillubyggjar og línuleg sokethöndl sem enginn kjarni hefur tekið á sig.

Gáttin er hönnuð í kringum einakjarna atburðaskróf. `NetCore<D>` heldur einum drifa og einni munnfallsgrófu, `Unbound<D>` táknar soketi sem er stillt en óskráð, og `ToSockAddr` túlkar aðeins töluleg netfang án nafnsvæðisleitar.

## Kjarnaeiginleikar

- Núllskipting í netfangatúlkun: `to_sock_addr` og `first_sock_addr` í `ToSockAddr` túlka texta staðbundin í `SocketAddr` án nafnsvæðisskýringar. `SingleAddrIter` geymir niðurstöðuna á hlaðinu í `Option<SocketAddr>`, og `size_hint`, `count` og `ExactSizeIterator::len` eru öll leiðin í sama reið. Útfært er fyrir `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` og `&T`; ógildur texti skilar `NetError::InvalidAddr`, tómur upphafspunktur skilar `NetError::EmptyAddr`.
- Seigjölfærð munnfallsgrófa: `NetBufPool<D>` notar tvær `OnceCell` til að geyma drifugrofuna og staðbundna arena grófuna. `NetBufPool::new` og `NetCore::new` skipulagga aðeins tómum reitum án munnfallsaðskiptinga; `driver_pool` biður `NetDriver::buf_pool_new` um grófu við fyrstu köllun, árangursleysi er ekki geymt, næsta köllun reyndur aftur; `local_pool` skipulaggar grófuna með `BufPool::with_cfg` við fyrstu köllun. `alloc(size)` velur minnustu `SizeClass` sem rúmar `size`, `alloc_class(class)` tekur beint tiltekinn stærðarklassa.
- 1 Hz endurheimtshaka: Staðbundna grófan skráir sig sem `ReclaimHook` með `hio_exec::try_register_reclaim` ef hún er inni í `hio_exec::CoreContext` við skápun, og endurheimtstakkur keyrara kallar síðan `on_reclaim` til að láta lausa arena. `is_reclaim_registered` skýrir skráningarárangurs; án samhengis heldur grófan óskráð og er hægt að skipulagga hana áður en ræsiskróf ræst. `trim_idle_rss(now_ns)` vinnur sömu endurheimtarferli að handvirkum lögum ef grófan er þegar til, og grófa sem ekki er skápuð verður ekki skápuð vegna þess; `NetBufPool` afskráir hakana þegar hún er eytt.
- Línuleg óbundin höndl: `Unbound<D>` pakkur `NetDriver::UnboundSock`, geymir `Domain` og `SockType`, fært millithræða gildi. `adopt` notar höndluna og kallur `NetDriver::sock_adopt` á markkjarnanum, sami lýsing verður því ekki skráð tvörfalt. `SockOpt` er afritanlegur byggjari `SockCfg` með `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` og `with_v6_only`. `NetCore<D>` deilar drifa og grófu með tveimur `Rc`, `clone` eykur aðeins tilvísunartalna.
- Lág tæpast og engin þráðasamstilling: Crate sérfrægg, útjan `thiserror`, aðeins `hio_trait`, `hio_buf` og `hio_exec`; ekki `hio_sync`, `hio_dns` né prótotekrítar. `NetBufPool` notar `PhantomData<*mut ()>` til að halda `!Send + !Sync`, `NetCore<D>` tekur í sér sömu takmarkanir í gegnum `Rc<NetBufPool<D>>` innan; millithræða ferla aðeins eiginleiki `Unbound<D>`. Staða innan grófu er skipulögð með `Rc`, `Cell` og `RefCell`, engar atómu skipunir og engar spjöld.

## Mótskipulag

- `src/lib.rs`: Mótskráningar, crate-skrá, heildars lints og crate-rót endurskráningar.
- `src/error.rs`: `NetError` misskothólf, `Result<T>` gervinafn og umbreyting í `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` og allar netfangagrunnaútfærslur.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` og `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` og `NetCore<D>`.
- `examples/net_base.rs`: Fullkomin sýning á netfangatúlkun, seigjölfærðri munnfallsgrófu og óbundnum soketum.

## Notadæmi

Eftirfarandi fullkomlu keyranlega dæmið samsvarar `examples/net_base.rs`:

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

## Hönnunarbakgrunnur

Staðallagurinn `ToSocketAddrs` skilur texta til nafnsvæðisskýringar, getur skipt og getur staðgað, og tengir tölutúlkun og nafntúlkun í sömu leið. `hio_net` ber aðeins töluleg netfang: texti skildur staðbundin til `SocketAddr::parse`, nafnsvæðistextar skildir yfirsýn `hio_dns`. `ToSockAddr` sameinar texta, `SocketAddr`, netfang-og-porti tvenna og raðlistur með einni gátt, prótótgátt þarf ekki að greina hvaða tegund kalli gefur; `SingleAddrIter` gerir einni niðurstöðu mögulegt að koma sem ítar án pökkunar eða `Vec` skiptingar.

Munnfallsgrófuskipulag fer eftir því hvort tengingin notar rekna móttöku. Forrit sem aðeins sendur og mótar venjuleg soket þarf ekki drifugróa, og forrit sem aðeins gerir lítil prótótskýring þarf ekki stórar arena. Tvær `OnceCell` biða skápnun þar til fyrsta lán, `NetBufPool::new` sjálft skilar engri heiðskiptingu, `NetCore::new` skiptir aðeins einn `Rc` fyrir sameiginlega höndl; `driver_pool` árangursleysi er ekki skráð í reit, til að forðast að augnabiksmyrkri geri grófuna varanlega óheimila. Drifugrófa er skipt í fastum blokkum af baki, staðbundna grófan tengir arena eftir stærðarklassa, notkun þeirra er ólík og þær hvatja ekki hvor aðra.

Arena vex við umferðarþrep og lausar blokkir haldum stýrasíðum eftir að umferðarþrepið hefur lokið. Hver kjarni hefur þegar endurheimtstakk keyrara, grófan þarf aðeins að skrá sig sem `ReclaimHook`, þarf ekki eigin klukku eða bakgrunnsþráð; einnar sekúndu finnleiki nægir til að hreinsa lausa minni og gerir ekki sjálfa endurheimtina að byrði. Endurheimt er tekin upp af keyrara ekki grófu: lausagreiðsla er með sameiginlegan tímaupphaf, grófan sjálf þarf ekki að halda klukku og þarf ekki að gera ráð fyrir að hún sé inni í keyrandi skróf.

Soketylísir getur aðeins skráð einu sinni, `Unbound` notar notarform `adopt` til að rita þessa takmarkan í tegundakerfið: höndl fært gildi, upphafsgildið er ekki lengar til eftir að tekin var. Grófastaða tilheygir einum kjarna, `!Send + !Sync` á `NetBufPool` gerir millithræða samnýtingu að týpkvilli; millikjarna fært aðeins `Unbound`, upprunalega höndl sem hún heldur er `Send`. Þannig eru engar atómu talningar eða lög, rétta er tryggt af eiginleiki ekki samstillingareiningum.
