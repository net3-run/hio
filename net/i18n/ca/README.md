[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

La base comuna del nucli de xarxa de hio. Agrupar en el mateix nivell les parts compartides entre els diferents backends de transport: l'anàlisi in situ de literals d'adreça, els pools de memòria bufer creats de manera pereu per nucli, el constructor d'opcions de socket i els mansos de socket lineals encara no adoptats per cap nucli.

La interfície està dissenyada al voltant d'un bucle d'esdeveniments de nucli únic. `NetCore<D>` manté un driver i un pool de memòria bufer; `Unbound<D>` representa un socket configurat però no registrat; `ToSockAddr` només analitza adreces numèriques, sense consultes de domini.

## Característiques principals

- Anàlisi d'adreces sense allocations: `to_sock_addr` i `first_sock_addr` de `ToSockAddr` analitzen el text in situ com a `SocketAddr`, sense resolució de noms de domini. `SingleAddrIter` emmagatzema el resultat en un `Option<SocketAddr>` a la pila; `size_hint`, `count` i `ExactSizeIterator::len` es deriven d'aquest sol camp. S'implementa per a `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` i `&T`; un text no vàlid retorna `NetError::InvalidAddr` i una font buida retorna `NetError::EmptyAddr`.
- Pool de memòria bufer pereu: `NetBufPool<D>` utilitza dos `OnceCell` per emmagatzemar respectivament el pool administrat pel driver i el pool local d'arena. `NetBufPool::new` i `NetCore::new` només creen llocs buits sense assignar memòria bufer; `driver_pool` només sol·licita a `NetDriver::buf_pool_new` en la primera cridada, un error no es memoritza i la cridada següent torna a intentar-ho; `local_pool` només crea el pool amb `BufPool::with_cfg` en la primera cridada. `alloc(size)` tria el `SizeClass` mínim que pot contenir `size`; `alloc_class(class)` agafa directament la classe de mida indicada.
- Ganxet de recuperació de 1 Hz: si en crear el pool local s'ha entrat a `hio_exec::CoreContext`, es registra com a `ReclaimHook` mitjançant `hio_exec::try_register_reclaim`, i el tick de recuperació per segon de l'executor crida a continuació `on_reclaim` per alliberar l'arena inactiva. `is_reclaim_registered` informa del resultat del registre; si no s'ha entrat al context, el pool roman no registrat i es pot crear abans del bucle d'inici. `trim_idle_rss(now_ns)` dispara manualment el mateix procés de recuperació quan el pool ja existeix; un pool no creat no es crea per això; en treure `NetBufPool` de memòria, el ganxet es desregistra.
- Mansos de socket lineals no lligats: `Unbound<D>` empaqueta `NetDriver::UnboundSock`, emmagatzema `Domain` i `SockType`, i es mou entre fils per valor. `adopt` consumeix el manto i crida a `NetDriver::sock_adopt` al nucli de destinació, de manera que el mateix descripteur no es pot registrar dues vegades. `SockOpt` és un constructor còpia de `SockCfg` que ofereix `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` i `with_v6_only`. `NetCore<D>` comparteix el driver i el pool amb dos `Rc`; `clone` només incrementa el comptador de referències.
- Bassa acoplament i sense sincronització entre fils: el crate depèn, a part de `thiserror`, només de `hio_trait`, `hio_buf` i `hio_exec`; no depèn de `hio_sync`, `hio_dns` ni de cap crate de protocol. `NetBufPool` utilitza `PhantomData<*mut ()>` per mantenir `!Send + !Sync`; `NetCore<D>` hereta aquesta mateixa restricció a través del `Rc<NetBufPool<D>>` que conté; entre fils només es mou la titularitat de `Unbound<D>`. L'estat del pool s'organitza amb `Rc`, `Cell` i `RefCell`, sense instruccions atòmiques ni locks.

## Estructura de mòduls

- `src/lib.rs`: declaracions de mòduls, documentació a nivell de crate, restriccions globals de lint i reexportacions des de l'arrel de la crate.
- `src/error.rs`: branques d'error de `NetError`, àlies de `Result<T>` i conversió a `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` i totes les implementacions de fonts d'adreça.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` i `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` i `NetCore<D>`.
- `examples/net_base.rs`: demostració completa de l'anàlisi d'adreces, del pool de memòria bufer pereu i dels sockets no lligats.

## Exemple d'ús

L'exemple següent, completament executable, correspon a `examples/net_base.rs`:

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

## Contexte de disseny

El `ToSocketAddrs` de la biblioteca estàndard passa el text a la resolució de noms de domini, que pot fer allocations i pot bloquejar, i a més lliga l'anàlisi numèrica i la resolució de noms en el mateix camí. `hio_net` només gestiona adreces numèriques: el text es passa in situ a `SocketAddr::parse`, i les cadenes de nom de domini es deixen a `hio_dns` de cap superior. `ToSockAddr` unifica amb un trait fonts com a text, `SocketAddr`, tuples d'adreça i port i matrius, de manera que el codi de protocol no necessita distingir quin tipus ha donat el cridant; `SingleAddrIter` permet retornar un únic resultat en forma d'iterator, sense embolat ni assignar un `Vec`.

La elecció del pool de memòria bufer depèn de si la connexió realment utilitza recepció administrada. Un programa que només emet i rep per sockets normals no necessita el pool del driver, i un programa que fa poca anàlisi de protocol tampoc necessita blocs d'arena grans. Dos `OnceCell` aplacen el moment de creació fins al primer préstec; `NetBufPool::new` no genera cap assignació a la pila, i `NetCore::new` només assigna un `Rc` pel manto compartit; el resultat d'un error de `driver_pool` no s'escriu al lloc, per evitar que un error transitori faci que el pool sigui permanentment no disponible. El pool del driver s'assigna pel backend en blocs fixos, i el pool local mapea arenas per classe de mida; tenen usos diferents, per tant no es desencadenen mutuament.

L'arena s'expandeix en picos de trànsit, i quan el pic acaba els blocs inactius continuen ocupant pàgines mapejades. Cada nucli ja té el tick de recuperació de l'executor, i el pool només necessita registrar-se com a `ReclaimHook`, sense haver de portar un temporitzador ni un fil en segon pla; una granularitat d'un segon és prou per recuperar memòria inactiva sense que la pròpia recuperació sigui una càrrega. La recuperació penja de l'executor i no del pool: la detecció d'inactivitat té una font de rellotge unificada, el pool no necessita mantenir un temporitzador ni suposar que està dins d'un bucle en execució.

Un descripteur de socket només es pot registrar una vegada; `Unbound` incorpora aquesta restricció al sistema de tipus mitjançant `adopt` de consum: el manto es passa per valor i, un cop adoptat, el valor original ja no existeix. L'estat del pool pertany a un sol nucli; `!Send + !Sync` de `NetBufPool` converteix el compartir entre fils en un error de compilació; entre nuclis només es mou `Unbound`, i el manto original que conté és `Send`. Així no calen comptadors atòmics ni locks; la correcció està garantida per la titularitat, no per primitives de sincronització.
