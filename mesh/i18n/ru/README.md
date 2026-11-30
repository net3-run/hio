[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Слой межъядерного взаимодействия среды выполнения hio, предназначенный для многоядерных систем с общей памятью и сред выполнения с привязкой потоков. Для каждой пары ядер он поддерживает направленный канал с одним производителем и одним потребителем, для каждого ядра — входящую очередь, доступную для конкурентной записи внешним производителям, а межъядерные пробуждения координирует с помощью механизма перехода в спящий режим с тремя состояниями.

Поверх каналов и входящих очередей предоставляются две подсистемы: `SockDispatcher` распределяет непривязанные сокеты, полученные на прослушивающей стороне, между ядрами с учётом нагрузки; `SpawnHub` создаёт входящие очереди по ядрам и разделяет их на worker и client, а `SpawnClient::spawn_on` передаёт `!Send` future на выполнение указанному ядру. В обоих случаях передаётся только владение, состояние задач не разделяется.

## Основные особенности

- Направленная SPSC-матрица с отложенным выделением памяти: `MeshSpscMatrix::new(core_cnt, ring_cap)` выделяет память только для `core_cnt²` заголовков `CachePad<LazySpscRing<T>>`, а массивы слотов выделяются при первой записи. Направленные пары без обмена данными и неиспользуемая диагональ не занимают память под слоты. `CachePad` выравнивается по 128 байтам на x86_64 и aarch64, поэтому соседние направленные пары не конкурируют за строки кэша. Матрица помечена как `!Sync`; `split` выделяет для каждого ядра уникальный `CoreEndpoint`. Конечные точки — `Send`, но `!Sync`, что гарантирует наличие только одного потока-производителя и одного потока-потребителя для каждого кольца.
- Интрузивная MPSC-входящая очередь: `MpscInbox<T>` выделяет для каждого значения память под конверт `#[repr(C)]`, а узел связи расположен в поле с индексом 0, поэтому постановка в очередь требует всего одной аллокации для упаковки значения и одной wait-free-операции `swap`. При постановке в очередь сначала увеличивается счётчик ожидающих элементов, затем публикуется связь, поэтому повторная проверка на фронте перехода в спящий режим не пропустит элементы, которые ещё связываются. На стороне потребителя `try_pop` при получении `PopRes::Busy` применяет backoff, а не активное ожидание. Производители записывают через `MpscPush<'_, T>`, сама входящая очередь остаётся `!Sync`, что обеспечивает соблюдение ограничения одного потребителя.
- Пробуждение на фронте перехода в спящий режим с тремя состояниями: `CoreWakeGate<R>` координирует обе стороны с помощью состояний `CORE_RUNNING`, `CORE_SLEEPING` и `CORE_NOTIFIED`. Производитель сначала публикует сообщение, выполняет `light_barrier`, затем считывает состояние; только на узком фронте `CORE_SLEEPING -> CORE_NOTIFIED` вызывается `RemoteWake`, что приводит к входу в ядро. Потребитель в `prepare_sleep` сначала переходит в спящее состояние, выполняет `heavy_barrier`, затем повторно проверяет очередь; приостановка разрешается только при действительном отсутствии работы, а после возврата из неё вызывается `finish_sleep`. `WakeMatrix<R>` хранит для каждого ядра отдельный шлюз, выровненный по границе строки кэша; состояния можно создавать независимо с помощью `new` или разделять `CoreState` исполнителя с помощью `new_with_state`.
- Удалённое выполнение `!Send` future: ограничения `SpawnClient::spawn_on` — `F: AsyncFnOnce() -> T + Send + 'static` и `T: Send + 'static`; окружение замыкания и результат должны передаваться между потоками, тогда как future, созданное замыканием внутри целевого ядра, может быть `!Send` и владеть `Rc`, `Cell`, `RefCell`. Целевое ядро выполняет замыкание после входа потока в `CoreContext` и планирует future с помощью `try_spawn_local`; паника перехватывается и преобразуется в `MeshError::TaskPanicked`. Результат возвращается через `RemoteJoinHandle<T>`; этот дескриптор основан на атомарном слоте для одного значения и позволяет ожидать завершения на исходном ядре, на любом третьем ядре или во внешнем исполнителе. Уничтожение дескриптора лишь прекращает ожидание, но не отменяет задачу.
- Распределение сокетов: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` фиксирует число ядер, ёмкость кольца, матрицу пробуждений и политику выбора; `split` возвращает по одному `SockCorePort` на ядро, а также общие `Arc<CoreLoadTable>` и `Arc<WakeMatrix<R>>`. В `CoreLoadTable` для каждого ядра предусмотрен отдельный `AtomicU32`, выровненный по границе строки кэша; `SelectPolicy::PowerOfTwo` выполняет только два чтения с ослабленным упорядочиванием и выбирает целевое ядро за константное время, `RoundRobin` использует закрытый для порта курсор, `LeastLoaded` выполняет линейный просмотр. При каждом распределении сначала `OwnedConnGuard::acquire` резервирует слот нагрузки целевого ядра; при переполнении кольца, отмене или закрытии резервирование автоматически откатывается при разрушении конверта. Целевое ядро получает `AdoptedSock<S>` через `try_recv_from` или `drain_inbox`; пока сокет существует, нагрузка остаётся учтённой, а после освобождения стража счётчик этого ядра уменьшается на единицу и обнуляется при отсутствии других соединений.

## Структура модулей

- `src/lib.rs`: объявления модулей, реэкспорт из корня crate, документация уровня crate и глобальные ограничения lint.
- `src/error.rs`: варианты сбоев `MeshError` и псевдоним `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` и конечные точки `CoreEndpoint` для каждого ядра.
- `src/mpsc.rs`: `MpscInbox` и дескриптор производителя `MpscPush`.
- `src/wake.rs`: фронт с тремя состояниями в `CoreWakeGate` и `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` и слот для возврата одного значения.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` и `SelectPolicy`.
- `examples/spawn_dispatch.rs`: полная демонстрация удалённого выполнения `!Send` future и распределения сокетов по ядрам.

## Пример использования

Ниже приведён полный готовый к запуску пример, соответствующий `examples/spawn_dispatch.rs`:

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

## Обоснование проектных решений

Существует два распространённых подхода к межъядерному взаимодействию: совместное использование одной глобальной очереди или создание отдельного канала для каждой пары ядер. Общая очередь требует глобальной синхронизации, и конкуренция усиливается с ростом числа ядер; отдельные каналы ограничивают конкуренцию одной парой ядер, однако память под слоты `core_cnt²` колец может значительно превышать фактический объём обмена. `hio_mesh` сохраняет работу отдельных каналов без блокировок и при этом откладывает выделение слотов до первой записи: постоянные затраты ограничены `core_cnt²` заголовками колец и `core_cnt` шлюзами пробуждения, а фактические затраты растут с числом активных направленных пар. Для простаивающих пар ядер память под слоты не выделяется и конкуренции за строки кэша не возникает.

Механизм перехода в спящий режим спроектирован с учётом асимметрии затрат двух сторон. Производитель для каждого сообщения выполняет только один `light_barrier` и одно чтение состояния; если целевое ядро работает или уже уведомлено, системный вызов не выполняется. Потребитель при каждой приостановке выполняет только один `heavy_barrier`, а повторная проверка очереди после перехода в спящее состояние устраняет окно потери пробуждения. Обращение к низкоуровневому механизму пробуждения происходит только для сообщений, действительно вызывающих переход `CORE_SLEEPING -> CORE_NOTIFIED`, поэтому путь высокой пропускной способности остаётся в пространстве пользователя, а обращение к ядру требуется только на пути простоя. Шлюз каждого ядра размещается в отдельной строке кэша с помощью заполнения, поэтому уведомление от одного производителя не инвалидирует состояние сна соседних ядер.

При размещении сокетов используется стратегия двух случайных выборов: каждый раз выполняется лишь ослабленное чтение счётчиков двух ядер, после чего выбирается менее загруженное; глобальная блокировка и атомарный снимок состояния всех ядер не требуются. Счётчики `CoreLoadTable` независимы, результат выбора служит лишь подсказкой для размещения, а не точкой синхронизации; корректность в конечном счёте обеспечивает `OwnedConnGuard`, который при переполнении кольца, отмене и закрытии ровно один раз откатывает резервирование при разрушении конверта. Состояние селектора остаётся вместе с портом на локальном ядре; `PowerOfTwo` и `RoundRobin` работают за константное время, `LeastLoaded` выполняет линейный просмотр.
