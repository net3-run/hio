#![cfg(all(target_os = "linux", feature = "tcp"))]

//! Kernel-shared provided buffer ring for managed receives.
//!
//! [`PbufRing`] maps one `io_uring_buf_ring` and registers it with
//! `IORING_REGISTER_PBUF_RING`. A receive carrying `IOSQE_BUFFER_SELECT` then
//! lets the kernel pick a block instead of blocking one buffer per socket, so
//! an idle connection holds no receive memory at all.
//!
//! The ring publishes only `target_cap` entries at steady state. A burst that
//! exhausts them makes the kernel report `-ENOBUFS`; [`PbufRing::refill_on_enobufs`]
//! then publishes a spare identifier so the caller can retry the receive
//! without seeing the error. Dropping a managed buffer returns its block to the
//! ring while the published depth is below the target and to the backing pool
//! otherwise, so a burst drains back to its steady state.
//!
//! The ring memory is shared with the kernel, so entries are written through
//! raw pointers instead of a `&mut [IoUringBuf]` slice: the kernel updates the
//! same cache line concurrently, and a mutable slice would claim exclusive
//! access to memory this side does not exclusively own.

use std::{
  cell::{Cell, RefCell},
  ffi::c_void,
  mem::{forget, offset_of, replace, size_of, take},
  os::fd::AsRawFd,
  ptr::null_mut,
  rc::{Rc, Weak},
  slice::from_raw_parts,
  sync::{
    Arc, Weak as SyncWeak,
    atomic::{AtomicU16, AtomicU32, Ordering},
  },
};

#[cfg(all(feature = "udp", feature = "tcp"))]
use hio_trait::{IoBufMut, SetLen};
use libc::{MAP_ANONYMOUS, MAP_FAILED, MAP_PRIVATE, PROT_READ, PROT_WRITE, mmap, munmap};

use crate::{
  net::{PlainBufStore, UringBufPoolInner, UringManagedBuf},
  uring::{
    DriverInner,
    abi::{
      IORING_REGISTER_PBUF_RING, IORING_UNREGISTER_PBUF_RING, IOU_PBUF_RING_INC, IoUringBuf,
      IoUringBufReg, sys_io_uring_register,
    },
    note_teardown_leak,
    ring::{RawRing, page_size, round_up_page},
  },
  wake::WakeInner,
};

/// Offset of the shared tail cursor inside the first ring entry.
const TAIL_OFF: usize = offset_of!(IoUringBuf, resv);

const _: () = assert!(TAIL_OFF == 14);

/// Smallest ring the kernel accepts, in entries.
const RING_CAP_MIN: usize = 64;

/// Largest ring the kernel accepts, in entries.
const RING_CAP_MAX: usize = 32_768;

/// Entries the ring publishes per requested buffer, absorbing short bursts.
const RING_DEPTH_SCALE: usize = 8;

/// Returned blocks one ring may hold unpublished before a tail store.
const TAIL_BATCH_MAX: u16 = 16;

/// Largest payload a partial completion still hands out as a ring view.
///
/// Small datagrams dominate the completion count, so a window into the block
/// avoids the per-completion allocation and copy; a payload above this bound
/// keeps the copying path, whose bytes stay independent of the block's later
/// life.
pub(crate) const VIEW_BYTE_MAX: usize = 1024;

/// One registered provided buffer ring shared by a managed pool and the kernel.
pub(crate) struct PbufRing {
  /// Base of the anonymous mapping holding the entries.
  base: *mut c_void,
  /// Bytes in the whole mapping.
  map_len: usize,
  /// Entries the ring holds, a power of two.
  ring_cap: u16,
  /// Buffer group identifier the kernel reports back.
  bgid: u16,
  /// Entries published at steady state.
  target_cap: u16,
  /// Bytes the kernel may use per entry.
  buf_len: u32,
  /// Block owned by each identifier while it is published or rented.
  slot_li: RefCell<Vec<Option<PlainBufStore>>>,
  /// Identifiers the ring may publish beyond the steady-state depth.
  spare_bid_li: RefCell<Vec<u16>>,
  /// Entries currently visible to the kernel.
  published_cnt: Cell<u16>,
  /// Next producer cursor of the shared ring.
  tail_local: Cell<u16>,
  /// Whether entries were written after the last tail publication.
  tail_pending: Cell<bool>,
  /// Returned blocks written since the last tail publication.
  tail_push_cnt: Cell<u16>,
  /// Whether the kernel consumes blocks incrementally.
  inc_mode: bool,
  /// Bytes the kernel already consumed from each identifier.
  consumed_li: RefCell<Vec<u32>>,
  /// Zero-copy views currently held per identifier.
  ///
  /// A view reads a block the kernel still owns incrementally, so the block
  /// may only return to the ring once its last view dropped.
  view_cnt_li: RefCell<Vec<u16>>,
  /// Whether the kernel ownership of an identifier ended while views were out.
  view_retire_li: RefCell<Vec<bool>>,
  /// Rings of this loop with an unpublished producer tail.
  tail_dirty: Arc<AtomicU32>,
  /// Whether the kernel still owns the registration.
  ring_active: Cell<bool>,
  /// Whether this kernel requires the final reserved word of the registration
  /// argument to be `1` instead of `0`.
  ///
  /// Some vendor Linux 6.8 builds invert the reserved-word check: measured on
  /// n1 (6.8.0-147 aarch64) every plain form is rejected and only the non
  /// incremental ring with the last reserved word set to one registers, for both
  /// registration and unregistration.
  invert_resv_quirk: bool,
  /// Bursts rejected with `-ENOBUFS` that this ring tried to absorb.
  enobuf_cnt: Cell<u64>,
  /// Pool that owns the blocks and outlives every buffer.
  pool_inner: Weak<UringBufPoolInner>,
  /// Wake state carrying the ring descriptor that owns the registration.
  wake_inner: SyncWeak<WakeInner>,
}

#[cfg(test)]
impl PbufRing {
  /// Builds an inert ring for receive state-machine tests.
  ///
  /// The mapping is real so [`Drop`] releases it exactly like a registered
  /// ring, but no entry is ever published and no kernel registration exists.
  pub(crate) fn inert() -> Rc<Self> {
    let map_len = page_size();
    // SAFETY: an anonymous private mapping has no address precondition and
    // returns either a fresh page-aligned region or `MAP_FAILED`.
    let base = unsafe {
      mmap(
        null_mut(),
        map_len,
        PROT_READ | PROT_WRITE,
        MAP_PRIVATE | MAP_ANONYMOUS,
        -1,
        0,
      )
    };
    assert_ne!(base, MAP_FAILED, "the test ring mapping failed");
    Rc::new(Self {
      base,
      map_len,
      ring_cap: RING_CAP_MIN as u16,
      bgid: 0,
      target_cap: 0,
      buf_len: 64,
      slot_li: RefCell::new(Vec::new()),
      spare_bid_li: RefCell::new(Vec::new()),
      published_cnt: Cell::new(0),
      tail_local: Cell::new(0),
      tail_pending: Cell::new(false),
      tail_push_cnt: Cell::new(0),
      inc_mode: false,
      consumed_li: RefCell::new(Vec::new()),
      view_cnt_li: RefCell::new(Vec::new()),
      view_retire_li: RefCell::new(Vec::new()),
      tail_dirty: Arc::new(AtomicU32::new(0)),
      ring_active: Cell::new(false),
      invert_resv_quirk: false,
      enobuf_cnt: Cell::new(0),
      pool_inner: Weak::new(),
      wake_inner: SyncWeak::new(),
    })
  }
}

impl PbufRing {
  /// Maps and registers a ring for `buf_cap` blocks of `buf_len` bytes.
  ///
  /// `tail_dirty` is the owning loop's counter of rings with an unpublished
  /// producer tail; this ring raises it once its tail becomes pending and
  /// lowers it on every flush, so the loop can skip the per-turn walk when no
  /// ring owes a store. Returns `None` when the kernel rejects the
  /// registration, so the caller falls back to a plain managed receive instead
  /// of failing the connection.
  pub(crate) fn try_register(
    driver: &Rc<RefCell<DriverInner>>,
    pool_inner: Weak<UringBufPoolInner>,
    buf_cap: u16,
    buf_len: u32,
    tail_dirty: Arc<AtomicU32>,
  ) -> Option<Rc<Self>> {
    let ring_cap = (usize::from(buf_cap) * RING_DEPTH_SCALE)
      .clamp(RING_CAP_MIN, RING_CAP_MAX)
      .next_power_of_two();
    if ring_cap < usize::from(buf_cap) || ring_cap > usize::from(u16::MAX) {
      return None;
    }
    let ring_cap = ring_cap as u16;
    let map_len = round_up_page(usize::from(ring_cap) * size_of::<IoUringBuf>(), page_size());
    // SAFETY: an anonymous private mapping has no address precondition and
    // returns either a fresh page-aligned region or `MAP_FAILED`.
    let base = unsafe {
      mmap(
        null_mut(),
        map_len,
        PROT_READ | PROT_WRITE,
        MAP_PRIVATE | MAP_ANONYMOUS,
        -1,
        0,
      )
    };
    if base == MAP_FAILED {
      return None;
    }
    let wake_inner = Arc::downgrade(driver.borrow().ring.wake_inner());
    let reg = IoUringBufReg {
      ring_addr: base.addr() as u64,
      ring_entry_cnt: u32::from(ring_cap),
      ..IoUringBufReg::default()
    };
    let (bgid, invert_resv_quirk, inc_mode) = {
      let mut inner = driver.borrow_mut();
      let bgid = inner.next_bgid;
      let Some(next) = bgid.checked_add(1) else {
        // SAFETY: `base` addresses the live mapping of `map_len` bytes.
        unsafe { munmap(base, map_len) };
        return None;
      };
      // Incremental consumption is preferred, because it lets one big block
      // serve several completions. A kernel that does not know the flag rejects
      // it with `EINVAL`, and some vendor 6.8 builds only accept the last
      // reserved word set to one, so the four forms are tried in order and the
      // first accepted one fixes the shape for unregistration too.
      let mut chosen = None;
      for (flag, quirk) in [
        (IOU_PBUF_RING_INC, false),
        (IOU_PBUF_RING_INC, true),
        (0, false),
        (0, true),
      ] {
        let candidate = IoUringBufReg {
          bgid,
          flag,
          resv: [0, 0, u64::from(quirk)],
          ..reg
        };
        if inner
          .ring
          .register(
            IORING_REGISTER_PBUF_RING,
            (&raw const candidate).cast::<c_void>(),
            1,
          )
          .is_ok()
        {
          chosen = Some((flag != 0, quirk));
          break;
        }
      }
      let Some((inc_mode, quirk)) = chosen else {
        // SAFETY: `base` addresses the live mapping of `map_len` bytes, and the
        // kernel never took ownership of it because every registration failed.
        unsafe { munmap(base, map_len) };
        return None;
      };
      inner.next_bgid = next;
      (bgid, quirk, inc_mode)
    };
    let pbuf = Rc::new(Self {
      base,
      map_len,
      ring_cap,
      bgid,
      target_cap: buf_cap,
      buf_len,
      slot_li: RefCell::new((0..ring_cap).map(|_| None).collect()),
      spare_bid_li: RefCell::new((buf_cap..ring_cap).rev().collect()),
      published_cnt: Cell::new(0),
      tail_local: Cell::new(0),
      tail_pending: Cell::new(false),
      tail_push_cnt: Cell::new(0),
      inc_mode,
      consumed_li: RefCell::new(vec![0; usize::from(ring_cap)]),
      view_cnt_li: RefCell::new(vec![0; usize::from(ring_cap)]),
      view_retire_li: RefCell::new(vec![false; usize::from(ring_cap)]),
      tail_dirty,
      ring_active: Cell::new(true),
      invert_resv_quirk,
      enobuf_cnt: Cell::new(0),
      pool_inner,
      wake_inner,
    });
    pbuf.seed();
    let mut inner = driver.borrow_mut();
    // A ring whose pool was dropped leaves a dead handle behind; pruning keeps
    // the list from growing with every pool a long-lived loop created.
    inner.pbuf_ring_li.retain(|weak| weak.strong_count() > 0);
    inner.pbuf_ring_li.push(Rc::downgrade(&pbuf));
    Some(pbuf)
  }

  /// Buffer group identifier of this ring.
  #[inline]
  pub(crate) fn bgid(&self) -> u16 {
    self.bgid
  }

  /// Bytes the kernel may write into one selected entry.
  #[inline]
  pub(crate) fn buf_len(&self) -> u32 {
    self.buf_len
  }

  /// Builds an empty managed buffer that signals end of stream.
  #[inline]
  pub(crate) fn empty_buf(&self) -> Option<UringManagedBuf> {
    UringBufPoolInner::empty_buf(&self.pool_inner)
  }

  /// Whether the kernel still owns the registration.
  #[inline]
  pub(crate) fn is_active(&self) -> bool {
    self.ring_active.get()
  }

  /// Bursts rejected with `-ENOBUFS` that this ring tried to absorb.
  #[inline]
  pub(crate) fn enobuf_cnt(&self) -> u64 {
    self.enobuf_cnt.get()
  }

  /// Publishes one block under `bid` at the producer cursor.
  fn push_entry(&self, bid: u16, mut store: PlainBufStore) {
    let tail = self.tail_local.get();
    let idx = usize::from(tail & (self.ring_cap - 1));
    let addr = store.as_uninit(self.buf_len as usize).as_mut_ptr().addr() as u64;
    self.slot_li.borrow_mut()[usize::from(bid)] = Some(store);
    let entry = self.base.cast::<IoUringBuf>().wrapping_add(idx);
    // SAFETY: `idx` selects one entry inside the live mapping. The three fields
    // are written individually because the last two bytes of entry zero hold
    // the shared tail cursor, which only `store_tail` may change.
    unsafe {
      (&raw mut (*entry).addr).write(addr);
      (&raw mut (*entry).len).write(self.buf_len);
      (&raw mut (*entry).bid).write(bid);
    }
    let next = tail.wrapping_add(1);
    self.tail_local.set(next);
    self
      .published_cnt
      .set(self.published_cnt.get().wrapping_add(1));
    // A dropped block returns one entry at a time, so the tail is published
    // once for a whole burst instead of one Release store per block. The loop
    // counter names this ring only while the tail stays pending.
    if !self.tail_pending.replace(true) {
      self.tail_dirty.fetch_add(1, Ordering::Relaxed);
    }
    let pushed = self.tail_push_cnt.get().wrapping_add(1);
    self.tail_push_cnt.set(pushed);
    if pushed >= TAIL_BATCH_MAX {
      self.flush_tail();
    }
  }

  /// Publishes every entry written since the last tail store.
  #[inline]
  pub(crate) fn flush_tail(&self) {
    if self.tail_pending.replace(false) {
      self.tail_dirty.fetch_sub(1, Ordering::Relaxed);
      self.tail_push_cnt.set(0);
      self.store_tail(self.tail_local.get());
    }
  }

  /// Publishes the producer cursor so the kernel sees every written entry.
  #[inline]
  fn store_tail(&self, tail: u16) {
    // SAFETY: the tail word is at `TAIL_OFF` inside the live mapping, which is
    // at least one entry long and therefore addresses two bytes there.
    let tail_ptr = unsafe { &*self.base.byte_add(TAIL_OFF).cast::<AtomicU16>() };
    tail_ptr.store(tail, Ordering::Release);
  }

  /// Publishes the steady-state depth when the ring is created.
  fn seed(&self) {
    let Some(pool) = self.pool_inner.upgrade() else {
      return;
    };
    let mut slot_li = self.slot_li.borrow_mut();
    let mut spare_bid_li = self.spare_bid_li.borrow_mut();
    let mut tail = self.tail_local.get();
    let mut seeded = 0u16;
    for bid in 0..self.target_cap {
      let Some(mut store) = pool.alloc_plain_store() else {
        // An identifier without a block stays available so a later refill can
        // publish it instead of losing the slot permanently.
        spare_bid_li.push(bid);
        continue;
      };
      let idx = usize::from(tail & (self.ring_cap - 1));
      let addr = store.as_uninit(self.buf_len as usize).as_mut_ptr().addr() as u64;
      slot_li[usize::from(bid)] = Some(store);
      let entry = self.base.cast::<IoUringBuf>().wrapping_add(idx);
      // SAFETY: `idx` selects one entry inside the live mapping. The three
      // fields are written individually because the last two bytes of entry
      // zero hold the shared tail cursor, which the single release below owns.
      unsafe {
        (&raw mut (*entry).addr).write(addr);
        (&raw mut (*entry).len).write(self.buf_len);
        (&raw mut (*entry).bid).write(bid);
      }
      tail = tail.wrapping_add(1);
      seeded += 1;
    }
    self.tail_local.set(tail);
    self
      .published_cnt
      .set(self.published_cnt.get().wrapping_add(seeded));
    if seeded > 0 {
      // One Release store after the whole batch is enough: every entry written
      // above is visible before the tail that makes the kernel look at it.
      self.store_tail(tail);
    }
  }

  /// Hands the block selected as `bid` to the caller as a managed buffer.
  pub(crate) fn take_buf(self: &Rc<Self>, bid: u16, len: usize) -> Option<UringManagedBuf> {
    let store = self
      .slot_li
      .borrow_mut()
      .get_mut(usize::from(bid))?
      .take()?;
    self
      .published_cnt
      .set(self.published_cnt.get().saturating_sub(1));
    UringBufPoolInner::wrap_pbuf_buf(&self.pool_inner, store, bid, Rc::clone(self), len)
  }

  /// Whether the kernel consumes blocks incrementally.
  #[inline]
  pub(crate) fn is_inc(&self) -> bool {
    self.inc_mode
  }

  /// Consumes the `len` bytes the kernel just appended to block `bid`.
  ///
  /// A small payload is handed out as a zero-copy window into the ring block
  /// (see [`PbufRing::view_consumed`]); a larger payload keeps the copying
  /// path, whose bytes stay independent of the block's later life. An
  /// incremental ring returns the block on its last completion through
  /// [`PbufRing::retire_bid`].
  pub(crate) fn consume_inc(self: &Rc<Self>, bid: u16, len: usize) -> Option<UringManagedBuf> {
    if len <= VIEW_BYTE_MAX
      && let Some(out) = self.view_consumed(bid, len)
    {
      return Some(out);
    }
    self.copy_consumed(bid, len)
  }

  /// Copies the `len` bytes the kernel just appended to block `bid`.
  ///
  /// An incremental ring keeps the block after a partial completion, so the
  /// caller can only observe the fresh range through a copy; the block itself
  /// returns to the ring when the kernel reports its last completion.
  pub(crate) fn copy_consumed(self: &Rc<Self>, bid: u16, len: usize) -> Option<UringManagedBuf> {
    let off = usize::try_from(*self.consumed_li.borrow().get(usize::from(bid))?).ok()?;
    let inner = self.pool_inner.upgrade()?;
    let slot_li = self.slot_li.borrow();
    let store = slot_li.get(usize::from(bid))?.as_ref()?;
    let (base, cap) = store.base_ptr_cap();
    let max_len = cap.min(self.buf_len as usize);
    let end = off.checked_add(len)?;
    if end > max_len {
      return None;
    }
    // SAFETY: the kernel wrote `len` bytes at `off` within the offered
    // `max_len` block, and reading through `base` avoids creating a unique
    // mutable reference over ranges earlier views may still read.
    let src = unsafe { from_raw_parts(base.add(off), len) };
    let out = inner.rent_copy(src);
    if let Some(slot) = self.consumed_li.borrow_mut().get_mut(usize::from(bid)) {
      *slot = u32::try_from(end).unwrap_or(u32::MAX);
    }
    Some(out)
  }

  /// Hands the fresh range of block `bid` out as a zero-copy view.
  ///
  /// The block stays owned by the ring while the kernel consumes it
  /// incrementally, so the view only borrows the mapping and its drop merely
  /// reports the reader gone (see [`PbufRing::release_view`]). The caller must
  /// consume the bytes before the entry harvests the block's last completion,
  /// which is when the block may be re-published to the kernel.
  pub(crate) fn view_consumed(self: &Rc<Self>, bid: u16, len: usize) -> Option<UringManagedBuf> {
    let off = usize::try_from(*self.consumed_li.borrow().get(usize::from(bid))?).ok()?;
    let end = off.checked_add(len)?;
    let inner = self.pool_inner.upgrade()?;
    let ptr = {
      let slot_li = self.slot_li.borrow();
      let store = slot_li.get(usize::from(bid))?.as_ref()?;
      let (base, cap) = store.base_ptr_cap();
      let max_len = cap.min(self.buf_len as usize);
      if end > max_len {
        return None;
      }
      // SAFETY: `end <= max_len <= cap`, so `base.add(off)` stays within the
      // offered block allocation without creating an overlapping mutable
      // borrow over earlier live views.
      unsafe { base.add(off) }
    };
    {
      let mut view_cnt_li = self.view_cnt_li.borrow_mut();
      let cnt = view_cnt_li.get_mut(usize::from(bid))?;
      *cnt = cnt.saturating_add(1);
    }
    // The kernel appends the next completion past this range, so the cursor
    // advances even though the block itself stays published.
    if let Some(slot) = self.consumed_li.borrow_mut().get_mut(usize::from(bid)) {
      *slot = u32::try_from(end).unwrap_or(u32::MAX);
    }
    Some(inner.rent_view(Rc::clone(self), bid, ptr, len))
  }

  /// Ends the kernel ownership of block `bid`, waiting for zero-copy views.
  ///
  /// A block with outstanding views cannot be re-published yet; the last
  /// [`PbufRing::release_view`] completes the recycle instead. Called with no
  /// views out, this is a plain recycle.
  pub(crate) fn retire_bid(&self, bid: u16) {
    if self
      .view_cnt_li
      .borrow()
      .get(usize::from(bid))
      .is_some_and(|cnt| *cnt > 0)
    {
      if let Some(slot) = self.view_retire_li.borrow_mut().get_mut(usize::from(bid)) {
        *slot = true;
      }
      return;
    }
    self.recycle_bid(bid);
  }

  /// Reports one view of block `bid` gone and recycles it when it was last.
  pub(crate) fn release_view(&self, bid: u16) {
    let mut view_cnt_li = self.view_cnt_li.borrow_mut();
    let Some(cnt) = view_cnt_li.get_mut(usize::from(bid)) else {
      return;
    };
    *cnt = cnt.saturating_sub(1);
    if *cnt > 0 {
      return;
    }
    drop(view_cnt_li);
    let retire = self
      .view_retire_li
      .borrow_mut()
      .get_mut(usize::from(bid))
      .map(|slot| replace(slot, false))
      .unwrap_or(false);
    if retire {
      self.recycle_bid(bid);
    }
  }

  /// Returns the block selected as `bid` by an orphaned receive to the ring.
  pub(crate) fn recycle_bid(&self, bid: u16) {
    if let Some(slot) = self.consumed_li.borrow_mut().get_mut(usize::from(bid)) {
      *slot = 0;
    }
    let store = self
      .slot_li
      .borrow_mut()
      .get_mut(usize::from(bid))
      .and_then(Option::take);
    let Some(store) = store else {
      return;
    };
    self
      .published_cnt
      .set(self.published_cnt.get().saturating_sub(1));
    self.recycle_store(bid, store);
  }

  /// Returns one block to the ring or to the backing pool.
  pub(crate) fn recycle_store(&self, bid: u16, mut store: PlainBufStore) {
    if let Some(slot) = self.consumed_li.borrow_mut().get_mut(usize::from(bid)) {
      *slot = 0;
    }
    // SAFETY: hiding every visible byte is valid for any block.
    unsafe { store.set_len(0) };
    if self.ring_active.get() && self.published_cnt.get() < self.target_cap {
      self.push_entry(bid, store);
    } else {
      self.spare_bid_li.borrow_mut().push(bid);
      // Dropping the block returns it to the pool, whose idle hook may then
      // release an arena that the burst had mapped.
      drop(store);
    }
  }

  /// Publishes one spare block so a receive rejected with `-ENOBUFS` can retry.
  ///
  /// Reports whether a block was published; `false` tells the caller to fall
  /// back to a plain receive instead of surfacing the kernel error.
  pub(crate) fn refill_on_enobufs(&self) -> bool {
    self.enobuf_cnt.set(self.enobuf_cnt.get().wrapping_add(1));
    let Some(bid) = self.spare_bid_li.borrow_mut().pop() else {
      return false;
    };
    let Some(pool) = self.pool_inner.upgrade() else {
      self.spare_bid_li.borrow_mut().push(bid);
      return false;
    };
    let Some(store) = pool.alloc_plain_store() else {
      self.spare_bid_li.borrow_mut().push(bid);
      return false;
    };
    self.push_entry(bid, store);
    // The caller retries the receive right after this refill, so the new entry
    // has to be visible before that submission.
    self.flush_tail();
    true
  }

  /// Copies `byte_li` into a pooled block of the backing pool and hands it out.
  ///
  /// The multishot `recvmsg` payload sits behind the kernel datagram header, so
  /// the completion parse reads the header in place and copies only the payload
  /// into a pooled block, whose drop returns it to the pool without ever
  /// allocating per datagram. A pool that has already gone, or one whose rentals
  /// are exhausted, reports `None`, which fails that one completion instead of
  /// the entry.
  #[cfg(all(feature = "udp", feature = "tcp"))]
  pub(crate) fn rent_pooled(self: &Rc<Self>, byte_li: &[u8]) -> Option<UringManagedBuf> {
    let inner = self.pool_inner.upgrade()?;
    let mut buf = inner.alloc_direct()?;
    let cap = buf.buf_cap();
    if byte_li.len() > cap {
      return None;
    }
    // SAFETY: the rental hands out `cap` writable bytes and the parsed payload
    // of one datagram never exceeds the block the kernel filled.
    unsafe {
      byte_li
        .as_ptr()
        .copy_to(buf.as_uninit().as_mut_ptr().cast(), byte_li.len());
      buf.set_len(byte_li.len());
    }
    Some(buf)
  }

  /// Registration argument naming this ring for unregistration.
  ///
  /// Only the group identifier is read, and the reserved words must match the
  /// form the kernel accepted at registration, so a quirk kernel keeps its final
  /// reserved word set here too.
  #[inline]
  fn unreg_arg(&self) -> IoUringBufReg {
    IoUringBufReg {
      bgid: self.bgid,
      resv: [0, 0, u64::from(self.invert_resv_quirk)],
      ..IoUringBufReg::default()
    }
  }

  /// Drops the kernel registration, keeping the mapping until [`Drop`].
  pub(crate) fn unregister(&self, ring: &RawRing) {
    if !self.ring_active.get() {
      return;
    }
    let reg = self.unreg_arg();
    // `ring_active` only clears on success: a kernel that keeps the ring also
    // keeps [`Drop`] on the unmap path, which is where the leak decision lives.
    if ring
      .register(
        IORING_UNREGISTER_PBUF_RING,
        (&raw const reg).cast::<c_void>(),
        1,
      )
      .is_ok()
    {
      self.ring_active.set(false);
    }
  }

  /// Attempts the last unregister and reports whether the kernel may still
  /// read the ring.
  ///
  /// The ring descriptor is reached through the shared wake state, so the
  /// registration is dropped without ever borrowing `DriverInner`. An already
  /// cleared registration, and a descriptor that is gone together with every
  /// registration it carried, both leave the kernel without the ring.
  fn kernel_holds_ring(&self) -> bool {
    if !self.ring_active.replace(false) {
      return false;
    }
    let Some(wake) = self.wake_inner.upgrade() else {
      return false;
    };
    let reg = self.unreg_arg();
    sys_io_uring_register(
      wake.ring_fd.as_raw_fd(),
      IORING_UNREGISTER_PBUF_RING,
      (&raw const reg).cast::<c_void>(),
      1,
    )
    .is_err()
  }
}

impl Drop for PbufRing {
  fn drop(&mut self) {
    if self.kernel_holds_ring() {
      // The kernel answered the unregister with an error and still reads the
      // ring. Unmapping the shared entries or freeing the blocks they name
      // would be a use-after-free, so the whole state stays mapped for the
      // life of the process, like the driver teardown leaks a slot table the
      // kernel never released; the process-wide counter makes the sacrifice
      // observable.
      forget(take(&mut self.slot_li));
      forget(take(&mut self.spare_bid_li));
      forget(take(&mut self.consumed_li));
      forget(take(&mut self.view_cnt_li));
      forget(take(&mut self.view_retire_li));
      note_teardown_leak();
      return;
    }
    // The blocks are released before the descriptor they belong to. A view
    // still held past this point keeps the ring alive through its own handle,
    // so its later release observes the cleared tables and does nothing.
    self.slot_li.borrow_mut().clear();
    self.spare_bid_li.borrow_mut().clear();
    self.consumed_li.borrow_mut().clear();
    self.view_cnt_li.borrow_mut().clear();
    self.view_retire_li.borrow_mut().clear();
    // SAFETY: `base` is the mapping created once in `try_register`. The kernel
    // no longer owns the ring either because the unregister succeeded through
    // the shared ring descriptor, because a concurrent unregister already
    // cleared `ring_active`, or because the descriptor itself is gone and the
    // kernel dropped every registration with it, so no kernel access to these
    // pages can remain.
    let _ = unsafe { munmap(self.base, self.map_len) };
  }
}
