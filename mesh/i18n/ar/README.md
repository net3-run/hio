[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

طبقة اتصال بين النوى في بيئة تشغيل hio، موجهة نحو بيئات متعددة النوى المشتركة في الذاكرة وبيئات التشغيل المرتبطة بالخيط. تحافظ على قناة أحادية الاتجاه ذات منتِج واحد ومستهلك واحد لكل زوج من النوى، وتدير بريدًا واردًا لكل نواة يمكن لمنتجين خارجيين الكتابة فيه بالتوازي، وتُناسق الاستيقاظ بين النوى عبر حافة نوم ثلاثية الحالات.

توفّر فوق القنوات والبريد الوارد نظامَي فرعين: `SockDispatcher` يوزّع المقابس غير المرتبطة المستلمة من جهة الاستماع على النوى حسب الحمولة؛ `SpawnHub` ينشئ البريد الوارد لكل نواة ويقسّمها إلى عامل وعميل، حيث يسلّم `SpawnClient::spawn_on` مستقبل `!Send` إلى النواة المحددة للتنفيذ. المساران لا ينقلان سوى الملكية ولا يشاركان حالة المهام.

## الميزات الأساسية

- مصفوفة SPSC أحادية الاتجاه ذات إسناد مؤجَّل: `MeshSpscMatrix::new(core_cnt, ring_cap)` يسند فقط `core_cnt²` رأسًا من نوع `CachePad<LazySpscRing<T>>`، ولا تُسند مصفوفات الخانات إلا عند أول كتابة. الأزواج الموجَّهة غير المتصلة والأقطار غير المستخدمة لا تشغل ذاكرة خانات. `CachePad` محاذاة على 128 بايت على x86_64 وaarch64، فلا تتنافس الأزواج الموجَّهة المتجاورة على أسطر الكاش. المصفوفة من نوع `!Sync`، ويقطّع `split` لكل نواة نقطة نهاية `CoreEndpoint` فريدة؛ النقطة النهائية `Send` لكنها `!Sync`، مما يضمن أن لكل حلقة خيطَ منتج واحد فقط وخيطَ مستهلك واحد فقط.
- بريد وارد MPSC غامر: يُسند `MpscInbox<T>` غلافًا من نوع `#[repr(C)]` لكل قيمة، يقع عقدة الترابط في الحقل صفر، لذا كل عملية إدراج تتضمن تخصيص تغليف واحد فقط و`swap` دون انتظار. عملية الإدراج تُزدِد عداد المعلق قبل نشر الترابط، فلا يفوت إعادة الفحص عبر حافة النوم أي عنصر قيد الترابط؛ طرف المستهلك يستخدم التراجع عند مواجهة `PopRes::Busy` في `try_pop` دون دوران فارغ. المنتج يكتب عبر `MpscPush<'_, T>`، والبريد الوارد نفسه يبقى `!Sync`، فتبقى قيد المستهلك الواحد صالحة.
- استيقاظ عبر حافة نوم ثلاثية الحالات: ينسّق `CoreWakeGate<R>` الجانبين بثلاث حالات: `CORE_RUNNING`، `CORE_SLEEPING`، `CORE_NOTIFIED`. المنتج ينشر الرسالة أولًا ثم ينفّذ `light_barrier` ثم يقرأ الحالة؛ الحافة الضيّقة الوحيدة `CORE_SLEEPING -> CORE_NOTIFIED` هي التي تستدعي `RemoteWake` للدخول إلى النظام الأساسي. المستهلك يستدعي `prepare_sleep` للدخول في حالة النوم، ينفّذ `heavy_barrier`، ثم يعيد فحص الطابور؛ لا يُسمح بالتعليق إلا إذا لم يكن هناك عمل فعلًا؛ بعد عودة التعليق يُستدعى `finish_sleep`. يحفظ `WakeMatrix<R>` لكل نواة بوابة مستقلة محاذاة على سطر كاش، يمكن بناؤها بشكل مستقل عبر `new` أو مشاركة `CoreState` المنفّذ عبر `new_with_state`.
- تنفيذ بعيد لمستقبل `!Send`: قيود `SpawnClient::spawn_on` هي `F: AsyncFnOnce() -> T + Send + 'static` و`T: Send + 'static`؛ بيئة الإغلاق والخرج تتطلبان عبور الخيوط، والمستقبل الذي يبنيه الإغلاق داخل النواة المستهدفة يمكن أن يكون `!Send`، ويمكنه حيازة `Rc` و`Cell` و`RefCell`. النواة المستهدفة تنفّذ الإغلاق بعد دخول الخيط إلى `CoreContext`، وتجدول المستقبل عبر `try_spawn_local`؛ التقبّض (panic) يُلتقط ويتحوّل إلى `MeshError::TaskPanicked`. النتيجة تُعاد عبر `RemoteJoinHandle<T>`، هذا المقبض مبني على خانة ذرّية أحادية القيمة، يمكن الانتظار به في النواة الأصلية أو نواة ثالثة أو منفّذ خارجي؛ التخلّص من المقبض يفكّ الانتظار فقط دون إلغاء المهمة.
- توزيع المقابس: يثبّت `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` عدد النوى، سعة الحلقة، مصفوفة الاستيقاظ، وسياسة الاختيار؛ يُسلّم `split` لكل نواة `SockCorePort` واحدًا، و`Arc<CoreLoadTable>` مشتركًا، و`Arc<WakeMatrix<R>>` مشتركًا. `CoreLoadTable` يحتفظ بـ`AtomicU32` محاذاة على سطر كاش لكل نواة؛ `SelectPolicy::PowerOfTwo` يقوم فقط بقراءتين مرنتين ويختار الهدف في وقت ثابت، `RoundRobin` يستخدم مؤشرًا خاصًا بالميناء، `LeastLoaded` مسح خطي. كل عملية توزيع تُحتلّ أولًا خانة حمولة الهدف عبر `OwnedConnGuard::acquire`؛ عند امتلاء الحلقة أو الإلغاء أو الإغلاق يُرجَع التخصيص تلقائيًا مع تدمير الغلاف. النواة المستهدفة تستلم `AdoptedSock<S>` عبر `try_recv_from` أو `drain_inbox`؛ عداد الحمولة يبقى طوال عمر المقبس، وبعد تحرير الحارس يُنقَص عداد هذه النواة بمقدار واحد، ويعود إلى الصفر عند عدم وجود اتصالات أخرى.

## هيكل الوحدات

- `src/lib.rs`: إعلانات الوحدات، إعادة تصدير جذر الحزمة، توثيق مستوى الحزمة، وقواعد lint العامة.
- `src/error.rs`: أغصان الفشل المختلفة لـ`MeshError` واسم البديل لـ`Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` ونقطة النهاية `CoreEndpoint` لكل نواة.
- `src/mpsc.rs`: `MpscInbox` ومقبض المنتج `MpscPush`.
- `src/wake.rs`: الحافة ثلاثية الحالات في `CoreWakeGate` و`WakeMatrix`.
- `src/spawn.rs`: `SpawnHub` و`SpawnClient` و`SpawnWorker` و`RemoteJoinHandle` وخانة العودة أحادية القيمة.
- `src/dispatch.rs`: `SockDispatcher` و`SockCorePort` و`SockDispatchSplit` و`SockEnvelope` و`AdoptedSock` و`CoreLoadTable` و`OwnedConnGuard` و`CoreSelector` و`SelectPolicy`.
- `examples/spawn_dispatch.rs`: عرض كامل للتنفيذ البعيد لمستقبل `!Send` وتوزيع المقابس حسب النواة.

## مثال على الاستخدام

المثال القابل للتنفيذ الكامل أدناه يتوافق مع `examples/spawn_dispatch.rs`:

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

## الخلفية التصميمية

يوجد نهجان شائعان للاتصال بين النوى: مشاركة طابور عام واحد، أو إنشاء قناة مستقلة لكل زوج من النوى. الطابور العام يتطلب التزامن العام، فكلما زادت النوى زاد التنافس؛ القنوات المستقلة تقيّد التنافس بين زوج واحد من النوى، لكن ذاكرة خانات `core_cnt²` حلقة قد تتجاوز حجم الاتصال الفعلي بكثير. يحافظ `hio_mesh` على خلوّ القنوات المستقلة من القفل، مع تأجيل إسناد الخانات حتى أول كتابة: التكلفة الثابتة تقتصر على `core_cnt²` رأس حلقة و`core_cnt` بوابة استيقاظ، أما التكلفة الفعلية فتتزايد مع الأزواج الموجَّهة النشطة. أزواج النوى الخاملة لا تُسند لها خانات ولا تُحدث تنافس أسطر كاش.

تصميم حافة النوم موجه لاختلاف التكلفة بين الجانبين. المنتج ينفّذ `light_barrier` واحدًا وقراءة حالة واحدة لكل رسالة، فلا تُستدعى أي نداء نظامي عند كون الهدف في حالة التشغيل أو مُبلَّغ؛ المستهلك ينفّذ `heavy_barrier` واحدًا لكل تعليق، ويستعمل إعادة فحص الطابور بعد دخول حالة النوم لسد نافذة الاستيقاظ الضائع. الرسائل الوحيدة التي تعبر فعليًا من `CORE_SLEEPING -> CORE_NOTIFIED` هي التي تستدعي الاستيقاظ الخلفي، لذا تبقى مسارات الإنتاجية العالية في حالة المستخدم، وتُدفع تكلفة النظام الأساسي فقط في مسارات الخمول. البوابات تُملأ مستقلّة سطر كاش لكل نواة، فلا يُبطِل إخطار منتج واحد حالة نوم النوى المجاورة.

يستخدم وضع المقبس اختيارًا عشوائيًا من مرتين: في كل مرة يُقرأ عداد مرن لنوعين من النوى ويُختار الأخف، دون حاجة لقفل عام أو لقطة ذرّية لجميع النوى. عدادات `CoreLoadTable` مستقلة بذاتها، والنتيجة ليست سوى تلميح للوضع وليس نقطة تزامن؛ الضمان الحقيقي للصحة يأتي من `OwnedConnGuard`، الذي يُرجع التخصيص مرة واحدة بدقة عند تدمير الغلاف في حالات امتلاء الحلقة أو الإلغاء أو الإغلاق. حالة المُختار تبقى مع الميناء في النواة المحلية، `PowerOfTwo` و`RoundRobin` في وقت ثابت، و`LeastLoaded` مسح خطي.
