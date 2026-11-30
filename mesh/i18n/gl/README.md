[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

A capa de comunicación entre núcleos para o tempo de execución de hio, orientada a arquitecturas multinúcleo con memoria compartida e tempos de execución vinculados a fíos. Mantén un canal direccional de produtor único e consumidor único para cada par de núcleos, unha caixa de entrada por núcleo na que produtores externos poden escribir concurrentemente, e un bordo de suspensión de tres estados para coordinar a activación entre núcleos.

Sobre os canais e as caixas de entrada, provéanse dous subsistemas: `SockDispatcher` distribúe os soquetes sen asignar recibidos no lado de escoita entre os núcleos segundo a carga; `SpawnHub` crea caixas de entrada por núcleo e divídeo en worker e client, `SpawnClient::spawn_on` envía un futuro `!Send` ao núcleo especificado para a súa execución. Os dous camiños só transfíren a propiedade e non comparten estado de tarefas.

## Características principais

- Matriz SPSC direccional con asignación perezosa: `MeshSpscMatrix::new(core_cnt, ring_cap)` só asigna `core_cnt²` cabeceiras `CachePad<LazySpscRing<T>>`; os arrays de slots só se asignan no primeiro escrito. Os pares direccionalmente sen tráfico e as diagonais sen usar non ocupan memoria de slots. `CachePad` alíñase a 128 bytes en x86_64 e aarch64, de forma que os pares direccionalmente adxacentes non se disputan liñas de caché. A matriz é `!Sync`; `split` separa un único `CoreEndpoint` por núcleo. Os endpoints son `Send` pero `!Sync`, o que garante que cada aro ten un só fío de produtor e un só fío de consumidor.
- Caixa de entrada MPSC intrusiva: `MpscInbox<T>` asigna un envoltorio `#[repr(C)]` para cada valor; o nodo ligado sitúase no campo cero, polo que cada encolamento implica unha soa asignación de envoltorio e un `swap` sen agardo. O encolamento incrementa primeiro o contador de pendentes e logo publica a ligazón, de modo que a reconsulta do bordo de suspensión non perde elementos en proceso de ligazón. O `try_pop` no lado de consumo usa retroceso ao atopar `PopRes::Busy`, sen xirar en baleiro. Os produtores escriben a través de `MpscPush<'_, T>`; a propia caixa de entrada mantense `!Sync`, cumpríndose a restrición de consumidor único.
- Activación por bordo de suspensión de tres estados: `CoreWakeGate<R>` coordina os dous lados mediante tres estados, `CORE_RUNNING`, `CORE_SLEEPING` e `CORE_NOTIFIED`. O produtor publica primeiro o mensaxe, executa `light_barrier` e logo le o estado; só a estreita transición `CORE_SLEEPING -> CORE_NOTIFIED` dispara `RemoteWake` para entrar no núcleo. O consumidor `prepare_sleep` entra primeiro no estado de suspensión, executa `heavy_barrier` e despois reconsulta a cola; só se confirma que non hai traballo se permite a suspensión, e ao volver da suspensión chámase `finish_sleep`. `WakeMatrix<R>` garda unha porta alíñada en liña de caché independente por núcleo; pódese crear de xeito autónomo con `new` ou compartir o `CoreState` do executor con `new_with_state`.
- Execución remota de futuros `!Send`: as restricións de `SpawnClient::spawn_on` son `F: AsyncFnOnce() -> T + Send + 'static` e `T: Send + 'static`; o entorno do peche e a saída deben cruzar fíos, pero o futuro construído dentro do núcleo obxectivo pode ser `!Send` e manter `Rc`, `Cell` ou `RefCell`. O núcleo obxectivo executa o peche unha vez que o fío entra en `CoreContext` e axusta o futuro con `try_spawn_local`; os panic atrápanse e convértense en `MeshError::TaskPanicked`. O resultado devólvese a través dun `RemoteJoinHandle<T>`, un manexo baseado nun slot atómico de valor único que se pode agardar no núcleo orixinal, nun terceiro núcleo ou nun executor externo; descartar o manexo só libera a agarda, non cancela a tarefa.
- Despache de soquetes: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixa o número de núcleos, a capacidade do aro, a matriz de activación e a política de selección; `split` entrega un `SockCorePort` por núcleo, un `Arc<CoreLoadTable>` compartido e un `Arc<WakeMatrix<R>>`. `CoreLoadTable` ten unha `AtomicU32` alíñada en liña de caché por núcleo; `SelectPolicy::PowerOfTwo` fai só dúas lecturas relaxadas e escolle o obxectivo en tempo constante, `RoundRobin` emprega un cursor privado do porto e `LeastLoaded` fai un escaneo lineal. Cada despache comeza por `OwnedConnGuard::acquire` para ocupar o slot de carga do obxectivo; cando o aro está cheo, cancelado ou pechado, a ocupación revócase automaticamente ao destruírse o envoltorio. O núcleo obxectivo obtén un `AdoptedSock<S>` a través de `try_recv_from` ou `drain_inbox`; mentres o soquete permanece activo mantense o contador de carga, e cando o garda se libera redúcese en un o contador dese núcleo, pondo a cero cando non queda ningunha outra conexión.

## Estrutura de módulos

- `src/lib.rs`: declaracións de módulos, reexportacións na raíz do crate, documentación a nivel de crate e restricións globais de lint.
- `src/error.rs`: as ramas de fallo de `MeshError` e o sinónimo `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` e o endpoint de cada núcleo `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` e a manxa do produtor `MpscPush`.
- `src/wake.rs`: o bordo de tres estados de `CoreWakeGate` e `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` e o slot de devolución de valor único.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` e `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demostración completa de execución remota de futuros `!Send` e despache de soquetes por núcleo.

## Exemplos de uso

O seguinte exemplo completo e executábel corresponde a `examples/spawn_dispatch.rs`:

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

## Contexto do deseño

Hai dous enfoques comúns para a comunicación entre núcleos: compartir unha cola global ou establecer un canal independente para cada par de núcleos. A cola global require sincronización global e a contención agrápanse co número de núcleos; os canais independentes limitan a contención a un par de núcleos, pero a memoria de slots de `core_cnt²` aros pode superar amplamente o volume de comunicación real. `hio_mesh` conserva a natureza sen candados dos canais independentes e diferí a asignación de slots ata o primeiro escrito: o custo fixo son só `core_cnt²` cabeceiras de aro e `core_cnt` portas de activación, mentres que o custo real crece cos pares direccionalmente activos. Os pares de núcleos inactivos nin asignan slots nin xeran contención de liñas de caché.

O deseño do bordo de suspensión atende á asimetría de custos entre os dous lados. O produtor executa por cada mensaxe unha soa `light_barrier` e unha lectura de estado; os obxectivos en execución ou xa notificados non dispoñen chamadas de sistema. O consumidor executa por cada suspensión unha soa `heavy_barrier` e usa a reconsulta da cola despois de entrar en estado de suspensión para pechar a xanela de activación perdida. Só as mensaxes que realmente transitan `CORE_SLEEPING -> CORE_NOTIFIED` dispoñen a activación de fondo, polo que a ruta de alto throughput mantense en espazo de usuario e só a ruta inactiva paga o custo do núcleo. A porta enche liñas de caché independentes por núcleo; a notificación dun produtor non invalida o estado de suspensión dos núcleos adxacentes.

A colocación de soquetes emprega selección aleatoria de segunda orde: cada vez só se leen os contadores relaxados de dous núcleos e escóllese o máis lixeiro, sen necesidade de candado global nin de instantánea atómica de todos os núcleos. Os contadores de `CoreLoadTable` son independentes cada un; o resultado da selección é só unha pista de colocación e non un punto de sincronización. A corrixidese verdadeira garantíse por `OwnedConnGuard`, e o aro cheo, a cancelación e o peche revogan exactamente unha ocupación ao destruírse o envoltorio. O estado do selector permanece no núcleo do porto; `PowerOfTwo` e `RoundRobin` son en tempo constante, e `LeastLoaded` é un escaneo lineal.
