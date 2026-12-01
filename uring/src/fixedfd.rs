#![cfg(all(target_os = "linux", any(feature = "net", feature = "fs")))]

//! Sparse fixed-file table shared by sockets and files.
//!
//! Every descriptor adopted by a loop may own an index in one sparse
//! `IORING_REGISTER_FILES2` table, which removes the per-operation descriptor
//! reference counting from the kernel hot path. A table that the kernel cannot
//! register, or that is already full, degrades to plain descriptors without
//! rejecting the operation.
//!
//! The table is shared by the network and file layers, so one loop has one
//! registration covering both kinds of descriptor. An entry is cleared before
//! its descriptor is closed, because the kernel resolves a fixed index when it
//! consumes the submission and must never be left naming a closed descriptor
//! number.

use std::{
  cell::{Cell, RefCell},
  ffi::c_void,
  mem::{replace, size_of},
  os::fd::RawFd,
  ptr::null,
  rc::Rc,
};

use crate::uring::{
  DriverInner,
  abi::{
    IORING_REGISTER_FILES, IORING_REGISTER_FILES_UPDATE, IORING_REGISTER_FILES2,
    IORING_RSRC_REGISTER_SPARSE, IORING_UNREGISTER_FILES, IoUringRsrcRegister, IoUringRsrcUpdate,
  },
  ring::RawRing,
};

/// Fixed-descriptor index that no handle holds.
///
/// The sentinel keeps the field at 4 bytes; `Option<u32>` would take 8.
pub(crate) const NO_FIXED_IDX: u32 = u32::MAX;

/// Resolves the stored sentinel into the index a handle owns, if any.
///
/// Sockets and files keep the same `u32` field, so both handles expose the
/// index through this one decoder instead of repeating the sentinel test.
#[inline]
pub(crate) fn decode_fixed_idx(idx: u32) -> Option<u32> {
  (idx != NO_FIXED_IDX).then_some(idx)
}

/// Whether a fixed-descriptor table was registered with the kernel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TableState {
  /// No registration was attempted yet.
  Uninit,
  /// The table is registered and usable.
  Active,
  /// Registration failed or was disabled; operations use raw descriptors.
  Disabled,
}

/// State of one table slot.
///
/// A file handle reserves its index when it is adopted and the kernel learns it
/// on the first operation that names it, so opening and dropping a handle that
/// never transfers anything costs no registration call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
  /// The index is available.
  Free,
  /// The index is bound to a descriptor the kernel does not know yet.
  Pending(RawFd),
  /// The index is bound in the kernel table.
  Registered,
}

/// Sparse table of registered file descriptors owned by one loop.
pub(crate) struct FixedFdTable {
  /// Slots the table may hold.
  cap: u32,
  /// Next never-used slot index.
  next_idx: u32,
  /// Released slot indices available for reuse.
  free_li: Vec<u32>,
  /// State of every slot, indexed by slot number.
  slot_li: Vec<Slot>,
  /// Slots currently bound to a live descriptor.
  live_cnt: u32,
  /// Registration state.
  state: TableState,
}

impl FixedFdTable {
  /// Builds an unregistered table with `cap` slots.
  #[inline]
  pub(crate) fn new(cap: u32) -> Self {
    Self {
      cap,
      next_idx: 0,
      free_li: Vec::new(),
      slot_li: vec![Slot::Free; cap as usize],
      live_cnt: 0,
      state: TableState::Uninit,
    }
  }

  /// Slots the table was built with.
  #[inline]
  pub(crate) fn cap(&self) -> u32 {
    self.cap
  }

  /// Slots currently bound to a live descriptor.
  #[inline]
  pub(crate) fn live_cnt(&self) -> u32 {
    self.live_cnt
  }

  /// Whether the kernel accepted the table.
  #[inline]
  pub(crate) fn is_active(&self) -> bool {
    self.state == TableState::Active
  }

  /// Registers the table on first use.
  ///
  /// A sparse table is preferred; a kernel without it falls back to the plain
  /// descriptor array, and a rejected table disables the fast path.
  fn ensure_registered(&mut self, ring: &RawRing) -> bool {
    match self.state {
      TableState::Active => return true,
      TableState::Disabled => return false,
      TableState::Uninit => {}
    }
    if self.cap == 0 {
      self.state = TableState::Disabled;
      return false;
    }
    let reg = IoUringRsrcRegister {
      nr: self.cap,
      flag: IORING_RSRC_REGISTER_SPARSE,
      ..IoUringRsrcRegister::default()
    };
    // `nr_arg` for `IORING_REGISTER_FILES2` is the size of the description,
    // while the slot count travels in `nr`.
    let res = ring.register(
      IORING_REGISTER_FILES2,
      (&raw const reg).cast::<c_void>(),
      size_of::<IoUringRsrcRegister>() as u32,
    );
    let ok = match res {
      Ok(_) => true,
      Err(err) => match err.raw_os_error() {
        Some(code) if code == libc::EINVAL || code == libc::EOPNOTSUPP => {
          // Older kernels know only the plain array, where `-1` marks a hole.
          // A failed reservation disables the table instead of aborting.
          let mut empty_li = Vec::new();
          if empty_li.try_reserve_exact(self.cap as usize).is_err() {
            self.state = TableState::Disabled;
            return false;
          }
          empty_li.resize(self.cap as usize, -1 as RawFd);
          ring
            .register(
              IORING_REGISTER_FILES,
              empty_li.as_ptr().cast::<c_void>(),
              self.cap,
            )
            .is_ok()
        }
        _ => false,
      },
    };
    self.state = if ok {
      TableState::Active
    } else {
      TableState::Disabled
    };
    ok
  }

  /// Binds `fd` to `idx`, or to a hole when `fd` is negative.
  fn update_slot(ring: &RawRing, idx: u32, fd: RawFd) -> bool {
    let fd_val = fd;
    let up = IoUringRsrcUpdate {
      offset: idx,
      resv: 0,
      data: (&raw const fd_val).addr() as u64,
    };
    ring
      .register(
        IORING_REGISTER_FILES_UPDATE,
        (&raw const up).cast::<c_void>(),
        1,
      )
      .is_ok()
  }

  /// Reserves an index for `fd` without registering it with the kernel.
  ///
  /// [`Self::commit`] performs the registration when the handle first needs
  /// the index, so an adopted descriptor that never transfers anything, or a
  /// socket that lives for only a few submissions, costs no table update at
  /// all.
  pub(crate) fn reserve(&mut self, ring: &RawRing, fd: RawFd) -> Option<u32> {
    if !self.ensure_registered(ring) {
      return None;
    }
    let idx = self.take_idx()?;
    self.slot_li[idx as usize] = Slot::Pending(fd);
    self.live_cnt += 1;
    Some(idx)
  }

  /// Registers reserved slot `idx`, reporting whether an operation may name it.
  pub(crate) fn commit(&mut self, ring: &RawRing, idx: u32) -> bool {
    if self.state != TableState::Active {
      return false;
    }
    match self.slot_li.get(idx as usize) {
      Some(Slot::Registered) => true,
      Some(&Slot::Pending(fd)) => {
        if !Self::update_slot(ring, idx, fd) {
          // One refused update is not a verdict on the table: `ENOMEM` is
          // retryable, so the slot stays bound and the next operation of the
          // handle tries again while this one addresses the raw descriptor.
          // Freeing the index here would let another handle claim it and then
          // make this one submit under a descriptor it does not own.
          return false;
        }
        self.slot_li[idx as usize] = Slot::Registered;
        true
      }
      _ => false,
    }
  }

  /// Claims a free slot index.
  fn take_idx(&mut self) -> Option<u32> {
    // Every index stays below `cap <= NO_FIXED_IDX`, so the sentinel that
    // marks a handle without a slot never names a live index.
    match self.free_li.pop() {
      Some(idx) => Some(idx),
      None if self.next_idx < self.cap => {
        let idx = self.next_idx;
        self.next_idx += 1;
        Some(idx)
      }
      None => None,
    }
  }

  /// Clears the slot `idx` and returns it to the free list.
  pub(crate) fn release(&mut self, ring: &RawRing, idx: u32) {
    let Some(slot) = self.slot_li.get_mut(idx as usize) else {
      return;
    };
    // A twice-released index is already back on the free list.
    if *slot == Slot::Free {
      return;
    }
    let previous = replace(slot, Slot::Free);
    self.live_cnt = self.live_cnt.saturating_sub(1);
    // A reserved index never reached the kernel, so there is nothing to clear.
    if matches!(previous, Slot::Pending(_)) || self.state != TableState::Active {
      self.free_li.push(idx);
      return;
    }
    // The clear still runs so the kernel table stops naming the closing
    // descriptor. Its failure is tolerated: the index rejoins the free list
    // anyway and the next `alloc` retries the update before any submission
    // names the slot again, while a dropped index would leak the capacity for
    // the loop's whole life.
    let cleared = Self::update_slot(ring, idx, -1);
    debug_assert!(cleared, "fixed slot clear failed; the next alloc retries");
    self.free_li.push(idx);
  }

  /// Drops the table before the ring descriptor closes.
  pub(crate) fn unregister(&mut self, ring: &RawRing) {
    if self.state != TableState::Active {
      return;
    }
    let _ = ring.register(IORING_UNREGISTER_FILES, null(), 0);
    self.state = TableState::Disabled;
  }
}

/// One fixed-table index whose release landed while the driver was borrowed.
struct PendingFixedRelease {
  /// Loop that owns the table.
  driver: Rc<RefCell<DriverInner>>,
  /// Index the handle gave back.
  idx: u32,
}

thread_local! {
  /// Fast thread-local flag skipping `PENDING_FIXED_RELEASE.borrow_mut()` when empty.
  static HAS_PENDING_FIXED_RELEASE: Cell<bool> = const { Cell::new(false) };
  /// Fixed-table indices whose release landed while the driver was borrowed.
  ///
  /// A handle dropped inside the completion pass cannot take the driver cell,
  /// so its index waits here and returns to the table on the next drain
  /// outside that borrow instead of being lost for the driver's life.
  static PENDING_FIXED_RELEASE: RefCell<Vec<PendingFixedRelease>> =
    const { RefCell::new(Vec::new()) };
}

/// Queues the release of one fixed-table index for the next drain.
#[cfg(feature = "fs")]
pub(crate) fn defer_fixed_release(driver: Rc<RefCell<DriverInner>>, idx: u32) {
  HAS_PENDING_FIXED_RELEASE.with(|flag| flag.set(true));
  PENDING_FIXED_RELEASE.with(|li| {
    li.borrow_mut().push(PendingFixedRelease { driver, idx });
  });
}

/// Releases every queued index whose driver is no longer borrowed.
///
/// The owner calls this after it drops its driver borrow, alongside the
/// descriptor-reference drain, so a re-entrant handle teardown still returns
/// its index before the loop stages the next adoption.
pub(crate) fn drain_pending_fixed_release() {
  if !HAS_PENDING_FIXED_RELEASE.with(Cell::get) {
    return;
  }
  PENDING_FIXED_RELEASE.with(|li| {
    let mut li = li.borrow_mut();
    let mut idx = 0;
    while idx < li.len() {
      // The handle is cloned so the release below never holds a borrow of the
      // queue while the driver cell is taken.
      let driver = Rc::clone(&li[idx].driver);
      let Ok(mut inner) = driver.try_borrow_mut() else {
        // A driver that is still borrowed keeps its index for a later drain.
        idx += 1;
        continue;
      };
      let slot = li[idx].idx;
      inner.release_or_defer_fixed_slot(slot);
      // The borrow ends before the queue is mutated again.
      drop(inner);
      li.swap_remove(idx);
    }
    HAS_PENDING_FIXED_RELEASE.with(|flag| flag.set(!li.is_empty()));
  });
}
