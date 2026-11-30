[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Camada de comunicação inter-núcleos do runtime hio, voltada para runtimes multicore com memória compartilhada e binding de threads. Mantém um canal direcionado de um único produtor e um único consumidor para cada par de núcleos, uma caixa de entrada por núcleo para a qual produtores externos podem escrever de forma concorrente, e usa uma borda de sono em três estados para coordenar acordamentos inter-núcleos.

Por cima dos canais e caixas de entrada, fornece dois subsistemas: `SockDispatcher` distribui os sockets não vinculados recebidos pelo lado do listener entre os núcleos conforme a carga; `SpawnHub` cria caixas de entrada por núcleo e as divide em worker e client, `SpawnClient::spawn_on` envia futures `!Send` para execução em um núcleo específico. Ambas as rotas transmitem apenas propriedade de posse, sem compartilhar estado de tarefa.

## Características principais

- Matriz direcionada SPSC com alocação preguiçosa: `MeshSpscMatrix::new(core_cnt, ring_cap)` aloc apenas `core_cnt²` cabeçalhos `CachePad<LazySpscRing<T>>`, os arrays de slots são alocados apenas na primeira escrita. Pares direcionados sem comunicação e diagonais não usadas não ocupam memória de slots. `CachePad` alinha a 128 bytes em x86_64 e aarch64, pares direcionados adjacentes não disputam linhas de cache entre si. A matriz é `!Sync`, `split` extrai um `CoreEndpoint` único por núcleo; o endpoint é `Send` porém `!Sync`, garantindo que cada anel tenha apenas um thread produtor e um thread consumidor.
- Caixa de entrada MPSC intrusiva: `MpscInbox<T>` aloc uma embalagem `#[repr(C)]` para cada valor, o nó de encadeamento está no campo zero, portanto cada enfileiramento envolve apenas uma alocação de encapsulamento e um `swap` sem bloqueio. O enfileiramento incrementa primeiro a contagem pendente e depois publica o link; a verificação da borda de sono não perde elementos em encadeamento; o `try_pop` do lado consumidor usa backoff ao encontrar `PopRes::Busy`, sem busy-wait. Os produtores escrevem via `MpscPush<'_, T>`, a caixa de entrada em si permanece `!Sync`, a restrição de consumidor único é mantida.
- Acordamento por borda de sono em três estados: `CoreWakeGate<R>` coordena ambos os lados com os três estados `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. O produtor publica primeiro a mensagem, executa `light_barrier` e então lê o estado; apenas a borda estreita `CORE_SLEEPING -> CORE_NOTIFIED` chama `RemoteWake` para entrar no kernel. O consumidor em `prepare_sleep` entra primeiro no estado de sono, executa `heavy_barrier`, re-verifica a fila e apenas permite suspender se realmente não há trabalho; ao retornar da suspensão chama `finish_sleep`. `WakeMatrix<R>` mantém uma porta de alinhamento de linha de cache independente por núcleo, pode ser construída independentemente com `new` ou compartilhar o `CoreState` do executor com `new_with_state`.
- Execução remota de future `!Send`: as restrições de `SpawnClient::spawn_on` são `F: AsyncFnOnce() -> T + Send + 'static` e `T: Send + 'static`, o ambiente do closure e a saída precisam atravessar threads; o future construído pelo closure dentro do núcleo alvo pode ser `!Send`, podendo segurar `Rc`, `Cell`, `RefCell`. O núcleo alvo executa o closure após a thread entrar em `CoreContext`, e agenda o future com `try_spawn_local`; panics são capturados e convertidos em `MeshError::TaskPanicked`. O resultado é retornado via `RemoteJoinHandle<T>`, baseado em um slot atômico de valor único, que pode ser aguardado no núcleo original, em um terceiro núcleo ou em um executor externo; descartar o handle apenas libera a espera, não cancela a tarefa.
- Dispersão de sockets: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixa o número de núcleos, a capacidade dos anéis, a matriz de acordamento e a política de seleção; `split` fornece um `SockCorePort` por núcleo, um `Arc<CoreLoadTable>` e um `Arc<WakeMatrix<R>>` compartilhados. `CoreLoadTable` mantém um `AtomicU32` alinhado a linha de cache por núcleo; `SelectPolicy::PowerOfTwo` faz apenas duas leituras relaxadas e seleciona o alvo em tempo constante, `RoundRobin` usa um cursor privado da porta, `LeastLoaded` faz varredura linear. Cada dispersão primeiro ocupa o slot de carga alvo via `OwnedConnGuard::acquire`; em caso de anel cheio, cancelamento ou fechamento, a ocupação é automaticamente revertida na destruição da embalagem. O núcleo alvo obtém `AdoptedSock<S>` via `try_recv_from` ou `drain_inbox`; a contagem de carga é mantida durante a vida do socket, ao liberar o guard a contagem do núcleo é decrementada em um, zerando quando não há outras conexões.

## Estrutura de módulos

- `src/lib.rs`: declarações de módulos, re-exportações na raiz da crate, documentação em nível de crate e restrições globais de lint.
- `src/error.rs`: as ramificações de falha de `MeshError` e o apelido `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` e o endpoint por núcleo `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` e o handle de produtor `MpscPush`.
- `src/wake.rs`: borda de três estados de `CoreWakeGate` e `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` e o slot de retorno de valor único.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` e `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demonstração completa de execução remota de future `!Send` e dispersão de sockets por núcleo.

## Exemplo de uso

O seguinte exemplo completo e executável corresponde a `examples/spawn_dispatch.rs`:

```rust
//! Run a `!Send` future on a worker core and dispatch sockets across mesh cores.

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

/// Worker core that receives the remote spawn.
const SPAWN_CORE: usize = 0;

/// Sockets handed to the dispatcher.
const CONN_CNT: usize = 16;

/// Cores covered by the dispatcher.
const CORE_CNT: usize = 3;

/// Ring capacity: every dispatched socket fits without a queue-full rollback.
const RING_CAP: usize = CONN_CNT;

/// Jobs and tasks drained per worker turn.
const BUDGET: usize = 32;

/// Mock linear socket: not `Copy`, so dispatch moves it like a real descriptor.
struct MockUnboundSock {
  /// Unique identifier standing in for a file descriptor.
  fd_id: usize,
}

/// Deterministic peer address derived from the socket identifier.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Wake handle backed by an unbounded channel.
///
/// A wake sent between the sleep recheck and the park stays queued, so the
/// worker never blocks on a notification that already happened.
#[derive(Clone)]
struct ParkWake {
  /// Signals the parked worker.
  tx: Sender<()>,
}

impl ParkWake {
  /// Creates a handle together with the receiver owned by the worker.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Creates a handle for a core that never parks.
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

/// Local task waker that unparks the awaiting thread.
struct ThreadWake {
  /// Thread blocked in `block_on`.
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

/// Drives `fut` on the calling thread until it completes.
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

/// Drains spawn jobs and local tasks for one core until `stop` is set.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` runs queued jobs, then rechecks the inbox and local queue
    // under the sleep gate's full barrier before arming the park.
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

/// Runs a `!Send` future on `SPAWN_CORE` and awaits its result.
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
    // The two `Rc<Cell>` locals make the future `!Send`; both are created and
    // used on the worker core, never on the calling thread.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Releasing the parked worker lets its loop observe the stop flag.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Dispatches mock sockets with power-of-two choices and checks load release.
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

  // Core 0 plays the acceptor: every socket is placed by the power-of-two
  // policy and moved through the directed ring of its target core.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Every port drains the sockets addressed to its own core.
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

  // Dropping the adopted sockets releases every guard and zeroes the table.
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

A comunicação inter-núcleos tem duas abordagens comuns: compartilhar uma fila global, ou estabelecer canais independentes para cada par de núcleos. A fila global exige sincronização global, e quanto mais núcleos, mais severa a disputa; os canais independentes limitam a disputa a um par de núcleos, mas a memória de slots de `core_cnt²` anéis pode muito exceder o tráfego de comunicação real. `hio_mesh` preserva a natureza sem bloqueio dos canais independentes, simultaneamente adiando a alocação de slots até a primeira escrita: o custo fixo é de apenas `core_cnt²` cabeçalhos de anel e `core_cnt` portas de acordamento, o custo real cresce com os pares direcionados ativos. Pares de núcleos ociosos não alocam slots nem geram disputa de linhas de cache.

O design da borda de sono aborda a assimetria de custo dos dois lados. O produtor executa apenas um `light_barrier` e uma leitura de estado por mensagem; alvos em execução ou já notificados não disparam chamadas de sistema; o consumidor executa apenas um `heavy_barrier` por suspensão, e a re-verificação da fila após entrar no estado de sono fecha a janela de acordamento perdido. Somente mensagens que realmente cruzam `CORE_SLEEPING -> CORE_NOTIFIED` invocam o acordamento de backend, mantendo o caminho de alto throughput no espaço de usuário e custando o kernel apenas no caminho ocioso. As portas preenchem linhas de cache de forma independente por núcleo; a notificação de um produtor não invalida o estado de sono de núcleos adjacentes.

O posicionamento de sockets usa seleção pseudoaleatória de segunda ordem: cada vez apenas lê as contagens relaxadas de dois núcleos e escolhe o mais leve, sem lock global nem snapshot atômico de todos os núcleos. Os contadores de `CoreLoadTable` são independentes entre si; o resultado da seleção é apenas uma dica de posicionamento e não um ponto de sincronização; a verdadeira correção é garantida por `OwnedConnGuard` — anel cheio, cancelamento e fechamento reverterão exatamente uma ocupação na destruição da embalagem. O estado do seletor permanece no núcleo junto com a porta; `PowerOfTwo` e `RoundRobin` são em tempo constante, `LeastLoaded` é varredura linear.
