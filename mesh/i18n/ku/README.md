[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Qata wehêşandina nav-core ya runtime-a hio, ji bo runtime-ên pir-core yên bi bîranîna parvekirî û girêdayî threadan. Ew ji bo her cotek corean kanaleke yekreşî ya yek-hêber-yek-xwendar diparêze, ji bo her coreê sandokeke wergewherê diparêze ku hêberên derve dikarin bihevpar binivîsin, û qulîla xewê ya sê-rewîş bikar tîne ji bo hevkirinîna jiyan-danîna nav-core.

Li ser kanal û sandokan, du xweskertin peyda dike: `SockDispatcher` soketên ne-girêdayî yên li aliyê guhdarîkirinê hatine wergirtin li gorî barê girêdanî corean belav dike; `SpawnHub` ji bo her coreê sandok çêdike û ji bo worker û client dabeş dike, `SpawnClient::spawn_on` futurên `!Send` ji bo serkirinê li coreekê diyarkirî difirîne. Her du rêyê tenê xwedîbûnê diguhêzin, rewşa karê parve nakin.

## Taybetmendiyên sereke

- Matriksa SPSC ya yekreşî ya xwezê-destnîşankirî: `MeshSpscMatrix::new(core_cnt, ring_cap)` tenê `core_cnt²` serekan `CachePad<LazySpscRing<T>>` destnîşan dike, rêza cihan tenê dema nivîsana yekem destnîşan dibe. Cotên yekreşî yên ne-wehêşandî û şûnîyên ne-bikaranî cihê bîranînê nagirin. `CachePad` li ser x86_64 û aarch64 li gorî 128 bayt rêz dibe, cotên yekreşî yên nêzîk hev ji rêza kachê re raket nakin. Matriks `!Sync` e, `split` ji bo her coreê `CoreEndpoint`ekê yekta vedike; dawiyê rêyê `Send` e lê `!Sync` e, û garantî dike ku her heringe tenê yek threada hêberê û yek threada xwendarê hebe.
- Sandoka MPSC ya têrîn: `MpscInbox<T>` ji bo her nirxê perçeyek `#[repr(C)]` destnîşan dike, goşeya girêdayî li qada sifirê ye, lewma her zêdekirin tenê yek destnîşankirina boxingê û yek `swap` bê-asteng e. Zêdekirin berî her tiştî hejmara çavdêrîyê zêde dike û paşê girêdanê weşandiye dibe, kontrola dubare ya qulîla xewê elemanê girêdayî winda nake; `try_pop` a xwendarê dema ku `PopRes::Busy` dibîne, vebegirtin bikar tîne, bi-şopandina vala nake. Hêber bi rêya `MpscPush<'_, T>` dinivîse, sandoka xwe `!Sync` dimîne, sînora yek-xwendarê domandî ye.
- Jiyan-danîna qulîla xewê ya sê-rewîş: `CoreWakeGate<R>` her du aliyan bi sê rewşên `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` lihevîstûn dike. Hêber berî her tiştî peyamê weşandiye dibe, `light_barrier` dixe binye û paşê rewşê dixwîne; tenê qulîla xweşk `CORE_SLEEPING -> CORE_NOTIFIED` `RemoteWake` dike da ku bikeve kernal. `prepare_sleep` a xwendarê berê tê nav rewşa xewê, `heavy_barrier` dixe binye, paşê rêzê dubare kontrol dike, tenê dema kar rastîn tune be destûya rawestandinê dide; piştî vegerana rawestandinê `finish_sleep` dike. `WakeMatrix<R>` ji bo her coreê qateke ji rêza kachê serbixwe rêzkirî dihewîne, dikare bi `new` serbixwe çêbide, an jî bi `new_with_state` `CoreState` ya meşkêrê parve bike.
- Serkirina futurên `!Send` yên dûr: sînorkirinên `SpawnClient::spawn_on` `F: AsyncFnOnce() -> T + Send + 'static` û `T: Send + 'static` in, jûya hawîrdor û derketin divê nav-thread bin, futurê ku di nav corea armancê de çêdibe dikare `!Send` be, dikare `Rc`, `Cell`, `RefCell` bide dest. Corea armancê jûyê piştî threadê ketina `CoreContext` de ser dike, û futurê bi `try_spawn_local` rêz dike; panic tê girtin û wekî `MeshError::TaskPanicked` tê guherandin. Encam bi rêya `RemoteJoinHandle<T>` dînewer dibe, ev destxweş li ser cihê atomî ya yek-nirx e, dikare li corea berê, sêyemîn core, an jî meşkêra derve were çavdêrî; valakirina destxweşê tenê çavdêriyê radike, karkirinê naşewitîne.
- Belavkirina soketan: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` hejmarê corean, kapasîteya heringê, matrîksa jiyan-danînê û polîtîka hilbijartinê festiye dike, `split` ji bo her coreê `SockCorePort`ekê, `Arc<CoreLoadTable>` ya parvekirî û `Arc<WakeMatrix<R>>` dide. `CoreLoadTable` ji bo her coreê `AtomicU32`ekê ji rêza kachê rêzkirî ye; `SelectPolicy::PowerOfTwo` tenê du xwendinên rawestî dike û di dema sabît de armancê dihilbijêre, `RoundRobin` nîşana xweyî ya perçeyê bikar tîne, `LeastLoaded` lêgerîna xêzikî ye. Her belavkirinê berî her tiştî bi `OwnedConnGuard::acquire` cihê barê armancê dagir dike, dema heringê tije be, betalkirî be an girtî be, bi tunebûna perçeyê xweber bagerîne. Corea armancê bi `try_recv_from` an `drain_inbox` `AdoptedSock<S>` digire, hejmara barê soketê heta zindîbûnê dimîne, piştî ku gerdûn tê berdan, hejmara vê coreê yek kêmtir dike, dema girêdanên din tune bin sifir dike.

## Pêkhateya modulan

- `src/lib.rs`: daxwazên modulan, derxistin-dubareya kokê crateê, belgekirina asta crateê û sînorkirinên lint-a giştî.
- `src/error.rs`: her şûbeke mecbûrê `MeshError` û navguyînê `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` û dawiyê rêyê ya her coreê `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` û destxweşa hêberê `MpscPush`.
- `src/wake.rs`: qulîla sê-rewîş a `CoreWakeGate` û `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` û cihê dubarekirinê ya yek-nirx.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` û `SelectPolicy`.
- `examples/spawn_dispatch.rs`: nîşandana tevahî ya serkirina futurên `!Send` yên dûr û belavkirina soketan li gorî corean.

## Mînakên bikaranînê

Mînakê jêrîn yê tevahî û pêkanîn-dibê li `examples/spawn_dispatch.rs` tê veqetandin:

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

## Paşxaneya sêwirandinê

Wehêşandina nav-core du awayên giştî hene: parvekirina rêzeke navxweyî, an jî danîna kanalên serbixwe ji bo her cotek corean. Rêzeya parvekirî hewcedariya hevkirinîna navxweyî heye, çimkî core zêdetir bin raket zêdetir dibe; kanalên serbixwe raketê sînorî digirin navbera cotek corean, lê bîranîna cihên `core_cnt²` heringan dikare pir zêdetir ji qada wehêşandina rastîn be. `hio_mesh` taybetmendiya bê-qeşeyî ya kanalên serbixwe diparêze, lê dema destnîşankirina cihan derdixe destpêka nivîsana yekem: lêhênerê sabît tenê `core_cnt²` serekên heringê û `core_cnt` qutên jiyan-danînê ne, lê lêhênerê rastîn bi cotên yekreşî yên çalak mezin dibe. Cotên corean yên bê-xebat ne cih destnîşan dikin, ne jî raketê rêza kachê çêdikin.

Sêwirana qulîla xewê li ser ne-hevsengiya lêhênera her du aliyan e. Hêber li ser her peyamê tenê `light_barrier`ekê û xwandina rewşekê dixe binye, armancên çalak an jî peyamdayî jiyan-danîna sîstemê nedişopînin; xwendar li ser her rawestandînê tenê `heavy_barrier`ekê dixe binye, û kontrola dubare ya rêzê piştî ketina rewşa xewê pencereya jiyan-danîna windakirî dadeqe. Tenê peyamên ku rastîn diguherîn `CORE_SLEEPING -> CORE_NOTIFIED` jiyan-danîna paşverûyî dike, lewma rêya bi-derbasî-pir di qada bikarhênerê de dimîne, rêya bê-xebat lêhênera kernalê dide. Qut bi rêza kachê ji bo her coreê serbixwe tije dibin, agahdariya hêberê yekê rewşa xewê ya coreên nêzîk winda nake.

Danîna soketan hilbijartina du-carî ya rasthatinî bikar tîne: her carî tenê hejmarên rawestî yên du corean dixwîne û yê sivûtir dihilbijêre, girtina navxweyî hewce nake, wêneya atomî ya hemû corean jî hewce nake. Hejmarên `CoreLoadTable` serbixwe ne, encama hilbijartinê tenê nîşandana danînê ye ne xala hevkirinîyê; rastîya rastîn ji alî `OwnedConnGuard` ve garantî tê, heringeya tije, betalkirin û girtin hemû dema tunebûna perçeyê yek dagirkirinê bi rastî bagerînin. Rewşa hilbijêrê bi perçeyê li ser vê coreê dimîne, `PowerOfTwo` û `RoundRobin` dema sabît in, `LeastLoaded` lêgerîna xêzikî ye.
