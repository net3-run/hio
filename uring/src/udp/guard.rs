//! from the managed pool's provided buffer ring, and every completion is parsed
//! into a pooled payload with its source address and ancillary metadata. A
//! kernel that rejects the form retires it for the whole loop, and every managed
//! receive then runs the single-shot `recvmsg` entry instead. That managed
//! shape lives in a focused submodule beside this file.

use std::{
  cell::RefCell,
  mem::{size_of, take, zeroed},
  net::SocketAddr,
  ptr::null_mut,
};

use hio_posix::{
  net::SockAddrBuf,
  net_ext::{BATCH_MAX, CTRL_WORD_CNT},
};
use hio_slab::RawGuard;
use hio_trait::{IoSliceMutRaw, IoSliceRaw, UdpBatch, UdpBatchMut, UdpPktMeta};

use super::*;
use crate::cancel::BoxRawGuard;

/// Owning guard that restores a decomposed send batch when it is orphaned.
/// Restore callback of one un-restored send batch token.
type BatchRestore<B> = fn(<B as UdpBatch>::Raw);

pub(super) struct BatchRawGuard<B: UdpBatch>(RawGuard<<B as UdpBatch>::Raw, BatchRestore<B>>);

impl<B: UdpBatch> BatchRawGuard<B> {
  /// Wraps one un-restored token produced by `UdpBatch::into_raw_batch`.
  #[inline]
  pub(super) fn new(raw: B::Raw) -> Self {
    Self(RawGuard::new(raw, drop_batch_raw::<B>))
  }

  /// Rebuilds the batch without running the drop guard.
  ///
  /// # Safety
  ///
  /// The inner token must come from one `into_raw_batch` call that has not been
  /// restored yet.
  #[inline]
  pub(super) unsafe fn into_batch(self) -> B {
    // SAFETY: forwarded from this method's contract.
    unsafe { B::from_raw_batch(self.0.disarm()) }
  }
}

/// Rebuilds and drops one un-restored send batch token.
fn drop_batch_raw<B: UdpBatch>(raw: B::Raw) {
  // SAFETY: the guard restores a token from one un-restored split call.
  drop(unsafe { B::from_raw_batch(raw) });
}

/// Owning guard that restores a decomposed receive batch when it is orphaned.
/// Restore callback of one un-restored receive batch token.
type BatchMutRestore<B> = fn(<B as UdpBatchMut>::Raw);

pub(super) struct BatchMutRawGuard<B: UdpBatchMut>(
  RawGuard<<B as UdpBatchMut>::Raw, BatchMutRestore<B>>,
);

impl<B: UdpBatchMut> BatchMutRawGuard<B> {
  /// Wraps one un-restored token produced by `UdpBatchMut::into_raw_mut_batch`.
  #[inline]
  pub(super) fn new(raw: B::Raw) -> Self {
    Self(RawGuard::new(raw, drop_batch_mut_raw::<B>))
  }

  /// Rebuilds the batch without running the drop guard.
  ///
  /// # Safety
  ///
  /// The inner token must come from one `into_raw_mut_batch` call that has not
  /// been restored yet.
  #[inline]
  pub(super) unsafe fn into_batch(self) -> B {
    // SAFETY: forwarded from this method's contract.
    unsafe { B::from_raw_mut_batch(self.0.disarm()) }
  }
}

/// Rebuilds and drops one un-restored receive batch token.
fn drop_batch_mut_raw<B: UdpBatchMut>(raw: B::Raw) {
  // SAFETY: the guard restores a token from one un-restored split call.
  drop(unsafe { B::from_raw_mut_batch(raw) });
}

/// Kernel-visible metadata of one in-flight datagram message.
///
/// The kernel keeps pointers into this value until its completion lands, so a
/// pooled slot hands out an address that never moves and is reused afterwards
/// instead of allocating one box per datagram.
pub(super) struct MsgSlot {
  /// Header the kernel reads and updates.
  pub(super) msg: libc::msghdr,
  /// Source address of a receive or destination address of a send.
  pub(super) addr: SockAddrBuf,
  /// Ancillary data of a coalesced send or a coalesced receive.
  pub(super) ctrl: [u64; CTRL_WORD_CNT],
  /// Single entry the header points at.
  pub(super) iov: libc::iovec,
}

impl MsgSlot {
  /// Empty slot whose fields every submission overwrites.
  pub(super) fn new() -> Self {
    Self {
      // SAFETY: `msghdr` and `iovec` are plain C structures that are valid when
      // zeroed, and every field the kernel reads is assigned by the submission.
      msg: unsafe { zeroed() },
      addr: SockAddrBuf::empty(),
      ctrl: [0; CTRL_WORD_CNT],
      // SAFETY: forwarded from the note above.
      iov: unsafe { zeroed() },
    }
  }

  /// Clears the kernel-visible state a finished datagram may leave behind.
  ///
  /// Only the header pointer and length fields plus the offered address length
  /// are rewritten; the payload, address storage and control words are either
  /// overwritten by the next submission or bounded by the fields cleared here,
  /// so returning a slot costs a handful of stores instead of zeroing the whole
  /// value.
  #[inline]
  fn reset(&mut self) {
    self.msg.msg_name = null_mut();
    self.msg.msg_namelen = 0;
    self.msg.msg_iov = null_mut();
    self.msg.msg_iovlen = 0;
    self.msg.msg_control = null_mut();
    self.msg.msg_controllen = 0;
    self.msg.msg_flags = 0;
    self.iov.iov_base = null_mut();
    self.iov.iov_len = 0;
    // A receive offers the whole storage again; keeping the short length the
    // kernel reported for a previous datagram would truncate a later address.
    self.addr.set_len(size_of::<libc::sockaddr_storage>() as _);
  }
}

/// Idle message slots one core keeps for its next datagrams.
const MSG_SLOT_KEEP: usize = 16;

/// Slots allocated together on a core's first datagram.
const MSG_SLOT_SEED: usize = 4;

thread_local! {
  /// Idle message slots of this core, reused by every datagram operation.
  static MSG_SLOT_LI: RefCell<Vec<BoxRawGuard<MsgSlot>>> = RefCell::new(
    (0..MSG_SLOT_SEED)
      .map(|_| BoxRawGuard::new(MsgSlot::new()))
      .collect(),
  );
}

/// Owns one pooled message slot and returns it to this core afterwards.
///
/// The slot is held through a raw pointer, so moving this guard into an
/// operation token never retags the allocation the kernel still writes into.
pub(super) struct MsgSlotGuard(Option<BoxRawGuard<MsgSlot>>);

impl MsgSlotGuard {
  /// Takes an idle slot, allocating one only when every slot is in flight.
  pub(super) fn new() -> Self {
    let slot = MSG_SLOT_LI
      .try_with(|li| li.borrow_mut().pop())
      .ok()
      .flatten()
      .unwrap_or_else(|| BoxRawGuard::new(MsgSlot::new()));
    Self(Some(slot))
  }

  /// Writable address of the slot, which stays fixed while the guard lives.
  #[inline]
  pub(super) fn as_mut_ptr(&mut self) -> *mut MsgSlot {
    let Some(slot) = self.0.as_ref() else {
      unreachable!("{}", TXT_SLOT_GUARD);
    };
    slot.as_mut_ptr()
  }

  /// Read-only address of the slot, which stays fixed while the guard lives.
  #[inline]
  pub(super) fn as_ptr(&self) -> *const MsgSlot {
    let Some(slot) = self.0.as_ref() else {
      unreachable!("{}", TXT_SLOT_GUARD);
    };
    slot.as_ptr()
  }
}

impl Drop for MsgSlotGuard {
  fn drop(&mut self) {
    let Some(slot) = self.0.take() else {
      return;
    };
    // Clear the header pointers and the offered address length so no address of
    // the finished request survives into the next one. Writing through the raw
    // pointer reuses the slot in place, so no reference to it is created and the
    // payload buffers are not rewritten.
    // SAFETY: this guard is the only handle to the slot, and the completion that
    // last named it has landed, so the kernel no longer reads it.
    unsafe { (*slot.as_mut_ptr()).reset() };
    // A core in teardown may already have released its thread-local state; the
    // slot then drops with the closure instead of returning to the pool.
    let _ = MSG_SLOT_LI.try_with(|li| {
      let mut idle_li = li.borrow_mut();
      if idle_li.len() < MSG_SLOT_KEEP {
        idle_li.push(slot);
      }
    });
  }
}

/// Idle batch table pairs one core keeps for its next batched transfers.
const BATCH_TABLE_KEEP: usize = 2;

/// Owns the pooled table of one batched receive and returns it afterwards.
///
/// The slice table carries raw payload pointers and the meta table the
/// per-datagram results, so both are cleared before they return to the core's
/// pool and no stale pointer survives into the next request. Steady-state
/// batches therefore allocate nothing, exactly like the pooled message slots.
pub(super) struct BatchRecvTable {
  /// Payload slots the decomposition fills.
  pub(super) slice_li: Vec<IoSliceMutRaw>,
  /// Per-datagram metadata the receive fills.
  pub(super) meta_li: Vec<UdpPktMeta>,
}

impl BatchRecvTable {
  /// Takes an idle pair and stages `want` empty slots in each table.
  pub(super) fn new(want: usize) -> Self {
    let pooled = BATCH_RECV_TABLE_LI
      .try_with(|li| li.borrow_mut().pop())
      .ok()
      .flatten();
    let mut this = match pooled {
      Some((slice_li, meta_li)) => Self { slice_li, meta_li },
      None => Self {
        slice_li: Vec::with_capacity(BATCH_MAX),
        meta_li: Vec::with_capacity(BATCH_MAX),
      },
    };
    this.slice_li.clear();
    this.slice_li.resize_with(want, || IoSliceMutRaw::EMPTY);
    this.meta_li.clear();
    this.meta_li.resize_with(want, || META_ZERO);
    this
  }
}

impl Drop for BatchRecvTable {
  fn drop(&mut self) {
    let mut slice_li = take(&mut self.slice_li);
    let mut meta_li = take(&mut self.meta_li);
    // Stale raw pointers never survive into a later request.
    slice_li.clear();
    meta_li.clear();
    // A core in teardown may already have released its thread-local state; the
    // table then drop with this guard instead of returning to the pool.
    let _ = BATCH_RECV_TABLE_LI.try_with(|li| {
      let mut idle_li = li.borrow_mut();
      if idle_li.len() < BATCH_TABLE_KEEP {
        idle_li.push((slice_li, meta_li));
      }
    });
  }
}

/// Owns the pooled table of one batched send and returns it afterwards.
pub(super) struct BatchSendTable {
  /// Payload slots the decomposition fills.
  pub(super) slice_li: Vec<IoSliceRaw>,
  /// Destination address of every datagram.
  pub(super) addr_li: Vec<SocketAddr>,
}

impl BatchSendTable {
  /// Takes an idle pair and stages `want` empty slots in each table.
  pub(super) fn new(want: usize) -> Self {
    let pooled = BATCH_SEND_TABLE_LI
      .try_with(|li| li.borrow_mut().pop())
      .ok()
      .flatten();
    let mut this = match pooled {
      Some((slice_li, addr_li)) => Self { slice_li, addr_li },
      None => Self {
        slice_li: Vec::with_capacity(BATCH_MAX),
        addr_li: Vec::with_capacity(BATCH_MAX),
      },
    };
    this.slice_li.clear();
    this.slice_li.resize_with(want, || IoSliceRaw::EMPTY);
    this.addr_li.clear();
    this.addr_li.resize_with(want, || META_ZERO.addr);
    this
  }
}

impl Drop for BatchSendTable {
  fn drop(&mut self) {
    let mut slice_li = take(&mut self.slice_li);
    let mut addr_li = take(&mut self.addr_li);
    // Stale payload pointers never survive into a later request.
    slice_li.clear();
    addr_li.clear();
    let _ = BATCH_SEND_TABLE_LI.try_with(|li| {
      let mut idle_li = li.borrow_mut();
      if idle_li.len() < BATCH_TABLE_KEEP {
        idle_li.push((slice_li, addr_li));
      }
    });
  }
}

/// Idle receive-side batch slice and packet-metadata table.
type RecvBatchTable = (Vec<IoSliceMutRaw>, Vec<UdpPktMeta>);
/// Idle send-side batch slice and peer-address table.
type SendBatchTable = (Vec<IoSliceRaw>, Vec<SocketAddr>);

thread_local! {
  /// Idle receive-side batch table of this core, reused by every batch.
  static BATCH_RECV_TABLE_LI: RefCell<Vec<RecvBatchTable>> =
    const { RefCell::new(Vec::new()) };
  /// Idle send-side batch table of this core, reused by every batch.
  static BATCH_SEND_TABLE_LI: RefCell<Vec<SendBatchTable>> =
    const { RefCell::new(Vec::new()) };
}
