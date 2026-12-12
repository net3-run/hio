[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio runtime ၏ low-memory foundation layer ဖြစ်ပြီး၊ single-core event loop အတွက် structures သုံးခု ပေးစွမ်းတယ်—intrusive wait chain၊ paged in-flight slots၊ နဲ့ descriptor readiness state ကို cache ထားတဲ့ table။

Completion-type system calls တွေက return မတိုင်မီအထိ buffer နဲ့ platform structures တွေကို ဆက်တိုက် hold ထားတယ်၊ task ကတော့ cancel ခံရနိုင်တယ်။ Scheduler က wakers တွေကို FIFO order ဖြင့် drain လုပ်ရပြီး၊ kernel က တစ်ကြိမ်တည်း report လုပ်တဲ့ edge events တွေကို user side မှာ ထားပေးရတယ်။ Structures သုံးခုလုံးက core တစ်ခုတည်းတာပါ၊ cross-thread share မလုပ်ပါ။

## Core Features

- Intrusive wait chain: `LinkNode` က 16 bytes တွက်၊ forward/backward pointers နဲ့ fixed offset ဖြင့် locate လုပ်တယ်။ List က elements တွေကို own မထားဘူး၊ `DrainGuard` က sentinel ဖြင့် reentrant-safe FIFO drain လုပ်ပေးတယ်၊ callback တွေက sentinel နောက်မှာ enqueue ဆက်လုပ်နိုင်တယ်။
- In-flight slots: `InFlightSlot` က 64 bytes အတိအကျ ဖြစ်တယ်၊ `SlotCtx` က offset 0 မှာ ရှိတယ်၊ platform overlay structures တွေက slot address ကို kernel ကို တိုက်ရိုက် hand-off လုပ်နိုင်တယ်။
- Orphan payloads: cancel ခံရတဲ့အခါ size ≤ 24 bytes နဲ့ alignment ≤ 8 bytes ရှိတဲ့ payload တွေက inline မှာ store လုပ်တယ်၊ ကျန်တာတွေက box လုပ်တယ်။ နှစ်မျိုးလုံး completion မရောက်မီအထိ release မလုပ်ဘူး၊ destructor တွေက owner core မှာ ဆက်ရှိတယ်။
- Paged board: page တစ်ခု 4KB ဖြစ်ပြီး slots ၆၄ ခု ချထားတယ်၊ two-level `u64` bitmaps တွေက `trailing_zeros` တစ်ကြိမ်စီနဲ့ empty page နဲ့ empty slot ကို ရှာတယ်။
- Adaptive reclamation: `PagedSlab::reclaim_idle` က integer EWMA ဖြင့် active slot count ကို estimate လုပ်တယ်၊ mask ကို full ထားတဲ့ page တွေပဲ release လုပ်တယ်။
- ABA prevention: reclaim လုပ်တဲ့အခါ reclaimed pages တွေရဲ့ max generation ကို monotonic `gen_floor` ကို bump လုပ်တယ်၊ new pages တွေက higher generation မှာ စတင်တယ်၊ late completions တွေက recycled slots တွေကို hit မလုပ်တော့ဘူး။
- Readiness cache: `ReadySlot` က 48 bytes ထက် မကျော်ဘူး၊ `ReadyMask`၊ readable byte count နဲ့ read/write နှစ်ဘက်လုံးရဲ့ wakers တွေကို save လုပ်တယ်။ Segment reclamation လည်း slots တွေ full empty ဖြစ်ဖို့ လိုတယ်။
- Single-comparison liveness check: slots တွေက generation ကို 64-bit word ၏ low 32 bits မှာ တိုက်ရိုက် ထားတယ်၊ MSB ကို free flag အဖြစ် reserve လုပ်တယ်။ `GEN_MAX` ကို ကျော်တဲ့ keys တွေကို ပထမဆုံး reject လုပ်တယ်၊ comparison တစ်ကြိမ်နဲ့ liveness ဆုံးဖြတ်နိုင်တယ်၊ free slots၊ retired slots၊ empty directory entries တွေက key တစ်ခုခုနဲ့တင် မ match တော့ဘူး၊ late events နဲ့ forged keys တွေက ဝင်ရောက်နိုင်တော့ မပြန်တော့ဘူး။
- Recent slot cache: ယခင် မကြာမီ deliver လုပ်ထားသို့မဟုတ် free လုပ်ထားတဲ့ slots တွေရဲ့ address နဲ့ key တွေက table မှာ ဆက်ရှိတယ်။ Registration နဲ့ deregistration တွေက directory ကို မဖတ်ဘူး၊ bitmaps တွေကိုလည်း မသေတ္တာပါ။ Connection close လုပ်တဲ့အခါ hit ခံရတာက accept လုပ်တဲ့အခါ warm-up လုပ်ထားတဲ့ cache line ပါ။
- No external dependencies: std lib နဲ့ `hio_trait` layout assertions တွေသာသုံးတယ်၊ locks၊ atomics၊ cross-core shared types တွေ မထည့်ပါ။
- Compile-time layout: key structures တွေက `assert_size!` နဲ့ `assert_align!` ဖြင့် byte size နဲ့ alignment ကို fix လုပ်ထားတယ်။

## File Layout

- `src/lib.rs` မှာ module exports တွေရှိပြီး၊ public types တွေလုံးကို crate root မှာ import လုပ်ထားတယ်။
- `src/list.rs` မှာ `LinkNode`၊ `IntrusiveList` နဲ့ `DrainGuard` တွေရှိတယ်။
- `src/slot.rs` မှာ 64-byte `InFlightSlot`၊ generation key နဲ့ orphan payload context တွေရှိတယ်။
- `src/paged.rs` မှာ 4KB pages၊ two-level bitmaps နဲ့ page-level reclamation တွေရှိတယ်။
- `src/ready.rs` မှာ 48 bytes အတွင်း readiness slots၊ segment directory နဲ့ readiness cache တွေရှိတယ်။
- `examples/slab_basic.rs` မှာ complete runnable demo ရှိတယ်။

## Usage and Interface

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

Complete demo ကို [examples/slab_basic.rs](../../examples/slab_basic.rs) မှာ ရှာနိုင်တယ်။

## Interface

### Intrusive List

`LinkTarget` က embedded `LinkNode` ၏ byte offset `NODE_OFFSET` ကို ဖော်ပြတယ်။ Value က chain ဝင်ပြီးသွားရင် fixed address ကို ထိန်းသိမ်းရမယ်၊ demo က `Box` နဲ့ pin ဖြင့် ဒါကို ဖြစ်စေတယ်။

`IntrusiveList<T>` က elements တွေကို own မထားဘူး၊ node pointers တွေကို rewrite လုပ်တာမျှ သာရှိတယ်။

- `new` / `is_empty`: empty chain တစ်ခုလုပ်ပြီး empty ဖြစ်မဖြစ် စစ်ဆေးတယ်။
- `push_back` / `push_front`: tail သို့မဟုတ် head မှာ enqueue လုပ်တယ်၊ caller က target က fixed ဖြစ်ပြီး တခြား chain မှာ မပါဘူးလို့ guarantee လုပ်ရတယ်။
- `peek_front` / `peek_back`: front/back targets တွေကို chain ကနေ မထုတ်ဘဲ read လုပ်တယ်။
- `pop_front` / `pop_back`: chain ကနေ ထုတ်ပြီး target ကို return လုပ်တယ်။
- `remove`: O(1) ဖြင့် target သတ်မှတ်အနေနဲ့ remove လုပ်တယ်၊ chain မှာ မရှိရင် `false` ပြန်တယ်။
- `detach_all`: O(1) ဖြင့် chain တစ်ခုလုံးကို ယူမယ်၊ original chain က empty ဖြစ်သွားမယ်။
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinel က chain tail မှာ drain boundary ကို mark လုပ်တယ်၊ sentinel ကို ခြံ့ elements တွေပဲ pop လုပ်တယ်။

`DrainGuard::new` က chain tail မှာ sentinel push လုပ်တယ်၊ `pop_next` က sentinel ကို ခြံ့ elements တွေကို ချဉ်းချင်းနဲ့ return လုပ်တယ်။ Guard က drop တဲ့အခါ sentinel ကို remove လုပ်တယ်။ Drain လုပ်နေစဉ် callback တွေက `push_back` သို့မဟုတ် `remove` ပဲ လုပ်နိုင်တယ်၊ new elements တွေက sentinel နောက်မှာ ခံမယ်၊ လက်ရှိ round ကို မဆက်လက်စေဘူး။

### In-Flight Slots

`SlotState` တွေက `Free`၊ `Submitted`၊ `Waiting`၊ `PendingNotif`၊ `Completed`၊ `Orphan` နဲ့ `OrphanNotif` တွေဖြစ်တယ်။

`InFlightSlot` က 64 bytes အတိအကျ ဖြစ်တယ်၊ state နဲ့ orphan flag ကို တစ် byte တစ်ခုတည်းမှာ pack လုပ်ထားတယ်။

- `new`: generation သတ်မှတ်ပြီး idle slot တစ်ခုလုပ်တယ်။
- `arm`: slot က idle ကနေ `Submitted` သို့သွားတယ်၊ operation type နဲ့ auxiliary flag ကို record လုပ်တယ်။
- `register_waker` / `complete` / `complete_notif`: waker ကို register လုပ်တယ်၊ completion ကို apply လုပ်တယ်။ Two-phase operations တွေက `PendingNotif` ကို စပြီးဝင်တယ်၊ phase ၂ completion ဖြစ်မှ wake လုပ်တယ်။
- `take_result`: completion ဖြစ်ပြီးတဲ့အခါ result code နဲ့ completion flag ကို take out လုပ်တယ်။
- `abandon`: task က discard ခံရတဲ့အခါ payload ကို hand-off လုပ်တယ်။ Size ≤ 24 bytes နဲ့ alignment ≤ 8 bytes ရှိတဲ့ payload တွေက inline မှာ store လုပ်တယ်၊ ကျန်တာတွေက box လုပ်တယ်။ Completion မရောက်မီအထိ မdestruct ဖြစ်ဘူး၊ `true` return ခံရရင် slot ကို ပိုင်းချက်ချင်း release လုပ်နိုင်တယ်။
- `abandon_keep_ctx`: kernel က context overlay structure ကို hold ထားနေမယ်ဆိုရင် state ပဲ change လုပ်တယ်၊ payload ကို မရေးဘူး။
- `reset_free`: slot ကို clear လုပ်ပြီး generation ကို advance လုပ်တယ်။ Generation ကို exhaust ခံရရင် not reusable လို့ report လုပ်တယ်။
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: state၊ flag နဲ့ generation တွေကို read လုပ်တယ်။
- `ctx_raw_ptr` / `raw_ctx_ptr`: context raw address ကို ရယူတယ်။ `gen_raw` / `is_free_raw` က reference ဖွဲ့မတည်ဘဲ generation နဲ့ free state ကို read လုပ်တယ်။

`SlotCtx` က 32-byte union ဖြစ်တယ်၊ offset 0 က slot address နဲ့ coincide လုပ်တယ်။

- `empty` / `is_inline`: empty context တစ်ခုလုပ်ပြီး payload က inline လုပ်လို့ရမလား စစ်ဆေးတယ်။
- `raw_ptr`: platform ကို raw 32-byte view ကို hand-off လုပ်တယ်။
- `store_orphan` / `drop_orphan`: orphan payload ကို write လုပ်ပြီး destructor ကို install လုပ်တယ်၊ သို့မဟုတ် owner core မှာ release လုပ်တယ်။

`SlotKey` က `idx` နဲ့ `r#gen` တွေနဲ့ ဖွဲ့ထားတယ်၊ `encode` / `decode` က 64-bit word နဲ့ key ကို convert လုပ်တယ်။ `CompleteAction` တွေက `None`၊ `Wake` နဲ့ `ReleaseSlot` တွေဖြစ်တယ်။

### Paged Board

`PagedSlab` က 4KB pages မှာ in-flight slots ၆၄ ခုကို manage လုပ်တယ်၊ `SLOT_PER_PAGE` က page တစ်ခုအတွက် slots count ဖြစ်တယ်၊ `Page` က page layout type ဖြစ်ပြီး compile-time မှာ 4096 bytes နဲ့ alignment 4096 ဖြစ်ကြောင်း assert လုပ်ထားတယ်။

- `new` / `with_min_keep_page`: table တစ်ခုလုပ်ပြီး minimum pages count ကို set လုပ်တယ်။
- `alloc` / `free`: loaded slot ကို allocate လုပ်ပြီး key ကို return လုပ်တယ်၊ သို့မဟုတ် key ဖြင့် free လုပ်တယ်။ Generation ကို exhaust ခံရတဲ့ slots တွေက retire လုပ်တယ်၊ free bitmap ကို ပြန်မဝင်တော့ဘူး။
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: key ဖြင့် raw pointer၊ shared view၊ သို့မဟုတ် exclusive view ကို get လုပ်တယ်။ Expired keys တွေက `None` ပြန်တယ်။
- `reclaim_idle`: monotonic nanosecond clock ကို accept လုပ်တယ်၊ EWMA target ဖြင့် full empty pages တွေကို release လုပ်ပြီး page count ကို return လုပ်တယ်။
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: active slots count၊ active pages count၊ allocated bytes၊ နဲ့ new pages generation floor တွေ။

### Readiness Table

`ReadyTable` က segments တစ်ခုချင်းမှာ slots ၆၄ ခုနဲ့ descriptor state တွေကို store လုပ်တယ်၊ `READY_PER_SEG` က segment တစ်ခုအတွက် slots count ဖြစ်တယ်။

- `new` / `with_min_keep_seg`: table တစ်ခုလုပ်ပြီး minimum segments count ကို set လုပ်တယ်။
- `register` / `unregister`: descriptor ကို register လုပ်ပြီး `ReadyKey` ကို return လုပ်တယ်၊ သို့မဟုတ် key ဖြင့် unregister လုပ်ပြီး generation ကို advance လုပ်တယ်။ ယခင် မကြာမီ free လုပ်ထားတဲ့ slots တွေကို ပထမဆုံး deliver လုပ်တယ်၊ ကျန်တာတွေက lowest free slot ကို take လုပ်တယ်။
- `mark_ready`: readiness bits နဲ့ readable byte hint ကို merge လုပ်ပြီး read/write နှစ်ဘက်လုံးရဲ့ wakers တွေကို return လုပ်တယ်။
- `take_rd_hint` / `peek_rd_hint`: readable byte hint ကို take သို့မဟုတ် read လုပ်တယ်၊ expired keys တွေက `None` ပြန်တယ်။
- `poll_read` / `poll_write`: ready ဖြစ်ရင် cached mask ကို return လုပ်တယ်၊ မဖြစ်ရင် current waker ကို register လုပ်ပြီး `Pending` ပြန်တယ်။ Expired keys တွေက `Ready(None)` ပြန်တယ်။
- `clear_ready`: readiness bit သတ်မှတ်အနေနဲ့ remove လုပ်တယ်။ Readable bit ကို clear လုပ်ရင် byte hint ကိုလည်း discard လုပ်တယ်။
- `reclaim_idle`: full empty segments တွေကို release လုပ်ပြီး segment count ကို return လုပ်တယ်၊ retired slots ပါတဲ့ segments တွေက ဆက်ရှိတယ်။
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: raw pointer နဲ့ active statistics တွေ။

`ReadyMask` က closed 4-bit set ဖြစ်တယ်（`u8` ဖြင့် store လုပ်ထားတယ်），`EMPTY`၊ `READ`၊ `WRITE`၊ `EOF` နဲ့ `ERR` တွေက fixed bits တွေဖြစ်တယ်။ `from_raw` က unknown bits တွေကို discard လုပ်တယ်၊ `raw`၊ `is_empty`၊ `has`၊ `has_any`၊ `union` နဲ့ `without` တွေက bit operations တွေကို provide လုပ်တယ်၊ `BitOr`၊ `BitOrAssign` နဲ့ `BitAnd` တွေကိုလည်း implement လုပ်ထားတယ်။

`ReadyKey` က `idx` နဲ့ `r#gen` တွေနဲ့ ဖွဲ့ထားတယ်၊ `encode` / `decode` က 64-bit word နဲ့ key ကို convert လုပ်တယ်။ Generation က `GEN_MAX`（2³¹ − 1）ကို မကျော်ဘူး၊ ceiling ကို ရောက်တဲ့ slots တွေက retire လုပ်ပြီး deliver မလုပ်တော့ဘူး။ `ReadySlot` က `new`၊ `r#gen`၊ `rd_hint` နဲ့ `ready_mask` တွေကို provide လုပ်တယ်။
