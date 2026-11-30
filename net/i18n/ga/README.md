[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Bunpháirc phoiblí slaithe reileachta hio. Cuiteann sé na codanna a roinntítear idir na cúlscáthanna iompair ar an sraith chéanna: parsáil in-áit comhaiséaráidí seicead, pobail bhuaillte a chruthaítear go mall de réir chroí, tógálaí roghanna soicéad, agus lámhíní soicéad líneacha nach glactar leo fós ag aon chroí.

Tá an idirghéagáil deartha timpeall fhostar fuaicneach aon-chroí. Coinníonn `NetCore<D>` tiomóir amháin agus pobail bhuaillte amháin; ciallaíonn `Unbound<D>` soicéad atá curtha ar fáil ach nach n-aistrítear fós; ní parsáil `ToSockAddr` ach seicead uimhriúla, gan iarratas ar ainm críoch.

## Príomhghnéithe

- Parsáil seicead gan aon dháileacht: parsálann `to_sock_addr` agus `first_sock_addr` ó `ToSockAddr` téacs in-áit chun `SocketAddr`, gan parsáil ainm críoch. Coinníonn `SingleAddrIter` an toradh i `Option<SocketAddr>` ar an gcais; díorthaítear `size_hint`, `count` agus `ExactSizeIterator::len` as an réimse sin amháin. Tá `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` agus `&T` curtha in ábhar; téacs neamhchreimeannach a fhilleann ar `NetError::InvalidAddr`, foinse folamhach a fhilleann ar `NetError::EmptyAddr`.
- Pobail bhuaillte malla: úsáideann `NetBufPool<D>` dhá `OnceCell` chun an phobail bhuaillte tiomóra agus an phobail bhuaillte áitiúil arena a choinneáil ar leith. Ní bhunaíonn `NetBufPool::new` ná `NetCore::new` ach suíomhanna folama, gan aon bhuaill a dháileáil; ní iarrann `driver_pool` ach ar an gcéad ghlaoch ar `NetDriver::buf_pool_new`, mura mheidhteann sé, fanann sé gan a bheith caimhsithe, iarrann an chéad ghlaoch eile arís; ní chruthaíonn `local_pool` ach ar an gcéad ghlaoch pobail le `BufPool::with_cfg`. Roghnaíonn `alloc(size)` an `SizeClass` is lú a nglanfaidh `size`, tógann `alloc_class(class)` an clás mhéid atá sonraithe díreach.
- Cuaig ghlanaigh 1 Hz: má tá an phobail áitiúil laistigh de `hio_exec::CoreContext` ag an bpointe a cruthaítear í, cláraítear í mar `ReclaimHook` trí `hio_exec::try_register_reclaim`, agus glaochann tick ghlanaigh gach soicind ón gcurtacha ar `on_reclaim` chun an arena saor a scaoileadh. Ríomhtar toradh an chláraigh le `is_reclaim_registered`; nuair nach bhfuil sa gcomhthéacs, fanann an pobail gan chlárú, féidir an pobail a bhunú sula dtosaíonn an fhostar tús. Ligann `trim_idle_rss(now_ns)` an próiseas glanaigh chéanna go láimh nuair atá an pobail ann cheana; ní chruthaíonn sí pobail nach bhfuil ann fós; dírítear an chuaig nuair a dhíobhartaítear `NetBufPool`.
- Lámhíní sógaiséad líneacha gan cheangal: cainníollachonn `Unbound<D>` ar `NetDriver::UnboundSock`, coinníonn `Domain` agus `SockType`, agus aistrítear é ar luach tras-líníne. Maistíonn `adopt` an lámhín agus glaochann sé ar `NetDriver::sock_adopt` ar an gcroí sprioc; mar sin ní féidir an gairimh chéanna a chlárú dhá uair. Is tógálaí in-athshráidhe `SockOpt` é do `SockCfg`, a sholáthraíonn `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` agus `with_v6_only`. Úsáideann `NetCore<D>` dhá `Rc` chun an tiomóir agus an pobail a roinnt, ní mhéadaíonn `clone` ach an cuntas tagairt.
- Cúpláil íon agus gan sioncronú tras-líníne: níl ar an ngrán ach spleáchas ar `thiserror`, `hio_trait`, `hio_buf` agus `hio_exec`; níl spléachas ar `hio_sync`, `hio_dns` ná aon ghrán phrótacail. Coinníonn `NetBufPool` `!Send + !Sync` le `PhantomData<*mut ()>`; faigheann `NetCore<D>` an srianta céanna trí `Rc<NetBufPool<D>>` atá ann; aistrítear seasmhacht `Unbound<D>` amháin tras-líníne. Eagraítear staid laistigh den phobail le `Rc`, `Cell` agus `RefCell`, gan aon ordú adamhach ná glúin.

## Struchtúr mhoduil

- `src/lib.rs`: ailtí modúl, doiciméadú ar leibhéal ghráin, sriantacha lint ghinearálta agus ath-eshport ábhar ábhair ghráin.
- `src/error.rs`: gaileanna teip `NetError`, alias `Result<T>` agus tionchar ar `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` agus gach modh foinse seicead.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` agus `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` agus `NetCore<D>`.
- `examples/net_base.rs`: taispeántáil iomlán ar pharsáil seicead, pobail bhuaillte malla agus soicéid gan cheangal.

## Samplaí úsáide

Taispeántáil iomlán oibríth thíos a fhreagraíonn do `examples/net_base.rs`:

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

## Cúlra dearthaithe

Léiríonn `ToSocketAddrs` na leabharlainne chaighdéanaigh téacs ar pharsáil ainm críoch, b'fhéidir dáileacht, b'fhéidir blocáil, agus ceanglaíonn sé parsáil uimhriúil agus parsáil ainm ar an mbealach céanna. Ní ghlacann `hio_net` ach le seicead uimhriúla: cuirtear an téacs in-áit chuig `SocketAddr::parse`, agus fágann sé sreanga ainm críoch do `hio_dns` ar an gcomhéadan uachtarach. Úsáideann `ToSockAddr` trait chun téacs, `SocketAddr`, pairic seicead agus port agus earraí a chomhcheangal, gan gá le cód prótacail an difríocht idir na foirmleacha a aithint; ligean do `SingleAddrIter` toradh aonair a fhilleadh mar athróir gan aon bhosca nó dáileacht `Vec`.

Braitheann rogha na bpobal bhuaillte ar an bhfactóir an bhfuil fáil ghabháil tiomóra ann i ndáiríre. Ní gá pobail thiompóir do chláir a n-úsáideann soicéad ginearálta amháin; ní gá mór-arena do chláir a dhéanann páirceadh prótacail beag amháin. Déanann dhá `OnceCell` an chúrsaíocht a phostú go dtí an chéad tagairt, ní dhéanann `NetBufPool::new` aon dháileacht ar an gcruach, ní dhéanann `NetCore::new` ach aon `Rc` do na lámhíní comhroinnte; ní scríobhtar toradh teip `driver_pool` ar an suíomh, chun go mbeadh earráid sheáchama ar an bpobail go buan. Dáilítear an pobail thiompóra ag an gcúlscáth le slábhraí seasta, cuingeann an pobail áitiúil le mór-arena de réir clas mhéid, tá cur chuige éagsaí acu mar sin ní chuireann aon cheann i gcrích an ceann eile.

Leathnaíonn an arena le buairt saothair, agus tar éis na mbuaire a bheith thart fanann bloic saora ina mbíonn na leighis máipithe ann. Tá tick ghlanaigh gach soicind ag gach croí cheana, ní gá don phobail ach a bheith cláraithe mar `ReclaimHook`, gan aon amadáin nó líníne cúil; tá an graon soicind go leor chun cuimhne saor a ghlanadh gan a bheith ina chostas ar an nglanach féin. Tá an glanach ceangailte ar an gcurtacha seachas ar an bpobail: tá foinn uimhreacha amháin ag an gcinnteoireacht saoire, ní gá don phobail amháin amadáin a choinneáil, ná glacadh leis go bhfuil sí i mbíogán ag rith.

Ní féidir le gairimh soicéad a chlárú ach aon uair, scríobhann `Unbound` an srianta sin isteach sa chóras cineálacha le `adopt` a mhaistíonn: aistrítear an lámhín ar luach, agus ní bhíonn an luach bunaidh ann aon uair eile tar éis an ghlacadh. Baineann staid na bpobal le croí amháin; déanann `!Send + !Sync` `NetBufPool` earráid chomhdhéanta nuair a roinntear é tras-líníne; aistrítear `Unbound` amháin tras-chroí, agus tá an gairimh bunaidh atá aige `Send`. Mar sin ní gá aon chuntas adamhach ná glúin, cinntear ceartacht trí seasmhacht seachas trí phrionsabail sioncronaithe.
