[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Det felles grunnlaget for hio-nettverksstacken. Det plasserer delane som er felles for dei ulike transportbakendar i same lag: in-place-parsing av adresseliteralar, tregt oppretta bufferullar per kjerne, byggarar for sokkelalternativ, og lineære sokkelhandtak som enno ikkje er overtatt av noka kjerne.

Interfasset er bygd rundt ein hendingssyklus for ein enkelt kjerne. `NetCore<D>` inneheld ein drivar og eit bufferull, `Unbound<D>` står for ein konfigurert men ikkje registrert sokkel, og `ToSockAddr` tolkar berre numeriske adressar utan å slå opp domenenamn.

## Sentrale eigenskapar

- Nullallokering-adressatolking: `to_sock_addr` og `first_sock_addr` hos `ToSockAddr` tolkar tekst in place til `SocketAddr` utan domenenamnsslag. `SingleAddrIter` lagrar resultatet i eit stakkbasert `Option<SocketAddr>`-felt, og `size_hint`, `count` og `ExactSizeIterator::len` blir alle utleda frå dette eitt felta. Implementert for `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` og `&T`; ugyldig tekst gir `NetError::InvalidAddr`, tom kjelde gir `NetError::EmptyAddr`.
- Tregt bufferull: `NetBufPool<D>` brukar to `OnceCell`-instansar til å halde drivarhandsame bufferull og eit lokalt arena-basert bufferull. `NetBufPool::new` og `NetCore::new` opprettyr berre tomme slotar, utan å allokkere buffer; `driver_pool` ber fyrste gong krev frå `NetDriver::buf_pool_new`, feil blir ikkje melda, og neste kall forsøkjer på nytt; `local_pool` ber fyrste gong opprettar rulla med `BufPool::with_cfg`. `alloc(size)` vel den minste `SizeClass` som rommer `size`, og `alloc_class(class)` tek direkte den oppgjevne storleiksclassen.
- 1 Hz-innhogging: Det lokale bufferullet registrerer seg via `hio_exec::try_register_reclaim` som ein `ReclaimHook` dersom det allereie er inni `hio_exec::CoreContext` ved oppretting; den sekuntvisa innhoggstikken hjå kjørarane kallar då `on_reclaim` for å frigjere frie arenaar. `is_reclaim_registered` rapporterer registreringsresultatet; utanfor ein kontekst held bufferullet seg uregistrert, og kan etablerast før oppstartssykelen. `trim_idle_rss(now_ns)` triggerer same innhoggingsprosess manuelt dersom bufferullet allereie eksisterer; eit bufferull som ikkje er oppretta, blir ikkje oppretta på grunn av dette; `NetBufPool` slettar hoggnet ved destruktion.
- Lineære ubundne handtak: `Unbound<D>` kapslar `NetDriver::UnboundSock`, lagrar `Domain` og `SockType`, og flyttar på verdi mellom trådar. `adopt` konsumerer handtalet og kallar `NetDriver::sock_adopt` på målkjernen; same deskriptor kan dermed ikkje registrerast to gonger. `SockOpt` er ein kopierbar byggar for `SockCfg` med `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` og `with_v6_only`. `NetCore<D>` deler drivar og rull via to `Rc`, og `clone` aukar berre referanstalet.
- Låg kopleing og ingen trådsynkronisering: Crate-et avhengjer, utanom `thiserror`, berre av `hio_trait`, `hio_buf` og `hio_exec`, og er ikkje avhengig av `hio_sync`, `hio_dns` eller protokoll-crate-et. `NetBufPool` held seg `!Send + !Sync` via `PhantomData<*mut ()>`, og `NetCore<D>` arvar same restriksjon via `Rc<NetBufPool<D>>` i den; mellom trådar flyttar ein berre eigedomsretten til `Unbound<D>`. Tilstand i bufferullet organiserast med `Rc`, `Cell` og `RefCell`, utan atomariske instruksar eller lås.

## Modulstruktur

- `src/lib.rs`: moduldeklarasjonar, crate-nivå-dokumentasjon, globale lint-restriksjonar og omeksport på crate-rota.
- `src/error.rs`: feilgrenar for `NetError`, `Result<T>`-alias og konvertering til `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` og alle adressakjeld-implementationar.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` og `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` og `NetCore<D>`.
- `examples/net_base.rs`: fullstendig demonstrasjon av adressatolking, tregt bufferull og ubundne sokklar.

## Bruksdøme

Føljande fullt kjørbar døme samsvarar med `examples/net_base.rs`:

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

## Designbakgrunn

Standardbiblioteket sin `ToSocketAddrs` overlever tekst til domenenamnsløysing, kan allokkere, kan blokere, og binder numerisk tolking og namnetolking til same veg. `hio_net` tek berre for seg numeriske adressar: tekst vert sendt in place til `SocketAddr::parse`, medan domenenamn vert overlatt til `hio_dns` i eitt høgare lag. `ToSockAddr` brukar ein trait for å samla tekst, `SocketAddr`, adress- og port-tuplar og array som kjelder; protokkoldkodan treng ikkje skilje mellom kva type kjelde kallararen gjev; `SingleAddrIter` gjer at eitt enkelt resultat òg kan returnerast som ein iterator utan boxing eller allokkering av `Vec`.

Val av bufferull avheng av om tilkoplinga faktisk brukar handsam mottak. Program som berre sender og mottar vanlege sokklar treng ikkje drivarrull, og program som berre gjer litt protokkoltolking treng ikkje store arenaar. To `OnceCell`-instansar sekkjer opprettinga til første gong det blir lånt, `NetBufPool::new` sjølv lagar ingen stakallokeringar, og `NetCore::new` allokkerer berre éin `Rc` for det delte handtalet; feilresultat frå `driver_pool` vert ikkje skriven inn i sloten, slik at éin tilfellevis feil ikkje gjer rulla varig ubrukeleg. Drivarrullen allokkerast av bakenden med fast antall blokkar, medan lokale rull mappar arenaar etter storleiksclass; dei har ulike formål og triggar ikkje kvarandre.

Arenaar vekst ved trafikkspikar, men inaktive blokkar held fram med å okkuppere mappede sider etter at spika er over. Kvar kjerne har allereie ein innhoggstikk hjå kjørarane, og rullar berre treng registrerast som `ReclaimHook` utan eigne tidtakarar eller bakgrunnstrådar; sekundvis nøydd er nok til å hente tilbake inaktivt minne utan at innhogginga i seg sjølv vert ei byrde. Innhogginga er hengd på kjørarane, ikkje på rulla: inaktivitestesten har ein samla klokkekjelde, og rulla treng ikkje halde ein tidtakar, eller forutsatte at den er i ein køyrande syklus.

Sokkeldeskriptorar kan berre registrerast éin gong, og `Unbound` skriv denne restriksjonen inn i typesystemet via eit konsumert `adopt`: handtalet vert overlevert på verdi, og etter overtakinga finst den opphavlege verdien ikkje lenger. Rulltilstand tilhøyrer ein enkelt kjerne, og `!Send + !Sync` på `NetBufPool` gjer deling mellom trådar til ein kompileringsfeil; mellom kjernar flyttar ein berre `Unbound`, og det råe handtalet den held på er `Send`. Dermed treng ein ikkje atomariske teljarar eller lås, og korrektheten garantteirast av eigedomsrett i staden for synkroniseringsprimalar.
