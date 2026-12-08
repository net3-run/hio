# hio_idle

A camada de monitoramento em lote de conexões TCP ociosas de alta densidade do hio, que converge a espera ociosa de um grande volume de conexões de longa duração de "uma tarefa assíncrona por conexão" para um único conjunto de tabelas paginadas e multiplexação em lote no SO.

O caminho quente do `TcpStream` para conexões normais e ativas não introduz nenhum gate de recurso nem byte adicional; somente ao mover conexões em silêncio para `IdleTcpSet<D, T>` é que os sockets nativos e a metadados inline opcionais `T` são armazenados empacotados por página, com suporte a caminhos rápidos de `try_recv` / `try_send` / `rearm` para quadros curtos, sem desestacionamento e sem alocação de tarefas.

## Comparação de uso de memória em medições reais

Utiliza a suíte de processos isolados [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (com estatísticas globais da pilha via `CountingAlloc` e amostragem de RSS do SO; todas as validações em runtime confirmam o mesmo resumo XOR bidirecional de eco):

Linux x86_64 (`sea` Ubuntu, 20.000 conexões ociosas, 8 portas de escuta):

| Modelo de runtime | Aumento de pilha ociosa (KiB) | Aumento de pilha de pico (KiB) | Ocupação de pilha por conexão (B) | Aumento de RSS ociosa (KiB) | Recuperação de pilha ao fechar tudo |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (tarefa por conexão + buffer de 4 KiB) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (`readable` sem buffer por conexão) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (tarefa sem buffer por conexão) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`, sem tarefa por conexão)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (local, 2.000 conexões ociosas, 8 portas de escuta):

| Modelo de runtime | Aumento de pilha ociosa (KiB) | Aumento de pilha de pico (KiB) | Ocupação de pilha por conexão (B) | Aumento de RSS ociosa (KiB) | Recuperação de pilha ao fechar tudo |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

Na escala de 20.000 conexões, a pilha ociosa em userspace do `hio-idle` é apenas 1/305 da do `tokio-buf` e 1/48 da do `tokio-readable`; após o pico de demanda recuar para o estado ocioso estático, mais de 98% da memória de pilha transitória foi liberada.

## Design central

- Armazenamento compacto de slots: `ParkedUnix<()>` ocupa 8 bytes fixos, `ParkedWin<()>` no máximo 40 bytes; baseado em `[MaybeUninit<T>; 64]` sem discriminante e reutilização de lacunas $O(1)$ via `hole_li` do `PagedGenSlab<T>`, as conexões estacionadas em lote não retêm quadros de tarefa nem buffers de recepção.
- Linux (`epoll_ctl_mod`): utiliza um descritor `epoll` aninhado com `EPOLLONESHOT`; `clear_read_ready` só dispara uma segunda drenagem quando efetivamente limpa um bit de pronto em cache; os caminhos principais de `io_uring` e `epoll` para conexões normais permanecem sem alterações e sem verificações adicionais.
- macOS (`EV_ONESHOT` com rearm por carona): o `kqueue` aninhado é registrado como acionamento único; ao disparar um evento, o kernel remove a entrada automaticamente; as alterações de `rearm` são enfileiradas em lote e enviadas de uma vez na próxima chamada a `kevent64`; ao fechar, o fd é encerrado diretamente, evitando a chamada de sistema `EV_DELETE`.
- Windows (WakePage alinhada a 512 bytes + sonda de vida de zero bytes): aproveita `WSARecv` de zero bytes sem buffer no IOCP (`ZeroRecvArm` / `ZeroRecvOwner`), sem travar pools de memória não paginada; a cada 64 slots é compartilhada uma `WakePage` alinhada a 512 bytes; o `RawWaker` rastreia o ponteiro com precisão, mascara os 9 bits inferiores para atingir diretamente o endereço base da página e verifica a geração, eliminando `Waker` pendurado e ABA.
- Caminho rápido inline: `try_recv`, `try_send` e `rearm` executam diretamente no slot estacionado a operação não bloqueante de envio/recepção e a reinstalação in place; respostas a requisições curtas não acionam desestacionamento, recolocação nem re-registro.
- Devolução em nível de página: após `close` ou `unpark` esvaziar uma página inteira, `reclaim_idle()` é chamado para liberar de forma síncrona páginas de `Slab` totalmente vazias e `WakePageHandle` do Windows de volta ao alocador.

## Controle por recursos

- Compilação padrão: compila apenas a plataforma hospedeira atual e o suporte a `PagedGenSlab`.
- `mock`: habilita o backend de memória determinístico `MockIdleSet`, para testes e exemplos multiplataforma sem kernel.

## Layout de arquivos

- `src/lib.rs`: contratos de `IdleKey`, `IdleEvent`, `IdlePollDriver` e a entrada unificada `IdleTcpSet<D, T>`.
- `src/unix.rs`: `ParkedUnix<T>` de 8 bytes compartilhado entre Linux e macOS, bits de estado e o laço principal do `UnixPoller`.
- `src/linux.rs`: `LinuxIdleSet<T>` baseado em `epoll` aninhado.
- `src/macos.rs`: `MacIdleSet<T>` baseado em `EV_ONESHOT` e fila de envio por carona em lote.
- `src/windows.rs`: `WakePage` alinhada a 512 B, guard de cancelamento `ZeroRecvOwner` e `WinIdleSet<T>`.
- `src/mock.rs`: `MockIdleSet<T>` sob o recurso `mock`.
- `examples/basic.rs`: exemplo completo e executável de estacionamento, espera de pronto, leitura após desestacionamento e recuperação de página.

## Uso e interface

O exemplo completo e executável abaixo corresponde a `examples/basic.rs`:

```rust
//! Exemplo mínimo de estacionar conexões TCP ociosas em `IdleTcpSet`.

use std::{net::SocketAddr, rc::Rc};

use hio_exec::{Executor, spawn_local, yield_now};
use hio_idle::{IdleEvent, IdleKey, idle_set};
use hio_mock::MockDriver;
use hio_net::{NetCore, Unbound};
use hio_tcp::TcpStream;
use hio_trait::{
  AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, NetDriver, SockCfg, SockType, TcpDriver,
};

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let core = NetCore::new(driver);

  exec.block_on(async move {
    let listener = {
      let unbound = core
        .driver()
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open listener");
      let sock = core.driver().sock_adopt(unbound).expect("adopt listener");
      let addr: SocketAddr = "127.0.0.1:0".parse().expect("loopback");
      core.driver().tcp_bind(&sock, addr).expect("bind");
      core.driver().tcp_listen(&sock, 16).expect("listen");
      sock
    };
    let addr = core.driver().tcp_local_addr(&listener).expect("local addr");

    let mut client = TcpStream::connect(core.clone(), addr)
      .await
      .expect("connect");
    let (raw, _) = core
      .driver()
      .tcp_accept_unbound(&listener)
      .await
      .expect("accept");
    let server = TcpStream::from_unbound(core.clone(), Unbound::from_raw(raw)).expect("adopt");

    let mut set = idle_set(core).expect("idle set");
    let key = set.park(server).map_err(|(_, err)| err).expect("park");

    let waiter = spawn_local(async move {
      let mut out = [IdleEvent {
        key: IdleKey::from_u64(0),
        hup: false,
      }; 4];
      let cnt = set.wait_ready(&mut out).await.expect("wait_ready");
      assert_eq!(cnt, 1);
      assert_eq!(out[0].key, key);
      let mut sock = set.unpark(out[0].key).expect("unpark");
      let (res, buf) = sock.read(vec![0u8; 4]).await;
      let n = res.expect("read");
      assert_eq!(&buf[..n], b"hi");
      set.reclaim_idle();
    });

    yield_now().await;
    let (res, _) = client.write(b"hi".to_vec()).await;
    res.expect("write");
    waiter.await.expect("join");
  });
}
```
