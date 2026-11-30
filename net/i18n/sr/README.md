[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Zajednička osnova hio mrežnog steka. U istom sloju nalazi deo koji je zajednički za sve transportne pozadine: rešavanje literala adresa u mestu, izvorni bazen zastrtaženih buffera po jezgru, konstruktor opcija soketa i linearni handle soketa koji još nije preuzet od strane nijednog jezgra.

Interfejs je projektovan oko jednojezgrenog događajnog petlje. `NetCore<D>` drži drajver i bazen buffera, `Unbound<D>` predstavlja soket koji je konfigurisan ali nije registrovan, a `ToSockAddr` rešava samo numeričke adrese, bez pretrage domena.

## Ključne karakteristike

- Alokacija nulte adrese: `to_sock_addr` i `first_sock_addr` od `ToSockAddr` rešavaju tekst u mestu u `SocketAddr`, bez rešavanja domena. `SingleAddrIter` čuva rezultat u `Option<SocketAddr>` na steku, a `size_hint`, `count` i `ExactSizeIterator::len` se izvode iz tog jednog polja. Implementirani su `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` i `&T`; nevalidni tekst vraća `NetError::InvalidAddr`, a prazno polazno vraća `NetError::EmptyAddr`.
- Pasivni bazen buffera: `NetBufPool<D>` koristi dva `OnceCell` da odvojeno čuva bazen kojim upravlja drajver i lokalni arena bazen. `NetBufPool::new` i `NetCore::new` samo stvaraju prazne priključke, ne alociraju buffere; `driver_pool` zatražuje od `NetDriver::buf_pool_new` tek na prvom pozivu, a na neuspeh ne čuva rezultat i pokušava ponovo na sledećem pozivu; `local_pool` gradi bazen tek na prvom pozivu pomoću `BufPool::with_cfg`. `alloc(size)` bira najmanju `SizeClass` koja može da primi `size`, a `alloc_class(class)` direktno uzima zadati ključ veličine.
- Obnavljajući udagaj od 1 Hz: lokalni bazen, ako je pri kreiranju već ušao u `hio_exec::CoreContext`, registruje se kao `ReclaimHook` putem `hio_exec::try_register_reclaim`, a izvršavač zatim poziva `on_reclaim` u svakom obnavljajućem ticku u sekundi, oslobađajući neiskorišćene arene. `is_reclaim_registered` prikazuje rezultat registracije; kada kontekst nije ulazan, bazen ostaje neregistrovan, pa se može kreirati pre pokretanja petlje. `trim_idle_rss(now_ns)` ručno pokreće isto obnavljanje kada bazen već postoji, a nekreirani bazen se neće stvoriti zbog toga; `NetBufPool` pri destruktoru odjavljuje udagaj.
- Linearni nevezani handle: `Unbound<D>` pakuje `NetDriver::UnboundSock`, čuva `Domain` i `SockType` i prenosi se po vrednosti preko niti. `adopt` konzumira handle i poziva `NetDriver::sock_adopt` na ciljnom jezgru, pa se isti deskriptor ne može registrovati dva puta. `SockOpt` je kopierski konstruktor za `SockCfg` i nudi `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` i `with_v6_only`. `NetCore<D>` koristi dva `Rc` za deljenje drajvera i bazena, a `clone` samo povećava broj referenci.
- Niska spregnost i bez donošenja sinhronizacije između niti: crate, osim `thiserror`, zavisi samo od `hio_trait`, `hio_buf` i `hio_exec`, a ne i od `hio_sync`, `hio_dns` ili protokolskog crate-a. `NetBufPool` koristi `PhantomData<*mut ()>` da održi `!Send + !Sync`, a `NetCore<D>` preko `Rc<NetBufPool<D>>` preuzima isto ograničenje. Preko niti se prenosi samo vlasništvo nad `Unbound<D>`. Status unutar bazena organizuju `Rc`, `Cell` i `RefCell`, bez atomskih instrukcija i bez brava.

## Struktura modula

- `src/lib.rs`: deklaracije modula, dokumentacije na nivou crate-a, globalna ograničenja lint-a i ponovni izvoz na koren crate-a.
- `src/error.rs`: grane neuspeha `NetError`, alias `Result<T>` i konverzija u `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` i sve implementacije polaznih adresa.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` i `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` i `NetCore<D>`.
- `examples/net_base.rs`: potpuno prikazivanje rešavanja adresa, pasivnog bazena buffera i nevezanog soketa.

## Primeri korišćenja

Sledeći potpuno izvodljiv primer odgovara `examples/net_base.rs`:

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

## Pozadina projektovanja

Standardna biblioteka `ToSocketAddrs` prenosi tekst u rešavanje domena, što može alocirati, može blokirati i veže numeričko rešavanje i rešavanje imena na isti put. `hio_net` preuzima samo numeričke adrese: tekst se u mestu daje `SocketAddr::parse`, a string domena ostavlja se za gornji `hio_dns`. `ToSockAddr` koristi trait da ujednači tekst, `SocketAddr`, metapodatke adrese i porta te izvore poput niza, pa protokolski kod ne mora da razlikuje koju vrstu je pozivalac dao; `SingleAddrIter` omogućava da se jedan rezultat takođe vrati u obliku iteratora, bez pakovanja ili alociranja `Vec`.

Izbor bazena buffera zavisi od toga da li veza zaista koristi upravljani prijem. Programi koji samo šalju i primaju preko običnih soketa ne trebaju bazen drajvera, a programi koji obavljaju samo malo rešavanja protokola ne trebaju ni velike arene. Dva `OnceCell` pomeraju vreme kreiranja na prvo uzimanje, `NetBufPool::new` sam po sebi ne stvara alociranje na heap-u, a `NetCore::new` alocira samo jedan `Rc` za zajednički handle; neuspešni rezultat `driver_pool` ne upisuje se u priključak, što sprečava da jedan prolazni neuspeh trajno učini bazen neupotrebljivim. Bazen drajvera alocira pozadina po fiksnom broju bloka, a lokalni bazen mapira arenu prema ključu veličine; namene su različite, pa se ne pokreću međusobno.

Arena se širi tokom naleta saobraćaja, a posle naleta neiskorišćeni blokovi još uvek zauzimaju mapirane stranice. Svako jezgro već ima obnavljajući tick izvršavača, pa bazen treba samo da se registruje kao `ReclaimHook`, bez sopstvenog timer-a ili pozadinske niti; granula od jedne sekunde je dovoljna da se povrati neiskorišćena memorija, a da sama obnova ne postane teret. Obnavljanje je vezano za izvršavač, a ne za bazen: za utvrđivanje neiskorišćenosti postoji jedinstven izvor vremena, bazen ne mora da drži timer i ne mora da pretpostavlja da se nalazi u nekoj petlji koja traje.

Deskriptor soketa može da se registruje samo jednom, a `Unbound` koristi `adopt` koji konzumira vrednost da ovo ograničenje zapiše u tip: handle se prenosi po vrednosti, a posle preuzimanja prvobitna vrednost više ne postoji. Status bazena pripada jednom jezgru, a `!Send + !Sync` od `NetBufPool` pretvara deljenje preko niti u grešku tokom compile-a; preko jezgara se prenosi samo `Unbound`, a njegov prvobitni handle je `Send`. Tako nisu potrebni atomski brojači ili brave, a ispravnost se garantuje vlasništvom, a ne primitivima za sinhronizaciju.
