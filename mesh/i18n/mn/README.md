# hio_mesh

hio runtime-ийн цөм дамнасан харилцааны давхарга бөгөөд хуваалцсан санах ойтой олон цөм болон урсгалд бэхлэгдсэн runtime-д зориулагдсан. Энэ нь цөмийн хос бүрт чиглэлтэй нэг үйлдвэрлэгч, нэг хэрэглэгчтэй суваг хадгалж, цөм бүрт гадаад үйлдвэрлэгчид зэрэгцэн бичиж болох инбокс хадгална, мөн унтах ирмэгээр цөм дамнасан сэрээлтийг зохицуулна.

Суваг ба инбокс дээр гурван дэд системийг үзүүлнэ: `SockDispatcher` нь сонсогч талаас хүлээн авсан холбогдоогүй сокетуудыг ачааллын дагуу цөм бүрд тараана; `SpawnHub` нь цөм бүрээр инбокс үүсгэж, worker болон client-д хуваах ба `SpawnClient::spawn_on` нь `!Send` future-ийг заасан цөм дээр гүйцэтгэхээр илгээнэ; `Sharded<T>` нь цөм бүрийн хувьд зориулалтын урсгал дээр нэг `!Send` сервисийн жишээг хадгалж, цөм дамнасан дуудлагын орох хаалгыг өгнө. Эдгээр зам бүгд зөвхөн өмчлөлийг дамжуулж, даалгаврын төлөвийг хуваалцахгүй.

## Үндсэн онцлогууд

- Хойлуу задлагаартай чиглэлт SPSC матриц: `MeshSpscMatrix::new(core_cnt, ring_cap)` нь зөвхөн `core_cnt²` ширхэг `CachePad<LazySpscRing<T>>` толгойг задлана; слотын цэс нь анхны бичлэг үед л задлагдана. Харилцаа хийгээгүй чиглэлт хос болон ашиглаагүй диагональ слотын санах ойд хуваагдахгүй. `CachePad` нь x86_64 болон aarch64 дээр 128 баитай тэнцэлтэй; зэргэлдээ чиглэлт хосууд кэш мөрөөр тэмцэхгүй. Матриц нь `!Sync`, `split` нь нук бүрт нэгдүгээр `CoreEndpoint` ялгах; төгсгөл нь `Send` ч `!Sync` тул ханга бүрт зөвхөн нэг үйлдэгчийн угсаа болон нэг хэрэглэгчийн угсаа байхыг баталгаажуулна.
- Хэсэгчилсэн, boxгүй MPSC инбокс: `MpscInbox<T>` нь утгыг шууд `hio_queue::MpscSeg<T>`-ээр хадгалж, эхний удаа дараалалд оруулахын өмнө хуваарилалт хийхгүй; тогтвортой урсгалд 64 үүртэй блокоор дахин ашиглаж, хоёр нөөц блок үлдээдэг бөгөөд мессеж бүрд box хийхээ болино. Дараалалд оруулахдаа эхлээд `pending_cnt.fetch_add(1, Release)` хийж, дараа нь утгыг бичнэ; унтах ирмэгийн дахин шалгалт нийтлэгдэж буй элементийг алдахгүй; `try_pop` гаргасны дараа `fetch_sub(1, AcqRel)` хийх ба байр эзэлсэн боловч нийтлэгдээгүй элементтэй таарвал хоосон эргэлдэхгүй, backoff хийнэ; `trim_spare` нь нөөц блокуудыг буцааж болно. Үйлдвэрлэгч `MpscPush<'_, T>`-ээр бичих бөгөөд инбокс өөрөө `!Sync` хэвээр байх тул нэг хэрэглэгчийн хязгаарлалт биелнэ.
- Унтах ирмэгийн сэрээлт: `CoreWakeGate<R>` нь `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` гэсэн дөрвөн төлөвөөр хоёр талыг зохицуулж, төлөвийн машин нь `hio_queue::SleepGate`-ийг дахин ашиглан гүйцэтгэгч болон бусад hio бүрэлдэхүүнтэй нэг Dekker ирмэгээр хаагдана. Үйлдвэрлэгч эхлээд мессежийг нийтэлж, `light_barrier` хийсний дараа төлөвийг уншина; зөвхөн `CORE_SLEEPING -> CORE_PENDING` гэсэн нарийн ирмэг дээр л `RemoteWake`-ийг дуудаж кернел рүү орж, backend хүлээн авсны дараа л `CORE_NOTIFIED` тавина. `CORE_PENDING`-тэй таарсан үйлдвэрлэгч энэ claim дуусахыг хүлээх бөгөөд хүргэгдээгүй claim-ыг мэдэгдсэн гэж үзэхгүй; сэрээлт бүтэлгүйтвэл ирмэгийг `CORE_SLEEPING` руу буцааж, дараагийн үйлдвэрлэгч (эсвэл дуудагчийн дахин оролдлого) сэрээлтийг дахин эхлүүлнэ. Хэрэглэгч `prepare_sleep`-ээр эхлээд унтах төлөвт орно (энэ үйлдэл бүх процессын бичих буферыг өөрөө flush хийнэ), дараа нь дараалалыг дахин шалгаж, үнэхээр ажил байхгүй үед л түр зогсохыг зөвшөөрнө; түр зогсолтоос буцсны дараа `finish_sleep` дуудна. `WakeMatrix<R>` нь цөм бүрд тусдаа кэш мөрөнд зэрэгцүүлсэн нэг хаалгыг хадгалж, `new`-ээр бие даасан төлөв байгуулж болох бөгөөд `new_with_state`-ээр гүйцэтгэгчийн `CoreState`-ийг хуваалцаж болно.
- Алсаас `!Send` future гүйцэтгэх: `SpawnClient::spawn_on`-ийн хязгаарлалт нь `F: AsyncFnOnce() -> T + Send + 'static` ба `T: Send + 'static` бөгөөд closure-ийн орчин ба гаралт урсгал дамнасан байх шаардлагатай; closure-ийн зорилтот цөм дотор бүтээх future нь `!Send` байж болох бөгөөд `Rc`, `Cell`, `RefCell`-ийг агуулж болно. Зорилтот цөм нь урсгал `CoreContext`-д орсны дараа closure-ийг гүйцэтгэж, future-ийг `try_spawn_local`-аар хуваарьлуулна; panic баригдаж `MeshError::TaskPanicked` руу хөрвөнө. Үр дүн нь `RemoteJoinHandle<T>`-ээр буцаж ирнэ; энэ бариул нь `hio_queue::Oneshot` дээр суурилсан түгжээгүй нэг утгын суваг бөгөөд зорилтот цөм үр дүнг нийтлэхдээ түгжээ хэрэглэхгүй, анхны цөм, гуравдагч цөм эсвэл гадаад гүйцэтгэгч дээр хүлээж болно; бариулыг хаях нь зөвхөн хүлээлтийг цуцалж, даалгаврыг цуцалдаггүй.
- Тэгш хэмт хуваагдсан контейнер: `Sharded<T>` нь цөм бүрд зориулалтын урсгал дээр нэг `!Send` сервисийн жишээг бүтээж, `invoke_on` / `invoke_on_all` / `map_reduce` нь цөм дамнасан дуудлага хийж үр дүнг нэгтгэх ба `stop` нь эхлээд даалгавруудыг хоосолж, дараа нь нэг нэгээр нь цуглуулна. `invoke_on` нь зөвхөн нэг сэрээлт илгээнэ: даалгавар дараалалд орсны дараа shard-ийн өөрийн root waker нь зорилтот Future-ийг тэмдэглэх ба давталтыг сэрээх үйлдлийг зэрэг гүйцэтгэнэ; shard-ийн давталт ба зогсолтын дохио нь ижил нэг түгжээгүй сэрээх үүрийг хуваалцана. Хуучин waker-ыг солих үед хуучин хайрцгийг зөвхөн retirement list-д өлгөж, slot устсны дараа л чөлөөлнө. `start_with_arg` нь цөм бүрийн параметрийг хүлээж авна, `start_with_enter` нь driver байгуулагдсны дараа ажлын урсгалтайгаа хамт гарах хүртэл амьдрах enter guard суулгаж, `init` болон бүх дуудлагыг хамарна; `start_with_enter_tick` нь shard executor-т дуудагчийн runtime-ийн timer tick-ийг үргэлжлүүлэн ашиглуулна.
- Сокетийн тараалт: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` нь цөмийн тоо, ring-ийн багтаамж, сэрээх матриц ба сонголтын стратегийг тогтоох ба `split` нь цөм бүрд нэг `SockCorePort`, хуваалцсан `Arc<CoreLoadTable>` ба `Arc<WakeMatrix<R>>`-ийг өгнө. `CoreLoadTable` нь цөм бүрд кэш мөрөнд зэрэгцүүлсэн нэг `AtomicU32`; `SelectPolicy::PowerOfTwo` нь зөвхөн хоёр удаа сул (relaxed) уншилт хийж, тогтмол хугацаанд зорилгыг сонгоно, `RoundRobin` нь портын хувийн курсор ашиглана, `LeastLoaded` нь шугаман скан хийнэ; санамсаргүйн эх үүсвэр нь `fastrand::Rng`, үрийг дуудагч өгнө. Тараалт бүрт эхлээд `OwnedConnGuard::acquire` нь зорилтот ачааллын үүрийг эзэлнэ; ring дүүрсэн, цуцлагдсан эсвэл хаагдсан үед envelope устэхэд автоматаар rollback хийнэ. Зорилтот цөм `try_recv_from` эсвэл `drain_inbox`-ээр `AdoptedSock<S>`-ийг авна; сокет амьд байх хугацаанд ачааллын тоолуур хэвээр байх бөгөөд guard чөлөөлөгдсөний дараа тухайн цөмийн тоолуурыг нэгээр хасч, өөр холболт байхгүй үед тэг болгоно.

## Файлын бүтэц

- `src/lib.rs`: модулийн мэдэгдэл, crate урсгалын дахин гаргалт, crate түвшний баримт бичиг болон глобал lint хязгаарлалт.
- `src/error.rs`: `MeshError`-ийн бүх алдааны салбар болон `Result<T>` нэршил.
- `src/spsc.rs`: `MeshSpscMatrix` болон нук бүрийн төгсгөл `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` болон үйлдэгчийн өвгөн `MpscPush`.
- `src/wake.rs`：`CoreWakeGate`-ийн дөрвөн төлөвийн ирмэг болон `WakeMatrix`.
- `src/spawn.rs`：`SpawnHub`, `SpawnClient`, `SpawnWorker` болон `hio_queue::Oneshot` дээр суурилсан `RemoteJoinHandle`.
- `src/sharded.rs`：`Sharded<T>` тэгш хэмт хуваагдсан контейнер, хоёр үе шаттай эхлүүлэлт ба enter guard-ийн амьдралын мөчлөг.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` болон `SelectPolicy`.
- `examples/spawn_dispatch.rs`: зайнаас гүйцэтгэх `!Send` future болон нукээр түргэх сокетийн бүрэн үзүүлэн.

## Хэрэглээ ба интерфейс

Дараах бүрэн гүйцэтгэх боломжтой жишээ нь `examples/spawn_dispatch.rs`-тэй таарч байна:

```rust
//! Ажлын цөм дээр `!Send` future ажиллуулж, mesh-ийн цөмүүдийн хооронд сокетуудыг тараана.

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

/// Алсаас үүсгэсэн ажлыг хүлээн авдаг ажилчин цөм.
const SPAWN_CORE: usize = 0;

/// Диспетчерт шилжүүлэх сокетын тоо.
const CONN_CNT: usize = 16;

/// Диспетчерийн хамарсан цөмийн тоо.
const CORE_CNT: usize = 3;

/// Ring-ийн багтаамж: тараасан сокет бүрийг багтаах ба дараалал дүүрсний улмаас rollback хийхгүй.
const RING_CAP: usize = CONN_CNT;

/// Ажлын урсгал бүр тойрогт боловсруулах ажил ба даалгаврын төсөв.
const BUDGET: usize = 32;

/// Дуураймал шугаман сокет: `Copy` биш тул тараах үед бодит дескриптор шиг зөөгдөнө.
struct MockUnboundSock {
  /// Файлын дескрипторыг орлох өвөрмөц танигч.
  fd_id: usize,
}

/// Сокетын танигчаас үүсэлтэй детерминист peer хаяг.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Хязгааргүй сувгаар дэмжигдсэн сэрээх бариул.
///
/// Унтахын өмнөх дахин шалгалт ба түр зогсолтын хооронд гарсан сэрээлт дараалалд үлдэх тул
/// ажлын урсгал аль хэдийн болсон мэдэгдэл дээр блоклохгүй.
#[derive(Clone)]
struct ParkWake {
  /// Түр зогссон ажлын урсгалыг сэрээнэ.
  tx: Sender<()>,
}

impl ParkWake {
  /// Ажлын урсгал эзэмших хүлээн авагч тал ба түүнд харгалзах бариулыг үүсгэнэ.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Хэзээ ч түр зогсдоггүй цөмд зориулсан бариул үүсгэнэ.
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

/// Хүлээж буй урсгалыг түр зогсолтоос сэрээх локал даалгаврын waker.
struct ThreadWake {
  /// `block_on` дотор блоклогдсон урсгал.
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

/// `fut`-ийг дуудагч урсгал дээр дуустал нь ажиллуулна.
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

/// `stop` тавигдах хүртэл нэг цөмийн үүсгэсэн ажил болон локал даалгаврыг хоосолно.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` эхлээд дараалалд орсон ажлыг гүйцэтгэж, дараа нь унтах хаалганы бүрэн barrier доор
    // инбокс ба локал дарааллыг дахин шалгаж, түүний дараа л түр зогсохыг зөвшөөрнө.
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

/// `SPAWN_CORE` дээр `!Send` future-ийг ажиллуулж, үр дүнг хүлээнэ.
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
    // Хоёр `Rc<Cell>` локал хувьсагч энэ future-ийг `!Send` болгох; хоёулаа зөвхөн
    // ажлын цөм дээр үүсгэгдэж, хэрэглэгдэх бөгөөд хэзээ ч дуудагч урсгал дээр байхгүй.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Түр зогссон ажлын урсгалыг чөлөөлж, түүний давталт зогсолтын тугийг ажиглах боломжтой болгоно.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Хоёр санамсаргүй сонголтоор дуураймал сокетыг тарааж, ачааллын чөлөөлөлтийг шалгана.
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

  // Цөм 0 нь хүлээн авагч: сокет бүрийг хоёр санамсаргүй
  // сонголтын стратегиар сонгож, зорилтот цөмийн чиглэлтэй ring-ээр зөөнө.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Порт бүр өөрийн цөм рүүгээ илгээгдсэн сокетуудыг хоосолно.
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

  // Хүлээн авсан сокетуудыг хаяснаар бүх guard чөлөөлөгдөж, ачааллын хүснэгт тэг болно.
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

## Зохион байгуулалтын суурь

Цөм дамнасан харилцаанд нийтлэг хоёр арга байдаг: нэг глобал дараалалыг хуваалцах, эсвэл цөмийн хос бүрд тусдаа суваг байгуулах. Хуваалцсан дараалал глобал синхрончлол шаарддаг тул цөм олон болох тусам өрсөлдөөн хүндэрнэ; тусдаа сувгууд нь өрсөлдөөнийг зөвхөн нэг хос цөмийн хооронд хязгаарладаг ч `core_cnt²` ширхэг ring-ийн үүрний санах ой нь бодит харилцааны хэмжээнээс хамаагүй их байж болно. `hio_mesh` нь тусдаа сувгуудын түгжээгүй шинж чанарыг хадгалахын зэрэгцээ үүрний хуваарилалтыг анхны бичих хүртэл хойшлуулдаг: тогтмол зардал нь зөвхөн `core_cnt²` ring-ийн толгой ба `core_cnt` сэрээх хаалга бөгөөд бодит зардал нь идэвхтэй чиглэлт хосуудын тоогоор өснө. Сул цөмийн хосууд үүр ч хуваарилахгүй, кэш мөрийн өрсөлдөөн ч үүсгэхгүй.

Унтах ирмэгийн загвар нь хоёр талын зардлын тэгш бус байдалд чиглэсэн. Үйлдвэрлэгч мессеж бүрт зөвхөн нэг удаа `light_barrier` ба нэг удаа төлөв уншихыг хийнэ; `CORE_RUNNING` эсвэл `CORE_NOTIFIED` зорилт руу системийн дуудлага хийхгүй. Хэрэглэгч түр зогсолт бүрт зөвхөн нэг удаа `heavy_barrier` хийж, унтах төлөвт орсны дараах дараалалын дахин шалгалтаар алдагдсан сэрээлтийн цонхыг хаана. Зөвхөн `CORE_SLEEPING`-ээс `CORE_PENDING` руу claim хийсэн үйлдвэрлэгч л backend-ийн сэрээлтийг дуудна; backend хүлээн авсны дараа л `CORE_NOTIFIED`-ийг нийтэлнэ; бүтэлгүйтвэл `CORE_SLEEPING` руу буцаж, дараагийн үйлдвэрлэгчийн мэдэгдэл энэ сэрээлтийг дахин эхлүүлнэ. `CORE_PENDING` дээр явагдаж буй claim-тай таарсан үйлдвэрлэгч түүнийг дуусахыг хүлээсний дараа шийднэ, тиймээс "claim хийгдсэн боловч хэзээ ч хүргэгдээгүй" зүйлийг мэдэгдсэн гэж үзсэн ирмэг гарахгүй. Хаалга нь цөм бүрээр тусдаа кэш мөрийн padding-тай байх тул нэг үйлдвэрлэгчийн мэдэгдэл хажуугийн цөмийн унтах төлөвийг хүчингүй болгохгүй.

Сокетын байршил нь хоёр хэсэгтэй санамжгүй сонголтоор явагдана: бүрд зөвхөн нук хосын сул тоолуурыг уншиж хамгийн амраг талыг сонгоно, глобал хасал шаардагдахгүй, бүх нукийн атом snap-шот шаардагдахгүй. `CoreLoadTable`-ийн тоолуурууд тусдаа ажиллана, сонголтын үр дүн нь зөвхөн байршуулалтын зөвлөгөө бөгөөд зэрэгцүүлэлтийн цэг биш; үнэх зөв байдлыг `OwnedConnGuard` баталгаажуулна, гэр бүл дүүрэх, цуцлах болон хаах нь хавсраг хаягдах явцаар яг нэг удаах хайршлалыг буцаана. Сонгогчийн байдал нь порттой хамт энэ нук дээр хадгалагдана, `PowerOfTwo` болон `RoundRobin` нь тогтмол хугацаатай, `LeastLoaded` нь шугаман скан юм.
