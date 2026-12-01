//! Unbounded segmented SPSC queue with 128-slot chunks and lock-free 1-chunk spare reuse.

use alloc::boxed::Box;
use core::{
  cell::{Cell, UnsafeCell},
  mem::{ManuallyDrop, MaybeUninit},
  ptr::{self, NonNull},
  sync::atomic::{AtomicPtr, AtomicU64, Ordering},
};

use crate::{
  heap::note_freed_block,
  pad::CachePad,
  raw::{RawQueue, RawSelectQueue},
};

const CHUNK_CAP: usize = 128;

struct SpscSlot<T> {
  /// Ticket of the item this slot holds, plus one; zero until written.
  seq: AtomicU64,
  val: UnsafeCell<MaybeUninit<T>>,
}

struct SpscChunk<T> {
  next: AtomicPtr<Self>,
  slot_li: [SpscSlot<T>; CHUNK_CAP],
}

impl<T> SpscChunk<T> {
  fn new_raw() -> NonNull<Self> {
    let mut uninit = Box::<Self>::new_uninit();
    let ptr = uninit.as_mut_ptr();
    // SAFETY: writing the header and every slot of the fresh box cleanly.
    unsafe {
      ptr::addr_of_mut!((*ptr).next).write(AtomicPtr::new(ptr::null_mut()));
      let base = ptr::addr_of_mut!((*ptr).slot_li).cast::<SpscSlot<T>>();
      for i in 0..CHUNK_CAP {
        base.add(i).write(SpscSlot {
          seq: AtomicU64::new(0),
          val: UnsafeCell::new(MaybeUninit::uninit()),
        });
      }
      NonNull::new_unchecked(Box::into_raw(uninit.assume_init()))
    }
  }
}

struct SegProd<T> {
  chunk: Cell<NonNull<SpscChunk<T>>>,
  idx: Cell<usize>,
  /// Ticket of the next push, published `Release` as the emptiness half of `len`.
  tail_seq: AtomicU64,
}

struct SegCons<T> {
  chunk: Cell<NonNull<SpscChunk<T>>>,
  idx: Cell<usize>,
  /// Ticket of the next pop, published so `len` can snapshot; only the consumer stores it.
  head_seq: AtomicU64,
}

/// Unbounded wait-free segmented SPSC queue with per-slot stamps and 1-chunk reuse.
///
/// The consumer learns of an item from the stamp of its own slot, the line the
/// producer wrote anyway, so neither side ever reads the other's counter: a
/// hand-off moves one cache line in one direction.
pub struct SpscSeg<T> {
  prod: CachePad<SegProd<T>>,
  cons: CachePad<SegCons<T>>,
  spare: CachePad<AtomicPtr<SpscChunk<T>>>,
}

/// Consumer head: the chunk being drained and the next slot index inside it.
type ReadyChunk<T> = (NonNull<SpscChunk<T>>, usize);

// SAFETY: only the producer mutates `prod` and only the consumer mutates
// `cons`; `T: Send` moves every value cleanly between the two roles.
unsafe impl<T: Send> Send for SpscSeg<T> {}
// SAFETY: `Sync` holds only under the documented single-producer /
// single-consumer contract. The producer is the sole writer of `prod` and of
// the slots between its published tail and the consumer head; the consumer is
// the sole mutator of `cons` and reads each slot exactly once. A chunk is
// recycled only after the consumer drained it, so the two roles never touch the
// same slot simultaneously. `T: Send` then moves each value exactly once.
unsafe impl<T: Send> Sync for SpscSeg<T> {}

impl<T> SpscSeg<T> {
  /// Creates a fresh empty [`SpscSeg`] with one initial chunk and zero spare chunks.
  pub fn new() -> Self {
    let init = SpscChunk::new_raw();
    Self {
      prod: CachePad::new(SegProd {
        chunk: Cell::new(init),
        idx: Cell::new(0),
        tail_seq: AtomicU64::new(0),
      }),
      cons: CachePad::new(SegCons {
        chunk: Cell::new(init),
        idx: Cell::new(0),
        head_seq: AtomicU64::new(0),
      }),
      spare: CachePad::new(AtomicPtr::new(ptr::null_mut())),
    }
  }

  /// Releases any cached spare chunk back to the global allocator, returning freed count (`0` or `1`).
  pub fn trim_spare(&self) -> usize {
    let old = self.spare.swap(ptr::null_mut(), Ordering::AcqRel);
    if old.is_null() {
      0
    } else {
      // SAFETY: `old` is exclusively owned unlinked chunk removed from `spare`.
      drop(unsafe { Box::from_raw(old) });
      1
    }
  }

  #[inline]
  fn take_or_alloc_chunk(&self) -> NonNull<SpscChunk<T>> {
    let reused = self.spare.swap(ptr::null_mut(), Ordering::Acquire);
    if let Some(nn) = NonNull::new(reused) {
      // SAFETY: clearing `next` before attaching as successor chunk.
      unsafe {
        (*nn.as_ptr())
          .next
          .store(ptr::null_mut(), Ordering::Relaxed)
      };
      nn
    } else {
      SpscChunk::new_raw()
    }
  }

  #[inline]
  fn recycle_chunk(&self, old: NonNull<SpscChunk<T>>) {
    // SAFETY: clearing link before publishing to single-slot spare cache.
    unsafe {
      (*old.as_ptr())
        .next
        .store(ptr::null_mut(), Ordering::Relaxed)
    };
    if self
      .spare
      .compare_exchange(
        ptr::null_mut(),
        old.as_ptr(),
        Ordering::Release,
        Ordering::Relaxed,
      )
      .is_err()
    {
      // SAFETY: `spare` already held a chunk, so free `old` directly.
      drop(unsafe { Box::from_raw(old.as_ptr()) });
    }
  }

  /// The slot holding the head ticket, once the producer stamped it.
  ///
  /// The producer links a chunk before stamping any slot of it, so a stamped
  /// first slot also proves the link.
  #[inline]
  fn ready_head(&self) -> Option<ReadyChunk<T>> {
    let stamp = self.cons.head_seq.load(Ordering::Relaxed).wrapping_add(1);
    let mut chunk = self.cons.chunk.get();
    let mut idx = self.cons.idx.get();
    if idx == CHUNK_CAP {
      // SAFETY: `chunk` is the consumer's own chunk, live until recycled by `try_pop`.
      // `Acquire`: a null link is the empty result at the chunk boundary and
      // pairs with the producer's `Release` link publication.
      let next_ptr = unsafe { (*chunk.as_ptr()).next.load(Ordering::Acquire) };
      chunk = NonNull::new(next_ptr)?;
      idx = 0;
    }
    // SAFETY: `idx < CHUNK_CAP`, and the producer initialized every stamp of a
    // chunk (fresh or recycled) before linking it.
    // `Acquire`: the emptiness probe paired with the producer's `Release` publish.
    let ready = unsafe { (*chunk.as_ptr()).slot_li[idx].seq.load(Ordering::Acquire) } == stamp;
    ready.then_some((chunk, idx))
  }

  /// Enqueues `item` without failing or allocating in steady state.
  #[inline]
  pub fn push(&self, item: T) {
    let slot = ManuallyDrop::new(item);
    // SAFETY: `try_push_ptr` always consumes `*slot` cleanly on `SpscSeg`.
    let _ = unsafe { self.try_push_ptr(&raw const *slot) };
  }
}

impl<T> Default for SpscSeg<T> {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl<T> RawQueue for SpscSeg<T> {
  type Item = T;
  const IS_BOUNDED: bool = false;

  #[inline]
  unsafe fn try_push_ptr(&self, src: *const T) -> bool {
    let mut idx = self.prod.idx.get();
    let mut chunk = self.prod.chunk.get();
    if idx == CHUNK_CAP {
      let next_nn = self.take_or_alloc_chunk();
      // SAFETY: `chunk` stays valid until the consumer reads its last item,
      // which it proves through a stamp written after this link.
      // `Release`: pairs with the consumer's `Acquire` chunk-boundary probe.
      unsafe {
        (*chunk.as_ptr())
          .next
          .store(next_nn.as_ptr(), Ordering::Release)
      };
      self.prod.chunk.set(next_nn);
      chunk = next_nn;
      idx = 0;
    }
    let seq = self.prod.tail_seq.load(Ordering::Relaxed);
    // SAFETY: `slot_li[idx]` of the producer's own chunk is an exclusive write
    // target: a recycled chunk is only taken after the consumer read every
    // item of it, and `src` is readable per caller contract.
    unsafe {
      let slot = &(*chunk.as_ptr()).slot_li[idx];
      ptr::copy_nonoverlapping(src, (*slot.val.get()).as_mut_ptr(), 1);
      // `Release`: the item-visibility publish paired with the consumer's probe.
      slot.seq.store(seq.wrapping_add(1), Ordering::Release);
    }
    self.prod.idx.set(idx + 1);
    // `Release`: `len` reads this counter as a plain observation. A selector
    // that probes after parking runs `heavy_barrier` first, and this `Release`
    // store pairs with its `Acquire` load, so the wake edge needs no `SeqCst`.
    self
      .prod
      .tail_seq
      .store(seq.wrapping_add(1), Ordering::Release);
    true
  }

  #[inline]
  fn try_pop(&self) -> Option<T> {
    let head = self.cons.head_seq.load(Ordering::Relaxed);
    let (chunk, idx) = self.ready_head()?;
    if self.cons.idx.get() == CHUNK_CAP {
      // Every item of the consumer's chunk was read, so the producer may reuse it.
      self.recycle_chunk(self.cons.chunk.get());
      self.cons.chunk.set(chunk);
    }
    // SAFETY: the stamp check published `slot_li[idx]`, and this single
    // consumer reads it exactly once.
    let val = unsafe { (*(*chunk.as_ptr()).slot_li[idx].val.get()).assume_init_read() };
    self.cons.idx.set(idx + 1);
    self
      .cons
      .head_seq
      .store(head.wrapping_add(1), Ordering::Release);
    Some(val)
  }

  #[inline]
  fn len(&self) -> usize {
    // `Acquire`: a selector's post-park emptiness fallback reads these counters
    // after `heavy_barrier`, pairing with the producer's `Release` tail publish.
    let head = self.cons.head_seq.load(Ordering::Acquire);
    let tail = self.prod.tail_seq.load(Ordering::Acquire);
    // The consumer may advance `head_seq` before the producer publishes
    // `tail_seq`, so clamp the signed difference instead of wrapping.
    (tail.wrapping_sub(head) as i64).max(0) as usize
  }

  #[inline]
  fn cap(&self) -> Option<usize> {
    None
  }
}

impl<T> RawSelectQueue for SpscSeg<T> {
  type Token = u8;

  /// Claims the head without consuming it, which a selector confirms before reading.
  #[inline]
  fn try_select(&self) -> Option<Self::Token> {
    self.ready_head().map(|_| 1)
  }

  #[inline]
  unsafe fn read_token(&self, _token: Self::Token) -> T {
    self.try_pop().expect("SpscSeg token must read valid item")
  }
}

impl<T> Drop for SpscSeg<T> {
  fn drop(&mut self) {
    let mut head_seq = *self.cons.head_seq.get_mut();
    let tail_seq = *self.prod.tail_seq.get_mut();
    let mut chunk_opt = Some(self.cons.chunk.get());
    let mut idx = self.cons.idx.get();
    let mut freed = 0usize;

    while let Some(chunk) = chunk_opt {
      // SAFETY: exclusive `&mut self` walk over active chain starting at `cons.chunk`.
      let raw = unsafe { &mut *chunk.as_ptr() };
      while head_seq != tail_seq && idx < CHUNK_CAP {
        // SAFETY: active item in `[head_seq..tail_seq)`.
        unsafe { (*raw.slot_li[idx].val.get_mut()).assume_init_drop() };
        idx += 1;
        head_seq = head_seq.wrapping_add(1);
      }
      let next_ptr = *raw.next.get_mut();
      // SAFETY: `chunk` came from `Box::into_raw`.
      drop(unsafe { Box::from_raw(chunk.as_ptr()) });
      freed += 1;
      chunk_opt = NonNull::new(next_ptr);
      idx = 0;
    }

    let spare = *self.spare.get_mut();
    if !spare.is_null() {
      // SAFETY: `spare` is unlinked heap chunk owned exclusively here.
      drop(unsafe { Box::from_raw(spare) });
      freed += 1;
    }
    note_freed_block(freed);
  }
}
