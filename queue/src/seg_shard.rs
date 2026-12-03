//! Shared sharded-lane mechanics for the MPSC and MPMC segmented queues.
//!
//! Both shard queues pin a producer thread to one lane and keep a bitmap of the
//! live lanes. The lane table, first-install race, spare trimming, bitmap scan
//! and destruction are identical, so this module owns them generically over the
//! lane type; each queue only supplies its own consumer scan policy.

#[cfg(test)]
use core::mem::ManuallyDrop;
use core::{
  array::from_fn,
  cell::Cell,
  fmt, ptr,
  sync::atomic::{AtomicPtr, AtomicUsize, Ordering},
};
#[cfg(test)]
use std::sync::Barrier;

use crate::{pad::CachePad, raw::RawQueue};

/// Number of producer lanes; a power of two so the lane index masks directly.
pub(crate) const SHARD_CNT: usize = 16;
/// Mask selecting one lane out of a [`SHARD_CNT`] bitmap.
pub(crate) const SHARD_MASK: usize = SHARD_CNT - 1;
/// Bitmap with every lane set; the dense scan skips the bit arithmetic.
const ALL_USED: usize = (1usize << SHARD_CNT) - 1;
/// A shard keeps its active set in one `usize` bitmap.
const _: () = assert!(SHARD_CNT <= usize::BITS as usize);

/// Process-wide monotonic producer counter handing each thread a distinct lane.
pub(crate) static NEXT_LANE: AtomicUsize = AtomicUsize::new(0);

thread_local! {
  /// Lane index cached on this thread; `usize::MAX` until the first send.
  pub(crate) static LANE: Cell<usize> = const { Cell::new(usize::MAX) };
}

/// Returns this thread's lane index, assigning one on first use.
///
/// A thread keeps its lane for its whole life, so a sender that stays on one
/// thread stays on one lane and keeps FIFO order within it. Concurrent sends
/// from several threads already have no defined relative order, so routing each
/// thread to its own lane preserves every ordering guarantee a caller can rely
/// on. Lanes are dense (`0, 1, 2, ...`) so the consumer scan stays short.
#[inline]
pub(crate) fn lane_idx() -> usize {
  LANE.with(|c| {
    let v = c.get();
    if v != usize::MAX {
      return v;
    }
    let v = NEXT_LANE.fetch_add(1, Ordering::Relaxed) & SHARD_MASK;
    c.set(v);
    v
  })
}

/// One independently installable lane payload.
pub(crate) trait Lane: RawQueue + Sized {
  /// Builds an unallocated lane with the spare capacity its shard fixes.
  fn new_lane() -> Self;

  /// Releases the lane's cached spare blocks and returns how many were freed.
  fn trim_spare(&self) -> usize;
}

/// Lazily installed lane table shared by every shard queue.
pub(crate) struct Shard<L> {
  /// Lane slots installed on first use: an idle channel pays one null pointer
  /// per lane instead of a full padded queue shell.
  slot_li: [AtomicPtr<L>; SHARD_CNT],
  /// Bit `i` is set once lane `i` has received a push. Written only when a new
  /// bit appears, so after warm-up it is a read-only line.
  used: CachePad<AtomicUsize>,
}

// SAFETY: every lane obeys its own `Send` contract for `T: Send`, and the table
// only adds routing.
unsafe impl<L: Send> Send for Shard<L> {}
// SAFETY: producers only read `used` (monotonic `fetch_or`) and push into their
// own lane; consumers only probe installed lanes.
unsafe impl<L: Sync> Sync for Shard<L> {}

impl<L> Shard<L> {
  /// Constructs an empty table with no lane installed yet.
  #[inline]
  pub(crate) fn new() -> Self {
    Self {
      slot_li: from_fn(|_| AtomicPtr::new(ptr::null_mut())),
      used: CachePad::new(AtomicUsize::new(0)),
    }
  }

  /// Returns lane `i`, installing it on first use.
  ///
  /// The first producer of a lane may race another producer of the same lane:
  /// the loser frees its fresh shell and uses the published one.
  #[inline]
  pub(crate) fn lane(&self, i: usize) -> &L
  where
    L: Lane,
  {
    let p = self.slot_li[i].load(Ordering::Acquire);
    if p.is_null() {
      self.install_lane(i)
    } else {
      // SAFETY: the slot is written once by `install_lane` and owned by the
      // table until `Drop`; `Acquire` publishes the initialized lane.
      unsafe { &*p }
    }
  }

  /// Installs a fresh lane with a CAS; the loser frees its allocation.
  #[cold]
  #[inline(never)]
  fn install_lane(&self, i: usize) -> &L
  where
    L: Lane,
  {
    let fresh = Box::into_raw(Box::new(L::new_lane()));
    self.publish_lane(i, fresh)
  }

  /// Publishes a freshly built lane into slot `i`.
  ///
  /// Exactly one racer wins the CAS and the table owns its lane until `Drop`.
  /// Every loser frees its own still-unpublished lane and uses the winner's.
  fn publish_lane(&self, i: usize, fresh: *mut L) -> &L {
    match self.slot_li[i].compare_exchange(
      ptr::null_mut(),
      fresh,
      Ordering::AcqRel,
      Ordering::Acquire,
    ) {
      Ok(_) => {
        // SAFETY: the successful CAS published `fresh`.
        unsafe { &*fresh }
      }
      Err(prev) => {
        // SAFETY: the failed CAS left `fresh` unpublished and uniquely owned.
        unsafe { drop(Box::from_raw(fresh)) };
        // SAFETY: `prev` is the value another installer published.
        unsafe { &*prev }
      }
    }
  }

  /// Test seam for the first-install race: every caller allocates its own lane
  /// and parks on `barrier` before any CAS, so all but one are guaranteed to
  /// take the loser branch instead of relying on the scheduler.
  #[cfg(test)]
  pub(crate) fn install_race_for_test(&self, i: usize, barrier: &Barrier) -> &L
  where
    L: Lane,
  {
    let fresh = Box::into_raw(Box::new(L::new_lane()));
    barrier.wait();
    self.publish_lane(i, fresh)
  }

  /// Loads lane `i` without installing it; `None` means the lane never ran.
  #[inline]
  pub(crate) fn lane_loaded(&self, i: usize) -> Option<&L> {
    let p = self.slot_li[i].load(Ordering::Acquire);
    if p.is_null() {
      None
    } else {
      // SAFETY: the slot is written once and owned by the table.
      unsafe { Some(&*p) }
    }
  }

  /// Frees every installed lane's cached spare blocks and returns the count.
  pub(crate) fn trim_spare(&self) -> usize
  where
    L: Lane,
  {
    let mut freed = 0;
    for slot in &self.slot_li {
      // `Acquire`: the lane's fields (`SparePool` included) are written before
      // the installing CAS publishes the pointer, so only an acquire read makes
      // them visible.
      let p = slot.load(Ordering::Acquire);
      if !p.is_null() {
        // SAFETY: the slot holds an installed lane owned by the table.
        freed += unsafe { &*p }.trim_spare();
      }
    }
    freed
  }

  /// Returns the live-lane bitmap with `Acquire`, pairing with the producers'
  /// `Release` bit sets.
  ///
  /// The message itself is published by the lane's own release store, not by
  /// this bit, so a lane seen here may still read empty; that is a legal miss
  /// for every caller (blocking and async recheck before parking).
  #[inline]
  pub(crate) fn used(&self) -> usize {
    self.used.load(Ordering::Acquire)
  }

  /// Sets lane `i`'s live bit.
  #[inline]
  pub(crate) fn mark_used(&self, i: usize) {
    let bit = 1usize << i;
    // `Relaxed` probe first: the line is read-only after warm-up, so the
    // `fetch_or` runs at most once per lane instead of on every push.
    if self.used.load(Ordering::Relaxed) & bit == 0 {
      self.used.fetch_or(bit, Ordering::Release);
    }
  }

  /// Approximate number of messages queued across every installed lane.
  #[inline]
  pub(crate) fn len(&self) -> usize
  where
    L: RawQueue,
  {
    let mut len = 0;
    for slot in &self.slot_li {
      // `Acquire`, for the same publication reason as [`Self::trim_spare`].
      let p = slot.load(Ordering::Acquire);
      if !p.is_null() {
        // SAFETY: the slot holds an installed lane owned by the table.
        len += unsafe { &*p }.len();
      }
    }
    len
  }

  /// Pushes `src` into this thread's lane.
  ///
  /// # Safety
  ///
  /// Forwards the [`RawQueue::try_push_ptr`] contract to the installed lane.
  #[inline]
  pub(crate) unsafe fn try_push_ptr(&self, src: *const L::Item) -> bool
  where
    L: Lane,
  {
    let idx = lane_idx();
    let lane = self.lane(idx);
    self.mark_used(idx);
    // SAFETY: `idx < SHARD_CNT` by the mask, and the caller's contract forwards
    // to the installed lane unchanged.
    unsafe { lane.try_push_ptr(src) }
  }

  /// Pushes a value into a chosen lane and marks it used.
  ///
  /// Tests use this to place a producer on a high lane without driving the
  /// process-wide thread counter.
  #[cfg(test)]
  pub(crate) fn push_to_lane(&self, idx: usize, val: L::Item)
  where
    L: Lane,
  {
    let lane = self.lane(idx);
    self.mark_used(idx);
    let val = ManuallyDrop::new(val);
    // SAFETY: `lane` is installed and `try_push_ptr` copies the value once.
    let ok = unsafe { RawQueue::try_push_ptr(lane, ptr::from_ref(&*val)) };
    assert!(ok, "a fresh lane accepts one push");
  }

  /// Number of installed lanes; tests assert the lazy install boundary.
  #[cfg(test)]
  pub(crate) fn installed_cnt(&self) -> usize {
    self
      .slot_li
      .iter()
      .filter(|slot| !slot.load(Ordering::Relaxed).is_null())
      .count()
  }
}

impl<L> fmt::Debug for Shard<L> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    debug_shard(f, "Shard", self.used())
  }
}

impl<L> Default for Shard<L> {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl<L> Drop for Shard<L> {
  fn drop(&mut self) {
    for slot in &mut self.slot_li {
      let p = *slot.get_mut();
      if !p.is_null() {
        // SAFETY: `drop` has exclusive access; every installed lane came from
        // one `Box::into_raw` in `install_lane` and is freed exactly once.
        unsafe { drop(Box::from_raw(p)) };
      }
    }
  }
}

/// Formats one shard queue: its type name, lane count and live-lane bitmap.
#[inline]
pub(crate) fn debug_shard(f: &mut fmt::Formatter<'_>, name: &str, used: usize) -> fmt::Result {
  f.debug_struct(name)
    .field("shard_cnt", &SHARD_CNT)
    .field("used", &used)
    .finish_non_exhaustive()
}

/// Probes every used lane after `start` once and returns the first hit.
///
/// With every lane live a plain index walk measures cheaper than bit
/// arithmetic; otherwise only the set bits after `start` are visited, and the
/// probe order wraps around the lane array.
#[inline]
pub(crate) fn scan_used<R>(
  used: usize,
  start: usize,
  mut probe: impl FnMut(usize) -> Option<R>,
) -> Option<R> {
  if used == ALL_USED {
    for off in 1..SHARD_CNT {
      if let Some(hit) = probe((start + off) & SHARD_MASK) {
        return Some(hit);
      }
    }
    return None;
  }
  // Rotate the lane bits so bit 0 is the lane after `start`; the start bit lands
  // on bit 63, which the `SHARD_CNT` mask never reaches.
  let mut bits = used.rotate_right((start + 1) as u32) & !(1usize << (usize::BITS - 1));
  while bits != 0 {
    let j = bits.trailing_zeros() as usize;
    bits &= bits - 1;
    if let Some(hit) = probe((start + 1 + j) & SHARD_MASK) {
      return Some(hit);
    }
  }
  None
}

/// Probes the `start` lane first, then every other used lane after it.
///
/// Both shard flavors keep a hot lane they probe before the sweep. The hot probe
/// may carry side effects (resetting a scan hint); the remaining sweep visits
/// each other used lane exactly once and wraps around the lane array.
#[inline]
pub(crate) fn scan_used_hot<R>(
  used: usize,
  start: usize,
  mut hot: impl FnMut(usize) -> Option<R>,
  rest: impl FnMut(usize) -> Option<R>,
) -> Option<R> {
  if used == 0 {
    return None;
  }
  if used & (1usize << start) != 0
    && let Some(hit) = hot(start)
  {
    return Some(hit);
  }
  scan_used(used, start, rest)
}

/// Generates the lane-table tests shared by [`MpscShardSeg`] and
/// [`MpmcShardSeg`](crate::MpmcShardSeg).
///
/// Both queues own the same [`Shard`] table and first-install race; only the
/// consumer scan differs, which the `probe_reset` block clears between the
/// producer push and the probe count (empty for MPSC, hot-lane reset for MPMC).
#[cfg(test)]
macro_rules! shard_lane_tests {
  ($queue:ty, $probe_reset:block) => {
    use core::{mem::ManuallyDrop, ptr, sync::atomic::Ordering};
    use std::{sync::Barrier, thread};

    use super::*;
    use crate::seg_shard::{LANE, NEXT_LANE};

    #[test]
    fn single_thread_roundtrip_and_len() {
      let q = <$queue>::new();
      for i in 0..300 {
        assert!(q.try_push(i).is_ok());
      }
      assert_eq!(q.len(), 300);
      let mut seen = 0;
      while let Some(v) = q.try_pop() {
        assert!(v < 300);
        seen += 1;
      }
      assert_eq!(seen, 300);
      assert!(q.try_pop().is_none());
    }

    #[test]
    fn select_reads_available_item() {
      let q = <$queue>::new();
      assert!(q.try_select().is_none());
      assert!(q.try_push(7).is_ok());
      let tok = q.try_select().expect("one lane is ready");
      // SAFETY: token came from `try_select` on this queue.
      assert_eq!(unsafe { q.read_token(tok) }, 7);
      assert!(q.try_pop().is_none());
    }

    #[test]
    fn lanes_install_lazily() {
      let q = <$queue>::new();
      assert_eq!(
        q.shard.installed_cnt(),
        0,
        "a fresh channel installs no lane"
      );
      assert!(q.try_push(1).is_ok());
      assert_eq!(
        q.shard.installed_cnt(),
        1,
        "only the producer lane is installed"
      );
      assert_eq!(q.try_pop(), Some(1));
    }

    /// First-push race on one lane: a `Barrier` makes every racer allocate a
    /// shell before any CAS, so exactly one wins and the rest deterministically
    /// free their own shell. The loser must resolve to the winner's shell, never
    /// touch its freed one, and every value must still pop. Miri's leak checker
    /// covers the freed loser shells; its UAF checker catches a push through the
    /// freed shell.
    #[test]
    fn same_lane_first_install_race_keeps_one_shell() {
      let racer_cnt = if cfg!(miri) { 2 } else { 4 };
      let per = if cfg!(miri) { 2 } else { 4 };
      let lane = 5usize;
      let q = <$queue>::new();
      let barrier = Barrier::new(racer_cnt);
      thread::scope(|scope| {
        for racer in 0..racer_cnt {
          let q = &q;
          let barrier = &barrier;
          scope.spawn(move || {
            let installed = q.shard.install_race_for_test(lane, barrier);
            let published = q.shard.lane_loaded(lane).expect("the lane is installed");
            assert!(
              ptr::eq(installed, published),
              "loser must use the published shell, not its freed one"
            );
            for k in 0..per {
              let v = (racer * per + k) as u64;
              let v = ManuallyDrop::new(v);
              // SAFETY: `installed` is the published lane and the value is copied once.
              assert!(unsafe { RawQueue::try_push_ptr(installed, ptr::from_ref(&*v)) });
            }
          });
        }
      });
      q.shard.mark_used(lane);
      let total = racer_cnt * per;
      let mut got = 0;
      while q.try_pop().is_some() {
        got += 1;
      }
      assert_eq!(got, total, "a push through a foreign shell was lost");
      assert_eq!(q.len(), 0);
      let _ = q.trim_spare();
      for i in 0..SHARD_CNT {
        assert_eq!(
          q.shard.lane_loaded(i).is_some(),
          i == lane,
          "lane {i} installed"
        );
      }
    }

    #[test]
    fn sparse_lane_probes_only_its_bit() {
      let q = <$queue>::new();
      q.shard.push_to_lane(15, 7u64);
      assert_eq!(q.shard.used(), 1 << 15);
      $probe_reset
      q.probes.store(0, Ordering::Relaxed);
      assert_eq!(q.try_pop(), Some(7));
      // Exactly the one ready lane is probed; the drained/empty lanes are
      // skipped before the counter is bumped.
      assert_eq!(q.probes.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn producer_lands_on_a_high_lane() {
      // `NEXT_LANE` is process-wide, so a parallel test can consume lane 15
      // between the store and the spawn; retry with a fresh queue until the
      // spawned producer actually owns the high lane.
      for _ in 0..64 {
        let q = <$queue>::new();
        NEXT_LANE.store(15, Ordering::Relaxed);
        let lane = thread::scope(|scope| {
          let qr = &q;
          scope
            .spawn(|| {
              let v = 7u64;
              // SAFETY: `q` outlives the scope, and the value is copied once.
              assert!(unsafe { RawQueue::try_push_ptr(qr, ptr::from_ref(&v)) });
              LANE.with(|c| c.get())
            })
            .join()
            .expect("producer thread")
        });
        if lane == 15 {
          assert_eq!(q.shard.used(), 1 << 15);
          assert_eq!(q.try_pop(), Some(7));
          return;
        }
      }
      panic!("could not place a producer on lane 15");
    }
  };
}

#[cfg(test)]
pub(crate) use shard_lane_tests;
