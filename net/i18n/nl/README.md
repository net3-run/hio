[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

De gemeenschappelijke basis van de hio-netwerkstack. Deze laag bevat alles wat de verschillende transportback-ends gemeenschappelijk hebben: in-place parsing van adresliteralen, per core lui aangemaakte bufferpools, een builder voor socketopties en lineaire sockethandles die nog door geen enkele core zijn overgenomen.

De interfaces zijn ontworpen rond een single-core event loop. `NetCore<D>` bevat een driver en een bufferpool, `Unbound<D>` staat voor een geconfigureerde maar nog niet geregistreerde socket en `ToSockAddr` parseert uitsluitend numerieke adressen, zonder domeinnaamopzoekingen.

## Kernkenmerken

- Adresparsing zonder allocaties: `to_sock_addr` en `first_sock_addr` van `ToSockAddr` parsen tekst in-place naar `SocketAddr`, zonder domeinnaamresolutie. `SingleAddrIter` slaat het resultaat op in een `Option<SocketAddr>` op de stack; `size_hint`, `count` en `ExactSizeIterator::len` worden allemaal uit dit ene veld afgeleid. Er zijn implementaties voor `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` en `&T`; ongeldige tekst retourneert `NetError::InvalidAddr` en een lege bron retourneert `NetError::EmptyAddr`.
- Lui aangemaakte bufferpool: `NetBufPool<D>` gebruikt twee `OnceCell`s om respectievelijk de door de driver beheerde pool en de lokale arena-pool in op te slaan. `NetBufPool::new` en `NetCore::new` maken alleen lege slots aan en alloceren geen buffers; `driver_pool` vraagt pas bij de eerste aanroep een pool aan bij `NetDriver::buf_pool_new`, waarbij een mislukte aanroep niet wordt gecachet en de volgende aanroep het opnieuw probeert; `local_pool` bouwt pas bij de eerste aanroep een pool met `BufPool::with_cfg`. `alloc(size)` kiest de kleinste `SizeClass` die `size` kan bevatten, terwijl `alloc_class(class)` rechtstreeks de opgegeven grootteklasse gebruikt.
- Reclaim-hook van 1 Hz: als de lokale pool wordt aangemaakt terwijl `hio_exec::CoreContext` al actief is, wordt deze via `hio_exec::try_register_reclaim` geregistreerd als `ReclaimHook`, waarna de reclaim-tick die de executor elke seconde uitvoert `on_reclaim` aanroept om inactieve arena's vrij te geven. `is_reclaim_registered` geeft het registratieresultaat terug; zonder actieve context blijft de pool ongeregistreerd en kan deze dus al vóór het starten van de loop worden aangemaakt. `trim_idle_rss(now_ns)` activeert, als de pool al bestaat, handmatig dezelfde reclaim-procedure; pools die nog niet zijn aangemaakt, worden hierdoor niet alsnog aangemaakt. Bij het vernietigen van `NetBufPool` wordt de hook afgemeld.
- Lineaire, niet-gebonden handles: `Unbound<D>` omhult `NetDriver::UnboundSock`, bewaart `Domain` en `SockType` en kan op waarde tussen threads worden verplaatst. `adopt` consumeert de handle en roept op de doelcore `NetDriver::sock_adopt` aan, zodat dezelfde descriptor onmogelijk twee keer kan worden geregistreerd. `SockOpt` is een kopieerbare builder voor `SockCfg` en biedt `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` en `with_v6_only`. `NetCore<D>` deelt de driver en de pool via twee `Rc`s; `clone` verhoogt alleen de referentieteller.
- Zwakke koppeling en geen threadsynchronisatie: afgezien van `thiserror` is de crate alleen afhankelijk van `hio_trait`, `hio_buf` en `hio_exec`, en niet van `hio_sync`, `hio_dns` of protocol-crates. `NetBufPool` gebruikt `PhantomData<*mut ()>` om `!Send + !Sync` te blijven en `NetCore<D>` erft via de daarin opgenomen `Rc<NetBufPool<D>>` dezelfde beperking; tussen threads wordt alleen het eigendom van `Unbound<D>` verplaatst. De status binnen de pool wordt georganiseerd met `Rc`, `Cell` en `RefCell`, zonder atomaire instructies of locks.

## Modulestructuur

- `src/lib.rs`: moduledeclaraties, documentatie op crate-niveau, globale lintbeperkingen en re-exports in de crate-root.
- `src/error.rs`: de foutvarianten van `NetError`, de alias `Result<T>` en de conversie naar `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` en alle implementaties voor adresbronnen.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` en `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` en `NetCore<D>`.
- `examples/net_base.rs`: een volledige demonstratie van adresparsing, de lui aangemaakte bufferpool en niet-gebonden sockets.

## Gebruiksvoorbeeld

Het onderstaande volledige en uitvoerbare voorbeeld komt overeen met `examples/net_base.rs`:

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

## Achtergrond van het ontwerp

De `ToSocketAddrs` uit de standaardbibliotheek geeft tekst door aan domeinnaamresolutie, kan allocaties veroorzaken en blokkeren, en koppelt numerieke parsing en naamresolutie aan één en hetzelfde pad. `hio_net` behandelt alleen numerieke adressen: tekst wordt in-place aan `SocketAddr::parse` doorgegeven, terwijl domeinnaamstrings worden overgelaten aan `hio_dns` in de laag daarboven. `ToSockAddr` gebruikt een trait om tekst, `SocketAddr`, tupels van adres en poort, arrays en andere bronnen te uniformeren, zodat protocolcode niet hoeft te onderscheiden welke vorm de aanroeper aanlevert; `SingleAddrIter` maakt het mogelijk ook één resultaat als iterator terug te geven, zonder te boxen of een `Vec` te alloceren.

De keuze van bufferpools hangt ervan af of verbindingen daadwerkelijk door de driver beheerde ontvangst gebruiken. Programma's die alleen gewone sockets gebruiken om te zenden en te ontvangen, hebben geen driverpool nodig, en programma's die slechts een kleine hoeveelheid protocolparsing uitvoeren, hebben ook geen grote arena's nodig. De twee `OnceCell`s stellen het aanmaken uit tot de eerste keer dat een pool wordt geleend; `NetBufPool::new` veroorzaakt zelf geen heapallocaties en `NetCore::new` alloceert slechts één `Rc` voor de gedeelde handles. Het mislukte resultaat van `driver_pool` wordt niet in de slot geschreven, zodat een tijdelijke fout de pool niet definitief onbruikbaar maakt. De driverpool wordt door de back-end als een vast aantal blokken gealloceerd, terwijl de lokale pool arena's aan grootteklassen koppelt. Omdat beide verschillende doelen hebben, activeren ze elkaar niet.

Arena's groeien tijdens verkeerspieken, maar nadat de piek voorbij is, blijven vrije blokken gemapte pagina's vasthouden. Elke core heeft al een reclaim-tick van de executor; de pool hoeft zich dus alleen als `ReclaimHook` te registreren en heeft geen eigen timer of achtergrondthread nodig. Een granulariteit van één seconde volstaat om inactief geheugen vrij te maken, zonder dat het vrijmaken zelf een belasting wordt. Het vrijmaken is aan de executor gekoppeld in plaats van aan de pool: de beoordeling of iets inactief is, heeft een uniforme klokbron en de pool zelf hoeft geen timer vast te houden of aan te nemen dat deze zich in een actieve loop bevindt.

Een socketdescriptor kan slechts één keer worden geregistreerd; `Unbound` legt deze beperking met de consumerende `adopt` vast in het typesysteem: de handle wordt op waarde doorgegeven en na overname bestaat de oorspronkelijke waarde niet meer. De poolstatus behoort tot één core en `!Send + !Sync` van `NetBufPool` maakt delen tussen threads tot een compileerfout; tussen cores wordt alleen `Unbound` verplaatst en de onderliggende ruwe handle is `Send`. Zo zijn geen atomaire tellers of locks nodig en wordt correctheid gegarandeerd door eigendom in plaats van door synchronisatieprimitieven.
