[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Společný základ sítě hio. Sdílené části jednotlivých transportních backendů umísťuje do jedné vrstvy: in-place parsování adresních literálů, líně vytvářené pooly bufferů pro každé jádro, buildery socket optionů a lineární nezvázané desky socketů, které zatím žádné jádro neadoptovalo.

Rozhraní je navrženo kolem jednojádrového událostního cyklu. `NetCore<D>` drží jeden driver a jeden pool bufferů, `Unbound<D>` označuje nakonfigurovaný, ale neregistrovaný socket, `ToSockAddr` parsuje pouze číselné adresy a nedělá dotazy na doménové názvy.

## Klíčové vlastnosti

- Parsování adres bez alokace: `to_sock_addr` a `first_sock_addr` u `ToSockAddr` parsuje text in-place do `SocketAddr`, nedělá resolve doménových jmen. `SingleAddrIter` ukládá výsledek do `Option<SocketAddr>` na stacku; `size_hint`, `count` i `ExactSizeIterator::len` jsou odvozeny z tohoto jedného pole. Implementováno pro `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` i `&T`; neplatný text vrací `NetError::InvalidAddr`, prázdný zdroj `NetError::EmptyAddr`.
- Líné pooly bufferů: `NetBufPool<D>` používá dva `OnceCell` – jeden pro driver pool pod správou, druhý pro lokální arena pool. `NetBufPool::new` a `NetCore::new` vytvoří jen prázdná sloupce a nealokují buffery; `driver_pool` požádá `NetDriver::buf_pool_new` až při prvním zavolání, při selhání výsledek neschovává a při dalším zavolání zkouší znovu; `local_pool` pool vytvoří pomocí `BufPool::with_cfg` až při prvním zavolání. `alloc(size)` vybere nejmenší `SizeClass`, který pojme `size`; `alloc_class(class)` vyzvedne přímo danou velikostní třídu.
- Hook na úklid s frekvencí 1 Hz: lokální pool se při vytvoření – pokud se už nachází uvnitř `hio_exec::CoreContext` – registruje přes `hio_exec::try_register_reclaim` jako `ReclaimHook`; každosekundní tick úklidu executora pak volá `on_reclaim` a uvolní volnou arena. `is_reclaim_registered` reportuje výsledek registrace; pokud se pool vytvoří mimo kontext, zůstane neregistrovaný a lze ho vytvořit i před spuštěním smyčky. `trim_idle_rss(now_ns)` manuálně spustí stejný úklidový postup, pokud pool už existuje; nevytvořený pool se tím nevytvoří. `NetBufPool` odhlašuje hook při destrukci.
- Lineární nezvázané desky: `Unbound<D>` obalí `NetDriver::UnboundSock`, drží `Domain` a `SockType`, přenáší se přes vlákna by hodnotou. `adopt` spotřebuje desku a na cílovém jádru zavolá `NetDriver::sock_adopt`, takže tentýž deskriptor nelze registrovat dvakrát. `SockOpt` je kopírovatelný builder nad `SockCfg` s metodami `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` a `with_v6_only`. `NetCore<D>` sdílí driver i pool přes dva `Rc`; `clone` jen zvýší referenční počet.
- Nízká vazba a bez synchronizace vláken: crate kromě `thiserror` závisí jen na `hio_trait`, `hio_buf` a `hio_exec`, nezávisí na `hio_sync`, `hio_dns` ani na protokolech crate. `NetBufPool` pomocí `PhantomData<*mut ()>` zachovává `!Send + !Sync`; `NetCore<D>` dědí stejná omezení přes `Rc<NetBufPool<D>>` uvnitř; přes vlákna se jen přenáší vlastnictví `Unbound<D>`. Stav uvnitř poolu je organizován přes `Rc`, `Cell` a `RefCell` – žádné atomické instrukce ani zámky.

## Struktura modulů

- `src/lib.rs`: deklarace modulů, dokumentace na úrovni crate, globální lint omezení a přeposlání z kořene crate.
- `src/error.rs`: větvě selhání `NetError`, alias `Result<T>` a konverze na `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` a všechny implementace adresních zdrojů.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` a `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` a `NetCore<D>`.
- `examples/net_base.rs`: kompletní ukázka parsování adres, líného poolu bufferů a nezvázaných socketů.

## Příklad použití

Následující kompletně spustitelný příklad odpovídá `examples/net_base.rs`:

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

## Kontext návrhu

`ToSocketAddrs` ze standardní knihovny předává text doménovému resolve, který může alokovat i blokovat, a číslicové parsování svazuje s resolve názvů v jedné cestě. `hio_net` se stará jen o číselné adresy: text se in-place předá do `SocketAddr::parse`, doménové názvy nechává na horní vrstvě `hio_dns`. `ToSockAddr` přes trait sjednotí text, `SocketAddr`, tuple adresy a portu i pole jako zdroje; protokolární kód nemusí rozlišovat, co mu volající předal. `SingleAddrIter` umožňuje vrátit i jediný výsledek jako iterator, aniž by se balil do krabice nebo alokoval `Vec`.

Volba poolu bufferů závisí na tom, zda spojení skutečně využívá příjem pod správou. Programy, které jen odesílají a přijímají přes běžné sokety, nepotřebují driver pool; aplikace, která dělá jen malé množství protokolové analýzy, nepotřebuje velké arena. Dva `OnceCell` odloží vytvoření do prvního vypůjčení; samotné `NetBufPool::new` nevytvoří žádnou alokaci v heapu, `NetCore::new` alokuje jen jeden `Rc` pro sdílené desky; selhání `driver_pool` se neseje do sloupce, aby jednorázová dočasná chyba pool neudělala trvale nepoužitelným. Driver pool se backendem alokuje v pevných blocích, lokální pool mapuje arena podle velikostních tříd – liší se účelem, takže se navzájem nevyvolávají.

Arena roste při špičkách provozu; po skončení špičky volné bloky stále drží mapované stránky. Každé jádro už má tick úklidu executora, pool jen musí být registrován jako `ReclaimHook` – nepotřebuje vlastní timer ani pozadové vlákno. Sekundové rozlišení stačí na uvolnění volné paměti a úklid tím není přetěžován. Úklid visí na executoru, ne na poolu: určení volnosti má jednotný zdroj času, pool nedrží timer a nemusí předpokládat, že se nachází v běhající smyčce.

Deskriptor socketu lze registrovat jen jednou – `Unbound` to zapíše do typového systému spotřebním `adopt`: deska se předává by hodnotou, po adoptování originál neexistuje. Stav poolu patří jednomu jádru; `!Send + !Sync` na `NetBufPool` činí sdílení přes vlákna chybou překladu; přes jádra se jen přesouvá `Unbound`, jehož deska je `Send`. Bez atomických počítadel ani zámků – správnost zajišťuje vlastnictví, ne synchronizační primity.
