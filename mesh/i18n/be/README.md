# hio_mesh

Паміж'язёрны камунікацыйны слой runtime hio, разлічаны на мультаядравую сістэму з агульнай памяцьцю і runtime са звязанымі з ядрамі пацэсамі. Ён падтрымлівае накіраваны канал з адным прадзельнікам і адным спажыўцом для кожнай пары ядраў, шухляду для кожнага ядра, у якую знешнія прадзельнікі могуць пісаць адначасова, і скаардыноўвае прабуджэнне паміж ядрамі праз сонныя крокі.

Над каналамі і шухлядамі прадстаўлены тры падсістэмы: `SockDispatcher` раскідвае непрывязаныя сакеты, атрыманыя на баку слухання, па ядрах з улікам нагрузкі; `SpawnHub` стварае шухляды па ядрах і падзяляе іх на worker і client, `SpawnClient::spawn_on` адпраўляе future `!Send` на выкананне ў зададзеное ядро; `Sharded<T>` трымае па адным выпадку службы `!Send` на выключным пацэсе для кожнага ядра і дае кропку ўваходу для паміж'язёрных выклікаў. Усе гэтыя шляхі толькі перадаюць уласнасць, не дзеліць агульны стан задач.

## Асноўныя асаблівасці

- Ленівае размяшчэнне накіроўнай матрыцы SPSC: `MeshSpscMatrix::new(core_cnt, ring_cap)` размяшчае толькі `core_cnt²` загалоўкаў `CachePad<LazySpscRing<T>>`, масіў слотаў размяшчаецца толькі пры першым запісе. Некамуніруючыя накіроўныя пары і н выкарыстоўваныя дыяганалі не займаюць памяць слотаў. `CachePad` выровнены па 128 байтаў на x86_64 і aarch64, таму суседнія накіроўныя пары не канкуруюць за радкі кэшу. Матрыца з'яўляецца `!Sync`, `split` выдзяляе ўнікальны `CoreEndpoint` для кожнага ядра; канцоўка з'яўляецца `Send`, але `!Sync`, што гарантуе адзін трэд-вытворца і адзін трэд-спажыўца на кожнае кольца.
- Секцыянаваны безкаробкавы MPSC-шухляда: `MpscInbox<T>` захоўвае значэнні непасрэдна праз `hio_queue::MpscSeg<T>`, да першага ўстаўлення ў чаргу памяць не адысляўляецца, стабільны паток перавыкарыстоўваецца па блаках з 64 слотаў і захоўвае два рэзервоўныя блікі, кожнае паведамленне больш не ўпакоўваецца ў каробку. Устаўленне спачатку `pending_cnt.fetch_add(1, Release)`, потым запіс значэння, пераправерка соннага кроку не прапушчае элементы, якія публікуюцца; `try_pop` пасля вымання выконвае `fetch_sub(1, AcqRel)`, сустрэўшы занятае але неапублікаванае месца, адступае замест кружэння на пацы, `trim_spare` можа вярнуць рэзервоўныя блікі. Прадзельнік піша праз `MpscPush<'_, T>`, сама шухляда застаецца `!Sync`, абмежаванне аднаго спажыўцоў захоўваецца.
- Прабужэнне сонным крокам: `CoreWakeGate<R>` скаардыноўвае абедзвю бакі праз чатыры станы `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`, аўтамат станаў паўторвае `hio_queue::SleepGate` і замыкае той жа крок Деккера разам з выканаўцам і іншымі кампанентамі hio. Прадзельнік спачатку публікуе паведамленне, выконвае `light_barrier` і чытае стан; толькі вузкі крок `CORE_SLEEPING -> CORE_PENDING` выклікае `RemoteWake` для ўваходу ў ядро сістэмы, а `CORE_NOTIFIED` ставіцца толькі пасля прыняцця бэкэндам. Прадзельнік, які сустрэў `CORE_PENDING`, чакае пацверджання гэтага прызначэння і не лічыць недастаўленае прызначэнне паведамленным; пры няўдачы прабуджэння крок вяртаецца ў `CORE_SLEEPING`, наступны прадзельнік (або паўторны выклік) зноў запусціць прабуджэнне. Спажыўцоў `prepare_sleep` спачатку пераходзіць у сонны стан (гэта дзеянне ўключае абнаўленне буфера запісу ўсяго працэсу), потым перапраглядае чаргу і дазваляе завесіць толькі калі сапраўды няма работы; пасля вяртання з завесы выклікаецца `finish_sleep`. `WakeMatrix<R>` трымае для кожнага ядра адзін асобны выраўнаваны па радку кэшу варот, можа быць створаны незалежна праз `new`, або спалучае `CoreState` выканаўца праз `new_with_state`.
- Далёкае выкананне future `!Send`: абмежаванні `SpawnClient::spawn_on` гэта `F: AsyncFnOnce() -> T + Send + 'static` і `T: Send + 'static`, асяроддзе замыкання і выхад патрэбныя паміж пацэсамі, future, які замыканне стварае ў межах мэтовага ядра, можа быць `!Send` і трымаць `Rc`, `Cell`, `RefCell`. Мэтавае ядро выконвае замыканне пасля таго, як пацэс уваходзіць у `CoreContext`, і раскладвае future праз `try_spawn_local`; panic ловіцца і пераўтвараецца ў `MeshError::TaskPanicked`. Вынік вяртаецца праз `RemoteJoinHandle<T>`, гэты дзяржальнік заснаваны на безблакавым канале з адным значэннем `hio_queue::Oneshot`, мэтавае ядро публікуе вынік без блкавання, можна чакаць у зыходным ядры, трэцім ядры або знешнім выканаўцы; адкінуўшы дзяржальнік, звольняецца толькі чакаўніцтва, задача не анулюецца.
- Сімэтрычны шэд-кантэйнер: `Sharded<T>` стварае па адным выпадку службы `!Send` на выключным пацэсе для кожнага ядра, `invoke_on` / `invoke_on_all` / `map_reduce` робяць паміж'язёрныя выклікі і збіраюць вынікі, `stop` спачатку апразадкоўвае задачы, потым па чарзе вяртае. `invoke_on` адпраўляе толькі адно прабуджэнне: пасля таго, як задача трапіла ў чаргу, уласны коранёвы прабуджальнік шэда адначасова пастаўляе метку мэтавай Future і прабужае цыкл; цыкл шэда і сігнал спынення раздзяляюць адно безблакавае гняздо прабуджэння, пры замене старога прабуджальніка старыя каробкі дадаюцца толькі да спісу сыходных і вызваляюцца пры разбурэнні гнязда. `start_with_arg` прымае параметры па ядрах, `start_with_enter` пасля стварэння прываду усталяўвае варот уваходу, які жыве разам з працуючым пацэсам да яго выхаду і пакрыўшае `init` і ўсе выклікі; `start_with_enter_tick` дазваляе выканаўцу шэда карыстацца трыкамі таймера runtime выклікальніка.
- Раскідка сакеціў: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` фіксуе колькасць ядраў, ёмістасць кольца, матрыцу прабуджэння і палітыку выбару, `split` дае кожнаму ядру па адным `SockCorePort`, агульныя `Arc<CoreLoadTable>` і `Arc<WakeMatrix<R>>`. `CoreLoadTable` трымае для кожнага ядра адзін выраўнаны па радку кэшу `AtomicU32`; `SelectPolicy::PowerOfTwo` робіць толькі два слабыя чытанні і за канстантны час выбірае мэту, `RoundRobin` выкарыстоўвае прыватны курсор порта, `LeastLoaded` робіць лінейны прагляд; выпадковы крыніца — `fastrand::Rng`, сем'ю дае выклікальнік. Пры кожным разе раскідкі спачатку `OwnedConnGuard::acquire` займае слот нагрузкі мэтавага ядра, пры поўным кольцы, скасаванні або закрыцці аўтаматычна адыходзіць разам з разбурэннем канверта. Мэтавае ядро праз `try_recv_from` або `drain_inbox` атрымвае `AdoptedSock<S>`, пакуль сакет жыве, лічыльнік нагрузкі захоўваецца, пры вызваленні вароты лічыльнік гэтага ядра памяншаецца на адзінку і сыходзіць у нуль пры адсутнасці іншых злучэнняў.

## Размяшчэнне файлаў

- `src/lib.rs`: дэкларацыі мадуляў, перавыдатаванне на ўзроўне crate, дакументацыя ўзроўню crate і глабальныя абмежаванні lint.
- `src/error.rs`: галіны памылак `MeshError` і аліас `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` і канцоўка `CoreEndpoint` для кожнага ядра.
- `src/mpsc.rs`: `MpscInbox` і ручка вытворца `MpscPush`.
- `src/wake.rs`: чатырохстановыя сонныя крокі `CoreWakeGate` і `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` і `RemoteJoinHandle` на аснове `hio_queue::Oneshot`.
- `src/sharded.rs`: сіметрычны шэд-кантэйнер `Sharded<T>`, двухстадыйны запуск і жыццёвы цыкл варот уваходу.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` і `SelectPolicy`.
- `examples/spawn_dispatch.rs`: поўная дэманстрацыя аддаленага выканання `!Send` future і распсюджвання сокетаў па ядрах.

## Выкарыстанне і інтэрфейс

Наступны поўны працуемы прыклад адпавядае `examples/spawn_dispatch.rs`:

```rust
// ! Запуск future `!Send` на працоўным ядры і раскідка сакеціў па ядрах mesh.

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

/// Прыняццё працоўнага ядра, створанага далёка.
const SPAWN_CORE: usize = 0;

/// Колькасць сакеціў, перададзеных дыспэтчару.
const CONN_CNT: usize = 16;

/// Колькасць ядраў, якія пакрытыя дыспэтчарам.
const CORE_CNT: usize = 3;

/// Ўёмнасць кольца: кожны раскінuty сакет памясціцца, без адыходжвання пры поўнай чарзе.
const RING_CAP: usize = CONN_CNT;

/// Бюджэт работ і задач, апрацаваных за кожны круг працоўным пацэсам.
const BUDGET: usize = 32;

/// Імітацыя лінейнага сакета: не `Copy`, таму пры раскідцы перамяшчаецца як сапраўны дапіск.
struct MockUnboundSock {
  /// Унікальны ідэнтыфікатар замест файлавага дапіска.
  fd_id: usize,
}

/// Дэтэрмінаваны адрас сустрэчнага боку, які выводзіцца з ідэнтыфікатара сакета.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Дзяржальнік прабуджэння на аснове няабмежаванай чаргі.
///
/// Прабуджэнне, адпраўленае паміж пераправеркай сну і завесай, застаецца ў чарзе, таму
/// працуючы пацэс не блакуецца на ўжо адбытым паведамленні.
#[derive(Clone)]
struct ParkWake {
  /// Прабуджэнне завешанага працоўнага пацэсу.
  tx: Sender<()>,
}

impl ParkWake {
  /// Стварэнне атрымнага боку, які трымае працуючы пацэс, і адпаведнага дзяржальніка.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Стварэнне дзяржальніка для ядра, якое ніколі не завешваецца.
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

/// Мясцовы прабуджальнік задачы, які здымае завесу чакаючага пацэсу.
struct ThreadWake {
  /// Пацэс, які блакуецца ў `block_on`.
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

/// Раскручваць `fut` на выклікальным пацэсе да завяршэння.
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

/// Апразадкоўваць створаныя работы і месцовыя задачы для аднаго ядра, пакуль не ўсталёўваецца `stop`.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` спачатку выконвае работы ў чарзе, потым пад поўным бар'ерам вароту сну
    // перапраглядае шухляду і месцовую чаргу, і толькі потым дапускае завесу.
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

/// Запуск future `!Send` на `SPAWN_CORE` і чаканне выніку.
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
    // Дзве мясцовыя зменныя `Rc<Cell>` робяць гэты future `!Send`; абедзве
    // ствараюцца і выкарыстоўваюцца толькі на працоўным ядры, ніколі на выклікальным пацэсе.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Вызваліць завешанага працоўнага пацэсу, каб яго цыкл заўважыў сцвярджэнне спынення.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Раскідка імітаваных сакеціў праз выпадковы выбар у ступені двойкі і праверка вызвалення нагрузкі.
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

  // Ядро 0 выступае прыёмнікам: кожны сакет выбіраецца палітыкай
  // выпадковага выбару ў ступені двойкі і перамяшчаецца праз накіраванае кольца мэтавага ядра.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Кожны порт апразадкоўвае сакеты, накіраваныя на ягонае ядро.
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

  // Адкінуццё прынятых сакеціў вызваляе ўсе вароты і абнуляе табліцу нагрузкі.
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

## Архітэктурнае тла

Паміж'язёрная камунікацыя мае два распаўсюджаныя падыходы: агульная глабальная чарга або асобныя каналы для кожнай пары ядраў. Агульная чарга патрабуе глабальнай синхронізацыі, чым больш ядраў, тым мацнейшая канкурэнцыя; асобныя каналы абмяжоўваюць канкурэнцыю адной парай ядраў, але памяць слотаў `core_cnt²` кольцаў можа значна перавысаць рэальны аб'ём камунікацыі. `hio_mesh` захоўвае безблакавую прыроду асобных каналаў, адначасова пераносіць размяшчэнне слотаў да першага запісу: фіксаваны кошт — толькі `core_cnt²` галава кольцаў і `core_cnt` варот прабуджэння, рэальны кошт расце разам з актыўнымі накіраванымі парамі. Неактыўная пара ядраў не размяшчае слотаў і не стварае канкурэнцыі за радкі кэшу.

Дызайн соннага кроку арыентаваны на асіметрыю кошту паміж двума бакамі. Прадзельнік для кожнага паведамлення выконвае толькі адзін `light_barrier` і адно чытанне стану, мэты `CORE_RUNNING` або `CORE_NOTIFIED` не выклікаюць сістэмныя выклікі; спажыўцоў пры кожнай завесе выконвае толькі адзін `heavy_barrier` і закрывае акно страты прабуджэння пераправеркай чаргі пасля ўваходу ў сонны стан. Толькі прадзельнік, які перайшоў з `CORE_SLEEPING` у `CORE_PENDING`, выклікае прабуджэнне бэкэнду, а `CORE_NOTIFIED` публікуецца толькі пасля прыняцця бэкэндам; пры няўдачы крок вяртаецца ў `CORE_SLEEPING`, паведамленне наступнага прадзельніка зноў запусціць гэтае прабуджэнне. Прадзельнік, які сустрэў у цешце прызначэнне `CORE_PENDING`, чакае яго вырашэння, таму не ўзнікне сітуацыя, калі «прызначана, але ніколі не дастаўлена» лічыцца паведамленым крокам. Вароты незалежна па ядры запоўнены радкамі кэшу, паведамленне аднаго прадзельніка не інвалідуе сонны стан суседняга ядра.

Размяшчэнне сокетаў выкарыстоўвае ўторны выпадковы выбар: пры кожным разы чытаюцца толькі два расслабленыя лічбальнікі ядраў і абіраецца больш лёгкі, глабальны блёк не патрэбны і атамны імгненны здымак усіх ядраў таксама не патрэбны. Лічбальнікі `CoreLoadTable` незалежныя, вынік выбару — толькі падказка для размяшчэння, а не пункт сінхранізацыі; сапраўдная карэктнасць гарантавана `OwnedConnGuard`, перапоўненне кольца, скасованне і зачыненне дакладна адкатваюць адно занятасць пры дэструкцыі канверта. Стан выбаральніка заставсяецца з портам на дадзеным ядру, `PowerOfTwo` і `RoundRobin` — сталы час, `LeastLoaded` — лінейны пагляд.
