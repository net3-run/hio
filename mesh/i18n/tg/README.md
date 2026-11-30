[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Қабати алоқамонди байниҳарфакӣ дар runtime-и hio, мутобиқ ба runtime-и чандҳарфакӣ бо хотираи мусҳтарак ва пайвандкунии нах ба харфак. Барои ҳар ҷуфт харфак як канали SPSC-и самтнок нигоҳ дошта мешавад, барои ҳар харфак як inbox иҷро карда мешавад, ки истеҳлъкони берунӣ метавонанд ба он ҳамзамон нависанд, ва бо сатҳи худобидии сеҳолатӣ будозонидани байниҳарфакӣ муҳаррик аст.

Дар болои каналҳо ва inbox-ҳо ду зерсохтор фароҳам оварда мешавад: `SockDispatcher` socket-ҳои ғайрипайвастаи дар тарафи шунавандан дастгиршударо бо вобастагӣ ба бариш ба харфакҳо ҷудо мекунад; `SpawnHub` inbox-ро барои ҳар харфак сохта, ба worker ва client ҷудо мекунад, `SpawnClient::spawn_on` future-и `!Send`-ро ба харфак муайян расонидан барои иҷро. Ҳарду роҳ танҳо эҳсосотро мегузаронанд, ҳолати вазифаро мусҳтарак намераванд.

## Хусусиятҳои асосӣ

- Матритсаи SPSC-и самтнок бо ҷойгиркунии оҳиста: `MeshSpscMatrix::new(core_cnt, ring_cap)` танҳо `core_cnt²` сарлавҳаи `CachePad<LazySpscRing<T>>`-ро ҷойгир мекунад, массиви ҷойҳо танҳо дар навишти аввал ҷойгир карда мешавад. Ҷуфтҳои самтнок бегоҳамовуҷуда ва хатҳои диагоналии истифоданашуда ҳеҷ ҷойро ишғол намекунанд. `CachePad` дар x86_64 ва aarch64 бо 128 байт мураттаб карда мешавад, ҷуфтҳои самтнок-и ҳамнавор сатҳи кэшро рақобат намекунад. Матритса `!Sync` аст, `split` ҳар харфакро ба `CoreEndpoint`-и ягона тақсим мекунад; endpoint `Send` аст, аммо `!Sync`, ки кафолат медиҳад ҳар як ҳалқа танҳо як нахи истеҳлъкон ва як нахи истеъмолкунанда дорад.
- Inbox-и MPSC-и таваҷҷуҳӣ: `MpscInbox<T>` барои ҳар қиммат як омади `#[repr(C)]` ҷойгир мекунад, гиреҳи пайваст дар саҳони сифр ҷойгир аст, бинобар ин як ҷойгиркунӣ танҳо як бастаркунии ҷойгиршуда ва як `swap`-и бидуни интизорӣ. Ҷойгиркунӣ аввал шумораи коркардинашударо зиёд мекунад, баъд пайвастро нашр мекунад, бозсозии сатҳи худобидӣ унсуре, ки дар ҳолати пайвасткунӣ аст, гум намешавад; `try_pop`-и тарафи истеъмолкунанда дар ҳоли `PopRes::Busy` аз бозгашт истифода мебарад, холӣ намедорад. Истеҳлъкунанда тавассути `MpscPush<'_, T>` нависан, худи inbox `!Sync` мемонад, маҳдудияти як истеъмолкунанда ҳифз карда мешавад.
- Худобидии сатҳии сеҳолатӣ: `CoreWakeGate<R>` бо се ҳолати `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` ҳарду тарафро муҳаррик аст. Истеҳлъкунанда аввал паёмро нашр мекунад, `light_barrier`-ро иҷро карда, ҳолатро мехонад; танҳо сатҳи торики `CORE_SLEEPING -> CORE_NOTIFIED` даъвати `RemoteWake`-ро ба ядро мебарорад. `prepare_sleep`-и истеъмолкунанда аввал ба ҳолати худобӣ меравад, `heavy_barrier`-ро иҷро мекунад, баъд сифоро бозсозӣ мекунад, танҳо вақте ки воқеан кор нест, оёндан (suspend) иҷозат дорад; пас аз бозгашт аз оёндан `finish_sleep` даъо мешавад. `WakeMatrix<R>` барои ҳар харфак як дарвозаи мустақилона мураттабкардашудаи сатҳи кэшро нигоҳ медорад, метавонад бо `new` ба таври мустақил ҳолат эҷод кунад, ё бо `new_with_state` `CoreState`-и иҷрокунандаро мусҳтарак кунад.
- Иҷрои remote-и future-и `!Send`: маҳдудиятҳои `SpawnClient::spawn_on` инҳоанд: `F: AsyncFnOnce() -> T + Send + 'static` ва `T: Send + 'static`; муҳити closure ва баромад бояд байни нах гузаронида шаванд, future-и дар харфаки мақсад сохташуда метавонад `!Send` бошад ва `Rc`, `Cell`, `RefCell`-ро бардошта бошад. Харфаки мақсад closure-ро пас аз ворид шудани нах ба `CoreContext` иҷро мекунад, бо `try_spawn_local` future-ро муҳаррик аст; panic дастгир шуда ба `MeshError::TaskPanicked` табдил дода мешавад. Натиҷа тавассути `RemoteJoinHandle<T>` бармегардад, ин handle бар пояи саҳони атомии якқимматӣ аст, дар харфак аслӣ, харфаки сеюм ё иҷрокунандаи берунӣ интизор шудан мумкин аст; партофтани handle танҳо интизориро боз мекунад, вазифаро нест намекунад.
- Тақсимоти socket: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` шумораи харфакҳоро, ҳаҷми ҳалқаро, матритсаи худобидиро ва сиёсати интихоро муайян мекунад; `split` барои ҳар харфак як `SockCorePort`, `Arc<CoreLoadTable>`-и мусҳтарак ва `Arc<WakeMatrix<R>>` медиҳад. `CoreLoadTable` барои ҳар харфак як `AtomicU32`-и мураттабкардашудаи сатҳи кэш дорад; `SelectPolicy::PowerOfTwo` танҳо ду хондиши шилпак мекунад ва дар вақти доимӣ мақсадро интихоб мекунад, `RoundRobin` курсори махсуси портро истифода мебарад, `LeastLoaded` сканни хаттӣ аст. Дар ҳар тақсимот аввал `OwnedConnGuard::acquire` ҷойи бариши мақсадро ишғол мекунад, ҳангоми пур шудани ҳалқа, бекорсозӣ ё пӯшидан бо омадани омад худкор баргашт мешавад. Харфаки мақсад тавассути `try_recv_from` ё `drain_inbox` `AdoptedSock<S>`-ро гирифта, то омондани socket шумораи бариш нигоҳ дошта мешавад, пас аз озод шудани guard шумораи ин харфак як кам мешавад, вақте ки пайвасти дигар нест, ба сифр мерасад.

## Сохтори модулҳо

- `src/lib.rs`: эълоноти модулҳо, бозбароради решаи crate, ҳуҷҷатноматозии сатҳи crate ва маҳдудиятҳои lint-и ҷумҳуравӣ.
- `src/error.rs`: шохаҳои хатои `MeshError` ва алиаси `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` ва endpoint-и ҳар харфак `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` ва handle-и истеҳлъкунанда `MpscPush`.
- `src/wake.rs`: сатҳи сеҳолатии `CoreWakeGate` ва `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` ва саҳони бозгашти якқимматӣ.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ва `SelectPolicy`.
- `examples/spawn_dispatch.rs`: намоиши пурраи иҷрои remote-и future-и `!Send` ва тақсимоти socket ба харфакҳо.

## Намунаи истифода

Намунаи пурраи коркунандаи зер мутобиқ ба `examples/spawn_dispatch.rs` аст:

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

## Заминаи таҳия

Дар алоқамонди байниҳарфакӣ ду усули маъмул мавҷуд аст: як сифори ҷумҳуравӣ мусҳтарак кардан, ё барои ҳар ҷуфт харфак канали мустақил сохтан. Сифори ҷумҳуравӣ ниёз ба ҳамгиркунии ҷумҳуравӣ дорад, чанки харфакҳо зиёдтар, рақобат вазнинтар мешавад; канали мустақил рақобатро байни як ҷуфт харфак маҳдуд мекунад, аммо ҷойи `core_cnt²` ҳалқа метавонад аз ҳад зиёд аз ҳаҷми алоқаи воқеӣ бошад. `hio_mesh` хосияти бидуни қулфи канали мустақилро нигоҳ дошта, ҷойгиркунии ҷойҳоро то навишти аввал оҳиста мекунад: сарфаи доимӣ танҳо `core_cnt²` сарлавҳаи ҳалқа ва `core_cnt` дарвозаи худобидӣ аст, сарфаи воқеӣ бо ҷуфтҳои самтнок-и фаъол меафзояд. Ҷуфтҳои харфакҳои бекор на ҷой ҷойгир мекунанд, на рақобати сатҳи кэш эҷод намекунанд.

Таҳияи сатҳи худобидӣ барои асимметрияи сарфаи ҳарду тараф аст. Истеҳлъкунанда дар ҳар паём танҳо як `light_barrier` ва як хондиши ҳолат иҷро мекунад, харфакҳои дар кор ё ахира огоҳшуда даъвати системавиро ба амал намеоранд; истеъмолкунанда ҳар оёндан танҳо як `heavy_barrier` иҷро мекунад, ва бозсозии сифор пас аз ворид шудан ба ҳолати худобӣ оинаи худобидии гумшударо пӯшида мекунад. Танҳо паёмҳое, ки воқеан аз `CORE_SLEEPING -> CORE_NOTIFIED` гузаштанд, backend-и худобидиро даъо мекунанд, бинобар ин роҳи суръати баланд дар ҳолати корбарӣ мемонад, роҳи бекор танҳо сарфаи ядроеро мебардорад. Дарвозаҳо бар харфак мустақилона сатҳи кэшро пур мекунанд, огоҳии як истеҳлъкунанда ҳолати худобии харфакҳои ҳамнаворро беэътибор намекунад.

Ҷойгиркунии socket бо интихоби тасодуфии дувоме коркарда мешавад: ҳар маротиба танҳо ду ҳисоббарҳамии шилпаки харфакҳо хонда шуда, сабтрин интихоб мешавад, қулфи ҷумҳуравӣ лозим нест, ва сурати атомии ҳамаи харфакҳо низ лозим нест. Ҳисоббарҳоҳои `CoreLoadTable` мустақиланд, натиҷаи интихоб танҳо ишораи ҷойгиркунӣ аст, нуқтаи ҳамгиркунӣ нест; дурустии воқеӣ бо `OwnedConnGuard` кафолат дода мешавад, пур шудани ҳалқа, бекорсозӣ ва пӯшидан ҳама дар омадани омад як бор ишғолро дақиқ бармегардонад. Ҳолати интихобкунанда бо порт дар ин харфак мемонад, `PowerOfTwo` ва `RoundRobin` дар вақти доимӣ, `LeastLoaded` бо сканни хаттӣ кор мекунанд.
