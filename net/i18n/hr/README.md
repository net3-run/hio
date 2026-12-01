[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Zajednička podloga hio mrežnog stacka. Dijelove koje dijele svi poslužitelji prijenosa svrstava u isti sloj: analizu literalnih adresnih vrijednosti na licu mjesta, lažno stvarane buffer poolove po jezgri, graditelje opcija socketa te linearnu ručku socketa koju još nijedna jezgra nije preuzela.

Sučelje je osmišljeno oko single-core događajne petlje. `NetCore<D>` drži jedan driver i jedan buffer pool, `Unbound<D>` označava konfigurirani ali nepregistreni socket, a `ToSockAddr` analizira samo numeričke adrese, bez upita domene.

## Ključne značajke

- Analiza adresa s nulom alocacija: metode `to_sock_addr` i `first_sock_addr` na `ToSockAddr`-u analiziraju tekst na licu mjesta u `SocketAddr`, bez analize domene. `SingleAddrIter` čuva rezultat u `Option<SocketAddr>` na stacku; `size_hint`, `count` i `ExactSizeIterator::len` izvode se iz tog jednog polja. Implementirano za `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` i `&T`; nevažeći tekst vraća `NetError::InvalidAddr`, prazan izvor vraća `NetError::EmptyAddr`.
- Lažni buffer pool: `NetBufPool<D>` koristi dva `OnceCell` polja – jedno za driver-om upravljeni pool, drugo za lokalni arena pool. `NetBufPool::new` i `NetCore::new` stvaraju samo prazna utora, ne alociraju buffere; `driver_pool` poziva `NetDriver::buf_pool_new` tek pri prvom pozivu, ne uspije li, rezultat se ne kešira pa se pri sljedećem pozivu ponovno pokušava; `local_pool` gradi pool putem `BufPool::with_cfg` tek pri prvom pozivu. `alloc(size)` bira najmanji `SizeClass` koji smješta `size`, a `alloc_class(class)` direktno uzima zadanu veličinsku klasu.
- Hook za reclaim na 1 Hz: ako se lokalni pool stvori unutar `hio_exec::CoreContext`, registrira se kao `ReclaimHook` putem `hio_exec::try_register_reclaim`, a svakosekundni tick za reclaim izvršavatelja poziva `on_reclaim` oslobađajući neiskorištene arene. `is_reclaim_registered` javlja rezultat registracije; izvan konteksta pool ostaje neregistriran, pa se može izgraditi prije pokretanja petlje. `trim_idle_rss(now_ns)` ručno okida isti proces reclaima kada pool već postoji; nekreirani pool se time neće stvoriti. `NetBufPool` otkaže hook pri destruiranju.
- Linearna, nespojena ručka: `Unbound<D>` omotava `NetDriver::UnboundSock`, čuva `Domain` i `SockType`, a premješta se po vrijednosti izmedu nitiju. `adopt` troši ručku i na cilnoj jezgri poziva `NetDriver::sock_adopt`, pa se isti deskriptor ne može registrirati dvaput. `SockOpt` je kopirajući graditelj za `SockCfg`, s metodama `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` i `with_v6_only`. `NetCore<D>` dijeli driver i pool preko dva `Rc`, a `clone` samo povećava referentni broj.
- Niska spreganost i bez thread sinkronizacije: crate osim `thiserror`-a ovisi samo o `hio_trait`, `hio_buf` i `hio_exec`; ne ovisi o `hio_sync`, `hio_dns` ni protokolarnim crateovima. `NetBufPool` koristi `PhantomData<*mut ()>` da ostane `!Send + !Sync`, a `NetCore<D>` nasljeđuje ista ograničenja preko unutrašnjeg `Rc<NetBufPool<D>>`; izmedu nitiju premješta se samo vlasništvo nad `Unbound<D>`. Stanje unutar poola organizirano je s `Rc`, `Cell` i `RefCell`, bez atomskih naredbi ni brave.

## Struktura modula

- `src/lib.rs`: deklaracije modula, dokumentacija na razini cratea, globalna lint ograničenja i ponovna izvozenja na korijenu cratea.
- `src/error.rs`: grane neuspjeha za `NetError`, alias za `Result<T>` i pretvorba u `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` i sve implementacije izvora adresa.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` i `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` i `NetCore<D>`.
- `examples/net_base.rs`: kompletna demonstracija analize adresa, lažnog buffer poola i nespojenog socketa.

## Primjeri korištenja

Sljedeći potpuni pokretan primjer odgovara `examples/net_base.rs`:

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

## Pozadina dizajna

Standardna knjižnica `ToSocketAddrs` upućuje tekst na analizu domene, što može alocirati i blokirati, te numeričku analizu i analizu naziva veže u isti put. `hio_net` pokriva samo numeričke adrese: tekst se na licu mjesta proslijeđuje u `SocketAddr::parse`, a domenski lanci ostavljaju gornjem sloju `hio_dns`. `ToSockAddr` putem traita unificira izvore poput teksta, `SocketAddr`, tuple adresa s portom i nizova, pa protokolarni kod ne mora razlikovati koju vrstu je pozvatelj prosledio; `SingleAddrIter` omogućuje da se i jedan rezultat vrati u obliku iteratora bez pakiranja niti alociranja `Vec`.

Odabir buffer poola ovisi o tome koristi li veza zaista upravljeni primanje. Programi koji samo slaju i primate običnim soketima ne trebaju driver pool, a programi koji rade malu količinu protokolne analize ne trebaju ni velike arene. Dva `OnceCell` odgađaju stvaranje do prvog posudbenja; sam `NetBufPool::new` ne stvara alocacije na stogu, a `NetCore::new` alokira jedan `Rc` samo za dijeljenu ručku; neuspješan rezultat `driver_pool` ne upisuje se u utor, izbjegavajući da jednokratna greška trajno onemogući pool. Driver pool backend alokira po fiksnom broju blokova, lokalni pool mapira arene po veličinskim klasama – svrhe se razlikuju, pa se međusobno ne okida.

Arena se širi tijekom prometnih izbijanja, a nakon izbijanja neiskorišteni blokovi i dalje zauzimaju mapirane stranice. Svaka jezgra već ima tick za reclaim izvršavatelja, pa poolu samo treba registrirati kao `ReclaimHook` – nema potrebe za vlastitim tajmerom ni pozadinskom niti. Sekundna zrnovitost dovoljna je za oporavak neiskorištene memorije, a sam proces reclaima ne postaje teret. Reclaim je vezan na izvršavatelj, a ne na pool: odluka o neiskorištenosti ima jedinstveni izvor sata, pa pool sam ne mora držati tajmer niti pretpostavljati da se nalazi u nekoj pokretnoj petlji.

Socket deskriptor može se registrirati samo jednom, pa `Unbound` putem konzumirajućeg `adopt`-a tu ograničenja upisuje u tipovni sustav: ručka se prenosi po vrijednosti, a nakon preuzimanja originalna vrijednost više ne postoji. Stanje poola pripada jednoj jezgri, pa `!Send + !Sync` na `NetBufPool` pretvara dijeljenje izmedu nitiju u grešku kompajleracije; izmedu jezgri premješta se samo `Unbound`, čiji se izvorni deskriptor može slati (`Send`). Time nisu potrebni atomski brojači ni brave – ispravnost jamči vlasništvo, a ne sinkronizacijski primitivei.
