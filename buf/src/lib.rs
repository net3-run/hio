#![cfg_attr(not(feature = "std"), no_std)]
//! Buffer base for hio: raw and aligned storage, compact slices, non-atomic
//! local owners, a page-aligned arena pool and the stream combinator built on
//! top of them.
//!
//! Every buffer type implements the ownership contract of
//! [`hio_trait::IoBuf`] and [`hio_trait::IoBufMut`] without leaving a `Unique`
//! behind while the kernel owns the bytes. [`AlignedBuf`] adds 4KB alignment
//! for direct I/O, [`Slice`] views a sub-range with `u32` offsets and no second
//! allocation, and [`IoPair`] hands two buffers to one system call.
//! [`LocalBufMut`] and [`PooledBuf`] count their owners without an atomic
//! instruction, and [`ReadRentExt`], [`WriteRentExt`], [`copy_managed`] and
//! [`copy_managed_pooled`] turn the rental traits into zero-boxing loops.
//!
//! [`PageArena`] is the raw mapping a storage-engine frame pool can carve: it
//! stays resident-free until touched and is not itself an `IoBuf`.
//!
//! [`page_byte`] reports the process base page and [`io_align`] the alignment a
//! direct transfer needs, while [`page_round_up`] and [`page_round_down`] keep a
//! reclaim span on whole base pages; [`ALIGN_4K`] remains only the minimum
//! direct-I/O alignment and is not the page size of every host.

extern crate alloc;

#[cfg(test)]
extern crate std;

mod aligned;
mod arena;
mod comb;
mod error;
mod local;
mod managed;
mod pool;
mod raw;
mod slice;
mod sys;

pub use aligned::{ALIGN_4K, AlignedBuf};
pub use arena::PageArena;
pub use comb::{
  ReadAtRentExt, ReadRentExt, WriteAtRentExt, WriteRentExt, copy_managed, copy_managed_pooled,
};
pub use error::BufError;
pub use local::{LocalBuf, LocalBufMut};
pub use managed::{ManagedBuf, ManagedBufPool};
pub use pool::{BufPool, CLASS_CNT, PoolCfg, PooledBuf, SizeClass};
pub use raw::IoPair;
#[cfg(feature = "bytes")]
pub use raw::{ByteBuf, ByteBufMut};
pub use slice::{IoBufExt, IoBufMutExt, Slice};

/// Base page size the kernel maps, protects and reclaims whole spans with.
///
/// The answer is read once per process from the operating system (`sysconf`
/// on Unix) and is therefore the only reliable granularity for a `mmap` length,
/// an `madvise` span or a `F_NOCACHE` transfer on a host whose base page is not
/// 4 KB. Bare-metal and Windows builds report [`ALIGN_4K`].
///
/// [`ALIGN_4K`] remains the minimum direct-I/O alignment and may be smaller
/// than this page (16 KiB on Apple silicon, 64 KiB on some arm64 Linux). Use
/// [`io_align`] when a direct transfer needs both.
#[inline]
pub fn page_byte() -> usize {
  sys::page_byte()
}

/// Alignment granularity of a direct or descriptor-level unbuffered transfer.
///
/// This is the larger of [`ALIGN_4K`] and [`page_byte`], so an `O_DIRECT`
/// request, a Darwin `F_NOCACHE` offset or a buffer backing one covers whole
/// base pages even on a 16 KiB or 64 KiB page host.
#[inline]
pub fn io_align() -> usize {
  sys::io_align_with(page_byte())
}

/// Rounds `len` up to the next whole [`page_byte`].
///
/// The result saturates at `usize::MAX` when the rounded length is not
/// representable; a caller that allocates still rejects such a capacity.
#[inline]
pub fn page_round_up(len: usize) -> usize {
  sys::round_up_with(len, page_byte())
}

/// Rounds `len` down to the previous whole [`page_byte`].
#[inline]
pub fn page_round_down(len: usize) -> usize {
  sys::round_down_with(len, page_byte())
}
