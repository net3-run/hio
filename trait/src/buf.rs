//! Buffer ownership contracts: hand-off, raw decomposition and batching.
//!
//! A completion-based runtime keeps a buffer alive while the kernel touches it.
//! [`IoBuf`] decomposes a buffer into an owner token plus the address and
//! length the kernel needs, and [`IoBuf::from_raw`] rebuilds the original owner
//! afterwards.
//!
//! Decomposition exists because handing a `Unique` (the pointer inside `Vec`,
//! `Box` and `String`) to foreign code makes Miri's Tree Borrows model report
//! an illegal retag: the unique reference is left in a location nobody owns.
//! Rebuilding from the raw parts instead yields a pointer with write and free
//! provenance, which the kernel may use and the allocator may release.

use alloc::{boxed::Box, string::String, vec::Vec};
use core::{
  mem::{ManuallyDrop, MaybeUninit, forget, take},
  net::SocketAddr,
  ptr::{self, NonNull},
  slice::from_raw_parts_mut,
};

/// Read-only buffer whose storage is stable until it is reclaimed.
///
/// # Safety
///
/// * The bytes returned by [`IoBuf::as_init`] must never change address while
///   the value is alive; the kernel keeps the address returned by
///   [`IoBuf::into_raw`] after that call returns.
/// * [`IoBuf::into_raw`] must move the whole owner into `Raw`, so the returned
///   pointer is valid for `len` readable bytes and no other owner may free or
///   write to that allocation while the token is alive. Coexisting read-only
///   borrows, such as the `Copy` reference used by `&'static [u8]`, are fine.
/// * [`IoBuf::from_raw`] must accept exactly a token produced by one
///   un-restored [`IoBuf::into_raw`] or [`IoBufMut::into_raw_mut`] call, since
///   a scatter/gather container and its panic guard restore both kinds of
///   token through this one method, and rebuild an equivalent buffer without
///   touching the allocation's contents beyond reading its metadata.
#[diagnostic::on_unimplemented(
  message = "`{Self}` cannot be handed to a hio runtime as a read buffer",
  label = "`IoBuf` is not implemented for `{Self}`",
  note = "use `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` or `&'static str`, or implement `IoBuf` for an address-stable type"
)]
pub unsafe trait IoBuf: 'static {
  /// Owner token that keeps the allocation alive while the kernel works.
  type Raw: 'static;

  /// Initialized prefix the kernel may read.
  fn as_init(&self) -> &[u8];

  /// Address of the initialized prefix.
  #[inline]
  fn buf_ptr(&self) -> *const u8 {
    self.as_init().as_ptr()
  }

  /// Length of the initialized prefix.
  #[inline]
  fn buf_len(&self) -> usize {
    self.as_init().len()
  }

  /// Whether no byte is initialized.
  #[inline]
  fn is_empty(&self) -> bool {
    self.buf_len() == 0
  }

  /// Splits the buffer into its owner token, data address and length.
  fn into_raw(self) -> (Self::Raw, *const u8, usize);

  /// Rebuilds a buffer from a token produced by [`IoBuf::into_raw`] or
  /// [`IoBufMut::into_raw_mut`].
  ///
  /// # Safety
  ///
  /// `raw` must come from one [`IoBuf::into_raw`] or [`IoBufMut::into_raw_mut`]
  /// call on the same type that has not been restored yet, and no other owner
  /// may free or write to that allocation.
  unsafe fn from_raw(raw: Self::Raw) -> Self;
}

/// Buffer whose visible initialized length can be advanced after a read.
///
/// # Safety
///
/// * `set_len` must only be called with `len` at most the buffer capacity.
/// * The bytes below the resulting length must be initialized, and the bytes
///   that were already initialized must stay initialized.
/// * The data address must not change.
///
/// A buffer whose storage has no spare capacity, such as a boxed slice or a
/// boxed array, cannot represent a shorter initialized prefix. Its `set_len`
/// keeps the whole slice visible, so the byte count returned by the completion
/// remains the authority on how much the kernel produced.
pub unsafe trait SetLen: 'static {
  /// Sets the visible initialized length.
  ///
  /// # Safety
  ///
  /// `len` must not exceed the buffer capacity, and every byte in
  /// `buf_len()..len` must already be initialized.
  unsafe fn set_len(&mut self, len: usize);
}

/// Writable buffer the kernel may fill, including its uninitialized tail.
///
/// # Safety
///
/// * [`IoBufMut::as_uninit`] must expose exactly the writable capacity starting
///   at the data address returned by [`IoBuf::as_init`], and its length must
///   equal [`IoBufMut::buf_cap`].
/// * The capacity must not change address while the value is alive.
/// * [`IoBufMut::into_raw_mut`] must return a pointer valid for writes over the
///   whole capacity and move the whole owner into `Raw`.
#[diagnostic::on_unimplemented(
  message = "`{Self}` cannot be handed to a hio runtime as a write buffer",
  label = "`IoBufMut` is not implemented for `{Self}`",
  note = "use `Vec<u8>`, `Box<[u8]>` or `Box<[u8; N]>`, or implement `IoBufMut` for an address-stable type"
)]
pub unsafe trait IoBufMut: IoBuf + SetLen {
  /// Whole capacity as possibly uninitialized bytes.
  ///
  /// Callers may write anywhere in the capacity, but they must not leave any
  /// byte below the visible length reported by [`IoBuf::as_init`]
  /// uninitialized.
  fn as_uninit(&mut self) -> &mut [MaybeUninit<u8>];

  /// Writable address of the buffer base.
  #[inline]
  fn buf_mut_ptr(&mut self) -> *mut u8 {
    self.as_uninit().as_mut_ptr().cast::<u8>()
  }

  /// Total writable capacity, initialized and not.
  fn buf_cap(&self) -> usize;

  /// Splits the buffer into its owner token, writable address and writable
  /// length.
  ///
  /// The length is the whole capacity, not the initialized prefix, because the
  /// kernel writes into every byte it is offered.
  fn into_raw_mut(self) -> (Self::Raw, *mut u8, usize);
}

/// One `iovec` entry passed to the kernel.
///
/// The layout is `#[repr(C)]` with the pointer first and the length second,
/// matching `struct iovec` on POSIX. It does **not** match Windows `WSABUF`,
/// whose length comes first and is narrower, so a Windows backend must convert
/// each entry field by field instead of casting the slice.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct IoSliceRaw {
  /// Data address.
  pub ptr: *const u8,
  /// Readable length.
  pub len: usize,
}

impl IoSliceRaw {
  /// Entry with a null address and zero length.
  pub const EMPTY: Self = Self {
    ptr: ptr::null(),
    len: 0,
  };
}

/// One writable `iovec` entry passed to the kernel.
///
/// The layout matches `struct iovec` on POSIX; a Windows backend converts each
/// entry field by field instead of casting the slice.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct IoSliceMutRaw {
  /// Data address.
  pub ptr: *mut u8,
  /// Writable length.
  pub len: usize,
}

impl IoSliceMutRaw {
  /// Entry with a null address and zero length.
  pub const EMPTY: Self = Self {
    ptr: ptr::null_mut(),
    len: 0,
  };
}

/// Vector of read buffers that decomposes into one slice table.
///
/// # Safety
///
/// * The implementation must decompose every element with
///   [`IoBuf::into_raw`], keep the returned owner tokens alive in `Raw`, and
///   fill the front of `dst_li` with the entries still live at hand-back. The
///   count the call returns is the authority a driver submits: it may be lower
///   than `min(vec_len(), dst_li.len())` when the vector hides a consumed
///   prefix, and `vec_len()` itself is only an upper bound. Stale table slots
///   past the returned count stay untouched.
/// * [`IoVecBuf::from_raw`] must accept exactly one token produced by
///   `into_raw_vec` and rebuild an equivalent container.
///
/// `[B; N]` keeps its tokens on the stack. `Vec<B>` and `Box<[B]>` rewrite the
/// elements in place when `B::Raw` shares the layout of `B`, so they allocate
/// nothing; only a token with a different layout needs a fresh table.
#[diagnostic::on_unimplemented(
  message = "`{Self}` cannot be handed to a hio runtime as a scatter/gather read buffer",
  label = "`IoVecBuf` is not implemented for `{Self}`",
  note = "use `[B; N]`, `Vec<B>` or `Box<[B]>` with `B: IoBuf`, or implement `IoVecBuf` for a container of such buffers"
)]
pub unsafe trait IoVecBuf: 'static {
  /// Owner token that keeps every element allocation alive.
  type Raw: 'static;

  /// Number of buffers in the vector.
  fn vec_len(&self) -> usize;

  /// Sum of the initialized lengths.
  fn total_len(&self) -> usize;

  /// Decomposes the vector into `dst_li`.
  ///
  /// Writes exactly `min(vec_len(), dst_li.len())` entries and leaves the
  /// remaining entries untouched. Returns the number of entries written.
  fn into_raw_vec(self, dst_li: &mut [IoSliceRaw]) -> (Self::Raw, usize);

  /// Rebuilds the vector from a token produced by [`IoVecBuf::into_raw_vec`].
  ///
  /// # Safety
  ///
  /// `raw` must come from one un-restored `into_raw_vec` call on the same type,
  /// and no other owner may free or write to the element allocations.
  unsafe fn from_raw(raw: Self::Raw) -> Self;
}

/// Vector of writable buffers that decomposes into one slice table.
///
/// # Safety
///
/// * Every element must be decomposed with [`IoBufMut::into_raw_mut`], the
///   owner tokens must stay alive in `Raw`, and exactly
///   `min(vec_len(), dst_li.len())` entries must be written into `dst_li`,
///   leaving the remaining entries untouched.
/// * [`IoVecBufMut::set_vec_len`] must distribute a total length across the
///   elements in order, honouring [`SetLen::set_len`] for each of them and
///   assigning zero to every later element.
/// * [`IoVecBufMut::from_raw`] must accept exactly one token produced by
///   `into_raw_mut_vec` and rebuild an equivalent container.
#[diagnostic::on_unimplemented(
  message = "`{Self}` cannot be handed to a hio runtime as a scatter/gather write buffer",
  label = "`IoVecBufMut` is not implemented for `{Self}`",
  note = "use `[B; N]`, `Vec<B>` or `Box<[B]>` with `B: IoBufMut`, or implement `IoVecBufMut` for a container of such buffers"
)]
pub unsafe trait IoVecBufMut: 'static {
  /// Owner token that keeps every element allocation alive.
  type Raw: 'static;

  /// Number of buffers in the vector.
  fn vec_len(&self) -> usize;

  /// Sum of the element capacities.
  fn total_cap(&self) -> usize;

  /// Decomposes the vector into `dst_li`.
  ///
  /// Writes exactly `min(vec_len(), dst_li.len())` entries and leaves the
  /// remaining entries untouched. Returns the number of entries written.
  fn into_raw_mut_vec(self, dst_li: &mut [IoSliceMutRaw]) -> (Self::Raw, usize);

  /// Rebuilds the vector from a token produced by
  /// [`IoVecBufMut::into_raw_mut_vec`].
  ///
  /// # Safety
  ///
  /// `raw` must come from one un-restored `into_raw_mut_vec` call on the same
  /// type, and no other owner may free or write to the element allocations.
  unsafe fn from_raw(raw: Self::Raw) -> Self;

  /// Sets the total initialized length across the elements in order.
  ///
  /// Element `i` receives `min(remaining, buf_cap)` and every later element is
  /// assigned zero, each through [`SetLen::set_len`]. A buffer that cannot
  /// represent a shorter prefix, such as `Box<[u8]>`, keeps its whole slice
  /// visible, so the summed visible length can exceed `len`; the byte count
  /// returned by the completion stays the authority on how much was produced.
  ///
  /// # Safety
  ///
  /// `len` must not exceed [`IoVecBufMut::total_cap`], and the bytes up to the
  /// new length of every element must be initialized.
  unsafe fn set_vec_len(&mut self, len: usize);
}

/// Completion metadata of one UDP datagram.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UdpPktMeta {
  /// Source address on receive and destination address on send.
  pub addr: SocketAddr,
  /// Payload length of this datagram.
  pub len: usize,
  /// Segment payload size carried by receive-side offload.
  ///
  /// Linux reports the byte size of every coalesced segment obtained through
  /// `UDP_GRO` or UDP receive offload (`URO`); it is not a segment count.
  pub gso_seg: u16,
  /// Explicit congestion notification bits of the datagram.
  pub ecn: u8,
  /// Whether the kernel trimmed the datagram to the receiving buffer.
  ///
  /// A backend reports this from the receive flags (`MSG_TRUNC`, or the length
  /// it reports beyond the offered capacity), so a caller can tell a short
  /// datagram from one the kernel cut. Backends that cannot observe truncation
  /// leave it `false`, which is also the value of every metadata built for a
  /// send or for a slot the kernel did not fill.
  pub truncated: bool,
}

/// Batch of datagrams sent with one system call.
///
/// # Safety
///
/// * The implementation must decompose every datagram with [`IoBuf::into_raw`]
///   and keep the owner tokens alive in `Raw`.
/// * [`UdpBatch::into_raw_batch`] must write exactly
///   `min(batch_len, slice_li.len(), addr_li.len())` entries into both slices
///   and never index past either of them.
/// * [`UdpBatch::from_raw_batch`] must accept exactly one token produced by
///   `into_raw_batch`.
#[diagnostic::on_unimplemented(
  message = "`{Self}` cannot be sent as a batched UDP payload",
  label = "`UdpBatch` is not implemented for `{Self}`",
  note = "implement `UdpBatch` for a fixed batch container of `IoBuf` entries"
)]
pub unsafe trait UdpBatch: 'static {
  /// Owner token that keeps every datagram allocation alive.
  type Raw: 'static;

  /// Number of datagrams currently in the batch.
  fn batch_len(&self) -> usize;

  /// Maximum number of datagrams the batch can hold.
  fn batch_cap(&self) -> usize;

  /// Decomposes the batch into `slice_li` payload entries and `addr_li`
  /// destination addresses.
  ///
  /// Writes exactly `min(batch_len(), slice_li.len(), addr_li.len())` entries
  /// and never indexes past either slice.
  fn into_raw_batch(
    self,
    slice_li: &mut [IoSliceRaw],
    addr_li: &mut [SocketAddr],
  ) -> (Self::Raw, usize);

  /// Rebuilds the batch from a token produced by [`UdpBatch::into_raw_batch`].
  ///
  /// # Safety
  ///
  /// `raw` must come from one un-restored `into_raw_batch` call on the same
  /// type, and no other owner may free or write to the datagram allocations.
  unsafe fn from_raw_batch(raw: Self::Raw) -> Self;
}

/// Batch of datagrams received with one system call.
///
/// # Safety
///
/// * Every datagram slot must be decomposed with [`IoBufMut::into_raw_mut`],
///   and the owner tokens must stay alive in `Raw`.
/// * [`UdpBatchMut::into_raw_mut_batch`] must write exactly
///   `min(batch_len(), slice_li.len())` entries and never index past the slice.
/// * [`UdpBatchMut::set_batch_len`] must require
///   `meta_li.len() <= batch_len()`, apply one metadata entry per datagram in
///   order, honouring [`SetLen::set_len`] for each of them and storing its
///   `addr`, reported `len`, `ecn` and `gso_seg`, and set the slots beyond
///   `meta_li.len()` to zero.
/// * [`UdpBatchMut::from_raw_mut_batch`] must accept exactly one token produced
///   by `into_raw_mut_batch`.
#[diagnostic::on_unimplemented(
  message = "`{Self}` cannot receive a batched UDP payload",
  label = "`UdpBatchMut` is not implemented for `{Self}`",
  note = "implement `UdpBatchMut` for a fixed batch container of `IoBufMut` entries"
)]
pub unsafe trait UdpBatchMut: 'static {
  /// Owner token that keeps every datagram allocation alive.
  type Raw: 'static;

  /// Number of datagram slots in the batch.
  fn batch_len(&self) -> usize;

  /// Maximum number of datagrams the batch can hold.
  fn batch_cap(&self) -> usize;

  /// Decomposes the batch into `slice_li` writable payload entries.
  ///
  /// Writes exactly `min(batch_len(), slice_li.len())` entries and never
  /// indexes past the slice.
  fn into_raw_mut_batch(self, slice_li: &mut [IoSliceMutRaw]) -> (Self::Raw, usize);

  /// Rebuilds the batch from a token produced by
  /// [`UdpBatchMut::into_raw_mut_batch`].
  ///
  /// # Safety
  ///
  /// `raw` must come from one un-restored `into_raw_mut_batch` call on the same
  /// type, and no other owner may free or write to the datagram allocations.
  unsafe fn from_raw_mut_batch(raw: Self::Raw) -> Self;

  /// Applies one metadata entry per datagram in order.
  ///
  /// Each slot stores the `addr`, reported `len`, `ecn` and `gso_seg` of its
  /// metadata; every slot beyond `meta_li.len()` is set to zero. The call does
  /// not change [`UdpBatchMut::batch_len`], so the same container can receive a
  /// full batch again.
  ///
  /// # Safety
  ///
  /// `meta_li.len()` must not exceed [`UdpBatchMut::batch_len`], every reported
  /// length must fit in the matching datagram capacity, and the bytes below
  /// that length must be initialized.
  unsafe fn set_batch_len(&mut self, meta_li: &[UdpPktMeta]);
}

/// Destination entry the scatter/gather helpers fill.
///
/// Read and write vectors differ only in the entry type, so one helper serves
/// both and picks the concrete entry through this private trait.
trait SliceSlot {
  /// Builds one entry from a data address and a length.
  fn new(ptr: *mut u8, len: usize) -> Self;
}

impl SliceSlot for IoSliceRaw {
  #[inline]
  fn new(ptr: *mut u8, len: usize) -> Self {
    Self {
      ptr: ptr.cast_const(),
      len,
    }
  }
}

impl SliceSlot for IoSliceMutRaw {
  #[inline]
  fn new(ptr: *mut u8, len: usize) -> Self {
    Self { ptr, len }
  }
}

/// Restores partly decomposed array elements when a decomposition panics.
///
/// Without it, an unwind between two `into_raw` calls would forget the tokens
/// already produced and leak the allocations they own.
struct RawGuard<B: IoBuf> {
  /// Base of the array being filled.
  base: *mut B::Raw,
  /// Number of initialized slots.
  filled: usize,
}

impl<B: IoBuf> Drop for RawGuard<B> {
  fn drop(&mut self) {
    for slot in 0..self.filled {
      // SAFETY: every slot below `filled` was written by one split call and has
      // not been handed back to the caller.
      let raw = unsafe { self.base.add(slot).read() };
      // SAFETY: `raw` came from one `into_raw` or `into_raw_mut` call that is
      // still un-restored.
      drop(unsafe { B::from_raw(raw) });
    }
  }
}

/// Restores partly decomposed vector elements when a decomposition panics.
struct VecRawGuard<B: IoBuf> {
  /// Tokens collected so far.
  raw_li: Vec<B::Raw>,
}

impl<B: IoBuf> Drop for VecRawGuard<B> {
  fn drop(&mut self) {
    for raw in self.raw_li.drain(..) {
      // SAFETY: every token came from one `into_raw` or `into_raw_mut` call
      // that is still un-restored.
      drop(unsafe { B::from_raw(raw) });
    }
  }
}

/// Rewrites a vector or boxed-slice buffer in place and releases it on unwind.
///
/// Slots below `filled` already hold `B::Raw`, slot `filled` was moved out and
/// is uninitialized, and the slots above it still hold `B`. A `Vec` and a
/// `Box<[B]>` allocation share one layout, so a zero-length `Vec<B>` with the
/// original capacity releases the buffer without dropping an element.
struct InPlaceGuard<B: IoBuf> {
  /// Base of the buffer being rewritten.
  base: *mut B,
  /// Number of leading slots that already hold a token.
  filled: usize,
  /// Number of live elements the buffer started with.
  live: usize,
  /// Original capacity in elements.
  cap: usize,
}

impl<B: IoBuf> InPlaceGuard<B> {
  /// Arms the guard for a buffer of `live` elements and `cap` capacity.
  #[inline]
  fn new(base: *mut B, live: usize, cap: usize) -> Self {
    Self {
      base,
      filled: 0,
      live,
      cap,
    }
  }

  /// Records that slot `slot` was moved out and is about to be split.
  #[inline]
  fn begin(&mut self, slot: usize) {
    self.filled = slot;
  }

  /// Records that slot `slot` holds a token again.
  #[inline]
  fn end(&mut self, slot: usize) {
    self.filled = slot + 1;
  }
}

impl<B: IoBuf> Drop for InPlaceGuard<B> {
  fn drop(&mut self) {
    for slot in 0..self.filled {
      // SAFETY: every slot below `filled` holds one token written by a split
      // call, and that token is still un-restored.
      let raw = unsafe { self.base.cast::<B::Raw>().add(slot).read() };
      // SAFETY: `raw` came from one un-restored split call on an element.
      drop(unsafe { B::from_raw(raw) });
    }
    for slot in (self.filled + 1)..self.live {
      // SAFETY: slot `filled` was moved out; every slot above it still holds
      // one live element that the unwind has to destroy.
      unsafe { ptr::drop_in_place(self.base.add(slot)) };
    }
    // SAFETY: the buffer still owns its original capacity and every element was
    // handled above, so a zero-length view drops nothing and releases the
    // allocation with the original layout.
    drop(unsafe { Vec::<B>::from_raw_parts(self.base, 0, self.cap) });
  }
}

/// Distributes `len` over `buf_li` in order, zeroing every later element.
///
/// # Safety
///
/// `len` must not exceed the summed capacity, and the bytes up to every
/// assigned length must be initialized.
#[inline]
unsafe fn set_len_li<B: IoBufMut>(buf_li: &mut [B], mut len: usize) {
  for buf in buf_li {
    let part = len.min(buf.buf_cap());
    // SAFETY: `part` is within `buf.buf_cap()`, and the caller owns the
    // initialization invariant forwarded through this function's contract.
    unsafe { buf.set_len(part) };
    len -= part;
  }
}

/// Whether an owner token has the same size and alignment as its element.
///
/// The answer is a compile-time constant per monomorphization, so the unused
/// branch of every container helper disappears entirely.
const fn same_layout<B: IoBuf>() -> bool {
  size_of::<B>() == size_of::<B::Raw>() && align_of::<B>() == align_of::<B::Raw>()
}

/// Rewrites `len` element slots of `base` into tokens in place.
///
/// Returns the number of destination entries written. On unwind the guard
/// restores every token already produced and releases the buffer allocation.
#[inline]
fn inplace_into_raw<B: IoBuf, S: SliceSlot>(
  base: *mut B,
  len: usize,
  cap: usize,
  dst_li: &mut [S],
  split: impl Fn(B) -> (B::Raw, *mut u8, usize),
) -> usize {
  let mut guard = InPlaceGuard::new(base, len, cap);
  for slot in 0..len {
    // SAFETY: `slot` is below `len` and still holds one live element.
    let buf = unsafe { base.add(slot).read() };
    guard.begin(slot);
    let (raw, head, elen) = split(buf);
    // SAFETY: `B` and `B::Raw` share one layout, so the token fits the slot the
    // element was just read from.
    unsafe { base.cast::<B::Raw>().add(slot).write(raw) };
    guard.end(slot);
    if let Some(dst) = dst_li.get_mut(slot) {
      *dst = S::new(head, elen);
    }
  }
  let wrote = dst_li.len().min(len);
  forget(guard);
  wrote
}

/// Restores `len` token slots of `base` into elements in place.
///
/// # Safety
///
/// `base` must point at `len` un-restored slots produced by
/// [`inplace_into_raw`] on the same element type.
#[inline]
unsafe fn inplace_from_raw<B: IoBuf>(base: *mut B, len: usize) {
  for slot in 0..len {
    // SAFETY: `slot` is below `len`, so it holds one token produced by
    // `inplace_into_raw` that was not restored yet.
    let item = unsafe { base.cast::<B::Raw>().add(slot).read() };
    // SAFETY: `item` came from one un-restored split call on an element.
    let buf = unsafe { B::from_raw(item) };
    // SAFETY: `B` and `B::Raw` share one layout, so the restored element fits
    // back into the slot the token was read from.
    unsafe { base.add(slot).write(buf) };
  }
}

/// Decomposes a fixed array into a stack token table.
#[inline]
fn arr_into_raw<B: IoBuf, S: SliceSlot, const N: usize>(
  buf_li: [B; N],
  dst_li: &mut [S],
  split: impl Fn(B) -> (B::Raw, *mut u8, usize),
) -> ([B::Raw; N], usize) {
  let mut raw_li = MaybeUninit::<[B::Raw; N]>::uninit();
  let mut guard = RawGuard::<B> {
    base: raw_li.as_mut_ptr().cast::<B::Raw>(),
    filled: 0,
  };
  for (slot, buf) in buf_li.into_iter().enumerate() {
    let (raw, head, len) = split(buf);
    // SAFETY: `slot` is below `N` and this slot has not been written yet.
    unsafe { guard.base.add(slot).write(raw) };
    guard.filled = slot + 1;
    if let Some(dst) = dst_li.get_mut(slot) {
      *dst = S::new(head, len);
    }
  }
  let wrote = dst_li.len().min(N);
  forget(guard);
  // SAFETY: the loop wrote exactly one token into every one of the `N` slots.
  let raw_li = unsafe { raw_li.assume_init() };
  (raw_li, wrote)
}

/// Restores a fixed array from its stack token table.
#[inline]
fn arr_from_raw<B: IoBuf, const N: usize>(raw: [B::Raw; N]) -> [B; N] {
  raw.map(|item| {
    // SAFETY: every token came from one un-restored split call on an element.
    unsafe { B::from_raw(item) }
  })
}

/// Ownership token of a decomposed `Vec` buffer: data pointer, length, capacity.
type VecRaw<T> = (NonNull<T>, usize, usize);

/// Ownership token of a decomposed boxed slice: data pointer and length.
type BoxRaw<T> = (NonNull<T>, usize);

/// Decomposes a `Vec`, rewriting its buffer in place when layouts match.
#[inline]
fn vec_into_raw<B: IoBuf, S: SliceSlot>(
  buf_li: Vec<B>,
  dst_li: &mut [S],
  split: impl Fn(B) -> (B::Raw, *mut u8, usize),
) -> (VecRaw<B::Raw>, usize) {
  let len = buf_li.len();
  let cap = buf_li.capacity();
  if const { same_layout::<B>() } {
    let mut me = ManuallyDrop::new(buf_li);
    let base = me.as_mut_ptr();
    let wrote = inplace_into_raw(base, len, cap, dst_li, split);
    // SAFETY: `Vec` never stores a null data pointer, not even when empty.
    let head = unsafe { NonNull::new_unchecked(base.cast::<B::Raw>()) };
    ((head, len, cap), wrote)
  } else {
    let mut guard = VecRawGuard::<B> {
      raw_li: Vec::with_capacity(len),
    };
    for (slot, buf) in buf_li.into_iter().enumerate() {
      let (raw, head, elen) = split(buf);
      guard.raw_li.push(raw);
      if let Some(dst) = dst_li.get_mut(slot) {
        *dst = S::new(head, elen);
      }
    }
    let mut raw_li = ManuallyDrop::new(take(&mut guard.raw_li));
    // The guard would only walk the now empty table, so skip its drop.
    forget(guard);
    let wrote = dst_li.len().min(raw_li.len());
    let len = raw_li.len();
    let cap = raw_li.capacity();
    let head = raw_li.as_mut_ptr();
    // SAFETY: `Vec<B::Raw>` never stores a null data pointer.
    let head = unsafe { NonNull::new_unchecked(head) };
    ((head, len, cap), wrote)
  }
}

/// Restores a `Vec` token, rewriting its buffer in place when layouts match.
///
/// # Safety
///
/// `raw` must come from one un-restored [`vec_into_raw`] call on the same type.
#[inline]
unsafe fn vec_from_raw<B: IoBuf>(raw: VecRaw<B::Raw>) -> Vec<B> {
  let (head, len, cap) = raw;
  if const { same_layout::<B>() } {
    let base = head.as_ptr().cast::<B>();
    // SAFETY: the token owns `len` slots written by `vec_into_raw` that were not
    // restored yet.
    unsafe { inplace_from_raw(base, len) };
    // SAFETY: the buffer keeps its original capacity and every slot is restored,
    // so it is again a valid `Vec<B>`.
    unsafe { Vec::from_raw_parts(base, len, cap) }
  } else {
    // SAFETY: the triple came from one `vec_into_raw` call and still owns that
    // live token vector.
    let raw_li = unsafe { Vec::from_raw_parts(head.as_ptr(), len, cap) };
    raw_li
      .into_iter()
      .map(|item| {
        // SAFETY: every token came from one un-restored split call.
        unsafe { B::from_raw(item) }
      })
      .collect()
  }
}

/// Decomposes a boxed slice, rewriting its buffer in place when layouts match.
#[inline]
fn box_into_raw<B: IoBuf, S: SliceSlot>(
  buf_li: Box<[B]>,
  dst_li: &mut [S],
  split: impl Fn(B) -> (B::Raw, *mut u8, usize),
) -> (BoxRaw<B::Raw>, usize) {
  let len = buf_li.len();
  if const { same_layout::<B>() } {
    let base = Box::into_raw(buf_li).cast::<B>();
    let wrote = inplace_into_raw(base, len, len, dst_li, split);
    // SAFETY: a boxed allocation is non-null; a zero-length box keeps a
    // dangling but well aligned pointer.
    let head = unsafe { NonNull::new_unchecked(base.cast::<B::Raw>()) };
    ((head, len), wrote)
  } else {
    let mut guard = VecRawGuard::<B> {
      raw_li: Vec::with_capacity(len),
    };
    for (slot, buf) in buf_li.into_vec().into_iter().enumerate() {
      let (raw, head, elen) = split(buf);
      guard.raw_li.push(raw);
      if let Some(dst) = dst_li.get_mut(slot) {
        *dst = S::new(head, elen);
      }
    }
    let raw_li = take(&mut guard.raw_li);
    // The guard would only walk the now empty table, so skip its drop.
    forget(guard);
    let wrote = dst_li.len().min(raw_li.len());
    let token_len = raw_li.len();
    let wide = raw_li.into_boxed_slice();
    let head = Box::into_raw(wide).cast::<B::Raw>();
    // SAFETY: a boxed allocation is non-null; a zero-length box keeps a
    // dangling but well aligned pointer.
    let head = unsafe { NonNull::new_unchecked(head) };
    ((head, token_len), wrote)
  }
}

/// Restores a boxed-slice token, rewriting its buffer in place when layouts
/// match.
///
/// # Safety
///
/// `raw` must come from one un-restored [`box_into_raw`] call on the same type.
#[inline]
unsafe fn box_from_raw<B: IoBuf>(raw: BoxRaw<B::Raw>) -> Box<[B]> {
  let (head, len) = raw;
  if const { same_layout::<B>() } {
    let base = head.as_ptr().cast::<B>();
    // SAFETY: the token owns `len` slots written by `box_into_raw` that were not
    // restored yet.
    unsafe { inplace_from_raw(base, len) };
    let wide = ptr::slice_from_raw_parts_mut(base, len);
    // SAFETY: the buffer keeps its original length and every slot is restored,
    // so it is again a valid boxed slice.
    unsafe { Box::from_raw(wide) }
  } else {
    let wide = ptr::slice_from_raw_parts_mut(head.as_ptr(), len);
    // SAFETY: the token came from one `box_into_raw` call and still owns that
    // live token allocation.
    let raw_li = unsafe { Box::from_raw(wide) };
    raw_li
      .into_vec()
      .into_iter()
      .map(|item| {
        // SAFETY: every token came from one un-restored split call.
        unsafe { B::from_raw(item) }
      })
      .collect::<Box<[B]>>()
  }
}

// SAFETY: `into_raw` reuses the write decomposition, `Raw` keeps the length and
// capacity, and `from_raw` rebuilds the vector from exactly those parts.
unsafe impl IoBuf for Vec<u8> {
  type Raw = VecRaw<u8>;

  #[inline]
  fn as_init(&self) -> &[u8] {
    self
  }

  #[inline]
  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    let len = self.len();
    let (raw, head, _) = self.into_raw_mut();
    (raw, head.cast_const(), len)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    let (head, len, cap) = raw;
    // SAFETY: the triple came from one decomposition call, so it still describes
    // the same live allocation with the same length and capacity.
    unsafe { Vec::from_raw_parts(head.as_ptr(), len, cap) }
  }
}

// SAFETY: `Vec` can represent any prefix length up to its capacity, and the
// caller guarantees that every byte below the new length is initialized.
unsafe impl SetLen for Vec<u8> {
  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn set_len(&mut self, len: usize) {
    // SAFETY: the caller guarantees `len` fits the capacity and that the bytes
    // below it are initialized.
    unsafe { Vec::set_len(self, len) };
  }
}

// SAFETY: `into_raw_mut` moves the whole owner into the token and the data
// address stays stable for the life of the value.
unsafe impl IoBufMut for Vec<u8> {
  #[inline]
  fn as_uninit(&mut self) -> &mut [MaybeUninit<u8>] {
    let cap = self.capacity();
    let head = self.as_mut_ptr().cast::<MaybeUninit<u8>>();
    // SAFETY: the vector owns `cap` contiguous writable bytes.
    unsafe { from_raw_parts_mut(head, cap) }
  }

  #[inline]
  fn buf_cap(&self) -> usize {
    self.capacity()
  }

  #[inline]
  fn into_raw_mut(self) -> (Self::Raw, *mut u8, usize) {
    let mut me = ManuallyDrop::new(self);
    let len = me.len();
    let cap = me.capacity();
    let head = me.as_mut_ptr();
    // SAFETY: `Vec` never stores a null data pointer, not even when empty.
    let raw = unsafe { NonNull::new_unchecked(head) };
    ((raw, len, cap), head, cap)
  }
}

// SAFETY: `into_raw` reuses the write decomposition, `Raw` keeps the length, and
// `from_raw` rebuilds the boxed slice from exactly those parts.
unsafe impl IoBuf for Box<[u8]> {
  type Raw = BoxRaw<u8>;

  #[inline]
  fn as_init(&self) -> &[u8] {
    self
  }

  #[inline]
  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    let (raw, head, len) = self.into_raw_mut();
    (raw, head.cast_const(), len)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    let (head, len) = raw;
    let wide = ptr::slice_from_raw_parts_mut(head.as_ptr(), len);
    // SAFETY: the pair came from one decomposition call and still names the
    // same live allocation with the same length.
    unsafe { Box::from_raw(wide) }
  }
}

// SAFETY: a length within the capacity is accepted and the visible bytes stay
// initialized because the storage has no spare capacity.
unsafe impl SetLen for Box<[u8]> {
  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn set_len(&mut self, len: usize) {
    // A boxed slice has no spare capacity, so a shorter length cannot be
    // represented; the whole slice stays visible and initialized.
    debug_assert!(len <= self.len(), "length exceeds the boxed slice length");
  }
}

// SAFETY: `into_raw_mut` moves the whole owner into the token and the data
// address stays stable for the life of the value.
unsafe impl IoBufMut for Box<[u8]> {
  #[inline]
  fn as_uninit(&mut self) -> &mut [MaybeUninit<u8>] {
    let len = self.len();
    let head = self.as_mut_ptr().cast::<MaybeUninit<u8>>();
    // SAFETY: the box owns `len` writable bytes.
    unsafe { from_raw_parts_mut(head, len) }
  }

  #[inline]
  fn buf_cap(&self) -> usize {
    self.len()
  }

  #[inline]
  fn into_raw_mut(self) -> (Self::Raw, *mut u8, usize) {
    let wide = Box::into_raw(self);
    let len = wide.len();
    let head = wide.cast::<u8>();
    // SAFETY: a boxed allocation is non-null; a zero-length box keeps a
    // dangling but well aligned pointer.
    let raw = unsafe { NonNull::new_unchecked(head) };
    ((raw, len), head, len)
  }
}

// SAFETY: `into_raw` reuses the write decomposition, the token keeps the whole
// allocation, and `from_raw` rebuilds the boxed array from exactly that token.
unsafe impl<const N: usize> IoBuf for Box<[u8; N]> {
  type Raw = NonNull<[u8; N]>;

  #[inline]
  fn as_init(&self) -> &[u8] {
    self.as_slice()
  }

  #[inline]
  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    let (raw, head, len) = self.into_raw_mut();
    (raw, head.cast_const(), len)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    // SAFETY: the token came from one decomposition call on `Box<[u8; N]>` and
    // still owns that live allocation.
    unsafe { Box::from_raw(raw.as_ptr()) }
  }
}

// SAFETY: a length within the capacity is accepted and the visible bytes stay
// initialized because the storage has no spare capacity.
unsafe impl<const N: usize> SetLen for Box<[u8; N]> {
  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn set_len(&mut self, len: usize) {
    // A boxed array has no spare capacity, so the whole array stays visible.
    debug_assert!(len <= N, "length exceeds the boxed array length");
  }
}

// SAFETY: `into_raw_mut` moves the whole owner into the token and the data
// address stays stable for the life of the value.
unsafe impl<const N: usize> IoBufMut for Box<[u8; N]> {
  #[inline]
  fn as_uninit(&mut self) -> &mut [MaybeUninit<u8>] {
    let head = self.as_mut_ptr().cast::<MaybeUninit<u8>>();
    // SAFETY: the box owns `N` writable bytes; `N == 0` yields an empty slice.
    unsafe { from_raw_parts_mut(head, N) }
  }

  #[inline]
  fn buf_cap(&self) -> usize {
    N
  }

  #[inline]
  fn into_raw_mut(self) -> (Self::Raw, *mut u8, usize) {
    let head = Box::into_raw(self);
    let data = head.cast::<u8>();
    // SAFETY: a boxed allocation is non-null; the `[u8; 0]` layout keeps a
    // dangling but well aligned pointer.
    let raw = unsafe { NonNull::new_unchecked(head) };
    (raw, data, N)
  }
}

// SAFETY: `into_raw` relies on the vector decomposition of the owned bytes, and
// `from_raw` rebuilds a `String` from exactly those parts.
unsafe impl IoBuf for String {
  type Raw = VecRaw<u8>;

  #[inline]
  fn as_init(&self) -> &[u8] {
    self.as_bytes()
  }

  #[inline]
  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    // Keep the vector allocation with write provenance, then rebuild it as a
    // `String` in `from_raw`; only the read side is exposed here.
    let byte_li = self.into_bytes();
    let len = byte_li.len();
    let (raw, head, _) = byte_li.into_raw_mut();
    (raw, head.cast_const(), len)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    let (head, len, cap) = raw;
    // SAFETY: the triple came from one decomposition call on a `String`, so the
    // bytes in `0..len` are still valid UTF-8.
    let byte_li = unsafe { Vec::from_raw_parts(head.as_ptr(), len, cap) };
    // SAFETY: `String` only ever hands out valid UTF-8, and the buffer was not
    // mutated while it was decomposed.
    unsafe { String::from_utf8_unchecked(byte_li) }
  }
}

// SAFETY: `into_raw` moves the whole owner into the token and `from_raw`
// rebuilds it from exactly those parts.
unsafe impl IoBuf for &'static [u8] {
  type Raw = Self;

  #[inline]
  fn as_init(&self) -> &[u8] {
    self
  }

  #[inline]
  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    let head = self.as_ptr();
    (self, head, self.len())
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    raw
  }
}

// SAFETY: `into_raw` moves the whole owner into the token and `from_raw`
// rebuilds it from exactly those parts.
unsafe impl IoBuf for &'static str {
  type Raw = Self;

  #[inline]
  fn as_init(&self) -> &[u8] {
    self.as_bytes()
  }

  #[inline]
  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    let byte_li = self.as_bytes();
    let head = byte_li.as_ptr();
    (self, head, byte_li.len())
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    raw
  }
}

// SAFETY: every element is decomposed with `into_raw`, its token is kept in
// `Raw`, and `from_raw` rebuilds the container from exactly those tokens.
unsafe impl<B: IoBuf, const N: usize> IoVecBuf for [B; N] {
  type Raw = [B::Raw; N];

  #[inline]
  fn vec_len(&self) -> usize {
    N
  }

  #[inline]
  fn total_len(&self) -> usize {
    self.iter().map(IoBuf::buf_len).sum()
  }

  #[inline]
  fn into_raw_vec(self, dst_li: &mut [IoSliceRaw]) -> (Self::Raw, usize) {
    arr_into_raw(self, dst_li, |buf| {
      let (raw, head, len) = buf.into_raw();
      (raw, head.cast_mut(), len)
    })
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    arr_from_raw(raw)
  }
}

// SAFETY: every element is decomposed with `into_raw`, its token is kept in
// `Raw`, and `from_raw` rebuilds the container from exactly those tokens.
unsafe impl<B: IoBuf> IoVecBuf for Vec<B> {
  type Raw = VecRaw<B::Raw>;

  #[inline]
  fn vec_len(&self) -> usize {
    self.len()
  }

  #[inline]
  fn total_len(&self) -> usize {
    self.iter().map(IoBuf::buf_len).sum()
  }

  #[inline]
  fn into_raw_vec(self, dst_li: &mut [IoSliceRaw]) -> (Self::Raw, usize) {
    vec_into_raw(self, dst_li, |buf| {
      let (raw, head, len) = buf.into_raw();
      (raw, head.cast_mut(), len)
    })
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    // SAFETY: forwarded from this method's contract.
    unsafe { vec_from_raw(raw) }
  }
}

// SAFETY: every element is decomposed with `into_raw`, its token is kept in
// `Raw`, and `from_raw` rebuilds the container from exactly those tokens.
unsafe impl<B: IoBuf> IoVecBuf for Box<[B]> {
  type Raw = BoxRaw<B::Raw>;

  #[inline]
  fn vec_len(&self) -> usize {
    self.len()
  }

  #[inline]
  fn total_len(&self) -> usize {
    self.iter().map(IoBuf::buf_len).sum()
  }

  #[inline]
  fn into_raw_vec(self, dst_li: &mut [IoSliceRaw]) -> (Self::Raw, usize) {
    box_into_raw(self, dst_li, |buf| {
      let (raw, head, len) = buf.into_raw();
      (raw, head.cast_mut(), len)
    })
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    // SAFETY: forwarded from this method's contract.
    unsafe { box_from_raw(raw) }
  }
}

// SAFETY: every element is decomposed with `into_raw_mut`, its token is kept in
// `Raw`, and `from_raw` rebuilds the container from exactly those tokens.
unsafe impl<B: IoBufMut, const N: usize> IoVecBufMut for [B; N] {
  type Raw = [B::Raw; N];

  #[inline]
  fn vec_len(&self) -> usize {
    N
  }

  #[inline]
  fn total_cap(&self) -> usize {
    self.iter().map(IoBufMut::buf_cap).sum()
  }

  #[inline]
  fn into_raw_mut_vec(self, dst_li: &mut [IoSliceMutRaw]) -> (Self::Raw, usize) {
    arr_into_raw(self, dst_li, IoBufMut::into_raw_mut)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    arr_from_raw(raw)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn set_vec_len(&mut self, len: usize) {
    // SAFETY: forwarded from this method's contract.
    unsafe { set_len_li(self, len) };
  }
}

// SAFETY: every element is decomposed with `into_raw_mut`, its token is kept in
// `Raw`, and `from_raw` rebuilds the container from exactly those tokens.
unsafe impl<B: IoBufMut> IoVecBufMut for Vec<B> {
  type Raw = VecRaw<B::Raw>;

  #[inline]
  fn vec_len(&self) -> usize {
    self.len()
  }

  #[inline]
  fn total_cap(&self) -> usize {
    self.iter().map(IoBufMut::buf_cap).sum()
  }

  #[inline]
  fn into_raw_mut_vec(self, dst_li: &mut [IoSliceMutRaw]) -> (Self::Raw, usize) {
    vec_into_raw(self, dst_li, IoBufMut::into_raw_mut)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    // SAFETY: forwarded from this method's contract.
    unsafe { vec_from_raw(raw) }
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn set_vec_len(&mut self, len: usize) {
    // SAFETY: forwarded from this method's contract.
    unsafe { set_len_li(self, len) };
  }
}

// SAFETY: every element is decomposed with `into_raw_mut`, its token is kept in
// `Raw`, and `from_raw` rebuilds the container from exactly those tokens.
unsafe impl<B: IoBufMut> IoVecBufMut for Box<[B]> {
  type Raw = BoxRaw<B::Raw>;

  #[inline]
  fn vec_len(&self) -> usize {
    self.len()
  }

  #[inline]
  fn total_cap(&self) -> usize {
    self.iter().map(IoBufMut::buf_cap).sum()
  }

  #[inline]
  fn into_raw_mut_vec(self, dst_li: &mut [IoSliceMutRaw]) -> (Self::Raw, usize) {
    box_into_raw(self, dst_li, IoBufMut::into_raw_mut)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    // SAFETY: forwarded from this method's contract.
    unsafe { box_from_raw(raw) }
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn set_vec_len(&mut self, len: usize) {
    // SAFETY: forwarded from this method's contract.
    unsafe { set_len_li(self, len) };
  }
}
