use std::{
  cell::{Cell, RefCell},
  io,
  mem::MaybeUninit,
  ops::Deref,
  ptr,
  rc::Rc,
  slice::{from_raw_parts, from_raw_parts_mut},
};

use hio_buf::{BufPool, PooledBuf};
use hio_trait::{IoBuf, IoBufMut, IoError, IoResult, ReclaimHook, SetLen, text::TXT_POOL_EMPTY};

use super::*;
#[cfg(feature = "tcp")]
use crate::bufring::PbufRing;
#[cfg(feature = "tcp")]
use std::rc::Weak;
#[cfg(feature = "tcp")]
use crate::uring::DriverInner;

/// Shared state behind every [`UringBufPool`] handle and managed buffer.
pub(crate) struct UringBufPoolInner {
  /// Arenas serving the blocks.
  pub(super) pool: BufPool,
  /// Buffers the pool may hand out at once.
  pub(super) buf_cap: u16,
  /// Requested visible length of every buffer.
  pub(super) buf_len: u32,
  /// Buffers currently rented.
  pub(super) live_cnt: Cell<usize>,
  /// Blocks owned by the rentals handed out so far.
  ///
  /// A block stays in its slot for the whole rental, including while the kernel
  /// owns it, so a managed buffer is only a slot index and a rental never moves
  /// the block itself.
  pub(super) rent_li: RefCell<Vec<RentSlot>>,
  /// Slot indices ready for the next rental.
  pub(super) free_li: RefCell<Vec<u32>>,
  /// Loop that owns the provided buffer ring, when one is used.
  #[cfg(feature = "tcp")]
  pub(super) driver: Weak<RefCell<DriverInner>>,
  /// Provided buffer ring created on the first managed receive.
  #[cfg(feature = "tcp")]
  pub(super) pbuf: RefCell<Option<Rc<PbufRing>>>,
  /// Whether a provided buffer ring was already attempted.
  #[cfg(feature = "tcp")]
  pub(super) pbuf_tried: Cell<bool>,
}

impl UringBufPoolInner {
  /// Rents one plain block without counting it as handed to a caller.
  ///
  /// The zero-copy and provided-buffer paths own blocks before a caller sees
  /// them, so the rental count moves only when such a block is wrapped.
  pub(crate) fn alloc_plain_store(&self) -> Option<PlainBufStore> {
    let want = self.buf_len as usize;
    match self.pool.alloc_for(want) {
      Some(buf) => Some(PlainBufStore::Pooled(buf)),
      // A length beyond the largest class is served directly from the heap.
      None if want > POOL_BUF_MAX => Some(PlainBufStore::Heap(Vec::with_capacity(want))),
      None => None,
    }
  }

  /// Rents a heap block copied from `byte_li`.
  ///
  /// Incremental provided-buffer completions only expose the freshly written
  /// range while the kernel keeps the block, so the driver hands out a copy
  /// without consuming a pool block.
  #[cfg(feature = "tcp")]
  pub(crate) fn rent_copy(self: &Rc<Self>, byte_li: &[u8]) -> UringManagedBuf {
    let mut vec = Vec::with_capacity(byte_li.len());
    vec.extend_from_slice(byte_li);
    let len = vec.len() as u32;
    self.rent(BufStore::Plain(PlainBufStore::Heap(vec)), len)
  }

  /// Rents one block that does not belong to a provided buffer ring.
  pub(crate) fn alloc_direct(self: &Rc<Self>) -> Option<UringManagedBuf> {
    // Only a direct rental is capped: blocks the kernel selects from the
    // provided ring come from that ring's own depth.
    if self.live_cnt.get() >= usize::from(self.buf_cap) {
      return None;
    }
    let store = BufStore::Plain(self.alloc_plain_store()?);
    Some(self.rent(store, self.buf_len))
  }

  /// Wraps a provided-ring block as a managed buffer rented by the caller.
  #[cfg(feature = "tcp")]
  pub(crate) fn wrap_pbuf_buf(
    pool_inner: &Weak<Self>,
    mut store: PlainBufStore,
    bid: u16,
    pbuf: Rc<PbufRing>,
    len: usize,
  ) -> Option<UringManagedBuf> {
    // SAFETY: the completion initialized `len` bytes of the offered block, and
    // `len` cannot exceed the block it was offered from.
    unsafe { store.set_len(len) };
    let inner = pool_inner.upgrade()?;
    let store = BufStore::Pbuf(PbufSlot {
      inner: Some(store),
      bid,
      ring: pbuf,
    });
    let max_len = inner.buf_len;
    Some(inner.rent(store, max_len))
  }

  /// Builds a zero-allocation buffer that only signals a graceful end of
  /// stream while keeping the pool alive and counted as rented.
  #[cfg(feature = "tcp")]
  pub(crate) fn empty_buf(pool_inner: &Weak<Self>) -> Option<UringManagedBuf> {
    let inner = pool_inner.upgrade()?;
    Some(inner.rent(BufStore::Plain(PlainBufStore::Heap(Vec::new())), 0))
  }

  /// Rents one zero-copy window into a provided-ring block.
  ///
  /// The view owns no block: its drop only releases the rental and reports the
  /// reader gone, so the ring recycles the block once its last window closed.
  #[cfg(feature = "tcp")]
  pub(crate) fn rent_view(
    self: &Rc<Self>,
    ring: Rc<PbufRing>,
    bid: u16,
    ptr: *const u8,
    len: usize,
  ) -> UringManagedBuf {
    self.rent(
      BufStore::PbufView(PbufViewSlot {
        ring,
        bid,
        ptr,
        len,
      }),
      0,
    )
  }

  /// Rents `store` through one free slot with `max_len` writable bytes.
  ///
  /// The slot table grows with the rentals handed out and is reused from the
  /// free list afterwards, so a steady-state pool allocates nothing here.
  fn rent(self: &Rc<Self>, store: BufStore, max_len: u32) -> UringManagedBuf {
    let idx = match self.free_li.borrow_mut().pop() {
      Some(idx) => idx,
      None => {
        let mut rent_li = self.rent_li.borrow_mut();
        let idx = rent_li.len() as u32;
        rent_li.push(RentSlot::FREE);
        idx
      }
    };
    {
      let mut rent_li = self.rent_li.borrow_mut();
      // Every index in the table is either fresh or came back through the free
      // list, so it always names one slot.
      let slot = &mut rent_li[idx as usize];
      slot.store = Some(store);
      slot.max_len = max_len;
    }
    self.live_cnt.set(self.live_cnt.get() + 1);
    UringManagedBuf {
      guard: RentGuard {
        inner: Rc::clone(self),
        idx,
      },
    }
  }

  /// Releases the block of rental `idx` and returns its slot to the free list.
  fn release(&self, idx: u32) {
    let store = match self.rent_li.borrow_mut().get_mut(idx as usize) {
      Some(slot) => {
        slot.max_len = 0;
        slot.store.take()
      }
      None => return,
    };
    self.free_li.borrow_mut().push(idx);
    let cnt = self.live_cnt.get();
    self.live_cnt.set(cnt.saturating_sub(1));
    // A block returns to its ring or arena only after the slot borrow ended,
    // because that release re-enters the ring this pool owns.
    drop(store);
  }

  /// Address and visible length of rental `idx`, absent while it holds no block.
  #[inline]
  fn rent_addr_len(&self, idx: u32) -> Option<(*const u8, usize)> {
    let rent_li = self.rent_li.borrow();
    let store = rent_li
      .get(idx as usize)
      .and_then(|slot| slot.store.as_ref())?;
    let init = store.as_slice();
    Some((init.as_ptr(), init.len()))
  }

  /// Writable capacity rental `idx` advertises.
  #[inline]
  fn rent_cap(&self, idx: u32) -> usize {
    self
      .rent_li
      .borrow()
      .get(idx as usize)
      .map_or(0, |slot| slot.max_len as usize)
  }

  /// Sets the visible length of rental `idx`, clamped to its capacity.
  #[inline]
  fn rent_set_len(&self, idx: u32, len: usize) {
    let mut rent_li = self.rent_li.borrow_mut();
    let Some(slot) = rent_li.get_mut(idx as usize) else {
      return;
    };
    let len = len.min(slot.max_len as usize);
    if let Some(store) = slot.store.as_mut() {
      // SAFETY: forwarded from the caller, clamped to the advertised capacity.
      unsafe { store.set_len(len) };
    }
  }

  /// Writable address and capacity of rental `idx`, absent while it holds no
  /// block.
  #[inline]
  fn rent_uninit_addr_len(&self, idx: u32) -> Option<(*mut MaybeUninit<u8>, usize)> {
    let mut rent_li = self.rent_li.borrow_mut();
    let slot = rent_li.get_mut(idx as usize)?;
    let len = slot.max_len as usize;
    let ptr = slot.store.as_mut()?.as_uninit(len).as_mut_ptr();
    // The slot borrow ends before the address is handed out: the block lives in
    // the arena or the ring mapping, never inside the slot table.
    drop(rent_li);
    Some((ptr, len))
  }

  /// Visible bytes of rental `idx`.
  #[inline]
  fn rent_slice(&self, idx: u32) -> &[u8] {
    let Some((ptr, len)) = self.rent_addr_len(idx) else {
      return &[];
    };
    // SAFETY: the block owner keeps `ptr..ptr + len` alive until this rental
    // drops, and no other owner can replace the block while it is rented.
    unsafe { from_raw_parts(ptr, len) }
  }
}

impl ReclaimHook for UringBufPoolInner {
  #[inline]
  fn on_reclaim(&self, now_ns: u64) {
    self.pool.on_reclaim(now_ns);
  }

  #[inline]
  fn has_reclaim(&self) -> bool {
    self.pool.has_reclaim()
  }
}

/// One rental slot of a managed pool.
pub(super) struct RentSlot {
  /// Block owned by the rental, absent while the slot is free.
  pub(super) store: Option<BufStore>,
  /// Writable capacity the rental advertises.
  pub(super) max_len: u32,
}

impl RentSlot {
  /// Slot that owns no block.
  const FREE: Self = Self {
    store: None,
    max_len: 0,
  };
}

/// Counts down one rented buffer and frees its slot, whether the buffer or its
/// raw token drops.
struct RentGuard {
  /// Pool owning the slot.
  inner: Rc<UringBufPoolInner>,
  /// Slot of this rental.
  idx: u32,
}

impl Drop for RentGuard {
  #[inline]
  fn drop(&mut self) {
    self.inner.release(self.idx);
  }
}

/// Handle to one managed buffer pool owned by a loop.
#[derive(Clone)]
pub struct UringBufPool {
  /// Shared state also referenced by every rented buffer.
  pub(super) inner: Rc<UringBufPoolInner>,
}

impl UringBufPool {
  /// Buffers the pool may hand out at once.
  #[inline]
  pub fn buf_cap(&self) -> u16 {
    self.inner.buf_cap
  }

  /// Requested visible length of every buffer.
  #[inline]
  pub fn buf_len(&self) -> u32 {
    self.inner.buf_len
  }

  /// Buffers currently rented.
  #[inline]
  pub fn live_buf_cnt(&self) -> usize {
    self.inner.live_cnt.get()
  }

  /// Arenas currently mapped by the backing pool.
  #[inline]
  pub fn live_arena_cnt(&self) -> usize {
    self.inner.pool.total_arena_cnt()
  }

  /// Bytes currently mapped by the backing pool.
  #[inline]
  pub fn mapped_byte_cnt(&self) -> usize {
    self.inner.pool.mapped_byte_cnt()
  }

  /// Rents one buffer, or reports `None` when the pool is exhausted.
  pub fn alloc(&self) -> Option<UringManagedBuf> {
    self.inner.alloc_direct()
  }

  /// Rents one buffer covering the requested buffer length.
  ///
  /// This is the pool side of [`hio_trait::NetDriver::buf_acquire`], so a
  /// selector that forwards to this backend needs no error construction of its
  /// own.
  pub fn acquire(&self) -> IoResult<UringManagedBuf> {
    self
      .alloc()
      .ok_or_else(|| IoError::from(io::Error::new(io::ErrorKind::OutOfMemory, TXT_POOL_EMPTY)))
  }

  /// Rents one buffer that does not belong to a provided buffer ring.
  ///
  /// The managed receive path uses this when the kernel cannot select from the
  /// ring, preserving the pool capacity limit of [`UringBufPool::alloc`].
  #[cfg(feature = "tcp")]
  pub(crate) fn alloc_direct(&self) -> Option<UringManagedBuf> {
    self.inner.alloc_direct()
  }

  /// Returns the provided buffer ring, creating it on first use.
  ///
  /// A kernel that rejects the registration leaves the pool on the plain path,
  /// and the attempt is not repeated.
  #[cfg(feature = "tcp")]
  pub(crate) fn ensure_pbuf_ring(&self) -> Option<Rc<PbufRing>> {
    let inner = &self.inner;
    if let Some(pbuf) = inner.pbuf.borrow().as_ref() {
      return Some(Rc::clone(pbuf));
    }
    if inner.pbuf_tried.replace(true) {
      return None;
    }
    let driver = inner.driver.upgrade()?;
    let tail_dirty = driver.borrow().pbuf_tail_dirty.clone();
    let pbuf = PbufRing::try_register(
      &driver,
      Rc::downgrade(inner),
      inner.buf_cap,
      inner.buf_len,
      tail_dirty,
    )?;
    *inner.pbuf.borrow_mut() = Some(Rc::clone(&pbuf));
    Some(pbuf)
  }

  /// Whether a provided buffer ring is active for this pool.
  #[cfg(feature = "tcp")]
  pub fn pbuf_active(&self) -> bool {
    self
      .inner
      .pbuf
      .borrow()
      .as_ref()
      .is_some_and(|pbuf| pbuf.is_active())
  }

  /// Whether the ring lets the kernel consume blocks incrementally.
  ///
  /// An incremental ring keeps a partially filled block across several
  /// completions, so the driver copies the fresh range out and the block only
  /// returns to the ring when the kernel reports its last completion.
  #[cfg(feature = "tcp")]
  pub fn pbuf_inc(&self) -> bool {
    self
      .inner
      .pbuf
      .borrow()
      .as_ref()
      .is_some_and(|pbuf| pbuf.is_inc())
  }

  /// Bursts the kernel rejected with `-ENOBUFS` that the ring tried to absorb.
  #[cfg(feature = "tcp")]
  pub fn enobuf_cnt(&self) -> u64 {
    self
      .inner
      .pbuf
      .borrow()
      .as_ref()
      .map_or(0, |pbuf| pbuf.enobuf_cnt())
  }
}

/// Backing storage of one managed buffer.
pub(crate) enum BufStore {
  /// Block borrowed directly from the shared pool or the heap.
  Plain(PlainBufStore),
  /// Block selected by the kernel from a provided buffer ring.
  #[cfg(feature = "tcp")]
  Pbuf(PbufSlot),
  /// Read-only window into a provided-ring block the kernel still owns.
  #[cfg(feature = "tcp")]
  PbufView(PbufViewSlot),
}

impl BufStore {
  /// Visible initialized bytes.
  #[inline]
  fn as_slice(&self) -> &[u8] {
    match self {
      Self::Plain(store) => store.as_slice(),
      #[cfg(feature = "tcp")]
      Self::Pbuf(slot) => slot.as_slice(),
      #[cfg(feature = "tcp")]
      Self::PbufView(view) => view.as_slice(),
    }
  }

  /// Writable view of `len` bytes starting at the storage base.
  #[inline]
  pub(crate) fn as_uninit(&mut self, len: usize) -> &mut [MaybeUninit<u8>] {
    match self {
      Self::Plain(store) => store.as_uninit(len),
      #[cfg(feature = "tcp")]
      Self::Pbuf(slot) => slot.as_uninit(len),
      // A window is read-only, so it advertises no writable bytes.
      #[cfg(feature = "tcp")]
      Self::PbufView(_) => &mut [],
    }
  }

  /// Sets the visible length, which the caller guarantees is initialized.
  #[inline]
  pub(crate) unsafe fn set_len(&mut self, len: usize) {
    match self {
      Self::Plain(store) => {
        // SAFETY: forwarded from this method's contract.
        unsafe { store.set_len(len) };
      }
      #[cfg(feature = "tcp")]
      Self::Pbuf(slot) => {
        // SAFETY: forwarded from this method's contract.
        unsafe { slot.set_len(len) };
      }
      // A window advertises a zero capacity, so the caller's clamped length
      // is zero and the read-only bytes stay untouched.
      #[cfg(feature = "tcp")]
      Self::PbufView(_) => {}
    }
  }
}

/// Storage of a block that does not belong to a provided buffer ring.
pub(crate) enum PlainBufStore {
  /// Block borrowed from the shared pool.
  Pooled(PooledBuf),
  /// Heap vector used when the requested length exceeds the largest class.
  Heap(Vec<u8>),
}

impl PlainBufStore {
  /// Visible initialized bytes.
  #[inline]
  fn as_slice(&self) -> &[u8] {
    match self {
      Self::Pooled(buf) => buf.as_slice(),
      Self::Heap(vec) => vec.as_slice(),
    }
  }

  /// Base address and byte capacity of the underlying storage without taking
  /// a unique mutable slice over bytes that live zero-copy views may still read.
  #[cfg(feature = "tcp")]
  #[inline]
  pub(crate) fn base_ptr_cap(&self) -> (*const u8, usize) {
    match self {
      Self::Pooled(buf) => (buf.as_ptr(), buf.cap()),
      Self::Heap(vec) => (vec.as_ptr(), vec.capacity()),
    }
  }

  /// Writable view of `len` bytes starting at the storage base.
  #[inline]
  pub(crate) fn as_uninit(&mut self, len: usize) -> &mut [MaybeUninit<u8>] {
    match self {
      Self::Pooled(buf) => &mut IoBufMut::as_uninit(buf)[..len],
      Self::Heap(vec) => {
        let ptr = vec.as_mut_ptr().cast::<MaybeUninit<u8>>();
        let cap = vec.capacity();
        // SAFETY: `ptr` addresses `cap` writable bytes owned by the vector.
        let all = unsafe { from_raw_parts_mut(ptr, cap) };
        &mut all[..len]
      }
    }
  }

  /// Sets the visible length, which the caller guarantees is initialized.
  #[inline]
  pub(crate) unsafe fn set_len(&mut self, len: usize) {
    match self {
      Self::Pooled(buf) => {
        // SAFETY: forwarded from this method's contract.
        unsafe { buf.set_len(len) };
      }
      Self::Heap(vec) => {
        // SAFETY: forwarded from this method's contract.
        unsafe { vec.set_len(len) };
      }
    }
  }
}

/// Managed-buffer storage for a block taken from a provided buffer ring.
#[cfg(feature = "tcp")]
pub(crate) struct PbufSlot {
  /// Block owned while this buffer is alive.
  inner: Option<PlainBufStore>,
  /// Identifier the kernel selected.
  bid: u16,
  /// Ring the block returns to on drop.
  ring: Rc<PbufRing>,
}

#[cfg(feature = "tcp")]
impl PbufSlot {
  /// Visible initialized bytes.
  #[inline]
  fn as_slice(&self) -> &[u8] {
    match self.inner.as_ref() {
      Some(store) => store.as_slice(),
      None => &[],
    }
  }

  /// Writable view of `len` bytes starting at the storage base.
  #[inline]
  fn as_uninit(&mut self, len: usize) -> &mut [MaybeUninit<u8>] {
    match self.inner.as_mut() {
      Some(store) => store.as_uninit(len),
      None => &mut [],
    }
  }

  /// Sets the visible length, which the caller guarantees is initialized.
  #[inline]
  unsafe fn set_len(&mut self, len: usize) {
    if let Some(store) = self.inner.as_mut() {
      // SAFETY: forwarded from this method's contract.
      unsafe { store.set_len(len) };
    }
  }
}

#[cfg(feature = "tcp")]
impl Drop for PbufSlot {
  #[inline]
  fn drop(&mut self) {
    let Some(store) = self.inner.take() else {
      return;
    };
    self.ring.recycle_store(self.bid, store);
  }
}

/// Read-only window into a provided-ring block the kernel still owns.
///
/// Incremental rings hand small completions out without a copy: the window
/// reads the fresh range of a block that stays in the ring, and its drop only
/// tells the ring that one reader left. The bytes must be consumed before the
/// entry harvests the block's last completion, which is when the block may be
/// re-published to the kernel and its bytes overwritten.
#[cfg(feature = "tcp")]
pub(crate) struct PbufViewSlot {
  /// Ring whose mapping holds the viewed bytes.
  ring: Rc<PbufRing>,
  /// Block the window reads.
  bid: u16,
  /// First byte of the window.
  ptr: *const u8,
  /// Bytes in the window.
  len: usize,
}

#[cfg(feature = "tcp")]
impl PbufViewSlot {
  /// Viewed bytes.
  #[inline]
  fn as_slice(&self) -> &[u8] {
    // SAFETY: the ring keeps its mapping alive while this handle holds it, and
    // the block cannot be re-published while a view counter names it, so the
    // window stays stable until this slot drops.
    unsafe { from_raw_parts(self.ptr, self.len) }
  }
}

#[cfg(feature = "tcp")]
impl Drop for PbufViewSlot {
  #[inline]
  fn drop(&mut self) {
    self.ring.release_view(self.bid);
  }
}

/// Buffer rented from a [`UringBufPool`] and returned on drop.
///
/// The block itself lives in the pool's rental table for the whole rental, so a
/// handle is only the pool and its slot: 16 bytes, no matter which storage the
/// rental uses.
pub struct UringManagedBuf {
  /// Keeps the pool alive, counts the rental and frees its slot on drop.
  guard: RentGuard,
}

impl Deref for UringManagedBuf {
  type Target = [u8];

  #[inline]
  fn deref(&self) -> &[u8] {
    self.guard.inner.rent_slice(self.guard.idx)
  }
}

impl AsRef<[u8]> for UringManagedBuf {
  #[inline]
  fn as_ref(&self) -> &[u8] {
    self.guard.inner.rent_slice(self.guard.idx)
  }
}

/// Owner token of one [`UringManagedBuf`] handed to the kernel.
///
/// The block stays in the pool table while the kernel owns it, so an orphaned
/// token only has to free its slot instead of rebuilding a storage token.
pub struct ManagedBufRaw {
  /// Keeps the pool alive and frees the slot when the token is never restored.
  guard: RentGuard,
}

// SAFETY: every access addresses the block the pool table owns for this exact
// rental, and that block address stays fixed until the rental drops.
unsafe impl IoBuf for UringManagedBuf {
  type Raw = ManagedBufRaw;

  #[inline]
  fn as_init(&self) -> &[u8] {
    self.guard.inner.rent_slice(self.guard.idx)
  }

  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    let Self { guard } = self;
    let (ptr, len) = guard
      .inner
      .rent_addr_len(guard.idx)
      .unwrap_or((ptr::NonNull::dangling().as_ptr(), 0));
    (ManagedBufRaw { guard }, ptr, len)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    let ManagedBufRaw { guard } = raw;
    Self { guard }
  }
}

// SAFETY: any length up to the advertised capacity is representable, and the
// caller guarantees that the bytes below it are initialized.
unsafe impl SetLen for UringManagedBuf {
  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn set_len(&mut self, len: usize) {
    self.guard.inner.rent_set_len(self.guard.idx, len);
  }
}

// SAFETY: `as_uninit` exposes the advertised capacity of the block this rental
// owns, and `into_raw_mut` moves the whole owner into the token.
unsafe impl IoBufMut for UringManagedBuf {
  #[inline]
  fn as_uninit(&mut self) -> &mut [MaybeUninit<u8>] {
    let Some((ptr, len)) = self.guard.inner.rent_uninit_addr_len(self.guard.idx) else {
      return &mut [];
    };
    // SAFETY: the pool owns `len` writable bytes at `ptr` for this rental, and
    // the exclusive borrow of the handle keeps every other writer away.
    unsafe { from_raw_parts_mut(ptr, len) }
  }

  #[inline]
  fn buf_cap(&self) -> usize {
    self.guard.inner.rent_cap(self.guard.idx)
  }

  fn into_raw_mut(self) -> (Self::Raw, *mut u8, usize) {
    let Self { guard } = self;
    // The writable view is taken through the exclusive borrow of the rental,
    // so the returned address carries write provenance instead of being derived
    // from a read-only slice.
    let (ptr, cap) = guard.inner.rent_uninit_addr_len(guard.idx).map_or(
      (ptr::NonNull::<u8>::dangling().as_ptr(), 0),
      |(ptr, len)| (ptr.cast::<u8>(), len),
    );
    (ManagedBufRaw { guard }, ptr, cap)
  }
}
