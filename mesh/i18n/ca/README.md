[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Capa de comunicació internucli del runtime de hio, orientada a runtimes multinucli de memòria compartida i vinculació de fil. Manté un canal uniproduïdor-uniconsumidor direccional per a cada parell de nuclis, una safata d'entrada per a cada nucli on els productors externs poden escriure en paral·lel, i coordina l'adormiment entre nuclis mitjançant un flanc d'adormiment de tres estats.

Sobre els canals i les safates d'entrada, ofereix dos subsistemes: `SockDispatcher` distribueix els socquets no vinculats rebuts al costat d'escumada per càrrega cap a cada nucli; `SpawnHub` crea safates d'entrada per nucli i les divideix en worker i client, i `SpawnClient::spawn_on` envia futures `!Send` al nucli designat perquè s'executin. Ambdós camins només transmeten propietat, no comparteixen estat de tasques.

## Característiques principals

- Matriu SPSC direccional amb assignació diferida: `MeshSpscMatrix::new(core_cnt, ring_cap)` només assigna `core_cnt²` capçals `CachePad<LazySpscRing<T>>`; els arrays de llocs s'assignen en la primera escriptura. Els parells direccionals sense comunicació i les diagonals no utilitzades no ocupen memòria de llocs. `CachePad` s'alinea a 128 bytes en x86_64 i aarch64; els parells direccionals adjacents no es disputen línies de cau entre ells. La matriu és `!Sync`; `split` extreu un `CoreEndpoint` únic per nucli; els punts finals són `Send` però `!Sync`, garantint que cada anell té un sol fil de productor i un sol fil de consumidor.
- Safata d'entrada MPSC intrusiva: `MpscInbox<T>` assigna un sobre `#[repr(C)]` per a cada valor; el node d'enllaç es troba al camp zero, de manera que un sol enfilement implica una única assignació d'envasat i un sol `swap` sense espera. L'enfilement primer incrementa el comptador pendent i després publica l'enllaç; la recomprovació del flanc d'adormiment no deixa escapar elements en procés d'enllaçament. El `try_pop` del costat consumidor utilitza retrocessió en trobar `PopRes::Busy`, sense girar en bucle buit. Els productors escriuen mitjançant `MpscPush<'_, T>`; la safata d'entrada en si mateixa manté `!Sync`, i la restricció de consumidor únic es compleix.
- Despertada per flanc d'adormiment de tres estats: `CoreWakeGate<R>` coordina ambdós costats amb tres estats: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. El productor primer publica el missatge, executa `light_barrier` i després llegeix l'estat; només el flanc estret `CORE_SLEEPING -> CORE_NOTIFIED` invoca `RemoteWake` per entrar al nucli del sistema. El consumidor `prepare_sleep` primer entra a l'estat d'adormiment, executa `heavy_barrier` i després reprovoca la cua; només s'admet la suspensió quan efectivament no hi ha feina. En tornar de la suspensió, s'invoca `finish_sleep`. `WakeMatrix<R>` desa una porta alineada a línia de cau independent per a cada nucli; es pot crear l'estat independentment amb `new`, o compartir el `CoreState` de l'executor amb `new_with_state`.
- Execució remota de futures `!Send`: les restriccions de `SpawnClient::spawn_on` són `F: AsyncFnOnce() -> T + Send + 'static` i `T: Send + 'static`; el context del tancament i la sortida necessiten creuar fils, però el future construït dins del nucli objectiu pel tancament pot ser `!Send` i pot contenir `Rc`, `Cell`, `RefCell`. El nucli objectiu executa el tancament després que el fil entri a `CoreContext` i programa el future amb `try_spawn_local`; els pànic s'agafen i es converteixen en `MeshError::TaskPanicked`. El resultat es retorna mitjançant `RemoteJoinHandle<T>`; aquest mànec es basa en un lloc atòmic de valor únic i es pot esperar des del nucli original, un tercer nucli o un executor extern; descartar el mànec només allibera l'espera, no cancel·la la tasca.
- Distribució de socquets: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixa el nombre de nuclis, la capacitat de l'anell, la matriu de despertada i l'estratègia de selecció; `split` entrega un `SockCorePort` per nucli, un `Arc<CoreLoadTable>` compartit i un `Arc<WakeMatrix<R>>`. `CoreLoadTable` conté un `AtomicU32` alineat a línia de cau per nucli; `SelectPolicy::PowerOfTwo` només fa dues lectures relaxades i tria el destí en temps constant; `RoundRobin` utilitza un cursor privat del port; `LeastLoaded` fa un recorregut lineal. Cada distribució primer reserva el lloc de càrrega objectiu amb `OwnedConnGuard::acquire`; en omplir l'anell, cancel·lar o tancar, la destrucció del sobre revés automàticament. El nucli objectiu obté un `AdoptedSock<S>` mitjançant `try_recv_from` o `drain_inbox`; durant la vida del socquet, el comptador de càrrega es manté; en alliberar el guardi, es resta un al comptador d'aquell nucli, i quan no queden connexions, es porta a zero.

## Estructura dels mòduls

- `src/lib.rs`: declaracions de mòduls, reexportacions a l'arrel del crate, documentació a nivell de crate i restriccions de lint globals.
- `src/error.rs`: les branques de fallada de `MeshError` i l'aliàs `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` i el punt final per nucli `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` i el mànec de productor `MpscPush`.
- `src/wake.rs`: el flanc de tres estats de `CoreWakeGate` i `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` i el lloc de retorn de valor únic.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` i `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demostració completa d'execució remota de futures `!Send` i distribució de socquets per nucli.

## Exemple d'ús

L'example executable complet següent correspon a `examples/spawn_dispatch.rs`:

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

## Context de disseny

Hi ha dues pràctiques habituals per a la comunicació internucli: compartir una cua global o establir canals independents per a cada parell de nuclis. La cua global requereix sincronització global, i més nuclis vol dir més competència; els canals independents limiten la competència a un parell de nuclis, però la memòria de llocs de `core_cnt²` anells pot superar de llarg el volum real de comunicació. `hio_mesh` manté la propietat sense bloqueig dels canals independents i alhora difereix l'assignació de llocs fins a la primera escriptura: el cost fix són només `core_cnt²` capçals d'anell i `core_cnt` portades de despertada, i el cost real creix amb els parells direccionals actius. Els parells de nuclis inactius ni assignen llocs ni generen competència de línies de cau.

El disseny del flanc d'adormiment aborda l'asimetria de cost entre ambdós costats. El productor només executa un `light_barrier` i una lectura d'estat per missatge; un destí en execució o ja notificat no dispara una crida de sistema. El consumidor només executa un `heavy_barrier` per suspensió i tanca la finestra de pèrdua de despertada amb la reprovació de la cua després d'entrar a l'estat d'adormiment. Només els missatges que realment creuen `CORE_SLEEPING -> CORE_NOTIFIED` invoquen la despertada del costat; per tant, la ruta d'alt rendiment es manté en espai d'usuari, i només la ruta inactiva paga el cost del nucli del sistema. Les portades omplen línies de cau independents per nucli; una notificació d'un productor no invalida l'estat d'adormiment del nucli adjacent.

La col·locació de socquets utilitza una selecció aleatòria de dues opcions: cada vegada només es llegeixen els comptadors relaxats de dos nuclis i es tria el menys carregat, sense necessitat de perrualla global ni de fotografia atòmica de tots els nuclis. Els comptadors de `CoreLoadTable` són independents; el resultat de la selecció és només un suggeriment de col·locació, no un punt de sincronització; la correcció real està garantida per `OwnedConnGuard`, i l'ompliment de l'anell, la cancel·lació i el tancament revés exactament una reserva en la destrucció del sobre. L'estat del selector roman al nucli local amb el port; `PowerOfTwo` i `RoundRobin` són de temps constant, i `LeastLoaded` és un recorregut lineal.
