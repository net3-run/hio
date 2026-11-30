[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Мрежов слой за меядроова комуникация в hio runtime, насочен към многоядрови runtime-и със споделена памет и runtime-и с привързани нишки. Той поддържа насочен канал с един производител и един потребител за всяка двойка ядра, за всяко ядро поддържа входяща кутия, в която външни производители могат да записват паралелно, и използва три-състоятелен ръб на съня за синхронизация на меядроовото пробуждане.

Над каналите и входящите кутии се осигуряват два подсистеми: `SockDispatcher` разпределя невързаните сокове, получени от страна на слушане, по ядра според натоварването; `SpawnHub` създава входяща кутия за всяко ядро и я разделя на worker и client, `SpawnClient::spawn_on` изпраща `!Send` future за изпълнение в посоченото ядро. И двата пътя предават само собственост, без да споделят състояние на задачи.

## Основни характеристики

- Лазива насочена SPSC матрица: `MeshSpscMatrix::new(core_cnt, ring_cap)` разпределя само `core_cnt²` заглавия `CachePad<LazySpscRing<T>>`; масивът от слотове се разпределя едва при първо записване. Насочените двойки без комуникация и неизползваните диагонали не заемат памет за слотове. `CachePad` е подравнен по 128 байта на x86_64 и aarch64; съседните насочени двойки не се състезават за кеш редове. Матрицата е `!Sync`, `split` изрязва уникален `CoreEndpoint` за всяко ядро; краят е `Send`, но `!Sync`, което гарантира, че всеки пръстен има само нишка на един производител и нишка на един потребител.
- Инвазивна MPSC входяща кутия: `MpscInbox<T>` разпределя `#[repr(C)]` конверт за всяка стойност, възелът на връзката е в нулевото поле, следователно едно вкачане изисква само едно опаковане и едно безчакане `swap`. При вкачане първо се увеличава броят на очакващите, после се публикува връзката; повторната проверка на ръба на съня не пропуска елементи в процес на свързване. Потребителската `try_pop` при `PopRes::Busy` използва обратно изместване, без празно въртенe. Производителите записват през `MpscPush<'_, T>`, сама входящата кутия остава `!Sync` и ограничението за един потребител се спазва.
- Пробуждане чрез три-състоятелен ръб на съня: `CoreWakeGate<R>` координира двете страни чрез трите състояния `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. Производителят първо публикува съобщението, изпълнява `light_barrier` и след това чете състоянието; само тесният ръб `CORE_SLEEPING -> CORE_NOTIFIED` задейства `RemoteWake` за вход в ядрото. При `prepare_sleep` потребителят първо преминава в състояне на сън, изпълнява `heavy_barrier`, после повторно проверява опашката — едва при наистина липса на работа се допуска паузиране; след връщане от паузата се извиква `finish_sleep`. `WakeMatrix<R>` пази по едно независимо, по кеш ред подравнено врата за всяко ядро; може да се създаде независимо чрез `new` или да сподели `CoreState` на изпълнителя чрез `new_with_state`.
- Дално изпълнение на `!Send` future: ограничението на `SpawnClient::spawn_on` е `F: AsyncFnOnce() -> T + Send + 'static` и `T: Send + 'static`; контекстът на затварянето и изходът трябва да преминават през нишки, но future-ът, конструиран вътре в целевото ядро, може да е `!Send` и да държи `Rc`, `Cell`, `RefCell`. Целевото ядро изпълнява затварянето след като нишката влезе в `CoreContext` и го разпределя чрез `try_spawn_local`; panic-ът се улавя и се превръща в `MeshError::TaskPanicked`. Резултатът се връща чрез `RemoteJoinHandle<T>`, базиран на атомарен слот за една стойност; може да се очаква в оригиналното ядро, трето ядро или външен изпълнител. Изхвърлянето на дръжката само прекратява чакането, без да отменя задачата.
- Разпределение на сокове: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` фиксира броя ядра, капацитета на пръстена, матрицата на пробуждане и стратегията за избор; `split` дава по един `SockCorePort` за ядро, споделен `Arc<CoreLoadTable>` и `Arc<WakeMatrix<R>>`. `CoreLoadTable` пази по един подравнен по кеш ред `AtomicU32` за ядро; `SelectPolicy::PowerOfTwo` извършва само две лабави четения и избира целта за постоянно време, `RoundRobin` използва частен указател на порта, `LeastLoaded` прави линейно сканиране. При всяко разпределение `OwnedConnGuard::acquire` първо заема целевия слот на натоварването; при пълен пръстен, отмяна или затварне заемът се автоматично отменя при деструкция на конверта. Целевото ядро получава `AdoptedSock<S>` чрез `try_recv_from` или `drain_inbox`; броят на натоварването остава по време на живота на сока, освобождаването на паза намалява броя за ядрото с едно и нулира при липса на други връзки.

## Структура на модулите

- `src/lib.rs`: декларации на модули, преизносване от корен на crate, документация на ниво crate и глобални lint ограничения.
- `src/error.rs`: клоновете на `MeshError` за всяка грешка и псевдонимът `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` и краят `CoreEndpoint` за всяко ядро.
- `src/mpsc.rs`: `MpscInbox` и дръжката на производителя `MpscPush`.
- `src/wake.rs`: три-състоятелният ръб на `CoreWakeGate` и `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` и слот за връщане на една стойност.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` и `SelectPolicy`.
- `examples/spawn_dispatch.rs`: пълна демонстрация на дално изпълнение на `!Send` future и разпределение на сокове по ядра.

## Пример за използване

Следният пълнен изпълним пример отговаря на `examples/spawn_dispatch.rs`:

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

## Контекст на дизайна

За меядроовата комуникация съществуват два чести подхода: споделена глобална опашка или независим канал за всяка двойка ядра. Глобалната опашка изисква глобална синхронизация и колкото повече ядра, толкова по-силно състезание; независимите канали ограничават състезанието между една двойка ядра, но паметта за слотове на `core_cnt²` пръстена може да надвишава значително реалния обем на комуникацията. `hio_mesh` запазва безключовата природа на независимите канали, но отлага разпределянето на слотове до първото записване: фиксираните разходи са само `core_cnt²` заглавия на пръстени и `core_cnt` врата за пробуждане, а реалните разходи растат със активните насочени двойки. Неактивни двойки ядра нито разпределят слотове, нито генерират състезание за кеш редове.

Дизайнът на ръба на съня отчита асиметрията на разходите и от двете страни. Производителят за всяко съобщение изпълнява само един `light_barrier` и едно четене на състоянието; целеви ядра в режим на работа или вече уведомени не задействат системно обаждане. Потребителят при всяко паузиране изпълнява само един `heavy_barrier` и използва повторната проверка на опашката след влизане в състоянието на сън за затваряне на прозореца за загубено пробуждане. Само съобщенията, които наистина преминават `CORE_SLEEPING -> CORE_NOTIFIED`, задействат задното пробуждане, следователно високопродуктивният път остава в потребителски режим, а бездейният път поема цената на системното обаждане. Вратата се попълва по кеш ред независимо за ядро; уведомление от един производител не невалидира състоянието на сън на съседно ядро.

Разполагането на сокове използва случаен избор от две стъпки: всеки път се четат само два лабави броя от два ядра и се избира по-лекият; не се изисква глобален ключ, нито атомарен снимък на всички ядра. Броячите на `CoreLoadTable` са независими, резултатът от избора е само подсказка за разполагане, а не точка на синхронизация; истинската коректност е гарантирана от `OwnedConnGuard` — пълнене на пръстена, отмяна и затварне автоматично отменяят точно един заем при деструкция на конверта. Състоянието на селекцията остава на портата в същото ядро; `PowerOfTwo` и `RoundRobin` са за постоянно време, `LeastLoaded` е линейно сканиране.
