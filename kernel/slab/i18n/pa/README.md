[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio ਰਨ-ਟਾਈਮ ਦੀ ਲੋ-ਮੈਮੋਰੀ ਫਾਂਧੇ ਪਧਾਰੀ, ਜੋ ਸਿੰਗਲ-ਕੋਰ ਈਵੈਂਟ ਲੂਪ ਲਈ ਤਿੰਨ ਬਣਾਵਟਾਂ ਪ੍ਰਦਾਨ ਕਰਦੀ ਹੈ: ਇਨਟਰਿਊਸਿਵ ਵਿੱਥ ਲਿਸਟ, ਪੇਜਿੰਗ ਪ੍ਰਬੰਧਿਤ ਇਨ-ਫਲਾਈਟ ਸਲਾਟ, ਅਤੇ ਡਿਸਕ੍ਰਿਪਟਰ ਰੀਡੀ ਸਥਿਤੀ ਕੈਸ਼ ਕਰਨ ਵਾਲੀ ਖ਼ੁਨਾਂਚਾ।

ਕੰਪਲੀਸ਼ਨ-ਤਾਇਨ ਸਿਸਟਮ ਕਾਲ ਰਿਟਰਨ ਤੋਂ ਪਹਿਲਾਂ ਬੱਫਰ ਅਤੇ ਪਲੈਟਫਾਰਮ ਬਣਾਵਟਾਂ ਧਰੀ ਰਹਿੰਦੀਆਂ ਹਨ, ਪਰ ਟਾਸਕ ਪਹਿਲਾਂ ਹੀ ਰੱਦ ਹੋ ਸਕਦਾ ਹੈ; ਸਕੇਜ਼ਰ ਨੂੰ ਐੱਫਏਐੱਫੋ ਕ੍ਰਮ ਵਿੱਚ ਵੇਕਰਾਂ ਨੂੰ ਖ਼ਾਲੀ ਕਰਨਾ ਪੈਂਦਾ ਹੈ, ਅਤੇ ਕੋਰ ਦੁਆਰਾ ਸਿਰਫ਼ ਇੱਕ ਵਾਰ ਰਿਪੋਰਟ ਹੋਣ ਵਾਲੇ ਏਜ-ਈਵੈਂਟਾਂ ਨੂੰ ਯੂਜ਼ਰ ਸਾਈਡ ਰੱਖਣਾ ਪੈਂਦਾ ਹੈ। ਤਿੰਨਾਂ ਬਣਾਵਟਾਂ ਵਿੱਚੋਂ ਹਰੇਕ ਕੇਵਲ ਇੱਕ ਕੋਰ ਨੂੰ ਅਧੀਨ ਹੈ, ਥ੍ਰੈਡਾਂ ਵਿਚਕਾਰ ਸਾਂਝੀ ਨਹੀਂ।

## ਮੁੱਖ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- ਇਨਟਰਿਊਸਿਵ ਵਿੱਥ ਲਿਸਟ: `LinkNode` 16 ਬਾਈਟ ਦਾ ਹੈ, ਜੋ ਫਾਰਵਾਰਡ-ਬੈਕਵਾਰਡ ਪੋਇੰਟਰ ਅਤੇ ਸਥਿਰ ਓਫ਼ਸੈਟ ਨਾਲ ਲੋਕੇਟ ਹੁੰਦਾ ਹੈ; ਲਿਸਟ ਐਲਿਮੈਂਟਾਂ ਨੂੰ ਧਰਦੀ ਨਹੀਂ, `DrainGuard` ਸੈਂਟੀਨਲ ਰਾਹੀਂ ਰੀ-ਐਂਟਰੀ ਸੇਫ ਐੱਫਏਐੱਫੋ ਡ੍ਰੇਨ ਕਰਦਾ ਹੈ, ਕਾਲਬੈਕ ਸੈਂਟੀਨਲ ਤੋਂ ਬਾਅਦ ਵੀ ਕਿਊ ਵਿੱਚ ਸ਼ਾਮਲ ਹੋ ਸਕਦੇ ਹਨ।
- ਇਨ-ਫਲਾਈਟ ਸਲਾਟ: `InFlightSlot` ਠੀਕ 64 ਬਾਈਟ ਹੈ, `SlotCtx` ਓਫ਼ਸੈਟ 0 'ਤੇ ਹੈ, ਪਲੈਟਫਾਰਮ ਓਵਰਲੈਪ ਬਣਾਵਟ ਸਲਾਟ ਐਡਰੈਸ ਨੂੰ ਸਿੱਧਾ ਕੋਰ ਨੂੰ ਸੌਂਪ ਸਕਦੀ ਹੈ।
- ਓਰਫ਼ਨ ਪੇਲੋਡ: ਰੱਦ ਕਰਨ 'ਤੇ 24 ਬਾਈਟ ਤੋਂ ਘੱਟ ਸਾਈਜ਼ ਅਤੇ 8 ਬਾਈਟ ਤੋਂ ਘੱਟ ਅਲਾਈਨਮੈਂਟ ਵਾਲਾ ਪੇਲੋਡ ਇਨਲਾਈਨ ਰੱਖਿਆ ਜਾਂਦਾ ਹੈ, ਬਾਕੀ ਪੇਲੋਡ ਬਕਸਿੰਗ ਹੁੰਦਾ ਹੈ; ਦੋਵੇਂ ਰੂਪ ਕੰਪਲੀਸ਼ਨ ਆਉਣ ਤੱਕ ਰਿਲੀਜ਼ ਨਹੀਂ ਹੁੰਦੇ, ਡਿਸਟ੍ਰਕਟਰ ਮਾਲਕ ਕੋਰ 'ਤੇ ਰਹਿੰਦਾ ਹੈ।
- ਪੇਜਿੰਗ ਬੋਰਡ: ਹਰ ਪੇਜ 4KB, 64 ਸਲਾਟਾਂ ਦੀ ਥਾਂ, ਦੋ-ਸਰੀਅਰ `u64` ਬਿਟਮੈਪ ਵਿੱਚੋਂ ਹਰੇਕ ਇੱਕ `trailing_zeros` ਨਾਲ ਖ਼ਾਲੀ ਪੇਜ ਅਤੇ ਖ਼ਾਲੀ ਸਲਾਟ ਲੱਭਦਾ ਹੈ।
- ਐਡੈਪਟਿਵ ਰਿਕਲੇਮ: `PagedSlab::reclaim_idle` ਇੰਟੀਜ਼ਰ EWMA ਨਾਲ ਐਕਟਿਵ ਸਲਾਟਾਂ ਦੀ ਗਿਣਤੀ ਦਾ ਅੰਦਾਜ਼ਾ ਲਾਉਂਦਾ ਹੈ, ਕੇਵਲ ਮੈਸਕ ਪੂਰੀ ਤਰ੍ਹਾਂ ਭਰੇ ਹੋਏ ਪੇਜ ਰਿਲੀਜ਼ ਕਰਦਾ ਹੈ।
- ABA ਰੋਥਾ: ਰਿਕਲੇਮ ਹੋਏ ਪੇਜਾਂ ਦਾ ਅਧਿਕਤਮ ਜਨ੍ਹੀਅਰ ਮਨੋਟੋਨਿਕ `gen_floor` ਨੂੰ ਉੱਪਰ ਚੁੱਕਦਾ ਹੈ, ਨਵੇਂ ਪੇਜ ਉੱਚ ਜਨ੍ਹੀਅਰ ਤੋਂ ਸ਼ੁਰੂ ਹੁੰਦੇ ਹਨ, ਵੀਲੇਡ ਕੰਪਲੀਸ਼ਨ ਰੀਊਜ਼ਡ ਸਲਾਟ ਨਾਲ ਮੇਲ ਨਹੀਂ ਖਾਂਦਾ।
- ਰੀਡੀ ਕੈਸ਼: `ReadySlot` 48 ਬਾਈਟ ਤੋਂ ਘੱਟ ਹੈ, `ReadyMask`, ਰਿਡੇਬਲ ਬਾਈਟਾਂ ਦੀ ਗਿਣਤੀ ਅਤੇ ਰਿਡ/ਰਾਈਟ ਦੋਵੇਂ ਪਾਸਿਆਂ ਦੇ ਵੇਕਰ ਸੰਭਾਲਦਾ ਹੈ; ਸੈਗਮੈਂਟ ਰਿਕਲੇਮ ਵਿੱਚ ਵੀ ਸਲਾਟ ਪੂਰੀ ਤਰ੍ਹਾਂ ਖ਼ਾਲੀ ਹੋਣਾ ਲਾਜ਼ਮੀ ਹੈ।
- ਇੱਕ-ਕੰਪਾਰਿਸ਼ਨ ਲਾਈਵਨੈਸ ਡਿਟਰਮੀਨੇਸ਼ਨ: ਸਲਾਟ ਜਨ੍ਹੀਅਰ ਨੂੰ 64-ਬਿਟ ਵਰਡ ਦੀਆਂ ਹੇਠਲੀਆਂ 32 ਬਿਟਾਂ ਵਿੱਚ ਜਿਵਾਂ ਹੈ ਭਰਦਾ ਹੈ, ਸਿਖਰਲੀ ਬਿਟ ਫ੍ਰੀ ਮਾਰਕਰ ਲਈ ਛੱਡੀ ਜਾਂਦੀ ਹੈ; `GEN_MAX` ਤੋਂ ਵੱਡੇ ਕੀ ਪਹਿਲਾਂ ਹੀ ਰਿਜੈਕਟ ਹੁੰਦੇ ਹਨ, ਇੱਕ ਕੰਪਾਰਿਸ਼ਨ ਨਾਲ ਲਾਈਵਨੈਸ ਠਹਿਰਾਈ ਜਾਂਦੀ ਹੈ, ਫ੍ਰੀ ਸਲਾਟ, ਰਿਟਾਇਰਡ ਸਲਾਟ ਅਤੇ ਖ਼ਾਲੀ ਡਾਇਰੈਕਟਰੀ ਐਂਟਰੀ ਕਿਸੇ ਵੀ ਕੀ ਨਾਲ ਨਹੀਂ ਮੇਲ ਖਾਂਦੇ, ਵੀਲੇਡ ਈਵੈਂਟ ਅਤੇ ਜ਼ਿਆਦਾ ਕੀ ਅੰਦਰ ਨਹੀਂ ਆ ਸਕਦੇ।
- ਰੀਸੈਂਟ ਸਲਾਟ ਕੈਸ਼: ਆਖਰੀ ਦਿਲਵਾਰੀ ਜਾਂ ਰਿਲੀਜ਼ ਹੋਣ ਵਾਲਾ ਸਲਾਟ ਆਪਣੇ ਐਡਰੈਸ ਅਤੇ ਕੀ ਨਾਲ ਖ਼ੁਨਾਂਚਾ ਦੇ ਅੰਦਰ ਰਹਿੰਦਾ ਹੈ, ਇਸਦੀ ਰਜਿਸਟਰੇਸ਼ਨ ਅਤੇ ਅਨ-ਰਜਿਸਟਰੇਸ਼ਨ ਡਾਇਰੈਕਟਰੀ ਨਹੀਂ ਪੜ੍ਹਦੀ, ਬਿਟਮੈਪ ਨਹੀਂ ਛੂਹਦੀ; ਕਨੈਕਸ਼ਨ ਬੰਦ ਕਰਨ 'ਤੇ ਹਿੱਟ ਹੋਣ ਵਾਲੀ ਸਹੀ ਉਹ ਕੈਸ਼ ਲਾਈਨ ਹੈ ਜੋ ਕਨੈਕਸ਼ਨ ਸਵੀਕਾਰ ਕਰਨ ਸਮੇਂ ਪ੍ਰੀ-ਹੀਟ ਹੋਈ ਸੀ।
- ਕੋਈ ਬਾਹਰੀ ਡਿਪੈਂਡੈਂਸੀ ਨਹੀਂ: ਸਿਰਫ਼ ਸਟੈਂਡਰਡ ਲਾਇਬ੍ਰੇਰੀ ਅਤੇ `hio_trait` ਦੇ ਲੇਆਉਟ ਐਸ਼ਰਟਨ ਵਰਤਦੀ ਹੈ, ਕੋਈ ਲਾਕ, ਐਟਮਿਕ ਜਾਂ ਕ੍ਰਾਸ-ਕੋਰ ਸ਼ੇਅਰਡ ਟਾਈਪ ਨਹੀਂ ਲਿਆਉਂਦੀ।
- ਕੰਪਾਈਲ-ਟਾਈਮ ਲੇਆਉਟ: ਮੁੱਖ ਬਣਾਵਟਾਂ ਦਾ ਬਾਈਟ ਸਾਈਜ਼ ਅਤੇ ਅਲਾਈਨਮੈਂਟ `assert_size!` ਅਤੇ `assert_align!` ਨਾਲ ਸਥਿਰ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।

## ਫ਼ਾਈਲ ਲੇਆਉਟ

- `src/lib.rs`: ਮੋਡਿਊਲ ਐਕਸਪੋਰਟ, ਸਾਰੇ ਪਬਲਿਕ ਟਾਈਪ crate ਰੂਟ ਤੋਂ ਇੰਪੋਰਟ ਹੁੰਦੇ ਹਨ।
- `src/list.rs`: `LinkNode`, `IntrusiveList` ਅਤੇ `DrainGuard`।
- `src/slot.rs`: 64 ਬਾਈਟ `InFlightSlot`, ਜਨ੍ਹੀਅਰ ਕੀ ਅਤੇ ਓਰਫ਼ਨ ਪੇਲੋਡ ਕੰਟੈਕਸਟ।
- `src/paged.rs`: 4KB ਪੇਜ, ਦੋ-ਸਰੀਅਰ ਬਿਟਮੈਪ ਅਤੇ ਪੇਜ-ਲੈਵਲ ਰਿਕਲੇਮ।
- `src/ready.rs`: 48 ਬਾਈਟ ਤੋਂ ਘੱਟ ਰੀਡੀ ਸਲਾਟ, ਸੈਗਮੈਂਟ ਡਾਇਰੈਕਟਰੀ ਅਤੇ ਰੀਡੀ ਕੈਸ਼।
- `examples/slab_basic.rs`: ਪੂਰਾ ਚੱਲਨ ਜ਼ਹਿਰੀ ਡੈਮੋ।

## ਵਰਤੋਂ ਅਤੇ ਇੰਟਰਫੈਸ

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

ਪੂਰਾ ਡੈਮੋ [examples/slab_basic.rs](../../examples/slab_basic.rs) ਵਿੱਚ ਦੇਖੋ।

## ਇੰਟਰਫੈਸ

### ਇਨਟਰਿਊਸਿਵ ਲਿਸਟ

`LinkTarget` ਅੰਦਰ ਲਾਗੂ `LinkNode` ਦਾ ਬਾਈਟ ਓਫ਼ਸੈਟ `NODE_OFFSET` ਦੱਸਦਾ ਹੈ; ਐਲਿਮੈਂਟ ਲਿਸਟ ਵਿੱਚ ਸ਼ਾਮਲ ਹੋਣ ਤੋਂ ਬਾਅਦ ਇਸਦਾ ਐਡਰੈਸ ਸਥਿਰ ਰਹਿਣਾ ਲਾਜ਼ਮੀ ਹੈ, ਡੈਮੋ `Box` ਨਾਲ ਪਿੰਨ ਕਰਕੇ ਇਹ ਕਰਦਾ ਹੈ।

`IntrusiveList<T>` ਐਲਿਮੈਂਟਾਂ ਦੀ ਮਾਲਕੀ ਨਹੀਂ ਕਰਦਾ, ਸਿਰਫ਼ ਨੋਡ ਪੋਇੰਟਰ ਰਿਊਟ ਕਰਦਾ ਹੈ।

- `new` / `is_empty` ਖ਼ਾਲੀ ਲਿਸਟ ਬਣਾਉਣਾ ਅਤੇ ਖ਼ਾਲੀ ਹੋਣ ਦੀ ਜਾਂਚ।
- `push_back` / `push_front` ਬਾਅਦ ਜਾਂ ਸਿਰ ਵਿੱਚ ਲਿਸਟ ਵਿੱਚ ਸ਼ਾਮਲ ਕਰਨਾ, ਕਾਲਰ ਯਕੀਨੀ ਬਣਾਉਂਦਾ ਹੈ ਕਿ ਟਾਰਗੇਟ ਸਥਿਰ ਹੈ ਅਤੇ ਕਿਸੇ ਹੋਰ ਲਿਸਟ ਵਿੱਚ ਨਹੀਂ ਜੁੜਿਆ।
- `peek_front` / `peek_back` ਸਿਰ ਅਤੇ ਬਾਅਦ ਦੇ ਟਾਰਗੇਟ ਪੜ੍ਹਨਾ ਬਿਨਾਂ ਲਿਸਟ ਤੋਂ ਹਟਾਉਣ।
- `pop_front` / `pop_back` ਲਿਸਟ ਤੋਂ ਹਟਾਉਣਾ ਅਤੇ ਟਾਰਗੇਟ ਮੋੜਨਾ।
- `remove` ਸਥਿਰ ਸਮੇਂ ਵਿੱਚ ਨਿਰਦਿਸ਼ਟ ਟਾਰਗੇਟ ਹਟਾਉਣਾ, ਲਿਸਟ ਵਿੱਚ ਨਾ ਹੋਣ 'ਤੇ `false` ਮੋੜਦਾ ਹੈ।
- `detach_all` ਸਥਿਰ ਸਮੇਂ ਵਿੱਚ ਪੂਰੀ ਲਿਸਟ ਲੈਣਾ, ਮੂਲ ਲਿਸਟ ਖ਼ਾਲੀ ਹੋ ਜਾਂਦੀ ਹੈ।
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel` ਸੈਂਟੀਨਲ ਲਿਸਟ ਦੇ ਆਖਰ ਵਿੱਚ ਮੌਜੂਦਾ ਡ੍ਰੇਨ ਸੀਮਾ ਦਰਸਾਉਂਦਾ ਹੈ, ਸਿਰਫ਼ ਸੈਂਟੀਨਲ ਤੋਂ ਪਹਿਲਾਂ ਦੇ ਐਲਿਮੈਂਟ ਪਾਪ ਹੁੰਦੇ ਹਨ।

`DrainGuard::new` ਲਿਸਟ ਦੇ ਆਖਰ ਵਿੱਚ ਸੈਂਟੀਨਲ ਲਾਉਂਦਾ ਹੈ, `pop_next` ਸੈਂਟੀਨਲ ਤੋਂ ਪਹਿਲਾਂ ਦੇ ਐਲਿਮੈਂਟ ਇੱਕ ਤੋਂ ਬਾਅਦ ਮੋੜਦਾ ਹੈ; ਗਾਰਡ ਦੇ ਡਿਸਟ੍ਰਕਟ ਹੋਣ 'ਤੇ ਸੈਂਟੀਨਲ ਹਟਦਾ ਹੈ। ਡ੍ਰੇਨ ਦੌਰਾਨ ਕਾਲਬੈਕ ਕੇਵਲ `push_back` ਜਾਂ `remove` ਕਰ ਸਕਦਾ ਹੈ, ਨਵੇਂ ਐਲਿਮੈਂਟ ਸੈਂਟੀਨਲ ਤੋਂ ਬਾਅਦ ਆਉਂਦੇ ਹਨ, ਮੌਜੂਦਾ ਰਾਊਂਡ ਲੰਬਾ ਨਹੀਂ ਹੁੰਦਾ।

### ਇਨ-ਫਲਾਈਟ ਸਲਾਟ

`SlotState` ਹੈ `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` ਅਤੇ `OrphanNotif`।

`InFlightSlot` ਠੀਕ 64 ਬਾਈਟ ਹੈ, ਸਟੇਟ ਅਤੇ ਓਰਫ਼ਨ ਮਾਰਕਰ ਇੱਕੋ ਬਾਈਟ ਵਿੱਚ ਪੈਕੇ ਹਨ।

- `new` ਨਿਰਦਿਸ਼ਟ ਜਨ੍ਹੀਅਰ ਵਾਲਾ ਫ੍ਰੀ ਸਲਾਟ ਬਣਾਉਣਾ।
- `arm` ਸਲਾਟ ਫ੍ਰੀ ਤੋਂ `Submitted` ਵਿੱਚ ਜਾਂਦਾ ਹੈ, ਓਪਰੇਸ਼ਨ ਟਾਈਪ ਅਤੇ ਔਗਸ਼ ਮਾਰਕਰ ਰਿਕਾਰਡ ਕਰਦਾ ਹੈ।
- `register_waker` / `complete` / `complete_notif` ਵੇਕਰ ਰਜਿਸਟਰ, ਕੰਪਲੀਸ਼ਨ ਲਾਗੂ ਕਰਨਾ; ਦੋ-ਛਿੱਤਰ ਓਪਰੇਸ਼ਨ ਪਹਿਲਾਂ `PendingNotif` ਵਿੱਚ ਜਾਂਦਾ ਹੈ, ਦੂਜਾ ਛਿੱਤਰ ਕੰਪਲੀਟ ਹੋਣ 'ਤੇ ਵੇਕ ਕਰਦਾ ਹੈ।
- `take_result` ਕੰਪਲੀਸ਼ਨ ਤੋਂ ਬਾਅਦ ਰਿਜਲਟ ਕੋਡ ਅਤੇ ਕੰਪਲੀਟ ਫ਼ਲੈਗ ਲੈਣਾ।
- `abandon` ਟਾਸਕ ਰੱਦ ਹੋਣ 'ਤੇ ਪੇਲੋਡ ਹੱਥ ਤੌਣਾ; 24 ਬਾਈਟ ਤੋਂ ਘੱਟ ਸਾਈਜ਼ ਅਤੇ 8 ਬਾਈਟ ਤੋਂ ਘੱਟ ਅਲਾਈਨਮੈਂਟ ਵਾਲਾ ਪੇਲੋਡ ਇਨਲਾਈਨ ਰੱਖਿਆ ਜਾਂਦਾ ਹੈ, ਬਾਕੀ ਬਕਸਿੰਗ ਹੁੰਦਾ ਹੈ, ਕੰਪਲੀਸ਼ਨ ਆਉਣ ਤੱਕ ਡਿਸਟ੍ਰਕਟ ਨਹੀਂ ਹੁੰਦਾ, `true` ਮੋੜਣਾ ਮਤਲਬ ਸਲਾਟ ਤੁਰੰਤ ਰਿਲੀਜ਼ ਹੋ ਸਕਦਾ ਹੈ।
- `abandon_keep_ctx` ਕੋਰ ਅੱਜ ਵੀ ਕੰਟੈਕਸਟ ਓਵਰਲੈਪ ਬਣਾਵਟ ਧਰਦੀ ਹੈ ਤਾਂ ਸਿਰਫ਼ ਸਟੇਟ ਬਦਲਦਾ ਹੈ, ਪੇਲੋਡ ਨਹੀਂ ਲਿਖਦਾ।
- `reset_free` ਸਲਾਟ ਸਾਫ਼ ਕਰਕੇ ਜਨ੍ਹੀਅਰ ਅੱਗੇ ਵਧਾਉਣਾ; ਜਨ੍ਹੀਅਰ ਖ਼ਤਮ ਹੋਣ 'ਤੇ ਰੀਊਜ਼ ਨਾ ਹੋਣ ਦੀ ਰਿਪੋਰਟ ਕਰਨਾ।
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen` ਸਟੇਟ, ਮਾਰਕਰ ਅਤੇ ਜਨ੍ਹੀਅਰ ਪੜ੍ਹਨਾ।
- `ctx_raw_ptr` / `raw_ctx_ptr` ਕੰਟੈਕਸਟ ਦਾ ਰਾਅ ਐਡਰੈਸ ਲੈਣਾ; `gen_raw` / `is_free_raw` ਰੈਫਰੈਂਸ ਬਿਨਾਂ ਜਨ੍ਹੀਅਰ ਅਤੇ ਫ੍ਰੀ ਸਟੇਟ ਪੜ੍ਹਦੇ ਹਨ।

`SlotCtx` 32 ਬਾਈਟ ਯੂਨੀਓਨ ਹੈ, ਓਫ਼ਸੈਟ 0 ਸਲਾਟ ਐਡਰੈਸ ਨਾਲ ਮੇਲ ਖਾਂਦਾ ਹੈ।

- `empty` / `is_inline` ਖ਼ਾਲੀ ਕੰਟੈਕਸਟ ਬਣਾਉਣਾ, ਪੇਲੋਡ ਦੇ ਇਨਲਾਈਨ ਹੋਣ ਦੀ ਜਾਂਚ।
- `raw_ptr` ਪਲੈਟਫਾਰਮ ਨੂੰ ਸੌਂਪਣ ਲਈ ਰਾਅ 32 ਬਾਈਟ ਵਿਊ।
- `store_orphan` / `drop_orphan` ਓਰਫ਼ਨ ਪੇਲੋਡ ਲਿਖਣਾ ਅਤੇ ਡਿਸਟ੍ਰਕਟਰ ਇੰਸਟਾਲ ਕਰਨਾ, ਜਾਂ ਮਾਲਕ ਕੋਰ 'ਤੇ ਰਿਲੀਜ਼ ਕਰਨਾ।

`SlotKey` `idx` ਅਤੇ `r#gen` ਤੋਂ ਬਣਦਾ ਹੈ, `encode` / `decode` 64-ਬਿਟ ਵਰਡ ਅਤੇ ਕੀ ਵਿਚਕਾਰ ਕਨਵਰਟ ਕਰਦੇ ਹਨ। `CompleteAction` ਹੈ `None`, `Wake` ਅਤੇ `ReleaseSlot`।

### ਪੇਜਿੰਗ ਬੋਰਡ

`PagedSlab` 4KB ਪੇਜਾਂ ਨਾਲ 64 ਇਨ-ਫਲਾਈਟ ਸਲਾਟ ਪ੍ਰਬੰਧਿਤ ਕਰਦਾ ਹੈ, `SLOT_PER_PAGE` ਪ੍ਰਤੀ ਪੇਜ ਸਲਾਟਾਂ ਦੀ ਗਿਣਤੀ ਹੈ, `Page` ਪੇਜ ਲੇਆਉਟ ਟਾਈਪ ਹੈ, ਕੰਪਾਈਲ-ਟਾਈਮ ਐਸ਼ਰਟ 4096 ਬਾਈਟ ਅਤੇ 4096 ਅਲਾਈਨ ਹੁੰਦਾ ਹੈ।

- `new` / `with_min_keep_page` ਖ਼ੁਨਾਂਚਾ ਬਣਾਉਣਾ, ਅਤੇ ਕਮੀਮ ਰਿਟੇਨ ਪੇਜਾਂ ਦੀ ਗਿਣਤੀ ਸੈੱਟ ਕਰਨਾ।
- `alloc` / `free` ਲੋਡ ਕੀਤੇ ਸਲਾਟ ਦੀ ਅਲਾਕੇਸ਼ਨ ਅਤੇ ਕੀ ਮੋੜਨਾ, ਜਾਂ ਕੀ ਰਾਹੀਂ ਰਿਲੀਜ਼ ਕਰਨਾ; ਜਨ੍ਹੀਅਰ ਖ਼ਤਮ ਹੋਏ ਸਲਾਟ ਰਿਟਾਇਰ ਹੁੰਦੇ ਹਨ, ਫ੍ਰੀ ਬਿਟਮੈਪ ਵਿੱਚ ਪਿੱਛੇ ਨਹੀਂ ਆਉਂਦੇ।
- `get_ptr_checked` / `get_checked` / `get_checked_mut` ਕੀ ਰਾਹੀਂ ਰਾਅ ਪੋਇੰਟਰ, ਸ਼ੇਅਰਡ ਵਿਊ ਜਾਂ ਇਕਸਾਰ ਵਿਊ ਲੈਣਾ; ਐਕਸਪਾਇਰਡ ਕੀ `None` ਮੋੜਦਾ ਹੈ।
- `reclaim_idle` ਮਨੋਟੋਨਿਕ ਨੈਨੋਸੈਕੰਡ ਕਲਾਕ ਲੈਂਦਾ ਹੈ, EWMA ਟਾਰਗੇਟ ਮੁਤਾਬਕ ਪੂਰੀ ਤਰ੍ਹਾਂ ਖ਼ਾਲੀ ਪੇਜ ਰਿਲੀਜ਼ ਕਰਕੇ ਪੇਜਾਂ ਦੀ ਗਿਣਤੀ ਮੋੜਦਾ ਹੈ।
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor` ਐਕਟਿਵ ਸਲਾਟਾਂ ਦੀ ਗਿਣਤੀ, ਐਕਟਿਵ ਪੇਜਾਂ ਦੀ ਗਿਣਤੀ, ਓਕੁਪਾਈ ਬਾਈਟ ਅਤੇ ਨਵੇਂ ਪੇਜ ਜਨ੍ਹੀਅਰ ਸ਼ੁਰੂਆਤ।

### ਰੀਡੀ ਖ਼ੁਨਾਂਚਾ

`ReadyTable` 64 ਸਲਾਟ ਦੇ ਸੈਗਮੈਂਟਾਂ ਵਿੱਚ ਡਿਸਕ੍ਰਿਪਟਰ ਸਟੇਟ ਸੰਭਾਲਦੀ ਹੈ, `READY_PER_SEG` ਪ੍ਰਤੀ ਸੈਗਮੈਂਟ ਸਲਾਟਾਂ ਦੀ ਗਿਣਤੀ ਹੈ।

- `new` / `with_min_keep_seg` ਖ਼ੁਨਾਂਚਾ ਬਣਾਉਣਾ, ਅਤੇ ਕਮੀਮ ਰਿਟੇਨ ਸੈਗਮੈਂਟਾਂ ਦੀ ਗਿਣਤੀ ਸੈੱਟ ਕਰਨਾ।
- `register` / `unregister` ਡਿਸਕ੍ਰਿਪਟਰ ਰਜਿਸਟਰ ਕਰਕੇ `ReadyKey` ਮੋੜਨਾ, ਜਾਂ ਕੀ ਰਾਹੀਂ ਅਨ-ਰਜਿਸਟਰ ਕਰਕੇ ਜਨ੍ਹੀਅਰ ਅੱਗੇ ਵਧਾਉਣਾ; ਆਖਰੀ ਰਿਲੀਜ਼ ਹੋਏ ਸਲਾਟ ਨੂੰ ਪਹਿਲਾਂ ਦਿਲਵਾਰੀ, ਬਾਕੀ ਏਨ-ਲੋ ਫ੍ਰੀ ਸਲਾਟ ਲਿਆ ਜਾਂਦਾ ਹੈ।
- `mark_ready` ਰੀਡੀ ਬਿਟ ਅਤੇ ਰਿਡੇਬਲ ਬਾਈਟ ਹਿੰਟ ਮਿਲਾਉਣਾ, ਰਿਡ/ਰਾਈਟ ਦੋਵੇਂ ਪਾਸਿਆਂ ਦੇ ਵੇਕੇ ਹੋਏ ਵੇਕਰ ਮੋੜਣਾ।
- `take_rd_hint` / `peek_rd_hint` ਰਿਡੇਬਲ ਬਾਈਟ ਹਿੰਟ ਲੈਣਾ ਜਾਂ ਪੜ੍ਹਨਾ, ਐਕਸਪਾਇਰਡ ਕੀ `None` ਮੋੜਦਾ ਹੈ।
- `poll_read` / `poll_write` ਰੀਡੀ ਹੋਣ 'ਤੇ ਕੈਸ਼ਡ ਮੈਸਕ ਮੋੜਦਾ ਹੈ, ਨਹੀਂ ਹੋਣ 'ਤੇ ਮੌਜੂਦਾ ਵੇਕਰ ਰਜਿਸਟਰ ਕਰਕੇ `Pending` ਮੋੜਦਾ ਹੈ; ਐਕਸਪਾਇਰਡ ਕੀ `Ready(None)` ਮੋੜਦਾ ਹੈ।
- `clear_ready` ਨਿਰਦਿਸ਼ਟ ਰੀਡੀ ਬਿਟ ਹਟਾਉਣਾ; ਰਿਡੇਬਲ ਬਿਟ ਕਲੀਅਰ ਕਰਨ 'ਤੇ ਬਾਈਟ ਹਿੰਟ ਵੀ ਫੇਕ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
- `reclaim_idle` ਪੂਰੀ ਤਰ੍ਹਾਂ ਖ਼ਾਲੀ ਸੈਗਮੈਂਟ ਰਿਲੀਜ਼ ਕਰਕੇ ਸੈਗਮੈਂਟਾਂ ਦੀ ਗਿਣਤੀ ਮੋੜਨਾ, ਰਿਟਾਇਰਡ ਸਲਾਟ ਵਾਲੇ ਸੈਗਮੈਂਟ ਰੱਖੇ ਜਾਂਦੇ ਹਨ।
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor` ਰਾਅ ਪੋਇੰਟਰ ਅਤੇ ਐਕਟਿਵ ਸਟੈਟਸਟਿਕਸ।

`ReadyMask` ਬੰਦ 4-ਬਿਟ ਸੈੱਟ ਹੈ (`u8` ਵਿੱਚ ਸਟੋਰ), `EMPTY`, `READ`, `WRITE`, `EOF` ਅਤੇ `ERR` ਸਥਿਰ ਬਿਟ ਹਨ; `from_raw` ਅਣਜਾਣੀ ਬਿਟ ਛੁਡਾਉਂਦਾ ਹੈ, `raw`, `is_empty`, `has`, `has_any`, `union` ਅਤੇ `without` ਬਿਟ ਓਪਰੇਸ਼ਨ ਪ੍ਰਦਾਨ ਕਰਦੇ ਹਨ, ਸਾਥੀ `BitOr`, `BitOrAssign` ਅਤੇ `BitAnd` ਵੀ ਅੰਦਾਜ਼ ਕੀਤੇ ਗਏ ਹਨ।

`ReadyKey` `idx` ਅਤੇ `r#gen` ਤੋਂ ਬਣਦਾ ਹੈ, `encode` / `decode` 64-ਬਿਟ ਵਰਡ ਅਤੇ ਕੀ ਵਿਚਕਾਰ ਕਨਵਰਟ ਕਰਦੇ ਹਨ। ਜਨ੍ਹੀਅਰ `GEN_MAX` (2³¹ − 1) ਤੋਂ ਘੱਟ ਹੈ, ਚੋਟੀ 'ਤੇ ਪਹੁੰਚੇ ਸਲਾਟ ਰਿਟਾਇਰ ਹੋਣ ਤੋਂ ਬਾਅਦ ਦੁਬਾਰਾ ਨਹੀਂ ਦਿੱਤੇ ਜਾਂਦੇ। `ReadySlot` `new`, `r#gen`, `rd_hint` ਅਤੇ `ready_mask` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।
