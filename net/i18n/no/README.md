[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Det felles fundamentet for hio-nettstacken. Den plasserer de delene som deles mellom de ulike transportbakkendene i ett felles lag: in-place-parsning av adresseliteraler, bufferpooler som initialiseres late per kjerne, socket-options-byggener og lineære socket-håndtak som ennå ikke er overtatt av noen kjerne.

Grensesnittene er utformet rundt en enkjernet hendelsesløkke. `NetCore<D>` holder en driver og en bufferpool, `Unbound<D>` representerer en konfigurert men ikke registrert socket, og `ToSockAddr` parserer kun numeriske adresser uten domenenavnssøk.

## Sentrale egenskaper

- Null-allokerende adressparsning: `to_sock_addr` og `first_sock_addr` i `ToSockAddr` parserer tekst in place til `SocketAddr` uten domenenavnspes. `SingleAddrIter` lagrer resultatet i en på-stack `Option<SocketAddr>`, og `size_hint`, `count` og `ExactSizeIterator::len` utledes alle fra dette ene feltet. Implementert for `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` og `&T`; ugyldig tekst gir `NetError::InvalidAddr`, tom kilde gir `NetError::EmptyAddr`.
- Late bufferpooler: `NetBufPool<D>` bruker to `OnceCell`-instanser for henholdsvis driver-styrte pool og lokal arena-pool. `NetBufPool::new` og `NetCore::new` etablerer bare tomme plaser uten å allokere bufferer; `driver_pool` ber først `NetDriver::buf_pool_new` om en pool ved første kall, og feil lagres ikke—neste kall forsøkes på nytt; `local_pool` etablerer poolen med `BufPool::with_cfg` ved første kall. `alloc(size)` velger den minste `SizeClass` som rommer `size`, mens `alloc_class(class)` henter den angitte strelase direkte.
- 1 Hz-henvistningshook: Dersom den lokale poolen lages innenfor en `hio_exec::CoreContext`, registreres den som `ReclaimHook` via `hio_exec::try_register_reclaim`, og eksekutoras 1 Hz-henvistningstikk ruster deretter `on_reclaim` for å frigjøre idle arenaer. `is_reclaim_registered` rapporterer registreringsresultatet; dersom konteksten ikke er aktiv, forblir poolen uregistrert og kan etableres før startløkken. `trim_idle_rss(now_ns)` utløser samme henvistningsprosess manuelt når poolen eksisterer; en ikke-etablert pool lages ikke som et resultat. `NetBufPool` avregistrerer hooken ved dekonstruksjon.
- Lineære ubundne håndtak: `Unbound<D>` kapsler `NetDriver::UnboundSock` og lagrer `Domain` og `SockType`, og flyttes som verdi mellom tråder. `adopt` forbruker håndtaket og kaller `NetDriver::sock_adopt` på målkjernen, slik at samme deskriptor ikke kan registreres to ganger. `SockOpt` er en kopierbar bygger for `SockCfg` og tilbyr `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` og `with_v6_only`. `NetCore<D>` deler driver og pool via to `Rc`-instanser, og `clone` øker kun referansetallet.
- Lav kople og ingen trådsynkronisering: Crate-et avhenger utover `thiserror` kun av `hio_trait`, `hio_buf` og `hio_exec`, ikke av `hio_sync`, `hio_dns` eller protokoll-crate-et. `NetBufPool` bruker `PhantomData<*mut ()>` for å opprettholde `!Send + !Sync`, og `NetCore<D>` arver samme begrensning via den innebygde `Rc<NetBufPool<D>>`; tverrtrådsflytting gjelder kun eierskapet til `Unbound<D>`. Tilstanden i poolen organiseres med `Rc`, `Cell` og `RefCell`—ingen atomare instruksjoner eller låser.

## Modulstruktur

- `src/lib.rs`: Modulliering, crate-nivå-dokumentasjon, globale lint-begrensninger og crate-rot-re-eksporteringer.
- `src/error.rs`: Feilgreiene til `NetError`, `Result<T>`-alias og konvertering til `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` og alle adresskildekjeldene.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` og `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` og `NetCore<D>`.
- `examples/net_base.rs`: Fullstendig demonstrasjon av adressparsning, late bufferpooler og ubundne sokker.

## Brukseksempel

Følgende fullt kjørbart eksempel samsvarer med `examples/net_base.rs`:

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

Standardbibliotekets `ToSocketAddrs` overgir tekst til domenenavnspes, kan allokere, kan blokkes, og binder numerisk parsning og navnparsing til samme codepath. `hio_net` tar kun ansvar for numeriske adresser: tekst overgis in place til `SocketAddr::parse`, mens domenenavnsstrenger overlates til `hio_dns` i lag over. `ToSockAddr` bruker et trait for å forene tekst, `SocketAddr`, adresse/port-tupler og arrayer som kildekjelder, slik at protokollkode ikke trenger å skilte på kilde-type; `SingleAddrIter` gjør at ett enkelt resultat kan leveres som iterator uten boxing eller `Vec`-allokering.

Valget av bufferpool avhenger av om forbindelsen faktisk bruker driver-styrt mottak. Programmer som kun sender og mottar vanlige sokker trenger ingen driver-pool, og programmer som kun utfører begrenset protokollanalyse trenger ingen store arenaer. To `OnceCell`-instanser utsetter etablering til første lån; `NetBufPool::new` selve skaper ingen heap-alloceringer, og `NetCore::new` allokerer kun én `Rc` for delt håndtak. `driver_pool`-feil lagres ikke i plassen, for å unngå at ett transient feilgjennomgang gjører poolen permanent utilgjengelig. Driver-poolen allokates i faste blokkstørrelser av bakkenden, mens lokal poolen mapper arenaer per størrelsesklasse—de to har ulike formål og utløser ikke hverandre.

Arenaer vokser under trafikk-topp, og idle blokker okkuperer fremdeles kartlagte sider etter toppen. Siden hver kjerne allerede har eksekutoras henvistningstikk, trenger poolen kun å registreres som `ReclaimHook`—ingen egen timer eller bakgrunnstråd. Ett sekunds oppløsning er tilstrekkelig for å hente tilbake idle minne uten at henvistningen i seg selv blir en belastning. Henvistning er koblet til eksekutoren, ikke poolen: idle-bestemmelse har en felles klokkekilde, poolen trenger ikke å inneha en timer, og den forutsetter ikke at den befinner seg i en kjørende løkke.

Socket-deskriptorer kan kun registreres én gang. `Unbound` bruker forbrukende `adopt` for å skrive denne begrensningen inn i typesystemet: håndtaket overgis som verdi, og etter overtakelse eksisterer originalverdien ikke lenger. Pooltilstand tilhører én kjerne; `!Send + !Sync` på `NetBufPool` gjør tverrtrådsdeling til en kompilasjonsfeil. Tverrtrådsflytting gjelder kun `Unbound`, hvis råe håndtak er `Send`. Dette krever ingen atomare tellere eller låser—korrekthet garanteres av eierskap, ikke synkroniseringsprimitiver.
