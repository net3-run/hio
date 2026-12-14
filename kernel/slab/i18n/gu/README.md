[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio runtime નું નીચ્ચ મેમોરી પાયાનું સ્તર, એકલ કોર ઇવેન્ટ લૂપ માટે ત્રણ માળખાં: intrusive wait chain, paging વાળા in-flight slots, અને ready-state cache માટેની descriptor table.

Completion-type system calls પરત થતી પહેલાં buffer અને platform structure જાળવી રાખે છે, પરંતુ task પહેલાં cancel થઈ શકે; scheduler ને પણ FIFO ક્રમમાં wakers drain કરવા પડે, અને kernel દ્વારા માત્ર એક વાર report કરવામાં આવેલા edge events ને user-side પર રાખવાં. ત્રણેય માળખાં માત્ર એક જ core નાં છે, thread વચ્ચે share થતાં નથી.

## મુખ્ય લાક્ષણિકતાઓ

- Intrusive wait chain: `LinkNode` 16 bytes, front/back pointer અને fixed offset વડે; chain elements ને own કરતું નથી, `DrainGuard` sentinel દ્વારા reentrant-safe FIFO drain, callback sentinel ની પછી પણ enqueue કરી શકે.
- In-flight slots: `InFlightSlot` ચોક્કસ 64 bytes, `SlotCtx` offset 0 પર, platform override structure slot address kernel ને direct પાડી શકે.
- Orphan payload: cancel થતાં, size 24 bytes કેમંદ અને alignment 8 bytes કેમંદ ના payload inline store થાય, અન્ય payload box થાય; બંને completion આવે ત્યારે જ free થાય, destructor owner core પર રહે.
- Paged board: દરેક page 4KB, 64 slots, two-level `u64` bitmap દરેક એક વાર `trailing_zeros` વડે free page અને free slot શોધે.
- Adaptive reclamation: `PagedSlab::reclaim_idle` integer EWMA વડે active slot count estimate કરે, માત્ર full mask ના pages free કરે.
- ABA prevention: reclaimed page નું max generation monotonic `gen_floor` ઉપર લઈ જાય, નવી pages ઉપલા generation થી શરૂ થાય, late completion reused slot ને hit નથી કરતું.
- Ready cache: `ReadySlot` 48 bytes કેમંદ, `ReadyMask`, readable bytes count અને read/write બંને side ના wakers store કરે; segment reclamation પણ slots બધા ખાલી હોવાનું demand કરે.
- Single-compare liveness check: slot generation ને 64-bit word ના lower 32 bits માં રાખે, MSB free flag તરીકે; `GEN_MAX` થી વધુ keys આગળ reject થાય, એક જ compare થી liveness decide થાય, free slots, retired slots અને empty directory entries કોઈ પણ key સાથે match નથી, late events અને forged keys અંદર ન આવે.
- Recent slot cache: recent deliver/freed slot, address અને key સાથે table માં રહે, તેનું register/deregister directory નાંખતું નથી, bitmap ને પડતું નથી; connection close થતી વખતે hit થતી cache line accept connection થતી વખતે warm થયેલી એ જ છે.
- No external dependencies: માત્ર standard library અને `hio_trait` ની layout assertions વાપરે, lock, atomic અથવા cross-core shared types નાં નથી.
- Compile-time layout: key structures ને `assert_size!` અને `assert_align!` વડે fixed byte size અને alignment.

## ફાઈલ લેઆઉટ

- `src/lib.rs`: module exports, public types બધા crate root થી import.
- `src/list.rs`: `LinkNode`, `IntrusiveList` અને `DrainGuard`.
- `src/slot.rs`: 64-byte `InFlightSlot`, generation key અને orphan payload context.
- `src/paged.rs`: 4KB pages, two-level bitmaps અને page-level reclamation.
- `src/ready.rs`: 48-byte કેમંદ ready slots, segment directory અને ready cache.
- `examples/slab_basic.rs`: સંપૂર્ણ runnable demo.

## વાપરવાનું અને interface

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

સંપૂર્ણ demo માટે [examples/slab_basic.rs](../../examples/slab_basic.rs) જુઓ.

## Interface

### Intrusive linked list

`LinkTarget` embedded `LinkNode` નું byte offset `NODE_OFFSET` સૂચવે; value એકવાર chain માં આવ્યા પછી fixed address રાખવી પડે, demo માટે `Box` plus pin વડે.

`IntrusiveList<T>` elements ને own કરતું નથી, માત્ર node pointer ની rewrite.

- `new` / `is_empty`: empty chain બનાવે અને empty check.
- `push_back` / `push_front`: end અથવા head પર chain માં, caller target fixed છે અને અન્ય chain માં નથી એ confirm કરે.
- `peek_front` / `peek_back`: head/end target વાંચે chain થી remove નથી.
- `pop_front` / `pop_back`: chain થી remove અને target return.
- `remove`: constant time માં specified target remove, chain માં ન હોય તો `false` return.
- `detach_all`: constant time માં પૂરો chain લઈ જાય, original chain ખાલી.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinel chain ના end માં current round drain boundary mark, sentinel પહેલાના elements જ pop.

`DrainGuard::new` chain ના end પર sentinel attach, `pop_next` sentinel પહેલાના elements sequential return; guard drop થતી વખતે sentinel remove. drain દરમિયાન callback માત્ર `push_back` અથવા `remove` કરી શકે, નવા elements sentinel પછી પડે, current round લાંબી ન થાય.

### In-flight slots

`SlotState` છે `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` અને `OrphanNotif`.

`InFlightSlot` fixed 64 bytes, state અને orphan flag એક જ byte માં.

- `new`: specified generation નું free slot બનાવે.
- `arm`: slot free થી `Submitted` માં, operation type અને auxiliary flag record.
- `register_waker` / `complete` / `complete_notif`: waker register, completion apply; two-phase operation પહેલાં `PendingNotif` માં, બીજું phase complete થતી વખતે wake.
- `take_result`: completion પછી result code અને completion flag take.
- `abandon`: task discard થતી વખતે payload hand-over; size 24 bytes કેમંદ અને alignment 8 bytes કેમંદ ના payload inline, અન્ય box થાય, completion આવે ત્યારે જ destruct, `true` return એટલે slot આખી release કરી શકાય.
- `abandon_keep_ctx`: kernel હજી context override structure ધરાવતી હોય ત્યારે માત્ર state change, payload ન લખે.
- `reset_free`: slot clear અને generation advance; generation exhaust થાય ત્યારે non-reusable report.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: state, flag અને generation વાંચે.
- `ctx_raw_ptr` / `raw_ctx_ptr`: context raw address; `gen_raw` / `is_free_raw` reference form ના કર્યા વગર generation અને free state વાંચે.

`SlotCtx` 32-byte union, offset 0 slot address સાથે coincide.

- `empty` / `is_inline`: empty context બનાવે, payload inline થઈ શકે કે નહીં.
- `raw_ptr`: platform ને raw 32-byte view.
- `store_orphan` / `drop_orphan`: orphan payload write અને destructor install, અથવા owner core પર free.

`SlotKey` `idx` અને `r#gen` થી બનેલું, `encode` / `decode` 64-bit word અને key વચ્ચે convert. `CompleteAction` છે `None`, `Wake` અને `ReleaseSlot`.

### Paged board

`PagedSlab` 4KB pages વડે 64 in-flight slots manage, `SLOT_PER_PAGE` દરેક page માં slot count, `Page` page layout type, compile-time assertion 4096 bytes અને alignment 4096.

- `new` / `with_min_keep_page`: table બનાવે, અને minimum retain pages set.
- `alloc` / `free`: loaded slot alloc અને key return, અથવા key વડે free; generation exhaust થયેલ slots retire, free bitmap માં પાછું ન આવે.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: key વડે raw pointer, shared view અથવા exclusive view; expired key `None` return.
- `reclaim_idle`: monotonic nanosecond clock accept, EWMA target પ્રમાણે full empty pages free અને page count return.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: active slots, active pages, allocated bytes અને નવી pages ની generation start.

### Ready table

`ReadyTable` 64-slot segments વડે descriptor state store, `READY_PER_SEG` દરેક segment માં slot count.

- `new` / `with_min_keep_seg`: table બનાવે, અને minimum retain segments set.
- `register` / `unregister`: descriptor register અને `ReadyKey` return, અથવા key વડે unregister અને generation advance; recent freed slot પ્રથમ priority, અન્ય lowest free slot.
- `mark_ready`: ready bits અને readable bytes hint merge, read/write બંને side ના woken wakers return.
- `take_rd_hint` / `peek_rd_hint`: readable bytes hint take અથવા વાંચે, expired key `None`.
- `poll_read` / `poll_write`: ready હોય તો cached mask return, નહીં તો current waker register અને `Pending` return; expired key `Ready(None)`.
- `clear_ready`: specified ready bit remove; readable bit clear થતી વખતે bytes hint પણ discard.
- `reclaim_idle`: full empty segments free અને segment count return, retired slots વાળા segments retain.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: raw pointer અને active statistics.

`ReadyMask` closed 4-bit set (`u8` માં store), `EMPTY`, `READ`, `WRITE`, `EOF` અને `ERR` fixed bits; `from_raw` unknown bits discard, `raw`, `is_empty`, `has`, `has_any`, `union` અને `without` bit operations, plus `BitOr`, `BitOrAssign` અને `BitAnd` implement.

`ReadyKey` `idx` અને `r#gen` થી બનેલું, `encode` / `decode` 64-bit word અને key વચ્ચે convert. Generation `GEN_MAX` (2³¹ − 1) કેમંદ, top ના slots retire થયા પછી deliver ન થાય. `ReadySlot` આપે છે `new`, `r#gen`, `rd_hint` અને `ready_mask`.
