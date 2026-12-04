# hio

Fachada de runtime assíncrono single-thread por núcleo. A aplicação depende apenas deste único crate; o backend de plataforma é selecionado estaticamente em tempo de compilação: Linux usa io_uring ou epoll, macOS usa kqueue, Windows usa IOCP, e bare-metal usa o anel de conclusão fornecido pela placa.

O nome do pacote e o nome da biblioteca são ambos `hio`. Símbolos de ligação, como grupos de agendamento, rótulos de tipo de canal e conversão kTLS, são marcados como `#[doc(hidden)]`; contratos de backend como `DriverCfg`, `PollMode` passam a ser expostos por `hio::r#trait`, e a superfície pública é a dos módulos abaixo.

Cada camada é habilitada sob demanda: rede (TCP/UDP/UDS), arquivos, DNS, TLS, cliente HTTP, sinais, timers, agendamento inter-núcleo e canais. Não há roubo de trabalho global nem estado compartilhado entre núcleos; cada núcleo possui seu próprio driver, pool de buffers e fila de tarefas, e a colaboração inter-núcleo ocorre apenas por mensagens e despertos.

## Características principais

- Dependência única: as aplicações escrevem apenas `use hio::...`; backends e pacotes de domínio são montados estaticamente por recursos, e a seleção de plataforma não recai em cada chamada.
- Exclusividade por núcleo: um `Runtime` dirige um núcleo; tarefas não exigem `Send`, e driver, pool de buffers e fila não cruzam threads.
- Aliases de plataforma estáticos: `PlatPlatform`, `PlatDriver` e `PlatTopo` são vinculados ao sistema alvo em tempo de compilação, e o código de negócio é monomorfizado com base neles; `PlatWake` é o handle de despertar retornado por `local_wake`.
- Perfis de hardware: `RuntimeBuilder` deriva profundidade do anel, modo de espera e limite do pool de bloqueio a partir de presets e sondagem de hardware; `Runtime::profile` relata os valores efetivamente em vigor.
- Entrada de duplo modo: `Runtime::block_on` para acionamento manual; `#[hio::main]` e `#[hio::test]` montam em tempo de compilação a entrada de núcleo único ou SMP simétrico.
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
- `spawn` / `spawn_in`: enfileira tarefas `!Send` no grupo de agendamento do núcleo local e retorna um `JoinHandle` aguardável; os itens de ajuste de grupo de agendamento e de cota são obtidos de `hio::rt::tuning`.
- `spawn_blocking`: entrega um closure bloqueante ao pool de threads de trabalho iniciado sob demanda neste núcleo.
- `set_group_share` / `group_share`: ajusta a cota equitativa do grupo de agendamento.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: lê driver, capacidades, perfil e handle de despertar do núcleo local.
- `current_driver` / `try_current_driver`: recupera o driver do núcleo atual a partir do interior do runtime.

### Buffers fixos

`hio::fs` expõe leitura e escrita em buffers registrados já implementadas pelo backend, sem que o chamador precise nomear tipos `io_uring`:

- `fixed_buf`: indica se o driver atual usa buffers registrados fixos; `epoll`, `kqueue` e IOCP retornam `false`, e o bare-metal não fornece esta família de fachadas.
- `register_buf_li` / `unregister_buf_li`: registra um trecho contíguo de memória como buffer fixo; durante o período de registro, essa memória não pode ser liberada nem realocada.

Após o registro, `read_at` / `write_at` comuns passam automaticamente a usar `READ_FIXED` / `WRITE_FIXED` quando o buffer estiver inteiramente dentro de algum slot registrado; buffers que ficarem fora continuam pelo caminho comum. Transferências fixas ainda carregam a propriedade do buffer, e quando o future é cancelado o driver mantém o buffer até a conclusão, portanto não é necessária uma interface extra de ponteiro bruto. A causa comum de falha no registro é o limite de locked-memory do kernel; nesse caso, `fixed_buf` continua `true`, e o chamador deve decidir se continua o registro conforme o valor de retorno de `register_buf_li`. `unregister_buf_li` é `unsafe`: é preciso aguardar a conclusão de todas as transferências fixas antes de desregistrar.

### Multicore e entrada por macro

`run_each` cria um `Runtime` vinculado para cada núcleo, executa o mesmo closure de forma simétrica em todos e, por fim, coleta resultados em ordem de núcleo.

```rust
use hio_trait::Placement;

// 4 núcleos, cada um retorna seu próprio índice.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` e `#[hio::test]` são reexportados por [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) sob o recurso `macro`. Por padrão, `mode = "master"`; com `mode = "each"`, cada núcleo executa uma instância e retorna o valor do núcleo 0.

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

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` e `hio::tty` expõem os tipos do crate correspondente de acordo com o recurso. `hio::rt` fornece `Runtime`, `CoreCtx`, `run_each` e aliases de plataforma estáticos; seu submódulo `tuning` expõe ajustes de grupo de agendamento, preemptão e estado dos núcleos; `hio::r#trait` fornece contratos de backend como `DriverCfg`, `PollMode` e `SetupTier`. `hio::time` fornece `sleep`, `timeout` e `interval`; `hio::topo` fornece detecção de topologia, lista de núcleos disponíveis e fixação de núcleo. `hio::tcp` também fornece `listen`, `listen_reused`, `connect` e `connect_host`; `hio::idle` fornece `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` e `idle_set_on` sob o recurso `idle-poll`; `hio::dns` reexporta `connect_happy` e `connect_happy_with` sob o recurso `tcp`; `hio::tls` reexporta `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` e `ktls_compiled`.

## Gating de features

| Feature    | Habilita também                | Capacidade nova                                      |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Padrão     | `macro`                         | `Runtime`, pseudónimos de plataforma e entrada por macro |
| `macro`    | nenhum                          | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | nenhum                          | `hio::sync` primitivas de sincronização de núcleo único |
| `mesh`     | nenhum                          | `hio::mesh` agendamento entre núcleos                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` canais bloqueantes e assíncronos          |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                               |
| `net`      | backend `net`                   | `hio::net` base de soquetes                            |
| `tcp`      | `net`                           | `hio::tcp` fluxos TCP e escuta                        |
| `idle-poll`| `tcp`, `hio_idle`               | Escuta em lote de TCP ocioso de alta densidade em `hio::idle` (zero overhead no caminho quente normal) |
| `udp`      | `net`                           | `hio::udp` datagramas e I/O em lote                   |
| `uds`      | `net`                           | `hio::uds` soquetes de domínio Unix                   |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` resolver                                    |
| `fs`       | backend `fs`                    | `hio::fs` arquivos assíncronos                        |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | Fluxo TLS em `hio::tls`                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` cliente HTTP                                |
| `req-json` | `req`                           | Corpo de pedido em JSON                               |
| `signal`   | `hio_signal`, backend `signal`     | Fluxo de sinais em `hio::signal`                                 |
| `shm`      | `chan`                          | `hio::shm` memória compartilhada                       |
| `watch`    | backend `watch`                 | `hio::watch` observação de diretórios e pontos de montagem |
| `proc`     | backend `proc`                  | `hio::proc` subprocessos                                |
| `tty`      | backend `tty`                   | `hio::tty` informações de terminal                      |
| `ext`      | Extensões de `fs`, `net`        | Opções estendidas de arquivos e sockets               |
| `pass`     | `uds`                           | Passagem de descritores em domínio Unix               |
| `bare`     | `hio_bare`                      | backend bare-metal                                      |
| `full`     | Todos                           | Montagem completa                                     |

Com `target_os = "none"`, apenas as fatias `bare`, `net`, `fs` e `watch` são permitidas: `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` e `mock`, exclusivos do host, não estão disponíveis em bare-metal; ao habilitá-los, `compile_error!` emite um diagnóstico explícito.
