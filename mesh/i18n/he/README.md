[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

שכבת התקשורת הבין-ליבית של רנטיימ hio, המיועדת לרנטיימ רב-ליבי בזיכרון משותף עם קישור חוטים. היא מנהלת לכל זוג ליבות ערוץ חד-כיווני של יצרן יחיד-צרכן יחיד (SPSC), תיבת מגירה לכל ליבה שבה יצרנים חיצוניים יכולים לכתוב במקביל, ומשתמשת בשפת תרדמה של שלושה מצבים לסינכרון ההערות הבין-ליביות.

מעל הערוצים ותיבות המגירה מספקת שני תת-מערכות: `SockDispatcher` מפזר סקיזים ללא קישור שהתקבלו בצד האזנה בין הליבות על-פי עומס; `SpawnHub` מקים תיבות מגירה לכל ליבה ומפצל ל-worker ו- client, `SpawnClient::spawn_on` שולח future של `!Send` להרצה בליבה שנקבעה. שתי הדימויות עוירות רק בעלות, בלי שיתוף מצב משימה.

## תכונות מרכזיות

- מטריצת SPSC חד-כיוונית בהקצאה עצלנית: `MeshSpscMatrix::new(core_cnt, ring_cap)` מקצה רק `core_cnt²` ראשים של `CachePad<LazySpscRing<T>>`, ומערך הצלעות מקווצה רק בכתיבה הראשונה. זוגות כיווניים ללא תקשורת ומאפים בלתי-מנוצלים אינם תופסים זיכרון צלעות. `CachePad` מיושר ל-128 בתים ב-x86_64 ו-aarch64, כך שזוגות כיווניים צמודים אינם מתחרים על שורות מטמון. המטריצה `!Sync`, `split` מנתק לכל ליבה `CoreEndpoint` יחיד; הקצוות `Send` אך `!Sync`, ודואג לכך שלכל טבעת יש יצרן חוט יחיד וצרכן חוט יחיד.
- תיבת מגירה MPSC פולשנית: `MpscInbox<T>` מקצה מעטפת `#[repr(C)]` לכל ערך, צומת הקישור נמצא בשדה אפס, ולכן התצוררת כוללת הקצאת אריזה אחת בלבד ו-`swap` ללא לחץ אחד. ההתצוררת משחררת את ספירת ההמתנה לפני הפרסום של הקישור, כך שבדיקה חוזרת בשפת תרדמה אינה מפסידה רכיב הנמצא בקישור; `try_pop` בצד הצריכה משתמש באי-הליכה (backoff) בפגוש `PopRes::Busy`, בלי סיבוב ריק. היצרן כותב דרך `MpscPush<'_, T>`, תיבת המגירה עצמה נשמרת `!Sync`, והאי-החלת צרכן יחיד נשמרת.
- הערות שפת תרדמה של שלושה מצבים: `CoreWakeGate<R>` מסינכרן את שני הצדדים באמצעות שלושת המצבים `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. היצרן תחילה מפרסם הודעה, ומבצע `light_barrier` לפני קריאת המצב; רק השפה הצרה `CORE_SLEEPING -> CORE_NOTIFIED` מעוררת את `RemoteWake` והיכנסות לליבה. הצרכן `prepare_sleep` תחילה נכנס למצב תרדמה, מבצע `heavy_barrier`, ואז בודק מחדש את התור; רק אם באמת אין עבודה, ההשהיה מותרת; לאחר חזרה מההשהיה נקרא `finish_sleep`. `WakeMatrix<R>` שומר לכל ליבה שער עצמאי מיושר לשורת מטמון, ניתן להקמה עצמאית דרך `new` או שיתוף `CoreState` של הרנטיימר דרך `new_with_state`.
- הרצה מרוחקת של future `!Send`: אילוצי `SpawnClient::spawn_on` הם `F: AsyncFnOnce() -> T + Send + 'static` ו-`T: Send + 'static`, סביבת הקפסה והפלט נדרשים לחצות חוטים, וה-future שנוצר בתוך הקפסה בליבת היעד יכול להיות `!Send`, ומאפשר אחזקת `Rc`, `Cell`, `RefCell`. הליבה היעד מריצה את הקפסה לאחר שהחוט נכנס ל-`CoreContext`, ומתזמנת את ה-future עם `try_spawn_local`; panic נתפס ומומר ל-`MeshError::TaskPanicked`. התוצאה חוזרת דרך `RemoteJoinHandle<T>`, ידית המבוססת על צלע אטומית של ערך יחיד, ניתן לחכות בה בליבה המקורית, בליבה שלישית, או ברנטיימר חיצוני; ביטול הידית מפסיק את ההמתנה בלבד, ללא ביטול המשימה.
- שיבוצ סקיזים: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` קובע מספר ליבות, קיבולת טבעת, מטריצת הערות ואסטרטגיית בחירה; `split` מספק לכל ליבה `SockCorePort` אחד, `Arc<CoreLoadTable>` משותף ו-`Arc<WakeMatrix<R>>`. `CoreLoadTable` מכיל `AtomicU32` מיושר לשורת מטמון לכל ליבה; `SelectPolicy::PowerOfTwo` מבצע שתי קריאות רפויות בלבד ובחור יעד בזמן קבוע, `RoundRobin` משתמש במחוון פרטי למתק, `LeastLoaded` עושה סריקה ליניארית. כל שיבוצ תחילה תופס את צלע העומס של היעד דרך `OwnedConnGuard::acquire`; בטיבעת מלאה, ביטול או סגירה - ההפחתה מתבצעת אוטומטית בפירוק המעטפת. הליבה היעד מקבלת `AdoptedSock<S>` דרך `try_recv_from` או `drain_inbox`; ספירת העומס נשמרת בזמן חייו של הסקית, המשמר המשתחרר מקזז את ספירת הליבה ב-1, וחוזר לאפס כאשר אין חיבורים נוספים.

## מבנה מודולרי

- `src/lib.rs`: הצהרות מודולים, ייצוא מחדש מרמת ה-crate, תיעוד ברמת ה-crate ואילוצי lint גלובליים.
- `src/error.rs`: ענפי הכישלון השונים של `MeshError` וציון הערך `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` וקצה לכל ליבה `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` וידית יצרן `MpscPush`.
- `src/wake.rs`: שפת תרדמה של שלושה מצבים של `CoreWakeGate` ו-`WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` וצלע החזרה של ערך יחיד.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ו-`SelectPolicy`.
- `examples/spawn_dispatch.rs`: הדגמה מלאה של הרצה מרוחקת של future `!Send` ושל שיבוצ סקיזים לפי ליבה.

## דוגמת שימוש

להלן דוגמה מלאה וניתנת להרצה המתאימה ל-`examples/spawn_dispatch.rs`:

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

## רקע תכנוני

לתקשורת בין-ליבית קיימות שתי גישות נפוצות: שיתוף תור גלובלי אחד, או יצירת ערוץ נפרד לכל זוג ליבות. תור משותף דורש סינכרון גלובלי, וככל שיש יותר ליבות העימות מחמיר; ערוצים נפרדים מגבילים את העימות לזוג ליבות בודד, אך זיכרון הצלעות של `core_cnt²` טבעות עלול להישאר רחוק מעבר לכמות התקשורת בפועל. `hio_mesh` שומר על תכונה ללא-נעיל של ערוצים נפרדים, ובמקביל דוחה את הקצאת הצלעות לכתיבה הראשונה: העלות הקבועה כוללת רק `core_cnt²` ראשי טבעת ו-`core_cnt` שערי הערות, והעלות האמיתית גדלה עם הזוגות הכיווניים הפעילים. זוגות ליבות פנויים לא מקצים צלעות ולא מייצרים עימות שורות מטמון.

תכנון שפת התרדמה נועד להתמודד עם א-הסמטריה בעלויות בין שני הצדדים. היצרן מבצע לכל הודעה `light_barrier` אחד וקריאת מצב אחת בלבד; ליבה פעילה או שהותרעה לא מגבית קריאת מערכת. הצרכן מבצע לכל השהיה `heavy_barrier` אחד, ומשתמש בבדיקה חוזרת של התור לאחר כניסה למצב תרדמה כדי לסגור את חלון ההפסד של הערות. רק הודעה שעוברת בפועל את `CORE_SLEEPING -> CORE_NOTIFIED` מעוררת את ההערה ברקע, ולכן נתיב התזרים הגבוה נשאר במרחב המשתמש, ורק נתיב השביות משלם את מחיר ליבת המערכת. השערים ממופים לשורות מטמון נפרדות לכל ליבה, כך שהתרעה מיצרן אחד אינה מבטלת את מצב התרדמה של ליבה סמוכה.

המיקום של סקיזים משתמש בבחירה אקראית דו-ערכית: בכל פעם קוראים רק את ספירות הרפוי של שתי ליבות ובוחרים בקלה מהן, ללא נעיל גלובלי וללא צורך בצילום אטומי של כל הליבות. המצבירים ב-`CoreLoadTable` עצמאיים זה מזה, ותוצאת הבחירה היא רק רמז מיקום ולא נקודת סינכרון; הנכונות האמיתית מובטחת על-ידי `OwnedConnGuard`, שביטבעת מלאה, ביטול או סגירה מבצע הפחתה מדויקה של תפוסה בפירוק המעטפת. מצב הבוחר נשאר עם המתק בליבה המקומית, `PowerOfTwo` ו-`RoundRobin` בזמן קבוע, `LeastLoaded` בסריקה ליניארית.
