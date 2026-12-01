# hio_mesh

Шар міжкурового зв'язку рантайму hio, орієнтований на багатоядерні системи зі спільною пам'яттю та рантайми з прив'язкою потоків до ядер. Для кожної пари ядер підтримується один напрямлений канал одного продуцента та одного споживача, для кожного ядра — вхідна скриня, до якої зовнішні продуценти можуть записувати одночасно, а міжкурове пробудження координується за допомогою краю сну.

Над каналами та вхідними скринями надаються три підсистеми: `SockDispatcher` розподіляє незв'язані сокети, отримані на стороні слухання, по ядрах за навантаженням; `SpawnHub` утворює вхідні скрині для кожного ядра та розбиває їх на worker і client, `SpawnClient::spawn_on` передає `!Send` future на виконання у вказане ядро; `Sharded<T>` утримує екземпляр `!Send` сервісу на виділеному потоці для кожного ядра та надає міжкуровий вхідний портал для виклику. Усі ці шляхи передають лише власність, стан завдань не поділяється.

## Основні особливості

- Ліниво розміщена направлена SPSC-матриця: `MeshSpscMatrix::new(core_cnt, ring_cap)` алокує лише `core_cnt²` заголовків `CachePad<LazySpscRing<T>>`, масиви слотів алокуються лише при першому записі. Направлені пари, які не спілкуються, та невикористані діагоналі не займають пам'ять слотів. `CachePad` вирівнюється по 128 байтів на x86_64 та aarch64, сусідні направлені пари не конкурують за кеш-рядки. Матриця є `!Sync`, `split` виділяє унікальний `CoreEndpoint` для кожного ядра; кінцеві точки `Send`, але `!Sync`, що гарантує: в кожному кільці є лише один потік-виробник і один потік-споживач.
- Шматкована безкоробкова MPSC-скриня: `MpscInbox<T>` зберігає значення безпосередньо через `hio_queue::MpscSeg<T>`, без алерації до першого запису в чергу; стабільний потік повторно використовує блоки по 64 комірки та зберігає два запасні блоки, більше не пакує кожне повідомлення в коробку. Запис у чергу спочатку виконує `pending_cnt.fetch_add(1, Release)`, потім вписує значення; повторна перевірка на краї сну не впускає елемент, що публікується. `try_pop` після вилучення виконує `fetch_sub(1, AcqRel)`; при зустрічі із зарезервованим, але ще не опублікованим елементом — відступає замість спінового очікування, `trim_spare` повертає запасні блоки. Продуценти пишуть через `MpscPush<'_, T>`, сама скриня лишається `!Sync`, обмеження одного споживача виконується.
- Пробудження на краї сну: `CoreWakeGate<R>` координує обидва боки чотирма станами — `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; машина станів використовує `hio_queue::SleepGate`, закриваючи той самий край Деккера, що й виконавець та інші компоненти hio. Продуцент спочатку публікує повідомлення, виконує `light_barrier`, потім читає стан; лише вузький край `CORE_SLEEPING -> CORE_PENDING` викликає `RemoteWake` у ядро ОС, бекенд встановлює `CORE_NOTIFIED` лише після прийняття. Продуцент, що натрапив на `CORE_PENDING`, чекає, поки це прийняття закріпиться, не вважаючи непередане прийняття сповіщенням; якщо пробудження не вдалося, край повертається до `CORE_SLEEPING`, наступний продуцент (або повторний виклик) ініціює пробудження знову. Споживач `prepare_sleep` спочатку переходить у стан сну (ця дія містить повнопроцесове скидання буфера запису), потім повторно перевіряє чергу, дозволяючи підвішення лише якщо справді немає роботи; після повернення з підвішення викликає `finish_sleep`. `WakeMatrix<R>` зберігає незалежний вирівняний за рядком кешу край для кожного ядра; можна створити незалежно через `new`, або поділитися `CoreState` виконавця через `new_with_state`.
- Віддалене виконання `!Send` future: обмеження `SpawnClient::spawn_on` — `F: AsyncFnOnce() -> T + Send + 'static` та `T: Send + 'static`; середовище замикання та вивід мають перейти між потоками, замикання, сконструйоване у цільовому ядрі, може бути `!Send` та утримувати `Rc`, `Cell`, `RefCell`. Цільове ядро виконує замикання після того, як потік увійде у `CoreContext`, та планує future через `try_spawn_local`; panic перехоплюється та перетворюється в `MeshError::TaskPanicked`. Результат повертається через `RemoteJoinHandle<T>`; цей дескриптор базується на `hio_queue::Oneshot` — беззамковий однозначний канал, цільове ядро публікує результат без блокування, очікування можливе в початковому ядрі, у третьому ядрі або у зовнішньому виконавці; викидання дескриптора лише розриває очікування, не скасовує завдання.
- Симетричний шардований контейнер: `Sharded<T>` конструює екземпляр `!Send` сервісу на виділеному потоці для кожного ядра; `invoke_on` / `invoke_on_all` / `map_reduce` виконують міжкурові виклики та збирають результати; `stop` спочатку вичіщує завдання, потім по одному повертає. `invoke_on` надсилає лише одне пробудження: після запису завдання в чергу кореневий пробуджувач власного шарду одночасно позначає цільовий Future і пробуджує цикл; цикл шарду та сигнал зупинки ділять один і той самий беззамковий слот пробудження, при заміні старого пробуджувача стара коробка лише підвішується на ланцюг виведення, вивільнення відбувається при розриванні слота. `start_with_arg` приймає параметри для кожного ядра; `start_with_enter` після встановлення драйвера встановлює охоронця входу, що живе з робочим потоком до його виходу, покриваючи `init` та всі виклики; `start_with_enter_tick` дозволяє шардованому виконавцю використовувати таймерні тики рантайму викликача.
- Диспетизація сокетів: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` фіксує кількість ядер, місткість кільця, матрицю пробудження та стратегію вибору; `split` надає кожному ядру `SockCorePort`, спільний `Arc<CoreLoadTable>` та `Arc<WakeMatrix<R>>`. `CoreLoadTable` містить по одному вирівняному за рядком кешу `AtomicU32` на ядро; `SelectPolicy::PowerOfTwo` виконує лише два ослаблені читання та обирає ціль за постійний час, `RoundRobin` використовує приватний для порту курсор, `LeastLoaded` — лінійний огляд; джерело випадковості — `fastrand::Rng`, посів надає викликач. Кожен розподіл спочатку `OwnedConnGuard::acquire` займає слот навантаження цілі; при заповненні кільця, скасуванні або закритті автоматично відкочується при розриванні конверта. Цільове ядро отримує `AdoptedSock<S>` через `try_recv_from` або `drain_inbox`; під час життя сокета лічильник навантаження утримується, при вивільненні охоронця лічильник цього ядра зменшується на один, при відсутності інших з'єднань обнулюється.

## Розташування файлів

- `src/lib.rs`: оголошення модулів, повторний експорт на рівні crate, документація на рівні crate та глобальні обмеження lint.
- `src/error.rs`: гілки помилок `MeshError` та псевдонім `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` та кінцева точка ядра `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` та дескриптор виробника `MpscPush`.
- `src/wake.rs`: чотиристанний край сну `CoreWakeGate` та `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` та `RemoteJoinHandle` на базі `hio_queue::Oneshot`.
- `src/sharded.rs`: симетричний шардований контейнер `Sharded<T>`, двостановий запуск та життєвий цикл охоронця входу.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` та `SelectPolicy`.
- `examples/spawn_dispatch.rs`: повна демонстрація віддаленого виконання `!Send` future та розподілу сокетів по ядрах.

## Використання та інтерфейс

Нижче наведено повний приклад, що виконується, який відповідає `examples/spawn_dispatch.rs`:

```rust
//! Виконати `!Send` future на робочому ядрі та розподілити сокети по ядрах mesh.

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

/// Прийняти віддалено породжене робоче ядро.
const SPAWN_CORE: usize = 0;

/// Кількість сокетів, переданих диспетчеру.
const CONN_CNT: usize = 16;

/// Кількість ядер, що покриває диспетчер.
const CORE_CNT: usize = 3;

/// Місткість кільця: кожний розподілений сокет вміщується, без відкатування через переповнення черги.
const RING_CAP: usize = CONN_CNT;

/// Бюджет завдань і задач, що обробляє робочий потік на кожну ітерацію.
const BUDGET: usize = 32;

/// Імітація лінійного сокета: не `Copy`, тому при розподілі переміщується як справжній дескриптор.
struct MockUnboundSock {
  /// Унікальний ідентифікатор замість дескриптора файлу.
  fd_id: usize,
}

/// Детермінована адреса противника, поведена від ідентифікатора сокета.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Дескриптор пробудження, підтримуваний безмежним каналом.
///
/// Пробудження, надіслане між повторною перевіркою сну та підвішенням, лишається в черзі, тому
/// робочий потік не блокується на вже виниклому сповіщенні.
#[derive(Clone)]
struct ParkWake {
  /// Пробудити підвішений робочий потік.
  tx: Sender<()>,
}

impl ParkWake {
  /// Створити приймальний кінець, утримуваний робочим потоком, та відповідний дескриптор.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Створити дескриптор для ядра, що ніколи не підвішується.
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

/// Пробуджувач локального завдання, що звільняє підвішений очікувальний потік.
struct ThreadWake {
  /// Потік, що блокується в `block_on`.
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

/// Керувати `fut` у потоці викликача до завершення.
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

/// Вичистити породжені завдання та локальні задачі для одного ядра, доки не буде встановлено `stop`.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` спочатку виконує чергові завдання, потім під повним бар'єром брами сну
    // повторно перевіряє вхідну скриню та локальну чергу, і лише тоді дозволяє підвішення.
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

/// Виконати `!Send` future на `SPAWN_CORE` та очікати результат.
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
    // Два локальні змінні `Rc<Cell>` роблять цей future `!Send`; обидві існують лише
    // у робочому ядрі, створюються та використовуються там, а ніколи не у потоці викликача.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Вивільнити підвішений робочий потік, щоб його цикл побачив прапорець зупинки.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Розподілити імітаційні сокети квадратичним випадковим вибором і перевірити звільнення навантаження.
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

  // Ядро 0 виступає приймачем: кожний сокет обирається квадратичним
  // випадковою стратегією та переміщується через направлений кільцевий канал цільового ядра.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Кожен порт вичищує сокети, призначені для його ядра.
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

  // Викидання прийнятих сокетів вивільняє всі охоронці та обнуляє таблицю навантаження.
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

Міжкуровий зв'язок має два поширені підходи: спільна глобальна черга або незалежні канали для кожної пари ядер. Спільна черга вимагає глобальної синхронізації, чим більше ядер — тим сильніша конкуренція; незалежні канали обмежують конкуренцію між парою ядер, але пам'ять комірок `core_cnt²` кілець може значно перевищувати фактичний обмін. `hio_mesh` зберігає беззамкову природу незалежних каналів, водночас відкладаючи алерацію комірок до першого запису: фіксована вартість — лише `core_cnt²` голів кілець та `core_cnt` брам пробудження, фактична вартість росте з активними напрямленими парами. Бездіяльні пари ядер ні не алерують комірок, ні не генерують конкуренцію за рядки кешу.

Проєкт краю сну враховує асиметрію вартостей на обох боках. Продуцент на кожне повідомлення виконує лише один `light_barrier` та одне читання стану; ціль `CORE_RUNNING` або `CORE_NOTIFIED` не ініціює системний виклик; споживач на кожне підвішення виконує лише один `heavy_barrier`, а повторна перевірка черги після переходу в стан сну закриває вікно втраченого пробудження. Лише продуцент, що приймає від `CORE_SLEEPING` до `CORE_PENDING`, викликає бекендове пробудження, бекенд публікує `CORE_NOTIFIED` лише після прийняття; при невдачі край повертається до `CORE_SLEEPING`, наступні сповіщення продуцентів повторно ініціюють це пробудження. Продуцент, що натрапив на в дорозі `CORE_PENDING`-приймання, чекає на його завершення, перш ніж ухвалити рішення, тому край, де «прийнято, але ніколи не передано», не вважається сповіщеним. Брами незалежно вирівнюються за рядками кешу на ядро, сповіщення одного продуцента не інвалідує стан сну сусідніх ядер.

Розміщення сокетів використовує дворазовий випадковий вибір: при кожному розподілі читаються лише розслаблені лічильники двох ядер і обирається легший, не потрібен глобальний лок, не потрібен атомарний знімок стану всіх ядер. Лічильники `CoreLoadTable` незалежні, результат вибору є лише підказкою для розміщення, а не точкою синхронізації; справжня коректність гарантується `OwnedConnGuard` — переповнення кільця, скасування та закриття точно відкотять одне заняття при руйнуванні конверта. Стан обірання залишається на ятрі порту, `PowerOfTwo` та `RoundRobin` працюють у сталому часі, `LeastLoaded` — лінійне сканування.
