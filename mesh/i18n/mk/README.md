# hio_mesh

Меѓукернат комуникациски слој во hio извршната средина, наменет за заедничко-мемориска мултикерна и нитки-врзани-јадро извршни средини. За секој пар јадрa одржува насочен еден-продуцент-еден-конзумер канал, за секое јадро одржува инбокс во кој надворешни продуценти можат паралелно да пишуваат, и со сон-раб координира меѓукернато будење.

Над каналите и инбоксот нуди три подсистеми: `SockDispatcher` ги распределува неприкажаните сокети примени на страна на слушање според товар кон секоја јадро; `SpawnHub` по јадро гради инбокс и го дели на worker и client, `SpawnClient::spawn_on` го доставува `!Send` future на наведеното јадро за извршување; `Sharded<T>` за секое јадро држи по една `!Send` сервисна инстанца на посветена нитка и нуди меѓукернат влез за повикување. Сите овие патишта преминуваат само сопственост, не споделуваат состојба на задачи.

## Клучни карактеристики

- Леново доделена насочена SPSC матрица: `MeshSpscMatrix::new(core_cnt, ring_cap)` доделува само `core_cnt²` заглавја `CachePad<LazySpscRing<T>>`, а низите на слотови се доделуваат при првото пишување. Насочени парови без комуникација и неизкористени дијагонали не заземаат меморија на слотови. `CachePad` е поравнат на 128 бајти на x86_64 и aarch64, соседните насочени парови не се натпреваруваат за кеш редови. Матрицата е `!Sync`, `split` по јадро го издвојува единствениот `CoreEndpoint`; крајната точка е `Send` но `!Sync`, што гарантира дека секој прстен има само една продуцентска и една конзумрска нишка.
- Сегментен без-кутија MPSC инбокс: `MpscInbox<T>` директно ги чува вредностите со `hio_queue::MpscSeg<T>`, нема алокација пред прво внесување во редот, стабилен ток се повторува во блокови од 64 слота и се задржуваат два резервни блока, повеќе нема пакување во кутија за секоја порака. Внесувањето во редот прво `pending_cnt.fetch_add(1, Release)` па потоа пишување на вредноста, повторното прегледување на сон-раб нема да промаши елемент што се објавува; `try_pop` откако ќе извлече `fetch_sub(1, AcqRel)`, при среќање со заземнет но не објавен елемент повлекува наместо празно вртење, `trim_spare` може да го врати резервниот блок. Продуцентите пишуваат преку `MpscPush<'_, T>`, инбоксот сам останува `!Sync`, ограничувањето на еден конзумер важи.
- Бudeње со сон-раб: `CoreWakeGate<R>` ги координира двете страни со четири состојби `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`, машината на состојби повторно користи `hio_queue::SleepGate`, и заедно со извршувачот и другите hio компоненти го затвора истиот Dekker раб. Продуцентот прво ја објавува пораката, по `light_barrier` ја чита состојбата; само тесниот раб `CORE_SLEEPING -> CORE_PENDING` ја повикува `RemoteWake` за влез во кернелот, па откако backend-от ќе прифати се поставува `CORE_NOTIFIED`. Продуцент што ќе се судри со `CORE_PENDING` чека тоа присвојување да се утврди, не смета непратено присвојување за известено; при неуспешно будење работ се вратува на `CORE_SLEEPING`, следниот продуцент (или повторен повик) ќе ја иницира будката повторно. Конзумерот `prepare_sleep` прво влегува во сон-состојба (оваа операција доаѓа со освежување на писателскиот буфер за целиот процес), потоа повторно го прегледува редот, и само кога навистина нема работа се дозволува закашување; по враќањето од закашувањето се повикува `finish_sleep`. `WakeMatrix<R>` за секое јадро чува посебен кеш-ред-порамнет влез, може самостојно да се креира со `new`, или да се сподеи `CoreState` на извршувачот со `new_with_state`.
- Далечинско извршување на `!Send` future: ограничувањата на `SpawnClient::spawn_on` се `F: AsyncFnOnce() -> T + Send + 'static` и `T: Send + 'static`, околината на затворањето и излезот треба да поминат меѓу нитки, future конструирано во затворањето на целното јадро може да биде `!Send`, и може да држи `Rc`, `Cell`, `RefCell`. Цельното јадро го извршува затворањето откако нитката ќе влезе во `CoreContext`, и го распоредува future-от со `try_spawn_local`; panic-от се фати и се претвора во `MeshError::TaskPanicked`. Резултатот се враќа преку `RemoteJoinHandle<T>`, оваа рачка е базирана на `hio_queue::Oneshot` без-клас-единечна-вредност канал, целното јадро го објавува резултатот без клас, може да се чека на првото јадро, трето јадро или надворешен извршувач; фрлањето на рачката само го прекинува чекањето, не ја откажува задачата.
- Симетрично шлеа-контејнер: `Sharded<T>` за секое јадро гради по една `!Send` сервисна инстанца на посветена нитка, `invoke_on` / `invoke_on_all` / `map_reduce` меѓукернато повикување и собирање на резултати, `stop` прво ги исцедува задачите па поедно-поедно ги повлекува. `invoke_on` испраќа само една будка: откако задачата ќе влезе во редот, самиот корен будач на шлеата едновременски го означува целниот Future и го буди циклусот; шлејниот циклус и сигналот за стоп делат иста без-клас буд-слота, при замена на стариот будач само старата кутија се веша на отпис-врска-листа и се чека слотата да се деструира пред да се ослободи. `start_with_arg` прима параметар по јадро, `start_with_enter` по создавање на движенот поставува влез-чувар што живее со работната нитка до излезот, покривајќи го `init` и сите повикувања; `start_with_enter_tick` овозможува шлејниот извршувач да ги следи мерки на тајмерот од извршната средина на повикувачот.
- Распределување на сокети: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ги фиксира бројот на јадрa, капацитетот на прстен, буд-матрицата и стратегијата на избор, `split` дава по `SockCorePort` за секое јадро, споделена `Arc<CoreLoadTable>` и `Arc<WakeMatrix<R>>`. `CoreLoadTable` за секое јадро држи кеш-ред-порамнет `AtomicU32`; `SelectPolicy::PowerOfTwo` прави само два лабави читања и во константно време го бира целот, `RoundRobin` користи приватен курсор на портот, `LeastLoaded` прави линеарно скенирање; насумниот извор е `fastrand::Rng`, семето го дава повикувачот. При секое распределување прво `OwnedConnGuard::acquire` го зазема целниот товар-слот, при полн прстен, откажување или затворање автоматски се повлекува со деструкција на конвертот. Цельното јадро го добива `AdoptedSock<S>` преку `try_recv_from` или `drain_inbox`, за време на траењето на сокетот бројачот на товар се задржува, откако чуварот ќе се ослободи бројачот на тоа јадро се намалува за еден, и се враќа на нула кога нема други врски.

## Подредба на датотечки

- `src/lib.rs`: изјави на модули, ре-експорт на коренот на crate, документација на ниво на crate и глобални lint ограничувања.
- `src/error.rs`: гранките на неуспех на `MeshError` и алисот `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` и крајна точка по јадро `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` и рачка за продуцент `MpscPush`.
- `src/wake.rs`: четири-состојбен сон-раб на `CoreWakeGate` и `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` и `RemoteJoinHandle` базирано на `hio_queue::Oneshot`.
- `src/sharded.rs`: `Sharded<T>` симетрично шлеа-контејнер, двостепено стартување и животен циклус на влез-чувар.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` и `SelectPolicy`.
- `examples/spawn_dispatch.rs`: целосна демонстрација на далечинско извршување на `!Send` future и дистрибуција на сокети по јадро.

## Користење и интерфејс

Подолу е целосен работен пример што одговара на `examples/spawn_dispatch.rs`:

```rust
//! Изведување `!Send` future на работно јадро, и распределување сокети меѓу сите јадрa во mesh.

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

/// Примкање далечински изведено работно јадро.
const SPAWN_CORE: usize = 0;

/// Број на сокети дадени на распределувачот.
const CONN_CNT: usize = 16;

/// Број на јадрa што распределувачот ги покрива.
const CORE_CNT: usize = 3;

/// Капацитет на прстен: секој распределен сокет може да се смести, нема повлекување поради полн ред.
const RING_CAP: usize = CONN_CNT;

/// Буџет на операции и задачи што работната нитка ги обработува по циклус.
const BUDGET: usize = 32;

/// Симулиран линеарен сокет: не е `Copy`, па при распределување се поместува како вистинска дескриптор.
struct MockUnboundSock {
  /// Уникатна ознака наместо дескриптор на датотека.
  fd_id: usize,
}

/// Детерминистичка адреса на спротивниот крај изведена од ознаката на сокетот.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Буд рачка поддржана од безграничен канал.
///
/// Будка испратена меѓу повторното прегледување при сон и закашувањето останува во редот, затоа
/// работната нитка нема да се заглави врз веќе случено известување.
#[derive(Clone)]
struct ParkWake {
  /// Будење на закашана работна нитка.
  tx: Sender<()>,
}

impl ParkWake {
  /// Создавање на приемната страна што ја држи работната нитка и соодветната рачка.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Креирање рачка за јадро што никогаш не се закашува.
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

/// Локален задачен будач што ги ослободува закашаните нитки.
struct ThreadWake {
  /// Нитка заглавена во `block_on`.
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

/// Го вози `fut` на нитката на повикот до завршување.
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

/// За едно јадро ги исцедува изведените операции и локалните задачи, сè додека `stop` не се постави.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` прво ги извршува зачеканите операции, па под целиот бариер на сон-вратата
    // повторно го прегледува инбоксот и локалниот ред, и дури тогаш дозволува закашување.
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

/// Изведува `!Send` future на `SPAWN_CORE` и чека резултат.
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
    // Две локални променливи `Rc<Cell>` го прават овој future `!Send`; двете се
    // креираат и користат само на работното јадро, никогаш на нитката на повикот.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Ослободување на заката работна нитка, да нејзиниот циклус го забележи стоп-знакот.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Распределување симулирани сокети со квадратно насумно избор, и проверка на ослободување на товар.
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

  // Јадро 0 делува како примајќок: секој сокет се бира со квадратно насумно
  // стратегија и се поместува преку насочениот прстен на целното јадро.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Секој порт ги исцедува сокетите насочени кон своето јадро.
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

  // Фрлање на примените сокети ги ослободува сите чувари и ја враќа табелата на товар на нула.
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

Меѓукернатата комуникација има два чести пристапа: споделување на еден глобален ред, или создавање на посебен канал за секој пар јадрa. Глобалниот ред бара глобална синхронизација, колку повеќе јадрa толку поголемо се натпреварувањето; посебните канали го ограничуваат натпреварувањето на еден пар јадрa, но меморијата на слотовите за `core_cnt²` прстена може значително да надмине вистинската комуникациска количина. `hio_mesh` го задржува без-класниот карактер на посебните канали, а истовремено го одложува алоцирањето на слотови до прво пишување: фиктниот трошок е само `core_cnt²` прстен-глави и `core_cnt` буд-врати, вистинскиот трошок расте со активните насочени парови. Неактивен пар јадрa ниту алоцира слотови, ниту создава кеш-ред натпреварување.

Дизајнот на сон-раб е насочен кон асиметријата на трошок на двете страни. Продуцентот за секоја порака извршува само еден `light_barrier` и едно читање на состојба, целта `CORE_RUNNING` или `CORE_NOTIFIED` не предизвикува системски повик; конзумерот при секое закашување извршува само еден `heavy_barrier`, и со повторното прегледување на редот по влегувањето во сон-состојба го затвора прозорецот на изгубено будење. Само продуцент што присвојува од `CORE_SLEEPING` кон `CORE_PENDING` ја повикува backend-будката, и дури откако backend-от ќе прифати се објавува `CORE_NOTIFIED`; при неуспех се вратува на `CORE_SLEEPING`, известувањето на следниот продуцент ќе ја иницира будката повторно. Продуцент што ќе се судри со `CORE_PENDING` во тек присвојување ќе чека тоа да се утврди пред да одлучи, затоа нема раб каде „присвоено но никогаш испратено" се смета за известено. Вратите се појадно полнети по кеш-ред по јадро, известувањето на еден продуцент не го невалидира сон-состојбата на соседното јадро.

Поставувањето на сокети користи двојен случаен избор: секој пат се читаат само лабани бројачи за два јадра и се избира помалку оптоварениот, без глобален заклучок и без атомски сноти на сите јадра. Бројачите на `CoreLoadTable` се независни, резултатот од изборот е само совет за поставување а не точка на синхронизација; вистинската точност ја гарантира `OwnedConnGuard`, полн прстен, поништување и затворање автоматски се враќаат точно еднаш при деструкција на омотокот. Состојбата на селекторот останува со портот на локалното јадро, `PowerOfTwo` и `RoundRobin` се константно време, `LeastLoaded` е линеарно скенирање.
