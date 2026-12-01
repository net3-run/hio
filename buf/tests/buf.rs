//! Behavior of the aligned buffer, the compact slice and the paired vector
//! under Tree Borrows and strict provenance.

use std::{
  cell::Cell,
  panic::{AssertUnwindSafe, catch_unwind},
  rc::Rc,
  slice::from_raw_parts,
};

use hio_buf::{ALIGN_4K, AlignedBuf, BufError, IoBufExt, IoBufMutExt, IoPair, Slice};
use hio_trait::{IoBuf, IoBufMut, IoSliceMutRaw, IoSliceRaw, IoVecBuf, IoVecBufMut, SetLen};

#[test]
fn aligned_empty_and_capped() {
  let empty = AlignedBuf::with_cap(0);
  assert_eq!(empty.cap(), 0);
  assert_eq!(empty.len(), 0);
  assert!(empty.is_empty());
  assert_eq!(empty.as_ptr() as usize % ALIGN_4K, 0);
  assert!(empty.as_slice().is_empty());

  let buf = AlignedBuf::with_cap(ALIGN_4K * 2 + 17);
  assert_eq!(buf.cap(), ALIGN_4K * 2 + 17);
  assert_eq!(buf.len(), 0);
  assert!(buf.is_empty());
  assert_eq!(buf.as_ptr() as usize % ALIGN_4K, 0);

  // A mid-size allocation keeps the direct-I/O floor and its exact capacity.
  let even = AlignedBuf::with_cap(8192);
  assert_eq!(even.as_ptr() as usize % ALIGN_4K, 0);
  assert_eq!(even.cap(), 8192);
  assert!(even.is_empty());
}

#[test]
fn aligned_layout_overflow() {
  let err = AlignedBuf::try_with_cap(usize::MAX).unwrap_err();
  assert!(matches!(err, BufError::CapOverflow { cap } if cap == usize::MAX));
}

#[test]
fn aligned_zeroed_clear_truncate() {
  let mut buf = AlignedBuf::with_zeroed(64);
  assert_eq!(buf.len(), 64);
  assert_eq!(buf.as_slice(), &[0u8; 64][..]);
  buf.as_mut_slice()[3] = 9;
  assert_eq!(buf.as_slice()[3], 9);
  buf.truncate(3);
  assert_eq!(buf.len(), 3);
  buf.clear();
  assert!(buf.is_empty());
  assert!(buf.as_slice().is_empty());
}

#[test]
fn aligned_from_slice_and_deref() {
  let buf = AlignedBuf::from_slice(b"aligned bytes");
  assert_eq!(buf.len(), 13);
  assert_eq!(buf.cap(), 13);
  assert_eq!(buf.as_slice(), b"aligned bytes");
  assert_eq!(&*buf, b"aligned bytes");
  assert_eq!(buf.as_ref(), b"aligned bytes");
  assert_eq!(buf.as_ptr() as usize % ALIGN_4K, 0);
  assert!(AlignedBuf::from_slice(b"").is_empty());
}

#[test]
fn aligned_io_roundtrip() {
  let buf = AlignedBuf::from_slice(b"roundtrip");
  let (raw, head, len) = buf.into_raw();
  assert_eq!(len, 9);
  // SAFETY: the token owns the allocation and `head` is valid for `len` bytes.
  assert_eq!(unsafe { from_raw_parts(head, len) }, b"roundtrip");
  // SAFETY: `raw` came from the single `into_raw` call above.
  let buf = unsafe { AlignedBuf::from_raw(raw) };
  assert_eq!(buf.as_slice(), b"roundtrip");
  assert_eq!(buf.cap(), 9);
}

#[test]
fn aligned_into_raw_mut_writes_capacity() {
  let mut buf = AlignedBuf::with_cap(64);
  assert_eq!(IoBufMut::buf_cap(&buf), 64);
  assert_eq!(buf.as_uninit().len(), 64);
  let (raw, head, cap) = buf.into_raw_mut();
  assert_eq!(cap, 64);
  // SAFETY: the token keeps the allocation alive and `head` covers `cap`
  // writable bytes.
  unsafe { head.write_bytes(b'z', 24) };
  // SAFETY: `raw` came from the single `into_raw_mut` call above.
  let mut buf = unsafe { AlignedBuf::from_raw(raw) };
  // SAFETY: bytes `0..24` were just initialized.
  unsafe { buf.set_len(24) };
  assert_eq!(buf.as_slice(), &[b'z'; 24][..]);
  assert_eq!(buf.cap(), 64);
}

#[test]
fn slice_over_std_container() {
  let slice = Slice::new(vec![0u8, 1, 2, 3, 4, 5], 1, 5).unwrap();
  assert_eq!(slice.start(), 1);
  assert_eq!(slice.end(), 5);
  assert_eq!(slice.range(), 1..5);
  assert_eq!(slice.as_init(), &[1, 2, 3, 4]);
  assert_eq!(slice.as_inner().len(), 6);
  assert_eq!(slice.into_inner(), vec![0, 1, 2, 3, 4, 5]);
}

#[test]
fn slice_over_boxed_string_and_static() {
  let boxed: Box<[u8]> = vec![0u8, 1, 2, 3, 4].into_boxed_slice();
  let slice = Slice::new(boxed, 1, 4).unwrap();
  assert_eq!(slice.as_init(), &[1, 2, 3]);

  let aligned = AlignedBuf::from_slice(b"0123456789");
  let slice = Slice::new(aligned, 3, 7).unwrap();
  assert_eq!(slice.as_init(), b"3456");
  assert_eq!(slice.into_inner().as_slice(), b"0123456789");

  let slice = Slice::new(String::from("hello slice"), 6, 11).unwrap();
  assert_eq!(slice.as_init(), b"slice");

  let stat: &'static [u8] = b"abcdef";
  let slice = Slice::new(stat, 1, 4).unwrap();
  assert_eq!(slice.as_init(), b"bcd");
  assert_eq!(slice.into_inner(), b"abcdef");
}

#[test]
fn slice_io_roundtrip() {
  let slice = Slice::new(vec![7u8; 8], 2, 6).unwrap();
  let (raw, head, len) = slice.into_raw();
  assert_eq!(len, 4);
  // SAFETY: the token owns the vector and `head` points at the visible start,
  // which is valid for `len` bytes.
  assert_eq!(unsafe { from_raw_parts(head, len) }, &[7; 4]);
  // SAFETY: `raw` came from the single `into_raw` call above.
  let slice = unsafe { Slice::<Vec<u8>>::from_raw(raw) };
  assert_eq!(slice.start(), 2);
  assert_eq!(slice.end(), 6);
  assert_eq!(slice.as_init(), &[7; 4]);
  assert_eq!(slice.into_inner().len(), 8);
}

#[test]
fn slice_nested_flatten() {
  // A nested view built on top of a slice keeps its offsets relative to that
  // slice until it is flattened.
  let parent = Slice::new(vec![9u8; 6], 1, 5).unwrap();
  let nested = Slice::new(parent, 1, 3).unwrap();
  assert_eq!(nested.as_init(), &[9, 9]);
  let flat = nested.flatten();
  assert_eq!((flat.start(), flat.end()), (2, 4));
  assert_eq!(flat.as_init(), &[9, 9]);

  // The extension trait builds a nested view too, and `flatten` collapses it.
  let outer = Slice::new(vec![4u8; 6], 0, 6).unwrap();
  let inner = outer.try_slice(2..5).unwrap();
  assert_eq!(inner.as_init(), &[4, 4, 4]);
  let flat = inner.flatten();
  assert_eq!((flat.start(), flat.end()), (2, 5));
  assert_eq!(flat.into_inner().len(), 6);
}

#[test]
fn slice_mut_cursor_advance() {
  let mut slice = Slice::new_mut(vec![7u8; 8], 2, 8).unwrap();
  assert_eq!(slice.start(), 2);
  assert_eq!(slice.end(), 8);
  assert_eq!(IoBufMut::buf_cap(&slice), 6);
  assert_eq!(slice.as_uninit().len(), 6);
  assert_eq!(slice.as_init(), &[7; 6]);

  let (raw, head, cap) = slice.into_raw_mut();
  assert_eq!(cap, 6);
  // SAFETY: the token keeps the vector alive and `head` covers `cap` writable
  // bytes starting at the visible start.
  unsafe { head.write_bytes(9, 6) };
  // SAFETY: `raw` came from the single `into_raw_mut` call above.
  let mut slice = unsafe { Slice::<Vec<u8>>::from_raw(raw) };
  // SAFETY: the first four bytes of the view were just initialized.
  unsafe { slice.set_len(4) };
  assert_eq!(slice.as_init(), &[9, 9, 9, 9]);
  let data = slice.into_inner();
  assert_eq!(data.len(), 6);
  assert_eq!(&data[..2], &[7, 7]);
}

#[test]
fn slice_mut_extension_chain() {
  let slice = Slice::new_mut(vec![0u8; 8], 1, 8).unwrap();
  let sub = slice.try_slice_mut(2..6).unwrap();
  assert_eq!((sub.start(), sub.end()), (2, 6));
  assert_eq!(IoBufMut::buf_cap(&sub), 4);
  let flat = sub.flatten();
  assert_eq!((flat.start(), flat.end()), (3, 7));
  assert_eq!(IoBufMut::buf_cap(&flat), 4);
  assert_eq!(flat.into_inner().len(), 8);
}

#[test]
fn slice_survives_inner_shrink() {
  let mut slice = Slice::new_mut(vec![0u8; 16], 0, 16).unwrap();
  *slice.as_inner_mut() = Vec::new();
  assert_eq!(IoBufMut::buf_cap(&slice), 0);
  assert!(slice.as_uninit().is_empty());
  assert!(slice.as_init().is_empty());
  let (raw, _head, cap) = slice.into_raw_mut();
  assert_eq!(cap, 0);
  // SAFETY: `raw` came from the single `into_raw_mut` call above.
  let slice = unsafe { Slice::<Vec<u8>>::from_raw(raw) };
  assert!(slice.into_inner().is_empty());

  let mut slice = Slice::new_mut(vec![0u8; 16], 0, 16).unwrap();
  *slice.as_inner_mut() = vec![8u8; 4];
  assert_eq!(IoBufMut::buf_cap(&slice), 4);
  let (raw, head, cap) = slice.into_raw_mut();
  assert_eq!(cap, 4);
  // SAFETY: the token keeps the vector alive and `head` covers `cap` bytes.
  assert_eq!(unsafe { from_raw_parts(head, cap) }, &[8; 4]);
  // SAFETY: `raw` came from the single `into_raw_mut` call above.
  let mut slice = unsafe { Slice::<Vec<u8>>::from_raw(raw) };
  // SAFETY: the four visible bytes of the replacement are initialized.
  unsafe { slice.set_len(4) };
  assert_eq!(slice.as_init(), &[8; 4]);
}

#[test]
fn slice_survives_inner_shrink_read() {
  let mut slice = Slice::new(vec![1u8; 8], 4, 8).unwrap();
  *slice.as_inner_mut() = Vec::new();
  assert!(slice.as_init().is_empty());
  let (raw, _head, len) = slice.into_raw();
  assert_eq!(len, 0);
  // SAFETY: `raw` came from the single `into_raw` call above.
  let slice = unsafe { Slice::<Vec<u8>>::from_raw(raw) };
  assert!(slice.into_inner().is_empty());
}

#[test]
fn slice_flatten_clamps_after_as_inner_mut() {
  // Replacing the inner view by a narrower, higher-offset one must keep the
  // flattened view inside the replacement's end.
  let outer = Slice::new(vec![5u8; 16], 2, 8).unwrap();
  let mut nested = Slice::new(outer, 1, 5).unwrap();
  *nested.as_inner_mut() = Slice::new(vec![7u8; 4], 3, 4).unwrap();

  let flat = nested.flatten();
  assert_eq!((flat.start(), flat.end()), (4, 4));
  assert!(flat.start() <= flat.end());
  assert!(flat.end() <= 4);
  assert!(flat.as_init().is_empty());

  // Tokens with offsets near `u32::MAX` saturate instead of overflowing.
  let (raw, ..) = vec![0u8; 16].into_raw();
  // SAFETY: the token came from one un-restored split; the offsets only feed
  // the clamping paths of the view.
  let outer = unsafe { Slice::<Vec<u8>>::from_raw((raw, u32::MAX - 1, u32::MAX)) };
  // SAFETY: same invariant for the nested token.
  let nested = unsafe { Slice::<Slice<Vec<u8>>>::from_raw((outer.into_raw().0, 5, u32::MAX)) };
  let flat = nested.flatten();
  let limit = u32::MAX as usize;
  assert_eq!((flat.start(), flat.end()), (limit, limit));
  assert!(flat.as_init().is_empty());
}

#[test]
fn slice_mut_inner_shrink_below_start() {
  let mut slice = Slice::new_mut(vec![0u8; 16], 4, 16).unwrap();
  *slice.as_inner_mut() = Vec::with_capacity(16);
  let init_ptr = slice.as_init().as_ptr();
  let uninit_ptr = slice.as_uninit().as_mut_ptr().cast::<u8>().cast_const();
  assert_eq!(init_ptr, uninit_ptr);
  assert_eq!(IoBufMut::buf_cap(&slice), 0);
  // SAFETY: the view reaches no byte, so extending it exposes nothing.
  unsafe { slice.set_len(0) };
  assert_eq!(slice.as_init().len(), 0);
  assert_eq!(slice.as_inner().len(), 0);
  let (raw, head, cap) = slice.into_raw_mut();
  assert_eq!(cap, 0);
  assert!(!head.is_null());
  // SAFETY: `raw` came from the single `into_raw_mut` call above.
  let slice = unsafe { Slice::<Vec<u8>>::from_raw(raw) };
  assert_eq!(IoBufMut::buf_cap(&slice), 0);
  assert_eq!(slice.into_inner().capacity(), 16);

  // Truncating below the start keeps the same guarantees.
  let mut slice = Slice::new_mut(vec![0u8; 16], 4, 16).unwrap();
  slice.as_inner_mut().truncate(2);
  let init_ptr = slice.as_init().as_ptr();
  let uninit_ptr = slice.as_uninit().as_mut_ptr().cast::<u8>().cast_const();
  assert_eq!(init_ptr, uninit_ptr);
  assert_eq!(IoBufMut::buf_cap(&slice), 0);
  // SAFETY: the view starts past the truncated prefix, so nothing is exposed.
  unsafe { slice.set_len(0) };
  assert_eq!(slice.as_init().len(), 0);
  assert_eq!(slice.as_inner().len(), 2);
  let (raw, head, cap) = slice.into_raw_mut();
  assert_eq!(cap, 0);
  assert!(!head.is_null());
  // SAFETY: `raw` came from the single `into_raw_mut` call above.
  let slice = unsafe { Slice::<Vec<u8>>::from_raw(raw) };
  assert_eq!(slice.into_inner().len(), 2);
}

#[test]
fn aligned_set_len_clamp() {
  let mut buf = AlignedBuf::with_zeroed(8);
  // SAFETY: every byte of a zeroed buffer is initialized.
  unsafe { buf.set_len(usize::MAX) };
  assert_eq!(buf.len(), 8);
  assert_eq!(buf.as_slice(), &[0u8; 8][..]);
}

#[test]
fn slice_reject_span() {
  assert_eq!(
    Slice::new(vec![0u8; 4], 0, 5).unwrap_err(),
    BufError::SliceOutOfBound {
      start: 0,
      end: 5,
      limit: 4,
    }
  );
  assert_eq!(
    Slice::new(vec![0u8; 4], 3, 2).unwrap_err(),
    BufError::SliceOutOfBound {
      start: 3,
      end: 2,
      limit: 4,
    }
  );
  let over = u32::MAX as usize + 1;
  assert_eq!(
    Slice::new(vec![0u8; 4], 0, over).unwrap_err(),
    BufError::CapOverflow { cap: over }
  );

  // A mutable view may only start inside the initialized prefix.
  let buf = AlignedBuf::with_cap(16);
  assert!(matches!(
    Slice::new_mut(buf, 1, 2).unwrap_err(),
    BufError::SliceOutOfBound { .. }
  ));

  // But its end may reach into the writable tail.
  let buf = AlignedBuf::with_cap(16);
  let slice = Slice::new_mut(buf, 0, 16).unwrap();
  assert_eq!(IoBufMut::buf_cap(&slice), 16);

  // Re-slicing through the extension trait rejects an out-of-bound range.
  let err = Slice::new(vec![0u8; 4], 0, 2)
    .unwrap()
    .try_slice(1..3)
    .unwrap_err();
  assert!(matches!(err, BufError::SliceOutOfBound { .. }));
}

#[test]
fn pair_vec_read() {
  let pair = IoPair::new(vec![1u8, 2, 3], &b"xy"[..]);
  assert_eq!(IoVecBuf::vec_len(&pair), 2);
  assert_eq!(pair.total_len(), 5);

  let mut dst_li = [IoSliceRaw::EMPTY; 2];
  let (raw, written) = pair.into_raw_vec(&mut dst_li);
  assert_eq!(written, 2);
  // SAFETY: both entries point into allocations the tokens still own.
  let first = unsafe { from_raw_parts(dst_li[0].ptr, dst_li[0].len) };
  // SAFETY: same invariant for the second entry.
  let second = unsafe { from_raw_parts(dst_li[1].ptr, dst_li[1].len) };
  assert_eq!(first, &[1, 2, 3]);
  assert_eq!(second, b"xy");

  // SAFETY: `raw` came from the single `into_raw_vec` call above.
  let pair = unsafe { IoPair::<Vec<u8>, &'static [u8]>::from_raw(raw) };
  let (first, second) = pair.into_inner();
  assert_eq!(first, vec![1, 2, 3]);
  assert_eq!(second, b"xy");
}

#[test]
fn pair_vec_write() {
  let pair = IoPair::new(vec![0u8; 4], vec![1u8; 3]);
  assert_eq!(IoVecBufMut::total_cap(&pair), 7);

  let mut dst_li = [IoSliceMutRaw::EMPTY; 2];
  let (raw, written) = pair.into_raw_mut_vec(&mut dst_li);
  assert_eq!(written, 2);
  assert_eq!(dst_li[0].len, 4);
  assert_eq!(dst_li[1].len, 3);
  // SAFETY: the tokens keep both allocations alive and the first entry covers
  // its whole capacity.
  unsafe { dst_li[0].ptr.write_bytes(b'a', 4) };

  // SAFETY: `raw` came from the single `into_raw_mut_vec` call above.
  let mut pair = unsafe { <IoPair<Vec<u8>, Vec<u8>> as IoVecBufMut>::from_raw(raw) };
  // SAFETY: the first four bytes were just written and the second vector keeps
  // its three initialized bytes.
  unsafe { IoVecBufMut::set_vec_len(&mut pair, 6) };
  assert_eq!(IoVecBuf::vec_len(&pair), 2);
  assert_eq!(pair.0, vec![b'a'; 4]);
  assert_eq!(pair.1, vec![1u8; 2]);
}

#[test]
fn pair_set_len_stays_in_first() {
  let mut pair = IoPair::new(vec![0u8; 4], vec![1u8; 4]);
  // SAFETY: both vectors keep every byte initialized and only shrink.
  unsafe { IoVecBufMut::set_vec_len(&mut pair, 3) };
  assert_eq!(pair.0.len(), 3);
  assert_eq!(pair.1.len(), 0);
}

#[test]
fn pair_truncated_dst() {
  let pair = IoPair::new(vec![1u8; 2], vec![2u8; 2]);
  let (raw, written) = pair.into_raw_vec(&mut []);
  assert_eq!(written, 0);
  // SAFETY: `raw` came from the single `into_raw_vec` call above.
  let pair = unsafe { <IoPair<Vec<u8>, Vec<u8>> as IoVecBuf>::from_raw(raw) };
  assert_eq!(pair.0, vec![1u8; 2]);
  assert_eq!(pair.1, vec![2u8; 2]);

  let pair = IoPair::new(vec![1u8; 2], vec![2u8; 2]);
  let mut wide = [IoSliceRaw::EMPTY; 3];
  let (raw, written) = pair.into_raw_vec(&mut wide);
  assert_eq!(written, 2);
  assert!(wide[2].ptr.is_null());
  assert_eq!(wide[2].len, 0);
  // SAFETY: `raw` came from the single `into_raw_vec` call above.
  let pair = unsafe { <IoPair<Vec<u8>, Vec<u8>> as IoVecBuf>::from_raw(raw) };
  assert_eq!(pair.0, vec![1u8; 2]);

  let pair = IoPair::new(vec![1u8; 2], vec![2u8; 2]);
  let mut one = [IoSliceRaw::EMPTY; 1];
  let (raw, written) = pair.into_raw_vec(&mut one);
  assert_eq!(written, 1);
  assert_eq!(one[0].len, 2);
  // SAFETY: the token keeps the first allocation alive and the entry covers it.
  assert_eq!(unsafe { from_raw_parts(one[0].ptr, one[0].len) }, &[1, 1]);
  // SAFETY: `raw` came from the single `into_raw_vec` call above.
  let pair = unsafe { <IoPair<Vec<u8>, Vec<u8>> as IoVecBuf>::from_raw(raw) };
  assert_eq!(pair.1, vec![2u8; 2]);

  let pair = IoPair::new(vec![3u8; 2], vec![4u8; 2]);
  let mut none = [IoSliceMutRaw::EMPTY; 0];
  let (raw, written) = pair.into_raw_mut_vec(&mut none);
  assert_eq!(written, 0);
  // SAFETY: `raw` came from the single `into_raw_mut_vec` call above.
  let pair = unsafe { <IoPair<Vec<u8>, Vec<u8>> as IoVecBufMut>::from_raw(raw) };
  assert_eq!(pair.0, vec![3u8; 2]);
}

#[test]
fn pair_const_new_and_eq() {
  const PAIR: IoPair<u8, u8> = IoPair::new(1, 2);
  assert_eq!(PAIR.into_inner(), (1, 2));
  assert_eq!(PAIR, IoPair(1, 2));
}

/// Owner token that counts its own drops.
struct TrackRaw {
  drop_cnt: Rc<Cell<usize>>,
  data: Vec<u8>,
}

impl Drop for TrackRaw {
  fn drop(&mut self) {
    self.drop_cnt.set(self.drop_cnt.get() + 1);
  }
}

/// First pair element whose token owns the tracked allocation.
struct TrackBuf {
  raw: TrackRaw,
}

// SAFETY: the token owns the allocation its address points at, so the address
// stays valid until `from_raw` rebuilds the buffer.
unsafe impl IoBuf for TrackBuf {
  type Raw = TrackRaw;

  fn as_init(&self) -> &[u8] {
    &self.raw.data
  }

  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    let head = self.raw.data.as_ptr();
    let len = self.raw.data.len();
    (self.raw, head, len)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    Self { raw }
  }
}

/// Second pair element whose split always panics.
struct PanicBuf;

// SAFETY: `into_raw` panics before yielding any pointer or token.
unsafe impl IoBuf for PanicBuf {
  type Raw = ();

  fn as_init(&self) -> &[u8] {
    &[]
  }

  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    panic!("second split panics");
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  unsafe fn from_raw(_raw: Self::Raw) -> Self {
    Self
  }
}

#[test]
fn pair_guard_unwind_no_double_free() {
  let drop_cnt = Rc::new(Cell::new(0));
  let first = TrackBuf {
    raw: TrackRaw {
      drop_cnt: Rc::clone(&drop_cnt),
      data: vec![1, 2, 3],
    },
  };
  let pair = IoPair::new(first, PanicBuf);
  let mut dst_li = [IoSliceRaw::EMPTY; 2];
  let caught = catch_unwind(AssertUnwindSafe(|| {
    let _ = pair.into_raw_vec(&mut dst_li);
  }));
  assert!(caught.is_err());
  assert_eq!(drop_cnt.get(), 1);
}

#[cfg(feature = "bytes")]
mod byte_adapter {
  use std::slice::from_raw_parts;

  use bytes::{Bytes, BytesMut};
  use hio_buf::{ByteBuf, ByteBufMut};
  use hio_trait::{IoBuf, IoBufMut, SetLen};

  #[test]
  fn byte_buf_roundtrip() {
    let raw_src = Bytes::from_static(b"hello bytes");
    let buf = ByteBuf::new(raw_src.clone());
    assert_eq!(&buf[..], b"hello bytes");
    assert_eq!(buf.as_inner(), &raw_src);

    let (raw, head, len) = buf.into_raw();
    assert_eq!(len, 11);
    // SAFETY: the token keeps the shared allocation alive and `head` is valid
    // for `len` readable bytes.
    assert_eq!(unsafe { from_raw_parts(head, len) }, b"hello bytes");
    // SAFETY: `raw` came from the single `into_raw` call above.
    let buf = unsafe { ByteBuf::from_raw(raw) };
    assert_eq!(&buf[..], b"hello bytes");
    let back: Bytes = buf.into();
    assert_eq!(back, raw_src);
  }

  #[test]
  fn byte_buf_empty_roundtrip() {
    let buf = ByteBuf::default();
    assert!(buf.is_empty());
    let (raw, head, len) = buf.into_raw();
    assert_eq!(len, 0);
    // SAFETY: a zero-length read from the token's pointer is always valid.
    assert!(unsafe { from_raw_parts(head, len) }.is_empty());
    // SAFETY: `raw` came from the single `into_raw` call above.
    let buf = unsafe { ByteBuf::from_raw(raw) };
    assert_eq!(buf.as_inner(), &Bytes::new());
  }

  #[test]
  fn byte_buf_mut_full_capacity() {
    let mut buf = ByteBufMut::with_cap(16);
    assert_eq!(IoBuf::buf_len(&buf), 0);
    assert_eq!(IoBufMut::buf_cap(&buf), 16);
    assert_eq!(buf.as_uninit().len(), 16);

    let (raw, head, cap) = buf.into_raw_mut();
    assert_eq!(cap, 16);
    // SAFETY: the token keeps the allocation alive and `head` covers `cap`
    // writable bytes.
    unsafe { head.write_bytes(b'q', 16) };
    // SAFETY: `raw` came from the single `into_raw_mut` call above.
    let mut buf = unsafe { ByteBufMut::from_raw(raw) };
    // SAFETY: all sixteen bytes were just initialized.
    unsafe { buf.set_len(16) };
    assert_eq!(&buf[..], &[b'q'; 16][..]);
  }

  #[test]
  fn byte_buf_mut_spare_tail() {
    let mut inner = BytesMut::with_capacity(16);
    inner.extend_from_slice(b"prefix");
    let mut buf = ByteBufMut::new(inner);

    let len = IoBuf::buf_len(&buf);
    let cap = IoBufMut::buf_cap(&buf);
    assert_eq!(len, 6);
    assert!(cap >= 16);
    assert_eq!(buf.as_uninit().len(), cap);
    for slot in &mut buf.as_uninit()[len..] {
      slot.write(b'.');
    }
    assert_eq!(&buf[..], b"prefix");

    let (raw, head, raw_cap) = buf.into_raw_mut();
    assert_eq!(raw_cap, cap);
    // SAFETY: the token keeps the allocation alive and `head` covers `raw_cap`
    // writable bytes.
    unsafe { head.add(len).write_bytes(b'!', raw_cap - len) };
    // SAFETY: `raw` came from the single `into_raw_mut` call above.
    let mut buf = unsafe { ByteBufMut::from_raw(raw) };
    // SAFETY: the tail was just initialized and the prefix stayed initialized.
    unsafe { buf.set_len(raw_cap) };
    assert_eq!(&buf[..len], b"prefix");
    assert!(buf[len..].iter().all(|&byte| byte == b'!'));
  }

  #[test]
  fn byte_buf_mut_full_len_and_split_to_overwrite() {
    // A buffer whose visible length already equals its capacity.
    let buf = ByteBufMut::new(BytesMut::from(&b"hello"[..]));
    let len = IoBuf::buf_len(&buf);
    let cap = IoBufMut::buf_cap(&buf);
    assert_eq!(len, 5);
    assert_eq!(cap, len);
    let (raw, head, raw_cap) = buf.into_raw_mut();
    assert_eq!(raw_cap, cap);
    // SAFETY: the token keeps the allocation alive and `head` covers `raw_cap`
    // writable bytes over the whole `0..cap` range.
    unsafe { head.write_bytes(b'x', raw_cap) };
    // SAFETY: `raw` came from the single `into_raw_mut` call above.
    let mut buf = unsafe { ByteBufMut::from_raw(raw) };
    // SAFETY: every byte of the capacity was just initialized.
    unsafe { buf.set_len(raw_cap) };
    assert_eq!(IoBuf::buf_len(&buf), raw_cap);
    assert!(buf.iter().all(|&byte| byte == b'x'));

    // An offset handle from `split_off` is overwritten across its whole
    // capacity without disturbing the owner's prefix.
    let mut owner = BytesMut::from(&b"hello world"[..]);
    let tail = owner.split_off(6);
    let buf = ByteBufMut::new(tail);
    let cap = IoBufMut::buf_cap(&buf);
    assert_eq!(IoBuf::buf_len(&buf), cap);
    let (raw, head, raw_cap) = buf.into_raw_mut();
    assert_eq!(raw_cap, cap);
    // SAFETY: `head` covers the whole capacity of the offset handle.
    unsafe { head.write_bytes(b'z', raw_cap) };
    // SAFETY: `raw` came from the single `into_raw_mut` call above.
    let mut buf = unsafe { ByteBufMut::from_raw(raw) };
    // SAFETY: every byte of the capacity was just initialized.
    unsafe { buf.set_len(raw_cap) };
    assert_eq!(&buf[..], b"zzzzz");
    assert_eq!(&owner[..], b"hello ");
  }

  #[test]
  fn byte_buf_mut_freeze() {
    let mut buf = ByteBufMut::new(BytesMut::from(&b"frozen"[..]));
    assert_eq!(&buf[..], b"frozen");
    buf.as_mut()[0] = b'F';
    let frozen = buf.freeze();
    assert_eq!(&frozen[..], b"Frozen");
    let raw_src: Bytes = frozen.into_inner();
    assert_eq!(&raw_src[..], b"Frozen");
    let back = ByteBufMut::from(BytesMut::from(&raw_src[..]));
    assert_eq!(&back[..], b"Frozen");
    let inner: BytesMut = back.into();
    assert_eq!(&inner[..], b"Frozen");
  }

  #[test]
  fn byte_buf_mut_default() {
    let mut buf = ByteBufMut::default();
    assert_eq!(IoBufMut::buf_cap(&buf), 0);
    assert!(buf.as_uninit().is_empty());

    let (raw, head, cap) = buf.into_raw_mut();
    assert_eq!(cap, 0);
    assert!(!head.is_null());
    // SAFETY: `raw` came from the single `into_raw_mut` call above.
    let buf = unsafe { ByteBufMut::from_raw(raw) };
    assert_eq!(IoBufMut::buf_cap(&buf), 0);
  }
}
