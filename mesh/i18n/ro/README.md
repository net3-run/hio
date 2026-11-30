[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Stratul de comunicație inter-nuclee din runtime-ul hio, destinat sistemelor multi-nucleu cu memorie partajată și runtime-urilor cu fire legate de nuclee. Menține un canal direcționat de producător unic / consumator unic pentru fiecare pereche de nuclee, un coș de primire pe care producătorii externi îl pot scrie concurent pentru fiecare nucleu, și coordonează trezirea inter-nuclee prin margini de somn cu trei stări.

Oferă două subsisteme deasupra canalelor și coșurilor de primire: `SockDispatcher` distribuie socket-urile nelegate primite pe partea de ascultare către nuclee în funcție de încărcare; `SpawnHub` construiește coșuri de primire per nucleu și le desparte în worker și client, iar `SpawnClient::spawn_on` trimite un future `!Send` pe nucleul specificat pentru executare. Ambele căi transferă doar deținerea, fără a partaja starea task-urilor.

## Caracteristici principale

- Matrice direcționată SPSC cu alocare la cerere: `MeshSpscMatrix::new(core_cnt, ring_cap)` alocă doar `core_cnt²` capete `CachePad<LazySpscRing<T>>`, iar matricea de sloturi este alocată abia la prima scriere. Perechile direcționate fără comunicație și diagonala neluată nu consumă memorie de sloturi. `CachePad` este aliniat la 128 de octeți pe x86_64 și aarch64, astfel încât perechile direcționate adiacente nu se contesează pe linii de cachet. Matricea este `!Sync`; `split` extrage un unic `CoreEndpoint` per nucleu; capetele sunt `Send`, dar `!Sync`, garantând că fiecare inel are un singur fir producător și un singur fir consumator.
- Coș de primire MPSC intruziv: `MpscInbox<T>` alocă un plic `#[repr(C)]` pentru fiecare valoare; nodul de legătură se află la câmpul zero, deci fiecare inserare implică o singură alocare de împachetare și un singur `swap` fără așteptare. Inserarea incrementază mai întâi numărătorul de elemente în așteptare, apoi publică legătura; reproiectarea marginii de somn nu pierde elementele în curs de legătură; `try_pop` din partea de consumare folosește retragere la `PopRes::Busy`, fără a executa în gol. Producătorul scrie prin `MpscPush<'_, T>`; coșul în sine rămâne `!Sync`, păstrând constrângerea de consumator unic.
- Trezire prin margini de somn cu trei stări: `CoreWakeGate<R>` coordonează ambele părți prin cele trei stări `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. Producătorul publică mai întâi mesajul, execută `light_barrier`, apoi citește starea; doar tranziția îngustă `CORE_SLEEPING -> CORE_NOTIFIED` invocă `RemoteWake` în nucleu. Consumatorul, prin `prepare_sleep`, intră mai întâi în starea de somn, execută `heavy_barrier`, apoi reproiectează coada; doar dacă nu există efectiv lucru permite suspendarea; după returnarea suspendării, apelează `finish_sleep`. `WakeMatrix<R>` păstrează o margine aliniată la linie de cachet per nucleu; poate fi inițializată independent cu `new`, sau poate partaja `CoreState` al executorului cu `new_with_state`.
- Executare la distanță a future-urilor `!Send`: constrângerea lui `SpawnClient::spawn_on` este `F: AsyncFnOnce() -> T + Send + 'static` și `T: Send + 'static`; mediul închisorii și ieșirea trebuie să traverseze fire, dar future-ul construit în nucleul țintă de închisoare poate fi `!Send`, putând deține `Rc`, `Cell`, `RefCell`. Nucleul țintă execută închisoarea când firul intră în `CoreContext` și programează future-ul cu `try_spawn_local`; panicele sunt capturate și convertite în `MeshError::TaskPanicked`. Rezultatul se returnează prin `RemoteJoinHandle<T>`, un mâner bazat pe un slot atomic de valoare unică, care poate fi așteptat de pe nucleul original, un al treilea nucleu sau un executor extern; abandonarea mânerului doar eliberează așteptarea, nu anulează task-ul.
- Distribuirea socket-urilor: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixează numărul de nuclee, capacitatea inelului, matricea de trezire și politica de selecție; `split` produce un `SockCorePort` per nucleu, plus `Arc<CoreLoadTable>` și `Arc<WakeMatrix<R>>` partajate. `CoreLoadTable` are un `AtomicU32` aliniat la linie de cachet per nucleu; `SelectPolicy::PowerOfTwo` efectuează doar două citiri relaxate și alege ținta în timp constant, `RoundRobin` folosește un cursor privat de port, iar `LeastLoaded` execută o scanare liniară. La fiecare distribuire, `OwnedConnGuard::acquire` rezervă mai întâi slotul de încărcare al țintei; la inel plin, anulare sau închidere, rezervarea este anulată automat la distrugerea plicului. Nucleul țintă obține `AdoptedSock<S>` prin `try_recv_from` sau `drain_inbox`; pe durata vieții socket-ului, numărătorul de încărcare rămâne activ, iar la eliberarea gardianului, numărătorul acelui nucleu este decrementat, revenind la zero dacă nu mai există alte conexiuni.

## Structura modulului

- `src/lib.rs`: declarații de module, reexport la rădăcina crate, documentație la nivel de crate și constrângeri lint globale.
- `src/error.rs`: ramurile de eșec ale lui `MeshError` și aliasul `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` și capătul per nucleu `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` și mânerul de producător `MpscPush`.
- `src/wake.rs`: marginea cu trei stări a lui `CoreWakeGate` și `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` și slotul de returnare a unei valori unice.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` și `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demonstrație completă a executării la distanță a future-urilor `!Send` și a distribuirii socket-urilor pe nuclee.

## Exemplu de utilizare

Următorul exemplu complet, executabil, corespunde fișierului `examples/spawn_dispatch.rs`:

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

## Context de proiectare

Există două abordări comune pentru comunicația inter-nuclee: partajarea unei cozii globale sau stabilirea de canale independente pentru fiecare pereche de nuclee. Coada globală necesită sincronizare globală; cu cât sunt mai multe nuclee, cu atât contingența pe cachet este mai severă. Canalele independente limitează contingența la o pereche de nuclee, dar memoria de sloturi pentru `core_cnt²` inele poate depăși cu mult volumul real de comunicație. `hio_mesh` păstrează natura fără blocaje a canalelor independente, iar alocarea sloturilor este amânată până la prima scriere: costul fix este doar `core_cnt²` capete de inel și `core_cnt` margini de trezire; costul real crește odată cu perechile direcționate active. Perechile de nuclee inactive nu alocă sloturi și nu generează contingență de linii de cachet.

Proiectarea marginii de somn adresează asimetria de costuri dintre cele două părți. Producătorul execută pe fiecare mesaj un singur `light_barrier` și o singură citire de stare; un nucleu țintă în funcțiune sau deja notificat nu declanșează apeluri de sistem. Consumatorul execută la fiecare suspendare un singur `heavy_barrier`, iar reproiectarea cozii după intrarea în starea de somn închide fereastra de trezire pierdută. Doar mesajele care traversează efectiv `CORE_SLEEPING -> CORE_NOTIFIED` invocă trezirea pe partea de fundal, astfel încât calea de throughput ridicat rămâne în spațiul utilizatorului, iar calea de repaus suportă costul de nucleu. Marginile sunt umplute pe linii de cachet independente per nucleu; o notificare de la un producător nu invalidă starea de somn a nucleului vecin.

Plasarea socket-urilor folosește o selecție aleatoare secundară: la fiecare încercare se citesc doar numărătoarele relaxate ale a două nuclee și se alege cea mai puțin încărcată, fără blocaj global și fără snapshot atomic al tuturor nucleelelor. Numărătoarele din `CoreLoadTable` sunt independente; rezultatul selecției este doar un indiciu de plasare, nu un punct de sincronizare. Corectitudinea reală este garantată de `OwnedConnGuard`, care anulează exact o rezervare la distrugerea plicului la inel plin, anulare sau închidere. Starea selectorului rămâne pe nucleul portului; `PowerOfTwo` și `RoundRobin` sunt în timp constant, iar `LeastLoaded` este o scanare liniară.
