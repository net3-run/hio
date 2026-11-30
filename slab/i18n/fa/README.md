[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

لایه پایه کم‌حافظه در زمان اجرای hio، برای حلقه رویداد تک‌هسته‌ای سه ساختار فراهم می‌کند: زنجیره انتظار درون‌ساخت، اسلات‌های در حال پرواز با مدیریت صفحه‌بندی، و جدولی که وضعیت آماده‌بودن توصیف‌گرها را کش می‌کند.

فراخوان‌های سیستمی از نوع تکمیل تا پیش از بازگشت، بافر و ساختار پلتفرم را در اختیار نگه می‌دارند، ولی ممکن است وظیفه نخست لغو شود؛ زمان‌بند نیز باید بیدارکننده‌ها را به ترتیب FIFO تخلیه کند و رویدادهای لبه‌ای را که هسته فقط یک بار گزارش می‌کند در سمت کاربر نگه دارد. هر سه ساختار فقط به یک هسته تعلق دارند و میان رشته‌ها به اشتراک گذاشته نمی‌شوند.

## ویژگی‌های اصلی

- زنجیره انتظار درون‌ساخت: `LinkNode` 16 بایت را اشغال می‌کند و با اشاره‌گرهای قبلی و بعدی و یک جابه‌جایی ثابت مکان‌یابی می‌شود؛ فهرست پیوندی عناصر را نگه نمی‌دارد، `DrainGuard` با یک سنتینل تخلیه FIFO ایمن در برابر ورود مجدد را پیاده می‌کند، و callback می‌تواند پس از سنتینل به صف افزوده شود.
- اسلات‌های در حال پرواز: `InFlightSlot` دقیقاً 64 بایت است، `SlotCtx` در جابه‌جایی 0 قرار دارد، و ساختار پوشش پلتفرم می‌تواند نشانی اسلات را مستقیماً به هسته تحویل دهد.
- بار یتیم: هنگام لغو، باری که اندازه‌اش از 24 بایت و ترازش از 8 بایت بیشتر نباشد به‌صورت درون‌خطی ذخیره می‌شود و سایر بارها در جعبه قرار می‌گیرند؛ هر دو تنها وقتی تکمیل فرا می‌رسد آزاد می‌شوند و تخریب همچنان در هسته مالک می‌ماند.
- تخته صفحه‌بندی: هر صفحه 4KB است و 64 اسلات را نگه می‌دارد؛ بیت‌مپ دو‌سطحی `u64` هر کدام با یک بار `trailing_zeros` صفحه خالی و اسلات خالی را پیدا می‌کنند.
- بازپس‌گیری تطبیقی: `PagedSlab::reclaim_idle` با EWMA صحیح تعداد اسلات‌های فعال را تخمین می‌زند و فقط صفحه‌هایی را آزاد می‌کند که ماسکشان کاملاً پر است.
- جلوگیری از ABA: بزرگ‌ترین نسل صفحه بازیافتی، `gen_floor` یکنوا را بالا می‌برد؛ صفحه جدید از نسل بالاتری آغاز می‌شود و تکمیل دیرهنگام به اسلات بازاستفاده‌شده برخورد نمی‌کند.
- کش آمادگی: `ReadySlot` از 48 بایت بیشتر نیست و `ReadyMask`، تعداد بایت‌های قابل‌خواندن و بیدارکننده‌های دو سمت خواندن و نوشتن را نگه می‌دارد؛ بازپس‌گیری بخش نیز به همان‌سان مستلزم خالی بودن کامل اسلات‌ها است.
- تعیین زنده‌بودن با یک مقایسه: اسلات نسل را عیناً در 32 بیت پایین یک کلمه 64 بیتی قرار می‌دهد و بالاترین بیت را به‌عنوان نشانگر آزاد نگه می‌دارد؛ کلیدهای بزرگ‌تر از `GEN_MAX` پیشاپیش رد می‌شوند، با یک مقایسه می‌توان زنده‌بودن را تشخیص داد، و اسلات آزاد، اسلات بازنشسته و ورودی دایرکتوری خالی با هیچ کلیدی مطابقت ندارند؛ رویدادهای دیرهنگام و کلیدهای جعلی وارد نمی‌شوند.
- کش آخرین اسلات: آخرین اسلات تحویل‌شده یا آزادشده همراه با نشانی و کلیدش در جدول می‌ماند؛ ثبت و لغو آن نه دایرکتوری را می‌خواند و نه به بیت‌مپ دست می‌زند؛ هنگام بستن اتصال دقیقاً همان خط کشی مورد اصابت قرار می‌گیرد که هنگام پذیرش اتصال پیش‌گرم شده بود.
- بدون وابستگی خارجی: فقط از کتابخانه استاندارد و assertهای چیدمان `hio_trait` استفاده می‌کند و قفل، اتمیک یا نوع اشتراکی میان‌هسته‌ای را وارد نمی‌کند.
- چیدمان زمان کامپایل: اندازه بایتی و تراز ساختارهای کلیدی با `assert_size!` و `assert_align!` تثبیت می‌شود.

## چیدمان فایل‌ها

- `src/lib.rs`: صادرات ماژول‌ها؛ همه انواع عمومی از ریشه crate وارد می‌شوند.
- `src/list.rs`: `LinkNode`، `IntrusiveList` و `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` 64 بایتی، کلید نسل و زمینه بار یتیم.
- `src/paged.rs`: صفحه‌های 4KB، بیت‌مپ دو‌سطحی و بازپس‌گیری در سطح صفحه.
- `src/ready.rs`: اسلات آمادگی تا 48 بایت، دایرکتوری بخش‌ها و کش آمادگی.
- `examples/slab_basic.rs`: نمایش کامل و قابل اجرا.

## استفاده و رابط‌ها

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

نمایش کامل را در [examples/slab_basic.rs](../../examples/slab_basic.rs) ببینید.

## رابط‌ها

### فهرست پیوندی درون‌ساخت

`LinkTarget` جابه‌جایی بایتی `NODE_OFFSET` را برای `LinkNode` جاسازی‌شده مشخص می‌کند؛ مقدار پس از ورود به فهرست باید نشانی ثابت خود را حفظ کند، و نمایش با `Box` به‌همراه pin این کار را انجام می‌دهد.

`IntrusiveList<T>` مالک عناصر نیست و فقط اشاره‌گرهای گره را بازنویسی می‌کند.

- `new` / `is_empty`: ایجاد زنجیره خالی و بررسی خالی‌بودن.
- `push_back` / `push_front`: افزودن به زنجیره از انتها یا ابتدا؛ فراخوان تضمین می‌کند که هدف ثابت است و به زنجیره دیگری وارد نشده است.
- `peek_front` / `peek_back`: خواندن هدف ابتدا یا انتها بدون خارج کردن از زنجیره.
- `pop_front` / `pop_back`: خارج کردن از زنجیره و بازگرداندن هدف.
- `remove`: حذف هدف مشخص در زمان ثابت؛ اگر به زنجیره وارد نشده باشد `false` برمی‌گرداند.
- `detach_all`: جدا کردن کل زنجیره در زمان ثابت و خالی کردن زنجیره اصلی.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: سنتینل در انتهای زنجیره مرز تخلیه این دور را نشانه‌گذاری می‌کند و فقط عناصر پیش از سنتینل را بیرون می‌کشد.

`DrainGuard::new` یک سنتینل به انتهای زنجیره می‌آویزد؛ `pop_next` عناصر پیش از سنتینل را به‌ترتیب برمی‌گرداند؛ هنگام تخریب نگهبان، سنتینل جدا می‌شود. در طول تخلیه callback فقط می‌تواند `push_back` یا `remove` را انجام دهد؛ عناصر جدید پس از سنتینل قرار می‌گیرند و این دور را طولانی نمی‌کنند.

### اسلات‌های در حال پرواز

`SlotState` برابر است با `Free`، `Submitted`، `Waiting`، `PendingNotif`، `Completed`، `Orphan` و `OrphanNotif`.

`InFlightSlot` اندازه ثابت 64 بایت دارد و وضعیت و نشانگر یتیم‌بودن در یک بایت فشرده شده‌اند.

- `new`: ایجاد یک اسلات آزاد با نسل مشخص.
- `arm`: اسلات از حالت آزاد به `Submitted` می‌رود و نوع عملیات و نشانگر کمکی را ثبت می‌کند.
- `register_waker` / `complete` / `complete_notif`: ثبت بیدارکننده و اعمال تکمیل؛ عملیات دو‌مرحله‌ای ابتدا به `PendingNotif` می‌رود و پس از تکمیل مرحله دوم بیدار می‌کند.
- `take_result`: پس از تکمیل، کد نتیجه و نشانگر تکمیل را برمی‌دارد.
- `abandon`: هنگام دورانداختن وظیفه، بار را تحویل می‌دهد؛ باری که اندازه‌اش از 24 بایت و ترازش از 8 بایت بیشتر نباشد به‌صورت درون‌خطی نگه داشته می‌شود، بقیه جعبه‌ای می‌شوند، فقط با رسیدن تکمیل تخریب می‌گردند، و `true` برگرداندن یعنی اسلات می‌تواند فوراً آزاد شود.
- `abandon_keep_ctx`: وقتی هسته هنوز ساختار پوشش زمینه را در اختیار دارد، فقط وضعیت را تغییر می‌دهد و بار را نمی‌نویسد.
- `reset_free`: اسلات را خالی می‌کند و نسل را جلو می‌برد؛ وقتی نسل تمام شود، گزارش می‌دهد که قابل استفاده مجدد نیست.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: خواندن وضعیت، نشانگرها و نسل.
- `ctx_raw_ptr` / `raw_ctx_ptr`: گرفتن نشانی خام زمینه؛ `gen_raw` / `is_free_raw` نسل و وضعیت آزادبودن را بدون ایجاد ارجاع می‌خوانند.

`SlotCtx` یک union 32 بایتی است و جابه‌جایی 0 آن با نشانی اسلات منطبق است.

- `empty` / `is_inline`: ایجاد زمینه خالی و تشخیص اینکه آیا بار می‌تواند درون‌خطی باشد.
- `raw_ptr`: نمای خام 32 بایتی که به پلتفرم تحویل داده می‌شود.
- `store_orphan` / `drop_orphan`: نوشتن بار یتیم و نصب تخریب‌کن، یا آزادسازی آن روی هسته مالک.

`SlotKey` از `idx` و `r#gen` تشکیل می‌شود؛ `encode` / `decode` میان کلمه 64 بیتی و کلید تبدیل انجام می‌دهند. `CompleteAction` برابر است با `None`، `Wake` و `ReleaseSlot`.

### تخته صفحه‌بندی

`PagedSlab` با صفحه‌های 4KB، 64 اسلات در حال پرواز را مدیریت می‌کند؛ `SLOT_PER_PAGE` تعداد اسلات هر صفحه است، `Page` نوع چیدمان صفحه است، و در زمان کامپایل به‌صورت قطعی 4096 بایت و با تراز 4096 است.

- `new` / `with_min_keep_page`: ایجاد جدول و تعیین حداقل تعداد صفحه‌هایی که نگه داشته می‌شوند.
- `alloc` / `free`: تخصیص اسلات بارگذاری‌شده و بازگرداندن کلید، یا آزادسازی با کلید؛ اسلاتی که نسلش تمام شود بازنشسته می‌شود و دیگر به بیت‌مپ آزاد بازنمی‌گردد.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: گرفتن اشاره‌گر خام، نمای اشتراکی یا نمای انحصاری با کلید؛ کلید منقضی `None` برمی‌گرداند.
- `reclaim_idle`: یک ساعت یکنوای نانوثانیه‌ای می‌پذیرد، بر پایه هدف EWMA صفحه‌های کاملاً خالی را آزاد می‌کند و تعداد صفحه‌ها را برمی‌گرداند.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: تعداد اسلات‌های فعال، تعداد صفحه‌های فعال، بایت‌های اشغال‌شده و نقطه شروع نسل صفحه جدید.

### جدول آمادگی

`ReadyTable` وضعیت توصیف‌گرها را در بخش‌هایی با 64 اسلات نگه می‌دارد؛ `READY_PER_SEG` تعداد اسلات هر بخش است.

- `new` / `with_min_keep_seg`: ایجاد جدول و تعیین حداقل تعداد بخش‌هایی که نگه داشته می‌شوند.
- `register` / `unregister`: ثبت توصیف‌گر و بازگرداندن `ReadyKey`، یا لغو ثبت با کلید و جلو بردن نسل؛ اسلاتی که اخیراً آزاد شده اولویت تحویل دارد و بقیه کم‌ترین اسلات آزاد را برمی‌دارند.
- `mark_ready`: بیت‌های آمادگی و راهنمای بایت‌های قابل‌خواندن را ادغام می‌کند و بیدارکننده‌های بیدارشده در دو سمت خواندن و نوشتن را برمی‌گرداند.
- `take_rd_hint` / `peek_rd_hint`: راهنمای بایت‌های قابل‌خواندن را برداشتن یا خواندن؛ کلید منقضی `None` برمی‌گرداند.
- `poll_read` / `poll_write`: اگر آماده باشد ماسک کش‌شده را برمی‌گرداند، وگرنه بیدارکننده فعلی را ثبت می‌کند و `Pending` برمی‌گرداند؛ کلید منقضی `Ready(None)` برمی‌گرداند.
- `clear_ready`: بیت آمادگی مشخص‌شده را حذف می‌کند؛ هنگام پاک کردن بیت قابل‌خواندن، راهنمای بایت‌ها نیز هم‌زمان دور انداخته می‌شود.
- `reclaim_idle`: بخش‌های کاملاً خالی را آزاد می‌کند و تعداد بخش‌ها را برمی‌گرداند؛ بخش‌هایی که اسلات بازنشسته دارند نگه داشته می‌شوند.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: اشاره‌گر خام و آمار فعالیت.

`ReadyMask` مجموعه بسته 4 بیتی است (به‌صورت `u8` ذخیره می‌شود)؛ `EMPTY`، `READ`، `WRITE`، `EOF` و `ERR` بیت‌های ثابت هستند؛ `from_raw` بیت‌های ناشناخته را دور می‌ریزد، `raw`، `is_empty`، `has`، `has_any`، `union` و `without` عملیات بیتی ارائه می‌دهند، و `BitOr`، `BitOrAssign` و `BitAnd` نیز پیاده‌سازی می‌شوند.

`ReadyKey` از `idx` و `r#gen` تشکیل می‌شود؛ `encode` / `decode` میان کلمه 64 بیتی و کلید تبدیل انجام می‌دهند. نسل از `GEN_MAX` (2³¹ − 1) بیشتر نمی‌شود، و اسلاتی که به بالاترین حد برسد بازنشسته می‌شود و دیگر تحویل داده نمی‌شود. `ReadySlot` موارد `new`، `r#gen`، `rd_hint` و `ready_mask` را فراهم می‌کند.
