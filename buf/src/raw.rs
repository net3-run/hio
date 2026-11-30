//! Raw decomposition of a paired buffer and of the optional `bytes` handles.

use core::mem::{ManuallyDrop, forget};
#[cfg(feature = "bytes")]
use core::{
  mem::MaybeUninit,
  ops::{Deref, DerefMut},
  slice::from_raw_parts_mut,
};

#[cfg(feature = "bytes")]
use bytes::{Bytes, BytesMut};
#[cfg(feature = "bytes")]
use hio_trait::SetLen;
use hio_trait::{IoBuf, IoBufMut, IoSliceMutRaw, IoSliceRaw, IoVecBuf, IoVecBufMut};

/// Number of entries one pair decomposes into.
const PAIR_LEN: usize = 2;

/// Two buffers handed to the kernel as one two-entry vector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IoPair<A, B>(pub A, pub B);

impl<A, B> IoPair<A, B> {
  /// Wraps a first and a second buffer.
  #[inline]
  pub const fn new(first: A, second: B) -> Self {
    Self(first, second)
  }

  /// Returns both buffers.
  #[inline]
  pub fn into_inner(self) -> (A, B) {
    (self.0, self.1)
  }
}

/// Restores the first token when the second split panics.
///
/// The guard owns the token, so an unwind between the two split calls drops it
/// exactly once instead of leaking it or dropping a second copy.
struct PairGuard<A: IoBuf>(ManuallyDrop<A::Raw>);

impl<A: IoBuf> Drop for PairGuard<A> {
  fn drop(&mut self) {
    // SAFETY: the guard owns the token and never restored it.
    let raw = unsafe { ManuallyDrop::take(&mut self.0) };
    // SAFETY: `raw` came from one `into_raw` or `into_raw_mut` call that is
    // still un-restored.
    drop(unsafe { A::from_raw(raw) });
  }
}

/// Builds one vector entry from a writable address and a length.
trait PairSlot {
  /// Stores an address and a length into the entry.
  fn new(ptr: *mut u8, len: usize) -> Self;
}

impl PairSlot for IoSliceRaw {
  #[inline]
  fn new(ptr: *mut u8, len: usize) -> Self {
    Self {
      ptr: ptr.cast_const(),
      len,
    }
  }
}

impl PairSlot for IoSliceMutRaw {
  #[inline]
  fn new(ptr: *mut u8, len: usize) -> Self {
    Self { ptr, len }
  }
}

/// Splits the first buffer returning a writable-shaped address.
#[inline]
fn split_read<B: IoBuf>(buf: B) -> (B::Raw, *mut u8, usize) {
  let (raw, head, len) = buf.into_raw();
  (raw, head.cast_mut(), len)
}

/// Ownership tokens of both buffers plus the number of entries written.
type PairRaw<A, B> = ((<A as IoBuf>::Raw, <B as IoBuf>::Raw), usize);

/// Splits both buffers into one entry each while a guard owns the first token.
///
/// The guard restores the first token if the second split panics, so no token
/// is leaked and none is dropped twice.
fn pair_split<A, B, S, FA, FB>(
  first: A,
  second: B,
  dst_li: &mut [S],
  split_a: FA,
  split_b: FB,
) -> PairRaw<A, B>
where
  A: IoBuf,
  B: IoBuf,
  S: PairSlot,
  FA: FnOnce(A) -> (A::Raw, *mut u8, usize),
  FB: FnOnce(B) -> (B::Raw, *mut u8, usize),
{
  let (raw_a, head_a, len_a) = split_a(first);
  let mut guard = PairGuard::<A>(ManuallyDrop::new(raw_a));
  let (raw_b, head_b, len_b) = split_b(second);
  let written = dst_li.len().min(PAIR_LEN);
  dst_li
    .iter_mut()
    .zip([(head_a, len_a), (head_b, len_b)])
    .for_each(|(slot, (ptr, len))| *slot = S::new(ptr, len));
  // SAFETY: the guard owns the token, so taking it out and forgetting the guard
  // leaves exactly one owner.
  let raw_a = unsafe { ManuallyDrop::take(&mut guard.0) };
  forget(guard);
  ((raw_a, raw_b), written)
}

// SAFETY: both elements are split with `into_raw`, their tokens stay in `Raw`,
// at most two entries are written, and `from_raw` rebuilds exactly the pair
// those tokens describe.
unsafe impl<A: IoBuf, B: IoBuf> IoVecBuf for IoPair<A, B> {
  type Raw = (A::Raw, B::Raw);

  #[inline]
  fn vec_len(&self) -> usize {
    PAIR_LEN
  }

  #[inline]
  fn total_len(&self) -> usize {
    self.0.buf_len() + self.1.buf_len()
  }

  fn into_raw_vec(self, dst_li: &mut [IoSliceRaw]) -> (Self::Raw, usize) {
    pair_split(self.0, self.1, dst_li, split_read, split_read)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    let (raw_a, raw_b) = raw;
    // SAFETY: both tokens came from one un-restored split call.
    Self(unsafe { A::from_raw(raw_a) }, unsafe { B::from_raw(raw_b) })
  }
}

// SAFETY: both elements are split with `into_raw_mut`, their tokens stay in
// `Raw`, at most two entries are written, and `from_raw` rebuilds exactly the
// pair those tokens describe.
unsafe impl<A: IoBufMut, B: IoBufMut> IoVecBufMut for IoPair<A, B> {
  type Raw = (A::Raw, B::Raw);

  #[inline]
  fn vec_len(&self) -> usize {
    PAIR_LEN
  }

  #[inline]
  fn total_cap(&self) -> usize {
    self.0.buf_cap() + self.1.buf_cap()
  }

  fn into_raw_mut_vec(self, dst_li: &mut [IoSliceMutRaw]) -> (Self::Raw, usize) {
    pair_split(
      self.0,
      self.1,
      dst_li,
      |buf| buf.into_raw_mut(),
      |buf| buf.into_raw_mut(),
    )
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    let (raw_a, raw_b) = raw;
    // SAFETY: both tokens came from one un-restored split call.
    Self(unsafe { A::from_raw(raw_a) }, unsafe { B::from_raw(raw_b) })
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  unsafe fn set_vec_len(&mut self, len: usize) {
    let first_len = len.min(self.0.buf_cap());
    // SAFETY: `first_len` fits the first capacity and the caller guarantees the
    // bytes below it are initialized.
    unsafe { self.0.set_len(first_len) };
    // SAFETY: the caller guarantees `len` fits the summed capacity, so the
    // remainder fits the second capacity with initialized bytes.
    unsafe { self.1.set_len(len - first_len) };
  }
}

/// Immutable [`Bytes`] buffer ready for an asynchronous read.
#[cfg(feature = "bytes")]
#[repr(transparent)]
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ByteBuf(pub Bytes);

#[cfg(feature = "bytes")]
impl ByteBuf {
  /// Wraps an immutable byte handle.
  #[inline]
  pub fn new(inner: Bytes) -> Self {
    Self(inner)
  }

  /// Returns the wrapped handle.
  #[inline]
  pub fn into_inner(self) -> Bytes {
    self.0
  }

  /// Borrows the wrapped handle.
  #[inline]
  pub fn as_inner(&self) -> &Bytes {
    &self.0
  }
}

#[cfg(feature = "bytes")]
impl From<Bytes> for ByteBuf {
  #[inline]
  fn from(inner: Bytes) -> Self {
    Self(inner)
  }
}

#[cfg(feature = "bytes")]
impl From<ByteBuf> for Bytes {
  #[inline]
  fn from(buf: ByteBuf) -> Self {
    buf.0
  }
}

#[cfg(feature = "bytes")]
impl Deref for ByteBuf {
  type Target = [u8];

  #[inline]
  fn deref(&self) -> &Self::Target {
    self.0.as_ref()
  }
}

#[cfg(feature = "bytes")]
impl AsRef<[u8]> for ByteBuf {
  #[inline]
  fn as_ref(&self) -> &[u8] {
    self.0.as_ref()
  }
}

// SAFETY: `Bytes` owns a reference-counted allocation whose address stays
// stable across moves, so the pointer outlives the token, and `from_raw`
// rebuilds exactly that handle.
#[cfg(feature = "bytes")]
unsafe impl IoBuf for ByteBuf {
  type Raw = Bytes;

  #[inline]
  fn as_init(&self) -> &[u8] {
    self.0.as_ref()
  }

  #[inline]
  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    let head = self.0.as_ptr();
    let len = self.0.len();
    (self.0, head, len)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    Self(raw)
  }
}

/// Mutable [`BytesMut`] buffer ready for an asynchronous write.
#[cfg(feature = "bytes")]
#[repr(transparent)]
#[derive(Debug, Default, PartialEq, Eq, Hash)]
pub struct ByteBufMut(pub BytesMut);

#[cfg(feature = "bytes")]
impl ByteBufMut {
  /// Wraps a mutable byte handle.
  #[inline]
  pub fn new(inner: BytesMut) -> Self {
    Self(inner)
  }

  /// Allocates a handle with `cap` bytes of capacity and no visible byte.
  #[inline]
  pub fn with_cap(cap: usize) -> Self {
    Self(BytesMut::with_capacity(cap))
  }

  /// Returns the wrapped handle.
  #[inline]
  pub fn into_inner(self) -> BytesMut {
    self.0
  }

  /// Borrows the wrapped handle.
  #[inline]
  pub fn as_inner(&self) -> &BytesMut {
    &self.0
  }

  /// Mutably borrows the wrapped handle.
  #[inline]
  pub fn as_inner_mut(&mut self) -> &mut BytesMut {
    &mut self.0
  }

  /// Freezes the visible prefix into a shared handle.
  #[inline]
  pub fn freeze(self) -> ByteBuf {
    ByteBuf(self.0.freeze())
  }

  /// Returns the writable base address and the whole capacity.
  ///
  /// The visible length is temporarily zeroed so `spare_capacity_mut` exposes
  /// the whole `0..cap` range; a range derived from the initialized prefix
  /// would only carry `0..len` provenance under Tree Borrows.
  fn uninit_ptr_cap(&mut self) -> (*mut MaybeUninit<u8>, usize) {
    let old_len = self.0.len();
    let cap = self.0.capacity();
    // SAFETY: `0` never exceeds the capacity, and a shorter visible prefix
    // deinitializes no byte.
    unsafe { self.0.set_len(0) };
    let head = self.0.spare_capacity_mut().as_mut_ptr();
    // SAFETY: the original prefix was initialized and was never deinitialized.
    unsafe { self.0.set_len(old_len) };
    (head, cap)
  }
}

#[cfg(feature = "bytes")]
impl From<BytesMut> for ByteBufMut {
  #[inline]
  fn from(inner: BytesMut) -> Self {
    Self(inner)
  }
}

#[cfg(feature = "bytes")]
impl From<ByteBufMut> for BytesMut {
  #[inline]
  fn from(buf: ByteBufMut) -> Self {
    buf.0
  }
}

#[cfg(feature = "bytes")]
impl Deref for ByteBufMut {
  type Target = [u8];

  #[inline]
  fn deref(&self) -> &Self::Target {
    self.0.as_ref()
  }
}

#[cfg(feature = "bytes")]
impl DerefMut for ByteBufMut {
  #[inline]
  fn deref_mut(&mut self) -> &mut Self::Target {
    self.0.as_mut()
  }
}

#[cfg(feature = "bytes")]
impl AsRef<[u8]> for ByteBufMut {
  #[inline]
  fn as_ref(&self) -> &[u8] {
    self.0.as_ref()
  }
}

#[cfg(feature = "bytes")]
impl AsMut<[u8]> for ByteBufMut {
  #[inline]
  fn as_mut(&mut self) -> &mut [u8] {
    self.0.as_mut()
  }
}

// SAFETY: `BytesMut` owns an allocation whose address stays stable across
// moves, so the pointer outlives the token, and `from_raw` rebuilds exactly
// that handle.
#[cfg(feature = "bytes")]
unsafe impl IoBuf for ByteBufMut {
  type Raw = BytesMut;

  #[inline]
  fn as_init(&self) -> &[u8] {
    self.0.as_ref()
  }

  #[inline]
  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    let init: &[u8] = self.0.as_ref();
    let head = init.as_ptr();
    let len = init.len();
    (self.0, head, len)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    Self(raw)
  }
}

// SAFETY: the visible prefix may be any length up to the capacity that the
// caller has initialized.
#[cfg(feature = "bytes")]
unsafe impl SetLen for ByteBufMut {
  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn set_len(&mut self, len: usize) {
    debug_assert!(len <= self.0.capacity(), "length exceeds capacity");
    // SAFETY: the caller guarantees `len` fits the capacity and that every byte
    // below it is initialized.
    unsafe { self.0.set_len(len) };
  }
}

// SAFETY: `as_uninit` and `into_raw_mut` expose the whole capacity through the
// `uninit_ptr_cap` range, and `into_raw_mut` moves the whole owner into the
// token.
#[cfg(feature = "bytes")]
unsafe impl IoBufMut for ByteBufMut {
  #[inline]
  fn as_uninit(&mut self) -> &mut [MaybeUninit<u8>] {
    let (head, cap) = self.uninit_ptr_cap();
    // SAFETY: `head` carries `0..cap` provenance over the live allocation, and
    // `cap` does not exceed it.
    unsafe { from_raw_parts_mut(head, cap) }
  }

  #[inline]
  fn buf_cap(&self) -> usize {
    self.0.capacity()
  }

  #[inline]
  fn into_raw_mut(self) -> (Self::Raw, *mut u8, usize) {
    let mut me = self;
    let (head, cap) = me.uninit_ptr_cap();
    (me.0, head.cast::<u8>(), cap)
  }
}
