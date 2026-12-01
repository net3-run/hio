[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Alicerce comum da pilha de rede hio. Agrupa em uma única camada as partes compartilhadas entre os backends de transporte: resolução in situ de literais de endereço, pools de buffers criados de forma preguiçosa por núcleo, construtores de opções de soquete e handles lineares de soquete ainda não assumidos por nenhum núcleo.

A interface é projetada em torno de um loop de eventos de núcleo único. `NetCore<D>` detém um driver e um pool de buffers; `Unbound<D>` representa um soquete configurado, porém não registrado; `ToSockAddr` apenas resolve endereços numéricos, sem consulta de nome de domínio.

## Características principais

- Resolução de endereços sem alocação: `to_sock_addr` e `first_sock_addr` do `ToSockAddr` resolvem texto in situ para `SocketAddr`, sem resolução de nomes de domínio. `SingleAddrIter` armazena o resultado em um `Option<SocketAddr>` na pilha; `size_hint`, `count` e `ExactSizeIterator::len` são derivados deste único campo. Implementações disponíveis para `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` e `&T`; texto inválido retorna `NetError::InvalidAddr`, origem vazia retorna `NetError::EmptyAddr`.
- Pool de buffers preguiçoso: `NetBufPool<D>` usa dois `OnceCell` para armazenar separadamente o pool gerenciado pelo driver e o pool de arena local. `NetBufPool::new` e `NetCore::new` apenas criam slots vazios, sem alocar buffers; `driver_pool` só solicita ao `NetDriver::buf_pool_new` na primeira chamada, falhas não são em cache e a próxima chamada tenta novamente; `local_pool` só cria o pool com `BufPool::with_cfg` na primeira chamada. `alloc(size)` seleciona a menor `SizeClass` que acomode `size`; `alloc_class(class)` pega diretamente a classe de tamanho especificada.
- Gancho de reclaims a 1 Hz: se o pool local for criado já dentro de um `hio_exec::CoreContext`, ele se registra como `ReclaimHook` via `hio_exec::try_register_reclaim`, e o tick de reclaims por segundo do executor chama `on_reclaim` para liberar arenas ociosas. `is_reclaim_registered` reporta o resultado do registro; fora de contexto, o pool permanece não registrado, permitindo criá-lo antes do loop de inicialização. `trim_idle_rss(now_ns)` dispara manualmente o mesmo fluxo de reclaims quando o pool já existe, mas não cria pools inexistentes; `NetBufPool` desregistra o gancho na destruição.
- Handle linear não vinculado: `Unbound<D>` encapsula `NetDriver::UnboundSock`, guardando `Domain` e `SockType`, movido por valor entre threads. `adopt` consome o handle e chama `NetDriver::sock_adopt` no núcleo de destino, de modo que o mesmo descritor não pode ser registrado duas vezes. `SockOpt` é um construtor copiável de `SockCfg`, oferecendo `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` e `with_v6_only`. `NetCore<D>` compartilha driver e pool via dois `Rc`; `clone` apenas incrementa a contagem de referência.
- Baixo acoplamento e sem sincronização de threads: além de `thiserror`, o crate depende apenas de `hio_trait`, `hio_buf` e `hio_exec`, sem depender de `hio_sync`, `hio_dns` ou crates de protocolo. `NetBufPool` usa `PhantomData<*mut ()>` para manter `!Send + !Sync`; `NetCore<D>` herda a mesma restrição via o `Rc<NetBufPool<D>>` internamente; entre threads apenas a propriedade de `Unbound<D>` é movida. O estado interno do pool é organizado com `Rc`, `Cell` e `RefCell`, sem instruções atômicas nem locks.

## Estrutura dos módulos

- `src/lib.rs`: declarações de módulos, documentação de nível de crate, restrições de lint globais e reexportações na raiz do crate.
- `src/error.rs`: variantes de falha de `NetError`, alias `Result<T>` e conversão para `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` e todas as implementações de origem de endereço.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` e `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` e `NetCore<D>`.
- `examples/net_base.rs`: demonstração completa de resolução de endereços, pool de buffers preguiçoso e soquetes não vinculados.

## Exemplo de uso

O exemplo completo e executável abaixo corresponde a `examples/net_base.rs`:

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

## Contexto de projeto

O `ToSocketAddrs` da biblioteca padrão delega texto à resolução de nomes de domínio, o que pode alocar memória e bloquear, além de acoplar a resolução numérica e a de nomes em um único caminho. `hio_net` trata apenas endereços numéricos: o texto é entregue in situ a `SocketAddr::parse`, enquanto strings de domínio ficam a cargo do `hio_dns` de nível superior. `ToSockAddr` unifica, via trait, origens como texto, `SocketAddr`, tuplas de endereço e porta e arrays; o código de protocolo não precisa distinguir qual foi a entrada do chamador. `SingleAddrIter` permite retornar um único resultado como iterador, sem boxing nem alocação de `Vec`.

A escolha do pool de buffers depende se as conexões realmente utilizam recepção gerenciada. Programas que apenas enviam e recebem em soquetes convencionais não necessitam do pool do driver; programas que fazem pouco parsing de protocolo também não exigem grandes arenas. Os dois `OnceCell` adiam a criação até o primeiro empréstimo; `NetBufPool::new` em si não produz alocação em heap, e `NetCore::new` apenas aloca um `Rc` para o handle compartilhado. Resultados de falha de `driver_pool` não são gravados no slot, evitando que um erro transitório torne o pool permanentemente indisponível. O pool do driver é alocado pelo backend em blocos fixos; o pool local mapeia arenas por classe de tamanho. Como seus propósitos diferem, um não dispara o outro.

A arena expande durante picos de tráfego, mas após a rajada os blocos ociosos continuam ocupando páginas mapeadas. Cada núcleo já possui o tick de reclaims do executor; o pool só precisa se registrar como `ReclaimHook`, sem precisar de timer próprio nem thread em segundo plano. A granularidade de um segundo é suficiente para recuperar memória ociosa sem que a coleta em si vire sobrecarga. O reclaims está acoplado ao executor, não ao pool: o critério de ociosidade tem uma fonte de relógio unificada, e o pool não precisa deter um timer nem presumir que está dentro de um loop em execução.

Um descritor de soquete só pode ser registrado uma vez; `Unbound` incorpora essa restrição ao sistema de tipos via `adopt` consumível: o handle é passado por valor e, após a adoção, o valor original deixa de existir. O estado do pool pertence a um único núcleo; `!Send + !Sync` de `NetBufPool` torna o compartilhamento entre threads um erro de compilação. Entre núcleos apenas se move `Unbound`, cujo handle subjacente é `Send`. Assim, sem contadores atômicos nem locks, a corretude é garantida por propriedade e não por primitivas de sincronização.
