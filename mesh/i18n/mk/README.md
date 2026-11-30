[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Слој за меѓуждрна комуникација во hio работна средина, наменет за споделена меморија на мултискоре и врзани на нишки работни средини. За секој пар јадра одржува насочен канал со еден продуцент и еден конзумер, за секое јадро одржува пошта во која надворешни продуценти можат да пишуваат конкурентно, и користи тристаена раба на сон за координација на меѓуждрното будење.

Предоставува два подсистема врз каналите и поштите: `SockDispatcher` ги распрскува незаврзаните сокети примени на страната на следење меѓу јадра според оптоварувањето; `SpawnHub` создава пошти по јадро и ги дели на worker и client, `SpawnClient::spawn_on` ги испраќа `!Send` future-ови на определено јадро за извршување. Двата патеки само ја пренесуваат сопствеността и не ја споделуваат состојбата на задачата.

## Клучни карактеристики

- Леново доделена насочена SPSC матрица: `MeshSpscMatrix::new(core_cnt, ring_cap)` доделува само `core_cnt²` заглавја `CachePad<LazySpscRing<T>>`, а низите на слотови се доделуваат при првото пишување. Насочени парови без комуникација и неизкористени дијагонали не заземаат меморија на слотови. `CachePad` е поравнат на 128 бајти на x86_64 и aarch64, соседните насочени парови не се натпреваруваат за кеш редови. Матрицата е `!Sync`, `split` по јадро го издвојува единствениот `CoreEndpoint`; крајната точка е `Send` но `!Sync`, што гарантира дека секој прстен има само една продуцентска и една конзумрска нишка.
- Интразивна MPSC пошта: `MpscInbox<T>` за секоја вредност доделува еден `#[repr(C)]` омоток, чворот за поврзување е во полињето нула, така што едно ставање во редот вклучува само еден boxing доделок и една незадолжителна `swap`. Ставањето прво го зголемува бројачот на изостанати, па потоа го објавува поврзувањето, повторно претресувањето на рабата на сонот не пропушта елемент што се поврзува; `try_pop` на конзумерската страна користи backoff кога ќе сретне `PopRes::Busy`, не кружи празно. Продуцентот пишува преку `MpscPush<'_, T>`, самата пошта останува `!Sync`, ограничувањето за еден конзумер останува валидно.
- Тристаено будење со раба на сон: `CoreWakeGate<R>` координира двете страни со три состојби: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. Продуцентот прво ја објавува пораката, извршува `light_barrier` па ја чита состојбата; само тесната раба `CORE_SLEEPING -> CORE_NOTIFIED` ја повикува `RemoteWake` за влез во јадрото. Конзумерот `prepare_sleep` прво влегува во состојба на сон, извршува `heavy_barrier`, потоа повторно ја претресува редот, само ако навистина нема работа дозволува суспендирање; по враќање од суспендирањето се повикува `finish_sleep`. `WakeMatrix<R>` за секое јадро чува посебен кеш-редовно поравнат затвор, може да се изгради со `new` независно, или со `new_with_state` да се споделува `CoreState` на извршуваачот.
- Далечинско извршување на `!Send` future: ограничувањата на `SpawnClient::spawn_on` се `F: AsyncFnOnce() -> T + Send + 'static` и `T: Send + 'static`, окружењето на затворањето и излезот мораат да минат меѓу нишки, future-от изграден во затворањето на целното јадро може да биде `!Send` и може да држи `Rc`, `Cell`, `RefCell`. Целното јадро го извршува затворањето кога нишката ќе влезе во `CoreContext` и го распоредува future-от со `try_spawn_local`; panic-от се фати и се конвертира во `MeshError::TaskPanicked`. Резултатот се вратува преку `RemoteJoinHandle<T>`, рачката се темели на атомски слот со една вредност и може да чека на оригиналното јадро, на трето јадро или надворешен извршуваач; фрлањето на рачката само го прекинува чекањето, не ја поништува задачата.
- Дистрибуција на сокети: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ги фиксира бројот на јадра, капацитетот на прстенот, матрицата на будење и стратегијата на избор, `split` доставува по еден `SockCorePort` по јадро, споделено `Arc<CoreLoadTable>` и `Arc<WakeMatrix<R>>`. `CoreLoadTable` е кеш-редовно поравнат `AtomicU32` по јадро; `SelectPolicy::PowerOfTwo` врши само два лабени читања и го избира целното во константно време, `RoundRobin` користи приватен курсор на портот, `LeastLoaded` линеарно скенира. Секоја дистрибуција прво со `OwnedConnGuard::acquire` го зазема целното оптоварено слото, при полн прстен, поништување или затворање автоматски се враќа со деструкција на омотокот. Целното јадро го добива `AdoptedSock<S>` преку `try_recv_from` или `drain_inbox`, оптоварениот бројач останува додека сокетот е активен, по ослободување на чуварот бројачот за тоа јадро се намалува за еден, и станува нула кога нема други конекции.

## Структура на модули

- `src/lib.rs`: изјави на модули, ре-експорт на коренот на crate, документација на ниво на crate и глобални lint ограничувања.
- `src/error.rs`: гранките на неуспех на `MeshError` и алисот `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` и крајна точка по јадро `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` и рачка за продуцент `MpscPush`.
- `src/wake.rs`: тристаена раба на `CoreWakeGate` и `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` и слот за вратање на една вредност.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` и `SelectPolicy`.
- `examples/spawn_dispatch.rs`: целосна демонстрација на далечинско извршување на `!Send` future и дистрибуција на сокети по јадро.

## Пример за употреба

Подолу е целосен работен пример што одговара на `examples/spawn_dispatch.rs`:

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

## Дизајнерска позадина

Меѓуждрната комуникација има два чести пристапи: споделување на глобален ред или изградување на независен канал за секој пар јадра. Споделениот ред бара глобална синхронизација, колку повеќе јадра, толку потешко натпреварувањето; независните канали го ограничуваат натпреварувањето на пар јадра, но меморијата за слотови на `core_cnt²` прстени може далеку да надмине вистинскиот обем на комуникација. `hio_mesh` ја задржува безлоковата природа на независните канали, а истовремено го одложува доделувањето на слотови до првото пишување: фиксните трошоци се само `core_cnt²` заглавја на прстени и `core_cnt` затвори за будење, вистинските трошоци растат со активните насочени парови. Неактивни парови јадра ниту доделуваат слотови, ниту предизвикуваат натпреварување за кеш редови.

Дизајнот на рабата на сонот ги соочува асиметричните трошоци на двете страни. Продуцентот за секоја порака извршува само еден `light_barrier` и едно читање на состојба, целното што е во работа или веќе известено не предизвикува системски повик; конзумерот при секоја суспензија извршува само еден `heavy_barrier` и со повторно претресување на редот по влегувањето во состојба на сон го затвора прозорецот за загубено будење. Само пораката што навистина ја прешла `CORE_SLEEPING -> CORE_NOTIFIED` ја повикува позадинската служба за будење, затоа патиот со висок пропуск останува во корисничка состојба, а патиот кога е слободно се плаќа трошок на јадро. Затворите по јадро се пополнуваат на посебни кеш редови, известувањето на еден продуцент не го невалидира сонот на соседното јадро.

Поставувањето на сокети користи двојен случаен избор: секој пат се читаат само лабани бројачи за два јадра и се избира помалку оптоварениот, без глобален заклучок и без атомски сноти на сите јадра. Бројачите на `CoreLoadTable` се независни, резултатот од изборот е само совет за поставување а не точка на синхронизација; вистинската точност ја гарантира `OwnedConnGuard`, полн прстен, поништување и затворање автоматски се враќаат точно еднаш при деструкција на омотокот. Состојбата на селекторот останува со портот на локалното јадро, `PowerOfTwo` и `RoundRobin` се константно време, `LeastLoaded` е линеарно скенирање.
