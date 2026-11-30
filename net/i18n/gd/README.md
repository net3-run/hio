[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Bun-bas coitcheann do stac lìonra hio. Tha e a' cur na pàirtean choitcheann ris na cùl-taobhan-giùlain air aon ìre: parseadh san àite de litreachan seòladh, poolan buffer a chruthaichear gu lùgh-mhodhail gach cridhe, tiodhlacaire roghainnean socket, is dealanan socket linear nach deach a ghabhail a-ghàirdeachd le cridhe sam.

Tha an eadar-aghaidh air a dhealbhadh mu thimall lùb-tùis aon-chridhe. Tha `NetCore<D>` a' cumail dràibhear agus pool buffer, tha `Unbound<D>` a' ciallachadh socket air a cho-òrdachadh ach gun a bhith air a chlàradh, agus tha `ToSockAddr` a' parsadh seòladaichean àireamhach a-mhàin, gun sgrùdadh ainm-lìonra.

## Prìomh fheartan

- Parseadh seòladh gun allocaidh: tha `to_sock_addr` is `first_sock_addr` de `ToSockAddr` a' parsadh teacsa san àite gu `SocketAddr`, gun parseadh ainm-lìonra. Tha `SingleAddrIter` a' cur an toraidh ann an `Option<SocketAddr>` air an stac, is tha `size_hint`, `count` is `ExactSizeIterator::len` uile a' togail bhon aon rath seo. Air an cur an gnìomh: `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` is `&T`; ma tha an teacsa mì-laghail thilleadh `NetError::InvalidAddr`, ma tha an tùs falamh thilleadh `NetError::EmptyAddr`.
- Pool buffer lùgh-mhodhail: tha `NetBufPool<D>` a' cleachdadh dà `OnceCell` gus pool dràibhear-stèidhichte agus pool arena ionadail a chumail fa leth. Tha `NetBufPool::new` is `NetCore::new` a' cruthachadh slaodan falamh a-mhàin, gun allocaidh buffer; air a' chiad ghairm a-mhàin a dh'fheuch `driver_pool` ri `NetDriver::buf_pool_new`, chan eil toradh meudachaidh air a chur ann am memorachadh, a' feuchadh a-rìrin air an ath ghairm; air a' chiad ghairm a-mhàin a chruthaich `local_pool` pool le `BufPool::with_cfg`. Tha `alloc(size)` a' taghadh an `SizeClass` as lugha a ghabhas `size`, is tha `alloc_class(class)` a' gabhail an clàsa-mheud sònraichte gu dìreach.
- Crùch ath-ghabhail 1 Hz: nuair a chruthaichear an pool ionadail, ma tha e mu thràt ann an `hio_exec::CoreContext`, thèid e a chlàradh mar `ReclaimHook` tro `hio_exec::try_register_reclaim`, is gairmeas tick ath-ghhabhail gach diota an lìonadair `on_reclaim` gu fuasgladh arena saor. Tha `is_reclaim_registered` a' riochdachadh toradh a' chlàraidh; nuair nach eil ann an context, tha an pool air a chumail gun chlàradh, faodar pool a chruthachadh mus tèid an lùb-tùis a thòiseachadh. Tha `trim_idle_rss(now_ns)` a' toirt a-steach an aon phròiseas ath-ghhabhail gu làimhe ma tha an pool ann mu thràt, chan eil pool nach deach a chruthachadh air a chruthachadh leis seo; nuair a thèid `NetBufPool` a sgrios thèid an crùch a chur às.
- Dealanan socket linear neo-chèangailte: tha `Unbound<D>` a' còmhdach `NetDriver::UnboundSock`, a' cumail `Domain` is `SockType`, air a ghluasad air luach thar snàithleanan. Tha `adopt` a' siubhlachadh an dealain is a' gairm `NetDriver::sock_adopt` air a' chridhe targaid, mar sin chan urrainn aon dhìsghribear a chlàradh dà uair. Tha `SockOpt` na thiodhlacaire ath-sgrìobhailte air `SockCfg`, a' toirt `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` is `with_v6_only`. Tha `NetCore<D>` a' cleachdadh dà `Rc` gus dràibhear is pool a roinn, is tha `clone` a' cur ris an àireamh-chomharrachaidh a-mhàin.
- Ceangal ìosal agus gun shioncronachadh snàithleanan: a bharrachd air `thiserror`, chan eil an crate a' gabhail ach `hio_trait`, `hio_buf` is `hio_exec`; chan eil e a' gabhail `hio_sync`, `hio_dns` no crate pròtacaid sam. Tha `NetBufPool` a' cleachdadh `PhantomData<*mut ()>` gus `!Send + !Sync` a chumail, is tha `NetCore<D>` a' fulung an aon chunnradh tro `Rc<NetBufPool<D>>` ann; thar snàithleanan chan eil ach seilbhachd `Unbound<D>` air a ghluasad. Tha staid sa pool air a eagrachadh le `Rc`, `Cell` is `RefCell`, gun àireamhan-atomach is gun luagan.

## Cruth nan moduill

- `src/lib.rs`: an comharrachadh moduill, docaighean ìre-crate, cunnradaichean lint cruinneach is ath-dhùileachadh freumh an crate.
- `src/error.rs`: na bogaichean meudachaidh `NetError`, an t-àilean `Result<T>` is an tionndadh gu `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` is gach cur an gnìomh tùs seòladh.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` is `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` is `NetCore<D>`.
- `examples/net_base.rs`: sealladh slàn de parseadh seòladh, pool buffer lùgh-mhodhail is socket neo-chèangailte.

## Eisimpleir cleachdaidh

Tha an eisimpleir slàn a ghabhas a ruith gu h-ìseal a leanas a' freagairt ri `examples/net_base.rs`:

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

## Cùl-raon an dealbhaidh

Tha `ToSocketAddrs` an leabhar-làimhe stannardach a' cur teacsa gu parseadh ainm-lìonra, faodaidh e allocaidh a dhèanamh is faodaidh e blocaidh, is tha e a ceangal parseadh àireamhan is parseadh ainmnean air an aon shlig. Tha `hio_net` a' gabhail seachad seòladaichean àireamhach a-mhàin: tha teacsa air a chur san àite gu `SocketAddr::parse`, agus tha sreongean ainm-lìonra air an left dhan ìre os cionn `hio_dns`. Tha `ToSockAddr` a' cleachdadh trait gus teacsa, `SocketAddr`, tiopaichean seòladh is port is arrayan a aonachadh; chan fheumar am fuasgladh pròtacaid a dhealachadh dè an seòrsa a thug an neach-gairm; tha `SingleAddrIter` a' leigeil le toradh aonadach a thilleadh ann an cruth-lùbair, gun fheum air boxing no allocaidh `Vec`.

Tha taghadh pool buffer an urra ri a bheil ceangal a' cleachdadh faighinn-stèidhichte gu tur. Prògram a bhios a' cur is a' faighinn socket àbhaisteach a-mhàin chan eil feum air pool dràibhear, is prògram a bhios a' dèanamh parseadh pròtacaid beag a-mhàin chan eil feum air arena mòr. Tha dà `OnceCell` a' cur an t-sealladh cruthachaidh air a' chiad fhaighne; chan eil `NetBufPool::new` a' cruthachadh allocaidh stàca fhèin, is tha `NetCore::new` a' toirt a-mach aon `Rc` airson an dealain choitcheann a-mhàin; chan eil toradh meudachaidh `driver_pool` air a sgrìobhadh don slaod, gus seachain mearachd fada a dhèanamh a' pool mì-ruigsinneach gu bràth. Tha an pool dràibhear air a thairg le cùl-taobh le àireamh chionn stèidhichte, is tha an pool ionadail a' mapadh arena le clàsan-mheud; tha eaconnan eadar-dhealaichte aca, mar sin chan eil am fear eile a' toirt a-steach.

Tha arena a' leudachadh nuair a tha brùthadh trafaid ann, is tha blocaichean saora fhathast a' gabhail duilleagan-mapa às deidh an brùthaid. Tha gach cridhe mu thràt le tick ath-ghhabhail an lìonadair; chan fheum ach a chlàradh an pool mar `ReclaimHook`, gun timer fhèin no snàithlean cùil; tha mion-àireamh aon-dhiog gu leòr airson cuimhne saor a ath-ghhabhail, gun a bhith a' dèanamh ath-ghhabhail fhèin na bhlàths. Tha ath-ghhacadh air a chur san lìonadair, chan ann sa pool: tha tùs uair aonadach aig sgrùdadh saorachaidh, chan eil feum air an pool timer a chumail, is chan fheum e a bhith a' gabhail gu bheil e ann an lùb-tùis a tha a' ruith.

Chan urrainn dìsghribear socket a chlàradh ach aon uair; tha `Unbound` a' cleachdadh `adopt` siubhlachaidh gus an cunnradh seo a sgrìobhadh sa chriostal-ghnè: tha dealanan air an cur air luach, is às deidh gabhail a-ghàirdeachd chan eil an luach tùs ann tuilleadh. Tha staid pool a' buntainn ri aon chridhe; tha `!Send + !Sync` de `NetBufPool` a' dèanamh roinn thar snàithleanan meudachadh co-dhèanamh; thar chridhe chan eil ach seilbhachd `Unbound` air a ghluasad, is tha an dealan tùs a tha a' cumail ann a' cur an gnìomh `Send`. Mar sin gun fheum air àireamh-atomach no luag, is tha ceartachd air a ghearradh le seilbh, chan e le prìomhan sioncronachaidh.
