[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Base común da pila de rede hio. Agrupa na mesma capa as partes compartidas polos distintos backends de transporte: análise in situ de literais de enderezo, pool de búfers creados con perezosidade por núcleo, construtor de opcións de soquete e asas lineais de soquete aínda sen ser adoptadas por ningún núcleo.

A interfase está deseñada arredor dun bucle de eventos de un único núcleo. `NetCore<D>` mantén un driver e un pool de búfers, `Unbound<D>` representa un soquete configurado pero non rexistrado e `ToSockAddr` só analiza enderezos numéricos, sen realizar consultas de nomes de dominio.

## Características principais

- Análise de enderezos sen asignación: `to_sock_addr` e `first_sock_addr` de `ToSockAddr` analizan o texto in situ para producir `SocketAddr`, sen resolución de nomes de dominio. `SingleAddrIter` garde o resultado nun `Option<SocketAddr>` na pila; `size_hint`, `count` e `ExactSizeIterator::len` dedúcense todos dun único campo. Implementado para `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` e `&T`; texto illícito devolve `NetError::InvalidAddr` e orixe baleira devolve `NetError::EmptyAddr`.
- Pool de búfers con perezosidade: `NetBufPool<D>` emprega dous `OnceCell` para gardar por separado o pool xestionado polo driver e o pool local de arena. `NetBufPool::new` e `NetCore::new` só crean slots baleiros, sen asignar búfers; `driver_pool` só pide a `NetDriver::buf_pool_new` na primeira chamada, sen cachear o fallo, tentando de novo na chamada seguinte; `local_pool` só crea o pool con `BufPool::with_cfg` na primeira chamada. `alloc(size)` escolle a menor `SizeClass` que quepa `size` e `alloc_class(class)` toma directamente a clase de tamaño indicada.
- Gancho de recollida a 1 Hz: se o pool local xa está dentro dun `hio_exec::CoreContext` ao crearse, rexístrase como `ReclaimHook` a través de `hio_exec::try_register_reclaim` e o tick de recollida por segundo do executor enseguida chama a `on_reclaim` para liberar a arena ociosa. `is_reclaim_registered` informa do resultado do rexistro; sen estar dentro dun contexto, o pool permanece non rexistrado e pode crearse antes do bucle de arranque. `trim_idle_rss(now_ns)` dispara manualmente o mesmo fluxo de recollida cando o pool xa existe; un pool sen crear non se creará por este motivo; `NetBufPool` desrexistra o gancho ao ser destruído.
- Asas non ligadas lineais: `Unbound<D>` encapsula `NetDriver::UnboundSock`, gardando `Domain` e `SockType`, e móvese por valor entre fíos. `adopt` consome a asa e chama a `NetDriver::sock_adopt` no núcleo obxectivo, de modo que o mesmo descritor non pode rexistrarse dúas veces. `SockOpt` é un construtor copiábel de `SockCfg` que ofrece `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` e `with_v6_only`. `NetCore<D>` usa dous `Rc` para compartir o driver e o pool; `clone` só incrementa o recuento de referencias.
- Baixo acoplamento e sen sincronización de fíos: o crate só depende, alén de `thiserror`, de `hio_trait`, `hio_buf` e `hio_exec`, sen depender de `hio_sync`, `hio_dns` nin crates de protocolo. `NetBufPool` usa `PhantomData<*mut ()>` para manter `!Send + !Sync` e `NetCore<D>` herda a mesma restrición a través do `Rc<NetBufPool<D>>` contido; entre fíos só se move a posesión de `Unbound<D>`. O estado interno do pool organízase con `Rc`, `Cell` e `RefCell`, sen instrucións atómicas nin candos.

## Estrutura de módulos

- `src/lib.rs`: declaracións de módulos, documentación a nivel de crate, restricións de lint globais e reexportacións na raíz do crate.
- `src/error.rs`: rama de fallo de `NetError`, alias de `Result<T>` e conversión a `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` e todas as implementacións de orixes de enderezo.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` e `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` e `NetCore<D>`.
- `examples/net_base.rs`: demostración completa de análise de enderezos, pool de búfers con perezosidade e soquetes non ligados.

## Exemplos de uso

O seguinte exemplo completo e executábel corresponde a `examples/net_base.rs`:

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

## Contexto de deseño

O `ToSocketAddrs` da biblioteca estándar pasa o texto á resolución de nomes de dominio, pode asignar, pode bloquear, e ata a análise numérica coa de nomes nunha mesma vía. `hio_net` só asume enderezos numéricos: o texto pásase in situ a `SocketAddr::parse` e as cadeas de nomes de dominio quedan para a capa superior `hio_dns`. `ToSockAddr` usa un trait para unificar texto, `SocketAddr`, tuplas de enderezo e porto e arrays; o código de protocolo non precisa distinguir cal é a orixe que forneceu o chamador. `SingleAddrIter` permite devolver un único resultado en forma de iterator, sen ter que encapsular nun caixón nin asignar un `Vec`.

A elección do pool de búfers depende de se a conexión realmente usa recepción xestionada. Un programa que só envía e recibe por soquetes ordinarios non precisa un pool do driver, nin un programa que fai pouco de análise de protocolo precisa arenas grandes. Dous `OnceCell` pospoñen a creación ao primeiro préstamo; `NetBufPool::new` en si non xera asignación na pila, e `NetCore::new` só asina un `Rc` para a asa compartida; o resultado de fallo de `driver_pool` non se escribe no slot, evitando que un erro transitorio deixe o pool permanentemente indispoñible. O pool do driver asigna en bloques de tamaño fixo por backend e o pool local mapea arenas por clase de tamaño; ambos teñen usos distintos, polo que non se disparan mutuamente.

A arena exéndese durante picos de tráfico e, rematado o pico, os bloques ociosos seguen ocupando páxinas mapeadas. Cada núcleo xa ten un tick de recollida do executor; o pool só precisa rexistrarse como `ReclaimHook`, sen ter que levar un cronómetro nin un fío de segundo plano; un grao dun segundo chega para recoller memoria ociosa sen facer que a propia recollida sexa unha carga. A recollida está acoplada ao executor e non ao pool: a determinación de ociosidade ten unha fonte de reloxo unificada, o pool non precisa gardar un cronómetro nin asumir que está dentro dun bucle en execución.

Un descritor de soquete só pode rexistrarse unha vez; `Unbound` usa un `adopt` consumtivo para escribir esta restrición no sistema de tipos: a asa pásase por valor e, unha vez adoptada, o valor orixinal deixa de existir. O estado do pool pertence a un único núcleo; o `!Send + !Sync` de `NetBufPool` fai que compartir entre fíos sexa un erro de compilación; entre núcleos só se move `Unbound`, cuxo descritor orixinal é `Send`. Así, sen contadores atómicos nin candos, a corrección garántese pola posesión e non por primitivas de sincronización.
