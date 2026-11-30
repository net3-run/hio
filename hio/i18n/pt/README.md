# hio

Facade de runtime assíncrono thread-por-núcleo. O aplicativo depende de um único crate; o backend da plataforma é selecionado estaticamente em tempo de compilação: Linux usa io_uring ou epoll, macOS usa kqueue, Windows usa IOCP, bare-metal usa o anel de conclusão fornecido pela placa.

Cada camada é habilitada sob demanda: rede (TCP/UDP/UDS), arquivos, DNS, TLS, cliente HTTP, sinais, timers, agendamento inter-núcleo e canais. Não há roubo de trabalho global nem estado compartilhado entre núcleos; cada núcleo possui seu próprio driver, pool de buffers e fila de tarefas, e a colaboração inter-núcleo ocorre apenas por mensagens e despertos.

## Características principais

- Dependência única: o aplicativo escreve apenas `use hio::...`; backends e pacotes de domínio são montados estaticamente via features, e a escolha de plataforma não se propaga a cada chamada.
- Exclusividade por núcleo: um `Runtime` dirige um núcleo; tarefas não exigem `Send`, e driver, pool de buffers e fila não cruzam threads.
- Pseudônimos estáticos de plataforma: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` vinculam-se ao sistema alvo em tempo de compilação, e o código de negócio é monomorfizado conforme isso.
- Perfis de hardware: `RuntimeBuilder` deriva profundidade do anel, modo de espera e limite do pool de bloqueio a partir de presets e sondagem de hardware; `Runtime::profile` relata os valores efetivamente em vigor.
- Entrada bimodal: `Runtime::block_on` para direção manual; `#[hio::main]` e `#[hio::test]` montam em tempo de compilação a entrada monocore ou multicore simétrica.
- Features ortogonais: rede, arquivos, DNS, TLS, HTTP, sinais, canais e mesh inter-núcleo são controladas individualmente; camadas desabilitadas não entram no grafo de dependências.
- Facade bare-metal: com `target_os = "none"`, compila-se com `#![no_std]` + `alloc`, preservando os tipos de domínio e removendo o `Runtime` exclusivo do host.

## Uso e interface

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Monta um runtime monocore; o loop de eventos fica vinculado à thread atual.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Tarefas não exigem Send e podem capturar estado de thread única como Rc e RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Runtime monocore

`Runtime::new` monta com configuração padrão; para especificar backend, perfil ou afinidade de núcleo, use `RuntimeBuilder`.

- `RuntimeBuilder::new`: padrão `Backend::Auto`, `ProfilePreset::Balanced`, sem afinidade de núcleo.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` e `Iocp`; ao especificar um loop não suportado pela plataforma atual, `build` retorna `Unsupported`.
- `preset` / `profile`: seleciona um perfil ou instala diretamente um `HardwareProfile` já derivado.
- `pin_cpu` / `pin_li` / `numa_local`: vincula a um único núcleo lógico, a um grupo de núcleos ou ao nó NUMA mais próximo.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: granularidade do timer wheel e geometria do anel.
- `build`: cria o `Runtime`; polls ou registros rejeitados pelo kernel recuam para valores de fallback, e `profile` relata o valor efetivo.

`Runtime` fornece:

- `block_on`: dirige um future na thread atual, instalando o contexto de driver ativo durante a execução.
- `spawn` / `spawn_in`: enfileira uma tarefa `!Send` no grupo de agendamento do núcleo local e retorna um `JoinHandle` aguardável.
- `spawn_blocking`: entrega um closure bloqueante ao pool de threads de trabalho iniciado sob demanda neste núcleo.
- `set_group_share` / `group_share`: ajusta a cota equitativa do grupo de agendamento.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: lê driver, capacidades, perfil e handle de despertar do núcleo local.
- `current_driver` / `try_current_driver`: recupera o driver do núcleo atual a partir do interior do runtime.

### Multicore e entrada por macro

`run_each` cria um `Runtime` vinculado para cada núcleo, executa o mesmo closure de forma simétrica em todos e, por fim, coleta resultados em ordem de núcleo.

```rust
use hio_trait::Placement;

// 4 núcleos, cada um retorna seu próprio índice.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` e `#[hio::test]` são reexportados por [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) sob a feature `macro`. Padrão: `mode = "master"`; com `mode = "each"`, cada núcleo executa uma cópia própria e o valor do núcleo 0 é retornado.

```rust
use std::io;

// Entrada monocore montada em tempo de compilação.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Perfis de hardware

`ProfilePreset` inclui `Balanced`, `Latency`, `Throughput` e `LowMemory`. `Runtime::profile` retorna a profundidade do anel, `poll_mode`, `napi`, `page_byte` etc. efetivamente aceitos pelo driver; pedidos rejeitados pelo kernel aparecem como valores de fallback, sem apresentar o valor pedido como fato.

### Reexportação de módulos

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` e `hio::tty` expõem os tipos do crate correspondente conforme a feature. `hio::time` fornece `sleep`, `timeout` e `interval`; `hio::topo` fornece sondagem de topologia, lista de núcleos disponíveis e afinidade de núcleo.

## Gating de features

| Feature    | Habilita também                | Capacidade nova                                      |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Padrão     | `macro`                         | `Runtime`, pseudónimos de plataforma e entrada por macro |
| `macro`    | Nenhum                          | `#[hio::main]`, `#[hio::test]`                        |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`  |
| `sync`     | Nenhum                          | Primitivas de sincronização monocore em `hio::sync`   |
| `mesh`     | Nenhum                          | Agendamento inter-núcleo em `hio::mesh`               |
| `chan`     | `hio_chan/rt`                   | Canais bloqueantes e assíncronos em `hio::chan`      |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                               |
| `net`      | Backend `net`                   | Base de sockets em `hio::net`                         |
| `tcp`      | `net`                           | Fluxo e escuta TCP em `hio::tcp`                      |
| `udp`      | `net`                           | Datagramas e envio/recepção em lote em `hio::udp`    |
| `uds`      | `net`                           | Sockets de domínio Unix em `hio::uds`                 |
| `dns`      | `net`, `udp`, `sync`            | Resolver em `hio::dns`                                |
| `fs`       | Backend `fs`                    | Arquivos assíncronos em `hio::fs`                     |
| `tls`      | `hio_tls/ktls`                  | Fluxo TLS em `hio::tls`                               |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | Cliente HTTP em `hio::req`                            |
| `req-json` | `req`                           | Corpo de pedido em JSON                               |
| `signal`   | `hio_signal`                    | Fluxo de sinais em `hio::signal`                      |
| `shm`      | `chan`                          | Memória compartilhada em `hio::shm`                  |
| `watch`    | Backend `watch`                 | Monitoração de diretórios e mounts em `hio::watch`    |
| `proc`     | Backend `proc`                  | Subprocessos em `hio::proc`                           |
| `tty`      | Backend `tty`                   | Informações de terminal em `hio::tty`                 |
| `ext`      | Extensões de `fs`, `net`        | Opções estendidas de arquivos e sockets               |
| `pass`     | `uds`                           | Passagem de descritores em domínio Unix               |
| `bare`     | `hio_bare`                      | Backend bare-metal                                    |
| `full`     | Todos                           | Montagem completa                                     |

Com `target_os = "none"`, apenas as fatias `bare`, `net`, `fs` e `watch` são permitidas: `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` e `mock`, exclusivos do host, não estão disponíveis em bare-metal; ao habilitá-los, `compile_error!` emite um diagnóstico explícito.
