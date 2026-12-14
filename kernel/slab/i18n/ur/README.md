[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio رن ٹائم کی کم حافظہ بنیادی پرت، سنگل کور ایونٹ لوپ کے لیے تین ساختیں فراہم کرتی ہے: مداخلتی انتظار زنجیر، صفحات میں منظم زیرِ عمل سلاٹس، اور ڈسکرپٹر کی تیار حالت کیش کرنے والی جدول۔

مکمل ہونے والی قسم کی سسٹم کالیں واپسی تک بفرز اور پلیٹ فارم ساختیں اپنے پاس رکھتی ہیں، البتہ ٹاسک پہلے منسوخ ہو سکتا ہے؛ شیڈولر کو بھی wakers کو FIFO ترتیب میں خالی کرنا ہوتا ہے، اور صرف ایک بار کرنل کی رپورٹ کردہ edge ایونٹس کو یوزر سائیڈ پر برقرار رکھنا ہوتا ہے۔ تینوں ساختیں صرف ایک ہی کور سے تعلق رکھتی ہیں، تھریڈز کے درمیان مشترک نہیں ہیں۔

## اہم خصوصیات

- مداخلتی انتظار زنجیر: `LinkNode` 16 بائٹس لیتا ہے، جو آگے/پیچھے کے پوائنٹرز اور مقررہ آفسیٹ سے مقام پاتا ہے؛ فہرست عناصر کی مالک نہیں ہوتی، `DrainGuard` سینٹینل کے ذریعے دوبارہ داخلے کے محفوظ FIFO خالی کرنے کی سہولت دیتا ہے، کال بیکس سینٹینل کے بعد بھی قطار میں شامل ہو سکتے ہیں۔
- زیرِ عمل سلاٹ: `InFlightSlot` بالکل 64 بائٹس ہے، `SlotCtx` آفسیٹ 0 پر واقع ہے، پلیٹ فارم اوورلے ساخت سلاٹ کا پتہ براہِ راست کرنل کو دے سکتی ہے۔
- یتیم پے لوڈ: منسوخی کے وقت وہ پے لوڈ جو سائز میں 24 بائٹس سے زیادہ نہ ہو اور الائنمنٹ میں 8 بائٹس سے زیادہ نہ ہو، ان لائن رکھا جاتا ہے، باقی پے لوڈز کو باکس کیا جاتا ہے؛ دونوں صرف تکمیل آنے پر ہی چھوڑے جاتے ہیں، ڈسٹرکٹر اب بھی مالک کور پر رہتا ہے۔
- صفحہ جات کی تختی: ہر صفحہ 4KB ہے اور 64 سلاٹس رکھتا ہے؛ دو درجے کی `u64` بٹ میپ ہر بار ایک `trailing_zeros` کے ذریعے خالی صفحہ اور خالی سلاٹ تلاش کرتی ہے۔
- مطابقت پذیر بازیابی: `PagedSlab::reclaim_idle` انٹیجر EWMA کے ذریعے فعال سلاٹس کی تعداد کا اندازہ لگاتا ہے اور صرف وہی صفحات چھوڑتا ہے جن کا ماسک مکمل بھرا ہوا ہو۔
- ABA سے بچاؤ: بازیافت شدہ صفحات کا زیادہ سے زیادہ جنریشن نمبر یک رخی `gen_floor` کو بلند کرتا ہے، نئے صفحات زیادہ بلند جنریشن سے شروع ہوتے ہیں، دیر سے آنے والی تکمیل دوبارہ استعمال شدہ سلاٹ سے نہیں ٹکراتی۔
- تیاری کیش: `ReadySlot` 48 بائٹس سے زیادہ نہیں ہوتا، `ReadyMask`، پڑھنے کے قابل بائٹس کی تعداد، اور پڑھنے/لکھنے دونوں اطراف کے wakers محفوظ کرتا ہے؛ سیگمنٹ کی بازیابی کے لیے بھی سلاٹس کا مکمل خالی ہونا ضروری ہے۔
- ایک ہی موازنے سے زندہ ہونے کا تعین: سلاٹ جنریشن نمبر کو بعینہ 64 بٹ لفظ کے نچلے 32 بٹس میں رکھتا ہے، سب سے اوپر والا بٹ خالی ہونے کے نشان کے لیے مخصوص ہے؛ `GEN_MAX` سے بڑھنے والی کلیدوں کو پہلے ہی مسترد کر دیا جاتا ہے، ایک موازنے سے ہی زندہ ہونے کا تعین ہو جاتا ہے، خالی سلاٹ، ریٹائر شدہ سلاٹ اور خالی ڈائریکٹری انٹری کسی بھی کلید سے نہیں ملتی، دیر سے آنے والے ایونٹس اور جعلی کلیدیں اندر نہیں آ سکتیں۔
- حالیہ سلاٹ کیش: حال ہی میں حوالہ شدہ یا چھوڑا گیا سلاٹ، پتہ اور کلید سمیت جدول کے اندر رہتا ہے؛ اس کی رجسٹریشن اور رجسٹریشن ختم کرنا نہ ڈائریکٹری پڑھتا ہے نہ بٹ میپ کو چھوتا ہے؛ کنکشن بند کرتے وقت ٹھیک اسی کیش لائن پر ضرب لگتی ہے جو کنکشن قبول کرتے وقت پہلے سے گرم کی گئی تھی۔
- کوئی بیرونی انحصار نہیں: صرف اسٹینڈرڈ لائبریری اور `hio_trait` کے لے آؤٹ اسرٹس استعمال ہوتے ہیں، نہ کوئی لاک، نہ ایٹامک، اور نہ ہی کور کے درمیان مشترک قسم متعارف کرائی جاتی ہے۔
- کمپائل ٹائم لے آؤٹ: اہم ساختیں `assert_size!` اور `assert_align!` کے ذریعے بائٹ سائز اور الائنمنٹ پر مقرر رہتی ہیں۔

## فائل لے آؤٹ

- `src/lib.rs`: ماڈیولز کی ایکسپورٹس؛ تمام عوامی اقسام crate کی جڑ سے امپورٹ ہوتی ہیں۔
- `src/list.rs`: `LinkNode`، `IntrusiveList` اور `DrainGuard`۔
- `src/slot.rs`: 64 بائٹس کا `InFlightSlot`، جنریشن کلید اور یتیم پے لوڈ کا سیاق۔
- `src/paged.rs`: 4KB صفحات، دو درجے کا بٹ میپ اور صفحے کی سطح پر بازیابی۔
- `src/ready.rs`: 48 بائٹس کے اندر تیار سلاٹس، سیگمنٹ ڈائریکٹری اور تیاری کیش۔
- `examples/slab_basic.rs`: مکمل چلنے کے قابل مظاہرہ۔

## استعمال اور انٹرفیس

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

مکمل مظاہرہ [examples/slab_basic.rs](../../examples/slab_basic.rs) میں دیکھیں۔

## انٹرفیس

### مداخلتی لنکڈ فہرست

`LinkTarget` اندرونی `LinkNode` کے بائٹ آفسیٹ `NODE_OFFSET` کی نشان دہی کرتا ہے؛ ویلیو ایک بار فہرست میں شامل ہو جائے تو اسے مقررہ پتے پر رہنا ہی ہوتا ہے، مظاہرے میں `Box` کے ساتھ pin کر کے یہ کیا گیا ہے۔

`IntrusiveList<T>` عناصر کی مالک نہیں ہوتی، صرف نوڈ پوائنٹرز کو تبدیل کرتی ہے۔

- `new` / `is_empty`: خالی فہرست بنانا اور خالی ہونے کی جانچ کرنا۔
- `push_back` / `push_front`: فہرست کے آخر یا شروع میں شامل کرنا؛ کال کرنے والا یقینی بناتا ہے کہ ہدف مقررہ ہے اور کسی اور فہرست میں شامل نہیں ہے۔
- `peek_front` / `peek_back`: شروع اور آخر کے ہدف کو فہرست سے نکالے بغیر پڑھنا۔
- `pop_front` / `pop_back`: فہرست سے نکالنا اور ہدف واپس کرنا۔
- `remove`: مقررہ ہدف کو مستقل وقت میں نکالنا، اگر فہرست میں شامل نہ ہو تو `false` واپس کرنا۔
- `detach_all`: مستقل وقت میں پوری زنجیر لے لینا اور اصل زنجیر کو خالی کر دینا۔
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: سینٹینل زنجیر کے آخر میں اس دور کے خالی ہونے کی حد کا نشان لگاتا ہے، صرف سینٹینل سے پہلے کے عناصر کو پاپ کیا جاتا ہے۔

`DrainGuard::new` زنجیر کے آخر میں سینٹینل لگاتا ہے، `pop_next` یکے بعد دیگرے سینٹینل سے پہلے والے عناصر واپس کرتا ہے؛ گارڈ کے ڈسٹرکٹ ہونے پر سینٹینل ہٹا دیا جاتا ہے۔ خالی کرنے کے دوران کال بیک صرف `push_back` یا `remove` کر سکتا ہے، نئے عناصر سینٹینل کے بعد آتے ہیں اور موجودہ دور کو نہیں بڑھاتے۔

### زیرِ عمل سلاٹ

`SlotState` یہ ہیں: `Free`، `Submitted`، `Waiting`، `PendingNotif`، `Completed`، `Orphan` اور `OrphanNotif`۔

`InFlightSlot` مقررہ 64 بائٹس ہے، حالت اور orphan نشان ایک ہی بائٹ میں سمائے ہوتے ہیں۔

- `new`: مخصوص جنریشن نمبر کے ساتھ خالی سلاٹ بنانا۔
- `arm`: سلاٹ خالی سے `Submitted` میں داخل ہوتا ہے، آپریشن کی قسم اور معاون نشان ثبت کرتا ہے۔
- `register_waker` / `complete` / `complete_notif`: waker رجسٹر کرنا، تکمیل کا اطلاق کرنا؛ دو مرحلوں والا عمل پہلے `PendingNotif` میں داخل ہوتا ہے، دوسرا مرحلہ مکمل ہونے پر پھر جگاتا ہے۔
- `take_result`: تکمیل کے بعد رزلٹ کوڈ اور تکمیل کا نشان نکالنا۔
- `abandon`: ٹاسک کے ضائع ہونے پر پے لوڈ حوالے کرنا؛ وہ پے لوڈ جو سائز میں 24 بائٹس سے زیادہ نہ ہو اور الائنمنٹ میں 8 بائٹس سے زیادہ نہ ہو، ان لائن رکھا جاتا ہے، باقی باکس کیے جاتے ہیں، تکمیل آنے پر ہی ڈسٹرکٹ ہوتے ہیں، `true` واپس کرنا ظاہر کرتا ہے کہ سلاٹ فوراً آزاد کیا جا سکتا ہے۔
- `abandon_keep_ctx`: جب کرنل کے پاس اب بھی سیاق کا اوورلے ڈھانچہ ہو تو صرف حالت بدلی جاتی ہے، پے لوڈ نہیں لکھا جاتا۔
- `reset_free`: سلاٹ خالی کرنا اور جنریشن نمبر آگے بڑھانا؛ جنریشن نمبر ختم ہونے پر دوبارہ استعمال نہ ہونے کی اطلاع دینا۔
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: حالت، نشانات اور جنریشن نمبر پڑھنا۔
- `ctx_raw_ptr` / `raw_ctx_ptr`: سیاق کا خام پتہ حاصل کرنا؛ `gen_raw` / `is_free_raw` حوالہ بنائے بغیر جنریشن نمبر اور خالی حالت پڑھتے ہیں۔

`SlotCtx` ایک 32 بائٹس کا یونین ہے، آفسیٹ 0 سلاٹ کے پتے کے ساتھ موافق ہے۔

- `empty` / `is_inline`: خالی سیاق بنانا، اور یہ تعین کرنا کہ پے لوڈ ان لائن ہو سکتا ہے یا نہیں۔
- `raw_ptr`: پلیٹ فارم کو دیا جانے والا خام 32 بائٹس کا ویو۔
- `store_orphan` / `drop_orphan`: یتیم پے لوڈ لکھنا اور ڈسٹرکٹر نصب کرنا، یا مالک کور پر اسے ڈراپ کرنا۔

`SlotKey` `idx` اور `r#gen` سے مل کر بنتی ہے، `encode` / `decode` 64 بٹ لفظ اور کلید کے درمیان تبدیل کرتے ہیں۔ `CompleteAction` کی اقدار `None`، `Wake` اور `ReleaseSlot` ہیں۔

### صفحات کی تختی

`PagedSlab` 4KB صفحات کے ذریعے 64 زیرِ عمل سلاٹس کا انتظام کرتا ہے، `SLOT_PER_PAGE` فی صفحہ سلاٹس کی تعداد ہے، `Page` صفحے کے لے آؤٹ کی قسم ہے، اور کمپائل ٹائم پر اسے 4096 بائٹس اور 4096 الائنمنٹ پر اسرٹ کیا جاتا ہے۔

- `new` / `with_min_keep_page`: جدول بنانا اور کم از کم محفوظ رکھنے والے صفحات کی تعداد مقرر کرنا۔
- `alloc` / `free`: لوڈ شدہ سلاٹ مختص کرنا اور کلید واپس کرنا، یا کلید کے ذریعے آزاد کرنا؛ جنریشن نمبر ختم ہو چکا سلاٹ ریٹائر ہو جاتا ہے اور خالی بٹ میپ میں واپس نہیں آتا۔
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: کلید کے ذریعے خام پوائنٹر، مشترکہ ویو یا خصوصی ویو حاصل کرنا؛ باسی کلید `None` واپس کرتی ہے۔
- `reclaim_idle`: یک رخی نینو سیکنڈ گھڑی قبول کرتا ہے، EWMA ہدف کے مطابق مکمل خالی صفحات چھوڑتا ہے اور صفحات کی تعداد واپس کرتا ہے۔
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: فعال سلاٹس کی گنتی، فعال صفحات کی گنتی، مقبوضہ بائٹس اور نئے صفحات کے جنریشن کی شروعات۔

### تیاری کا جدول

`ReadyTable` 64 سلاٹس والے سیگمنٹ میں ڈسکرپٹر کی حالت محفوظ کرتا ہے، `READY_PER_SEG` فی سیگمنٹ سلاٹس کی تعداد ہے۔

- `new` / `with_min_keep_seg`: جدول بنانا اور کم از کم محفوظ رکھنے والے سیگمنٹس کی تعداد مقرر کرنا۔
- `register` / `unregister`: ڈسکرپٹر رجسٹر کرنا اور `ReadyKey` واپس کرنا، یا کلید کے ذریعے رجسٹریشن ختم کرنا اور جنریشن نمبر آگے بڑھانا؛ حال ہی میں چھوڑے گئے سلاٹ کو ترجیحی طور پر جاری کیا جاتا ہے، باقی میں سب سے کم خالی سلاٹ لیا جاتا ہے۔
- `mark_ready`: تیاری کے بٹس اور پڑھنے کے قابل بائٹس کے اشارے کو ضم کرتا ہے، اور پڑھنے اور لکھنے دونوں اطراف کے جگائے گئے wakers واپس کرتا ہے۔
- `take_rd_hint` / `peek_rd_hint`: پڑھنے کے قابل بائٹس کے اشارے کو لینا یا پڑھنا؛ باسی کلید `None` واپس کرتی ہے۔
- `poll_read` / `poll_write`: اگر پہلے سے تیار ہو تو کیش شدہ ماسک واپس کرتا ہے، ورنہ موجودہ waker رجسٹر کرتا ہے اور `Pending` واپس کرتا ہے؛ باسی کلید `Ready(None)` واپس کرتی ہے۔
- `clear_ready`: مخصوص تیاری بٹ ہٹاتا ہے؛ پڑھنے کے قابل بٹ صاف کرتے وقت بائٹس کا اشارہ بھی ساتھ ہی ضائع کر دیا جاتا ہے۔
- `reclaim_idle`: مکمل خالی سیگمنٹس چھوڑتا ہے اور سیگمنٹس کی تعداد واپس کرتا ہے؛ ریٹائر شدہ سلاٹس والے سیگمنٹس محفوظ رکھے جاتے ہیں۔
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: خام پوائنٹر اور فعال اعدادوشمار۔

`ReadyMask` ایک بند 4 بٹس کا مجموعہ ہے (جسے `u8` میں محفوظ کیا جاتا ہے)، `EMPTY`، `READ`، `WRITE`، `EOF` اور `ERR` مقررہ بٹس ہیں؛ `from_raw` نامعلوم بٹس کو نظر انداز کرتا ہے، `raw`، `is_empty`، `has`، `has_any`، `union` اور `without` بٹ آپریشنز فراہم کرتے ہیں، نیز `BitOr`، `BitOrAssign` اور `BitAnd` بھی نافذ کیے گئے ہیں۔

`ReadyKey` `idx` اور `r#gen` سے مل کر بنتی ہے، `encode` / `decode` 64 بٹ لفظ اور کلید کے درمیان تبدیل کرتے ہیں۔ جنریشن نمبر `GEN_MAX` (2³¹ − 1) سے زیادہ نہیں ہوتا، حد تک پہنچنے والا سلاٹ ریٹائر ہونے کے بعد مزید جاری نہیں کیا جاتا۔ `ReadySlot` یہ فراہم کرتا ہے: `new`، `r#gen`، `rd_hint` اور `ready_mask`۔
