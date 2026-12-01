[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Msingi wa jumla wa stack ya mitandao ya hio. Inaweka sehemu zinazoshirikiwa na mifumo ya nyuma ya usafirishaji kwenye tabaka moja: uchanganuzi wa viwingu vya anwani kwa mahali, jukwaa la buffa linaloundwa kwa ukaushifu kwa kila kiini, kiungea cha vipengele vya soketi, na kitenzi cha soketi cha mstari ambacho bado halichukuliwi na kiini chochote.

Viingila vimeundwa kuzunguka mzunguko wa matukio wa kiini kimoja. `NetCore<D>` ina driver moja na jukwaa la buffa moja, `Unbound<D>` inaashiria soketi iliyopangwa bado haijarejistrwa, `ToSockAddr` inahesabu anwani za nambari tu, haifanyi utafutaji wa majina ya domain.

## Sifa kuu

- Uchanganuzi wa anwani bila kutengeneza: `to_sock_addr` na `first_sock_addr` za `ToSockAddr` zinahesabu maandishi kwenda `SocketAddr` kwa mahali, hazikifanyi uchanganuzi wa majina ya domain. `SingleAddrIter` inahifadhi matokeo ndani ya `Option<SocketAddr>` kwenye stack, `size_hint`, `count` na `ExactSizeIterator::len` zote zinatoka kwa sehemu hii moja. Zimetumika `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` na `&T`; maandishi yasiyo halali yanarudisha `NetError::InvalidAddr`, chanzo tupu yarudisha `NetError::EmptyAddr`.
- Jukwaa la buffa la ukamilisho baadaye: `NetBufPool<D>` inatumia `OnceCell` mbili kuweka tofauti kati ya jukwaa linalolindwa na driver na jukwaa la arena ya ndani. `NetBufPool::new` na `NetCore::new` zinajenga nafasi tupu tu, hazikatii buffa; `driver_pool` inapagwa mara ya kwanza tu inakumbatia `NetDriver::buf_pool_new`, kushindikana hakuhifadhiwa, jaribio la pili linarutwaa; `local_pool` inapagwa mara ya kwanza tu inajenga jukwaa kwa `BufPool::with_cfg`. `alloc(size)` inachagua `SizeClass` ndogo zaidi inayoshimama `size`, `alloc_class(class)` inachukua moja kwa moja kiasi kilichowekwa.
- Hukuko ya ukusanyaji wa 1 Hz: Jukwaa la ndani linapoundwa, ikiwa tayari limeingia kwenye `hio_exec::CoreContext`, litarejistrwa kama `ReclaimHook` kupitia `hio_exec::try_register_reclaim`, tick ya ukusanyaji kila sekunde ya executor itakitaisha `on_reclaim` kuondoa arena tupu. `is_reclaim_registered` inaripoti matokeo ya urejistration; ikiwa halijafiki kwenye muktamati jukwaa linabaki lisirejistrwe, linaweza kujengwa kabla ya mzunguko wa kuanzishwa. `trim_idle_rss(now_ns)` inasababisha mchakato huo huo wa ukusanyaji kwa mkono ikiwa jukwaa tayariipo; jukwaa ambalo halijajengwa halitajengwa kwa sababu hii; `NetBufPool` inapoangushwa inafuta hukuko.
- Kitenzi cha mstari kisichokatiliwa: `Unbound<D>` inafunika `NetDriver::UnboundSock`, inahifadhi `Domain` na `SockType`, inasogea kwa thamani kufuatilia kufuatilia. `adopt` inatumia kitenzi na kupaga `NetDriver::sock_adopt` kwenye kiini kinachodhaniwa, kielelezo hicho hivyo hakiwezi kurejistrwa mara mbili. `SockOpt` ni kiungea cha kufanyika-tena cha `SockCfg`, inatoa `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` na `with_v6_only`. `NetCore<D>` inatumia `Rc` mbili kushiriki driver na jukwaa, `clone` inazidisha hesabu ya marejeo tu.
- Ushikiliaji mdogo na utengano wa usawazishaji wa mistari: crate iliyo `thiserror` inategemea `hio_trait`, `hio_buf` na `hio_exec` tu, haitegemii `hio_sync`, `hio_dns` au crate ya protokoli. `NetBufPool` inatumia `PhantomData<*mut ()>` kuhifadhi `!Send + !Sync`, `NetCore<D>` inayoza kizuizi hicho kupitia `Rc<NetBufPool<D>>` ndani yake; kufuatilia kufuatilia husogea umiliki wa `Unbound<D>` tu. Hali ndani ya jukwaa inapanga kwa `Rc`, `Cell` na `RefCell`, haina amri atomiki wala madaui.

## Muundo wa moduli

- `src/lib.rs`: maelezo ya moduli, nyaraka za kiwango cha crate, masharti ya kisheria za global na urejeeshaji wa crate kutoka kizizi.
- `src/error.rs`: tawi za kushindwa za `NetError`, jina lingine la `Result<T>` na ubadilishaji kwenda `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` na utekelezaji wote wa vyanzo vya anwani.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` na `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` na `NetCore<D>`.
- `examples/net_base.rs`: maonyesho kamili ya uchanganuzi wa anwani, jukwaa la buffa la ukamilisho baadaye na soketi isiyokatiliwa.

## Mfano wa matumizi

Mfano kamili wa kutumika unaofuatana na `examples/net_base.rs`:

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

## Mazingira ya muundo

`ToSocketAddrs` ya kutokan na kituo cha kawaida inatoa maandishi kwa uchanganuzi wa majina ya domain, inaweza kutengeneza, inaweza kuzuia, na inafunga uchanganuzi wa nambari na uchanganuzi wa majina kwenye njia moja. `hio_net` inashughulikia anwani za nambari tu: maandishi yanaletwa kwa mahali kwa `SocketAddr::parse`, mstari wa jina la domain unawaachwa kwa `hio_dns` ya tabaka la juu. `ToSockAddr` inatumia trait kuunifia vyanzo vya maandishi, `SocketAddr`, tuple ya anwani na port na viungo, msimbo wa protokoli hahitaji kutofautisha aina ya kiingilio; `SingleAddrIter` inaruhusu matokeo moja kurejeshwa katika umbo la iterator, bila kuhitaji kuweka kwenye sanduku wala kutengeneza `Vec`.

Chaguo la jukwaa la buffa linategemea uhusiano ikiwa unatumika upokeaji uliolindwa. Programu inayotuma na kupokea soketi za kawaida tu hahitaji jukwaa la driver, programu inayofanya uchanganuzi mdogo wa protokoli hahitaji arena kubwa. `OnceCell` mbili zinarudisha muda wa uundaji hadi ukolezi wa kwanza, `NetBufPool::new` yenyewe halitengenezi usambazaji wa heap, `NetCore::new` inatumia `Rc` moja tu kwa kitenzi cha pamoja; matokeo ya kushindwa ya `driver_pool` hayandikwi kwenye nafasi, kuepuka hitilafu ya muda mfupi kufanya jukwaa lisitumike kwa daima. Jukwaa la driver linatumwa na backend kwa kiasi maalum, jukwaa la ndani linalifanisha arena kwa vipimo vya ukubwa, vitu mbili vina matumizi tofauti, hivyo havichangii mmoja mwingine.

Arena inakua wakati wa mshtuko wa mtiririko, baada ya mshtuko kumalizika sehemu tupu bado zinachukua kurasa zilizotolewa. Kila kiini tayari lina tick ya ukusanyaji wa executor, jukwaa linahitaji tu kurejistrwa kama `ReclaimHook`, halisahauli na mzunguko au mstari wa nyuma; kiwango cha sekunde moja kinatosha kukusanya kumbukumbu tupu, bila kufanya ukusanyaji mwenyewe kuwa mzigo. Ukusanyaji unafungwa kwenye executor badala ya jukwaa: utambuzi wa utupu una chanzo cha saa moja, jukwaa yenyewe halitaki mzunguko, na halihitaji kufikiri iko ndani ya mzunguko ulioko kazi.

Maelezo ya soketi yanarejistrwa mara moja tu, `Unbound` inatumia `adopt` ya matumizi kufunga kizuizi hiki kwenye mfumo wa aina: kitenzi husafirishwa kwa thamani, baada ya kuchukuliwa thamani ya asili haiwepo. Hali ya jukwaa inategemea kiini kimoja, `!Send + !Sync` ya `NetBufPool` inafanya ushirikiano kufuatilia kufuatilia kuwa kosa la kufunga; kufuatilia kufuatilia husogea `Unbound` tu, kitenzi asili kinachochukua ni `Send`. Hivyo haitaki hesabu ya atomiki wala madaui, usahihi unahifadhiwa na umiliki badala ya vinyume vya usawazishaji.
