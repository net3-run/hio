//! 1 Hz reclaim-hook registry.

use alloc::{rc::Rc, vec::Vec};
use core::{
  cell::{Cell, RefCell},
  marker::PhantomData,
  mem::take,
};

use hio_slab::{GenSlab, ReadyKey};
use hio_trait::ReclaimHook;

use crate::portable::guard_unwind;

/// Period of the idle-memory reclaim tick, in nanoseconds.
pub const RECLAIM_INTERVAL_NS: u64 = 1_000_000_000;

/// Handle of one registered reclaim hook.
///
/// The value is the encoded [`ReadyKey`] of the hook in the generation-tagged
/// slot table, so an unregister finds the entry in O(1) and a stale handle can
/// never name a hook that reused the slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReclaimId(u64);

/// One hook snapshot element: the key still stored and the handle it names.
type ReclaimSnap = (ReadyKey, Rc<dyn ReclaimHook>);

/// Hooks that run on the 1 Hz reclaim tick of one core.
///
/// The list is `!Send + !Sync`: a hook may hold a buffer pool or a slab bound to
/// the owning core. Callbacks run after the table borrow is released, so a hook
/// may register or unregister another hook without a re-entrant borrow panic.
/// The generation-tagged table makes liveness checks O(1), and the snapshot
/// buffer is reused across ticks, so an idle 1 Hz tick allocates nothing.
pub(crate) struct ReclaimHookList {
  /// Registered hooks in dense slot order.
  hook_tbl: RefCell<GenSlab<Rc<dyn ReclaimHook>>>,
  /// Reused snapshot buffer of one reclaim tick.
  snap_li: RefCell<Vec<ReclaimSnap>>,
  /// Clock reading of the last reclaim tick.
  last_reclaim_ns: Cell<u64>,
  /// Keeps the list `!Send + !Sync`.
  _marker: PhantomData<*mut ()>,
}

impl ReclaimHookList {
  /// Creates an empty list whose first tick is due one interval after `origin_ns`.
  #[inline]
  pub(crate) fn new(origin_ns: u64) -> Self {
    Self {
      hook_tbl: RefCell::new(GenSlab::new()),
      snap_li: RefCell::new(Vec::new()),
      last_reclaim_ns: Cell::new(origin_ns),
      _marker: PhantomData,
    }
  }

  /// Registers `hook` and returns its handle.
  ///
  /// Registering into an empty list starts the tick schedule at `now_ns`, so a
  /// fresh hook waits one full interval before its first callback.
  pub(crate) fn register(&self, hook: Rc<dyn ReclaimHook>, now_ns: u64) -> ReclaimId {
    let mut hook_tbl = self.hook_tbl.borrow_mut();
    if hook_tbl.is_empty() {
      self.last_reclaim_ns.set(now_ns);
    }
    ReclaimId(hook_tbl.insert(hook).encode())
  }

  /// Removes the hook named by `id`.
  ///
  /// The removed `Rc` is released after the table borrow ended, so a hook
  /// destructor may touch the list again.
  pub(crate) fn unregister(&self, id: ReclaimId) -> bool {
    let removed = self.hook_tbl.borrow_mut().remove(ReadyKey::decode(id.0));
    removed.is_some()
  }

  /// Whether no reclaim hooks are registered.
  #[inline]
  pub(crate) fn is_empty(&self) -> bool {
    self.hook_tbl.borrow().is_empty()
  }

  /// Nanosecond deadline of the next reclaim tick, or `None` when empty.
  pub(crate) fn next_reclaim_ns(&self) -> Option<u64> {
    if self.hook_tbl.borrow().is_empty() {
      return None;
    }
    Some(
      self
        .last_reclaim_ns
        .get()
        .saturating_add(RECLAIM_INTERVAL_NS),
    )
  }

  /// Runs every hook when a full interval passed since the last tick.
  ///
  /// The snapshot is taken and the table borrow released before any callback
  /// runs, so a hook may unregister a sibling (skipped in this tick) or register
  /// a new one (kept for the next tick). The buffer is taken out of its cell and
  /// put back, so a steady tick performs no heap allocation.
  pub(crate) fn run_due(&self, now_ns: u64) -> usize {
    if now_ns
      < self
        .last_reclaim_ns
        .get()
        .saturating_add(RECLAIM_INTERVAL_NS)
    {
      return 0;
    }
    self.last_reclaim_ns.set(now_ns);
    let mut snap_li = take(&mut *self.snap_li.borrow_mut());
    snap_li.clear();
    {
      let hook_tbl = self.hook_tbl.borrow();
      if hook_tbl.is_empty() {
        *self.snap_li.borrow_mut() = snap_li;
        return 0;
      }
      snap_li.extend(hook_tbl.iter().map(|(key, hook)| (key, Rc::clone(hook))));
    }
    let mut ran_cnt = 0;
    for (key, hook) in &snap_li {
      if !self.hook_tbl.borrow().contains(*key) {
        continue;
      }
      // The hook is user code: contain its panic so it cannot unwind through
      // `block_on` or `poll_step`. The tick still counts as served.
      let _ = guard_unwind(|| hook.on_reclaim(now_ns));
      ran_cnt += 1;
    }
    snap_li.clear();
    *self.snap_li.borrow_mut() = snap_li;
    ran_cnt
  }

  /// Removes every hook, releasing them after the borrow ended.
  pub(crate) fn clear(&self) {
    self.hook_tbl.borrow_mut().reset();
    take(&mut *self.snap_li.borrow_mut());
  }
}
