# hio_mesh

Camada de comunicação inter-núcleo do runtime hio, voltada para arquiteturas multinúcleo com memória compartilhada e runtimes com threads vinculados a núcleos. Mantém um canal unidirecional de um produtor e um consumidor (SPSC) para cada par de núcleos, uma caixa de entrada por núcleo que permite escrita concorrente por produtores externos, e usa arestas de sono para coordenar o despertar inter-núcleo.

Oferece três subsistemas sobre os canais e caixas de entrada: `SockDispatcher` distribui soquetes não vinculados recebidos no lado do listener entre os núcleos por carga; `SpawnHub` cria caixas de entrada por núcleo e as divide em worker e client, `SpawnClient::spawn_on` encaminha futures `!Send` para execução em um núcleo especificado; `Sharded<T>` mantém uma instância de serviço `!Send` em uma thread dedicada por núcleo e fornece entradas de chamada inter-núcleo. Todos esses caminhos só transferem posse, sem compartilhar estado de tarefas.

## Características principais

- Matriz direcionada SPSC com alocação preguiçosa: `MeshSpscMatrix::new(core_cnt, ring_cap)` aloc apenas `core_cnt²` cabeçalhos `CachePad<LazySpscRing<T>>`, os arrays de slots são alocados apenas na primeira escrita. Pares direcionados sem comunicação e diagonais não usadas não ocupam memória de slots. `CachePad` alinha a 128 bytes em x86_64 e aarch64, pares direcionados adjacentes não disputam linhas de cache entre si. A matriz é `!Sync`, `split` extrai um `CoreEndpoint` único por núcleo; o endpoint é `Send` porém `!Sync`, garantindo que cada anel tenha apenas um thread produtor e um thread consumidor.
- Caixa de entrada MPSC segmentada sem encapsulamento: `MpscInbox<T>` armazena valores diretamente via `hio_queue::MpscSeg<T>`, sem alocação antes da primeira enfileiragem; fluxo estável reutiliza blocos de 64 slots mantendo dois blocos de reserva, eliminando o encapsulamento por mensagem. A enfileiragem executa primeiro `pending_cnt.fetch_add(1, Release)` antes de gravar o valor; a reconsulta da aresta de sono não perde elementos em publicação; `try_pop` executa `fetch_sub(1, AcqRel)` após extrair, e faz backoff em vez de busy-wait ao encontrar slots reservados mas não publicados; `trim_spare` devolve blocos de reserva. Produtores escrevem via `MpscPush<'_, T>`; a caixa de entrada permanece `!Sync`, mantendo a restrição de consumidor único.
- Despertar por aresta de sono: `CoreWakeGate<R>` coordena os dois lados com quatro estados — `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` —; o autômato reutiliza `hio_queue::SleepGate` e fecha a mesma aresta de Dekker que o executor e outros componentes hio. O produtor publica a mensagem, executa `light_barrier` e lê o estado; apenas a transição estreita `CORE_SLEEPING -> CORE_PENDING` aciona `RemoteWake` para entrar no kernel, e o backend só marca `CORE_NOTIFIED` após aceitar. Um produtor que encontra `CORE_PENDING` aguarda a resolução daquela requisição, sem tratar uma requisição não entregue como notificada; em falha de despertar, a aresta retrocede a `CORE_SLEEPING` e o próximo produtor (ou uma nova tentativa do chamador) reinicia o despertar. O consumidor, em `prepare_sleep`, entra primeiro no estado de sono (a operação inclui flush de buffers de escrita do processo inteiro), depois reconsulta a fila; só permite suspender se de fato não há trabalho; ao retornar da suspensão, chama `finish_sleep`. `WakeMatrix<R>` mantém uma aresta alinhada a linha de cache por núcleo, disponível via `new` para criação independente ou `new_with_state` para compartilhar o `CoreState` do executor.
- Execução remota de futures `!Send`: as restrições de `SpawnClient::spawn_on` são `F: AsyncFnOnce() -> T + Send + 'static` e `T: Send + 'static`; o ambiente do closure e a saída precisam cruzar threads, mas o futuro construído pelo closure no núcleo destino pode ser `!Send`, podendo deter `Rc`, `Cell`, `RefCell`. O núcleo destino executa o closure após a thread entrar em `CoreContext` e agenda o futuro com `try_spawn_local`; panics são capturados e convertidos em `MeshError::TaskPanicked`. O resultado retorna via `RemoteJoinHandle<T>`, um handle baseado no canal univalorado sem trava `hio_queue::Oneshot`; o núcleo destino publica o resultado sem lock, e a espera pode ocorrer no núcleo original, em um terceiro núcleo ou em um executor externo; descartar o handle apenas libera a espera, sem cancelar a tarefa.
- Contêiner de fatias simétricas: `Sharded<T>` constrói uma instância de serviço `!Send` em uma thread dedicada por núcleo; `invoke_on` / `invoke_on_all` / `map_reduce` invocam entre núcleos e agregam resultados; `stop` esvazia as tarefas antes de recolher uma a uma. `invoke_on` emite apenas um despertar: após a enfileiragem, o despertador raiz da própria fatia marca o Future-alvo e acorda o loop simultaneamente; o loop da fatia e o sinal de parada compartilham o mesmo slot de despertar sem trava; ao substituir um despertador antigo, apenas se enfileira a velha caixa em uma lista de aposentadoria, liberando-a na destruição do slot. `start_with_arg` aceita parâmetros por núcleo; `start_with_enter` instala, após o estabelecimento do driver, um guard de entrada que vive junto da thread de trabalho até a saída, cobrindo `init` e todas as chamadas; `start_with_enter_tick` faz o executor da fatia seguir o passo do temporizador do runtime do chamador.
- Dispersão de soquetes: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixa o número de núcleos, a capacidade do anel, a matriz de despertar e a política de seleção; `split` fornece um `SockCorePort` por núcleo, um `Arc<CoreLoadTable>` compartilhado e um `Arc<WakeMatrix<R>>`. `CoreLoadTable` mantém um `AtomicU32` alinhado a linha de cache por núcleo; `SelectPolicy::PowerOfTwo` faz apenas duas leituras relaxadas e seleciona o alvo em tempo constante; `RoundRobin` usa um cursor privado do port; `LeastLoaded` faz varredura linear; a fonte de aleatoriedade é `fastrand::Rng`, com semente fornecida pelo chamador. Cada dispersão reserva primeiro o slot de carga do destino via `OwnedConnGuard::acquire`; em anel cheio, cancelamento ou fechamento, a destruição do envelope reverte automaticamente. O núcleo destino obtém `AdoptedSock<S>` por `try_recv_from` ou `drain_inbox`; a contagem de carga se mantém enquanto o soquete está vivo; a liberação do guard decrementa a contagem daquele núcleo, zerando-a quando não restam outras conexões.

## Layout de arquivos

- `src/lib.rs`: declarações de módulos, re-exportações na raiz da crate, documentação em nível de crate e restrições globais de lint.
- `src/error.rs`: as ramificações de falha de `MeshError` e o apelido `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` e o endpoint por núcleo `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` e o handle de produtor `MpscPush`.
- `src/wake.rs`: arestas de quatro estados de `CoreWakeGate` e `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` e `RemoteJoinHandle` baseado em `hio_queue::Oneshot`.
- `src/sharded.rs`: contêiner de fatias simétricas `Sharded<T>`, inicialização em duas fases e ciclo de vida do guard de entrada.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` e `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demonstração completa de execução remota de future `!Send` e dispersão de sockets por núcleo.

## Uso e interface

O seguinte exemplo completo e executável corresponde a `examples/spawn_dispatch.rs`:

```rust
//! Executa futures `!Send` em núcleos de trabalho e distribui soquetes entre os núcleos da malha.

use std::{
  cell::Cell,
  error::Error,
  future::Future,
  io,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::RemoteWake;

/// Núcleo de trabalho que recebe spawn remoto.
const SPAWN_CORE: usize = 0;

/// Número de soquetes entregues ao dispersor.
const CONN_CNT: usize = 16;

/// Número de núcleos cobertos pelo dispersor.
const CORE_CNT: usize = 3;

/// Capacidade do anel: comporta cada soquete distribuído, sem rollback por fila cheia.
const RING_CAP: usize = CONN_CNT;

/// Orçamento de jobs e tarefas processados por round pela thread de trabalho.
const BUDGET: usize = 32;

/// Soquete linear simulado: não é `Copy`, portanto é movido como um descritor real na dispersão.
struct MockUnboundSock {
  /// Identificador único que substitui o descritor de arquivo.
  fd_id: usize,
}

/// Endereço de peer determinístico derivado do identificador do soquete.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Handle de despertar suportado por um canal ilimitado.
///
/// Despertares emitidos entre a reconsulta de sono e a suspensão permanecem na fila, portanto
/// a thread de trabalho não bloqueia em notificações já processadas.
#[derive(Clone)]
struct ParkWake {
  /// Desperta a thread de trabalho suspensa.
  tx: Sender<()>,
}

impl ParkWake {
  /// Cria o receptor mantido pela thread de trabalho e o handle correspondente.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Cria handle para núcleos que nunca suspendem.
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> io::Result<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// Despertador de tarefas locais que libera a suspensão da thread em espera.
struct ThreadWake {
  /// Thread bloqueada em `block_on`.
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// Impulsiona `fut` na thread do chamador até a conclusão.
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// Esvazia jobs derivados e tarefas locais de um único núcleo até que `stop` seja definido.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` executa primeiro os jobs enfileirados, então sob a barreira total da aresta de sono
    // reconsulta a caixa de entrada e a fila local antes de permitir a suspensão.
    let may_park = worker
      .run_step(BUDGET, || !ctx.ready().borrow().is_empty())
      .expect("run step");
    ctx.drive_budget(BUDGET);
    if may_park {
      if ctx.ready().borrow().is_empty() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep().expect("finish sleep");
    }
  }
}

/// Executa um futuro `!Send` em `SPAWN_CORE` e aguarda o resultado.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  let handle: RemoteJoinHandle<u32> = client.spawn_on(SPAWN_CORE, async move || {
    // Duas variáveis locais `Rc<Cell>` tornam o futuro `!Send`; ambas só
    // são criadas e usadas no núcleo de trabalho, jamais na thread do chamador.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Libera a thread de trabalho suspensa para que seu loop observe a flag de parada.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Dispersa soquetes simulados por seleção aleatória de segunda potência e verifica a liberação de carga.
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // O núcleo 0 atua como receptor: cada soquete é selecionado pela política de segunda potência
  // e movido pelo anel unidirecional do núcleo destino.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Cada port esvazia os soquetes destinados ao próprio núcleo.
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // Descartar os soquetes aceitos libera todos os guards e zera a tabela de carga.
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## Contexto de design

Existem duas abordagens comuns para comunicação inter-núcleo: compartilhar uma fila global ou estabelecer canais independentes para cada par de núcleos. A fila global exige sincronização global, com contenção crescente conforme o número de núcleos; os canais independentes limitam a contenção a um par de núcleos, mas a memória de slots dos `core_cnt²` anéis pode ultrapassar amplamente o volume real de comunicação. `hio_mesh` preserva a natureza sem trava dos canais independentes, adiando a alocação de slots até a primeira escrita: o custo fixo é apenas `core_cnt²` cabeçalhos de anel e `core_cnt` portas de despertar; o custo efetivo cresce com os pares direcionados ativos. Pares de núcleos ociosos não alocam slots nem geram contenção de linha de cache.

O design da aresta de sono lida com a assimetria de custos entre os dois lados. O produtor executa uma única `light_barrier` e uma leitura de estado por mensagem; núcleos destino em `CORE_RUNNING` ou `CORE_NOTIFIED` não disparam chamadas de sistema; o consumidor executa uma única `heavy_barrier` por suspensão e usa a reconsulta da fila após entrar no estado de sono para fechar a janela de despertar perdido. Somente o produtor que assume a transição de `CORE_SLEEPING` para `CORE_PENDING` chama o despertar do backend, que publica `CORE_NOTIFIED` apenas após aceitar; em falha, a aresta retrocede a `CORE_SLEEPING` e a notificação do próximo produtor reinicia o despertar. Um produtor que encontra `CORE_PENDING` aguarda a resolução daquela requisição antes de decidir, evitando a aresta em que uma requisição assumida mas nunca entregue é tratada como notificada. As portas preenchem linhas de cache independentes por núcleo; a notificação de um produtor não invalida o estado de sono de núcleos vizinhos.

O posicionamento de sockets usa seleção pseudoaleatória de segunda ordem: cada vez apenas lê as contagens relaxadas de dois núcleos e escolhe o mais leve, sem lock global nem snapshot atômico de todos os núcleos. Os contadores de `CoreLoadTable` são independentes entre si; o resultado da seleção é apenas uma dica de posicionamento e não um ponto de sincronização; a verdadeira correção é garantida por `OwnedConnGuard` — anel cheio, cancelamento e fechamento reverterão exatamente uma ocupação na destruição da embalagem. O estado do seletor permanece no núcleo junto com a porta; `PowerOfTwo` e `RoundRobin` são em tempo constante, `LeastLoaded` é varredura linear.
