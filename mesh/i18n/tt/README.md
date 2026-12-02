# hio_mesh

hio-ның ядролар арасындагы коммуникация катламы; уртак хәзерге күпъядрле һәм поток бәйләнгән ышаныч өчен. Ул һәр ядро пары өчен бер юнәлешле SPSC каналын, һәр ядро өчен тышкы ялтыручыларның бер үк вакытта язырга мөмкин булган кертә боксын тотып тора, һәм ядролар арасындагы уянуны утыру чиге белән координатлый.

Каналлар һәм кертә бокслары өстендә өч системасы: `SockDispatcher` тыңлау ягында алынган бәйле булмаган сокетларны йөк буенча ядроларга бүлә; `SpawnHub` ядро буенча кертә боксларын төзеп аларны worker һәм client итеп бүлә, `SpawnClient::spawn_on` `!Send` future-ны билгеләнгән ядрода үтәргә илтерә; `Sharded<T>` һәр ядро өчен махсус потокта `!Send` хезмәт үрнәген тотып тора һәм ядролар арасындагы чакыру керткычын тәкъдим итә. Бу юллар барысы да иялекне генә тапшыра, эш халәтен уртакламый.

## Төп үзенчәлекләр

- Ленив бүленгән юнәлешле SPSC матрицасы: `MeshSpscMatrix::new(core_cnt, ring_cap)` бары тик `core_cnt²` санында `CachePad<LazySpscRing<T>>` башлыкларын бүлә, урыннар массивы беренче язу вакытында гына бүленә. Аралашмаган юнәлешле парлар һәм кулланылмый торган диагональ урынннар хәтер алмый. `CachePad` x86_64 һәм aarch64 өчен 128 байт буенча тигезләнә, янәшә юнәлешле парлар cache-сызыклары өчен кыйнашып тормый. Матрица `!Sync`, `split` һәр ядро өчен бердәнбер `CoreEndpoint` бүлә; endpoint `Send` әмма `!Sync`, һәр әйләнмәдә бер генә итепче потогы һәм бер генә аучы потогы барлыгы тәэмин ителә.
- Бүленгән урамсыз MPSC кертә боксы: `MpscInbox<T>` кыйммәтләрне бәйгеле `hio_queue::MpscSeg<T>` аша саклый, беренче кереңнән алдында бүленми, тотрыклы агым 64 урынлы блоклар буенча кабат кулланыла һәм ике запас блок саклана, һәр хәбәр өчен урамга салмый. Кереңнән алды `pending_cnt.fetch_add(1, Release)` башкарып аннан кыйммәтне язырга, утыру чиге яңадан тикшерүе бүленеп бетүче элементларны югалтмый; `try_pop` алынганнан соң `fetch_sub(1, AcqRel)` башкара, урынлаштырылган ләкин бүленмәгән элементка очраганда кире тартыла ләкин урынында түшә, `trim_spare` запас блокларны кайтара. Ялтыручы `MpscPush<'_, T>` аша язырга, кертә боксы үзе `!Sync` булып кала, бер сарыптаучы шарты үтәлә.
- Утыру чиге уяту: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` дүрт халәт белән ике якланы координатлый, халәт машинасы `hio_queue::SleepGate` кабат кулланыла, ышаныч һәм башка hio компонентлары белән бер Деккер чиге ябыла. Ялтыручы алдынгы хәбәрне бүлә, `light_barrier` үткәрелгәннән соң халәтне укый; бары тик `CORE_SLEEPING -> CORE_PENDING` тартып чиге генә `RemoteWake` аша ядрога керә, арткы ян кабул иткәннән соң `CORE_NOTIFIED` куела. `CORE_PENDING` очраган ялтыручы бу танышның бетешен көтә, җиткерелмәгән танышны хәбәр ителгән дип саный; уяту уңышсыз булса чиге `CORE_SLEEPING` кайта, киләсе ялтыручы (яки чакыручы кабатлануы) уятуны яңадан башлый. Сарыптаучы `prepare_sleep` алдынгы утыру халәтенә керә (бу гамәл тулы процесс язу буферларын яңартуны үз эченә ала), аннан китәрчәкне яңадан тикшерә, чыннан да эш юкка гына тоткарларга ярамый; тоткарланудан кайтканнан соң `finish_sleep` чакырыла. `WakeMatrix<R>` һәр ядро өчен аерма кэш юлы тигезләнгән ишкәп тотып тора, `new` аша бәйсез төзергә яки `new_with_state` аша ышанычның `CoreState` илген уртакларга мөмкин.
- Тышкы үтәргә `!Send` future: `SpawnClient::spawn_on` шартлары `F: AsyncFnOnce() -> T + Send + 'static` һәм `T: Send + 'static`, анчагыш мохиты һәм чыгу тышкы потокта кирәк, анчагышның максат ядросында төзелгән future-сы `!Send` булырга мөмкин, `Rc`, `Cell`, `RefCell` тота ала. Максат ядросы поток `CoreContext` керткәннән соң анчагышны үтәргә һәм `try_spawn_local` аша future-ны планлаштыра; panic тоткарланып `MeshError::TaskPanicked` итеп әйләндерелә. Нәтиҗә `RemoteJoinHandle<T>` аша кайта, бу кулланма `hio_queue::Oneshot` килешүсез бер кыйммәтле каналга нигезләнгән, максат ядросы нәтиҗәне бүләгәндә килешүсез, баш ядрода, өченче ядрода яки тышкы ышанычта көтергә мөмкин; кулланманы ташлау бары тик көтүне бетерә, эшне бетерми.
- Симметрик парçalар контейнеры: `Sharded<T>` һәр ядро өчен махсус потокта `!Send` хезмәт үрнәген төзи, `invoke_on` / `invoke_on_all` / `map_reduce` ядролар арасында чакырып нәтиҗәләрне җыя, `stop` алдынгы эшләрне бушартып аннан аерма-аерма кайтара. `invoke_on` бары тик бер тапкыр уяту җибәрә: эш кертә боксына керткәннән соң парчаның үз тамыр уятылгысы максат future-н билгели һәм циклы уята; парча циклы һәм тоткарлану сигналы бер үк килешүсез уяту уртыны уртаклаша, ирегән уятылгышны алмашканда ирегән урамны пенсия сыйлытырына җыя, урын ансөзүе тәмамланганчы кайтара. `start_with_arg` һәр ядро параметры кабул итә, `start_with_enter` хәрәкәт төзелгәннән соң эш потокының чыгуына кадәр яшәүче керү саклагычын урнаштыра, `init` һәм барлык чакыруларны каплый; `start_with_enter_tick` парча ышанычына чакыручының ышаныч тимер тиксеннән тулысынча кулланырга мөмкин итә.
- Сокет таратылуы: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ядро санын, халка сыйдырышын, уяту матрицасын һәм сайлау сәясәтен билгели, `split` һәр ядрога бер `SockCorePort`, уртак `Arc<CoreLoadTable>` һәм `Arc<WakeMatrix<R>>` бирә. `CoreLoadTable` һәр ядро өчен бер кэш юлы тигезләнгән `AtomicU32`; `SelectPolicy::PowerOfTwo` бары ике ышанычлы укылуы гына башкарып даимби вакытта максатны сайлый, `RoundRobin` порт-махсус курсор куллана, `LeastLoaded` сызыклы сканирование; очраклы чыганак `fastrand::Rng`, җиде чакыручы бирә. Һәр таратылу алдынгы `OwnedConnGuard::acquire` максат йөк урынын биләү, халка тулы, бетерү яки ябу кәенә конверт ансөзүе белән автоим rollback. Максат ядро `try_recv_from` яки `drain_inbox` аша `AdoptedSock<S>` ала, сокет яшәү дәвамында йөк санлыш саклана, саклагыч азат ителгәндә бу ядро санын бергә киметә, башка бәйләнеш булмаса нульгә кайта.

## Файл үзәкләре

- `src/lib.rs`: модуль декларацияләре, crate тамыр реэкспортлары, crate дәрәҗәсендәге документация һәм глобаль lint чикләүләре.
- `src/error.rs`: `MeshError`-ның төрле бөкләү тармаклары һәм `Result<T>` псевдонимы.
- `src/spsc.rs`: `MeshSpscMatrix` һәм һәр ядро endpoint-ы `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` һәм итепче handle-ы `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` дүрт халәт чиге һәм `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` һәм `hio_queue::Oneshot` нигезендәге `RemoteJoinHandle`.
- `src/sharded.rs`: `Sharded<T>` симметрик парçalар контейнеры, ике фазагы башлангыч һәм керү саклагыч җимеш циклы.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` һәм `SelectPolicy`.
- `examples/spawn_dispatch.rs`: тыштан `!Send` future башкару һәм ядро буенча socket бүлеүнең тулы демонстрациясе.

## Куллану һәм интерфейс

Түбәндә тулы эшли торган үрнәк `examples/spawn_dispatch.rs`-ка туры килә:

```rust
// Эш ядросында `!Send` future үтәргә һәм mesh ядролар арасында сокетларны таратырга.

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

/// Тышкы чыгарылган эш ядросын кабул итә.
const SPAWN_CORE: usize = 0;

/// Таратылгычка бирелгән сокетлар саны.
const CONN_CNT: usize = 16;

/// Таратылгыч каплый торган ядролар саны.
const CORE_CNT: usize = 3;

/// Халка сыйдырышы: һәр таратылган сокет сыйдырыла, пар тулу сәбәпле rollback юк.
const RING_CAP: usize = CONN_CNT;

/// Әйбер эш циклында эш потокы эшләүче эш һәм эш бюджетлары.
const BUDGET: usize = 32;

/// Сызыклы сокет моделе: `Copy` түгел, шуңа таратылганда чын тасвирлама кебек күчә.
struct MockUnboundSock {
  /// Файл тасвирламасы урынында бердәнбер аңлаштыручы.
  fd_id: usize,
}

/// Сокет аңлаштыручыдан чыгарылган билгеләнгән капма-каршы адрес.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Чиксез канал нигезендә уяту кулланмасы.
///
/// Утыру яңадан тикшерүе һәм тоткарлану арасында җибәрелгән уяту парда кала, шуңа
/// эш потокы хәбәр ителгәндә тоткарланмый.
#[derive(Clone)]
struct ParkWake {
  /// Утыра торган эш потокын уяту.
  tx: Sender<()>,
}

impl ParkWake {
  /// Эш потокы тоткан алу якын һәм согыш кулланмасын төзергә.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Тоткарланмый торган ядро өчен кулланма төзергә.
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

/// Көтүче поток тоткарлануын ташлау өчен җирле эш уятылгысы.
struct ThreadWake {
  /// `block_on` эчендә тоткарланган поток.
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

/// Чакыручы потокта `fut` тәмамланганчы хәрәкәт итәргә.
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

/// Бер ядро өчен чыгарылган эшләр һәм җирле эшләрне `stop` куелганчы бушартырга.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` алдынгы парда торган эшләрне үтәргә, аннан утыру ишкәгенең тулы биеклек астында
    // кертә боксын һәм җирле парны яңадан тикшерергә, аннан бары тик тоткарларга ярамый.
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

/// `SPAWN_CORE` ядросында `!Send` future үтәргә һәм нәтиҗәне көтергә.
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
    // Ике `Rc<Cell>` җирле үзгәрүчеләр бу future-ны `!Send` итә; ике дә бары
    // эш ядросында төзелә һәм кулланыла, чакыручы потогында түгел.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Тоткарланган эш потокын азат итәр өчен, циклы тоткарлану билгесен күрергә.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Квадратик очраклы сайлау белән моделлештерелгән сокетларны таратырга һәм йөк азат ителешен тикшерергә.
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

  // Ядро 0 кабул итүче булып эшли: һәр сокет квадратик очраклы
  // сәясәт белән сайлана һәм максат ядросының юнәлешле халкасы аша күчә.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Һәр порт үз ядросына юлланган сокетларны бушарта.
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

  // Кабул ителгән сокетларны ташлау барлык саклагычларны азат итә һәм йөк таблицасын нульгә кайта.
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

Ядролар арасындагы коммуникация өчен ике гадилек ысул бар: бер глобаль парны уртаклау яки һәр ядро пары өчен аерма каналлар төзергә. Глобаль пар глобаль синхронизация таләп итә, ядролар артык булган саен көрәш авырлый; аерма каналар көрәшне бер ядро пары арасында чикли, ләкин `core_cnt²` халка урынны хәзерге чын эчтәге коммуникация күләменнән еш тапшырып бара. `hio_mesh` аерма каналларның килешүсез үзенчәлеген саклый, шулай ук урын бүленешен беренче язу кәенә соңга калдыра: даими чыгым бары `core_cnt²` халка башлары һәм `core_cnt` уяту ишкәпләре, чын чыгым актив юнәлешле парлар белән арта. Буш ядро пары урын бүленми, кэш юлы көрәше килтәрми.

Утыру чиге дизайны ике яктангы чыгымның тигез булмавына багышланган. Ялтыручы һәр хәбәр өчен бары бер `light_barrier` һәм бер халәт укылуы гына башкара, `CORE_RUNNING` яки `CORE_NOTIFIED` максаты систем чакыруын килтерми; сарыптаучы һәр тоткарлану өчен бары бер `heavy_barrier` гына башкара һәм утыру халәтенә кергәннән соң пар яңадан тикшерүе уяту югалту тәрәзәсен ябып тора. Бары тик `CORE_SLEEPING` дән `CORE_PENDING` итеп таныш иткән ялтыручы генә арткы ян уятуын чакыра, арткы ян кабул иткәннән соң `CORE_NOTIFIED` бүлә; уңышсыз булса `CORE_SLEEPING` кайта, киләсе ялтыручыларның хәбәре бу уятуны яңадан башлый. `CORE_PENDING` юлдагы танышты очраган ялтыручы аның бетешен көтеп аннан соң гына карар итә, шуңа "таныш ителгән ләкин беркайчан да җиткерелмәгән" чиге хәбәр ителгән дип саналмый. Ишкәп ядро буенча аерма кэш юлына тултырыла, бер ялтыручының хәбәре якын ядроларның утыру халәтен ташлап бетерми.

Socket урнашу икеләп случайлы сайлау куллана: һәр тапшыруда ике ядроның кысылмасыыз санагы гына укыла һәм җиңелрәге сайлана, глобаль элмәк кирәк түгел, һәм барлык ядроларның атомик сураты да кирәк түгел. `CoreLoadTable` санагычлары бәйсез, сайлау нәтиҗәсе бары тик урнашу киңәшләре, синхронизация ноктасы түгел; чын дөреслек `OwnedConnGuard` тәэмин итә, әйләнмә тулы булу, туздыру һәм ябу конверт туздыруда төгәл бер тотып алуны кире кайтара. Selector халәте порт белән бу ядрода кала, `PowerOfTwo` һәм `RoundRobin` константа вакыт, `LeastLoaded` сызыклы сканерлау.
