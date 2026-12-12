[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

שכבת היסוד לזיכרון נמוך של hio, המספקת ללולאת אירועים על ליבה יחידה שלוש יחידות מבנה: רשימת המתנה פולשנית, שידים in-flight מנוהלים בעמודות, וטבלה הממירה את מצב המוכנות של הדסקריפטורים.

קריאות מערכת מסוג "גמר" מחזיקות את המטעי ומבני הפלטפורמה עד לחזרתן, אך המטלה עלולה להיבטל קודם; המתזמן חייב גם לרוקן את המעירים בסדר FIFO, ולהשאיר בצד המשתמש את אירועי ה־edge שמדווחת הליבה רק פעם אחת. כל שלוש יחידות המבנה שייכות לליבה בודדת בלבד ואינן משתפות דרכים.

## מאפיינים מרכזיים

- רשימת המתנה הפולשנית: `LinkNode` תופסת 16 בתים, ממוקמת באמצעות מצבי מוב/סוף והיסט קבוע; הרשימה אינה מחזיקה פריטים, `DrainGuard` מממש ריקון FIFO ב־safe לשימוש חוזר בעזרת sentinel, וה־callback יכול להמשיך להוסיף פריטים אחר ה־sentinel.
- שידים in-flight: `InFlightSlot` הוא בדיוק 64 בתים, `SlotCtx` נמצא בהיסט 0, ומבנה השכפול של הפלטפורמה יכול להעביר את כתובת השיד ישירות לליבה.
- מטען יתום: בעת ביטול, מטען בגודל של 24 בתים או פחות ובכיול של 8 בתים או פחות נשמר inline, והשאר נאָגָס; שני הסוגים משוחררים רק עם הגירת הגמור, וההרס נותר על הליבה הביתית.
- לוח עמודות: כל עמודה 4KB, מכילת 64 שידים, שתי רמות של `u64` bitmaps, כל אחת משתמשת ב־`trailing_zeros` פעם אחת להזמנת עמודה ריקה ושיד ריק.
- איסוף מותאם: `PagedSlab::reclaim_idle` מעריך את מספר השידים הפעילים באמצעות EWMA שלם, ומשחררת רק עמודות ש־mask שלהן מלא.
- מניעת ABA: הדור המקסימלי של עמודות שנאספו מעלה את `gen_floor` המונוטוני, עמודות חדשות מתחילות מדור גבוה יותר, וגמרים מאוחרים אינם פוגים שידים ממוחזרים.
- מטמון מוכנות: `ReadySlot` אינו עולה על 48 בתים, שומר `ReadyMask`, מספר הבתים הקריא, ומעירי צד הקריאה וצד הכתיבה; איסוף מקטעים דורש גם כן שהכל השידים ריקים.
- בדיקת הישרדות בהשוואה בודדת: השיד שם את הדור כמות שהוא ב־32 הבתים התחתונים של מיל 64־ביתי, הבית העליון שמור כ־flag לריק; מפתח שעולה על `GEN_MAX` נדחה מראש, השוואה אחת קובעת הישרדות, שידים ריקים, שידים מתואמים ורישומים ריקים בקטלוג אינם תואמים לאף מפתח, אירועים מאוחרים ומפתחות מזויפים אינם חודרים.
- מטמון השיד האחרון: השיד האחרון שהוגר או שוחרר, יחד עם הכתובת והמפתח, נותר בטבלה; הרישום והביטול שלו אינם קוראים את הקטלוג ולא נוגעים ב־bitmap; סגירת חיבור פוגעת בדיוק בשורת המטמון שהוחממה בזמן קליטת החיבור.
- ללא תלויות חיצוניות: משתמש רק בספריית הבסיס ובבדיקות layout של `hio_trait`, אינו מציג locks, סוגים אטומיים או סוגים משותפים בין־ליבות.
- מבנה שלב הקומפילציה: המבנים המרכזיים מקובעים בגודל ובכיול הבתים באמצעות `assert_size!` ו־`assert_align!`.

## מבנה הקבצים

- `src/lib.rs`: ייצוא מודולים, כל הסוגים הציבוריים נמיינים מ־root ה־crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` ו־`DrainGuard`.
- `src/slot.rs`: `InFlightSlot` של 64 בתים, מפתחות דור וקונטקסט מטען יתום.
- `src/paged.rs`: עמודות 4KB, bitmap דו־רמות ו־reclaim ברמת עמודה.
- `src/ready.rs`: שידי מוכנות של עד 48 בתים, קטלוג מקטעים ומטמון מוכנות.
- `examples/slab_basic.rs`: הדגמה מלאה וניתנת להרצה.

## שימוש וממשק

```rust
//! Exercises the three building blocks of `hio_slab`: an intrusive waiter
//! chain, a paged in-flight slab and an edge-triggered readiness table.

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  READY_PER_SEG, ReadyMask, ReadyTable, SLOT_PER_PAGE, SlotState,
};

/// Payload larger than the 24-byte inline orphan cap and `!Send` through `Rc`.
struct OrphanFrame {
  tag: u64,
  pad: [u8; 24],
  dropped: Rc<Cell<bool>>,
}

impl OrphanFrame {
  fn new(dropped: Rc<Cell<bool>>) -> Self {
    Self {
      tag: 7,
      pad: [0; 24],
      dropped,
    }
  }
}

impl Drop for OrphanFrame {
  fn drop(&mut self) {
    self.dropped.set(self.tag == 7 && self.pad[0] == 0);
  }
}

/// One waiter embedding a link node at a fixed offset.
struct Waiter {
  node: LinkNode,
  id: u32,
}

impl Waiter {
  fn new(id: u32) -> Self {
    Self {
      node: LinkNode::new(),
      id,
    }
  }
}

// SAFETY: `node` keeps this byte offset for the whole life of a `Waiter`, and
// every linked waiter is held in a pinned `Box`, so it never moves.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Intrusive chain: pinned waiters push at the tail, the guard drains them in
  // FIFO order, and its drop unlinks the sentinel.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: the boxed waiter stays pinned for the whole drain and is linked
    // into this chain only once.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: the sentinel is pinned for the guard lifetime, starts unlinked, and
  // the list is never borrowed while the guard drops.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: the popped waiter is still owned by `waiter_li`, which outlives the
    // loop and keeps it pinned.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // In-flight slot: the standalone slot shows `arm`; the paged slab hands out a
  // generation-guarded key and reclaims a fully free page.
  let mut arm_slot = InFlightSlot::new(0);
  arm_slot.arm(7, 3);
  assert_eq!(arm_slot.state(), SlotState::Submitted);
  assert_eq!(arm_slot.kind(), 7);
  assert_eq!(arm_slot.aux(), 3);

  let waker = Waker::noop();
  let mut slab = PagedSlab::new();
  let key = slab.alloc(9, 1);
  if let Some(slot) = slab.get_checked_mut(key) {
    slot.register_waker(waker);
    assert!(matches!(
      slot.complete(42, 0, false),
      CompleteAction::Wake(_)
    ));
    assert_eq!(slot.take_result(), Some((42, 0)));
  }
  assert!(slab.free(key));
  println!("slab slot: idx={} gen={}", key.idx, key.r#gen);

  // A dropped future hands over a payload larger than the inline buffer. The
  // slot boxes it and releases it only when the kernel completion arrives.
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    assert!(!slot.abandon(orphan));
    assert!(!orphan_dropped.get());
    assert!(slot.has_orphan_ctx());
    assert!(matches!(
      slot.complete(0, 0, false),
      CompleteAction::ReleaseSlot
    ));
  }
  assert!(orphan_dropped.get());
  assert!(slab.free(key));
  println!("orphan release deferred to completion");

  let mut key_li = Vec::new();
  for _ in 0..=SLOT_PER_PAGE {
    key_li.push(slab.alloc(3, 0));
  }
  assert_eq!(slab.live_page_cnt(), 2);
  for key in key_li {
    assert!(slab.free(key));
  }
  assert_eq!(slab.live_slot_cnt(), 0);
  let reclaimed = slab.reclaim_idle(1_000_000_000);
  assert_eq!(reclaimed, 1);
  assert_eq!(slab.live_page_cnt(), 1);
  assert_eq!(slab.alloc_byte_cnt(), 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );

  // Readiness table: an edge-triggered backend reports readiness once, so the
  // slot caches the mask and the readable byte hint until the caller clears it.
  let mut ready = ReadyTable::new();
  let key = ready.register();
  let mut cx = Context::from_waker(waker);
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  let (rd_waker, wr_waker) = ready.mark_ready(key, ReadyMask::READ, Some(256));
  assert!(rd_waker.is_some());
  assert!(wr_waker.is_none());
  assert_eq!(ready.take_rd_hint(key), Some(256));
  assert_eq!(ready.peek_rd_hint(key), Some(0));
  assert!(matches!(
    ready.poll_read(key, &mut cx),
    Poll::Ready(Some(mask)) if mask.has(ReadyMask::READ)
  ));
  assert!(ready.clear_ready(key, ReadyMask::READ));
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  assert!(ready.unregister(key));
  assert_eq!(ready.take_rd_hint(key), None);
  println!("readiness key retired cleanly");

  let mut key_li = Vec::new();
  for _ in 0..=READY_PER_SEG {
    key_li.push(ready.register());
  }
  assert_eq!(ready.live_seg_cnt(), 2);
  for key in key_li {
    assert!(ready.unregister(key));
  }
  assert_eq!(ready.reclaim_idle(), 1);
  assert_eq!(ready.live_seg_cnt(), 1);
  println!("ready segments live: {}", ready.live_seg_cnt());
}
```

להדגמה המלאה ראו [examples/slab_basic.rs](../../examples/slab_basic.rs).

## ממשק

### רשימה פולשנית

`LinkTarget` מציינת את היסט הבתים `NODE_OFFSET` של ה־`LinkNode` המשוקע; ערך שנכנס לרשימה חייב לשמור על כתובת קבועה, ההדגמה עושה זאת באמצעות `Box` ו־pin.

`IntrusiveList<T>` אינו מחזיק פריטים, רק משנה מצבי צמתים.

- `new` / `is_empty`: יצירת רשימה ריקה ובדיקת ריקות.
- `push_back` / `push_front`: הוספה לסוף או לראש הרשימה, הקורא מבטיח שהיעד בעל כתובת קבועה ולא רשום ברשימה אחרת.
- `peek_front` / `peek_back`: קריאת היעדים בקצוות בלי ניתוק מהרשימה.
- `pop_front` / `pop_back`: ניתוק מהרשימה והחזרת היעד.
- `remove`: הסרת יעד נבחר בזמן קבוע, מחזיר `false` אם היעד אינו ברשימה.
- `detach_all`: הוצאת הרשימה כולה בזמן קבוע, הרשימה המקורית מתרוקנת.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: ה־sentinel מסמן את גבול הריקון של הסבב הנוכחי בסוף הרשימה, ומוציא רק את הפריטים לפני ה־sentinel.

`DrainGuard::new` תופס sentinel בסוף הרשימה, `pop_next` מחזיר בסדר את הפריטים לפני ה־sentinel; בפיצול ה־guard ה־sentinel מוסר. במהלך הריקון ה־callback יכול רק `push_back` או `remove`, פריטים חדשים נכנסים אחר ה־sentinel ואינם מאריכים את הסבב.

### שידים in-flight

`SlotState` הוא `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` ו־`OrphanNotif`.

`InFlightSlot` קבוע ב־64 בתים, המצב ו־flag היְתוֹם נדססים באותו בית.

- `new`: יצירת שיד ריק בעל הדור המצוין.
- `arm`: השיד עובר מ־`Free` ל־`Submitted`, נרשם סוג הפעולה ו־flag עזר.
- `register_waker` / `complete` / `complete_notif`: רישום מעיר, יישום גמר; פעולה דו־שלבית נכנסת תחילה ל־`PendingNotif`, השלב השני מגביל מעיר רק לאחר גמרו.
- `take_result`: לאחר הגמר, הוצאת קוד התוצאה ו־flag הגמור.
- `abandon`: בעת זריקת המטלה, העברת המטען; מטען בגודל של 24 בתים או פחות ובכיול של 8 בתים או פחות נשמר inline, השאר נאָגָס; ההרס מתבצע רק עם הגירת הגמור, החזרת `true` פירושה שהשיד יכול לשוחרר מיד.
- `abandon_keep_ctx`: כל עוד הליבה עדיין מחזיקה את מבנה שכפול הקונטקסט, משנים רק את המצב, לא כותבים מטען.
- `reset_free`: איפוס השיד והזזת הדור; כאשר הדור נגמר, מדווח על בלתי־זמינות למחזור.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: קריאת מצב, flag עזר ו־דור.
- `ctx_raw_ptr` / `raw_ctx_ptr`: לקבלת כתובת הקונטקסט הגולמית; `gen_raw` / `is_free_raw` קוראים דור ומצב ריק בלי יצירת reference.

`SlotCtx` הוא union של 32 בתים, היסט 0 תואם את כתובת השיד.

- `empty` / `is_inline`: יצירת קונטקסט ריק, בדיקה אם המטען יכול להיות inline.
- `raw_ptr`: הצגת 32 בתים גולמיים לפלטפורמה.
- `store_orphan` / `drop_orphan`: כתיבת מטען יתום והתקנת destruct, או שחרור על הליבה הביתית.

`SlotKey` מורכב מ־`idx` ו־`r#gen`, `encode` / `decode` ממירים בין מיל 64־ביתי למפתח. `CompleteAction` הוא `None`, `Wake` ו־`ReleaseSlot`.

### לוח עמודות

`PagedSlab` מנהל 64 שידים in-flight בעמודות 4KB, `SLOT_PER_PAGE` הוא מספר השידים לעמודה, `Page` הוא סוג layout של העמודה, assert בקומפילציה של 4096 בתים וכיול 4096.

- `new` / `with_min_keep_page`: יצירת הטבלה, וקביעת מספר העמודות המינימלי לשמירה.
- `alloc` / `free`: הקצאת שיד טעון והחזרת מפתח, או שחרור לפי מפתח; שידיים עם דור תום מתאבדים, אינם חוזרים ל־bitmap הריק.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: לקבלת pointer גולמי, shared view או exclusive view לפי מפתח; מפתח פג־תוק מחזיר `None`.
- `reclaim_idle`: מקבל שעון monotonic בניאנוני, משחרר עמודות ריקות לחלוטין לפי יעד EWMA ומחזיר את מספר העמודות.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: מספר שידיים פעילים, מספר עמודות פעילות, בתים נוקפדים ונקודת המוצא לדורות עמודות חדשות.

### טבלת מוכנות

`ReadyTable` שומר מצבי דסקריפטור במקטעים של 64 שידיים, `READY_PER_SEG` הוא מספר השידים למקטע.

- `new` / `with_min_keep_seg`: יצירת הטבלה, וקביעת מספר המקטעים המינימלי לשמירה.
- `register` / `unregister`: רישום דסקריפטור והחזרת `ReadyKey`, או ביטול רישום לפי מפתח והזזת הדור; השיד האחרון ששוחרר מקבל עדיפות להסדרה, השאר לוקח את השיד הריק הנמוך ביותר.
- `mark_ready`: מיזוג bit מוכנות והרמז לתים קריאים, מחזיר את המעירים שהותערו בצד הקריאה ובצד הכתיבה.
- `take_rd_hint` / `peek_rd_hint`: הוצאה או קריאת הרמז לתים קריאים, מפתח פג־תוק מחזיר `None`.
- `poll_read` / `poll_write`: אם מוכן מחזיר mask מהמטמון, אחרת רושם את ה־waker הנוכחי ומחזיר `Pending`; מפתח פג־תוק מחזיר `Ready(None)`.
- `clear_ready`: הסרת bit מוכנות ספציפי; ניקוי bit קריאיות משליך גם את הרמז לתים.
- `reclaim_idle`: שחרור מקטעים ריקים לחלוטין והחזרת מספר המקטעים; מקטע הכולל שידים מתואמים נשמר.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: pointer גולמי וסטטיסטיקות פעילות.

`ReadyMask` הוא קבוצת 4 bits סגורה (נשמרת כ־`u8`), `EMPTY`, `READ`, `WRITE`, `EOF` ו־`ERR` הן bits קבועות; `from_raw` משליך bits לא־ידועות, `raw`, `is_empty`, `has`, `has_any`, `union` ו־`without` מספקות פעולות bit, כמו כן מוגדרות `BitOr`, `BitOrAssign` ו־`BitAnd`.

`ReadyKey` מורכב מ־`idx` ו־`r#gen`, `encode` / `decode` ממירים בין מיל 64־ביתי למפתח. הדור אינו עולה על `GEN_MAX` (2³¹ − 1), שידיים שהגיעו לתקרה מתאבדים ואינם מסודרים יותר. `ReadySlot` מספק `new`, `r#gen`, `rd_hint` ו־`ready_mask`.
