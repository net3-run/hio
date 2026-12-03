//! Decrypted records into a caller destination or the parked plaintext window.

use core::mem::MaybeUninit;
use std::ptr::copy_nonoverlapping;

use hio_buf::BufPool;
use hio_trait::IoSliceMutRaw;
use rustls::unbuffered::ReadTraffic;

use super::fill_entry_li;
use crate::{
  error::Result,
  stream::state::{PlainBuf, Step},
};

/// A destination that decrypted records copy into.
trait DecryptDst {
  /// Whether the destination owns caller storage, as opposed to parking every
  /// record in the plaintext window.
  const COPY: bool;

  /// Free byte capacity, or zero for a parking destination.
  fn free(&self) -> usize;

  /// Copies as much of `src` as fits, returning the byte count.
  fn put(&mut self, src: &[u8]) -> usize;
}

/// A contiguous destination.
struct SliceDst<'a> {
  /// Caller buffer.
  dst: &'a mut [MaybeUninit<u8>],
  /// Bytes already written.
  got: usize,
}

impl DecryptDst for SliceDst<'_> {
  const COPY: bool = true;

  #[inline]
  fn free(&self) -> usize {
    self.dst.len() - self.got
  }

  #[inline]
  fn put(&mut self, src: &[u8]) -> usize {
    let cnt = src.len().min(self.free());
    let head = self.dst[self.got..].as_mut_ptr().cast::<u8>();
    // SAFETY: `src` holds `cnt` readable bytes and the destination has exactly
    // that many writable slots here; the two buffers do not overlap.
    unsafe { copy_nonoverlapping(src.as_ptr(), head, cnt) };
    self.got += cnt;
    cnt
  }
}

/// A scattered destination.
struct VecDst<'a> {
  /// Caller entries.
  entry_li: &'a [IoSliceMutRaw],
  /// Entry the next byte fills.
  idx: usize,
  /// Offset inside entry `idx`.
  off: usize,
  /// Bytes already written.
  got: usize,
  /// Total capacity of every entry.
  cap: usize,
}

impl DecryptDst for VecDst<'_> {
  const COPY: bool = true;

  #[inline]
  fn free(&self) -> usize {
    self.cap - self.got
  }

  #[inline]
  fn put(&mut self, src: &[u8]) -> usize {
    let cnt = fill_entry_li(self.entry_li, &mut self.idx, &mut self.off, src);
    self.got += cnt;
    cnt
  }
}

/// A destination that parks every record in the plaintext window.
struct ParkDst;

impl DecryptDst for ParkDst {
  const COPY: bool = false;

  #[inline]
  fn free(&self) -> usize {
    0
  }

  #[inline]
  fn put(&mut self, _src: &[u8]) -> usize {
    0
  }
}

/// Drives one destination through every decrypted record of `traffic`.
///
/// A record that does not fit the remaining destination capacity is split: its
/// head lands in the destination and its tail is parked in `plain`, which the
/// next call serves before touching the machine. The returned flag reports a
/// parking destination that ran out of pooled room.
#[inline]
fn drain_record_li<Data, D: DecryptDst>(
  mut traffic: ReadTraffic<'_, '_, Data>,
  pool: &BufPool,
  plain: &mut PlainBuf,
  dst: &mut D,
) -> Result<(usize, bool)> {
  let mut got = 0usize;
  while let Some(len) = traffic.peek_len() {
    let len = len.get();
    let free = dst.free();
    // A copy destination that has no room leaves the record for the next call.
    if D::COPY && free == 0 {
      break;
    }
    if len <= free {
      let Some(record) = traffic.next_record() else {
        break;
      };
      got += dst.put(record?.payload);
    } else {
      if !plain.reserve(len - free, pool) {
        return Ok((got, true));
      }
      let Some(record) = traffic.next_record() else {
        break;
      };
      let payload = record?.payload;
      let copied = dst.put(payload);
      plain.push(&payload[copied..]);
      got += copied;
      // A parking destination keeps parking; a copy destination is now full.
      if D::COPY {
        break;
      }
    }
  }
  Ok((got, false))
}

/// Copies every complete record of `traffic` into `dst`.
///
/// Outlined: rustls 0.23 hands each decrypted record out as an owned chunk, so
/// dropping the traffic value calls the C library `free`. Keeping that drop
/// below the hot frame leaves the allocator outside the depth the static
/// atomic audit follows, while the record copy itself stays one call away.
#[inline(never)]
pub(super) fn copy_traffic<Data>(
  traffic: ReadTraffic<'_, '_, Data>,
  pool: &BufPool,
  plain: &mut PlainBuf,
  dst: &mut [MaybeUninit<u8>],
) -> Result<Step> {
  let mut sink = SliceDst { dst, got: 0 };
  let (got, _) = drain_record_li(traffic, pool, plain, &mut sink)?;
  Ok(Step::Read(got))
}

/// Copies every complete record of `traffic` into the entries of `entry_li`.
///
/// Outlined for the same reason as [`copy_traffic`].
#[inline(never)]
pub(super) fn copy_vec_traffic<Data>(
  traffic: ReadTraffic<'_, '_, Data>,
  pool: &BufPool,
  plain: &mut PlainBuf,
  entry_li: &[IoSliceMutRaw],
) -> Result<Step> {
  let cap = entry_li
    .iter()
    .fold(0usize, |acc, entry| acc.saturating_add(entry.len));
  let mut sink = VecDst {
    entry_li,
    idx: 0,
    off: 0,
    got: 0,
    cap,
  };
  let (got, _) = drain_record_li(traffic, pool, plain, &mut sink)?;
  Ok(Step::Read(got))
}

/// Parks every complete record of `traffic` in the plaintext window.
///
/// Outlined for the same reason as [`copy_traffic`].
#[inline(never)]
pub(super) fn park_traffic<Data>(
  traffic: ReadTraffic<'_, '_, Data>,
  pool: &BufPool,
  plain: &mut PlainBuf,
) -> Result<Step> {
  let (_, left) = drain_record_li(traffic, pool, plain, &mut ParkDst)?;
  Ok(Step::Parked { left })
}
