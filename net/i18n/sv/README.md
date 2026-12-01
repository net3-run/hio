[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio nätverksstackens gemensamma bas. Den placerar de delar som transportbakändena delar på en gemensam nivå: parsning av litterala adresser på plats, per-kärna trögt skapade buffertpooler, socketalternativsbuilder samt linjära socket-handtag som ännu inte är överlåtna till någon kärna.

Gränssnittet är utformat kring en enkärnig evenemangsslinga. `NetCore<D>` håller en drivrutin och en buffertpool, `Unbound<D>` representerar en konfigurerad men ej registrerad socket, och `ToSockAddr` parser endast numeriska adresser utan att utföra DNS-lökningar.

## Huvuddrag

- Nolltilldelningsadressparsning: `ToSockAddr` metoder `to_sock_addr` och `first_sock_addr` parser text på plats till `SocketAddr` utan DNS-klösning. `SingleAddrIter` lagrar resultatet i ett `Option<SocketAddr>` på stacken; `size_hint`, `count` och `ExactSizeIterator::len` härleds alla ur detta enda fält. Implementerat för `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` och `&T`; ogiltig text ger `NetError::InvalidAddr`, tom källa ger `NetError::EmptyAddr`.
- Trög buffertpool: `NetBufPool<D>` använder två `OnceCell` för att separat lagra drivrutinshanterad pool och lokal arena-pool. `NetBufPool::new` och `NetCore::new` skapar endast tomma slot utan att tilldela buffertar; `driver_pool` begär från `NetDriver::buf_pool_new` först vid anrop – misslyckande cachas inte, nästa anrop försöker igen; `local_pool` bygger poolen via `BufPool::with_cfg` först vid anrop. `alloc(size)` väljer den minsta `SizeClass` som rymmer `size`, och `alloc_class(class)` hämtar direkt angiven storlekssklass.
- Återvinningshook med 1 Hz: Om lokal pool skapas inom `hio_exec::CoreContext` registreras den via `hio_exec::try_register_reclaim` som `ReclaimHook`, och executorns sekundvisa återvinnings-tick anropar därefter `on_reclaim` för att frigöra fria arena-block. `is_reclaim_registered` rapporterar registreringsresultatet; skapas poolen utanför en kontext förblir den oregistrerad och kan byggas innan start-slingan. `trim_idle_rss(now_ns)` utlöser manuellt samma återvinningsflöde när poolen redan existerar; en inte skapad pool skapas inte av detta. `NetBufPool` avregistrerar hooken vid destruktion.
- Linjära obundna handtag: `Unbound<D>` kapslar `NetDriver::UnboundSock`, lagrar `Domain` och `SockType`, och flyttas per värde mellan trådar. `adopt` konsumerar handtaget och anropar `NetDriver::sock_adopt` på målkärnan, så samma deskriptor kan inte registreras två gånger. `SockOpt` är en kopierbar builder för `SockCfg` med `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` och `with_v6_only`. `NetCore<D>` delar drivrutin och pool via två `Rc`; `clone` ökar endast referensräknaren.
- Låg koppling och utan trådsynkronisering: Craten är utom `thiserror` endast beroende av `hio_trait`, `hio_buf` och `hio_exec`, ej av `hio_sync`, `hio_dns` eller protokollcrater. `NetBufPool` hålls `!Send + !Sync` via `PhantomData<*mut ()>`, och `NetCore<D>` ärver samma begränsning via den inre `Rc<NetBufPool<D>>`; mellan trådar flyttas endast ägandet av `Unbound<D>`. Pooltillståndet organiseras av `Rc`, `Cell` och `RefCell` – inga atomära instruktioner eller lås.

## Modulstruktur

- `src/lib.rs`: moduldeklarationer, crate-dokumentation, globala lint-begränsningar och rot-omexporter.
- `src/error.rs`: `NetError` felgränar, `Result<T>`-alias och konvertering till `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` och alla adresskällimplementeringar.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` och `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` och `NetCore<D>`.
- `examples/net_base.rs`: fullständig demonstration av adressparsning, trög buffertpool och obundna socketar.

## Användningsexempel

Följande fullt körbara exempel motsvarar `examples/net_base.rs`:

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

## Designbakgrund

Standardbibliotekets `ToSocketAddrs` skickar text till DNS-klösning, kan tilldela minne och blockera, samt binder numerisk och namnklösning på samma sökväg. `hio_net` hanterar endast numeriska adresser: text parses på plats via `SocketAddr::parse`, domännamnsträngar lämnas till `hio_dns` i övre lager. `ToSockAddr` unifierar via ett trait text, `SocketAddr`, adress-port-tuplar och arrayer – protokollkod behöver inte skilja på vilken källa som lämnades. `SingleAddrIter` gör att ett enskilt resultat kan returneras som iterator utan att behöva förboxas eller tilldela en `Vec`.

Val av buffertpool beror på om anslutningen faktiskt använder förvalt mottagande. Program som endast skickar/mottar via vanliga socketar behöver ingen drivrutinspool, och program som bara utför lite protokollanalys behöver ingen stor arena. Två `OnceCell` skjut upp skapandet till första lånet; `NetBufPool::new` självt producerar ingen heap-tilldelning, och `NetCore::new` tilldelar bara en `Rc` för det delade handtaget. `driver_pool` misslyckade resultat skrivs inte in i sloten, så att ett tillfälligt fel inte gör poolen permanent otillgänglig. Drivrutinspoolen allokeras i fasta block av bakändet, lokalpoolen mappar arena per storlekssklass – de har olika ändamål och utlöser inte varandra.

Arenan expanderar vid trafiktoppar; efter toppen upptar fria block fortfarande mappade sidor. Varje kärna har redan executorns återvinnings-tick, så poolen behöver bara registreras som `ReclaimHook` utan att själv ha en timer eller bakgrundstråd. En sekunds granularitet räcker för att återvinna ledigt minne utan att själv bli en belastning. Återvinningen sitter på executorn, inte poolen: frihetsbedömningen har en enhetlig klocka, poolen behöver inte ha en timer eller anta att den är i en körande slinga.

En socket-deskriptor kan endast registreras en gång; `Unbound` skriver in denna begränsning i typsystemet genom konsumtionsbaserad `adopt`: handtaget skickas per värde och existerar inte längre efter övertagande. Pooltillståndet tillhör en kärna, och `NetBufPool` `!Send + !Sync` gör delning mellan trådar till ett kompileringsfel. Mellan kärnor flyttas endast `Unbound`, vars råa handtag är `Send`. Ingen atomär counter eller lock behövs – korrektheten säkerställs av ägande snarare än synkroniseringsprimitiver.
