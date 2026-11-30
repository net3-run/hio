[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Слој међужедрске комуникације у hio рантајму, усмерен ка мултијезгрим системима са дељеном меморијом и везаним нитима. За сваку пару језара одржава усмерен канал са једним произвођачем и једним потрошачем, за свако језгро одржава поштање у које спољашњи произвођачи могу да уписују конкурентно, а буђење међу језгрима координира се тристањном ивицом сна.

На каналима и поштањима граде се два подсистема: `SockDispatcher` распоређује недовезане сокете примљене на страни слушања по оптерећењу на језгра; `SpawnHub` ствара поштања по језгру и расцепљује их на worker и client, `SpawnClient::spawn_on` упућује `!Send` фјучер на прописано језгро за извођење. Обе стазе преносе само власништво, без дељења стања задатака.

## Кључне карактеристике

- Лено додељена усмерена SPSC матрица: `MeshSpscMatrix::new(core_cnt, ring_cap)` додељује само `core_cnt²` заглавља `CachePad<LazySpscRing<T>>`, док се масив слотова додељује тек при првом упису. Некомуницирајући усмерени парови и некоришћени дијагонални елементи не заузимају меморију слотова. `CachePad` је поравнат на 128 бајта на x86_64 и aarch64, па суседни усмерени парови не улазе у сукоб над кеш линијама. Матрица је `!Sync`; `split` издваја јединствено `CoreEndpoint` по језгру; тачка је `Send` али `!Sync`, што гарантује да сваки прстен има само једну нит произвођача и једну нит потрошача.
- Интразивно MPSC поштање: `MpscInbox<T>` за сваку вредност додељује `#[repr(C)]` омотач, где чвор повезивања лежи у нултом пољу, па једно улажење укључује само једно паковање и једну swap операцију без чекања. Улажење прво инкрементира бројач очекиваних, затим објављује везу, тако да поновни преглед ивице сна не пропусти елемент који се повезује; потрошачка `try_pop` при суочавању са `PopRes::Busy` користи одлагање (backoff) уместо празног кружења. Произвођач уписује кроз `MpscPush<'_, T>`; само поштање остаје `!Sync`, чиме се одржава ограничење једног потрошача.
- Тристањно буђење ивицом сна: `CoreWakeGate<R>` координише обе стране кроз три стања — `CORE_RUNNING`, `CORE_SLEEPING` и `CORE_NOTIFIED`. Произвођач прво објављује поруку, затим изврши `light_barrier` и прочита стање; само ужи прелаз `CORE_SLEEPING -> CORE_NOTIFIED` позива `RemoteWake` за улазак у кернел. Потрошач `prepare_sleep` прво прелази у стање сна, изврши `heavy_barrier`, затим поново прегледа ред; само ако заиста не постоји посао, дозвољена је суспензија; по повратку из суспензије позива се `finish_sleep`. `WakeMatrix<R>` за свако језгро чува независна врата поравната на кеш линију, доступна и кроз `new` (независно стање) и кроз `new_with_state` (дељење `CoreState` извршилаца).
- Далеко извођење `!Send` фјучера: ограничења `SpawnClient::spawn_on` су `F: AsyncFnOnce() -> T + Send + 'static` и `T: Send + 'static`; окружење затварања и излаз морају прећи нити, док фјучер које затварање гради у циљном језгру може бити `!Send` и држати `Rc`, `Cell`, `RefCell`. Циљно језгро извршава затварање након што нит уђе у `CoreContext` и распоређује фјучер кроз `try_spawn_local`; паник се хвата и претвара у `MeshError::TaskPanicked`. Резултат се враћа кроз `RemoteJoinHandle<T>`; овај ручик се ослања на атомски слот јединствене вредности и може се чекалиати у изворном језгру, трећем језгру или спољашњем извршиоцу; одбацивање ручика само укида чекање, не поништава задатак.
- Диспечење сокета: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` фиксира број језара, капацитет прстена, матрицу буђења и стратегију избора; `split` даје по један `SockCorePort` по језгру, дељено `Arc<CoreLoadTable>` и `Arc<WakeMatrix<R>>`. `CoreLoadTable` за свако језгро чува `AtomicU32` поравнат на кеш линију; `SelectPolicy::PowerOfTwo` врши само две опуштене читања и бира циљ у константном времену, `RoundRobin` користи курсор приватан за порт, `LeastLoaded` линеарно скенира. Свако диспечење прво `OwnedConnGuard::acquire` заузима циљни слот оптерећења; када прстен буде пун, или при поништавању или затварању, оптерећење се аутоматски повлачи деструкцијом омотача. Циљно језгро преузима `AdoptedSock<S>` кроз `try_recv_from` или `drain_inbox`; док сокет живи, бројач оптерећења остаје, а по ослобађању чувара бројач за то језгро се смањује за један и враћа се на нулу када не постоје друге везе.

## Структура модулa

- `src/lib.rs`: изјаве модулa, реизвоз из корена крејта, документација на нивоу крејта и глобална lint ограничења.
- `src/error.rs`: сви грешачки огранци `MeshError` и алијас `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` и тачка по језгру `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` и ручик произвођача `MpscPush`.
- `src/wake.rs`: тристајни прелез ивице `CoreWakeGate` и `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` и атомски слот јединствене вредности за повратак.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` и `SelectPolicy`.
- `examples/spawn_dispatch.rs`: комплетна демонстрација далеког извођења `!Send` фјучера и диспечења сокета по језгрима.

## Примери употребе

Следећи комплетан, покренутљив пример одговара `examples/spawn_dispatch.rs`:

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

## Контекст дизајна

За међужедрску комуникацију постоје две чешће праксе: дељење једног глобалног реда или успостављање независних канала за сваку пару језара. Дељени ред захтева глобалну синхронизацију, и што више језара, то јеж сукоб тежи; независни канали ограничавају сукоб на један пар језара, али меморија слотова за `core_cnt²` прстенова може далеко прећи стварно обим комуникације. `hio_mesh` одржава бесконфликтну природу независних канала, а истовремено одлаже доделу слотова до првог уписа: фиксни трошак је само `core_cnt²` заглавља прстенова и `core_cnt` врата буђења, стварни трошак расте са активним усмереним паровима. Неактивни парови језара ни не додељују слотове, нити стварају сукоб кеш линија.

Дизајн ивице сна циљан је на асиметрију трошкова на две стране. Произвођач за сваку поруку изврши само један `light_barrier` и једно читање стања; циљ у стању рада или већ обавештен не потиче системски позив. Потрошач за сваку суспензију изврши само један `heavy_barrier` и затвори прозор за изгубљено буђење поновним прегледом реда након уласка у стање сна. Само порука која заиста прелазе `CORE_SLEEPING -> CORE_NOTIFIED` позива задње буђење, па високопропусна стаза остаје у корисничком стању, док стаза мировања плаћа кернелски трошак. Врата су по језгру испуњена на кеш линији; обавештавање једног произвођача не невалира стање сна суседног језгра.

Позиционирање сокета користи избор дубине два: сваки пут се читају само опуштени бројачи два језра и бира се онај са мањим оптерећењем, без глобалног закључавања и без атомског снимка свих језара. Бројачи у `CoreLoadTable` су независни по језгру; резултат избора је само сугестија за позиционирање, не синхронизациона тачка; стварна тачност гарантује `OwnedConnGuard`, који прецизно повлачи једно заузимање при деструкцији омотача у случају пуног прстена, поништавања или затварања. Стање селектора остаје на локалном језгру са портом; `PowerOfTwo` и `RoundRobin` су константног времена, `LeastLoaded` је линеарни скен.
