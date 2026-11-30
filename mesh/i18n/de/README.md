[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Cross-Core-Kommunikationsschicht der hio-Runtime, konzipiert für Shared-Memory-Multicore- und Thread-Binding-Runtimes. Sie verwaltet für jedes Kernpaar einen gerichteten Single-Producer-Single-Consumer-Kanal, für jeden Kern ein Inbox, in das externe Produzenten parallel schreiben können, und koordiniert Cross-Core-Wakeups über eine dreistufige Schlafkante.

Über Kanälen und Inboxes hinaus stellt die Schicht zwei Subsysteme bereit: `SockDispatcher` verteilt unverbundene Sockets, die auf der Listener-Seite empfangen werden, lastabhängig auf die Kerne; `SpawnHub` richtet pro Kern ein Inbox ein und splittet in worker und client; `SpawnClient::spawn_on` leitet `!Send`-Futures an einen Zielkern zur Ausführung weiter. Beide Pfade übergeben ausschließlich Ownership und teilen keinen Aufgabenzustand.

## Kernmerkmale

- Träge allozierte gerichtete SPSC-Matrix: `MeshSpscMatrix::new(core_cnt, ring_cap)` allokiert lediglich `core_cnt²` Stück `CachePad<LazySpscRing<T>>`-Header; die Slot-Arrays werden erst beim ersten Schreiben allokiert. Nicht kommunizierende gerichtete Paare und ungenutzte Diagonalelemente belegen keinen Slot-Speicher. `CachePad` ist auf x86_64 und aarch64 auf 128 Byte ausgerichtet, sodass benachbarte gerichtete Paare keine Cache-Line-Contention verursachen. Die Matrix ist `!Sync`; `split` liefert pro Kern einen eindeutigen `CoreEndpoint`; Endpunkte sind `Send`, aber `!Sync`, was garantiert, dass jeder Ring genau einen Produzenten- und einen Konsumenten-Thread aufweist.
- Invasives MPSC-Inbox: `MpscInbox<T>` allokiert für jeden Wert eine `#[repr(C)]`-Envelope; der verknüpfte Knoten befindet sich bei Feld null, sodass ein Enqueue genau eine Box-Allokation und eine lock-free `swap` auslöst. Beim Enqueue wird zuerst der Pending-Zähler erhöht und dann die Verknüpfung veröffentlicht; die Nachprüfung an der Schlafkante übersieht keine gerade verknüpften Elemente. Die Konsumenten-Seite nutzt bei `PopRes::Busy` in `try_pop` ein Backoff statt Busy-Waiting. Produzenten schreiben über `MpscPush<'_, T>`; das Inbox selbst bleibt `!Sync`, die Single-Consumer-Beschränkung bleibt gewahrt.
- Dreistufige Schlafkante zum Wecken: `CoreWakeGate<R>` koordiniert beide Seiten über die Zustände `CORE_RUNNING`, `CORE_SLEEPING` und `CORE_NOTIFIED`. Der Produzent veröffentlicht zuerst die Nachricht, führt dann `light_barrier` aus und liest den Zustand; nur die enge Flanke `CORE_SLEEPING -> CORE_NOTIFIED` löst den Aufruf von `RemoteWake` in den Kernel aus. Der Konsument ruft bei `prepare_sleep` zuerst den Schlafzustand auf, führt `heavy_barrier` aus, prüft die Warteschlange erneut und darf sich nur dann suspendieren, wenn tatsächlich keine Arbeit vorliegt; nach der Suspendierung wird `finish_sleep` aufgerufen. `WakeMatrix<R>` speichert pro Kern ein eigenständig cache-line-aligniertes Gate; es kann mit `new` unabhängig initialisiert oder mit `new_with_state` gemeinsam mit dem `CoreState` des Executors genutzt werden.
- Fernausführung von `!Send`-Futures: Die Beschränkungen von `SpawnClient::spawn_on` lauten `F: AsyncFnOnce() -> T + Send + 'static` und `T: Send + 'static`. Die Closure-Umgebung und der Output müssen über Thread-Grenzen hinweg übergeben werden; der im Zielkern konstruierte Future kann `!Send` sein und `Rc`, `Cell` oder `RefCell` halten. Der Zielkern führt die Closure aus, sobald der Thread in `CoreContext` eintritt, und plant den Future mit `try_spawn_local`; ein Panic wird abgefangen und in `MeshError::TaskPanicked` umgewandelt. Das Ergebnis wird über `RemoteJoinHandle<T>` zurückgegeben; dieser Handle basiert auf einem Single-Value-Atomic-Slot und kann im Ursprungskern, einem dritten Kern oder in einem externen Executor awaited werden. Das Verwerfen des Handles löst nur das Warten, bricht die Aufgabe nicht ab.
- Socket-Dispatching: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixiert Kernanzahl, Ringkapazität, Wakeup-Matrix und Auswahlstrategie; `split` liefert pro Kern ein `SockCorePort`, ein geteiltes `Arc<CoreLoadTable>` und ein geteiltes `Arc<WakeMatrix<R>>`. `CoreLoadTable` enthält pro Kern einen cache-line-alignierten `AtomicU32`; `SelectPolicy::PowerOfTwo` führt lediglich zwei relaxed Reads aus und wählt in konstanter Zeit das Ziel aus; `RoundRobin` nutzt einen port-privaten Cursor; `LeastLoaded` scannt linear. Bei jedem Dispatch besetzt `OwnedConnGuard::acquire` zuerst den Ziel-Lastslot; bei vollem Ring, Abbruch oder Schließen wird die Besetzung beim Drop der Envelope automatisch zurückgerollt. Der Zielkern erhält `AdoptedSock<S>` über `try_recv_from` oder `drain_inbox`; während der Socket-Lebensdauer bleibt die Lastzählung hoch; nach dem Release des Guards wird die Zählung des betroffenen Kerns um eins verringert und ohne weitere Verbindungen auf null gesetzt.

## Modulstruktur

- `src/lib.rs`: Moduldeklarationen, Crate-Root-Re-Exports, Crate-Dokumentation und globale Lint-Beschränkungen.
- `src/error.rs`: Fehler-Enum-varianten von `MeshError` und der `Result<T>`-Alias.
- `src/spsc.rs`: `MeshSpscMatrix` und der Kern-Endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` und der Produzent-Handle `MpscPush`.
- `src/wake.rs`: Dreistufige Flanke von `CoreWakeGate` und `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` und der Single-Value-Rückgabeslot.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` und `SelectPolicy`.
- `examples/spawn_dispatch.rs`: Vollständiges Beispiel zur Fernausführung von `!Send`-Futures und Socket-Dispatching pro Kern.

## Verwendungsbeispiel

Das folgende vollständige, ausführbare Beispiel entspricht `examples/spawn_dispatch.rs`:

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

## Designhintergrund

Für Cross-Core-Kommunikation gibt es zwei gängige Ansätze: eine globale Queue teilen oder pro Kernpaar einen eigenständigen Kanal aufbauen. Eine globale Queue erfordert globale Synchronisation, und die Contention wächst mit der Kernanzahl; eigenständige Kanäle begrenzen die Contention auf ein Kernpaar, aber der Slot-Speicherplatz für `core_cnt²` Ringe kann die tatsächliche Kommunikationslast deutlich übersteigen. `hio_mesh` behält die lock-free-Eigenschaft eigenständiger Kanäle bei und verschiebt die Slot-Allokation auf das erste Schreiben: Die Fixkosten betragen nur `core_cnt²` Ring-Header und `core_cnt` Wakeup-Gates, die tatsächlichen Kosten skalieren mit der Anzahl aktiver gerichteter Paare. Inaktive Kernpaare allokieren weder Slots noch verursachen sie Cache-Line-Contention.

Das Design der Schlafkante adressiert die asymmetrische Kostenverteilung auf beiden Seiten. Der Produzent führt pro Nachricht nur eine `light_barrier` und einen Zustandslesegriff aus; ein laufendes oder bereits benachrichtigtes Ziel löst keinen Systemcall aus. Der Konsument führt pro Suspendierung nur eine `heavy_barrier` aus und schließt das Lost-Wakeup-Fenster durch die Nachprüfung der Queue nach dem Betreten des Schlafzustands. Nur Nachrichten, die tatsächlich die Flanke `CORE_SLEEPING -> CORE_NOTIFIED` überschreiten, rufen das Backend-Wakeup auf; der Hochdurchsatz-Pfad bleibt somit im User-Space, nur der Idle-Pfad bezahlt die Kernel-Kosten. Das Gate ist pro Kern eigenständig cache-line-ausgefüllt, sodass eine Benachrichtigung eines Produzenten den Schlafzustand benachbarter Kerne nicht invalidiert.

Das Socket-Placing nutzt eine Zwei-Kern-Zufallsauswahl: Pro Dispatch werden lediglich die relaxed Zähler zweier Kerne gelesen und der leichtere ausgewählt; ein globaler Lock oder ein atomares Snapshot aller Kerne ist nicht erforderlich. Die Zähler in `CoreLoadTable` sind jeweils unabhängig; das Auswahlergebnis ist lediglich ein Placement-Hinweis und kein Synchronisationspunkt. Die eigentliche Korrektheit wird durch `OwnedConnGuard` gewährleistet: bei vollem Ring, Abbruch und Schließen wird beim Drop der Envelope genau eine Besetzung zurückgerollt. Der Selektor-Zustand bleibt port-lokal im Kern; `PowerOfTwo` und `RoundRobin` arbeiten in konstanter Zeit, `LeastLoaded` scannt linear.
