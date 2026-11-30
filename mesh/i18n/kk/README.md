[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio жайлының ядралар арасы қарым-қатынас қабаты, ортақ жады көп ядролы және жіпке байланған жайлындарға арналған. Ол әр ядро жұбына бағытталған бір-өндіруші-бір-тұтынушы арнасын, әр ядроға сыртқы өндірушілердің бір уақытта жазатын келіп түсу қорабын ұстайды және үш күйлі ұйқы шекарасы арқылы ядралар арасы оятуды үйлестіреді.

Арна мен келіп түсу қорабының үстінде екі жүйе қарайды: `SockDispatcher` тыңдау жағынан келген байланбаған сокеттерді жүктеме бойынша ядроларға таратады; `SpawnHub` ядро бойынша келіп түсу қораптарын құрып, worker мен client-қа бөледі, `SpawnClient::spawn_on` `!Send` future-ны көрсетілген ядроға орындауға жібереді. Екі жол да тек иелікті ғана береді, тапсырма күйін бөліспейді.

## Негізгі ерекшеліктер

- Кешіктірілген бөлінетін бағытталған SPSC матрицасы: `MeshSpscMatrix::new(core_cnt, ring_cap)` тек `core_cnt²` `CachePad<LazySpscRing<T>>` басын бөледі, жер массиві алғаш жазу кезінде ғана бөлінеді. Байланыспайтын бағытталған жұптар мен қолданылмаған диагональдар жер жадын айналыспайды. `CachePad` x86_64 пен aarch64-та 128 байтқа теңестіріледі, көршілес бағытталған жұптар бір-бірінің кэш жолына тартыспайды. Матриц `!Sync`, `split` ядро бойынша бірегей `CoreEndpoint` кесіп алады; ұштық `Send` бірақ `!Sync`, әр шеңберде бір ғана өндіруші жіп пен бір тұтынушы жіп болуын қамтамасыз етеді.
- Ішкі енуші MPSC келіп түсу қорабы: `MpscInbox<T>` әр мәнге бір `#[repr(C)]` қабырғаша бөледі, байланыс түйіні нөлінші өрісте орналасқан, сондықтан бір кезекке қоюда бір ғана қаптама жады бөлу және бір күтпесіз `swap` орындалады. Кезекке қою алдымен қаралып жатқан санағышты арттырып, содан кейін байланысты жариялайды, ұйқы шекарасының қайта тексеруі байланысудағы элементті жоғалтпайды; тұтынушы жағындағы `try_pop` `PopRes::Busy` кездессе кідіріс қағидасын қолданады, бос айналу жасайды. Өндіруші `MpscPush<'_, T>` арқылы жазады, келіп түсу қорабының өзі `!Sync` күйін сақтайды, бір тұтынушы шектеуі орындалады.
- Үш күйлі ұйқы шекарасы ояту: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` үш күйімен екі жақты үйлестіреді. Өндіруші алдымен хабарламаны жариялайды, `light_barrier` орындап, күйді оқиды; тек `CORE_SLEEPING -> CORE_NOTIFIED` тар шекарасы ғана `RemoteWake` арқылы ядроға кіреді. Тұтынушы `prepare_sleep` алдымен ұйқы күйіне кіреді, `heavy_barrier` орындайды, қайта жаңадан кезекті тексереді, шынымен іс-әрекет жоқ болса ғана ілгерілетуге рұқсат етеді; ілгеріледінен кейін `finish_sleep` шақырады. `WakeMatrix<R>` әр ядроға деректемеде қосалқылы бір кэш жолы теңестірілген қақпа сақтайды, `new` арқылы тәуелсіз күй құруға, `new_with_state` арқылы жайлындаудың `CoreState`-ін бөлісуге болады.
- Алыс орындау `!Send` future: `SpawnClient::spawn_on` шектеулері `F: AsyncFnOnce() -> T + Send + 'static` және `T: Send + 'static`, жабынды аясы мен шығыс жіптер арасында өтуі керек, жабынды мақсат ядросында құрылған future `!Send` болуы мүмкін, `Rc`, `Cell`, `RefCell` ұстауы мүмкін. Мақсат ядро жіп `CoreContext`-ке кіргеннен кейін жабындыны орындайды, `try_spawn_local` арқылы future-ны бағдарламаға қояды; panic қамтылып `MeshError::TaskPanicked`-қа айналдырылады. Нәтиже `RemoteJoinHandle<T>` арқылы қайтарылады, бұл құрылғы бір мәнді атомдық жерге негізделген, бастапқы ядрода, үшінші ядрода немесе сыртқы жайлындауда күтуге болады; құрылғыны тастау тек күтуді алыстатады, тапсырманы тоқтата алмайды.
- Сокет тарату: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ядро санын, шеңбер сыйымдылығын, ояту матрицасы мен таңдау саясатын бекітеді, `split` әр ядроға бір `SockCorePort`, ортақ `Arc<CoreLoadTable>` және `Arc<WakeMatrix<R>>` береді. `CoreLoadTable` әр ядроға бір кэш жолы теңестірілген `AtomicU32` сақтайды; `SelectPolicy::PowerOfTwo` екі рет ғана бос оқуды орындап тұрақты уақытта мақсатты таңдайды, `RoundRobin` порттық жеке көрсеткішті қолданады, `LeastLoaded` сызықтық скан жасайды. Әр тарату алдымен `OwnedConnGuard::acquire` мақсат жүктеме жерін береді, шеңбер толған, тоқтатылған немесе жабылғанда қабырғаша ыдырау кезінде автоматты түрде кері қайтады. Мақсат ядро `try_recv_from` немесе `drain_inbox` арқылы `AdoptedSock<S>` алады, сокет өмір сүрген кезде жүктеме санағышы сақталады, орама босатқанда сол ядро санағышы бірге кеміді, басқа қосылу болмаса нөлге қайтады.

## Модуль құрылымы

- `src/lib.rs`: модуль декларациялары, crate түбін қайта экспорттау, crate деңгейлі құжаттама және жалпы lint шектеулері.
- `src/error.rs`: `MeshError`-дің әр сәтсіз тармағы мен `Result<T>` алиастері.
- `src/spsc.rs`: `MeshSpscMatrix` және ядро бойынша ұштықтар `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` және өндіруші құрылғысы `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` үш күйлі шекара және `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` және бір мәнді қайтару жері.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` және `SelectPolicy`.
- `examples/spawn_dispatch.rs`: алыс орындау `!Send` future және ядро бойынша сокет таратудың толық демонстрациясы.

## Пайдалану үлгісі

Төмендегі толық іске асырылғыш үлгі `examples/spawn_dispatch.rs`-ға сәйкес келеді:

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

## Құрылымдық аяқтама

Ядралар арасы қарым-қатынас үшін екі кеңінен қолданылатын әдіс бар: бір жаһандық кезекті бөлісу немесе әр ядро жұбына деректеме арна құру. Жаһандық кезек жаһандық синхронизацияны талап етеді, ядролар көбейген сайын бәсекелестік ауырлайды; деректеме арна бәсекелестікті екі ядро арасында ғана шектейді, бірақ `core_cnt²` шеңбердің жер жады нақты қарым-қатынас көлемінен әлдеқайда артық болуы мүмкін. `hio_mesh` деректеме арналардың қаспезбес қасиетін сақтайды, сонымен қатар жер бөлінуді алғаш жазуға дейін кейінгіге шегереді: тұрақты шығын тек `core_cnt²` шеңбер басы мен `core_cnt` ояту қақпасы, нақты шығын белсенді бағытталған жұптармен өседі. Бос ядро жұптары жерді де бөлмейді, кэш жолы бәсекелестігін де тудырмейді.

Ұйқы шекарасының құрылымы екі жақтың шығынының асимметриясына арналған. Өндіруші әр хабарламада бір ғана `light_barrier` мен бір күй оқуды орындайды, жұмыс істеп тұрған немесе хабарламалы мақсат жүйе шақырымын тудырмейді; тұтынушы әр ілгерілетуде бір ғана `heavy_barrier` орындайды, ұйқы күйіне кіргеннен кейінгі кезекті қайта тексеру ояту жоғалту терезесін жабады. Шынымен `CORE_SLEEPING -> CORE_NOTIFIED` шекарасын кесіп өтетін хабарлама ғана артқы ояту құрылысын шақырады, сондықтан жоғары өнімді жол қолданушы күйінде қалады, бос жол ғана ядро құнын төлейді. Қақпа ядро бойынша деректеме кэш жолымен толтырылады, бір өндірушінің хабарламасы көрші ядроның ұйқы күйін өтірік жеткізмейді.

Сокет орналасуы екінші рет кездейсоқ таңдауды қолданады: әр рет тек екі ядроның бос санағыштарын оқиды жеңілдіктерін таңдайды, жаһандық құлыптың қажеті жоқ, барлық ядролардың атомдық суреті де қажет емес. `CoreLoadTable` санағыштары әрқайсысы деректеме, таңдау нәтижесі синхронизация нүктесі емес, орналасу кезеңдігі ғана; шынымен дұрыстықты `OwnedConnGuard` қамтамасыз етеді, шеңбер толған, тоқтатылған және жабылған кезде қабырғаша ыдырау кезінде бір ғана беру нақты кері қайтатын. Таңдаушы күйі портпен бірге сол ярода қалады, `PowerOfTwo` мен `RoundRobin` тұрақты уақытта, `LeastLoaded` сызықтық скан жасайды.
