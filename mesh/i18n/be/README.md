[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Крос-ядровы камунікацыйны слой рантайма hio, распрацаваны для рантаймаў з агульнай памяццю і прывязаннем трэдаў да ядраў. Ён падтрымлівае накіроўны канал аднаго вытворца і аднаго спажыўца для кожнай пары ядраў, уводную скрыню для кожнага ядра, у якую знешнія вытворцы могуць канкурэнтна запісваць, і трохстанавы сонны край для каардынацыі крос-ядровых пробуджэнняў.

Назлучэнне каналаў і уводных скрыняў уводзіць два падсістэмы: `SockDispatcher` размяшчае непрывязаныя сокеты, атрыманыя на слухальным баку, паміж ядрамі паводле нагрузкі; `SpawnHub` стварае скрыні для кожнага ядра і разбівае іх на worker і client, `SpawnClient::spawn_on` перадае `!Send` future для выканання на пазначаным ядру. Абодва шляхі перадаюць толькі ўласнасць і не абменьваюць станамі задач.

## Асноўныя асаблівасці

- Ленівае размяшчэнне накіроўнай матрыцы SPSC: `MeshSpscMatrix::new(core_cnt, ring_cap)` размяшчае толькі `core_cnt²` загалоўкаў `CachePad<LazySpscRing<T>>`, масіў слотаў размяшчаецца толькі пры першым запісе. Некамуніруючыя накіроўныя пары і н выкарыстоўваныя дыяганалі не займаюць памяць слотаў. `CachePad` выровнены па 128 байтаў на x86_64 і aarch64, таму суседнія накіроўныя пары не канкуруюць за радкі кэшу. Матрыца з'яўляецца `!Sync`, `split` выдзяляе ўнікальны `CoreEndpoint` для кожнага ядра; канцоўка з'яўляецца `Send`, але `!Sync`, што гарантуе адзін трэд-вытворца і адзін трэд-спажыўца на кожнае кольца.
- Інтрэўіўная MPSC-скрыня: `MpscInbox<T>` размяшчае асобны `#[repr(C)]` канверт для кожнага значэння, вузел сувязі знаходзіцца ў полі нуль, таму пры кожнай пастаноўцы ў чаргу робіцца толькі адно размяшчэнне і адзін безблакаўны `swap`. Пастаноўка ў чаргу спачатку павялічвае лікнік неапрацаваных элементаў і толькі потым публікуе сувязь, таму пераправерка соннага краю не прапусціць элемент у працэсе сувязі; `try_pop` на баку спажыўцы пры сустрэчы `PopRes::Busy` выкарыстоўвае адклад, не круціцца на працеле. Вытворцы запісваюць праз `MpscPush<'_, T>`, сама скрыня застаецца `!Sync`, абмежаванне аднаго спажыўца захоўваецца.
- Пробуджэнне праз трохстанавы сонны край: `CoreWakeGate<R>` каардынуе абодва бакі трьмі станамі `CORE_RUNNING`, `CORE_SLEEPING` і `CORE_NOTIFIED`. Вытворца спачатку публікуе паведамленне, выконвае `light_barrier`, потым чытае стан; толькі вузкі край `CORE_SLEEPING -> CORE_NOTIFIED` выклікае `RemoteWake` для ўвайшчання ў ядро АС. `prepare_sleep` спажыўца спачатку пераходзіць у сонны стан, выконвае `heavy_barrier`, потым пераправеряе чаргу — прыўсаўшэнне дапускаецца толькі калі сапраўды няма работы; пасля вяртання з прыўсаўшэння выклікаецца `finish_sleep`. `WakeMatrix<R>` захоўвае асобную выровненую па радку кэшу вароту для кожнага ядра; яе можна стварыць незалежна праз `new` або раздзяліць `CoreState` выканаўцы праз `new_with_state`.
- Аддаленае выкананне `!Send` future: абмежаванне `SpawnClient::spawn_on` — `F: AsyncFnOnce() -> T + Send + 'static` і `T: Send + 'static`; асяроддзе замкніцця і выхад павінны перадавацца паміж трэдамі, future, створаны замкніццём у межах цэлевага ядра, можа быць `!Send` і трымаць `Rc`, `Cell`, `RefCell`. Цэлевае ядро выконвае замкніцце пасля таго, як трэд увайшоў у `CoreContext`, і расчольвае future праз `try_spawn_local`; panic захопліваецца і ператвараецца ў `MeshError::TaskPanicked`. Вынік вяртаецца праз `RemoteJoinHandle<T>`, які абапіраецца на адназначныя атамічныя слоты і чакаць можна на зыходным ядру, трэцяй ядру або знешнім выканаўцы; зкінуты ручка толькі здымае чакаанне, не скасоўвае задачу.
- Распсюджванне сокетаў: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` фіксуе колькасць ядраў, ёмкасць кольцаў, матрыцу пробуджэнняў і стратэгію выбару; `split` выдае для кожнага ядра `SockCorePort`, агульны `Arc<CoreLoadTable>` і `Arc<WakeMatrix<R>>`. `CoreLoadTable` для кожнага ядра — выровнены па радку кэшу `AtomicU32`; `SelectPolicy::PowerOfTwo` робіць толькі два расслабленыя чытанні і за сталёвы час абірае мэту, `RoundRobin` выкарыстоўвае прыватны курсор порта, `LeastLoaded` — лінейны пагляд. Пры кожным распаўсюджванні `OwnedConnGuard::acquire` спачатку займае слот нагрузкі мэты; перапоўненне кольца, скасованне або зачыненне аўтаматычна адкатваюць занятасць пры дэструкцыі канверта. Цэлевае ядро атрымлівае `AdoptedSock<S>` праз `try_recv_from` або `drain_inbox`; пакуль сокет жыве, лікнік нагрузкі захоўваецца, пры вызваленні ахоўніка лікнік гэтага ядра памяншаецца на адзін, пры адсутнасці іншых злучэнняў — нулюецца.

## Структура мадуляў

- `src/lib.rs`: дэкларацыі мадуляў, перавыдатаванне на ўзроўне crate, дакументацыя ўзроўню crate і глабальныя абмежаванні lint.
- `src/error.rs`: галіны памылак `MeshError` і аліас `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` і канцоўка `CoreEndpoint` для кожнага ядра.
- `src/mpsc.rs`: `MpscInbox` і ручка вытворца `MpscPush`.
- `src/wake.rs`: трохстанавы край `CoreWakeGate` і `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` і слот адназначнага вяртання.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` і `SelectPolicy`.
- `examples/spawn_dispatch.rs`: поўная дэманстрацыя аддаленага выканання `!Send` future і распсюджвання сокетаў па ядрах.

## Прыклад выкарыстання

Наступны поўны працуемы прыклад адпавядае `examples/spawn_dispatch.rs`:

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

## Архітэктурнае тла

Крос-ядровая камунікацыя мае два пашыраных падыходы: агульная глабальная чарга або асобныя каналы для кожнай пары ядраў. Агульная чарга патрабуе глабальнай сінхранізацыі, чым больш ядраў — тым моцнейшая канкурэнцыя; асобныя каналы абмяжоўваюць канкурэнцыю да адной пары ядраў, але слоты памяці для `core_cnt²` колец могуць перавысліць рэальны аб'ём камунікацыі. `hio_mesh` захоўвае безблакавую натуру асобных каналаў, адначасова адкладае размяшчэнне слотаў да першага запісу: фіксаваны кошт — `core_cnt²` загалоўкаў колец і `core_cnt` варот пробуджэнняў, рэальны кошт расце з актыўнымі накіроўнымі парамі. Неактыўныя пары ядраў ні размяшчаюць слоты, ні не выклікаюць канкурэнцыю за радкі кэшу.

Дызайн соннага краю ўлічвае асіметрыю каштоўнасці паміж бакамі. Вытворца пры кожным паведамленні выконвае толькі адно `light_barrier` і адно чытанне стану; цэлевая ядро ў рабочым рэжыме або ўжо паведамленая не выклікае сістэмны выклік; спажыўца пры кожным прыўсаўшэнні выконвае толькі адно `heavy_barrier`, а пераправерка чаргі пасля ўвахода ў сонны стан закрывае акно страты пробуджэння. Толькі паведамленне, якое сапраўды перасякае `CORE_SLEEPING -> CORE_NOTIFIED`, выклікае задняе пробуджэнне, таму шлях з высокім патокам застаецца ў карыстальніцкім рэжыме, а бяздзейны шлях патрачуе кошт ядра АС. Вароты поўняцца асобнымі радкамі кэшу для кожнага ядра, паведамленне аднаго вытворца не анулюе сонны стан суседняга ядра.

Размяшчэнне сокетаў выкарыстоўвае ўторны выпадковы выбар: пры кожным разы чытаюцца толькі два расслабленыя лічбальнікі ядраў і абіраецца больш лёгкі, глабальны блёк не патрэбны і атамны імгненны здымак усіх ядраў таксама не патрэбны. Лічбальнікі `CoreLoadTable` незалежныя, вынік выбару — толькі падказка для размяшчэння, а не пункт сінхранізацыі; сапраўдная карэктнасць гарантавана `OwnedConnGuard`, перапоўненне кольца, скасованне і зачыненне дакладна адкатваюць адно занятасць пры дэструкцыі канверта. Стан выбаральніка заставсяецца з портам на дадзеным ядру, `PowerOfTwo` і `RoundRobin` — сталы час, `LeastLoaded` — лінейны пагляд.
