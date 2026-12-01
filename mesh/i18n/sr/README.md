# hio_mesh

Слој међујезиграчне комуникације у hio runtime-у, намењен runtime окружењу са дељеном меморијом на више језгра и везивањем нити. За сваки пар језгра одржава усмерени канал са једним продуцентом и једним потрошачем, за свако језгро одржава сандуче у који спољашњи продуценти могу конкурентно да пишу, и користи ивицу спавања за координацију међујезиграчног буђења.

Изнад канала и сандука обезбеђује три подсистема: `SockDispatcher` расподељује недовезане сокете примљене на слушачкој страни на језгра према оптерећењу; `SpawnHub` прави сандуче по језгрима и дели их на worker и client, `SpawnClient::spawn_on` слање `!Send` future-а на одређено језгро за извођење; `Sharded<T>` за свако језгро држи инстанцу `!Send` сервиса на посвећеној нити и обезбеђује улазну тачку за међујезиграчне позиве. Све ове путање преносе само сопственост, не деле стање задатака.

## Кључне карактеристике

- Лено додељена усмерена SPSC матрица: `MeshSpscMatrix::new(core_cnt, ring_cap)` додељује само `core_cnt²` заглавља `CachePad<LazySpscRing<T>>`, док се масив слотова додељује тек при првом упису. Некомуницирајући усмерени парови и некоришћени дијагонални елементи не заузимају меморију слотова. `CachePad` је поравнат на 128 бајта на x86_64 и aarch64, па суседни усмерени парови не улазе у сукоб над кеш линијама. Матрица је `!Sync`; `split` издваја јединствено `CoreEndpoint` по језгру; тачка је `Send` али `!Sync`, што гарантује да сваки прстен има само једну нит произвођача и једну нит потрошача.
- Сегментирано непакирано MPSC сандуче: `MpscInbox<T>` чува вредности директно у `hio_queue::MpscSeg<T>`, не додељује меморију пре првог уметања, стабилан ток се поново користи у блоковима од 64 слотова уз два резервна блока, више се не пакује свака порука. При уметању прво `pending_cnt.fetch_add(1, Release)` па се упише вредност; поновна провера ивице спавања неће пропустити елемент који се објављује. `try_pop` после извајања ради `fetch_sub(1, AcqRel)`; при сусрету са резервисаним а необјављеним елементом изазива повлачење (backoff) уместо празног тркала, `trim_spare` може да врати резервни блок. Продуценти пишу кроз `MpscPush<'_, T>`, само сандуче остаје `!Sync`, ограничење једног потрошача важи.
- Буђење ивице спавања: `CoreWakeGate<R>` координацију обе стране одржава са четири стања — `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; машина стања поново користи `hio_queue::SleepGate` и затвара исту Dekker ивицу са извршиоцем и осталим hio компонентама. Продуцент прво објави поруку, изврши `light_barrier` и тек онда прочита стање; само ивица `CORE_SLEEPING -> CORE_PENDING` позива `RemoteWake` за улазак у језгро ОС-а, тек када бек-енд прихвати постави се `CORE_NOTIFIED`. Продуцент који направи `CORE_PENDING` чека да преузимање буде завршено и не третира неодређено преузимање као обавештеност; неуспех буђења враћа ивицу на `CORE_SLEEPING`, следећи продуцент (или поновни покушај позиваоца) поново иницира буђење. Потрошач `prepare_sleep` прво уђе у стање спавања (та радња са собом носи општепроцесно ажурирање писаних бубњева), онда поново провери ред и дозволи суспензију само ако заиста нема посла; после враћања из суспензије позива `finish_sleep`. `WakeMatrix<R>` за свако језгро чува независно врата поравнано са линијом кеша; може се независно креирати са `new` или делити `CoreState` извршиоца кроз `new_with_state`.
- Далекинско извођење `!Send` future-а: ограничења `SpawnClient::spawn_on` су `F: AsyncFnOnce() -> T + Send + 'static` и `T: Send + 'static`; окружење затвора и излаз морају премостити нити, future ког затвор конструише у циљном језгру може бити `!Send` и држати `Rc`, `Cell`, `RefCell`. Циљно језгро извршава затвор након што нит уђе у `CoreContext` и распоређује future преко `try_spawn_local`; паник се хвата и претвара у `MeshError::TaskPanicked`. Резултат се враћа кроз `RemoteJoinHandle<T>`; та ручка се ослања на `hio_queue::Oneshot` безбравни канал за јединствену вредност — циљно језгро објављује резултат без брава, чекање је могуће на изворном језгру, трећем језгру или спољашњем извршиоцу; одбацивање руце прекида чекање али не поништава задатак.
- Симетрички фракциониран контејнер: `Sharded<T>` за свако језгро конструише инстанцу `!Send` сервиса на посвећеној нити; `invoke_on` / `invoke_on_all` / `map_reduce` врше међујезиграчне позиве и агрегирају резултате; `stop` прво испуни задатке па по један одузима. `invoke_on` шаље само једно буђење: након што задатак уђе у ред, сопствени коренски будилак фракције истовремено означује циљни Future и буди циклус; циклус фракције и сигнал заустављања деле исти безбрави слот за буђење, при замени старог будилака стара кутија се само веси на листу за отказивање и ослобађа се тек када се слот деструктује. `start_with_arg` прима аргументе по језгрима, `start_with_enter` након успостављања управљачког прогамa инсталира чувара уласка који живи до изласка радне нити и покрива `init` и све позиве; `start_with_enter_tick` даје фракционом извршиоцу да настави са временским откуцајима извршиоца позиваоца.
- Диспавери сокетови: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` фиксира број језгра, капацитет прстена, матрицу буђења и стратегију одабира; `split` даје по језгру један `SockCorePort`, дељени `Arc<CoreLoadTable>` и `Arc<WakeMatrix<R>>`. `CoreLoadTable` има по језгро један `AtomicU32` поравнат са линијом кеша; `SelectPolicy::PowerOfTwo` ради само два лабава читања и бира циљ за константно време, `RoundRobin` користи курсор приватан за порт, `LeastLoaded` линеарно скенира; извор случајности је `fastrand::Rng`, семе даје позивалац. Свако диспечење прво преко `OwnedConnGuard::acquire` заузима циљни слот оптерећења; када је прстен пун, откаже се или затвори, омотач се аутоматски повлачи при деструктуји. Циљно језгро преко `try_recv_from` или `drain_inbox` добија `AdoptedSock<S>`; док сокет живи бројач оптерећења се одржава, када се гард ослободи бројач тог језгра се смањи за један и дође на нулу када не постоји друга веза.

## Распоред фајлова

- `src/lib.rs`: изјаве модулa, реизвоз из корена крејта, документација на нивоу крејта и глобална lint ограничења.
- `src/error.rs`: сви грешачки огранци `MeshError` и алијас `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` и тачка по језгру `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` и ручик произвођача `MpscPush`.
- `src/wake.rs`: четири стања ивице спавања `CoreWakeGate` и `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` и `RemoteJoinHandle` заснован на `hio_queue::Oneshot`.
- `src/sharded.rs`: `Sharded<T>` симетрички фракциониран контејнер, двопхазни старт и животни циклус чувара уласка.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` и `SelectPolicy`.
- `examples/spawn_dispatch.rs`: комплетна демонстрација далеког извођења `!Send` фјучера и диспечења сокета по језгрима.

## Употреба и интерфејс

Следећи комплетан, покренутљив пример одговара `examples/spawn_dispatch.rs`:

```rust
//! Изврши `!Send` future на радном језгру и расподели сокете између језгра mesh-а.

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

/// Прихвати даљински изведено радно језгро.
const SPAWN_CORE: usize = 0;

/// Број сокетова који се предаје диспачеру.
const CONN_CNT: usize = 16;

/// Број језгра које диспачер покрива.
const CORE_CNT: usize = 3;

/// Капацитет прстена: сваки распоређени сокет се може сместити, нема повлачења због пунг прстена.
const RING_CAP: usize = CONN_CNT;

/// Буџет операција и задатака које радна нит обрађује по кругу.
const BUDGET: usize = 32;

/// Симулиран линеарни сокет: није `Copy`, зато се при диспечењу помера као стварни дескриптор.
struct MockUnboundSock {
  /// Јединствени идентификатор уместо дескриптора фајла.
  fd_id: usize,
}

/// Детерминистичка адреса супротне стране изведена из идентификатора сокета.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Ручка буђења потпрта безграничним каналом.
///
/// Буђење испратено између поновне провере спавања и суспензије остаје у реду, зато
/// радна нит неће блокирати на већ допрељеном обавештењу.
#[derive(Clone)]
struct ParkWake {
  /// Буди суспендовану радну нит.
  tx: Sender<()>,
}

impl ParkWake {
  /// Направи примаоц који држи радна нит и одговарајућу ручку.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Направи ручку за језгро које се никада не суспендује.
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

/// Будиоц локалног задатка који раскида чекање суспендоване нити.
struct ThreadWake {
  /// Нит блокирана у `block_on`.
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

/// Покусај `fut` на нити позиваоца до завршетка.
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

/// Испуни изведене операције и локалне задатке за једно језгро док се `stop` не постави.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` прво изврши опремљене операције, па под пуном баријером врата за спавање
    // поново провери сандуче и локални ред, и тек онда дозволи суспензију.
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

/// Изврши `!Send` future на `SPAWN_CORE` и чекај резултат.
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
    // Две локалне `Rc<Cell>` променљиве чине овај future `!Send`; обе се стварају и користе
    // само на радном језгру, никад на нити позиваоца.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Ослободи суспендовану радну нит, да њен циклус види сигнал заустављања.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Расподели симулиране сокете двојним случајним одабирањем и провери ослобађање оптерећења.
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

  // Језгро 0 делује као пријемник: сваки сокет бира стратегија
  // двојног случајног одабирања и помера се кроз усмерени прстен циљног језгра.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Сваки порт испуња сокете наменске за своје језгро.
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

  // Одбацивање прихваћених сокетова ослобађа све гарде и враћа табелу оптерећења на нулу.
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

## Контекст дизајна

Међујезиграчна комуникација има два честа приступа: дељени глобални ред или одвојени канал за сваки пар језгра. Глобални ред захтева глобалну синхронизацију, и што је више језгра то је теже сукобљење; одвојени канали сукобљење ограничавају на један пар језгра, али меморија за слотове `core_cnt²` прстенова може далеко надмашити стварни саобраћај. `hio_mesh` чува безбравну природу одвојених канала, а доделу слотова одлаже до првог уметања: фиксни трошак су само `core_cnt²` глава прстенова и `core_cnt` врата за буђење, стварни трошак расте са активним усмереним паровима. Неактивни парови језгра нити не додељују слотове, нити не стварају сукобљење линија кеша.

Дизајн ивице спавања циљан је на асиметрију трошка на обе стране. Продуцент по поруци изврши само један `light_barrier` и једно читање стања; циљ у стању `CORE_RUNNING` или `CORE_NOTIFIED` не изазива системски позив; потрошач по суспензији изврши само један `heavy_barrier`, а прозор изгубљеног буђења затвара се поновном провером реда након уласка у стање спавања. Само продуцент који преузме ивицу од `CORE_SLEEPING` на `CORE_PENDING` позива бек-енд буђење; бек-енд објављује `CORE_NOTIFIED` тек након прихватања. Неуспех враћа ивицу на `CORE_SLEEPING`, а обавештење следећег продуцента поново иницира ово буђење. Продуцент који наиђе на преузимање `CORE_PENDING` у току чека да оно буде завршено пре одлуке, па зато не постоји ивица „преузето али никад испоручено" која се третира као обавештеност. Врата су по језгру независно попунута на кеш линијама, тако да обавештење једног продуцента неће изазвати исказивање кеш линије стања спавања суседног језгра.

Позиционирање сокета користи избор дубине два: сваки пут се читају само опуштени бројачи два језра и бира се онај са мањим оптерећењем, без глобалног закључавања и без атомског снимка свих језара. Бројачи у `CoreLoadTable` су независни по језгру; резултат избора је само сугестија за позиционирање, не синхронизациона тачка; стварна тачност гарантује `OwnedConnGuard`, који прецизно повлачи једно заузимање при деструкцији омотача у случају пуног прстена, поништавања или затварања. Стање селектора остаје на локалном језгру са портом; `PowerOfTwo` и `RoundRobin` су константног времена, `LeastLoaded` је линеарни скен.
