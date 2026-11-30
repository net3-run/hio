[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Dyma sylfaen gyffredin stac rwydwaith hio. Mae'n rhoi'r rhannau y mae pob ôl-ben trawsyrru yn eu rhannu ar yr un haen: dosrannu litheralau cyfeiriad yn eu lle, pyllau byfferi a grëir yn ddiog fesul craidd, adeiladwr opsiynau socedi, a handlen soced llinol sydd heb gael ei mabwysiadu gan unrhyw graidd eto.

Mae'r rhyngwyneb wedi'i gynllunio o amgylch dolen ddigwyddiadau un craidd. Mae `NetCore<D>` yn dal gyrrwr a phwll byfferi, mae `Unbound<D>` yn cynrychioli soced wedi'i ffurfweddu ond heb ei chofrestru, ac nid yw `ToSockAddr` ond yn dosrannu cyfeiriadau rhifol, heb wneud ymholiadau enwau parth.

## Prif nodweddion

- Dosrannu cyfeiriadau heb ddyrannu: mae `to_sock_addr` a `first_sock_addr` yn `ToSockAddr` yn dosrannu testun yn `SocketAddr` yn ei le, heb ddatrys enwau parth. Mae `SingleAddrIter` yn cadw'r canlyniad mewn `Option<SocketAddr>` ar y stac, ac mae `size_hint`, `count` ac `ExactSizeIterator::len` i gyd yn cael eu deillio o'r un maes hwn. Mae gweithrediadau ar gyfer `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` a `&T`; mae testun annilys yn dychwelyd `NetError::InvalidAddr`, ac mae ffynhonnell wag yn dychwelyd `NetError::EmptyAddr`.
- Pwll byfferi ddiog: mae `NetBufPool<D>` yn defnyddio dau `OnceCell` i gadw'r pwll a reolir gan y gyrrwr a'r pwll arena lleol ar wahân. Nid yw `NetBufPool::new` a `NetCore::new` ond yn creu slotiau gwag, heb ddyrannu byfferi; nid yw `driver_pool` yn gofyn am y pwll i `NetDriver::buf_pool_new` tan ei alwad gyntaf, ni chaiff methiannau eu storio yn y storfa, ac mae'r alwad nesaf yn ceisio eto; nid yw `local_pool` yn defnyddio `BufPool::with_cfg` i greu'r pwll tan ei alwad gyntaf chwaith. Mae `alloc(size)` yn dewis y `SizeClass` lleiaf a all gynnwys `size`, ac mae `alloc_class(class)` yn cymryd y dosbarth maint a bennir yn uniongyrchol.
- Bachyn adennill 1 Hz: os yw `hio_exec::CoreContext` eisoes yn weithredol wrth greu'r pwll lleol, mae'r pwll yn cofrestru fel `ReclaimHook` trwy `hio_exec::try_register_reclaim`, ac mae tic adennill y gweithredydd bob eiliad wedyn yn galw `on_reclaim` i rydhau arenâu segur. Mae `is_reclaim_registered` yn adrodd canlyniad y cofrestriad; heb fynd i mewn i'r cyd-destun, mae'r pwll yn aros heb ei gofrestru, felly gellir creu'r pwll cyn cychwyn y ddolen. Mae `trim_idle_rss(now_ns)` yn sbarduno'r un broses adennill â llaw pan fydd y pwll eisoes yn bodoli, ac ni fydd pwll sydd heb ei greu yn cael ei greu oherwydd hyn; mae `NetBufPool` yn dadgofrestru'r bachyn wrth gael ei ddinistrio.
- Handlen soced llinol heb ei rwymo: mae `Unbound<D>` yn lapio `NetDriver::UnboundSock`, yn cadw `Domain` a `SockType`, ac yn symud rhwng edafedd yn ôl gwerth. Mae `adopt` yn cymryd meddiant o'r handlen ac yn galw `NetDriver::sock_adopt` ar y craidd targed, felly ni ellir cofrestru'r un disgrifydd ddwywaith. Mae `SockOpt` yn adeiladwr copïadwy ar gyfer `SockCfg`, sy'n darparu `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` a `with_v6_only`. Mae `NetCore<D>` yn rhannu'r gyrrwr a'r pwll gyda dau `Rc`, ac nid yw `clone` ond yn cynyddu'r cyfrif cyfeirio.
- Cyplysu isel a dim cydamseru rhwng edafedd: ar wahân i `thiserror`, nid yw'r crate ond yn dibynnu ar `hio_trait`, `hio_buf` a `hio_exec`, ac nid yw'n dibynnu ar `hio_sync`, `hio_dns` nac unrhyw crate protocol. Mae `NetBufPool` yn defnyddio `PhantomData<*mut ()>` i aros yn `!Send + !Sync`, ac mae `NetCore<D>` yn etifeddu'r un cyfyngiad trwy'r `Rc<NetBufPool<D>>` ynddo; dim ond perchnogaeth `Unbound<D>` sy'n symud rhwng edafedd. Mae cyflwr y pwll yn cael ei drefnu gyda `Rc`, `Cell` a `RefCell`, heb gyfarwyddiadau atomig na chloeon.

## Strwythur y modiwlau

- `src/lib.rs`: datganiadau modiwlau, dogfennaeth ar lefel y crate, cyfyngiadau lint cyffredinol ac ail-allforion gwraidd y crate.
- `src/error.rs`: amrywiadau methiant `NetError`, alias `Result<T>` a'r trosiad i `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` a gweithrediadau ar gyfer yr holl ffynonellau cyfeiriadau.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` a `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` a `NetCore<D>`.
- `examples/net_base.rs`: arddangosiad cyflawn o ddosrannu cyfeiriadau, y pwll byfferi ddiog a socedi heb eu rhwymo.

## Enghraifft o ddefnydd

Mae'r enghraifft gyflawn y gellir ei rhedeg isod yn cyfateb i `examples/net_base.rs`:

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

## Cefndir y dyluniad

Mae `ToSocketAddrs` y llyfrgell safonol yn pasio testun i ddatrys enwau parth, gall ddyrannu neu rwystro, ac mae'n clymu dosrannu rhifol a datrys enwau gyda'i gilydd ar yr un llwybr. Nid yw `hio_net` ond yn delio â chyfeiriadau rhifol: mae testun yn cael ei basio yn ei le i `SocketAddr::parse`, ac mae llinynnau enwau parth yn cael eu gadael i `hio_dns` yn yr haen uwch. Mae `ToSockAddr` yn defnyddio trait i uno ffynonellau fel testun, `SocketAddr`, tiplau cyfeiriad a porth ac araeau, felly does dim angen i god protocol wahaniaethu pa un y mae'r galwr yn ei ddarparu; mae `SingleAddrIter` yn caniatáu i ganlyniad sengl gael ei ddychwelyd fel iteradwr hefyd, heb orfod ei focsio na dyrannu `Vec`.

Mae dewis pwll byfferi yn dibynnu a yw'r cysylltiad mewn gwirionedd yn defnyddio derbyn a reolir. Nid oes angen pwll gyrrwr ar raglenni sydd ond yn anfon ac yn derbyn trwy socedi cyffredin, ac nid oes angen arenâu mawr ar raglenni sydd ond yn gwneud ychydig o ddosrannu protocol. Mae'r ddau `OnceCell` yn gohirio'r creu tan y benthyg cyntaf, nid yw `NetBufPool::new` ei hun yn dyrannu ar y pentwr, ac nid yw `NetCore::new` ond yn dyrannu un `Rc` ar gyfer y handlenni a rennir; nid yw canlyniad methiant `driver_pool` yn cael ei ysgrifennu i'r slot, gan atal un gwall dros dro rhag gwneud y pwll yn annefnyddiadwy am byth. Mae'r ôl-ben yn dyrannu'r pwll gyrrwr mewn nifer sefydlog o flociau, ac mae'r pwll lleol yn mapio arenâu yn ôl dosbarthiadau maint; mae ganddynt wahanol ddibenion, felly nid yw'r naill yn sbarduno'r llall.

Mae arena yn ehangu yn ystod ymchwydd traffig, ac ar ôl i'r ymchwydd ddod i ben mae blociau segur yn dal i feddiannu tudalennau wedi'u mapio. Mae gan bob craidd eisoes dic adennill y gweithredydd, felly nid oes ond angen i'r pwll gofrestru fel `ReclaimHook`, heb fod angen ei amserydd neu ei edefyn cefndir ei hun; mae manylder un eiliad yn ddigon i adennill cof segur, heb wneud yr adennill ei hun yn faich. Mae adennill ynghlwm wrth y gweithredydd yn hytrach na'r pwll: mae penderfyniadau segur yn defnyddio un ffynhonnell cloc gyffredin, ac nid oes angen i'r pwll ei hun ddal amserydd, na thybio ei fod mewn rhyw ddolen sy'n rhedeg.

Ni ellir cofrestru disgrifydd soced ond unwaith, ac mae `Unbound` yn defnyddio `adopt` sy'n cymryd meddiant i ymgorffori'r cyfyngiad hwn yn y system fathau: mae'r handlen yn cael ei phasio yn ôl gwerth, ac ar ôl ei mabwysiadu nid yw'r gwerth gwreiddiol yn bodoli bellach. Mae cyflwr y pwll yn perthyn i un craidd, ac mae `!Send + !Sync` ar `NetBufPool` yn troi rhannu rhwng edafedd yn wall crynhoad; dim ond `Unbound` sy'n symud rhwng creadau, ac mae'r handlen amrwd y mae'n ei dal yn `Send`. Felly nid oes angen cyfrifon atomig na chloeon, ac mae cywirdeb yn cael ei warantu gan berchnogaeth yn hytrach nag elfennau sylfaenol cydamseru.
