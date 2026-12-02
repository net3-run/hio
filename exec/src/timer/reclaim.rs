//! 1 Hz reclaim-hook registry.

use alloc::{
  rc::{Rc, Weak},
  vec::Vec,
};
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
///
/// The list borrows the snapshot-buffer trick of [`hio_slab::HookDrainList`] but
/// not its storage: a hook is owned by this list and removed through a
/// generation-guarded [`ReclaimId`], while `HookDrainList` keeps weak handles an
/// external owner must keep alive. A weak hook that needs that ownership model
/// wraps its owner in [`WeakReclaim`] and registers the resulting strong `Rc`.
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
  ///
  /// A [`WeakReclaim`] adapter whose owner dropped stays registered, so this
  /// reports `false` until the adapter is unregistered; use
  /// [`Self::has_active`] to test whether any hook is still alive.
  #[inline]
  pub(crate) fn is_empty(&self) -> bool {
    self.hook_tbl.borrow().is_empty()
  }

  /// Whether at least one registered hook is still alive.
  ///
  /// A [`WeakReclaim`] adapter stays registered after its owner drops but then
  /// reports [`ReclaimHook::is_alive`] as `false`, so ignoring it here lets an
  /// otherwise idle loop park unbounded. A live hook keeps the schedule armed
  /// even when [`ReclaimHook::has_reclaim`] is momentarily `false`.
  #[inline]
  pub(crate) fn has_active(&self) -> bool {
    !self.is_empty()
      && self
        .hook_tbl
        .borrow()
        .iter()
        .any(|(_, hook)| hook.is_alive())
  }

  /// Nanosecond deadline of the next reclaim tick, or `None` when no
  /// registered hook is still alive.
  pub(crate) fn next_reclaim_ns(&self) -> Option<u64> {
    if !self.has_active() {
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
  ///
  /// The hooks are moved into the reused snapshot buffer while the table is
  /// borrowed, then dropped once that borrow is gone, so a hook destructor may
  /// register or unregister another hook without a re-entrant borrow panic. A
  /// destructor that re-enters [`Self::register`] is swept as well: the snapshot
  /// repeats until the table stays empty, and only then is the buffer restored.
  pub(crate) fn clear(&self) {
    let mut snap_li = take(&mut *self.snap_li.borrow_mut());
    loop {
      {
        let hook_tbl = self.hook_tbl.borrow();
        snap_li.extend(hook_tbl.iter().map(|(key, hook)| (key, Rc::clone(hook))));
      }
      {
        let mut hook_tbl = self.hook_tbl.borrow_mut();
        // The clone in `snap_li` keeps each hook alive, so the removed `Rc`
        // never runs a destructor under the borrow.
        for (key, _) in &snap_li {
          let _ = hook_tbl.remove(*key);
        }
      }
      // Dropping the removed hooks runs their destructors outside every borrow,
      // so one may call `register` and repopulate the table.
      snap_li.clear();
      if self.hook_tbl.borrow().is_empty() {
        break;
      }
    }
    *self.snap_li.borrow_mut() = snap_li;
  }
}

/// [`ReclaimHook`] that only keeps its owner alive weakly.
///
/// Downstream pools and caches register this wrapper instead of a strong `Rc`
/// clone, so the executor's 1 Hz tick never extends the lifetime of an owner a
/// caller already dropped. An upgrade per tick is the whole cost; once the owner
/// is gone the tick becomes a no-op, [`ReclaimHook::is_alive`] reports `false`
/// and [`ReclaimHook::has_reclaim`] reports `false` too, which lets an
/// otherwise idle loop park unbounded.
///
/// The wrapper is `!Send + !Sync` like the hook list it belongs to, because the
/// owner is an `Rc` bound to one core.
pub struct WeakReclaim<T: ?Sized> {
  /// Owner upgraded for every reclaim tick.
  target: Weak<T>,
}

impl<T: ?Sized> WeakReclaim<T> {
  /// Wraps `target` without keeping it alive.
  #[inline]
  pub fn new(target: &Rc<T>) -> Self {
    Self {
      target: Rc::downgrade(target),
    }
  }

  /// Whether the owner is still alive.
  #[inline]
  pub fn is_alive(&self) -> bool {
    self.target.strong_count() > 0
  }
}

impl<T: ReclaimHook + ?Sized> ReclaimHook for WeakReclaim<T> {
  #[inline]
  fn on_reclaim(&self, now_ns: u64) {
    if let Some(target) = self.target.upgrade() {
      target.on_reclaim(now_ns);
    }
  }

  #[inline]
  fn has_reclaim(&self) -> bool {
    self
      .target
      .upgrade()
      .is_some_and(|target| target.has_reclaim())
  }

  #[inline]
  fn is_alive(&self) -> bool {
    WeakReclaim::is_alive(self)
  }
}

#[cfg(test)]
#[path = "../../tests/unit/reclaim.rs"]
mod test;
