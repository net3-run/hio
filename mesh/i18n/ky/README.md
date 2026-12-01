[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio runtime'дун ядролор аралык байланыш катламы, ортоктошуу эс тутумдуу көп-ядрoluу жана тире-байлануу runtime'лар үчүн. Ар бир ядро жупу үчүн бир багыттуу бир-жөнөтүүчү бир-келтирүүчү каналды, ар бир ядро үчүн тышкы жөнөтүүчүлөр бир убакта жазышы мүмкүн болгон келат жуткучту сактайт, жана үч-абал уйку чек аралыгы менен ядролор аралык ойготууну координациялайт.

Kanal жана келат жуткучтун үстүндө эки бөлүк система сунушталат: `SockDispatcher` тыңдоо тараптан алынган байланбаган сокеттерди жүк боюнча ядролорго бөлүштүрөт; `SpawnHub` ядро боюнча келат жуткучтарды түзүп worker жана client'ке бөлөт, `SpawnClient::spawn_on` `!Send` future'ну белгиленген ядрого аткаруу үчүн жөнөтөт. Эки жол тең менчкти гана өткөрөт, тапшырма абалын ортоктоштурбайт.

## Негизги өзгөчөлөр

- Кеч бөлүүлүү багыттуу SPSC матрицасы: `MeshSpscMatrix::new(core_cnt, ring_cap)` болгону `core_cnt²` `CachePad<LazySpscRing<T>>` баштарын бөлөт, слот массиви биринчи жазууда гана бөлүнөт. Байланышпаган багыттуу жуптар жана колдонулбаган диагоналдар слот эс тутумун ээлебейт. `CachePad` x86_64 жана aarch64'та 128 байт боюнча теңдештирилген, кошуна багыттуу жуптар бири-биринин кэш жолун тартышпайт. Матрица `!Sync`, `split` ядро боюнча бир гана `CoreEndpoint'`ту бөлөт; endpoint `Send` болуп `!Sync`, ар бир каналда бир жөнөтүүчү thread жана бир келтирүүчү thread болушун камсыздайт.
- Интрузивдүү MPSC келат жуткуч: `MpscInbox<T>` ар бир маани үчүн `#[repr(C)]` конверт бөлөт, байланыш түйүнү нөлдүк талаада жайгашкандыктан, бир жөнөтүү бир гана коробка бөлүү жана бир күтпөгөн `swap` талап кылат. Жөнөтүү алгач күтүлүүчү санагычты көбөйтүп, андан кийин байланышты жарыялайт, уйку чек аралыгынын кайра текшерүүсү байланыштырылып жаткан элементти жоготпойт; келтирүүчү тараптагы `try_pop` `PopRes::Busy`'га жеткенде кайткырылган аралыкты колдонуп, бош айландоо жүргүзбөйт. Жөнөтүүчү `MpscPush<'_, T>` аркылуу жазат, келат жуткуч өзү `!Sync` бойдон калат, бир-келтирүүчү чектөөсү аткарылат.
- Үч-абал уйку чек аралыгы ойготуу: `CoreWakeGate<R>` эки тарапты `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` үч абал менен координациялайт. Жөнөтүүчү алгач билдирүүнү жарыялап, `light_barrier` аткаргандан кийин абалды окуп алат; `CORE_SLEEPING -> CORE_NOTIFIED` деген тар чек аралык гана ядрога кирүү үчүн `RemoteWake`'ду чакырат. Келтирүүчү `prepare_sleep` алгач уйку абалына кирет, `heavy_barrier` аткарат, андан кийин кезекти кайра текшерет, чын эле иш жок болгондо гана токтотууга уруксат берет; токтотуудан кайтканда `finish_sleep` чакырылат. `WakeMatrix<R>` ар бир ядро үчүн көз карандысыз кэш жолу теңдештирилген дарбазаны сактайт, `new` менен көз карандысыз абал түзүүгө же `new_with_state` менен аткаруучунун `CoreState`'ин ортоктоштурууга мүмкүн.
- Алыскы `!Send` future аткаруу: `SpawnClient::spawn_on`'дун шарттары `F: AsyncFnOnce() -> T + Send + 'static` жана `T: Send + 'static`, замыкание чөйрөсү жана чыгышы thread'лар аралык болушу керек, замыкание максат ядросунда түзүлгөн future `!Send` болушу мүмкүн, `Rc`, `Cell`, `RefCell` кармашы мүмкүн. Максат ядросу thread `CoreContext`'ке киргенден кийин замыканиени аткарып, `try_spawn_local` аркылуу future'ну пландаштырат; panic кармалып `MeshError::TaskPanicked`'ке айландырылат. Натыйжа `RemoteJoinHandle<T>` аркылуу кайтарылат, бул колдоочу бир маанилуу атомдук слотко негизделген, баштапкы ядрода, үчүнчү ядрода же тышкы аткаруучуда күтүүгө болот; колдоочуну ыргаштыруу күтүүнү гана алат, тапшырманы жообойт.
- Сокет бөлүштүрүү: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ядролор санын, канал сыйымдуулугун, ойготуу матрицасын жана тандоо стратегиясын бекемдейт, `split` ар бир ядро үчүн бир `SockCorePort'`ту, ортоктошуу `Arc<CoreLoadTable>` жана `Arc<WakeMatrix<R>>`'ду берет. `CoreLoadTable` ар бир ядро үчүн бир кэш жолу теңдештирилген `AtomicU32`; `SelectPolicy::PowerOfTwo` эки гана бош окуу жүргүзүп максатты туруктуу убакытта тандайт, `RoundRobin` порткоң өз курсоруңун колдонот, `LeastLoaded` сызыктуу сканерлейт. Ар бир бөлүштүрүүдө алгач `OwnedConnGuard::acquire` максат жүк слотун ээлейт, канал толгондо, жок кылууда же жабууда конверт жок кылууда автоматтык кайтаруу жүргүзүлөт. Максат ядро `try_recv_from` же `drain_inbox` аркылуу `AdoptedSock<S>`'ту алат, сокет жашоо мезгилинде жүк санагыч сакталат, коргуч бошоңдо анан бир азайтылат, башка байланыш жок болгондо нөлгө келтирилет.

## Модул түзүлүшү

- `src/lib.rs`: модул декларациялары, crate тамыр кайра-эксportтору, crate деңгээлдүү документация жана глобалдык lint чектөөлөрү.
- `src/error.rs`: `MeshError`'дун ар бир ийгиликсиз бөлүгү жана `Result<T>` алиаси.
- `src/spsc.rs`: `MeshSpscMatrix` жана ядро боюнча endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` жана жөнөтүүчү колдоочу `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` үч-абал чек аралыгы жана `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` жана бир маанилуу кайтарым слоту.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` жана `SelectPolicy`.
- `examples/spawn_dispatch.rs`: алыскы `!Send` future аткаруу жана ядро боюнча сокет бөлүштүрүүнүн толук демонстрациясы.

## Колдонуу мисалдары

Төмөндөгү толук иштеш мисалы `examples/spawn_dispatch.rs`'ке туура келет:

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

## Дизайн фонун

Ядролор аралык байланышта эки көп колдонулган ыкма бар: глобалдык кезекти ортоктоштуруу же ар бир ядро жупу үчүн көз карандысыз канал түзүү. Глобалдык кезек глобалдык синхронизация талап кылат, ядролор көп болгон сайын тартышуу оорлоот; көз карандысыз каналдар тартышууну бир ядро жупу менен чектейт, бирок `core_cnt²` каналдын слот эс тутуму чыныгы байланыш көлөмүнөн ашуп кетиши мүмкүн. `hio_mesh` көз карандысыз каналдардын lockсуз касиетин сактап, слот бөлүүнү биринчи жазууга чейин кечiktirет: туруктуу чыгым болгону `core_cnt²` канал баштары жана `core_cnt` ойготуу дарбазалары, чыныгы чыгым активдүү багыттуу жуптар менен өсөт. Бош ядро жуптары слот бөлбөй, кэш жолу тартышуусун да жаратпайт.

Уйку чек аралыгынын дизайны эки тараптын чыгым асимметриясына багытталган. Жөнөтүүчү ар бир билдирүүдө бир гана `light_barrier` жана бир абал окуу аткарат, иштеп жаткан же билдирүлгөн максат системалык чакырууну баштабайт; келтирүүчү ар бир токтотууда бир гана `heavy_barrier` аткарып, уйку абалына киргенден кийин кезекти кайра текшерүү менен ойготуу терезесинин жоголушун жок кылат. Чыныгы `CORE_SLEEPING -> CORE_NOTIFIED`'ни өткөн билдирүүлөр гана backend ойготууну чакырат, ошондуктан жогорку өтүмдүүлүк жолу колдонуучу абалында сакталат, бош жол гана ядро чыгымын төлөйт. Дарбазалар ядро боюнча көз карандысыз кэш жолун толтурат, бир жөнөтүүчүнүн билдирүүсү кошуна ядролордун уйку абалын коргоо жок кылбайт.

Сокет жайгаштыруу эки жолу кокустук тандоону колдонот: ар жолу эки ядронуңун бош санагычтарын окуп жеңилириңди тандайт, глобалдык lock талап кылбайт, бардык ядролордун атомдук сүрөтүн да талап кылбайт. `CoreLoadTable`'дун санагычтары бири-бирине көз карандысыз, тандоо натыйжасы жайгаштыруу колдонулушу гана, синхронизация чекити эмес; чыныгы туруктуулук `OwnedConnGuard` менен камсыздалат, канал толгондо, жок кылууда жана жабууда конверт жок кылууда так бир ээлетүү кайтарылат. Тандоочу абалы порт менен оң ядрода калат, `PowerOfTwo` жана `RoundRobin` туруктуу убакытта, `LeastLoaded` сызыктуу сканерлөөдө.
