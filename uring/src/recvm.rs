#![cfg(all(target_os = "linux", feature = "tcp"))]

//! Multishot managed receives over a provided buffer ring.
//!
//! `IORING_RECV_MULTISHOT` submits one receive entry per connection and keeps it
//! armed while the kernel selects blocks from the pool's provided buffer ring,
//! so a sustained stream no longer pays one submission per read. Every
//! completion either carries a selected block (`IORING_CQE_F_BUFFER` + buffer
//! id) or reports that the entry ended.
//!
//! The entry lives in the driver instead of inside one future: it survives a
//! dropped caller, queues the blocks it already received and parks fresh
//! callers on its own waker list. A kernel without the multishot form retires
//! the entry once, and a full queue pauses it with an explicit cancel, exactly
//! like the multishot accept pump.

use std::{cell::RefCell, collections::VecDeque, io, mem::take, rc::Rc, task::Waker};

use hio_slab::{GenSlab, ReadyKey, Slab};
use hio_trait::{IoError, IoResult, text::TXT_POOL_EMPTY};
use libc::{EINVAL, ENOBUFS, EOPNOTSUPP};

use crate::{
  bufring::PbufRing,
  multishot::{
    DropState, MultiShotEntry, MultiShotPump, MultiShotWait, close_state, drop_entries, open_entry,
    pump_entries, resolve_entries,
  },
  net::{SharedFd, UringManagedBuf},
  uring::{
    DriverInner, MULTI_READY_MAX,
    abi::{
      Cqe, IORING_CQE_BUFFER_SHIFT, IORING_CQE_F_BUF_MORE, IORING_CQE_F_BUFFER, IORING_CQE_F_MORE,
      Sqe,
    },
    inner::FdEntry,
  },
  waiter::{MultiWaker, defer_parked_recv_drop, release_parked},
  wake::UDATA_LINK_BASE,
};

/// First completion identifier a multishot receive entry may carry.
///
/// A generated slot key packs a 31-bit generation above bit 32, so setting the
/// top bit keeps every receive identifier above the slot, accept and linked
/// deadline ranges and makes the dispatch a single range test.
pub(crate) const UDATA_RECV_BASE: u64 = 1 << 63;

/// First completion identifier a multishot `recvmsg` entry may carry.
///
/// A stream-receive identifier packs its generation below bit 62, so the top
/// quarter of the identifier space stays free for the datagram pump of
/// `crate::udp`, which keeps the two multishot dispatches one range test apart.
pub(crate) const UDATA_RECVMSG_BASE: u64 = UDATA_RECV_BASE | UDATA_LINK_BASE;

/// Highest completion identifier a multishot receive entry may carry.
///
/// The `recvmsg` range starts at [`UDATA_RECVMSG_BASE`], so this range ends one
/// below it; a generated key packs its generation below bit 62, so no stream
/// receive identifier can ever reach the end.
pub(crate) const UDATA_RECV_MAX: u64 = UDATA_RECVMSG_BASE - 1;

/// Highest completion identifier a multishot `recvmsg` entry may carry.
///
/// A datagram identifier packs its slot key below bit 62, so the top quarter of
/// the identifier space is exactly the `recvmsg` range; the generation cap
/// pinned beside [`UDATA_LINK_BASE`] keeps a generated key from ever leaving
/// it.
#[cfg(all(feature = "udp", feature = "tcp"))]
pub(crate) const UDATA_RECVMSG_MAX: u64 = u64::MAX;

const _: () = assert!(UDATA_RECV_MAX < UDATA_RECVMSG_BASE);
const _: () = assert!((UDATA_RECV_BASE | UDATA_LINK_BASE) == 0xC000_0000_0000_0000);

/// Message returned when a completion selected a block the ring cannot hand out.
pub(crate) const TXT_RECV_BUF: &str = "the kernel selected an unknown provided buffer";

/// Packs one slot key into the receive identifier range.
#[inline]
pub(crate) fn recv_udata(key: ReadyKey) -> u64 {
  UDATA_RECV_BASE | key.encode()
}

/// Unpacks a receive identifier written by [`recv_udata`].
#[inline]
fn recv_key(user_data: u64) -> ReadyKey {
  ReadyKey::decode(user_data & !UDATA_RECV_BASE)
}

/// One decoded completion of a multishot receive.
///
/// The two flags this backend inspects are split out so the bit layout is
/// covered by a unit test instead of only by a live kernel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RecvCqe {
  /// Whether the entry stays armed after this completion.
  pub(crate) more: bool,
  /// Whether the selected block was only partially consumed and keeps serving
  /// later completions.
  pub(crate) buf_more: bool,
  /// Block the kernel selected, when it selected one.
  pub(crate) bid: Option<u16>,
}

/// Decodes the flags of one multishot receive completion.
#[inline]
pub(crate) fn decode_cqe(flag: u32) -> RecvCqe {
  RecvCqe {
    more: flag & IORING_CQE_F_MORE != 0,
    buf_more: flag & IORING_CQE_F_BUF_MORE != 0,
    bid: (flag & IORING_CQE_F_BUFFER != 0).then_some((flag >> IORING_CQE_BUFFER_SHIFT) as u16),
  }
}

/// What one managed receive produced.
pub(crate) enum RecvItem {
  /// The kernel wrote into a block the ring handed out.
  Buf(UringManagedBuf),
  /// The peer closed its half of the stream.
  Eof,
  /// The ring ran out of published blocks; the caller may refill and retry.
  Enobufs,
  /// This kernel cannot select a block for this connection.
  Unsupported,
  /// Any other terminal failure.
  Err(IoError),
}

/// One multishot receive entry owned by a connection and pool.
pub(crate) struct MultiRecv {
  /// Connected descriptor, kept open while the entry is armed.
  ///
  /// A close detaches it, so the entry never keeps a closed connection alive.
  fd: Option<SharedFd>,
  /// Fixed-table index of the connection, when it owns one.
  fixed_idx: Option<u32>,
  /// Ring the selected blocks come from.
  pbuf: Rc<PbufRing>,
  /// Blocks and terminal outcomes no caller has taken yet.
  ready_li: VecDeque<RecvItem>,
  /// Callers parked for the next outcome.
  pub(crate) waker: MultiWaker,
  /// Whether the multishot entry is currently in the ring.
  ///
  /// This stays true until the kernel reports the entry's last completion, so
  /// teardown never unregisters the provided buffer ring under a live entry.
  armed: bool,
  /// Whether the kernel rejected the multishot form for this connection.
  retired: bool,
  /// Whether the entry is waiting for the completion of our own cancel.
  cancelling: bool,
  /// Whether the connection closed and the entry waits for its last completion.
  closing: bool,
  /// Whether the entry paused after `-ENOBUFS` until a caller asks again.
  paused: bool,
  /// Whether the stream reached its end, so no further entry is needed.
  eof: bool,
  /// Raw OS error that ended this connection, reported by later polls.
  ///
  /// A per-socket failure says nothing about the multishot form other sockets
  /// use, so it never retires the form for the whole loop.
  terminal: Option<i32>,
}

impl MultiRecv {
  /// Whether the entry is still armed in the kernel.
  #[inline]
  pub(crate) fn is_armed(&self) -> bool {
    self.armed
  }

  /// Whether the entry still needs an arm entry in the ring.
  #[inline]
  fn wants_arm(&self) -> bool {
    self.fd.is_some()
      && !self.armed
      && !self.retired
      && !self.cancelling
      && !self.closing
      && !self.paused
      && !self.eof
      && self.terminal.is_none()
      && self.ready_li.len() < MULTI_READY_MAX
  }

  /// Outcome a poll reports when no queued item remains.
  ///
  /// `None` means the caller parks and waits for the next completion.
  fn idle_item(&self) -> Option<RecvItem> {
    if self.eof {
      Some(RecvItem::Eof)
    } else if self.retired {
      Some(RecvItem::Unsupported)
    } else {
      self
        .terminal
        .map(|code| RecvItem::Err(IoError::from(io::Error::from_raw_os_error(code))))
    }
  }
}

impl MultiShotEntry for MultiRecv {
  type Item = RecvItem;
  type Outcome = MultiRecvOutcome;

  #[inline]
  fn entry_serves(&self, fd: &SharedFd, pbuf: &Rc<PbufRing>) -> bool {
    self.fd.as_ref().is_some_and(|cur| cur.eq_slot(fd.slot())) && Rc::ptr_eq(&self.pbuf, pbuf)
  }

  #[inline]
  fn entry_owns_slot(&self, slot: u32) -> bool {
    self.fd.as_ref().is_some_and(|cur| cur.eq_slot(slot))
  }

  #[inline]
  fn entry_closing(&self) -> bool {
    self.closing
  }

  #[inline]
  fn take_item(&mut self) -> Option<RecvItem> {
    self.ready_li.pop_front()
  }

  #[inline]
  fn idle(&self) -> Option<MultiRecvOutcome> {
    self.idle_item().map(MultiRecvOutcome::Item)
  }

  #[inline]
  fn arm_wanted(&self) -> bool {
    self.wants_arm()
  }

  #[inline]
  fn parked_waker(&mut self) -> &mut MultiWaker {
    &mut self.waker
  }

  fn begin_close(&mut self) -> Option<SharedFd> {
    self.closing = true;
    self.fd.take()
  }

  fn clear_ready(&mut self, out: &mut Vec<Waker>) {
    // Blocks already selected and queued belong to no caller any more, so they
    // return to the ring instead of waiting for the cancel's last completion.
    self.ready_li.clear();
    self.waker.drain(out);
  }

  fn close_state(&mut self) -> DropState {
    close_state(self.armed, &mut self.cancelling)
  }

  fn build_arm(&mut self, key: ReadyKey) -> Option<Sqe> {
    let fd = self.fd.as_ref()?;
    let len = self.pbuf.buf_len().min(i32::MAX as u32);
    Some(
      Sqe::prep_recv_select_multi(fd.as_raw_fd(), self.pbuf.bgid(), len, 0, recv_udata(key))
        .with_maybe_fixed(self.fixed_idx),
    )
  }

  #[inline]
  fn set_armed(&mut self) {
    self.armed = true;
  }

  #[inline]
  fn wrap_item(item: RecvItem) -> MultiRecvOutcome {
    MultiRecvOutcome::Item(item)
  }
}

/// What one parked managed receive caller observed.
pub(crate) enum MultiRecvOutcome {
  /// One outcome of the connection's multishot entry.
  Item(RecvItem),
  /// Another pool already owns the entry of this connection.
  Busy,
  /// The connection closed while the caller was parked.
  Closed,
}

impl DriverInner {
  /// Stores a multishot receive entry for one connection and queues its arm.
  fn open_multi_recv(
    &mut self,
    fd: SharedFd,
    fixed_idx: Option<u32>,
    pbuf: Rc<PbufRing>,
  ) -> ReadyKey {
    open_entry(
      &mut self.recv_slab,
      &mut self.recv_need_arm_li,
      MultiRecv {
        fd: Some(fd),
        fixed_idx,
        pbuf,
        ready_li: VecDeque::new(),
        waker: MultiWaker::new(),
        armed: false,
        retired: false,
        cancelling: false,
        closing: false,
        paused: false,
        eof: false,
        terminal: None,
      },
    )
  }

  /// Removes every entry of `slot`, cancels its kernel operation and hands back
  /// its parked wakers so the caller wakes them outside this borrow.
  pub(crate) fn drop_multi_recv(&mut self, slot: u32) -> Vec<Waker> {
    drop_entries(
      &mut self.recv_slab,
      &mut self.fd_slab,
      &mut self.cancel_li,
      slot,
      recv_udata,
    )
  }

  /// Arms every multishot receive entry the dirty queue still names.
  pub(crate) fn pump_multi_recv(&mut self) {
    pump_entries(
      &mut self.recv_slab,
      &mut self.recv_need_arm_li,
      &mut self.ring,
      &self.pbuf_tail_dirty,
      &self.pbuf_ring_li,
    );
  }
}

/// Applies one multishot receive completion to its entry.
///
/// Reports whether the completion named a live entry, so the loop counts it as
/// harvested work. An entry whose connection closed still recycles the block it
/// selected, so no provided buffer is lost on the way out.
pub(crate) fn apply_recv_completion(
  recv_slab: &mut GenSlab<MultiRecv>,
  need_arm_li: &mut Vec<ReadyKey>,
  cancel_li: &mut Vec<u64>,
  fd_slab: &mut Slab<FdEntry>,
  raw_cqe: Cqe,
  waker_li: &mut Vec<Waker>,
) -> bool {
  let key = recv_key(raw_cqe.user_data);
  let Some(entry) = recv_slab.get_mut(key) else {
    return false;
  };
  let cqe = decode_cqe(raw_cqe.flag);
  // Our own backpressure cancel ends the entry without retiring it; remember
  // the pause before the terminal completion clears the flag.
  let was_cancelling = entry.cancelling;
  if !cqe.more {
    entry.armed = false;
    entry.cancelling = false;
    // A caller may re-arm it once the kernel is done with the entry.
    need_arm_li.push(key);
  }
  if entry.closing {
    if raw_cqe.res >= 0
      && let Some(bid) = cqe.bid
    {
      // The caller is gone, so the block returns to the ring instead of
      // reaching anyone. An incrementally consumed block is still owned by
      // the kernel, so it must stay in the ring until its last completion,
      // and a window a caller took before the close defers the recycle.
      if !(entry.pbuf.is_inc() && cqe.buf_more) {
        entry.pbuf.retire_bid(bid);
      }
    }
    if !entry.armed {
      // The closing entry retires here, so its descriptor reference is released
      // into the table instead of dropping a value that would borrow it again.
      if let Some(entry) = recv_slab.remove(key)
        && let Some(fd) = entry.fd
      {
        drop(fd.release_in(fd_slab));
      }
    }
    return true;
  }
  if raw_cqe.res >= 0 {
    let item = match cqe.bid {
      Some(bid) => {
        // An incremental ring keeps the block after a partial completion and
        // only returns it on the last one. A small payload is handed out as a
        // zero-copy window into the block and a larger one as a private copy,
        // so the caller never observes bytes the kernel will overwrite.
        let buf = if entry.pbuf.is_inc() {
          let buf = entry.pbuf.consume_inc(bid, raw_cqe.res as usize);
          if !cqe.buf_more {
            entry.pbuf.retire_bid(bid);
          }
          buf
        } else {
          entry.pbuf.take_buf(bid, raw_cqe.res as usize)
        };
        match buf {
          Some(buf) => RecvItem::Buf(buf),
          None => RecvItem::Err(IoError::from(io::Error::other(TXT_RECV_BUF))),
        }
      }
      // A clean end of stream selects no block and ends the entry; the stream
      // stays at its end, so no further entry is armed.
      None if raw_cqe.res == 0 => {
        entry.eof = true;
        RecvItem::Eof
      }
      // Data without a selected block cannot be handed out from this ring, so
      // the whole loop switches to the single-shot entry.
      None => {
        entry.retired = true;
        RecvItem::Unsupported
      }
    };
    entry.ready_li.push_back(item);
    entry.waker.drain(waker_li);
    if entry.ready_li.len() >= MULTI_READY_MAX && entry.armed && !entry.cancelling {
      // Bound the queue: stop selecting blocks until a caller drains one. The
      // entry stays armed, because the kernel may still deliver completions
      // that name the blocks it already selected; the cancel's last completion
      // clears both flags in the branch above.
      entry.cancelling = true;
      cancel_li.push(recv_udata(key));
    }
    return true;
  }
  let code = -raw_cqe.res;
  if code == ENOBUFS {
    // The entry ended because no block was published; the caller refills the
    // ring and retries through the single-shot path for this call. The entry
    // stays paused, so it cannot compete with that single-shot receive for the
    // same stream; the next managed call re-arms it.
    entry.paused = true;
    entry.ready_li.push_back(RecvItem::Enobufs);
    entry.waker.drain(waker_li);
  } else if code == EINVAL || code == EOPNOTSUPP {
    // This kernel has no multishot receive; every parked caller falls back and
    // the entry stops re-arming.
    entry.retired = true;
    entry.ready_li.push_back(RecvItem::Unsupported);
    entry.waker.drain(waker_li);
  } else if was_cancelling && code == libc::ECANCELED {
    // Our own backpressure cancel ended the entry; a drained caller re-arms it.
  } else {
    // The kernel does not report connection errors as a rejected form, so this
    // failure belongs to one socket. Later polls repeat it, while the multishot
    // form stays available for every other connection on this loop.
    entry.terminal = Some(code);
    entry
      .ready_li
      .push_back(RecvItem::Err(IoError::from(io::Error::from_raw_os_error(
        code,
      ))));
    entry.waker.drain(waker_li);
  }
  true
}

/// Future that yields the next outcome of one connection's multishot entry.
///
/// The first poll joins (or opens) the entry, every later poll either takes a
/// queued outcome or parks on the entry. Dropping this future leaves the armed
/// entry alive, so a block the kernel already selected still reaches the next
/// caller instead of being lost.
pub(crate) type MultiRecvWait<'a> = MultiShotWait<'a, RecvPump>;

/// Stream-receive protocol the shared multishot skeleton drives.
pub(crate) struct RecvPump;

impl MultiShotPump for RecvPump {
  type Entry = MultiRecv;
  type Outcome = MultiRecvOutcome;

  #[inline]
  fn form_off(_inner: &DriverInner) -> bool {
    false
  }

  #[inline]
  fn off_outcome() -> Option<MultiRecvOutcome> {
    None
  }

  #[inline]
  fn resolve(
    inner: &DriverInner,
    cached: u64,
    fd: &SharedFd,
    pbuf: &Rc<PbufRing>,
  ) -> Option<ReadyKey> {
    resolve_entries(&inner.recv_slab, cached, UDATA_RECV_BASE, fd, pbuf)
  }

  #[inline]
  fn entry_holds(inner: &DriverInner, fd: &SharedFd) -> bool {
    inner
      .recv_slab
      .iter()
      .any(|(_, entry)| entry.entry_owns_slot(fd.slot()))
  }

  #[inline]
  fn open(
    inner: &mut DriverInner,
    fd: SharedFd,
    fixed_idx: Option<u32>,
    pbuf: Rc<PbufRing>,
  ) -> ReadyKey {
    inner.open_multi_recv(fd, fixed_idx, pbuf)
  }

  #[inline]
  fn queue_arm(inner: &mut DriverInner, key: ReadyKey) {
    inner.recv_need_arm_li.push(key);
  }

  #[inline]
  fn entry_mut(inner: &mut DriverInner, key: ReadyKey) -> Option<&mut MultiRecv> {
    inner.recv_slab.get_mut(key)
  }

  #[inline]
  fn pack(key: ReadyKey) -> u64 {
    recv_udata(key)
  }

  #[inline]
  fn arm_on_pop(entry: &MultiRecv, _off: bool) -> bool {
    entry.arm_wanted()
  }

  #[inline]
  fn empty(entry: &mut MultiRecv, _off: bool) -> (bool, Option<MultiRecvOutcome>) {
    // A caller asking again after the ring ran dry re-arms the entry; any
    // single-shot receive that served the previous call has already finished.
    // The pause survives the completion that reported it, so the fallback and
    // the entry never compete for the same stream.
    (take(&mut entry.paused), None)
  }

  #[inline]
  fn busy_outcome() -> MultiRecvOutcome {
    MultiRecvOutcome::Busy
  }

  #[inline]
  fn closed_outcome() -> MultiRecvOutcome {
    MultiRecvOutcome::Closed
  }

  fn unpark(driver: &Rc<RefCell<DriverInner>>, key: ReadyKey, token: u64) {
    release_parked(
      driver,
      key,
      token,
      |inner, key| inner.recv_slab.get_mut(key).map(|entry| &mut entry.waker),
      defer_parked_recv_drop,
    );
  }
}

/// Resolves an empty managed read, keeping the pool alive and counted.
pub(crate) fn empty_buf(pbuf: &PbufRing) -> IoResult<UringManagedBuf> {
  pbuf
    .empty_buf()
    .ok_or_else(|| IoError::from(io::Error::other(TXT_POOL_EMPTY)))
}

#[cfg(all(test, not(miri)))]
#[path = "../tests/unit/recvm.rs"]
mod test;
