[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

«hio» Ռատունայի ամիջուկային հաղորդակցության մակարդակը, որն ուղղված է ընդհանուր հիշողությամբ բազմամիջուկային և հյուսվածքների միջուկին կապված ռատունային համակարգերին։ Յուրաքանչյուր միջուկի զույգի համար պահպանվում է ուղղված մեկ-արտադրող մեկ-կերող ալիք, յուրաքանչյուր միջուկի համար՝ արտաքին արտադրողների կողմից համաժամանակապես գրվող անվաղ, և երեք վիճակների քնի սահմաններով կոորդինացվում է ամիջուկային արթնացումը։

Ալիքների և անվաղների վերևում տրամադրվում են երկու ենթամակարդակ՝ `SockDispatcher`-ը լսող կողմից ստացված անկապ կապերը ծանցվածքի համաձայն բաշխում է միջուկների միջև, `SpawnHub`-ը միջուկների համար ստեղծում անվաղներ և բաժանում է դրանք `worker` և `client`, `SpawnClient::spawn_on`-ը `!Send` future-ն ուղարկում է որոշակի միջուկում կատարվելու համար։ Երկու ուղիներն էլ փոխանցում են միայն սեփականություն, չեն կիսում խնդրի վիճակը։

## Հիմնական առանցքներ

- Ազդեցիկ բաշխման ուղղված SPSC մատրից՝ `MeshSpscMatrix::new(core_cnt, ring_cap)`-ը միայն `core_cnt²` `CachePad<LazySpscRing<T>>` գլխավոր տարրեր է բաշխում, տարրերի մատույցները բաշխվում են առաջին գրության ժամանակ։ Կապ չունեցող ուղղված զույգերը և օգտագործված անկյունագիծը տարրային հիշողություն չեն զբաղեցնում։ `CachePad`-ը x86_64-ում և aarch64-ում 128 բայթով հավասարեցվում է, հարևան ուղղված զույգերը չեն մրցում հիշողության տողերի համար։ Մատրիցը `!Sync` է, `split`-ը միջուկների համար առանձնացնում է միակ `CoreEndpoint`, իսկ նկատվածները `Send` են, բայց `!Sync`, ապահովելով յուրաքանչյուր ալիքի միակ արտադրող հյուսվածք և միակ կերող հյուսվածք։
- Միջամտող MPSC անվաղ՝ `MpscInbox<T>`-ը յուրաքանչյուր արժեքի համար բաշխում է `#[repr(C)]` հապյուր, հղումների հանգույցը գտնվում է զրո հատկության մեջ, հետևաբար մեկ ցուցակագրում ներառում է մեկ փաթեթավորման բաշխում և մեկ սպասում չունեցող `swap`։ Թվացումը նախ մեծացնում է ակնկալվող հաշվիչը, ապա հրապարակում հղումը, քնի սահմանի վերապարզումը չի կարող չտեսնել հղումների հետ միացվող տարրերը, իսկ փորձագործողի `try_pop`-ը `PopRes::Busy` հանդիպելիս օգտագործում է հետվանում, չի դատարկ արտահայտվում։ Արտադրողը գրում է `MpscPush<'_, T>` միջոցով, անվաղը ինքնին `!Sync` է մնում, մեկ կերողի սահմանափակումը վավեր է։
- Երեք վիճակների քնի սահմանի արթնացում՝ `CoreWakeGate<R>`-ը երկու կողմերը կոորդինացնում է `CORE_RUNNING`, `CORE_SLEEPING` և `CORE_NOTIFIED` երեք վիճակներով։ Արտադրողը նախ հրապարակում է ընծան, `light_barrier`-ի անցումից հետո կարդում է վիճակը, միայն `CORE_SLEEPING -> CORE_NOTIFIED` բարակ սահմանն է դիմում `RemoteWake`-ի համակարգի մեջ։ Կերողը `prepare_sleep`-ում նախ մտնում է քնի վիճակ, կատարում `heavy_barrier`, ապա վերապարզում է ցուցակը, թույլատրվում է ընդմիջում միայն եթե իսկապես աշխատանք չկա, ընդմիջումի վերադարձից հետո դիմվում է `finish_sleep`։ `WakeMatrix<R>`-ը յուրաքանչյուր միջուկի համար պահպանում է անկախ հիշողության տողով հավասարեցված դարպաս, որը կարելի է անկախ վիճակ ստեղծել `new`-ով կամ կիսատ վարողի `CoreState`-ը `new_with_state`-ով։
- Ամանուշյակ կատարման `!Send` future՝ `SpawnClient::spawn_on`-ի սահմանափակումները `F: AsyncFnOnce() -> T + Send + 'static` և `T: Send + 'static` են, փակ հատվածի միջավայրը և ելքը պետք է անցնեն հյուսվածքների միջով, իսկ նպատակային միջուկում ստեղծված future-ը կարող է լինել `!Send`, կարող է պահել `Rc`, `Cell`, `RefCell`։ Նպատակային միջուկը փակ հատվածը կատարում է, երբ հյուսվածքը մտնում է `CoreContext`, և `try_spawn_local`-ով կազմակերպում է future, `panic`-ը ստացվում է և փոխակերպվում `MeshError::TaskPanicked`։ Արդյունքը վերադարձվում է `RemoteJoinHandle<T>` միջոցով, այս ձեռքը հիմնված է մեկարժեք ատոմային տարրի վրա, կարելի է սպասել սկզբնական միջուկում, երրորդ միջուկում կամ արտաքին վարողում, ձեռքի կորուստը միայն վերացնում է սպասումը, չեղարկում չէ խնդիրը։
- Կապերի բաշխում՝ `SockDispatcher::new(core_cnt, ring_cap, wake, policy)`-ը ֆիքսում է միջուկների քանակը, ալիքի տարողությունը, արթնացման մատրիցը և ընտրության քայլագիծը, `split`-ը տալիս է յուրաքանչյուր միջուկի համար մեկ `SockCorePort`, ընդհանուր `Arc<CoreLoadTable>` և `Arc<WakeMatrix<R>>`։ `CoreLoadTable`-ը յուրաքանչյուր միջուկի համար մեկ հիշողության տողով հավասարեցված `AtomicU32` է, `SelectPolicy::PowerOfTwo`-ը անում է միայն երկու մեղմ կարդում և ընտրում է նպատակը հաստատուն ժամանակում, `RoundRobin`-ը օգտագործում է խանդի անկախ հավատարման, `LeastLoaded`-ը գծային քննություն է անում։ Յուրաքանչյուր բաշխումում նախ `OwnedConnGuard::acquire`-ը զբաղեցնում է նպատակային ծանցվածքի տարրը, ալիքի ամբողջացում, չեղարկում կամ փակում դեպքում հապյուրի օտարացման հետ ավտոմատ վերականգնում է։ Նպատակային միջուկը `try_recv_from`-ով կամ `drain_inbox`-ով ստանում է `AdoptedSock<S>`, կապի գոյատևման ընթացքում ծանցվածքի հաշվիչը պահպանվում է, պաշտպանի բացարձակումից հետո այդ միջուկի հաշվիչը նվազեցվում է մեկով, այլ կապեր չլինելիս՝ զրոյի։

## Մոդուլների կառուցվածք

- `src/lib.rs`՝ մոդուլների հայտարարություն, crate արմատի վերահայտարարություն, crate մակարդակի փաստաթղթեր և ընդհանուր lint սահմանափակումներ։
- `src/error.rs`՝ `MeshError`-ի ընկճումների ճյուղեր և `Result<T>` կեղծանուն։
- `src/spsc.rs`՝ `MeshSpscMatrix` և յուրաքանչյուր միջուկի նկատված `CoreEndpoint`։
- `src/mpsc.rs`՝ `MpscInbox` և արտադրողի ձեռք `MpscPush`։
- `src/wake.rs`՝ `CoreWakeGate` երեք վիճակների սահմաններ և `WakeMatrix`։
- `src/spawn.rs`՝ `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` և մեկարժեք հետ վերադարձի տարր։
- `src/dispatch.rs`՝ `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` և `SelectPolicy`։
- `examples/spawn_dispatch.rs`՝ ամանուշյակ կատարման `!Send` future և միջուկների ըստ կապերի բաշխման ամբողջական ցուցադրություն։

## Օգտագործման օրինակ

Ցանցված ամբողջական կատարելի օրինակը համապատասխանում է `examples/spawn_dispatch.rs`-ին՝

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

## Նախագծման ֆոն

Ամիջուկային հաղորդակցության երկու տարածված մեթոդ կա, ընդհանուր ցուցակի կիսում կամ յուրաքանչյուր միջուկի զույգի համար անկախ ալիքի ստեղծում։ Ընդհանուր ցուցակը պահանջում է գլոբալ սինխրոնացում, միջուկները շատանալիս մրցակցությունը ավելի ուժեղանում է, անկախ ալիքները մրցակցությունը սահմանափակում են մեկ զույգի միջև, բայց `core_cnt²` ալիքների տարրային հիշողությունը կարող է շատ գերազանցել իրական հաղորդակցության ծավալը։ `hio_mesh`-ը պահպանում է անկախ ալիքների փականզրկ հատկությունը, միաժամանակ տարրերի բաշխումը հետաձգում է առաջին գրմանը, հաստատուն ծախսը միայն `core_cnt²` ալիքի գլուխներն են և `core_cnt` արթնացման դարպասները, իսկ իրական ծախսը մեծանում է ակտիվ ուղղված զույգերի հետ։ Անջնված միջուկային զույգերը ոչ հիշողություն են բաշխում, ոչ հիշողության տողերի մրցակցություն են առաջացնում։

Խնի սահմանի դիզայնը նկատի է ունեում երկու կողմերի ծախսերի ասիմետրիան։ Արտադրողը յուրաքանչյուր ընծայի համար անում է միայն մեկ `light_barrier` և մեկ վիճակի կարդում, գործարկվող կամ ծանուցված նպատակը համակարգային կանչ չի շարժում, իսկ կերողը յուրաքանչյուր ընդմիջման ժամանակ անում է միայն մեկ `heavy_barrier` և քնի վիճակ մտնելուց հետո ցուցակի վերապարզումով փակում է արթնացման կորուստի առանձնահատուկ հատվածը։ Միայն իսկապես `CORE_SLEEPING -> CORE_NOTIFIED` սահմանն անցնող ընծաներ են շարժում հետնաբազանի արթնացումը, հետևաբար բարձր հոսքի ուղին պահվում է օգտագործողի վիճակում, իսկ թոուզ ուղին միայն համակարգի արժանավոր ծախս է ներառում։ Դարպասները միջուկների ըստ անկախ հիշողության տողեր են լրացնում, մեկ արտադրողի ծանուցումը հարևան միջուկի քնի վիճակը անվավեր չի դարձնում։

Կապերի տեղավորումը օգտագործում է երկուքական պատահական ընտրություն, յուրաքանչյուր անգամ կարդում է միայն երկու միջուկի մեղմ հաշվիչները և ընտրում ավելի թեթևը, գլոբալ փական չի պահանջվում, ոչ թե բոլոր միջուկների ատոմային լուսանկար։ `CoreLoadTable`-ի հաշվիչները յուրաքանչյուրը ինքնուրույն են, ընտրության արդյունքը միայն տեղավորման ցուցիչ է, ոչ թե սինխրոնացման կետ, իսկ իսկական ճշտությունը ապահովվում է `OwnedConnGuard`-ով, ալիքի ամբողջացում, չեղարկում և փակում դեպքում հապյուրի օտարացման ժամանակ ճշգրիտ վերականգնվում է մեկ զբաղեցում։ Ընտրիչի վիճակը խանդի հետ մնում է տեղական միջուկում, `PowerOfTwo`-ը և `RoundRobin`-ը հաստատուն ժամանակ են, `LeastLoaded`-ը՝ գծային քննություն։
