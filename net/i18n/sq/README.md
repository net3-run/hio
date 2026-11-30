[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Baza e përbashkët e stack-ut të rrjetit hio. Ajo vendos pjesët e përbashkëta të çdo backend-i të transmetimit në të njëjtën shtresë: shpërbashkuesi i literalëve të adresave në vend, pool e bufferave me kriim të vonuar për the, ndërtuesi i opsioneve të soketeve, dhe dorezat lineare të soketeve që ende nuk janë marrë nën përkujdesjen e asnjë thesi.

Ndërfaqja është e projektuar rreth një cikli të ngjarjeve me the të vetëm. `NetCore<D>` mban një driver dhe një pool bufferash, `Unbound<D>` përfaqëson një soket të konfiguruar por jo të regjistruar, `ToSockAddr` shpërbashkon vetëm adresa numerike, pa kryer kërkesa emrash domainesh.

## Veçoritë kryesore

- Shpërbashkuesi i adresave me zero-allokim: `to_sock_addr` dhe `first_sock_addr` të `ToSockAddr` e kthejnë tekstin në `SocketAddr` në vend, pa shpërbashkim emrash domainesh. `SingleAddrIter` ruaj rezultatin në një `Option<SocketAddr>` në stack, `size_hint`, `count` dhe `ExactSizeIterator::len` të gjitha nxirren nga ky fushë i vetëm. E implementuar për `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` dhe `&T`; tekst i paligjshëm kthen `NetError::InvalidAddr`, burim bosh kthen `NetError::EmptyAddr`.
- Pool e bufferave me kriim të vonuar: `NetBufPool<D>` përdor dy `OnceCell` për të ruajtur respektivisht pool-in e administruar nga driver-i dhe pool-in lokal të arenavës. `NetBufPool::new` dhe `NetCore::new` vendosin vetëm vende të bosh, nuk alokojnë bufferë; `driver_pool` te thirrja e parë kërkon nga `NetDriver::buf_pool_new`, dështimi nuk ruhet në cache, thirrja tjetër e provon përsëri; `local_pool` te thirrja e parë ndërton pool-in me `BufPool::with_cfg`. `alloc(size)` zgjedh `SizeClass`-in më të vogël që i përshtatet `size`, `alloc_class(class)` merr direkt klasën e madhësisë specifikuar.
- Hook-i i rikuperimit me 1 Hz: pool-i lokal, nëse gjatë krijimit ka hyrë në `hio_exec::CoreContext`, regjistrohet si `ReclaimHook` përmes `hio_exec::try_register_reclaim`, tick-u i rikuperimit çdo sekondë të ekzekutorit më pas thërr `on_reclaim` për të lëshuar arenat e inaktive. `is_reclaim_registered` raporton rezultatin e regjistrimit; kur nuk është në kontekst, pool-i mbetet i pa-regjistruar, mund të ndërtohet para se të nisë cikli. `trim_idle_rss(now_ns)` aktivizon manualisht të njëjtin proces rikuperimi kur pool-i ekziston; pool-i i pa-krijuar nuk krijohet për shkak të kësaj; `NetBufPool` e zhvendosin hook-in gjatë dekstruksionit.
- Doreza lineare e pa-lidhur: `Unbound<D>` i mban `NetDriver::UnboundSock`, ruaj `Domain` dhe `SockType`, lëvizet me vlerë midis thread-eve. `adopt` konsumon dorezën dhe në the-in e destinacionit thërr `NetDriver::sock_adopt`, i njëjti deskriptor prandaj nuk mund të regjistrohet dy herë. `SockOpt` është ndërtues i kopjueshëm i `SockCfg`, ofron `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` dhe `with_v6_only`. `NetCore<D>` përdor dy `Rc` për të ndarë driver-in dhe pool-in, `clone` rrit vetëm numrin e referencave.
- Kopling i ulët dhe pa sinkronizim të thread-eve: crate-i, përveç `thiserror`, varet vetëm nga `hio_trait`, `hio_buf` dhe `hio_exec`, nuk varet nga `hio_sync`, `hio_dns` ose crate-et e protokolleve. `NetBufPool` përdor `PhantomData<*mut ()>` për të ruajtur `!Send + !Sync`, `NetCore<D>` trashgon të njëjtën kufizim përmes `Rc<NetBufPool<D>>` brenda tij; midis thread-eve lëvizet vetëm pronësia e `Unbound<D>`. Gjendja brenda pool-it organizzolet me `Rc`, `Cell` dhe `RefCell`, pa urdhëra atomike dhe kyçje.

## Struktura e modullit

- `src/lib.rs`: deklarimet e modullit, dokumentimi i nivelit të crate-it, kufizimet e lint-it globale dhe rishpërndarja nga rrënjja e crate-it.
- `src/error.rs`: degët e dështimit të `NetError`, alias-i `Result<T>` dhe konvertimi te `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` dhe implementimet e të gjitha burimeve të adresave.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` dhe `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` dhe `NetCore<D>`.
- `examples/net_base.rs`: demonstrim i plotë i shpërbashkimit të adresave, pool-it të bufferave me kriim të vonuar dhe soketave të pa-lidhura.

## Shembull përdorimi

Në vijim shembull i plotë i ekzekutueshëm, përkatësisht `examples/net_base.rs`:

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

## Konteksti i dizanit

`ToSocketAddrs` e librarys standarde e dorëzon tekstin te shpërbashkimi i emrave domainesh, mund të alokojë, mund të bllokojë, dhe lidh shpërbashkimin numerik me shpërbashkimin e emrave në të njëjtën rrugë. `hio_net` merr përgjegjësi vetëm për adresa numerike: teksti dorëzohet në vend te `SocketAddr::parse`, vargu i emrit domain lëmohet te `hio_dns` e shtresës sipër. `ToSockAddr` me trait e unifikon burimet si tekst, `SocketAddr`, tuple adrese-me-port dhe array-e, kodi i protokollit nuk duhet të dallojë se ç'farë i ka dhurë thirrësi; `SingleAddrIter` lejon që një rezultat i vetëm të kthehet në formë iteratori, pa duhej të përzihet ose të alokohet `Vec`.

Zgjedhja e pool-it të bufferave varet nga to nëse lidhja realisht përdor pranimin e administruar. Programet që vetëm dërgojnë/marrin me sokete të zakonshme nuk kanë nevojë për pool-in e driver-it, programet që bëjnë vetëm pak analizë protokoli nuk kanë nevojë për arena të madhe. Dy `OnceCell` e shtynin momentin e krijimit te çelja e parë, `NetBufPool::new` vetë nuk prodhon alokim në heap, `NetCore::new` alokon vetëm një `Rc` për dorezën e ndarur; rezultat i dështimit të `driver_pool` nuk shkruhet në vend, për të evituar që një gabim i momentit ta bëjë pool-in të përhershëm të përdorshëm. Pool-i i driver-it alokohet nga backend-i me numër fiks blloqesh, pool-i lokal mapon arenat sipas klasave të madhësisë, të dytë kanë qëllime të ndryshme, prandaj nuk aktivizojnë njëri tjetrin.

Arena zgjerohet gjatë shpërleshjeve të trafikut, pas përfundimit të shpërleshjes blloqet e inaktive ende zinin faqet e mapuara. Çdo the ka tashmë tick-in e rikuperimit të ekzekutorit, pool-i vetëm duhet të regjistrohet si `ReclaimHook`, nuk duhet të ketë vetë kohëmatës ose thread sfond; granulariteti i një sekonde mjafton për të rikuperuar memorinë e inaktive, pa e bërë vetë rikuperimin barrë. Rikuperimi varet te ekzekutori dhe jo te pool-i: vendosja e inaktivitetit ka burim të unifikuar të orës, pool-i vetë nuk duhet të mbajë kohëmatës, as të supozojë se ndodhet në një cikël në ekzekutim.

Deskriptori i soketit mund të regjistrohet vetëm një herë, `Unbound` me `adopt` konsumues e shkon këtë kufizim në sistemin e tipeve: doreza lëvizet me vlerë, pas marrjes së përkujdesjes vlera origjinale nuk ekziston më. Gjendja e pool-it i përket the-t të vetëm, `!Send + !Sync` e `NetBufPool` e bën ndarjen midis thread-eve gabim kompilimi; midis the-eve lëvizet vetëm `Unbound`, doreza origjinale që ai mban është `Send`. Kështu nuk kërkohen numërues atomikë apo kyçje, saktësia garantohet nga pronësia dhe jo nga primitivat e sinkronizimit.
