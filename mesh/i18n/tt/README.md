[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio runtime өчен ядро-ара коммуникация катламы, уртак хәфизага нигезләнгән күп ядролы һәм потокка байланган runtime-лар өчен. Ул һәр ядро пары өчен бер юнәлештәге SPSC каналын, һәр ядро өчен тышкы итепчеләр бервакытта яза ала торган inbox-ны саклый, һәм өч халәтле уяну кыры аша ядро-ара уянуны синхронизацияли.

Канал һәм inbox-лар өстендә ике асырама системаны тәкъдим итә: `SockDispatcher` тыңлау ягында кабул ителгән бәйле түгел socket-ларны ядролар арасында өялү буенча бүлә; `SpawnHub` һәр ядро өчен inbox төзи һәм аны worker һәм client итеп бүлә, `SpawnClient::spawn_on` `!Send` future-ны билгеләнгән ядрога башкару өчен җибәрә. Ике юл да иялекне генә тапшыра, вазыйфа халәтен уртаклашмый.

## Төп үзенчәлекләр

- Ленив бүленгән юнәлешле SPSC матрицасы: `MeshSpscMatrix::new(core_cnt, ring_cap)` бары тик `core_cnt²` санында `CachePad<LazySpscRing<T>>` башлыкларын бүлә, урыннар массивы беренче язу вакытында гына бүленә. Аралашмаган юнәлешле парлар һәм кулланылмый торган диагональ урынннар хәтер алмый. `CachePad` x86_64 һәм aarch64 өчен 128 байт буенча тигезләнә, янәшә юнәлешле парлар cache-сызыклары өчен кыйнашып тормый. Матрица `!Sync`, `split` һәр ядро өчен бердәнбер `CoreEndpoint` бүлә; endpoint `Send` әмма `!Sync`, һәр әйләнмәдә бер генә итепче потогы һәм бер генә аучы потогы барлыгы тәэмин ителә.
- Күмешеле MPSC inbox: `MpscInbox<T>` һәр кыйммәт өчен `#[repr(C)]` конверты бүлә, бәйләү ноды нуль-чанлыгында урнаша, шуңа күрә бер inbox-ка алу бер генә җыю бүлеүе һәм бер генә көтүсез `swap` таләп итә. Алу беренче рәвештә көтеп торган санагыны арттыра, аннан бәйләүне чыгара, уяну кырының яңадан тикшерүе бәйләнгән элементны узу ямый; аучы ягындагы `try_pop` `PopRes::Busy` очраганда кече китү (backoff) куллана, буш түбәнәлми. Итепче `MpscPush<'_, T>` аша яза, inbox үзе `!Sync` кала, бер аучы чикләнүе саклана.
- Өч халәтле уяну кыры: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` өч халәте аша ике якны көйләү ала. Итепче беренче рәвештә хәбәрне чыгара, `light_barrier` үткәч халәтне укый; бары тик `CORE_SLEEPING -> CORE_NOTIFIED` тар кыры `RemoteWake` аша kernel'гә кертүне чакыра. Аучы `prepare_sleep` алыңда йоклау халәтенә керә, `heavy_barrier` үткәч тәрәзәне яңадан тикшерә, чыннан да эш юклыгында гына җибәрү рөхсәт ителә; җибәрүдән кайткач `finish_sleep` чакырыла. `WakeMatrix<R>` һәр ядро өчен аерым cache-сызык тигезләнгән gate саклый, `new` белән аерым халәт төзергә мөмкин, `new_with_state` аша executor-ның `CoreState`-ен уртаклаштырырга мөмкин.
- Тыштан `!Send` future башкару: `SpawnClient::spawn_on` чикләүләре `F: AsyncFnOnce() -> T + Send + 'static` һәм `T: Send + 'static`, closure мөхите һәм чыгу нәтиҗәсе аерма потоклар аша үтәргә тиеш, closure махсус ядро эчендә төзелгән future `!Send` булырга мөмкин, `Rc`, `Cell`, `RefCell` тотарга мөмкин. Махсус ядро поток `CoreContext`-ка кергәч closure-ны башкара, `try_spawn_local` аша future-ны тәртипләү; panic тотыла һәм `MeshError::TaskPanicked` итеп әйләндерелә. Нәтиҗә `RemoteJoinHandle<T>` аша кайта, бу handle бер кыйммәтле атомик слотка нигезләнгән, баш ядрода, өченче ядрода яки тышкы executor-да көтеп була; handle-ны ыргаклау бары тик көтүне ыргаклый, вазыйфаны туздырмый.
- Socket бүлеү: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ядро санын, әйләнмә сыйдырышын, уяну матрицасын һәм сайлау сәясәтен билгели, `split` һәр ядрога бер `SockCorePort`, уртак `Arc<CoreLoadTable>` һәм `Arc<WakeMatrix<R>>` бирә. `CoreLoadTable` һәр ядро өчен cache-сызык тигезләнгән `AtomicU32`; `SelectPolicy::PowerOfTwo` ике генә кысылмасыыз уку башкара һәм константа вакытта махсусны сайлый, `RoundRobin` порт-шәхси курсор куллана, `LeastLoaded` сызыклы сканерлау ясый. Һәр бүләүдә беренче рәвештә `OwnedConnGuard::acquire` махсус өялү слотын тотып ала, әйләнмә тулы булганда, туздыру яки ябу вакытында конверт туздыру белән авто-кайтару башкарыла. Махсус ядро `try_recv_from` яки `drain_inbox` аша `AdoptedSock<S>` ала, socket яшәгән вакыт өялү санагы саклана, guard ыргакланганнан соң бу ядро санагы бергә киметелә, башка тоташулар юк булганда нульгә кире кайта.

## Модуль төзелеше

- `src/lib.rs`: модуль декларацияләре, crate тамыр реэкспортлары, crate дәрәҗәсендәге документация һәм глобаль lint чикләүләре.
- `src/error.rs`: `MeshError`-ның төрле бөкләү тармаклары һәм `Result<T>` псевдонимы.
- `src/spsc.rs`: `MeshSpscMatrix` һәм һәр ядро endpoint-ы `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` һәм итепче handle-ы `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` өч халәтле кыры һәм `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` һәм бер кыйммәтле кире слот.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` һәм `SelectPolicy`.
- `examples/spawn_dispatch.rs`: тыштан `!Send` future башкару һәм ядро буенча socket бүлеүнең тулы демонстрациясе.

## Куллану үрнәкләре

Түбәндә тулы эшли торган үрнәк `examples/spawn_dispatch.rs`-ка туры килә:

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

## Дизайн нигезе

Ядро-ара коммуникация өчен ике киң таралган ысул бар: уртак глобаль тәрәзәне уртаклашу яки һәр ядро пары өчен аерым канал ясау. Уртак тәрәзә глобаль синхронизация таләп итә, ядролар күбәйсә кыйнау авырлаша; аерым каналлар кыйнауды бер ядро пары арасында чикли, әмма `core_cnt²` әйләнмәнең урыннар хәтере чынлы аралашу күләменнән бик зур булырга мөмкин. `hio_mesh` аерым каналларның элмәксез үзенчәлеген саклый, шул ук вакытта урыннәр бүленүен беренче язуга кичерә: тулы булмаса чыгым `core_cnt²` әйләнмә башлыклары һәм `core_cnt` уяну gate-лары гына, чын чыгым актив юнәлешле парлар белән арта. Буш ядро парлары я урыннәр бүлми, я cache-сызык кыйнауы тудырмый.

Уяну кыры дизайны ике якның тигез булмаган чыгымнарына каршы. Итепче һәр хәбәр өчен бер генә `light_barrier` һәм бер халәт укуын башкара, эшли торган яки хәбәр ителгән махсусны kernel-гә систем чакыруы чакырмай; аучы һәр җибәрү өчен бер генә `heavy_barrier` башкара, һәм уяну халәтенә кергәннән соң тәрәзәне яңадан тикшерү узу уяну фәнезәсен япа. Бары тик `CORE_SLEEPING -> CORE_NOTIFIED` аша чыккан хәбәрләр генә backend уянуны чакыра, шуңа югары кыңгыравы юлы user-тибәдә кала, буш юл генә kernel чыгымын түли. Gate-лар ядро буенча аерым cache-сызыкларга тултырыла, бер итепчеләнең хәбәре янәшә ядроларның уяну халәтен буш итми.

Socket урнашу икеләп случайлы сайлау куллана: һәр тапшыруда ике ядроның кысылмасыыз санагы гына укыла һәм җиңелрәге сайлана, глобаль элмәк кирәк түгел, һәм барлык ядроларның атомик сураты да кирәк түгел. `CoreLoadTable` санагычлары бәйсез, сайлау нәтиҗәсе бары тик урнашу киңәшләре, синхронизация ноктасы түгел; чын дөреслек `OwnedConnGuard` тәэмин итә, әйләнмә тулы булу, туздыру һәм ябу конверт туздыруда төгәл бер тотып алуны кире кайтара. Selector халәте порт белән бу ядрода кала, `PowerOfTwo` һәм `RoundRobin` константа вакыт, `LeastLoaded` сызыклы сканерлау.
