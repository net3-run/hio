# hio_mesh

Die Cross-Core-Kommunikationsschicht der hio-Laufzeitumgebung, ausgelegt für Shared-Memory-Multicore- und Thread-Binding-Runtime. Sie verwaltet pro Kernpaar einen gerichteten Single-Producer-Single-Consumer-Kanal sowie pro Kern ein Postfach, in das externe Producer konkurrenzfähig schreiben können, und koordiniert Cross-Core-Weckvorgänge über Sleep-Edges.

Darauf aufbauend werden drei Subsysteme bereitgestellt: `SockDispatcher` verteilt von der Listener-Seite empfangene, ungebundene Sockets nach Load auf die Kerne; `SpawnHub` legt pro Kern Postfächer an und spaltet diese in Worker und Client auf, wobei `SpawnClient::spawn_on` `!Send`-Futures an einen bestimmten Kern zur Ausführung weiterleitet; `Sharded<T>` hält für jeden Kern eine `!Send`-Serviceinstanz auf einem dedizierten Thread und bietet Cross-Core-Aufrufe. Alle Pfade übergeben ausschließlich Ownership und teilen keinen Task-Zustand.

## Kernmerkmale

- Träge allozierte gerichtete SPSC-Matrix: `MeshSpscMatrix::new(core_cnt, ring_cap)` allokiert lediglich `core_cnt²` Stück `CachePad<LazySpscRing<T>>`-Header; die Slot-Arrays werden erst beim ersten Schreiben allokiert. Nicht kommunizierende gerichtete Paare und ungenutzte Diagonalelemente belegen keinen Slot-Speicher. `CachePad` ist auf x86_64 und aarch64 auf 128 Byte ausgerichtet, sodass benachbarte gerichtete Paare keine Cache-Line-Contention verursachen. Die Matrix ist `!Sync`; `split` liefert pro Kern einen eindeutigen `CoreEndpoint`; Endpunkte sind `Send`, aber `!Sync`, was garantiert, dass jeder Ring genau einen Produzenten- und einen Konsumenten-Thread aufweist.
- Segmentiertes, boxfreies MPSC-Postfach: `MpscInbox<T>` speichert Werte direkt über `hio_queue::MpscSeg<T>`, ohne vor dem ersten Enqueue zu allozieren; stabiler Traffic wird in 64-Slot-Blöcken wiederverwendet, zwei Reserve-Blöcke bleiben vorhalten, und pro Nachricht entfällt das Boxing. Beim Enqueue wird zuerst `pending_cnt.fetch_add(1, Release)` ausgeführt, dann der Wert geschrieben – die Sleep-Edge-Reabfrage übergeht so keine in der Veröffentlichung befindlichen Elemente; `try_pop` führt nach dem Auslesen `fetch_sub(1, AcqRel)` durch, weicht bei platzierten, aber noch nicht veröffentlichten Elementen aus (statt zu spinnen), und `trim_spare` gibt Reserve-Blöcke zurück. Producer schreiben über `MpscPush<'_, T>`, das Postfach bleibt `!Sync`, und die Single-Consumer-Bedingung ist gewährleistet.
- Sleep-Edge-Weckung: `CoreWakeGate<R>` koordiniert beide Seiten über vier Zustände – `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`. Die Zustandsmaschine wiederverwendet `hio_queue::SleepGate` und schließt mit dem Executor und anderen hio-Komponenten dieselbe Dekker-Edge. Der Producer veröffentlicht zuerst die Nachricht, führt dann ein `light_barrier` aus und liest den Zustand; nur die schmale Kante `CORE_SLEEPING -> CORE_PENDING` löst `RemoteWake` in den Kernel aus, und erst nach der Annahme durch das Backend wird `CORE_NOTIFIED` gesetzt. Ein Producer, der auf `CORE_PENDING` stößt, wartet auf die Bestätigung dieser Claim-Phase und interpretiert keinen ungelieferten Claim als notified; bei einem Weck-Fehler wird die Kante auf `CORE_SLEEPING` zurückgesetzt, sodass der nächste Producer (oder der Aufrufer bei einem Retry) die Weckung erneut einleitet. Der Consumer ruft in `prepare_sleep` zunächst in den Sleep-Zustand (diese Operation umfasst ein prozessweites Write-Buffer-Flush), prüft dann die Queue erneut und darf nur bei tatsächlichem Work-Defizit suspendieren; nach Rückkehr aus der Suspendierung wird `finish_sleep` aufgerufen. `WakeMatrix<R>` hält pro Kern eine cache-line-aligned Gate; Zustände lassen sich über `new` unabhängig anlegen oder über `new_with_state` das `CoreState` des Executors teilen.
- Remote Execution von `!Send`-Futures: Die Beschränkungen von `SpawnClient::spawn_on` lauten `F: AsyncFnOnce() -> T + Send + 'static` und `T: Send + 'static`. Closure-Umgebung und Output müssen über Thread-Grenzen hinweg transferierbar sein; das im Zielkern konstruierte Future darf `!Send` sein und `Rc`, `Cell`, `RefCell` halten. Der Zielkern führt die Closure nach dem Betreten des `CoreContext` aus und plant das Future über `try_spawn_local`; Panics werden abgefangen und in `MeshError::TaskPanicked` umgewandelt. Das Ergebnis wird über `RemoteJoinHandle<T>` zurückgegeben – ein Handle auf einem lockfreien `hio_queue::Oneshot`-Ein-Wert-Kanal. Der Zielkern veröffentlicht ohne Locking, und das Warten kann im Ursprungskern, in einem dritten Kern oder in einem externen Executor erfolgen; das Verwerfen des Handles hebt lediglich das Warten auf, bricht aber die Aufgabe nicht ab.
- Symmetrischer Sharded-Container: `Sharded<T>` konstruiert für jeden Kern eine `!Send`-Serviceinstanz auf einem dedizierten Thread. `invoke_on` / `invoke_on_all` / `map_reduce` rufen über Kerne hinweg auf und aggregieren die Ergebnisse; `stop` leert zunächst die Tasks und räumt dann nacheinander auf. `invoke_on` sendet nur eine Weckung: Nach dem Enqueue markiert der eigene Root-Waker des Shards das Ziel-Future und weckt die Schleife gleichzeitig; Shardschleife und Stopp-Signal teilen sich denselben lockfreien Wake-Slot – beim Ersetzen des alten Wakers wird die alte Box nur an die Retirement-Liste gehängt und erst bei der Destruktion des Slots freigegeben. `start_with_arg` akzeptiert Kern-Parameter, `start_with_enter` installiert nach dem Driver-Setup einen Enter-Guard, der mit dem Worker-Thread bis zum Exit überlebt und `init` sowie alle Aufrufe abdeckt; `start_with_enter_tick` übernimmt für den Sharding-Executor die Timer-Ticks der aufrufenden Laufzeitumgebung.
- Socket-Dispatch: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixiert Kerneanzahl, Ring-Kapazität, Wake-Matrix und Auswahlstrategie; `split` liefert pro Kern einen `SockCorePort` sowie geteilte `Arc<CoreLoadTable>` und `Arc<WakeMatrix<R>>`. `CoreLoadTable` hält pro Kern ein cache-line-alignedes `AtomicU32`; `SelectPolicy::PowerOfTwo` erledigt zwei lock-free Reads und wählt in konstanter Zeit das Ziel, `RoundRobin` nutzt einen port-privaten Cursor, `LeastLoaded` scannt linear; die Zufallsquelle ist `fastrand::Rng`, den Seed liefert der Aufrufer. Jeder Dispatch belegt zunächst über `OwnedConnGuard::acquire` das Ziel-Load-Slot; bei vollem Ring, Abbruch oder Schließen rollt die Envelope mit der Destruktion automatisch zurück. Der Zielkern erhält über `try_recv_from` oder `drain_inbox` ein `AdoptedSock<S>`; während der Socket-Lebenszeit bleibt die Load-Zählung erhalten, nach Freigabe des Guards wird der Kern-Zähler um eins reduziert und auf null gesetzt, wenn keine weiteren Verbindungen existieren.

## Dateianordnung

- `src/lib.rs`: Moduldeklarationen, Crate-Root-Re-Exports, Crate-Dokumentation und globale Lint-Beschränkungen.
- `src/error.rs`: Fehler-Enum-varianten von `MeshError` und der `Result<T>`-Alias.
- `src/spsc.rs`: `MeshSpscMatrix` und der Kern-Endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` und der Produzent-Handle `MpscPush`.
- `src/wake.rs`: Die vier Zustände der `CoreWakeGate`-Edge und `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` sowie auf `hio_queue::Oneshot` basierender `RemoteJoinHandle`.
- `src/sharded.rs`: Der symmetrische `Sharded<T>`-Container, Zweiphasen-Startup und Enter-Guard-Lebenszyklus.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` und `SelectPolicy`.
- `examples/spawn_dispatch.rs`: Vollständiges Beispiel zur Fernausführung von `!Send`-Futures und Socket-Dispatching pro Kern.

## Verwendung und Schnittstellen

Das folgende vollständige, ausführbare Beispiel entspricht `examples/spawn_dispatch.rs`:

```rust
//! `!Send`-Futures auf Worker-Kernen ausführen und Sockets über die Mesh-Kerne verteilen.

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

/// Fern erzeugte Worker-Kerne empfangen.
const SPAWN_CORE: usize = 0;

/// Anzahl der an den Dispatcher übergebenen Sockets.
const CONN_CNT: usize = 16;

/// Anzahl der vom Dispatcher abgedeckten Kerne.
const CORE_CNT: usize = 3;

/// Ring-Kapazität: Jedes verteilte Socket passt hinein, kein Rollback bei vollem Ring.
const RING_CAP: usize = CONN_CNT;

/// Budget für Jobs und Tasks pro Worker-Runde.
const BUDGET: usize = 32;

/// Simuliert einen linearen Socket: Nicht `Copy`, wird daher beim Dispatch wie ein echter Descriptor bewegt.
struct MockUnboundSock {
  /// Eindeutige Identifikation, die den File-Descriptor ersetzt.
  fd_id: usize,
}

/// Deterministische Peer-Adresse, abgeleitet aus der Socket-Identifikation.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Wake-Handle, unterlegt von einer unbegrenzten Queue.
///
/// Weckungen, die zwischen Sleep-Reabfrage und Suspendierung gesendet werden, verbleiben in der Queue, daher
/// blockiert der Worker nicht auf bereits erfolgten Benachrichtigungen.
#[derive(Clone)]
struct ParkWake {
  /// Suspendierten Worker-Thread wecken.
  tx: Sender<()>,
}

impl ParkWake {
  /// Receiver-Ende des Worker-Threads und zugehöriges Handle anlegen.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Handle für einen Kern anlegen, der nie suspendiert.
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

/// Local-Task-Waker, der die Suspendierung des wartenden Threads aufhebt.
struct ThreadWake {
  /// Thread, der in `block_on` blockiert.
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

/// `fut` im Aufrufer-Thread bis zum Abschluss treiben.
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

/// Geparaste Jobs und Local-Tasks eines einzelnen Kerns leeren, bis `stop` gesetzt ist.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` führt zunächst die geparkten Jobs aus, dann unter der Full-Barrier des Sleep-Gates
    // werden Inbox und lokale Queue neu geprüft, bevor Suspendierung erlaubt wird.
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

/// `!Send`-Future auf `SPAWN_CORE` ausführen und das Ergebnis erwarten.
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
    // Zwei `Rc<Cell>`-Lokale machen das Future `!Send`; beide werden ausschließlich
    // im Worker-Kern erstellt und genutzt, nie im Aufrufer-Thread.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Suspendierten Worker-Thread freigegeben, damit seine Schleife die Stopp-Flag wahrnimmt.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Simulierte Sockets per Power-of-Two-Zufallsauswahl verteilen und Load-Freigabe prüfen.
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

  // Kern 0 agiert als Akzeptor: Jeder Socket wird per Power-of-Two
  // -Strategie gewählt und über den gerichteten Ring des Zielkerns transportiert.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Jeder Port leert die an seinen Kern adressierten Sockets.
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

  // Annimierte Sockets verwerfen, alle Guards freigeben und die Load-Tabelle auf null setzen.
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

Cross-Core-Kommunikation verfolgt zwei gängige Ansätze: eine gemeinsame globale Queue oder pro Kernpaar einen dedizierten Kanal. Die globale Queue erfordert globale Synchronisation – je mehr Kerne, desto höher die Kontention. Dedizierte Kanäle beschränken die Kontention auf ein Kernpaar, aber der Slot-Speicher für `core_cnt²` Ringe kann den tatsächlichen Kommunikationsaufwand um ein Vielfaches übersteigen. `hio_mesh` erhält die lockfreie Eigenschaft dedizierter Kanäle, verschiebt die Slot-Allozierung jedoch auf den ersten Write: Die Fixkosten betragen nur `core_cnt²` Ring-Header und `core_cnt` Wake-Gates, die tatsächlichen Kosten skalieren mit der Anzahl aktiver gerichteter Paare. Inaktive Kernpaare allozieren weder Slots noch verursachen sie Cache-Line-Kontention.

Das Sleep-Edge-Design adressiert die asymmetrischen Kosten beider Seiten. Der Producer führt pro Message nur ein `light_barrier` und einen Zustandsread aus; bei `CORE_RUNNING` oder `CORE_NOTIFIED` wird kein Syscall ausgelöst. Der Consumer führt pro Suspendierung nur ein `heavy_barrier` aus, und die Queue-Reabfrage nach dem Betreten des Sleep-Zustands schließt das Lost-Wakeup-Fenster. Nur der Producer, der den Claim von `CORE_SLEEPING` nach `CORE_PENDING` setzt, ruft die Backend-Weckung auf; erst nach der Backend-Annahme wird `CORE_NOTIFIED` veröffentlicht. Bei Fehlschlag wird der Zustand auf `CORE_SLEEPING` zurückgesetzt, und die Benachrichtigung eines Folge-Produzerns leitet die Weckung erneut ein. Ein Producer, der einen in-flight-Claim auf `CORE_PENDING` antrifft, wartet auf seine Bestätigung, bevor er weiter entscheidet – eine Kante „geclaimed, aber nie zugestellt" wird nie als notified interpretiert. Die Gates sind pro Kern cache-line-aligned aufgeteilt, sodass eine Benachrichtigung eines Producers den Sleep-Zustand benachbarter Kerne nicht invalidiert.

Das Socket-Placing nutzt eine Zwei-Kern-Zufallsauswahl: Pro Dispatch werden lediglich die relaxed Zähler zweier Kerne gelesen und der leichtere ausgewählt; ein globaler Lock oder ein atomares Snapshot aller Kerne ist nicht erforderlich. Die Zähler in `CoreLoadTable` sind jeweils unabhängig; das Auswahlergebnis ist lediglich ein Placement-Hinweis und kein Synchronisationspunkt. Die eigentliche Korrektheit wird durch `OwnedConnGuard` gewährleistet: bei vollem Ring, Abbruch und Schließen wird beim Drop der Envelope genau eine Besetzung zurückgerollt. Der Selektor-Zustand bleibt port-lokal im Kern; `PowerOfTwo` und `RoundRobin` arbeiten in konstanter Zeit, `LeastLoaded` scannt linear.
