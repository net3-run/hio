# hio_mesh

hio орындау кезеңінің ядроаралық байланыс қабатты, ортақ жадылы көпжәдес және жіпке байланыстырылған орындау кезеңіне арналған. Ол әр ядро жұбы үшін бағытталған бір өндіруші–бір тұтынушы арнасын ұстайды, әр ядро үшін сыртқы өндірушілер қатар жазға алатын кіру қобдысын ұстайды және ядроаралық оятуды үйлестіру үшін ұйқы шетін қолданады.

Арналар мен кіру қобдыстарының үстінде үш талшық жүйе ұсынады: `SockDispatcher` тыңдау жағынан алынған байланбаған сокеттерді жүктеме бойынша ядроларға таратады; `SpawnHub` ядроға сай кіру қобдысын құрып, оны worker мен client-ке бөледі, `SpawnClient::spawn_on` `!Send` future-ді белгіленген ядрода орындауға жібереді; `Sharded<T>` әр ядро үшін арнайы жіпте `!Send` қызмет instance-ін ұстайды және ядроаралық шақыру кіру нүктесін қамтамасыз етеді. Осы жолдардың бәрі тек мендікті ғана береді, тапсырма күйін ортақ қолданбайды.

## Негізгі ерекшеліктер

- Кешіктірілген бөлінетін бағытталған SPSC матрицасы: `MeshSpscMatrix::new(core_cnt, ring_cap)` тек `core_cnt²` `CachePad<LazySpscRing<T>>` басын бөледі, жер массиві алғаш жазу кезінде ғана бөлінеді. Байланыспайтын бағытталған жұптар мен қолданылмаған диагональдар жер жадын айналыспайды. `CachePad` x86_64 пен aarch64-та 128 байтқа теңестіріледі, көршілес бағытталған жұптар бір-бірінің кэш жолына тартыспайды. Матриц `!Sync`, `split` ядро бойынша бірегей `CoreEndpoint` кесіп алады; ұштық `Send` бірақ `!Sync`, әр шеңберде бір ғана өндіруші жіп пен бір тұтынушы жіп болуын қамтамасыз етеді.
- Сегментті қорапсыз MPSC кіру қобдысы: `MpscInbox<T>` мәндерді тікелей `hio_queue::MpscSeg<T>` арқылы сақтайды, алғашқы қатарға қоюға дейін бөлміді алмайды, тұрақты ағын 64 ұяшық блоктарды қайта пайдаланады және екі резервтік блок сақтайды, әр хабарламаны қораптауды тоқтатады. Қатарға қою алдымен `pending_cnt.fetch_add(1, Release)` орындайды, содан кейін мәнді жазады; ұйқы шетінің қайта тексеруі жарияланудағы элементтерді өткірілмейді. `try_pop` алғаннан кейін `fetch_sub(1, AcqRel)` орындайды, орындалған бірақ жарияланбаған элементті кездергенде бос айналуының орнына кетеді, `trim_spare` резервтік блоктарды қайтара алады. Өндірушілер `MpscPush<'_, T>` арқылы жазады; кіру қобдысының өзін `!Sync` күйінде ұстайды, бір тұтынушы шарты орындалады.
- Ұйқы шеті оятуы: `CoreWakeGate<R>` екі жақты да `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` төрт күй арқылы үйлестіреді; күй машинасы `hio_queue::SleepGate`-ті қайта пайдаланады, орындаушы мен басқа hio компоненттерімен бір Dekker шетін жағады. Өндіруші алдымен хабарламаны жариялайды, `light_barrier` орындағаннан кейін күйді оқиды; тек `CORE_SLEEPING -> CORE_PENDING` тар шеті ғана `RemoteWake` арқылы ядроға енеді, арткабел қабылдағаннан кейін ғана `CORE_NOTIFIED` қояды. `CORE_PENDING`-ке ұрпак жеткен өндіруші осы талап анықталғанша күтеді, жетпеген талапты хабарланған деп санамайды; ояту сәтсіз болса шет `CORE_SLEEPING`-ке қайтады, келесі өндіруші (немесе шақырушы қайталауы) оятуды қайта бастайды. Тұтынушының `prepare_sleep` алдымен ұйқы күйіне кіреді (бұл операция бүкіл процесс жазу буферін жаңартады), содан кейін қатарды қайта тексереді, нақты жұмыс жоқ болғанда ғана іліктуге рұқсат етеді; іліктуден қайтқаннан кейін `finish_sleep` шақырады. `WakeMatrix<R>` әр ядро үшін бөлек кэш-жолын теңестірілген шет сақтайды; `new` арқылы тәуелсіз күй жасауға болады, `new_with_state` арқылы орындаушының `CoreState`-ін ортақ қолдануға болады.
- Қашықтан `!Send` future орындау: `SpawnClient::spawn_on` шарттары — `F: AsyncFnOnce() -> T + Send + 'static` және `T: Send + 'static`; жабу ортасы мен шығыс жіп арасында өтуі керек, жабу ішінде мақсат ядросында құрылған future `!Send` болуы мүмкін, `Rc`, `Cell`, `RefCell` ұстауы мүмкін. Мақсат ядросы жіп `CoreContext`-ке кіргеннен кейін жабыны орындайды және future-ді `try_spawn_local` арқылы жоспарлайды; panic қолданылып `MeshError::TaskPanicked`-қа аударылады. Нәтиже `RemoteJoinHandle<T>` арқылы қайтарылады, бұл тұтқасы `hio_queue::Oneshot` блоксыз бір мәнді арнаға негізделген; мақсат ядросы нәтижені блоксыз жариялайды, бастапқы ядрода, үшінші ядрода немесе сыртқы орындаушыда күтуге болады; тұтқаны жою тек күтуді алып тастайды, тапсырманы тоқтатпайды.
- Симметриялы шарақ контейнер: `Sharded<T>` әр ядро үшін арнайы жіпте `!Send` қызмет instance-ін құрады; `invoke_on` / `invoke_on_all` / `map_reduce` ядроаралық шақыру жасап нәтижелерді жиінейді; `stop` алдымен тапсырмаларды босатып, содан кейін бір-бірлеп қайтарады. `invoke_on` бір ғана оятуды жібереді: тапсырма қатарға қойылғаннан кейін шарақтың өз түпкі оятушысы мақсат Future-ні белгілеп циклді оятады; шарақ циклі мен тоқтату сигналы бір блоксыз ояту ұяшығын ортақ қолданады, ескі оятушыны алмастырғанда ескі қорапты ғана арылау тізіміне иелеп, ұяшық талданғанша босатылмайды. `start_with_arg` ядроға параметрдер қабылдайды; `start_with_enter` айдапты құрылғаннан кейін жұмыс жібімен бірге шығарғанша өмір сүретін кіру қорғанысын орнатады, `init` пен барлық шақыруларды қамтиды; `start_with_enter_tick` шарақ орындаушысын шақырушының орындау кезеңінің таймер тарабын қолдануға мүмкіндік береді.
- Сокет таратуы: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ядро санын, сақин сыйымдылығын, ояту матабын және таңдау саясатын бекітеді; `split` әр ядроға бір `SockCorePort`, ортақ `Arc<CoreLoadTable>` және `Arc<WakeMatrix<R>>` береді. `CoreLoadTable` әр ядроға бір кэш-жолын теңестірілген `AtomicU32` сақтайды; `SelectPolicy::PowerOfTwo` екі бос оқуды ғана орындап тұрақты уақытта мақсатты таңдайды, `RoundRobin` порттың жеке курсорын қолданады, `LeastLoaded` сызықты тарау жасайды; кездейсоқ көз `fastrand::Rng`, тұқым шақырушы береді. Әр тарату алдымен `OwnedConnGuard::acquire` арқылы мақсат жүктеме ұяшығын бастырады; сақин толы, болдырмау немесе жабу болғанда конверт талданғанда автоматты түрде қайта оралады. Мақсат ядросы `try_recv_from` немесе `drain_inbox` арқылы `AdoptedSock<S>` алады; сокеттің өмірі барысында жүктеме есебі сақталады, қорған босатқаннан кейін осы ядро есебі бірге кемиді, басқа байланыс болмаса нөлге түседі.

## Файлдар орналасуы

- `src/lib.rs`: модуль декларациялары, crate түбін қайта экспорттау, crate деңгейлі құжаттама және жалпы lint шектеулері.
- `src/error.rs`: `MeshError`-дің әр сәтсіз тармағы мен `Result<T>` алиастері.
- `src/spsc.rs`: `MeshSpscMatrix` және ядро бойынша ұштықтар `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` және өндіруші құрылғысы `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` төрткүйлі шеті мен `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` және `hio_queue::Oneshot` негізіндегі `RemoteJoinHandle`.
- `src/sharded.rs`: `Sharded<T>` симметриялы шарақ контейнері, екі кезеңді ояту және кіру қорғанысының өмір циклі.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` және `SelectPolicy`.
- `examples/spawn_dispatch.rs`: алыс орындау `!Send` future және ядро бойынша сокет таратудың толық демонстрациясы.

## Қолдану және интерфейс

Төмендегі толық іске асырылғыш үлгі `examples/spawn_dispatch.rs`-ға сәйкес келеді:

```rust
//! Жұмыс ядросында `!Send` future орындайды және mesh ядролары арасында сокеттерді таратады.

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

/// Қашықтан тудырылған жұмыс ядросыны қабылдайды.
const SPAWN_CORE: usize = 0;

/// Таратқышқа берілген сокет саны.
const CONN_CNT: usize = 16;

/// Таратқыштың қамтитын ядро саны.
const CORE_CNT: usize = 3;

/// Сақин сыйымдылығы: таратылған әр сокет сыяды, қатар толу себепті қайту болмайды.
const RING_CAP: usize = CONN_CNT;

/// Әр айналымда жұмыс жібі өңдейтін жұмыс және тапсырма бюджеті.
const BUDGET: usize = 32;

/// Сызықтық сокетті симуляция: `Copy` емес, сондықтан тарату кезінде нақты дескриптор сияқты жылжиды.
struct MockUnboundSock {
  /// Файл дескрипторының орнына тұрған бірден анықтаушы.
  fd_id: usize,
}

/// Сокет анықтаушысынан тудырылған анықталған қарсы жақ адресі.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Шекарасыз арнамен қолдау тапқан ояту тұтқасы.
///
/// Ұйқы қайта тексеруі мен ілікту арасында жіберілген ояту катарда қалады, сондықтан
/// жұмыс жібі бұрын болған хабарламада блокада болмайды.
#[derive(Clone)]
struct ParkWake {
  /// Ілікті жұмыс жіпін ояту.
  tx: Sender<()>,
}

impl ParkWake {
  /// Жұмыс жібі ұстайтын қабылдау жағын және сәйкес тұтқаны құру.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Ешқашан ілікпеген ядро үшін тұтқа құру.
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

/// Күтуде ілікті жіптің жергілікті тапсырма оятушысын босату.
struct ThreadWake {
  /// `block_on` ішінде блокадалған жіп.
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

/// Шақыру жіпінде `fut` толық бітелгенше іске қосу.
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

/// Бір ядро үшін тудырылған жұмыстарды және жергілікті тапсырмаларды `stop` белгіленгенше босату.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` алдымен қатардағы жұмыстарды орындайды, содан кейін ұйқы шетінің толық бөгеті астында
    // кіру қобдысын және жергілікті қатарды қайта тексереді, содан кейін ғана іліктуге рұқсат етеді.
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

/// `SPAWN_CORE`-де `!Send` future орындап, нәтижені күту.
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
    // Екі `Rc<Cell>` жергілікті айнымалы осы future-ді `!Send` етеді; екеуі де тек
    // жұмыс ядросында құрылып қолданылады, ешқашан шақыру жіпінде болмайды.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Ілікті жұмыс жіпін босатып, оның циклі тоқтату белгісін көргенше.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Екі реттік кездейсоқ таңдау арқылы симуляциялық сокеттерді таратып, жүктеме босатуды тексеру.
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

  // Ядро 0 қабылдаушы ретінде қызмет ете: әр сокет екі реттік кездейсоқ
  // саясатымен таңдалып, мақсат ядросының бағытталған сақині арқылы жылжиды.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  /// Әр порт өз ядросына жіберілген сокеттерді босатады.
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

  // Қабылданған сокеттерді жою барлық қорғандарды босатып, жүктеме кестесін нөлге түсіреді.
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

Ядроаралық байланыс үшін екі жиі кездесетін тәсіл бар: біртұтас глобалдық қатарды ортақ қолдану немесе әр ядро жұбына бөлек арна құру. Глобалдық қатар глобалдық синхронизацияны қажет етеді, ядролар көбейген сайын даулар ауырлайды; бөлек арналар дауларды бір ядро жұбы арасында шектейді, бірақ `core_cnt²` сақиннің ұяшық жадысы нақты байланыс көлемінен әлдеқайда үлкен болуы мүмкін. `hio_mesh` бөлек арналардың блоксыз қасиетін сақтай, сонымен қатар ұяшықтарды бөлуді алғашқы жазуға дейін кейінге қалдырады: тұрақты шығын тек `core_cnt²` сақин басы және `core_cnt` ояту шеті, нақты шығын белсенді бағытты жұптардың өсуіне сай өседі. Жұмыссыз ядро жұптары ұяшық бөлмейді және кэш-жол дауы тудырмайды.

Ұйқы шетінің жобасы екі жақтың шығын асимметриясына бағытталған. Өндіруші әр хабарламада бір ғана `light_barrier` және бір күй оқуды орындайды; `CORE_RUNNING` немесе `CORE_NOTIFIED` мақсат жүйелік шақыруны тудырмайды. Тұтынушы әр іліктуде бір ғана `heavy_barrier` орындайды және ұйқы күйіне кіргеннен кейінгі қатарды қайта тексеру арқылы ояту жоғалту терезесін жабады. Тек `CORE_SLEEPING`-тен `CORE_PENDING`-ке талап еткен өндіруші ғана арткабел оятуды шақырады; арткабел қабылдағаннан кейін ғана `CORE_NOTIFIED` жариялайды. Сәтсіз болса `CORE_SLEEPING`-ке қайтады, келесі өндірушінің хабары осы оятуды қайта бастайды. `CORE_PENDING`-тегі жалпы талапқа ұрпак жеткен өндіруші оның анықталғанша күтеді, сондықтан «талап етілген бірақ ешқашан жетпеген» шет хабарланған деп саналмайды. Шеттер ядро бойынша бөлек кэш-жолға толтырылады; бір өндірушінің хабары көрші ядролардың ұйқы күйін бұзбайды.

Сокет орналасуы екінші рет кездейсоқ таңдауды қолданады: әр рет тек екі ядроның бос санағыштарын оқиды жеңілдіктерін таңдайды, жаһандық құлыптың қажеті жоқ, барлық ядролардың атомдық суреті де қажет емес. `CoreLoadTable` санағыштары әрқайсысы деректеме, таңдау нәтижесі синхронизация нүктесі емес, орналасу кезеңдігі ғана; шынымен дұрыстықты `OwnedConnGuard` қамтамасыз етеді, шеңбер толған, тоқтатылған және жабылған кезде қабырғаша ыдырау кезінде бір ғана беру нақты кері қайтатын. Таңдаушы күйі портпен бірге сол ярода қалады, `PowerOfTwo` мен `RoundRobin` тұрақты уақытта, `LeastLoaded` сызықтық скан жасайды.
