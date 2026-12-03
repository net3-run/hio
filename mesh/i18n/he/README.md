# hio_mesh

שכבת התקשורת בין ליבות של זמן הריצה hio, המיועדת למערכות רב־ליבתיות עם זיכרון משותף ולזמני ריצה עם קשירת שרשורים. היא מנהלת ערוץ מכוון עם יצרן יחיד וצרכן יחיד לכל זוג ליבות, תיבת דואר נכנס לכל ליבה שאליה יצרנים חיצוניים יכולים לכתוב במקביל, ומתאמת התעוררויות בין ליבות באמצעות מעברי שינה.

מעל הערוצים ותיבות הדואר הנכנס מוצעים שלושה תתי־מערכות: `SockDispatcher` מפזר בין הליבות, לפי העומס, שקעים לא מאוגדים שהתקבלו בצד המאזין; `SpawnHub` יוצר תיבת דואר נכנס לכל ליבה ומפצל אותה ל־worker ול־client, ו־`SpawnClient::spawn_on` שולח future מסוג `!Send` לביצוע בליבה שצוינה; `Sharded<T>` מחזיק עבור כל ליבה מופע שירות מסוג `!Send` בשרשור ייעודי, ומספק נקודת כניסה לקריאות בין ליבות. נתיבים אלה מעבירים בעלות בלבד ואינם חולקים מצב משימה.

## תכונות מרכזיות

- מטריצת SPSC חד-כיוונית בהקצאה עצלנית: `MeshSpscMatrix::new(core_cnt, ring_cap)` מקצה רק `core_cnt²` ראשים של `CachePad<LazySpscRing<T>>`, ומערך הצלעות מקווצה רק בכתיבה הראשונה. זוגות כיווניים ללא תקשורת ומאפים בלתי-מנוצלים אינם תופסים זיכרון צלעות. `CachePad` מיושר ל-128 בתים ב-x86_64 ו-aarch64, כך שזוגות כיווניים צמודים אינם מתחרים על שורות מטמון. המטריצה `!Sync`, `split` מנתק לכל ליבה `CoreEndpoint` יחיד; הקצוות `Send` אך `!Sync`, ודואג לכך שלכל טבעת יש יצרן חוט יחיד וצרכן חוט יחיד.
- תיבת דואר נכנס מקוטעת מסוג MPSC ללא Box: `MpscInbox<T>` שומר ערכים ישירות ב־`hio_queue::MpscSeg<T>`, אינו מקצה זיכרון לפני הכנסת הערך הראשון לתור, ובזרימה יציבה עושה שימוש חוזר במקטעים של 64 משבצות ושומר שני מקטעי רזרבה, ללא עטיפת כל הודעה ב־Box. ההכנסה לתור מבצעת תחילה `pending_cnt.fetch_add(1, Release)` ורק לאחר מכן כותבת את הערך, כך שהבדיקה החוזרת במעבר השינה לא מפספסת רכיבים שנמצאים בתהליך פרסום; `try_pop` מבצע `fetch_sub(1, AcqRel)` לאחר ההוצאה, וכאשר הוא נתקל ברכיב שמקומו נשמר אך טרם פורסם, הוא מבצע backoff במקום spinning. `trim_spare` יכול להחזיר את מקטעי הרזרבה. היצרנים כותבים באמצעות `MpscPush<'_, T>`, תיבת הדואר עצמה נשארת `!Sync`, ואילוץ הצרכן היחיד נשמר.
- התעוררות במעבר שינה: `CoreWakeGate<R>` מתאם בין שני הצדדים באמצעות ארבעת המצבים `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING` ו־`CORE_NOTIFIED`. מכונת המצבים עושה שימוש חוזר ב־`hio_queue::SleepGate` וסוגרת את אותו מעבר Dekker יחד עם המבצע ושאר רכיבי hio. היצרן מפרסם תחילה את ההודעה, מבצע `light_barrier` ורק אז קורא את המצב; רק המעבר הצר `CORE_SLEEPING -> CORE_PENDING` מפעיל את `RemoteWake` ונכנס לליבת מערכת ההפעלה, ורק לאחר שהקצה האחורי מאשר את הבקשה מוגדר `CORE_NOTIFIED`. יצרן שנתקל ב־`CORE_PENDING` ממתין להשלמת התפיסה הנוכחית ואינו מתייחס לתפיסה שטרם נמסרה כאל התראה שהתקבלה; אם ההתעוררות נכשלת, המעבר מוחזר ל־`CORE_SLEEPING`, והיצרן הבא (או ניסיון חוזר של הקורא) ייזם שוב את ההתעוררות. `prepare_sleep` של הצרכן נכנס תחילה למצב שינה (פעולה הכוללת ריקון של חוצצי הכתיבה של כל התהליך), בודק שוב את התור, ומאפשר השהיה רק אם אין באמת עבודה; לאחר החזרה מההשהיה הוא קורא ל־`finish_sleep`. `WakeMatrix<R>` שומר לכל ליבה שער עצמאי המיושר לשורת מטמון. אפשר ליצור מצב עצמאי באמצעות `new`, או לחלוק את `CoreState` של המבצע באמצעות `new_with_state`.
- ביצוע מרוחק של future מסוג `!Send`: האילוצים של `SpawnClient::spawn_on` הם `F: AsyncFnOnce() -> T + Send + 'static` ו־`T: Send + 'static`, משום שסביבת הסגירה והפלט צריכים לעבור בין שרשורים, אך ה־future שהסגירה בונה בתוך ליבת היעד יכול להיות `!Send` ולהחזיק `Rc`, `Cell` ו־`RefCell`. ליבת היעד מבצעת את הסגירה לאחר שהשרשור נכנס ל־`CoreContext`, ומתזמנת את ה־future באמצעות `try_spawn_local`; panic נתפס ומומר ל־`MeshError::TaskPanicked`. התוצאה מוחזרת באמצעות `RemoteJoinHandle<T>`, ידית המבוססת על ערוץ חד־ערכי נטול נעילות מסוג `hio_queue::Oneshot`. ליבת היעד מפרסמת את התוצאה ללא נעילה, ואפשר להמתין לה בליבה המקורית, בליבה שלישית או במבצע חיצוני; השמטת הידית מנתקת את ההמתנה בלבד ואינה מבטלת את המשימה.
- מיכל רסיסים סימטרי: `Sharded<T>` בונה עבור כל ליבה מופע שירות מסוג `!Send` בשרשור ייעודי. `invoke_on` / `invoke_on_all` / `map_reduce` מבצעים קריאות בין ליבות ומאגדים את התוצאות, ואילו `stop` מרוקן תחילה את המשימות ולאחר מכן מ reclame את הרסיסים אחד־אחד. `invoke_on` שולח התעוררות אחת בלבד: לאחר שהמשימה נכנסת לתור, ה־waker השורש של הרסיס עצמו מסמן את ה־Future המטרה ומעיר את הלולאה במקביל; לולאת הרסיס ואות העצירה חולקים אותה משבצת התעוררות נטולת נעילות. בעת החלפת waker ישן, ה־Box הישן רק מצורף לרשימת הפרישה, ומשוחרר כאשר המשבצת מושמדת. `start_with_arg` מקבל פרמטר לכל ליבה; `start_with_enter` מתקין, לאחר הקמת הדרייבר, שומר כניסה החי יחד עם שרשור העובד עד ליציאתו ומכסה את `init` ואת כל הקריאות; `start_with_enter_tick` גורם למבצע הרסיס להשתמש בטיק הטיימר של זמן הריצה של הקורא.
- פיזור שקעים: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` קובע את מספר הליבות, קיבולת הטבעת, מטריצת ההתעוררות ומדיניות הבחירה. `split` מספק `SockCorePort` אחד לכל ליבה, וכן `Arc<CoreLoadTable>` ו־`Arc<WakeMatrix<R>>` משותפים. `CoreLoadTable` מחזיק לכל ליבה `AtomicU32` המיושר לשורת מטמון; `SelectPolicy::PowerOfTwo` מבצע שתי קריאות relaxed בלבד ובוחר יעד בזמן קבוע, `RoundRobin` משתמש בסמן פרטי ליציאה, ו־`LeastLoaded` סורק באופן ליניארי. מקור האקראיות הוא `fastrand::Rng`, והזרע ניתן על ידי הקורא. בכל פיזור, `OwnedConnGuard::acquire` תופס תחילה משבצת עומס ביעד; אם הטבעת מלאה, או במקרה של ביטול או סגירה, הפעולה מוחזרת לאחור אוטומטית עם השמדת המעטפת. ליבת היעד מקבלת `AdoptedSock<S>` באמצעות `try_recv_from` או `drain_inbox`. מונה העומס נשמר כל עוד השקע פעיל; עם שחרור השומר מונה הליבה קטן באחד, ומתאפס אם אין חיבורים נוספים.

## מבנה הקבצים

- `src/lib.rs`: הצהרות מודולים, ייצוא מחדש מרמת ה-crate, תיעוד ברמת ה-crate ואילוצי lint גלובליים.
- `src/error.rs`: ענפי הכישלון השונים של `MeshError` וציון הערך `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` וקצה לכל ליבה `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` וידית יצרן `MpscPush`.
- `src/wake.rs`: מעבר ארבעת המצבים של `CoreWakeGate` ו־`WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` ו־`RemoteJoinHandle` המבוסס על `hio_queue::Oneshot`.
- `src/sharded.rs`: מיכל הרסיסים הסימטרי `Sharded<T>`, הפעלה דו־שלבית ומחזור החיים של שומר הכניסה.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ו-`SelectPolicy`.
- `examples/spawn_dispatch.rs`: הדגמה מלאה של הרצה מרוחקת של future `!Send` ושל שיבוצ סקיזים לפי ליבה.

## שימוש וממשקים

להלן דוגמה מלאה וניתנת להרצה המתאימה ל-`examples/spawn_dispatch.rs`:

```rust
//! הרצת future מסוג `!Send` בליבות עובדות ופיזור שקעים בין ליבות ה־mesh.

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

/// ליבה עובדת המקבלת משימות שהופעלו מרחוק.
const SPAWN_CORE: usize = 0;

/// מספר השקעים המועברים למפזר.
const CONN_CNT: usize = 16;

/// מספר הליבות שהמפזר מכסה.
const CORE_CNT: usize = 3;

/// קיבולת הטבעת: יש מקום לכל שקע שמפוזר, ולכן לא מתבצעת החזרה לאחור עקב תור מלא.
const RING_CAP: usize = CONN_CNT;

/// תקציב העבודות והמשימות ששרשור העובד מעבד בכל סיבוב.
const BUDGET: usize = 32;

/// שקע ליניארי מדומה: אינו `Copy`, ולכן הוא מועבר בפיזור באותו אופן שבו מועבר מתאר קובץ אמיתי.
struct MockUnboundSock {
  /// מזהה ייחודי המשמש במקום מתאר קובץ.
  fd_id: usize,
}

/// כתובת צד עמית דטרמיניסטית הנגזרת ממזהה השקע.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// ידית התעוררות המגובה בערוץ בלתי חסום.
///
/// התעוררות הנשלחת בין הבדיקה החוזרת לפני שינה לבין ההשהיה נשארת בתור, ולכן
/// שרשור העובד לא ייחסם לאחר שהתראה כבר התרחשה.
#[derive(Clone)]
struct ParkWake {
  /// העברת שרשור עובד מושהה למצב פעיל.
  tx: Sender<()>,
}

impl ParkWake {
  /// יצירת קצה הקליטה שמוחזק בשרשור העובד והידית המתאימה לו.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// יצירת ידית עבור ליבה שלא נכנסת להשהיה לעולם.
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

/// waker של משימה מקומית המוציא מהשהיה את השרשור הממתין.
struct ThreadWake {
  /// השרשור החסום בתוך `block_on`.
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

/// הפעלת `fut` בשרשור הקורא עד להשלמתו.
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

/// ריקון עבודות שהופעלו ומשימות מקומיות עבור ליבה אחת, עד שהדגל `stop` מוגדר.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` מריץ תחילה עבודות שממתינות בתור, ולאחר מכן, תחת המחסום המלא של שער השינה,
    // בודק שוב את תיבת הדואר הנכנס ואת התורים המקומיים, ורק אז מאפשר השהיה.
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

/// הרצת future מסוג `!Send` ב־`SPAWN_CORE` והמתנה לתוצאה.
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
    // שני משתנים מקומיים מסוג `Rc<Cell>` הופכים את ה־future הזה ל־`!Send`; שניהם נוצרים
    // ומשמשים רק בליבה העובדת, ולעולם לא בשרשור הקורא.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // שחרור שרשור העובד המושהה כדי שהלולאה שלו תזהה את דגל העצירה.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// פיזור שקעים מדומים באמצעות בחירה אקראית של שתי אפשרויות ובדיקת שחרור העומס.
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

  // ליבה 0 משמשת כמקבלת: כל שקע נבחר על ידי מדיניות הבחירה האקראית
  // משתי האפשרויות ומועבר דרך הטבעת המכוונת של ליבת היעד.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // כל יציאה מרוקנת את השקעים שנשלחו לליבה שלה.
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

  // השמטת השקעים שהתקבלו משחררת את כל השומרים ומאפסת את טבלת העומסים.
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

ישנן שתי גישות נפוצות לתקשורת בין ליבות: שיתוף תור גלובלי אחד, או הקמת ערוץ עצמאי לכל זוג ליבות. תור משותף דורש סנכרון גלובלי, והתחרות עליו גוברת ככל שמספר הליבות עולה; ערוצים עצמאיים מגבילים את התחרות לזוג ליבות אחד, אך זיכרון המשבצות של `core_cnt²` טבעות עשוי לעלות בהרבה על נפח התקשורת בפועל. `hio_mesh` שומר על אופיים נטול הנעילות של הערוצים העצמאיים, ובמקביל דוחה את הקצאת המשבצות לכתיבה הראשונה: העלות הקבועה היא רק `core_cnt²` ראשי טבעות ו־`core_cnt` שערי התעוררות, והעלות בפועל גדלה עם מספר הזוגות המכוונים הפעילים. זוגות ליבות פנויים לא מקצים משבצות ולא יוצרים תחרות על שורות מטמון.

תכנון מעבר השינה מביא בחשבון את אי־הסימטריה בעלויות של שני הצדדים. היצרן מבצע עבור כל הודעה `light_barrier` אחד וקריאת מצב אחת בלבד; יעד הנמצא ב־`CORE_RUNNING` או ב־`CORE_NOTIFIED` אינו מפעיל קריאת מערכת. הצרכן מבצע `heavy_barrier` אחד בלבד בכל השהיה, וסוגר את חלון אובדן ההתעוררויות באמצעות בדיקה חוזרת של התור לאחר הכניסה למצב שינה. רק יצרן שתופס את המעבר מ־`CORE_SLEEPING` ל־`CORE_PENDING` קורא להתעוררות של הקצה האחורי, ו־`CORE_NOTIFIED` מתפרסם רק לאחר שהקצה האחורי מאשר; במקרה של כשל המצב חוזר ל־`CORE_SLEEPING`, והתראה מיצרן מאוחר יותר תיזום מחדש את ההתעוררות. יצרן הנתקל בתפיסה בתהליך במצב `CORE_PENDING` ממתין להשלמתה לפני שהוא מחליט, ולכן לא ייתכן מעבר שבו מצב של «נתפס אך מעולם לא נמסר» נחשב בטעות להתראה שהתקבלה. השערים של כל ליבה מרופדים בנפרד לשורות מטמון, כך שהתראה של יצרן אחד לא תפסל במטמון את מצב השינה של ליבות סמוכות.

המיקום של סקיזים משתמש בבחירה אקראית דו-ערכית: בכל פעם קוראים רק את ספירות הרפוי של שתי ליבות ובוחרים בקלה מהן, ללא נעיל גלובלי וללא צורך בצילום אטומי של כל הליבות. המצבירים ב-`CoreLoadTable` עצמאיים זה מזה, ותוצאת הבחירה היא רק רמז מיקום ולא נקודת סינכרון; הנכונות האמיתית מובטחת על-ידי `OwnedConnGuard`, שביטבעת מלאה, ביטול או סגירה מבצע הפחתה מדויקה של תפוסה בפירוק המעטפת. מצב הבוחר נשאר עם המתק בליבה המקומית, `PowerOfTwo` ו-`RoundRobin` בזמן קבוע, `LeastLoaded` בסריקה ליניארית.
