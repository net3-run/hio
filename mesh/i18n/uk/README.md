[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Шара між'ядерної комунікації рантайму hio, призначена для багатоядерних систем зі спільною пам'яттю та рантаймів із прив'язкою потоків. Для кожної пари ядер утримується направлений канал з одним виробником і одним споживачем (SPSC), для кожного ядра — вхідна черга, до якої зовнішні виробники можуть записувати паралельно, а між'ядрове будження координується за допомогою тристанового сна-краю.

Над каналами та вхідними чергами реалізовано дві підсистеми: `SockDispatcher` розподіляє отримані на слухальному боці неприв'язані сокети по ядрах відповідно до навантаження; `SpawnHub` створює вхідні черги по ядрах і розбиває їх на worker та client, `SpawnClient::spawn_on` відправляє `!Send` future на виконання на вказане ядро. Обидва шляхи передають лише власність, не поділяючи стан завдань.

## Основні особливості

- Ліниво розміщена направлена SPSC-матриця: `MeshSpscMatrix::new(core_cnt, ring_cap)` алокує лише `core_cnt²` заголовків `CachePad<LazySpscRing<T>>`, масиви слотів алокуються лише при першому записі. Направлені пари, які не спілкуються, та невикористані діагоналі не займають пам'ять слотів. `CachePad` вирівнюється по 128 байтів на x86_64 та aarch64, сусідні направлені пари не конкурують за кеш-рядки. Матриця є `!Sync`, `split` виділяє унікальний `CoreEndpoint` для кожного ядра; кінцеві точки `Send`, але `!Sync`, що гарантує: в кожному кільці є лише один потік-виробник і один потік-споживач.
- Втрутливий MPSC-вхідник: `MpscInbox<T>` для кожного значення алокує `#[repr(C)]` конверт, вузол зв'язку розташований у полі нуль, тому при кожному входженні до черги відбувається лише одна алікація упаковки та одна неблокуюча `swap`. При входженні до черги спочатку збільшується очікуваний рахунок, потім публікується зв'язок; повторна перевірка сна-краю не пропускає елемент, який ще лінкується; `try_pop` на боці споживання при зустрічі з `PopRes::Busy` використовує відступ, не крутиться порожньо. Виробник записує через `MpscPush<'_, T>`, сам вхідник залишається `!Sync`, обмеження одного споживача зберігається.
- Тристановий сна-край для будження: `CoreWakeGate<R>` координує обидва боки за допомогою трьох станів `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. Виробник спочатку публікує повідомлення, виконує `light_barrier` і читає стан; лише вузький край `CORE_SLEEPING -> CORE_NOTIFIED` викликає `RemoteWake` для переходу в ядро. Споживач у `prepare_sleep` спочатку входить у стан сну, виконує `heavy_barrier`, потім повторно перевіряє чергу; лише дійсно відсутність роботи дозволяє підвіситись. Після повернення з підвішування викликається `finish_sleep`. `WakeMatrix<R>` зберігає незалежні вирівняні за кеш-рядком ворота для кожного ядра; стан можна створити незалежно через `new`, або спільно через `new_with_state` зі станом виконавця `CoreState`.
- Віддалене виконання `!Send` future: обмеження `SpawnClient::spawn_on` — `F: AsyncFnOnce() -> T + Send + 'static` та `T: Send + 'static`; середовище замикальника та вихідні дані потребують переміщення між потоками, future, створений замикальником на цільовому ядрі, може бути `!Send` і містити `Rc`, `Cell`, `RefCell`. Цільове ядро виконує замикальник після того, як потік входить у `CoreContext`, і розподіляє future через `try_spawn_local`; panic перехоплюється і перетворюється на `MeshError::TaskPanicked`. Результат повертається через `RemoteJoinHandle<T>`, цей дескриптор заснований на однозначному атомарному слоті, його можна очікувати на початковому ядрі, на третьому ядрі або зовні у виконавці; знищення дескриптора лише скасовує очікування, не скасовує завдання.
- Розподіл сокетів: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` фіксує кількість ядер, місткість кілець, матрицю будження та стратегію вибору; `split` видає для кожного ядра `SockCorePort`, спільний `Arc<CoreLoadTable>` та `Arc<WakeMatrix<R>>`. `CoreLoadTable` містить для кожного ядра вирівняний за кеш-рядком `AtomicU32`; `SelectPolicy::PowerOfTwo` виконує лише два розслаблені читання і обирає ціль у сталому часі, `RoundRobin` використовує приватний курсор порту, `LeastLoaded` — лінійне сканування. При кожному розподілі спочатку `OwnedConnGuard::acquire` займає слот навантаження цілі; при переповненні кільця, скасуванні або закритті відкат відбувається автоматично при руйнуванні конверта. Цільове ядро отримує `AdoptedSock<S>` через `try_recv_from` або `drain_inbox`; під час існування сокета рахунок навантаження зберігається, після звільнення охоронця рахунок цього ядра зменшується на один, при відсутності інших з'єднань стає нуль.

## Структура модулів

- `src/lib.rs`: оголошення модулів, повторний експорт на рівні crate, документація на рівні crate та глобальні обмеження lint.
- `src/error.rs`: гілки помилок `MeshError` та псевдонім `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` та кінцева точка ядра `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` та дескриптор виробника `MpscPush`.
- `src/wake.rs`: тристановий сна-край `CoreWakeGate` та `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` та однозначний слот повернення.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` та `SelectPolicy`.
- `examples/spawn_dispatch.rs`: повна демонстрація віддаленого виконання `!Send` future та розподілу сокетів по ядрах.

## Приклад використання

Нижче наведено повний приклад, що виконується, який відповідає `examples/spawn_dispatch.rs`:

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

## Контекст проєктування

Існує два поширені підходи до між'ядерної комунікації: спільна глобальна черга або незалежний канал для кожної пари ядер. Глобальна черга вимагає глобальної синхронізації, чим більше ядер, тим сильніша конкуренція; незалежні канали обмежують конкуренцію межею однієї пари ядер, але пам'ять слотів `core_cnt²` кілець може значно перевищувати реальний обмін. `hio_mesh` зберігає безблокову природу незалежних каналів, водночас відкладає алікацію слотів до першого запису: фіксована вартість — лише `core_cnt²` заголовків кілець та `core_cnt` воріт будження, фактивна вартість зростає з активними направленими парами. Бездіяльні пари ядер ні не алокують слоти, ні не спричиняють конкуренцію кеш-рядків.

Проєкт сна-краю орієнтований на асиметрію вартостей з двох боків. Виробник на кожне повідомлення виконує лише один `light_barrier` та одне читання стану; цілі в стані роботи або вже повідомлені не викликають системного заклику; споживач під кожне підвішування виконує лише один `heavy_barrier` і закриває вікно втрати будження повторною перевіркою черги після входу в стан сну. Лише повідомлення, що дійсно перетинають `CORE_SLEEPING -> CORE_NOTIFIED`, викликають віддалене будження, тому високопродуктивний шлях залишається в просторі користувача, а бездіяльний шлях несе вартість ядра. Ворота незалежно заповнюють кеш-рядки для кожного ядра, повідомлення одного виробника не інвалідує стан сну сусідніх ядер.

Розміщення сокетів використовує дворазовий випадковий вибір: при кожному розподілі читаються лише розслаблені лічильники двох ядер і обирається легший, не потрібен глобальний лок, не потрібен атомарний знімок стану всіх ядер. Лічильники `CoreLoadTable` незалежні, результат вибору є лише підказкою для розміщення, а не точкою синхронізації; справжня коректність гарантується `OwnedConnGuard` — переповнення кільця, скасування та закриття точно відкотять одне заняття при руйнуванні конверта. Стан обірання залишається на ятрі порту, `PowerOfTwo` та `RoundRobin` працюють у сталому часі, `LeastLoaded` — лінійне сканування.
