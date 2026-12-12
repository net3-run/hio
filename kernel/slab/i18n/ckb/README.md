[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

قەڵامەی بنەسەری کەمی یاد لە ڕاکردنی hio، سێ پێکهاتە بۆ خولی ڕووداوی تاکە کۆر دابەش دەکات: زنجیرەی چوونەژوورەوەی چاوەڕوانکردن، سلۆتە لەڕێکان بە ڕێکخستنی بەشدار، و خشتەی کەشی دۆخی ئامادەیی ناسنامەکان.

وەرگرتنی سیستەمی تەواوبوونەوە تا پێش گەڕانەوە هەمیشە بافەر و پێکهاتەی پلاتفۆرم هەڵدەگرێت، بەڵام کار دەکرێت پێشتر هەڵبوەشێنرێتەوە؛ ڕێکخەرەکەیش دەبێت بە ڕیزی یەکەم هاتووە یەکەم چوو هەستکردەرەکان دەرکاتەوە و ڕووداوی لاوەکی کە تەنیا جارێک لەلایەن کەرنڵ ڕاپۆرت دەکرێت لە لای بەکارهێنەر بمێنێتەوە. هەردووسێ پێکهاتە تەنیا پەیوەندیان بە یەک کۆرەوە هەیە و نێوان هێڵەکان هاوبەش ناکرێن.

## تایبەتمەندی سەرەکی

- زنجیرەی چوونەژوورەوەی چاوەڕوانکردن: `LinkNode` 16 بایت هەڵدەگرێت، بە نیشانەی پێش و دوا و جیاوازی ڕەست دیاری دەکرێت؛ زنجیرە ئەنجومەنی تەماوەکە نییە، `DrainGuard` بە سەنتینێل دەرکردنەوەی پارێزراوی دووبارەبوونەوە بە ڕیزی یەکەم هاتووە یەکەم چوو جێبەجێ دەکات، ڕاپەڕاندنەوە دەتوانێت دوای سەنتینێل بەردەوامی دانیشتن بکات.
- سلۆتی لەڕێ: `InFlightSlot` بەتەواوی 64 بایتە، `SlotCtx` لە جیاوازی 0دایە، پێکهاتەی سەردانی پلاتفۆرم دەتوانێت ناونیشانی سلۆت ڕاستەوخۆ بۆ کەرنڵ بنێرێت.
- بارەکی بێ سەرچاوە: کاتێک هەڵبوەشێنرێتەوە، بارەکی کە قەبارەکەی زەدە لە 24 بایت نەبێت و هاوڕاستیەکەی زەدە لە 8 بایت نەبێت لەناو هەڵدەگیرێت، بارەکی باوەیتر بوکس دەکرێن؛ هەردوویان تەنەوا کاتێک تەواوبوون گەیشت ئازاد دەکرێن، تەختەبڕین هێشتا لەسەر کۆری خاوەن دەمێنێتەوە.
- تەختەی بەشدار: هەموو بەشێک 4KB، 64 سلۆت دابنێت، دوو درجەی ڕوونامەی `u64` هەریەکە جارێک `trailing_zeros` بەکاردهێنێت بۆ دۆزینەوەی بەشی بەتاڵ و سلۆتی بەتاڵ.
- گەڕاندنەوەی گونجاو: `PagedSlab::reclaim_idle` بە EWMAی ژمارەیی ژمارەی سلۆتە چالاکەکان ڕادەست دەکات، تەنەوا ئەو بەشانە ئازاد دەکات کە ماسکەکەیان تەواو پڕ بووبێت.
- پاراستن لە ABA: گەورەترین کۆدی بەشی گەڕاو `gen_floor`ی بێگۆڕ بەرز دەکاتەوە، بەشی نوێ لە کۆدی بەرزترەوە دەست پێدەکات، تەواوبوونی درەنجاو ناکەوێتە سلۆتی دووبارەکراوەوە.
- کەشی ئامادەیی: `ReadySlot` زەدە لە 48 بایت نەبێت، `ReadyMask`، ژمارەی بایتە خوێنانەوەکراوەکان و هەستکردەرەکانی لای خوێندنەوە و نووسین دەپارێزێت؛ گەڕاندنەوەی پۆل هەمان داواکاری بەتاڵبوونی هەموو سلۆتەکانە.
- ڕادەستکردنی زیندووبوون بە یەک بەراورد: سلۆت کۆدەکە وەک کەوتووە لە 32 بیتی خوارەوەی وشەی 64 بیتدا داینێت، بەرترین بیت وەک نیشانەی بەتاڵ پاتردەبێتەوە؛ کلیلە زەدە لە `GEN_MAX` پێشتر ڕەت دەکرێنەوە، بە یەک بەراورد دیار دەبێت زیندوونە یان نا، سلۆتە بەتاڵەکان، سلۆتە ڕاتووتڕاوەکان و دانەی کاتالۆگی بەتاڵ لەگەڵ هەر کلیلێک ناگونجێن، ڕووداوە درەنجاوەکان و کلیلە دەستکردەکان هەموویان نەدەکرێنەژوورەوە.
- کەشی سلۆتە دوایینەکان: سلۆتە دوایینە دانامەژۆرکراوە یان ئازادکراوەکان لەگەڵ ناونیشان و کلیل لەناو خشتەدا دەمێنێنەوە، تۆمارکردن و لابردنیان کاتالۆگ نەخوێنێتەوە و ڕوونامە نەگەڕێتەوە؛ کاتێک پەیوەندی دابەخرێت، هەمان ڕیدی کەشییە کە کاتێک پەیوەندی وەرگیرابوو ئامادە کرابووبە.
- بەبێ پێویستی دەرەکی: تەنیا کتابخانەی ستاندارد و داڵەی ڕوونامەی `hio_trait` بەکاردەهێنێت، قفڵ، ئاتۆمی، یان جۆری هاوبەشی نێوان کۆرەکان ناهێنێت.
- ڕوونامەی کاتی کۆمپایل: پێکهاتە گرنگەکان بە `assert_size!` و `assert_align!` قەبارە و هاوڕاستی بایتە ڕەست دەکرێن.

## ڕێکخستنی فایلەکان

- `src/lib.rs`: دەرکردنی ماودولەکان، جۆرە ئاشکراکان هەموویان لە ڕەشی کراتە ئامدە دەکرێن.
- `src/list.rs`: `LinkNode`، `IntrusiveList` و `DrainGuard`.
- `src/slot.rs`: `InFlightSlot`ی 64 بایت، کلیلی کۆد و ڕوومەتی بارەکی بێ سەرچاوە.
- `src/paged.rs`: بەشە 4KBیەکان، ڕوونامەی دوو درجە و گەڕاندنەوەی بەشی بەشدار.
- `src/ready.rs`: سلۆتە ئامادەییەکانی ناو 48 بایت، کاتالۆگی پۆل و کەشی ئامادەیی.
- `examples/slab_basic.rs`: نموونەی تەواوی جێبەجێکراو.

## بەکارهێنان و ڕووکار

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

بۆ نموونەی تەواو سەیری بکە [examples/slab_basic.rs](../../examples/slab_basic.rs).

## ڕووکار

### زنجیرەی چوونەژوورەوە

`LinkTarget` جیاوازی بایتی `NODE_OFFSET`ی `LinkNode`ی ناوکارە نیشانە دەکات؛ کاتێک قەبارە بچێتە ناو زنجیرە دەبێت ناونیشانی ڕەست ڕابگرێت، نموونە `Box` لەگەڵ pin بەکاردەهێنێت بۆ ئەمە.

`IntrusiveList<T>` ئەنجومەنی تەماوەکە نییە، تەنیا نیشانەی گۆرە نۆرێتەوە.

- `new` / `is_empty`: دروستکردنی زنجیرەی بەتاڵ و دۆزینەوەی بەتاڵبوون.
- `push_back` / `push_front`: لەکۆتا یان سەرەتادا بچێتە ناو زنجیرە، ناوبران ڕووخسارت دەکات ئامانج ڕەستە و لە زنجیرەی تر نییە.
- `peek_front` / `peek_back`: سەرەتا و کۆتا بخوێنەوە بەبێ لابردن لە زنجیرە.
- `pop_front` / `pop_back`: لە زنجیرە دابگرێت و ئامانج ڕادەگەڕێنێتەوە.
- `remove`: لە کاتی هەویندا ئامانجی دیاریکراو دابگرێت، کاتێک لە زنجیرە نەبێت `false` دەگەڕێنێتەوە.
- `detach_all`: لە کاتی هەویندا هەموو زنجیرە وەربگرێت، زنجیرەی خۆر بەتاڵ دەبێت.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: سەنتینێل لەکۆتای زنجیرە سنووری دەرکردنەوەی ئەم خولە نیشانە دەکات، تەنیا ئەنجومەنە سەرەکییەکان دەردەخات.

`DrainGuard::new` سەنتینێل لەکۆتای زنجیرە داینێت، `pop_next` بەردۆست ئەنجومەنە سەرەکییەکان دەگەڕێنێتەوە؛ کاتێک گارد تەختەبڕ دەکرێت سەنتینێل لادەبرێت. لەماوەی دەرکردنەوەدا، ڕاپەڕاندنەوە تەنیا `push_back` یان `remove` دەتوانێت بکات، ئەنجومەنە نوێکان دوای سەنتینێل دەکەون و ئەم خولە درەنجاوترنە.

### سلۆتە لەڕێکان

`SlotState` `Free`، `Submitted`، `Waiting`، `PendingNotif`، `Completed`، `Orphan` و `OrphanNotif`ە.

`InFlightSlot` ڕەست 64 بایتە، دۆخ و نیشانەی بێ سەرچاوە لە هەمان بایت پچکێنن.

- `new`: سلۆتی بەتاڵی کۆدی دیاریکراو دروست بکات.
- `arm`: سلۆت لە بەتاڵ بچێتە `Submitted`، جۆری کار و نیشانەی یارمەتیدەر تۆمار بکات.
- `register_waker` / `complete` / `complete_notif`: هەستکردەر تۆمار بکات، تەواوبوون جێبەجێ بکات؛ کارە دوو قۆناغییەکان سەرەتا دەچنە `PendingNotif`، دووەم قۆناغ تەواو بکات پاشان بیدار بکاتەوە.
- `take_result`: دوای تەواوبوون، کۆدی ئەنجام و نیشانەی تەواوبوون وەربگرێت.
- `abandon`: کاتێک کار هەڵبوەشێنرێتەوە بارەکی بگوازێتەوە؛ بارەکی کە قەبارەکەی زەدە لە 24 بایت نەبێت و هاوڕاستیەکەی زەدە لە 8 بایت نەبێت لەناو هەڵدەگیرێت، باوەیترەکان بوکس دەکرێن، تەنەوا کاتێک تەواوبوون گەیشت تەختەبڕ دەکرێت، `true` دەگەڕێنێتەوە واتە سلۆت دەتوانرێت یەکدەم ئازاد بکرێت.
- `abandon_keep_ctx`: کاتێک کەرنڵ هێشتا پێکهاتەی سەردانی ڕوومەت هەڵگرتووبێت تەنیا دۆخ گۆڕێت، بارەکی نەنووسێت.
- `reset_free`: سلۆت بەتاڵ بکات و کۆد پێش بخات؛ کاتێک کۆد تەواو بێت ڕاپۆرت بکات نادرێتەوە.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: دۆخ، نیشانە و کۆد بخوێنەوە.
- `ctx_raw_ptr` / `raw_ctx_ptr`: ناونیشانی خاو ڕوومەت وەربگرێت؛ `gen_raw` / `is_free_raw` کۆد و دۆخی بەتاڵ بەبێ دروستکردنی سەردان بخوێنەوە.

`SlotCtx` یۆنیۆنی 32 بایتە، جیاوازی 0 لەگەڵ ناونیشانی سلۆت دەکەوێتەوە.

- `empty` / `is_inline`: ڕوومەتی بەتاڵ دروست بکات، دیار بکات بارەکی دەتوانرێت لەناو هەڵبگیرێت.
- `raw_ptr`: دیمەنی خاو 32 بایتی بۆ پلاتفۆرم بنێرە.
- `store_orphan` / `drop_orphan`: بارەکی بێ سەرچاوە بنووسە و تەختەبڕ دامەزرێنە، یان لەسەر کۆری خاوەن ئازاد بکە.

`SlotKey` لە `idx` و `r#gen` کەوتووەتەوە، `encode` / `decode` لە وشەی 64 بیت و کلیل دەگۆڕێت. `CompleteAction` `None`، `Wake` و `ReleaseSlot`ە.

### تەختەی بەشدار

`PagedSlab` بە بەشە 4KBیەکان 64 سلۆتی لەڕێ بەڕێوە دەبات، `SLOT_PER_PAGE` ژمارەی سلۆتەکانی هەموو بەشێکە، `Page` جۆری ڕوونامەی بەشە، کاتی کۆمپایل داڵە دەکات بۆ 4096 بایت و هاوڕاستی 4096.

- `new` / `with_min_keep_page`: خشتە دروست بکات، و ژمارەی کەمترین بەشی پارێزراو دیاری بکات.
- `alloc` / `free`: سلۆتی کەوتووە دابنێت و کلیل ڕادەگەڕێنێتەوە، یان بە کلیل ئازاد بکات؛ سلۆتە کە کۆدیانیان تەواوبووە ڕاتووتڕانەوە و دووبارە نادرێنە ڕوونامەی بەتاڵەوە.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: بە کلیل نیشانەی خاو، دیمەنی هاوبەش یان دیمەنی تایبەت وەربگرێت؛ کلیلە کۆنەکان `None` دەگەڕێنێنەوە.
- `reclaim_idle`: کاتژمێری نانی ڕووبەرو وەربگرێت، بەگوێرەی ئامانجی EWMA بەشە بەتاڵەکان ئازاد بکات و ژمارەی بەشەکان ڕادەگەڕێنێتەوە.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: ژمارەی سلۆتە چالاکەکان، ژمارەی بەشە چالاکەکان، بایتەکانی بڕیو و سەرەتای کۆدی بەشی نوێ.

### خشتەی ئامادەیی

`ReadyTable` لەگەڵ پۆلە 64 سلۆتەکان دۆخی ناسنامەکان دەپارێزێت، `READY_PER_SEG` ژمارەی سلۆتەکانی هەموو پۆلێکە.

- `new` / `with_min_keep_seg`: خشتە دروست بکات، و ژمارەی کەمترین پۆلی پارێزراو دیاری بکات.
- `register` / `unregister`: ناسنامە تۆمار بکات و `ReadyKey` ڕادەگەڕێنێتەوە، یان بە کلیل لاببرێت و کۆد پێش بخات؛ سلۆتە دوایینە ئازادکراوەکان پێشتر بخرێنەڕێ، باوەیترەکان کەمترین سلۆتی بەتاڵ دەگرنەوە.
- `mark_ready`: بیتی ئامادەیی و دڵنیایی بایتە خوێنانەوەکراوەکان یەکدەخاتەوە، هەستکردەرە بیدارکراوەکانی لای خوێندنەوە و نووسین ڕادەگەڕێنێتەوە.
- `take_rd_hint` / `peek_rd_hint`: دڵنیایی بایتە خوێنانەوەکراوەکان وەربگرێت یان بخوێنەوە، کلیلە کۆنەکان `None` دەگەڕێنێنەوە.
- `poll_read` / `poll_write`: کاتێک ئامادەیە ماسکی کەش دەگەڕێنێتەوە، نەئوەڵا هەستکردەری ئێستا تۆمار بکات و `Pending` ڕادەگەڕێنێتەوە؛ کلیلە کۆنەکان `Ready(None)` دەگەڕێنێنەوە.
- `clear_ready`: بیتی ئامادەیی دیاریکراو لاببڕێت؛ کاتێک بیتی خوێنانەوە سڕدرێتەوە، دڵنیایی بایتیش هەڵبوەشێنرێتەوە.
- `reclaim_idle`: پۆلە بەتاڵەکان ئازاد بکات و ژمارەی پۆلەکان ڕادەگەڕێنێتەوە، پۆلەکانی سلۆتە ڕاتووتڕاوەکان پارێزراون.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: نیشانەی خاو و ئامارە چالاکەکان.

`ReadyMask` دایکی 4 بیتە (بە `u8` پاشەکەوت دەکرێت)، `EMPTY`، `READ`، `WRITE`، `EOF` و `ERR` بیتی ڕەستن؛ `from_raw` بیتە نەناسراوەکان هەڵدەوەستێنێت، `raw`، `is_empty`، `has`، `has_any`، `union` و `without` کارلەبیری بیتی دابەش دەکات، هەروەها `BitOr`، `BitOrAssign` و `BitAnd` جێبەجێ دەکات.

`ReadyKey` لە `idx` و `r#gen` کەوتووەتەوە، `encode` / `decode` لە وشەی 64 بیت و کلیل دەگۆڕێت. کۆد زەدە لە `GEN_MAX` (2³¹ − 1) نەبێت، سلۆتەکانی کە گەیشتنە ئاستی ئەڵا کەوتن ڕاتووتڕانەوە و دووبارە نادرێنەڕێ. `ReadySlot` `new`، `r#gen`، `rd_hint` و `ready_mask` دابەش دەکات.
