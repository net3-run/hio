[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

የ hio ማሄጃ ጊዜ ዝቅተኛ ማህደረ ትውስታ የሚጠቀም መሠረታዊ ንብረት ሲሆን፣ ለነጠላ ኮር የክስተት ዑደት ሦስት አወቃቀሮችን ይሰጣል፡ ገባር የመጠባበቂያ ሰንሰለት፣ በገጾች የሚተዳደሩ በሂደት ላይ ያሉ ስሎቶች፣ እና የመግለጫዎችን የዝግጁነት ሁኔታ ካሽ የሚያደርግ ሠንጠረዥ。

ማጠናቀቂያ-ተኮር የስርዓት ጥሪዎች ከመመለሳቸው በፊት ባፈሮችንና የመድረክ አወቃቀሮችን ይዘው ይቆያሉ፣ ሥራዎቹ ግን አስቀድመው ሊሰረዙ ይችላሉ፤ አቀናባሪውም ማነቃቂያዎችን በመጀመሪያ-የገባ-መጀመሪያ-የሚወጣ ቅደም ተከተል ሙሉ በሙሉ ማውጣት፣ እንዲሁም ኮርነሉ አንድ ጊዜ ብቻ የሚያመላክታቸውን የዳር ክስተቶች በተጠቃሚ ጎን ማቆየት አለበት። ሦስቱም አወቃቀሮች ለአንድ ኮር ብቻ ናቸው፤ በትሬዶች መካከል አይጋሩም。

## ዋና ባሕሪያት

- ገባር የመጠባበቂያ ሰንሰለት፡ `LinkNode` 16 ባይቶችን ይይዛል፤ አቀማመጡ በፊትና በኋላ ጠቋሚዎችና በቋሚ ኦፍሰት ይወሰናል፤ ሰንሰለቱ ንጥሎችን አይይዝም፣ `DrainGuard` ደግሞ ሰንቲነል በመጠቀም ለዳግም መግባት ደህንነቱ የተጠበቀ፣ በመጀመሪያ-የገባ-መጀመሪያ-የሚወጣ ቅደም ተከተል ማሟጠጥ ያደርጋል፤ መላሽ ጥሪዎች ከሰንቲነሉ በኋላ ማስገባትን መቀጠል ይችላሉ。
- በሂደት ላይ ያለ ስሎት፡ `InFlightSlot` በትክክል 64 ባይት ነው፣ `SlotCtx` በኦፍሰት 0 ይገኛል፤ የመድረክ ኦቨርሌይ አወቃቀሩ የስሎቱን አድራሻ በቀጥታ ለኮርነሉ መስጠት ይችላል。
- ወላጅ-አልባ ጭነቶች፡ ሲሰረዝ፣ መጠናቸው ከ24 ባይት እና አሰላለፋቸው ከ8 ባይት የማይበልጡ ጭነቶች ኢንላይን ይቀመጣሉ፣ ቀሪዎቹ ደግሞ በሳጥን ውስጥ ይቀመጣሉ፤ ሁለቱም ማጠናቀቂያው ሲደርስ ብቻ ይለቀቃሉ፤ ማጥፋታቸውም አሁን በባለቤቱ ኮር ላይ ይከናወናል。
- የገጽ ስላብ፡ እያንዳንዱ ገጽ 4KB ሲሆን 64 ስሎቶችን ይይዛል፤ ሁለት-ደረጃ `u64` ቢትካርታዎች እያንዳንዳቸው አንድ `trailing_zeros` በመጠቀም ከንቱ ገጽና ከንቱ ስሎት ያገኛሉ。
- ራስ-ሰር መልሶ ማግኘት፡ `PagedSlab::reclaim_idle` በኢንቲጀር EWMA የንቁ ስሎቶችን ብዛት ይገምታል፤ ማስኩ ሙሉ በሙሉ የተሞላባቸውን ገጾች ብቻ ይለቃል。
- የ ABA መከላከያ፡ የተመለሱ ገጾች ከፍተኛ ትውልድ ሞኖቶኒክ የሆነውን `gen_floor` ያነሳል፤ አዲስ ገጾች ከከፍተኛ ትውልድ ይጀምራሉ፣ ዘግይቶ የመጣ ማጠናቀቂያም እንደገና ጥቅም ላይ የዋለ ስሎት አይመታም。
- ዝግጁነት ካሽ፡ `ReadySlot` ከ48 ባይት አይበልጥም፤ `ReadyMask`ን፣ የሊነበቡ የሚችሉ ባይቶችን ብዛት እና በንባብና በጽሕፈት ጎን ያሉትን ማነቃቂያዎች ያስቀምጣል፤ የክፍል መልሶ ማግኘትም ስሎቶቹ ሁሉ ከንቱ መሆናቸውን ይጠይቃል。
- በአንድ ንጽጽር የመኖር ፍተሻ፡ ስሎቱ ትውልዱን እንዳለ በ64-ቢት ቃል ዝቅተኛዎቹ 32 ቢቶች ውስጥ ያስቀምጣል፤ ከፍተኛው ቢት ለከንቱነት ምልክት ይቀመጣል፤ ከ `GEN_MAX` በላይ የሆኑ ቁልፎች አስቀድመው ይከልከላሉ፣ በአንድ ንጽጽር ብቻ ሕይወት ያለው መሆኑን መወሰን ይቻላል። ከንቱ ስሎቶች፣ የተወገዱ ስሎቶችና ከንቱ የዝርዝር ግቤቶች ለማንኛውም ቁልፍ አይመሳሰሉም፤ ዘግይተው የመጡ ክስተቶችና የተሠሩ ቁልፎች መግባት አይችሉም。
- የቅርብ ጊዜ ስሎት ካሽ፡ በቅርቡ የተሰጠ ወይም የተለቀቀ ስሎት ከአድራሻውና ቁልፉ ጋር በሠንጠረዡ ውስጥ ይቆያል፤ ምዝገባውና ምዝገባ-ማውጣቱ ዝርዝሩን አያነብቡም፣ ቢትካርታውንም አይነኩም፤ ግንኙነቱ ሲዘጋ፣ ግንኙነቱ በሚቀበልበት ጊዜ አስቀድሞ የተሞቀውን ተዛማጅ የካሽ መስመር ይመታል。
- ውጫዊ ጥገኛነቶች የሉም፡ የመደበኛ ቤተ-መጽሐፍትንና የ `hio_trait` አቀማመጥ ማረጋገጫዎችን ብቻ ይጠቀማል፤ መቆለፊያዎችን፣ አቶሚክ ዓይነቶችን ወይም በኮሮች መካከል የሚጋሩ ዓይነቶችን አያመጣም。
- የኮምፓይል ጊዜ አቀማመጥ፡ የቁልፍ አወቃቀሮች የባይት መጠናቸውና አሰላለፋቸው በ `assert_size!` እና በ `assert_align!` ቋሚ ይደረጋል。

## የፋይል አቀማመጥ

- `src/lib.rs`፡ የሞጁል ውጭ መላኪያዎች፤ ሁሉም ሕዝባዊ ዓይነቶች ከ crate ሥር ይገባሉ。
- `src/list.rs`፡ `LinkNode`፣ `IntrusiveList` እና `DrainGuard`。
- `src/slot.rs`፡ 64 ባይት `InFlightSlot`፣ የትውልድ ቁልፍና የወላጅ-አልባ ጭነት አውድ。
- `src/paged.rs`፡ 4KB ገጾች፣ ሁለት-ደረጃ ቢትካርታና በገጽ ደረጃ መልሶ ማግኘት。
- `src/ready.rs`፡ ከ48 ባይት በታች ያለ የዝግጁነት ስሎት፣ የክፍል ዝርዝርና የዝግጁነት ካሽ。
- `examples/slab_basic.rs`፡ ሙሉ፣ ሊሠራ የሚችል ማሳያ。

## አጠቃቀምና በይነገጽ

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

ሙሉውን ማሳያ [examples/slab_basic.rs](../../examples/slab_basic.rs) ይመልከቱ。

## በይነገጽ

### ገባር የተያያዘ ዝርዝር

`LinkTarget` የተካተተውን `LinkNode` የባይት ኦፍሰት `NODE_OFFSET` ይገልጣል፤ እሴቱ አንዴ ወደ ሰንሰለቱ ከገባ በኋላ ቋሚ አድራሻ መያዝ አለበት፤ ማሳያው ይህንን `Box`ና pin በመጠቀም ያደርጋል。

`IntrusiveList<T>` ንጥሎችን አይይዝም፤ የኖድ ጠቋሚዎችን ብቻ ይቀይራል。

- `new` / `is_empty`፡ ከንቱ ሰንሰለት መፍጠርና ከንቱ መሆኑን መፈተሽ。
- `push_back` / `push_front`፡ በጫፍ ወይም በፊት ወደ ሰንሰለቱ ያስገባል፤ አጥሪው ዒላማው ቋሚ መሆኑንና ወደ ሌላ ሰንሰለት ያለመገባቱን ዋስትና ይሰጣል。
- `peek_front` / `peek_back`፡ ከሰንሰለቱ ሳያወጡ የመጀመሪያውንና የመጨረሻውን ዒላማ ያነባሉ。
- `pop_front` / `pop_back`፡ ከሰንሰለቱ ያወጣሉና ዒላማውን ይመልሳሉ。
- `remove`፡ የተገለጠለውን ዒላማ በቋሚ ጊዜ ያወጣል፤ ወደ ሰንሰለቱ ካልገባ `false` ይመልሳል。
- `detach_all`፡ መላውን ሰንሰለት በቋሚ ጊዜ ይወስዳል፤ የቀደመው ሰንሰለት ከንቱ ይሆናል。
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`፡ ሰንቲነሉ በሰንሰለቱ ጫፍ የዚህን ዙር ማሟጠጥ ወሰን ይሰማል፤ ከሰንቲነሉ በፊት ያሉትን ንጥሎች ብቻ ያወጣል。

`DrainGuard::new` በሰንሰለቱ ጫፍ ሰንቲነል ይያዛል፣ `pop_next` ደግሞ ከሰንቲነሉ በፊት ያሉትን ንጥሎች በተከታታይ ይመልሳል፤ ጠባቂው ሲጠፋ ሰንቲነሉን ያወጣል። ማሟጠጥ በሚካሄድበት ጊዜ መላሽ ጥሪዎች `push_back` ወይም `remove` ብቻ ማድረግ ይችላሉ፤ አዲስ ንጥሎች ከሰንቲነሉ በኋላ ይውላሉ፣ የዚህን ዙር አያራዝሙም。

### በሂደት ላይ ያለ ስሎት

`SlotState` `Free`፣ `Submitted`፣ `Waiting`፣ `PendingNotif`፣ `Completed`፣ `Orphan` እና `OrphanNotif` ናቸው。

`InFlightSlot` ቋሚ 64 ባይት ነው፤ ሁኔታውና የወላጅ-አልባ ምልክቱ በአንድ ባይት ውስጥ ተጭነው ይቀመጣሉ。

- `new`፡ የተሰጠ ትውልድ ያለው ከንቱ ስሎት ይፈጥራል。
- `arm`፡ ስሎቱ ከከንቱ ወደ `Submitted` ይሸጋገራል፤ የኦፕሬሽኑን ዓይነትና የተረዳዳሢ ምልክቶችን ይመዘግባል。
- `register_waker` / `complete` / `complete_notif`፡ ማነቃቂያውን መመዝገብና ማጠናቀቂያውን መተግበር፤ ሁለት-ደረጃ ኦፕሬሽኖች መጀመሪያ ወደ `PendingNotif` ይገባሉ፣ ሁለተኛው ደረጃ ሲያበቃ ነው የሚያነቁት。
- `take_result`፡ ከተጠናቀቀ በኋላ የውጤቱን ኮድና የማጠናቀቂያ ምልክቶችን ይወስዳል。
- `abandon`፡ ሥራው ሲጣል ጭነቱን ያስረክባል፤ መጠናቸው ከ24 ባይት እና አሰላለፋቸው ከ8 ባይት የማይበልጡ ጭነቶች ኢንላይን ይቀመጣሉ፣ ቀሪዎቹ ደግሞ በሳጥን ውስጥ ይቀመጣሉ፤ ማጠናቀቂያው ሲደርስ ብቻ ይጠፋሉ፤ `true` መመለሱ ስሎቱ ወዲያውኑ መለቀቅ እንደሚችል ያመላክታል。
- `abandon_keep_ctx`፡ ኮርነሉ የአውድ ኦቨርሌይ አወቃቀሩን አሁንም ሲይዝ ሁኔታውን ብቻ ይለውጣል፤ ጭነት አይጽፍም。
- `reset_free`፡ ስሎቱን ያጸዳልና ትውልዱን ያሳድጋል፤ ትውልዱ ሲያልቅ እንደገና ጥቅም ላይ መዋል እንደማይችል ያመላክታል。
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`፡ ሁኔታውን፣ ምልክቶቹንና ትውልዱን ያነባሉ。
- `ctx_raw_ptr` / `raw_ctx_ptr`፡ የአውዱን ጥሬ አድራሻ ያገኛሉ፤ `gen_raw` / `is_free_raw` ደግሞ ማጣቀሻ ሳይፈጥሩ ትውልዱንና ከንቱነትን ያነባሉ。

`SlotCtx` 32 ባይት ዩኒየን ነው፤ ኦፍሰት 0 ከስሎቱ አድራሻ ጋር ይገጣጠማል。

- `empty` / `is_inline`፡ ከንቱ አውድ መፍጠርና ጭነቱ ኢንላይን መቀመጥ እንደሚችል መወሰን。
- `raw_ptr`፡ ለመድረኩ የሚሰጥ ጥሬ 32-ባይት እይታ。
- `store_orphan` / `drop_orphan`፡ የወላጅ-አልባ ጭነት መጻፍና ማጥፊያ መጫን፣ ወይም በባለቤቱ ኮር ላይ መለቀቅ。

`SlotKey` ከ `idx` እና `r#gen` የተ formed ነው፣ `encode` / `decode` በ64-ቢት ቃልና በቁልፍ መካከል ይለውጣሉ። `CompleteAction` `None`፣ `Wake` እና `ReleaseSlot` ናቸው。

### የገጽ ስላብ

`PagedSlab` በ4KB ገጾች 64 በሂደት ላይ ያሉ ስሎቶችን ያስተዳድራል፣ `SLOT_PER_PAGE` በአንድ ገጽ ያለውን የስሎቶች ብዛት ይገልጣል፣ `Page` ደግሞ የገጽ አቀማመጥ ዓይነት ነው፤ በኮምፓይል ጊዜ 4096 ባይት መሆኑንና አሰላለፉ 4096 መሆኑን በማረጋገጫ ያረጋግጣል。

- `new` / `with_min_keep_page`፡ ሠንጠረዥ መፍጠርና ቢያንስ መቆየት ያለባቸውን ገጾች ብዛት መወሰን。
- `alloc` / `free`፡ የተጫነ ስሎት መመደብና ቁልፍ መመለስ፣ ወይም በቁልፍ መለቀቅ፤ ትውልድ ያለቀበት ስሎት ይወገዳል፤ ወደ ከንቱ ቢትካርታ አይመለስም。
- `get_ptr_checked` / `get_checked` / `get_checked_mut`፡ በቁልፍ ጥሬ ጠቋሚ፣ የጋራ እይታ ወይም ልዩ እይታ ማግኘት፤ ጊዜያቸው ያለፈባቸው ቁልፎች `None` ይመልሳሉ。
- `reclaim_idle`፡ ሞኖቶኒክ የናኖሰከንድ ሰዓት ይቀበላል፤ በ EWMA ዒላማ መሠረት ሙሉ በሙሉ ከንቱ የሆኑ ገጾችን ይለቃልና የገጾቹን ብዛት ይመልሳል。
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`፡ የንቁ ስሎቶች ብዛት፣ የንቁ ገጾች ብዛት፣ የተያዙ ባይቶችና የአዲስ ገጾች የትውልድ መነሻ。

### የዝግጁነት ሠንጠረዥ

`ReadyTable` በ64 ስሎቶች ያሉት ክፍሎች የመግለጫዎችን ሁኔታ ያስቀምጣል፣ `READY_PER_SEG` በአንድ ክፍል ያለውን የስሎቶች ብዛት ይገልጣል。

- `new` / `with_min_keep_seg`፡ ሠንጠረዥ መፍጠርና ቢያንስ መቆየት ያለባቸውን ክፍሎች ብዛት መወሰን。
- `register` / `unregister`፡ መግለጫ መመዝገብና `ReadyKey` መመለስ፣ ወይም በቁልፍ ምዝገባ ማውጣትና ትውልድ ማሳደግ፤ በቅርቡ የተለቀቀው ስሎት ቅድሚያ ይሰጣል፤ በቀሪዎቹ ጊዜ ዝቅተኛው ከንቱ ስሎት ይወሰዳል。
- `mark_ready`፡ የዝግጁነት ቢቶችንና የሊነበቡ የሚችሉ ባይቶችን ማመላከቻ ያዋህዳል፤ ከንባብና ከጽሕፈት ጎን የተነቁትን ማነቃቂያዎች ይመልሳል。
- `take_rd_hint` / `peek_rd_hint`፡ የማንበብ ባይቶችን ማመላከቻ መውሰድ ወይም ማንበብ፤ ጊዜያቸው ያለፈባቸው ቁልፎች `None` ይመልሳሉ。
- `poll_read` / `poll_write`፡ ቀድሞ ዝግጁ ከሆነ ካሽ የተደረገውን ማስክ ይመልሳሉ፣ ካልሆነ ግን የአሁኑን ማነቃቂያ ይመዘግባሉና `Pending` ይመልሳሉ፤ ጊዜያቸው ያለፈባቸው ቁልፎች `Ready(None)` ይመልሳሉ。
- `clear_ready`፡ የተገለጠሉትን የዝግጁነት ቢቶች ያወግዳል፤ የማንበብ ቢቱን ሲያጸዳ የባይት ማመላከቻውንም አብሮ ይጥላል。
- `reclaim_idle`፡ ሙሉ በሙሉ ከንቱ የሆኑ ክፍሎችን ይለቃልና የክፍሎቹን ብዛት ይመልሳል፤ የተወገዱ ስሎቶች ያሏቸው ክፍሎች ይቆያሉ。
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`፡ ጥሬ ጠቋሚና የንቁ ስታቲስቲክስ。

`ReadyMask` የተዘጋ 4-ቢት ስብስብ ነው (በ `u8` ይቀመጣል)፣ `EMPTY`፣ `READ`፣ `WRITE`፣ `EOF` እና `ERR` ቋሚ ቢቶች ናቸው፤ `from_raw` ያልታወቁ ቢቶችን ይጥላል፣ `raw`፣ `is_empty`፣ `has`፣ `has_any`፣ `union` እና `without` የቢት ኦፕሬሽኖችን ይሰጣሉ፤ በተጨማሪም `BitOr`፣ `BitOrAssign` እና `BitAnd` ይተገብራሉ。

`ReadyKey` ከ `idx` እና `r#gen` የተ formed ነው፣ `encode` / `decode` በ64-ቢት ቃልና በቁልፍ መካከል ይለውጣሉ። ትውልዱ ከ `GEN_MAX` (2³¹ − 1) አይበልጥም፤ ወደ ከፍተኛው ደረጃ የደረሱ ስሎቶች ከተወገዱ በኋላ እንደገና አይሰጡም። `ReadySlot` `new`፣ `r#gen`፣ `rd_hint` እና `ready_mask` ይሰጣል。
