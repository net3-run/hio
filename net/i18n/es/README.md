[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Base común del stack de red de hio. Agrupa en una misma capa las partes que comparten los distintos backends de transporte: resolución in situ de literales de dirección, pools de búferes creados de forma perezosa por núcleo, constructor de opciones de socket y manejadores de socket lineales aún no adoptados por ningún núcleo.

La interfaz está diseñada en torno a un bucle de eventos de un solo núcleo. `NetCore<D>` mantiene un driver y un pool de búferes; `Unbound<D>` representa un socket configurado pero no registrado; `ToSockAddr` solo resuelve direcciones numéricas y no realiza consultas de nombre de dominio.

## Características principales

- Resolución de direcciones sin asignación: `to_sock_addr` y `first_sock_addr` de `ToSockAddr` resuelven el texto in situ a `SocketAddr` sin realizar resolución de nombres de dominio. `SingleAddrIter` almacena el resultado en un `Option<SocketAddr>` sobre la pila; `size_hint`, `count` y `ExactSizeIterator::len` se derivan todos de ese único campo. Se han implementado `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` y `&T`; un texto inválido devuelve `NetError::InvalidAddr`, y una fuente vacía devuelve `NetError::EmptyAddr`.
- Pool de búferes perezoso: `NetBufPool<D>` utiliza dos `OnceCell` para guardar por separado el pool gestionado por el driver y el pool de arena local. `NetBufPool::new` y `NetCore::new` solo crean ranuras vacías, no asignan búferes; `driver_pool` solo solicita al driver vía `NetDriver::buf_pool_new` en su primera llamada, y un fallo no se cachea: la siguiente llamada reintenta; `local_pool` solo crea el pool con `BufPool::with_cfg` en su primera llamada. `alloc(size)` elige la `SizeClass` más pequeña que pueda contener `size`; `alloc_class(class)` toma directamente la clase de tamaño indicada.
- Hook de recuperación a 1 Hz: si el pool local se crea dentro de un `hio_exec::CoreContext`, se registra como `ReclaimHook` mediante `hio_exec::try_register_reclaim`; el tick de recuperación por segundo del executor invoca entonces `on_reclaim` para liberar las arenas inactivas. `is_reclaim_registered` informa del resultado del registro; si no se está en contexto, el pool permanece sin registrar y puede crearse antes del bucle de arranque. `trim_idle_rss(now_ns)` dispara manualmente el mismo flujo de recuperación solo si el pool ya existe; un pool que no se ha creado no se crea por este medio. La destrucción de `NetBufPool` cancela el hook.
- Manejador lineal no vinculado: `Unbound<D>` encapsula `NetDriver::UnboundSock`, conserva `Domain` y `SockType`, y se mueve por valor entre hilos. `adopt` consume el manejador e invoca `NetDriver::sock_adopt` en el núcleo destino, por lo que el mismo descriptor no puede registrarse dos veces. `SockOpt` es un builder copiable de `SockCfg` que ofrece `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` y `with_v6_only`. `NetCore<D>` comparte el driver y el pool mediante dos `Rc`; `clone` solo incrementa el recuento de referencias.
- Bajo acoplamiento y sin sincronización por hilos: el crate solo depende de `hio_trait`, `hio_buf` y `hio_exec` (además de `thiserror`), sin depender de `hio_sync`, `hio_dns` ni ningún crate de protocolo. `NetBufPool` usa `PhantomData<*mut ()>` para mantener `!Send + !Sync`; `NetCore<D>` hereda esa misma restricción a través del `Rc<NetBufPool<D>>` que contiene. Entre hilos solo se mueve la propiedad de `Unbound<D>`. El estado del pool se organiza con `Rc`, `Cell` y `RefCell`, sin instrucciones atómicas ni locks.

## Estructura de módulos

- `src/lib.rs`: declaraciones de módulos, documentación a nivel de crate, restricciones globales de lint y reexportaciones en la raíz del crate.
- `src/error.rs`: ramas de fallo de `NetError`, alias `Result<T>` y conversión a `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` y todas las implementaciones de fuente de dirección.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` y `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` y `NetCore<D>`.
- `examples/net_base.rs`: demostración completa de resolución de direcciones, pool de búferes perezoso y sockets no vinculados.

## Ejemplo de uso

El siguiente ejemplo completo y ejecutable corresponde a `examples/net_base.rs`:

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

## Contexto de diseño

`ToSocketAddrs` de la biblioteca estándar entrega el texto al resuelve de nombres de dominio, lo que puede implicar asignaciones y bloqueos, y además acopla la resolución numérica con la de nombres en un mismo camino. `hio_net` solo se encarga de direcciones numéricas: el texto se pasa in situ a `SocketAddr::parse`, y las cadenas de nombres de dominio se delegan al `hio_dns` de capas superiores. `ToSockAddr` usa un trait para unificar textos, `SocketAddr`, tuplas de dirección y puerto y arrays entre otras fuentes, de modo que el código de protocolo no necesita distinguir qué tipo ha proporcionado el llamador. `SingleAddrIter` permite que un resultado único se devuelva también en forma de iterador, sin necesidad de boxing ni asignación de `Vec`.

La elección del pool de búferes depende de si la conexión realmente usa recepción gestionada. Un programa que solo envía y recibe por sockets comunes no necesita el pool del driver, y un programa que solo hace un poco de análisis de protocolo tampoco necesita arenas grandes. Los dos `OnceCell` retrasan la creación hasta el primer préstamo; `NetBufPool::new` en sí no produce asignaciones en heap, y `NetCore::new` solo asigna un `Rc` para el manejador compartido. El resultado de fallo de `driver_pool` no se escribe en la ranura, evitando que un error transitorio haga que el pool quede permanentemente inutilizable. El pool del driver se asigna por bloques fijos por parte del backend, y el pool local mapea arenas por clase de tamaño; dado que ambos tienen usos distintos, no se disparan mutuamente.

La arena se expande durante picos de tráfico, pero tras el pico los bloques inactivos siguen ocupando páginas mapeadas. Cada núcleo ya tiene un tick de recuperación del executor; el pool solo necesita registrarse como `ReclaimHook`, sin llevar su propio temporizador ni un hilo en segundo plano. Una granularidad de un segundo es suficiente para recuperar memoria inactiva sin que la propia recuperación se convierta en una carga. La recuperación se ancla al executor en lugar de al pool: el criterio de inactividad tiene una fuente de reloj unificada, y el pool no necesita conservar un temporizador ni asumir que está dentro de un bucle en ejecución.

Un descriptor de socket solo puede registrarse una vez; `Unbound` expresa esta restricción en el sistema de tipos mediante un `adopt` de consumo: el manejador se pasa por valor y, tras la adopción, el valor original deja de existir. El estado del pool pertenece a un solo núcleo; el `!Send + !Sync` de `NetBufPool` convierte el compartir entre hilos en un error de compilación. Entre núcleos solo se mueve `Unbound`, cuyo descriptor subyacente es `Send`. Así no hacen falta contadores atómicos ni locks: la corrección está garantizada por la propiedad, no por primitivas de sincronización.
