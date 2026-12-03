# hio_mesh

Кръстожъдрен комуникационен слой на рантайма hio, предназначен за многоядрени системи със споделена памет и потоковозвързани рантайми. Поддържа насочен канал с един производител и един потребител за всяка двойка ядра, входяща кутия за всяко ядро, в която външни производители могат да записват едновременно, и използва ръб на съня за синхронизиране на междуядреното събуждане.

Предоставя три подсистема върху каналите и входящите кутии: `SockDispatcher` разпределя несвързаните сокове, получени от страната на слушането, към отделните ядра според натоварването; `SpawnHub` създава входяща кутия за всяко ядро и я разбива на worker и client, `SpawnClient::spawn_on` изпраща `!Send` future към посочено ядро за изпълнение; `Sharded<T>` държи инстанция на `!Send` услуга в посветен поток за всяко ядро и осигурява междуядрен извиквателен вход. Тези пъти предават само собственост, не споделят състояние на задачи.

## Основни характеристики

- Лазива насочена SPSC матрица: `MeshSpscMatrix::new(core_cnt, ring_cap)` разпределя само `core_cnt²` заглавия `CachePad<LazySpscRing<T>>`; масивът от слотове се разпределя едва при първо записване. Насочените двойки без комуникация и неизползваните диагонали не заемат памет за слотове. `CachePad` е подравнен по 128 байта на x86_64 и aarch64; съседните насочени двойки не се състезават за кеш редове. Матрицата е `!Sync`, `split` изрязва уникален `CoreEndpoint` за всяко ядро; краят е `Send`, но `!Sync`, което гарантира, че всеки пръстен има само нишка на един производител и нишка на един потребител.
- Сегментирана без кутийна MPSC входяща кутия: `MpscInbox<T>` съхранява стойности директно чрез `hio_queue::MpscSeg<T>`, не разпределя преди първото влизане в опашката, стабилен трафик се复用ва по блокове от 64 слота и се запазват два резервни блока, без да опаковва всяка съобщение. При влизане в опашката първо се извършва `pending_cnt.fetch_add(1, Release)`, след което се записва стойността; преизследването на ръба на съня не пропуска елемент, който се публикува; `try_pop` след изваждане извършва `fetch_sub(1, AcqRel)`, при среща със застъпил но непубликуван елемент се отстъпва вместо да върти напразно, `trim_spare` може да върне резервния блок. Производителите записват чрез `MpscPush<'_, T>`, самата входяща кутия остава `!Sync`, ограничението за един потребител се спазва.
- Събуждане по ръба на съня: `CoreWakeGate<R>` координира двете страни с четири състояния: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; автоматът на състоянията повторно използва `hio_queue::SleepGate` и затваря същия ръб на Декер с изпълнителя и другите компоненти на hio. Производителят първо публикува съобщението, следва `light_barrier` и чете състоянието; само тесният ръб `CORE_SLEEPING -> CORE_PENDING` извиква `RemoteWake` за вход в ядрото; `CORE_NOTIFIED` се поставя едва след като backend-ът приеме. Производител, който се сблъска с `CORE_PENDING`, чака това признаване да се утвърди и не третира недоизпратеното признаване като нотифицирано; при неуспешно събуждане ръбът се връща в `CORE_SLEEPING`, следващият производител (или повторен опит на повикващия) инициира ново събуждане. Потребителят в `prepare_sleep` първо влиза в сън (операцията автоматично промива паметта за запис на целия процес), след това преизследва опашката и suspend се допуска само ако наистина няма работа; след завръщане от suspend се извиква `finish_sleep`. `WakeMatrix<R>` съхранява отделна поравняна по кешред врата за всяко ядро; може да се използва `new` за независимо състояние или `new_with_state` за споделяне на `CoreState` на изпълнителя.
- Далекъшно изпълнение на `!Send` future: ограниченията на `SpawnClient::spawn_on` са `F: AsyncFnOnce() -> T + Send + 'static` и `T: Send + 'static`; околната среда на затварянето и изходът трябва да пресичат потоци, но future-ът, конструиран в целевото ядро от затварянето, може да бъде `!Send` и да държи `Rc`, `Cell`, `RefCell`. Целевото ядро изпълнява затварянето след като потокът влезе в `CoreContext` и използва `try_spawn_local` за планиране на future-а; panic се улавя и се превръща в `MeshError::TaskPanicked`. Резултатът се връща чрез `RemoteJoinHandle<T>`, основан върху безключалков канал с една стойност `hio_queue::Oneshot`; целевото ядро публикува резултата без заключване, изчакването може да се извърши в първоначалното ядро, трето ядро или външен изпълнител; изхвърлянето на дръжката само преустановява изчакването, не отменя задачата.
- Симетричен фрагментиран контейнер: `Sharded<T>` конструира инстанция на `!Send` услуга в посветен поток за всяко ядро; `invoke_on` / `invoke_on_all` / `map_reduce` извършват междуядрени извиквания и агрегират резултати, `stop` първо изпразва задачите и после ги събира едно по едно. `invoke_on` изпраща само едно събуждане: след като задачата влезе в опашката, кореновият будилник на самия фрагмент едновременно маркира целевия Future и събужда цикъла; цикълът на фрагмента и сигнала за спиране споделят същия безключалков слот за събуждане; при подмяна на стария будилник старата кутия се окачва в списъка за пенсиониране и се освобождава едва при деструкция на слота. `start_with_arg` приема параметри на ядро, `start_with_enter` инсталира охрана на вход, която живее с работния поток до изхода след създаване на драйвъра, покривайки `init` и всички извиквания; `start_with_enter_tick` позволява на фрагментирания изпълнител да следва часовика на рантайма на повикващия.
- Разпределяне на сокове: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` фиксира броя ядра, капацитета на пръстена, матрицата за събуждане и стратегията за избор; `split` дава по един `SockCorePort` за всяко ядро, споделени `Arc<CoreLoadTable>` и `Arc<WakeMatrix<R>>`. `CoreLoadTable` е по една поравняна по кешред `AtomicU32` за ядро; `SelectPolicy::PowerOfTwo` извършва само две нестегнати четения и избира целта за констентно време, `RoundRobin` използва частен курсор на порта, `LeastLoaded` прави линейно сканиране; източникът на случайност е `fastrand::Rng`, семето се подава от повикващия. При всяко разпределяне `OwnedConnGuard::acquire` първо заема целевия слот за натоварване; при пълна пръстеница, отмяна или затваране автоматично се отменя при деструкция на плика. Целевото ядро получава `AdoptedSock<S>` чрез `try_recv_from` или `drain_inbox`; броят на натоварването се поддържа докато сокетът е жив, след освобождаване на пазача броят за това ядро се намалява с едно и стига до нула при липса на други връзки.

## Разположение на файловете

- `src/lib.rs`: декларации на модули, преизносване от корен на crate, документация на ниво crate и глобални lint ограничения.
- `src/error.rs`: клоновете на `MeshError` за всяка грешка и псевдонимът `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` и краят `CoreEndpoint` за всяко ядро.
- `src/mpsc.rs`: `MpscInbox` и дръжката на производителя `MpscPush`.
- `src/wake.rs`: четири състояния на ръба за `CoreWakeGate` и `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` и `RemoteJoinHandle` на базата на `hio_queue::Oneshot`.
- `src/sharded.rs`: симетричен фрагментиран контейнер `Sharded<T>`, двуетапно стартиране и жизнен цикъл на охраната на вход.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` и `SelectPolicy`.
- `examples/spawn_dispatch.rs`: пълна демонстрация на дално изпълнение на `!Send` future и разпределение на сокове по ядра.

## Използване и интерфейс

Следният пълнен изпълним пример отговаря на `examples/spawn_dispatch.rs`:

```rust
//! Поканя `!Send` future в работно ядро и разпределя сокове между ядра на mesh.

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

/// Приема далечнопородено работно ядро.
const SPAWN_CORE: usize = 0;

/// Брой на сокове, предадени на разпределителя.
const CONN_CNT: usize = 16;

/// Брой на ядра, покривани от разпределителя.
const CORE_CNT: usize = 3;

/// Капацитет на пръстена: всеки разпределен сокет се побира, няма отмяна поради пълна опашка.
const RING_CAP: usize = CONN_CNT;

/// Бюджет от операции и задачи, обработвани от работния поток за един кръг.
const BUDGET: usize = 32;

/// Симулиран линейен сокет: не е `Copy`, така че при разпределяне се премества като истински дескриптор.
struct MockUnboundSock {
  /// Уникален идентификатор, заменяващ файлов дескриптор.
  fd_id: usize,
}

/// Детерминиран адрес на контрапартни, изведен от идентификатора на сокета.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Дръжка за събуждане, подкрепена от неограничен канал.
///
/// Събуждане, изпратено между преизследване на съня и suspend, остава в опашката, поради което
/// работният поток не блокира по вече извършено известие.
#[derive(Clone)]
struct ParkWake {
  /// Събуждане на suspend работен поток.
  tx: Sender<()>,
}

impl ParkWake {
  /// Създаване на приемната страна, държана от работния поток, и съответната дръжка.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Създаване на дръжка за ядро, което никога не се suspendва.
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

/// Локален будилник за задачи, който освобождава suspend на чакащия поток.
struct ThreadWake {
  /// Поток, блокиран в `block_on`.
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

/// Поканяне на `fut` в повикащия поток до завършване.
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

/// Изпразване на породени операции и локални задачи за едно ядро, докато `stop` не е зададен.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` първо изпълнява опашкуваните операции, после преизследва входящата кутия и локалната опашка
    // под пълна бариера на вратата за сън, и едва тогава позволява suspend.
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

/// Поканяне на `!Send` future в `SPAWN_CORE` и изчакване на резултата.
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
    // Две локални `Rc<Cell>` правят future-а `!Send`; и двете се създават и използват
    // само в работното ядро, никога в повикащия поток.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Освобождаване на suspend работния поток, за да наблюдава цикълът му флаг за спиране.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Разпределяне на симулирани сокове чрез избор на квадратна случайност и проверка на освобождаване на натоварване.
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

  // Ядро 0 действа като приемник: всеки сокет се избира чрез квадратна случайна
  // стратегия и се премества през насочения пръстен на целевото ядро.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Всеки порт изпразнява соковете, предназначени за неговото ядро.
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

  // Изхвърляне на приетите сокове освобождава всички пазачи и нулира таблицата за натоварване.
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

## Контекст на дизайна

Междуядрената комуникация има два често срещани подхода: споделяне на глобална опашка или изграждане на независим канал за всяка двойка ядра. Глобалната опашка изисква глобална синхронизация и колкото повече ядра, толкова по-силно е състезанието; независимите канали ограничават състезанието между една двойка ядра, но паметта за слотовете на `core_cnt²` пръстена може да надвиши реалния обем на комуникацията. `hio_mesh` запазва безключалковия характер на независимите канали, едновременно отлага разпределянето на слотовете до първото записване: фиксираната цена е само `core_cnt²` пръстенови глави и `core_cnt` врати за събуждане, а реалната цена расте с броя на активните насочени двойки. Свободни двойки ядра нито разпределят слотове, нито предизвикват състезание по кешреди.

Дизайнът на ръба на съня целева асиметрията на цените между двете страни. Производителят на всяка съобщение извършва само веднъж `light_barrier` и едно четене на състоянието; целта `CORE_RUNNING` или `CORE_NOTIFIED` не извиква системно призив; потребителят на всеки suspend извършва само веднъж `heavy_barrier` и затваря прозореца за загубено събуждане чрез преизследване на опашката след влизане в сън. Само производител, преминал от `CORE_SLEEPING` към `CORE_PENDING`, извиква backend събуждането; `CORE_NOTIFIED` се публикува едва след приемане от backend; при неуспех се връща в `CORE_SLEEPING` и последващите известия на производителите отново инициират това събуждане. Производител, срещнал `CORE_PENDING` с в процес на признаване, чака решението и след това постъпва, така че няма ръб, при който „признато, но никога не изпратено" се третира като нотифицирано. Вратите се пълнят самостоятелно по кешреди на ядро, известие от един производител не невалидира съня на съседното ядро.

Разполагането на сокове използва случаен избор от две стъпки: всеки път се четат само два лабави броя от два ядра и се избира по-лекият; не се изисква глобален ключ, нито атомарен снимък на всички ядра. Броячите на `CoreLoadTable` са независими, резултатът от избора е само подсказка за разполагане, а не точка на синхронизация; истинската коректност е гарантирана от `OwnedConnGuard` — пълнене на пръстена, отмяна и затварне автоматично отменяят точно един заем при деструкция на конверта. Състоянието на селекцията остава на портата в същото ядро; `PowerOfTwo` и `RoundRobin` са за постоянно време, `LeastLoaded` е линейно сканиране.
