# hio_mesh

طبقة الاتصال بين الأنوية في وقت تشغيل hio، مصمَّمة لتعدد الأنوية مع مشاركة الذاكرة وأوقات التشغيل المرتبطة بالخيط. تحافظ على قناة موجهة بمُنتِج واحد مُستهلك واحد لكل زوج من الأنوية، وصندوق وارد لكل نواة يمكن للمُنتِجين الخارجيين الكتابة فيه بالتوازي، وتنسّق الاستيقاظ بين الأنوية عبر حوافّ السبات.

تُوفّر ثلاثة أنظمة فرعية فوق القنوات والصناديق الواردية: `SockDispatcher` توزّع المقابس غير المرتبطة الواردة على جانب الاستماع عبر الأنوية حسب الحمل؛ `SpawnHub` ينشئ صناديق واردية لكل نواة ويقسمها إلى عامل وعميل، و`SpawnClient::spawn_on` يُسلِّم مُستقبَلاً `!Send` إلى النواة المحدَّدة للتنفيذ؛ `Sharded<T>` يملك نسخة من خدمة `!Send` على الخيط المخصَّص لكل نواة ويوفّر نقاط استدعاء بين الأنوية. جميع هذه المسارات تنقل الملكية فقط ولا تشاطر حالة المهام.

## الميزات الأساسية

- مصفوفة SPSC أحادية الاتجاه ذات إسناد مؤجَّل: `MeshSpscMatrix::new(core_cnt, ring_cap)` يسند فقط `core_cnt²` رأسًا من نوع `CachePad<LazySpscRing<T>>`، ولا تُسند مصفوفات الخانات إلا عند أول كتابة. الأزواج الموجَّهة غير المتصلة والأقطار غير المستخدمة لا تشغل ذاكرة خانات. `CachePad` محاذاة على 128 بايت على x86_64 وaarch64، فلا تتنافس الأزواج الموجَّهة المتجاورة على أسطر الكاش. المصفوفة من نوع `!Sync`، ويقطّع `split` لكل نواة نقطة نهاية `CoreEndpoint` فريدة؛ النقطة النهائية `Send` لكنها `!Sync`، مما يضمن أن لكل حلقة خيطَ منتج واحد فقط وخيطَ مستهلك واحد فقط.
- صندوق وارد MPSC مُقسَّم بدون تغليف: `MpscInbox<T>` يخزّن القيم مباشرة عبر `hio_queue::MpscSeg<T>`، بدون تخصيص قبل أول إدراج، وتدفّق مستقر يُعاد استخدامه على كتل 64 خانة مع احتفاظ بكتلتين احتياطيتين، فلا تُغلَّف كل رسالة في صندوق. الإدراج ينفّذ `pending_cnt.fetch_add(1, Release)` أولاً ثم يكتب القيمة، وإعادة فحص حافة السبات لن تفوّت عنصراً قيد النشر؛ `try_pop` ينفّذ `fetch_sub(1, AcqRel)` بعد الاستخراج، وينسحب بدلاً من الدوران عند مواجهة عنصر محجوز غير منشور، و`trim_spare` يمكنه إرجاع الكتل الاحتياطية. المُنتِجون يكتبون عبر `MpscPush<'_, T>`، والصندوق الواردي نفسه يبقى `!Sync`، فيبقى قيد المُستهلك الواحد قائماً.
- حافة سبات للاستيقاظ: `CoreWakeGate<R>` تنسّق الجانبَين بأربع حالات: `CORE_RUNNING` و`CORE_SLEEPING` و`CORE_PENDING` و`CORE_NOTIFIED`، وآلة الحالات تعيد استخدام `hio_queue::SleepGate`، وتُغلق نفس حافة ديكر مع المنفِّذ ومكوّنات hio الأخرى. المُنتِج ينشر الرسالة أولاً، ينفّذ `light_barrier` ثم يقرأ الحالة؛ فقط الحافة الضيّقة من `CORE_SLEEPING -> CORE_PENDING` تستدعي `RemoteWake` داخل النواة، ولا تُضبط `CORE_NOTIFIED` إلّا بعد قبول الخلفية. المُنتِج الذي يصطدم بـ`CORE_PENDING` ينتظر استقرار هذه المطالبة، ولن يُعامل مطالبة لم تُسلَّم على أنها مُبلَّغ؛ فشل الاستيقاظ يُرجع الحافة إلى `CORE_SLEEPING`، والمُنتِج التالي (أو إعادة المحاولة من المستدعي) يُعيد تهيئة الاستيقاظ. المُستهلك في `prepare_sleep` يدخل حالة السبات أولاً (هذه العملية تشمل تفريغ عازل الكتابة على مستوى العملية كاملاً)، ثم يعيد فحص الطابور، ولا يُسمح بالتعليق إلّا إذا لم يكن هناك عمل فعلاً؛ بعد عودة التعليق يُستدعى `finish_sleep`. `WakeMatrix<R>` يحافظ على بوابة محاذاة سطر كاش مستقلة لكل نواة، يمكن بناؤها بشكل مستقل عبر `new` أو مشاركة `CoreState` المنفِّذ عبر `new_with_state`.
- التنفيذ عن بعد لمُستقبَلات `!Send`: قيود `SpawnClient::spawn_on` هي `F: AsyncFnOnce() -> T + Send + 'static` و`T: Send + 'static`، بيئة الإغلاق والإخراج تحتاجان عبور الخيوط، والمُستقبَل المُحدَث داخل النواة الهدف يمكن أن يكون `!Send`، ويستطيع حَمْل `Rc` و`Cell` و`RefCell`. النواة الهدف تنفّذ الإغلاق بعد دخول الخيط إلى `CoreContext`، وتُجدوَل المُستقبَل عبر `try_spawn_local`؛ تُلتقط الهلوسة وتُحوَّل إلى `MeshError::TaskPanicked`. النتيجة تعود عبر `RemoteJoinHandle<T>`، هذه المسندة مبنية على قناة القيمة المفردة الخالية من القفل `hio_queue::Oneshot`، النواة الهدف تنشر النتيجة بدون قفل، ويمكن الانتظار على النواة الأصلية أو نواة ثالثة أو منفِّذ خارجي؛ إسقاط المسندة يُلغي الانتظار فقط ولا يُلغي المهمة.
- حاوية مُجزّأة متماثلة: `Sharded<T>` يبني نسخة من خدمة `!Send` على الخيط المخصَّص لكل نواة، `invoke_on` / `invoke_on_all` / `map_reduce` تُدعى بين الأنوية وتجمع النتائج، و`stop` يُفرّغ المهام أولاً ثم يستعيد واحدة تلو الأخرى. `invoke_on` يرسل استيقاظاً واحداً فقط: بعد إدراج المهمة في الطابور، مُوقظ الجذر الخاص بالجزء يعلِّم المُستقبَل الهدف ويوقظ الحلقة في آنٍ واحد؛ حلقة الجزء وإشارة التوقف تشاركان نفس خانة الاستيقاظ الخالية من القفل، وعند استبدال المُوقظ القديم تُربَط العلبة القديمة بسلسلة التقاعد وتُحرَّر عند تفكيك الخانة. `start_with_arg` يقبل حججاً لكل نواة، و`start_with_enter` يركِّب حارس دخول يعيش مع خيط العمل بعد تأسيس المُوَقِّd ويغطي `init` وجميع الاستدعاءات؛ `start_with_enter_tick` يجعل منفِّذ الجزء يتبع نبضة المؤقِّt في وقت تشغيل المستدعي.
- توزيع المقابس: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` يثبّت عدد الأنوية وسعة الحلقة ومصفوفة الاستيقاظ وسياسة الاختيار، و`split` يعطي كل نواة `SockCorePort` مشتركة مع `Arc<CoreLoadTable>` و`Arc<WakeMatrix<R>>`. `CoreLoadTable` يحوي `AtomicU32` محاذياً لسطر الكاش لكل نواة؛ `SelectPolicy::PowerOfTwo` ينجز قراءتين مسترخيتين فقط ويختار الهدف في زمن ثابت، و`RoundRobin` يستخدم مؤشّراً خاصاً بالميناء، و`LeastLoaded` يمسح خطياً؛ المصدر العشوائي هو `fastrand::Rng` والبذرة يعطيها المستدعي. كل عملية توزيع تستولي أولاً على خانة الحمل الهدف عبر `OwnedConnGuard::acquire`، وعند امتلاء الحلقة أو الإلغاء أو الإغلاق تُرجَع تلقائياً مع تفكيك المغلَّف. النواة الهدف تحصل على `AdoptedSock<S>` عبر `try_recv_from` أو `drain_inbox`، عدّاد الحمل يبقى ثابتاً طوال عمر المقبس، وتحرير الحارس يُنقص عدّاد تلك النواة وينعدم عند غياب أي اتصال آخر.

## توزيع الملفات

- `src/lib.rs`: إعلانات الوحدات، إعادة تصدير جذر الحزمة، توثيق مستوى الحزمة، وقواعد lint العامة.
- `src/error.rs`: أغصان الفشل المختلفة لـ`MeshError` واسم البديل لـ`Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` ونقطة النهاية `CoreEndpoint` لكل نواة.
- `src/mpsc.rs`: `MpscInbox` ومقبض المنتج `MpscPush`.
- `src/wake.rs`: حافة `CoreWakeGate` بأربع حالات و`WakeMatrix`.
- `src/spawn.rs`: `SpawnHub` و`SpawnClient` و`SpawnWorker` و`RemoteJoinHandle` المبني على `hio_queue::Oneshot`.
- `src/sharded.rs`: حاوية `Sharded<T>` المُجزّأة المتماثلة، والبدء بمرحلتين، ودورة حياة حارس الدخول.
- `src/dispatch.rs`: `SockDispatcher` و`SockCorePort` و`SockDispatchSplit` و`SockEnvelope` و`AdoptedSock` و`CoreLoadTable` و`OwnedConnGuard` و`CoreSelector` و`SelectPolicy`.
- `examples/spawn_dispatch.rs`: عرض كامل للتنفيذ البعيد لمستقبل `!Send` وتوزيع المقابس حسب النواة.

## الاستخدام والواجهة

المثال القابل للتنفيذ الكامل أدناه يتوافق مع `examples/spawn_dispatch.rs`:

```rust
// ! تشغيل مُستقبَل `!Send` على نواة عمل، وتوزيع المقابس بين أنوية mesh.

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

/// استقبال نواة عمل مُنجَدة عن بُعد.
const SPAWN_CORE: usize = 0;

/// عدد المقابس المُسلَّمة إلى المُوَزِّع.
const CONN_CNT: usize = 16;

/// عدد الأنوية التي يغطيها المُوَزِّع.
const CORE_CNT: usize = 3;

/// سعة الحلقة: كل مقيس موزَّع يتسع، ولا رجوع بسبب امتلاء الطابور.
const RING_CAP: usize = CONN_CNT;

/// ميزانية المهام والوظائف المعالَجة لكل جولة خيط عمل.
const BUDGET: usize = 32;

/// مقيس خطّي مُحاكى: غير `Copy`، لذا يُنقل أثناء التوزيع كوصف حقيقي.
struct MockUnboundSock {
  /// معرِّف فريد مكان وصفيّ الملف.
  fd_id: usize,
}

/// عنوان نظير حتمي مشتق من معرِّف المقبس.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// مسندة استيقاظ مدعومة بقناة غير محدودة.
///
/// الاستيقاظات الصادرة بين إعادة فحص السبات والتعليق تبقى في الطابور، لذا
/// خيط العمل لن يسدّ على إشعار حدث بالفعل.
#[derive(Clone)]
struct ParkWake {
  /// إيقاظ خيط عمل معلّق.
  tx: Sender<()>,
}

impl ParkWake {
  /// إنشاء الطرف المستقبِل الذي يملكه خيط العمل والمسندة المقابلة.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// إنشاء مسندة لنواة لا تعلَّق أبداً.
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

/// مُوقِّt مهمة محلية يحرّر خيطاً منتظراً من التعليق.
struct ThreadWake {
  /// خيط مسدود في `block_on`.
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

/// دفع `fut` حتى الاكتمال على الخيط المستدعي.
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

/// تفريغ المهام المُنجَدة والمهام المحلية لنواة واحدة حتى ضبط `stop`.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` يشغّل الوظائف في الطابور أولاً، ثم تحت الحاجز الكامل لبوابة السبات
    // يعيد فحص الصندوق الواردي والطابور المحلي، ثم يسمح بالتعليق.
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

/// تشغيل مُستقبَل `!Send` على `SPAWN_CORE` والانتظار للنتيجة.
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
    // متغيَّران محليَّان `Rc<Cell>` يجعلان هذا المُستقبَل `!Send`؛ كلاهما
    // يُخلق ويُستخدم فقط على نواة العمل، لا على الخيط المستدعي أبداً.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  /// تحرير خيط العمل المعلَّق، لتلاحظ حلقة التوقف.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// توزيع مقابس محاكاة باختيار عشوائي تربيعي، والتحقق من تحرير الحمل.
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

  // النواة 0 تعمل كمَنح: كل مقيس
  // يُختار بسياسة عشوائية تربيعية، ويُمرَّر عبر حلقة النواة الهدف الموجهة.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // كل ميناء يفرّغ المقابس المرسلة إلى نواته.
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

  // إسقاط المقابس المُتَبَنّية يحرّر جميع الحُرَّاس ويصفِّر جدول الحمل.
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

للاتصال بين الأنوية طريقتان شائعتان: مشاركة طابور شامل، أو إنشاء قناة مستقلة لكل زوج من الأنوية. الطابور الشامل يحتاج مزامنة شاملة، وكلما زادت الأنوية اشتدّ التنازع؛ القنوات المستقلة تحصر التنازع بين زوج من الأنوية، لكن ذاخانه خانات `core_cnt²` حلقة قد تتجاوز حجم الاتصال الفعلي بكثير. `hio_mesh` يحتفظ بخاصية عدم القفل للقنوات المستقلة مع تأجيل تخصيص الخانات إلى أول كتابة: التكلفة الثابتة هي فقط `core_cnt²` رأس حلقة و`core_cnt` بوابة استيقاظ، والتكلفة الفعلية تنمو مع الأزواج الموجهة النشطة. أزواج الأنوية الخاملة لا تخصّص خانات ولا تُحدِث تنازع سطور كاش.

تصميم حافة السبات يستهدف عدم تماثل التكلفة بين الجانبَين. المُنتِج على كل رسالة ينفّذ `light_barrier` واحد وقراءة حالة واحدة، الهدف في `CORE_RUNNING` أو `CORE_NOTIFIED` لا يستدعي نداءً نظامياً؛ المُستهلك عند كل تعليق ينفّذ `heavy_barrier` واحد فقط، وإعادة فحص الطابور بعد الدخول في حالة السبات تُغلق نافذة فقدان الاستيقاظ. فقط المُنتِج الذي يطالب من `CORE_SLEEPING` إلى `CORE_PENDING` يستدعي استيقاظ الخلفية، ولا تُنشر `CORE_NOTIFIED` إلّا بعد قبول الخلفية؛ الفشل يُرجع إلى `CORE_SLEEPING` وإشعارات المُنتِجين اللاحقين تُعيد تهيئة هذا الاستيقاظ. المُنتِج الذي يصطدم بمطالبة `CORE_PENDING` قيد التنفيذ ينتظر استقرارها قبل الحسم، فلا تُعامل حافة «مطالبة لم تُسلَّم أبداً» على أنها مُبلَّغ. البوابات معزولة بسطر كاش مستقل لكل نواة، إشعار مُنتِج واحد لا يُبطل حالة سبات النواة المجاورة.

يستخدم وضع المقبس اختيارًا عشوائيًا من مرتين: في كل مرة يُقرأ عداد مرن لنوعين من النوى ويُختار الأخف، دون حاجة لقفل عام أو لقطة ذرّية لجميع النوى. عدادات `CoreLoadTable` مستقلة بذاتها، والنتيجة ليست سوى تلميح للوضع وليس نقطة تزامن؛ الضمان الحقيقي للصحة يأتي من `OwnedConnGuard`، الذي يُرجع التخصيص مرة واحدة بدقة عند تدمير الغلاف في حالات امتلاء الحلقة أو الإلغاء أو الإغلاق. حالة المُختار تبقى مع الميناء في النواة المحلية، `PowerOfTwo` و`RoundRobin` في وقت ثابت، و`LeastLoaded` مسح خطي.
