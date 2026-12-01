[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Spoločný fundament sieťového stacku hio. Do rovnakej vrstvy umiestňuje komponenty zdieľané všetkými transportnými backendmi: in-place analýzu literálov adries, po jadrách lenivo vytvárané pooly buffrov, staviteľ volieb socketu a lineárne deskriptory socketov, ktoré ešte žiadne jadro neprevzalo.

Rozhranie je navrhnuté okolo event loopu jedného jadra. `NetCore<D>` drží jeden driver a jeden pool buffrov, `Unbound<D>` reprezentuje skonfigurovaný, ale nezaregistrovaný socket a `ToSockAddr` analyzuje iba číselné adresy – bez hľadania domén.

## Kľúčové vlastnosti

- Analýza adries bez alokácie: `to_sock_addr` a `first_sock_addr` v `ToSockAddr` analyzujú text in-place do `SocketAddr` bez rozlíčovania domén. `SingleAddrIter` ukladá výsledok v `Option<SocketAddr>` na zásobníku; `size_hint`, `count` aj `ExactSizeIterator::len` sú odvodené z tohto jedného poľa. Implementované pre `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` a `&T`; neplatný text vráti `NetError::InvalidAddr`, prázdny zdroj vráti `NetError::EmptyAddr`.
- Lenivý pool buffrov: `NetBufPool<D>` pomocou dvoch `OnceCell` ukladá pool spravovaný driverom a lokálny arena pool. `NetBufPool::new` a `NetCore::new` vytvoria iba prázdne sloty, nealokujú buffery; `driver_pool` po prvýkrát požaduje z `NetDriver::buf_pool_new` až pri prvom volaní – zlyhanie sa neukladá do cache, ďalšie volanie sa opäť skúša; `local_pool` vytvorí pool prostredníctvom `BufPool::with_cfg` až pri prvom volaní. `alloc(size)` vyberie najmenší `SizeClass`, ktorý zmestí `size`; `alloc_class(class)` priamo vezme zadanú triedu veľkosti.
- Háčik na uvoľňovanie 1 Hz: ak lokálny pool vznikne počas toho, ako sme už v `hio_exec::CoreContext`, zaregistruje sa ako `ReclaimHook` cez `hio_exec::try_register_reclaim`; sekundový tick na uvoľňovanie vykonávača následne volá `on_reclaim` a uvoľní voľnú arena. `is_reclaim_registered` hlási výsledok registrácie; mimo kontextu pool ostane neregistrovaný, takže ho možno vytvoriť ešte pred spustením slučky. `trim_idle_rss(now_ns)` manuálne spustí ten istý proces uvoľňovania, ak pool už existuje; pool, ktorý sa ešte nevznikol, sa tým nevznikne; `NetBufPool` odregistruje háčik pri zrušení.
- Lineárny nezviazaný deskriptor: `Unbound<D>` obalí `NetDriver::UnboundSock`, ukladá `Domain` a `SockType` a presúva sa ako hodnota cez vlákna. `adopt` spotrebuje deskriptor a v cieľovom jadre volá `NetDriver::sock_adopt` – ten istý popisovač sa preto nedá zaregistrovať dvakrát. `SockOpt` je kopírovateľný staviteľ pre `SockCfg`, ktorý ponúka `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` a `with_v6_only`. `NetCore<D>` zdieľa driver a pool cez dva `Rc`; `clone` iba zvýši referenčný počet.
- Nízka prepojenosť a bez synchronizácie vlákien: crate okrem `thiserror` závisí iba od `hio_trait`, `hio_buf` a `hio_exec`; nezávisí od `hio_sync`, `hio_dns` ani od protokolových crate. `NetBufPool` pomocou `PhantomData<*mut ()>` ostáva `!Send + !Sync`; `NetCore<D>` dedí tú istú obmedzenie cez svoj `Rc<NetBufPool<D>>`; cez vlákna sa presúva iba vlastníctvo `Unbound<D>`. Stav poolu je usporiadaný cez `Rc`, `Cell` a `RefCell`; žiadne atomické inštrukcie ani zámky.

## Štruktúra modulov

- `src/lib.rs`: deklarácie modulov, dokumentácia na úrovni crate, globálne lint obmedzenia a re-exports na koreni crate.
- `src/error.rs`: zlyhané vetvy `NetError`, alias `Result<T>` a konverzia na `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` a všetky implementácie zdrojov adries.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` a `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` a `NetCore<D>`.
- `examples/net_base.rs`: kompletná ukážka analýzy adries, lenivých poolov buffrov a nezviazaných socketov.

## Príklady použitia

Nasledujúci kompletný spustiteľý príklad zodpovedá `examples/net_base.rs`:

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

## Dizajnové pozadie

Štandardná knižnica `ToSocketAddrs` odovzdáva text rozlíčovaniu domén, čo môže vyžadovať alokáciu a môže blokovať, a pritom spája číselnú analýzu s rozlíovaním mení na tej istej ceste. `hio_net` sa venuje iba číselným adresám: text sa in-place odovzdá `SocketAddr::parse`, reťazce doménových mien sa ponechajú vyššej úrovni `hio_dns`. `ToSockAddr` pomocou trait ujednotí text, `SocketAddr`, dvojice adresa-port a polia; kód protokolu tak nemusí rozlišovať, v akom formate volajúci predal údaj. `SingleAddrIter` umožňuje vrátiť jediný výsledok v podobe iterátora bez boxovania ani alokovania `Vec`.

Výber poolu buffrov závisí od toho, či spoje skutočne používajú spravované prijímanie. Programy, ktoré len posielajú a prijímajú cez bežné sockety, nepotrebujú driver pool; programy, ktoré robia iba malé množstvo analýzy protokolu, nepotrebujú veľké arena. Dva `OnceCell` odložia vytvorenie až do prvej požičania; `NetBufPool::new` samo o sebe nevytvorí heap alokáciu; `NetCore::new` alokuje iba jeden `Rc` pre zdieľanú referenciu. Zlyhanie `driver_pool` sa nepíše do slotu, aby jednorazová chyba nespôsobila trvalo nedostupný pool. Driver pool sa alokuje backendom v pevných počtoch blokov, lokálny pool mapuje arena podľa triedy veľkosti – slúžia rôznemu účelu, preto sa navzájom nespúšťajú.

Arena sa rozširuje pri záťaže; po skončení záťaže voľné bloky stále zaujímajú mapované stránky. Každé jadro už má tick na uvoľňovanie vykonávača; pool sa stačí zaregistrovať ako `ReclaimHook` – nepotrebuje vlastný časovač ani pozadie vlákno. Sekundová granularita stačí na zber voľnej pamäte, aby uvoľňovanie nebolo samo o sebe záťažou. Uvoľňovanie je pripojené k vykonávaču, nie k poolu: detekcia voľného stavu má jednotný zdroj času, pool sa nemusí držať časovača ani predpokladať, že sa nachádza v bežiacej slučke.

Popisovač socketu sa dá zaregistrovať iba raz; `Unbound` túto obmedzenie zakóduje do systému typov prostredníctvom spotrebujúceho `adopt`: deskriptor sa prenáša ako hodnota, po prevzatí sa pôvodná hodnota už neexistuje. Stav poolu patrí jedinému jadru; `!Send + !Sync` v `NetBufPool` urobí zdieľanie cez vlákna chybou kompilácie; cez jadrá sa presúva iba `Unbound`, ktorého raw deskriptor je `Send`. To nevyžaduje žiadne atomické počítadlá ani zámky; správnosť je garantovaná vlastníctvom, nie synchronizačnými prvkami.
