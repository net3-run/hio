[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Det fælles grundlag for hio-netværksstacken. Den placerer de dele, der deles mellem alle transportbagende, i ét fælles lag: parsing af adresse-literaler på plads, lazy bufferpooler pr. kernel, en builder til socket-tilvalg samt lineære socket-håndteringer, der endnu ikke er adopteret af nogen kernel.

Grænsefladerne er designet omkring en enkelt-kernel-eventloop. `NetCore<D>` holder på en driver og en bufferpool, `Unbound<D>` repræsenterer en konfigureret men ikke registreret socket, og `ToSockAddr` parser kun numeriske adresser uden DNS-opslagning.

## Kerneegenskaber

- Allokationsfri adresse-parsing: `to_sock_addr` og `first_sock_addr` i `ToSockAddr` parser tekst på plads til `SocketAddr` uden DNS-opslagning. `SingleAddrIter` opbevarer resultatet i en `Option<SocketAddr>` på stacken; `size_hint`, `count` og `ExactSizeIterator::len` udledes alle fra dette eneste felt. Implementeret for `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` og `&T`; ugyldig tekst returnerer `NetError::InvalidAddr`, tom kilde returnerer `NetError::EmptyAddr`.
- Lazy bufferpool: `NetBufPool<D>` bruger to `OnceCell`-instanser til henholdsvis at opbevare driverversions pool og lokal arena-pool. `NetBufPool::new` og `NetCore::new` opretter kun tomme slot uden at allokere buffere; `driver_pool` anmoder først om `NetDriver::buf_pool_new` ved første kald, og fejl caches ikke – næste kald prøver igen; `local_pool` oprettes først ved første kald via `BufPool::with_cfg`. `alloc(size)` vælger den mindste `SizeClass`, der rummer `size`, mens `alloc_class(class)` henter direkte den angivne størrelsesklasse.
- 1 Hz-reklameringskrog: Hvis den lokale pool oprettes, mens den allerede befinder sig i en `hio_exec::CoreContext`, registreres den via `hio_exec::try_register_reclaim` som `ReclaimHook`, hvorefter eksekutorens sekundvise reklamerings-tick kalder `on_reclaim` for at frigøre inaktive arenaer. `is_reclaim_registered` rapporterer registreringsresultatet; uden kontekst forbliver poolen unregistreret, så den kan oprettes før startloopet. `trim_idle_rss(now_ns)` udløser samme reklameringsflow manuelt, hvis poolen allerede eksisterer – en ikke-oprettet pool oprettes ikke hermed; `NetBufPool` afregistrer krogen ved destruktion.
- Lineær ubunden håndtering: `Unbound<D>` pakker `NetDriver::UnboundSock` og opbevarer `Domain` og `SockType`, og flyttes pr. værdi tværts tråd. `adopt` forbruger håndteringen og kalder `NetDriver::sock_adopt` på målkernen, så samme descriptor ikke kan registreres to gange. `SockOpt` er en klonbar builder over `SockCfg` med `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` og `with_v6_only`. `NetCore<D>` deler driver og pool via to `Rc`-instanser; `clone` incrementerer kun referenceantallet.
- Lav coupling og trådssynkronisation-fri: Crate'en er ud over `thiserror` kun afhængig af `hio_trait`, `hio_buf` og `hio_exec`, ikke af `hio_sync`, `hio_dns` eller protokolecrate'er. `NetBufPool` bruger `PhantomData<*mut ()>` til at forblive `!Send + !Sync`, og `NetCore<D>` arver samme begrænsning via den indbyggede `Rc<NetBufPool<D>>`; tværts tråd flyttes kun ejerskabet af `Unbound<D>`. Poolens tilstand organiseres med `Rc`, `Cell` og `RefCell` – ingen atomære instruktioner eller låse.

## Modullayout

- `src/lib.rs`: Moduldeklarationer, crate-dokumentation, globale lint-begrænsninger og crate-rod-om-eksporteringer.
- `src/error.rs`: `NetError`-fejl-tilfælde, `Result<T>`-alias og konvertering til `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` og alle adressekilde-implementationer.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` og `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` og `NetCore<D>`.
- `examples/net_base.rs`: Fuld demonstrering af adresse-parsing, lazy bufferpool og ubundne sockets.

## Brugseksempler

Følgende fuldt eksekverbart eksempel svarer til `examples/net_base.rs`:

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

## Designbaggrund

Standardbibliotekets `ToSocketAddrs` sender tekst videre til DNS-opslagning, hvilket kan allokere og blokere, og binder numerisk parsing og navneopslagning i samme code-path. `hio_net` behandler udelukkende numeriske adresser: tekst gives på plads til `SocketAddr::parse`, mens DNS-strenge overlades til `hio_dns` i et øvre lag. `ToSockAddr` unificerer tekst, `SocketAddr`, adresse/ports-tupler og arrayer via et trait, så protokolecoden ikke behøver at differentiere, hvilken type kaldesiden leverer; `SingleAddrIter` gør det muligt at returnere et enkelt resultat som iteratør uden boxing eller `Vec`-allokering.

Valget af bufferpool afhænger af, om forbindelsen reelt bruger driver-styret modtagelse. Programmer, der kun sender/modtager almindelige sockets, behøver ingen driver-pool, og programmer, der kun gør let protokol-parsing, behøver ingen store arenaer. To `OnceCell`-instanser udsætter oprettelse til første lån; `NetBufPool::new` producerer ingen heap-allokeringer, og `NetCore::new` allokerer kun én `Rc` til de delte håndteringer. `driver_pool`-fejl skrives ikke i slot, så en transient fejl ikke gør poolen permanent uutilgængelig. Driver-poolen allokere af bagendet med faste blokantal, mens lokal pool mapper arenaer pr. størrelsesklasse – de har forskellige formål og udløser derfor ikke hinanden.

Arenaer udvider sig ved trafikspidser, men inaktive blokke bevarer stadig mappede sider efter spidsen. Hver kernel har allerede eksekutorens reklamerings-tick, så poolen blot skal registreres som `ReclaimHook` – ingen egen timer eller baggrundstråd nødvendig; et sekunds opløsning er tilstrækkelig til at frigøre inaktive minde uden at selve reklamerings bliver en belastning. Reklamering sidder på eksekutoren snarere end på poolen: inaktivitetsbedømmelse har en fælles tidskilde, poolen behøver ikke selv holde en timer, og den behøver ikke antage, at den befinder sig i et kørende loop.

Socket-descriptors kan kun registreres én gang, og `Unbound` kodser denne begrænsning ind i typesystemet via forbrugsbaseret `adopt`: håndteringen overføres pr. værdi, og den originale værdi eksisterer ikke længere efter adoption. Pool-tilstand hører til en enkelt kernel; `NetBufPool`'s `!Send + !Sync` gør tværts tråd-deling til en compile-fejl; tværts kernel flyttes kun `Unbound`, hvis urhåndtering er `Send`. Dermed kræves hverken atomære tal eller låse – korrektheden garanteres af ejerskab i stedet for synkronisationsurprimitiver.
