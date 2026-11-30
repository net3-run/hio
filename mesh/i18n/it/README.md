[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Lo strato di comunicazione inter-core del runtime hio, rivolto a runtime multi-core a memoria condivisa e thread-bound. Mantiene per ogni coppia di core un canale SPSC orientato, per ciascun core una casella di ricezione a cui i producer esterni possono scrivere in modo concorrente, e coordina il risveglio inter-core tramite un bordo di sleep a tre stati.

Sopra canali e caselle di ricezione offre due sottosistemi: `SockDispatcher` distribuisce i socket non ancora bind ricevuti lato listener sui vari core in base al carico; `SpawnHub` crea caselle di ricezione per core e le suddivide in worker e client, `SpawnClient::spawn_on` invia un future `!Send` a un core specificato per l'esecuzione. Entrambi i percorsi passano solo ownership, non condividono stato di task.

## Caratteristiche principali

- Matrice SPSC orientata a allocazione pigra: `MeshSpscMatrix::new(core_cnt, ring_cap)` alloca solo `core_cnt²` testate `CachePad<LazySpscRing<T>>`, gli array di slot vengono allocati alla prima scrittura. Coppie orientate che non comunicano e diagonali non utilizzate non occupano memoria di slot. `CachePad` è allineato a 128 byte su x86_64 e aarch64, coppie orientate adiacenti non contendono sulla stessa cache line. La matrice è `!Sync`, `split` estrae un `CoreEndpoint` univoco per core; gli endpoint sono `Send` ma `!Sync`, garantendo un solo thread producer e un solo thread consumer per ogni ring.
- Ingresso MPSC intrusivo: `MpscInbox<T>` alloca una busta `#[repr(C)]` per ogni valore, il nodo di linkage si trova al campo zero, quindi un'operazione di enqueue comporta una sola allocazione di boxing e un `swap` senza contesa. L'enqueue incrementa prima il conteggio dei pendenti e poi pubblica il link, la ri-verifica del bordo di sleep non trascura elementi in fase di linkage; il `try_pop` lato consumer usa backoff quando incontra `PopRes::Busy`, senza spin. I producer scrivono tramite `MpscPush<'_, T>`, l'ingresso stesso resta `!Sync`, il vincolo di consumer singolo è rispettato.
- Wake-up a bordo di sleep a tre stati: `CoreWakeGate<R>` coordina i due lati con gli stati `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. Il producer pubblica prima il messaggio, esegue `light_barrier` e poi legge lo stato; solo la transizione stretta `CORE_SLEEPING -> CORE_NOTIFIED` innesca `RemoteWake` per entrare nel kernel. Il consumer in `prepare_sleep` entra prima nello stato sleep, esegue `heavy_barrier`, poi ri-verifica la coda; si sospende solo se non c'è realmente lavoro; al ritorno dalla sospensione chiama `finish_sleep`. `WakeMatrix<R>` salva per ogni core una gate allineata a cache line indipendente, si può creare lo stato con `new` oppure condividere il `CoreState` dell'executor con `new_with_state`.
- Esecuzione remota di future `!Send`: i vincoli di `SpawnClient::spawn_on` sono `F: AsyncFnOnce() -> T + Send + 'static` e `T: Send + 'static`, l'ambiente della closure e l'output devono attraversare i thread, ma il future costruito dalla closure nel core di destinazione può essere `!Send` e detenere `Rc`, `Cell`, `RefCell`. Il core di destinazione esegue la closure quando il thread entra in `CoreContext` e schedula il future con `try_spawn_local`; un panic viene catturato e convertito in `MeshError::TaskPanicked`. Il risultato torna tramite `RemoteJoinHandle<T>`, basato su un slot atomico a valore singolo, attendibile dal core originale, da un terzo core o da un executor esterno; lo scarto del handle rimuove solo l'attesa, non annulla il task.
- Distribuzione socket: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fissa numero di core, capacità ring, matrice di wake-up e policy di selezione, `split` restituisce un `SockCorePort` per core, un `Arc<CoreLoadTable>` e un `Arc<WakeMatrix<R>>` condivisi. `CoreLoadTable` mantiene per core un `AtomicU32` allineato a cache line; `SelectPolicy::PowerOfTwo` esegue solo due letture relaxed e seleziona il target in tempo costante, `RoundRobin` usa un cursore privato del port, `LeastLoaded` esegue una scansione lineare. Ogni dispatch occupa prima lo slot di carico target con `OwnedConnGuard::acquire`; ring pieno, cancellazione o chiusura vengono automaticamente rollback alla distruttione della busta. Il core di destinazione ottiene `AdoptedSock<S>` tramite `try_recv_from` o `drain_inbox`, il conteggio di carico resta attivo per la vita del socket, alla liberazione del guard il conteggio del core viene decrementato di uno, a zero se non ci sono altre connessioni.

## Struttura dei moduli

- `src/lib.rs`: dichiarazioni dei moduli, re-export alla radice crate, documentazione a livello crate e vincoli lint globali.
- `src/error.rs`: rami di fallimento di `MeshError` e alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` e endpoint per core `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` e handle del producer `MpscPush`.
- `src/wake.rs`: bordo a tre stati di `CoreWakeGate` e `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` e slot di restituzione a valore singolo.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` e `SelectPolicy`.
- `examples/spawn_dispatch.rs`: dimostrazione completa di esecuzione remota di future `!Send` e distribuzione socket per core.

## Esempi d'uso

Il seguente esempio completo ed eseguibile corrisponde a `examples/spawn_dispatch.rs`:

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

## Contesto di progettazione

La comunicazione inter-core segue due approcci comuni: condividere una coda globale oppure creare canali indipendenti per ogni coppia di core. La coda globale richiede sincronizzazione globale, più core significa più contesa; i canali indipendenti confinano la contesa a una coppia di core, ma la memoria di slot per `core_cnt²` ring può superare di gran lunga il traffico effettivo. `hio_mesh` mantiene la proprietà lock-free dei canali indipendenti, ritardando l'allocazione dei slot alla prima scrittura: il costo fisso è di `core_cnt²` testate di ring e `core_cnt` gate di wake-up, il costo effettivo cresce con le coppie orientate attive. Coppie di core inattive né allocano slot né generano contesa su cache line.

Il design del bordo di sleep affronta l'asimmetria di costo tra i due lati. Il producer esegue una sola volta `light_barrier` e una sola lettura di stato per messaggio; un target in RUNNING o già NOTIFIED non innesca syscall. Il consumer esegue una sola volta `heavy_barrier` per sospensione e usa la ri-verifica della coda dopo l'ingresso nello stato sleep per chiudere la finestra di lost-wakeup. Solo i messaggi che realmente attraversano `CORE_SLEEPING -> CORE_NOTIFIED` invocano il wake-up backend, quindi il percorso ad alto throughput resta in user-space e solo il percorso idle paga il costo del kernel. Le gate riempiono cache line indipendenti per core, una notifica di un producer non invalida lo stato di sleep dei core adiacenti.

La collocazione socket usa una selezione casuale di secondo ordine: a ogni lettura si leggono solo i contatori relaxed di due core e si sceglie quello meno carico, senza lock globali né snapshot atomico di tutti i core. I contatori di `CoreLoadTable` sono indipendenti, il risultato della selezione è solo un hint di placement non un punto di sincronizzazione; la correttezza reale è garantita da `OwnedConnGuard`, ring pieno, cancellazione e chiusura vengono rollback con precisione alla distruttione della busta. Lo stato del selettore resta sul core locale insieme al port, `PowerOfTwo` e `RoundRobin` sono a tempo costante, `LeastLoaded` è una scansione lineare.
