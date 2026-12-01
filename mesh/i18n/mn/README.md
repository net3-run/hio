[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio runtime-ийн нукар хоорондын харилцаа холбоосын давхар, хуваах санах ой бүхий олон нукер ба хэрэгслээ тогтоосон runtime-д зориулсан. Энэ нь нук бүрийн хос бүрд чиглэлтэй нэг үйлдэгч, нэг хэрэглэгч (SPSC) ханга хадгална; нук бүрд гаад үйлдэгчид параллель бичих боломжтой илгээмж хадгална; гурван төлөвт ундааллын хил хязгаараар нукар хоорондын сэрүүлэлтийг зохицуулна.

Ханга, илгээмжийн дээр хоёр дэд систем бий болгоно: `SockDispatcher` нь сонсогч талд ирсэн холбоогүй сокетийг ачааллаар нук бүрт түргэнэ; `SpawnHub` нь нук бүрд илгээмж үүсгээд worker ба client болгон хуваана, `SpawnClient::spawn_on` нь `!Send` future-г тодорхой нук руу дамжуулж гүйцэтгэнэ. Хувьсан давуу тал өмчлөлөө л дамжуулна, үүргийн байдлыг хуваасан тал байхгүй.

## Үндсэн онцлогууд

- Хойлуу задлагаартай чиглэлт SPSC матриц: `MeshSpscMatrix::new(core_cnt, ring_cap)` нь зөвхөн `core_cnt²` ширхэг `CachePad<LazySpscRing<T>>` толгойг задлана; слотын цэс нь анхны бичлэг үед л задлагдана. Харилцаа хийгээгүй чиглэлт хос болон ашиглаагүй диагональ слотын санах ойд хуваагдахгүй. `CachePad` нь x86_64 болон aarch64 дээр 128 баитай тэнцэлтэй; зэргэлдээ чиглэлт хосууд кэш мөрөөр тэмцэхгүй. Матриц нь `!Sync`, `split` нь нук бүрт нэгдүгээр `CoreEndpoint` ялгах; төгсгөл нь `Send` ч `!Sync` тул ханга бүрт зөвхөн нэг үйлдэгчийн угсаа болон нэг хэрэглэгчийн угсаа байхыг баталгаажуулна.
- Орох MPSC илгээмж: `MpscInbox<T>` нь утга бүрд нэг `#[repr(C)]` хавсраг зана, холбоосны цэг нь олон нийт талд байрлах тул нэг удаа бүртгэхэд зөвхөн нэг удаа хайршлах задлага болон нэг удаа хүлээлгүй `swap` явагдана. Бүртгэлд эхлээд хүлээгчдийн тоог нэмэгдуулж дараа нь холбоог зарлана, ундааллын хил хязгаарын дахин шалгах нь холбож буй элементийг алдахгүй; хэрэглэгч талын `try_pop` нь `PopRes::Busy`-д орох үед буцаж суухаар ажиллана, хэсэггүй гүйлгэхгүй. Үйлдэгч нь `MpscPush<'_, T>`-ээр бичнэ, илгээмж өөрөө `!Sync` байх тул нэг хэрэглэгчийн хязгаарлалт хадгалагдана.
- Гурван төлөвт ундааллын хил хязгаарын сэрүүлэлт: `CoreWakeGate<R>` нь `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` гурван төлөвтөөр хоёр талыг зохицуулна. Үйлдэгч эхлээд мессежийг зарлаж, `light_barrier` гүйцэтгэсний дараа байдлыг уншина; зөвхөн `CORE_SLEEPING -> CORE_NOTIFIED` энэ нарийн хил хязгаарт л `RemoteWake`-г дуудаж цэс рүү орно. Хэрэглэгч `prepare_sleep`-д эхлээд ундааллын төлөвт орж, `heavy_barrier` гүйцэтгэж, дараа нь цэсийг дахин шалгана; зөвхөн үнэхээр ажилгүй үед л түр хуваанах боломжтой; хуваах явц буцаж ирсний дараа `finish_sleep` дуудна. `WakeMatrix<R>` нь нук бүрд тусдаа кэш мөрөөр тэнцлэгдсэн хаалгыг хадгална; `new`-ээр тусдаа төлөв үүсгэж, эсвэл `new_with_state`-ээр гүйцэтгэгчийн `CoreState`-г хуваах боломжтой.
- Зайнаас гүйцэтгэх `!Send` future: `SpawnClient::spawn_on`-ийн хязгаарлалт нь `F: AsyncFnOnce() -> T + Send + 'static` болон `T: Send + 'static`, функц орчин болон гаралт нь хэрэгслээр дамжих шаардлагатай, зэргэлдээ нук дотор үүсгэсэн future нь `!Send` байж болно, `Rc`, `Cell`, `RefCell` хадглаж болно. Зэргэлдээ нук нь хэрэгсэл `CoreContext`-д орсны дараа гүйцэтгэх функц гүйцэтгэж, `try_spawn_local`-өөр future-г зохион байгуулна; panic-ийг барьж `MeshError::TaskPanicked` болгон хувиргана. Үр дүн нь `RemoteJoinHandle<T>`-ээр ирдэг, энэ өвгө нь нэг утгатай атом слот дээр суурилсан бөгөөд эхний нук, гурав дахь нук эсвэл гаад гүйцэтгэгчид хүлээж болно; өвгийг идэх нь зөвхөн хүлээлтээ цуцлах бөгөөд үүргийг цуцлахгүй.
- Сокет түргэжүүлэх: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` нь нукийн тоо, гэр бүлийн үүлжмэл, сэрүүлэх матриц болон сонгох бодлогыг тогтооно; `split` нь нук бүрт нэг `SockCorePort`, хуваах `Arc<CoreLoadTable>` болон `Arc<WakeMatrix<R>>` өгнө. `CoreLoadTable` нь нук бүрд кэш мөрөөр тэнцлэгдсэн `AtomicU32` юм; `SelectPolicy::PowerOfTwo` нь зөвхөн хоёр удаа сул уншилт хийж тогтмол хугацаанд зэргэлдээ нукыг сонгоно; `RoundRobin` нь порт хувийн жигүүр хэрэглэнэ; `LeastLoaded` нь шугаман скан хийнэ. Түргэх бүрд эхлээд `OwnedConnGuard::acquire` зэргэлдээ ачааллын слотыг хайрхлах, гэр бүл дүүрэх, цуцлах эсвэл хаах үед хавсраг хаягдах явцаар автоматаар буцаана. Зэргэлдээ нук нь `try_recv_from` эсвэл `drain_inbox`-ээр `AdoptedSock<S>`-ийг авчирна; сокет амьдарч буй хугацаанд ачааллын тоолуур хадгалагдана; хамгаалагч чөлөөлсний дараа уг нукийн тоолуур нэгээр буурна; бусад холбоо байхгүй үед тэсрүүр болно.

## Модулийн бүтэц

- `src/lib.rs`: модулийн мэдэгдэл, crate урсгалын дахин гаргалт, crate түвшний баримт бичиг болон глобал lint хязгаарлалт.
- `src/error.rs`: `MeshError`-ийн бүх алдааны салбар болон `Result<T>` нэршил.
- `src/spsc.rs`: `MeshSpscMatrix` болон нук бүрийн төгсгөл `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` болон үйлдэгчийн өвгөн `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` гурван төлөвт хил хязгаар болон `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` болон нэг утгатай буцаах слот.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` болон `SelectPolicy`.
- `examples/spawn_dispatch.rs`: зайнаас гүйцэтгэх `!Send` future болон нукээр түргэх сокетийн бүрэн үзүүлэн.

## Хэрэглэх жишээ

Дараах бүрэн гүйцэтгэх боломжтой жишээ нь `examples/spawn_dispatch.rs`-тэй таарч байна:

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

## Зохион байгуулалтын суурь

Нукар хоорондын харилцаа холбоосонд хоёр ерөнхий арга байдаг: глобал цэсийг хуваах эсвэл нук бүрийн хос бүрд тусдаа ханга бий болгох. Глобал цэс нь глобал зэрэгцүүлэлт шаардагддаг, нук их байх тусам тэмцэл нэмэгддэг; тусдаа ханга нь тэмцлийг нук нэг хосын дотор хязгаарлана, гэхдээ `core_cnt²` гэр бүлийн слотын санах ой нь бодит харилцаа хэмжээгээс хэт их байж болно. `hio_mesh` нь тусдаа хангын хасалгүй чанарыг хадгалж, слотын задлагаар анхны бичлэлт рүү уруулан хойшилгодог: тогтмол зардал нь зөвхөн `core_cnt²` гэр бүлийн толгой болон `core_cnt` сэрүүлэх хаалга, бодит зардал нь идэвхтэй чиглэлт хосуудтай хамт өснө. Амрааж буй нук хосууд слот задгахаас гадна кэш мөрийн тэмцэл үүсгэхгүй.

Ундааллын хил хязгаарын зохион байгуулалт нь хоёр талын зардлын тэнцвэргүй байдалд чиглүүлсэн. Үйлдэгч мессеж бүрт зөвхөн нэг удаа `light_barrier` болон нэг удаа байдлын уншилт хийх; ажиллаж буй эсвэл мэдэгдсэн зэргэлдээ нук системийн дуудлагад хураахгүй; хэрэглэгч бүрэн хуваанах үед зөвхөн нэг удаа `heavy_barrier` гүйцэтгэж, ундааллын төлөвт орсны дараа цэсийг дахин шалгаснаар сэрүүлэлт алдагдах хугацааг хаана. Зөвхөн `CORE_SLEEPING -> CORE_NOTIFIED` хил хязгаарыг үнэхээр дарах мессежүүд дараах сэрүүлэлтэд дуудана, иймдээ их дамжуулалтын зам хэрэглэгчийн төлөвт хадгалагдана, амрааж буй зам цэсийн зардлыг хүлээнэ. Хаалга нь нук бүрд тусдаа кэш мөрөөр дүүргэгдэнэ; нэг үйлдэгчийн мэдэгдэл зэргэлдээ нукийн ундааллын байдлыг муудахгүй.

Сокетын байршил нь хоёр хэсэгтэй санамжгүй сонголтоор явагдана: бүрд зөвхөн нук хосын сул тоолуурыг уншиж хамгийн амраг талыг сонгоно, глобал хасал шаардагдахгүй, бүх нукийн атом snap-шот шаардагдахгүй. `CoreLoadTable`-ийн тоолуурууд тусдаа ажиллана, сонголтын үр дүн нь зөвхөн байршуулалтын зөвлөгөө бөгөөд зэрэгцүүлэлтийн цэг биш; үнэх зөв байдлыг `OwnedConnGuard` баталгаажуулна, гэр бүл дүүрэх, цуцлах болон хаах нь хавсраг хаягдах явцаар яг нэг удаах хайршлалыг буцаана. Сонгогчийн байдал нь порттой хамт энэ нук дээр хадгалагдана, `PowerOfTwo` болон `RoundRobin` нь тогтмол хугацаатай, `LeastLoaded` нь шугаман скан юм.
