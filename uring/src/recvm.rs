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

use std::{
  cell::{Cell, RefCell},
  collections::VecDeque,
  future::Future,
  io,
  mem::take,
  pin::Pin,
  rc::Rc,
  sync::atomic::Ordering,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_slab::{GenSlab, ReadyKey, Slab};
use hio_trait::{IoError, IoResult, text::TXT_POOL_EMPTY};
use libc::{EINVAL, ENOBUFS, EOPNOTSUPP};

use crate::{
  bufring::PbufRing,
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

  /// Whether this entry serves `fd` and `pbuf`.
  #[inline]
  fn serves(&self, fd: &SharedFd, pbuf: &Rc<PbufRing>) -> bool {
    self.fd.as_ref().is_some_and(|cur| cur.eq_slot(fd.slot())) && Rc::ptr_eq(&self.pbuf, pbuf)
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
    let key = self.recv_slab.insert(MultiRecv {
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
    });
    self.recv_need_arm_li.push(key);
    key
  }

  /// Removes every entry of `fd`, cancels its kernel operation and hands back
  /// its parked wakers so the caller wakes them outside this borrow.
  pub(crate) fn drop_multi_recv(&mut self, slot: u32) -> Vec<Waker> {
    let key_li: Vec<ReadyKey> = self
      .recv_slab
      .iter()
      .filter(|(_, entry)| entry.fd.as_ref().is_some_and(|cur| cur.eq_slot(slot)))
      .map(|(key, _)| key)
      .collect();
    let mut out = Vec::new();
    for key in key_li {
      let Some(entry) = self.recv_slab.get_mut(key) else {
        continue;
      };
      entry.closing = true;
      if let Some(fd) = entry.fd.take() {
        // The reference leaves the entry here, inside the driver borrow, so it
        // is released into the slot table instead of dropping re-entrantly.
        drop(fd.release_in(&mut self.fd_slab));
      }
      // Blocks already selected and queued belong to no caller any more, so
      // return them to the ring right here instead of waiting for the cancel's
      // last completion, which only retires the entry.
      entry.ready_li.clear();
      entry.waker.drain(&mut out);
      if entry.armed {
        // The kernel still owns this entry, so it stays listed and armed until
        // the last completion arrives; only then may the block it selected be
        // released and the provided buffer ring unregistered. A cancel already
        // in flight covers the entry, and a second one would name a dying
        // request.
        if !entry.cancelling {
          entry.cancelling = true;
          self.cancel_li.push(recv_udata(key));
        }
      } else {
        // Nothing is in the kernel, so no completion can arrive to retire it.
        self.recv_slab.remove(key);
      }
    }
    out
  }

  /// Arms every multishot receive entry the dirty queue still names.
  pub(crate) fn pump_multi_recv(&mut self) {
    // Blocks returned by dropped managed buffers may still be unpublished; one
    // tail store per turn covers the whole burst before the next submission. A
    // loop without a pending tail pays no weak-upgrade walk at all.
    if self.pbuf_tail_dirty.load(Ordering::Relaxed) > 0 {
      for weak in &self.pbuf_ring_li {
        if let Some(pbuf) = weak.upgrade() {
          pbuf.flush_tail();
        }
      }
    }
    if self.recv_need_arm_li.is_empty() {
      return;
    }
    if self.ring.sq_free() == 0 {
      let _ = self.ring.submit_and_wait(0, Some(Duration::ZERO));
    }
    let DriverInner {
      recv_slab,
      recv_need_arm_li,
      ring,
      ..
    } = self;
    while !recv_need_arm_li.is_empty() {
      let key = recv_need_arm_li[0];
      let Some(entry) = recv_slab.get(key) else {
        recv_need_arm_li.swap_remove(0);
        continue;
      };
      if !entry.wants_arm() {
        recv_need_arm_li.swap_remove(0);
        continue;
      }
      if ring.sq_free() == 0 {
        // The remaining dirty entries stay queued for the next turn.
        break;
      }
      let Some(fd) = entry.fd.as_ref() else {
        recv_need_arm_li.swap_remove(0);
        continue;
      };
      let len = entry.pbuf.buf_len().min(i32::MAX as u32);
      let sqe =
        Sqe::prep_recv_select_multi(fd.as_raw_fd(), entry.pbuf.bgid(), len, 0, recv_udata(key))
          .with_maybe_fixed(entry.fixed_idx);
      if ring.push_sqe(sqe).is_err() {
        break;
      }
      if let Some(entry) = recv_slab.get_mut(key) {
        entry.armed = true;
      }
      recv_need_arm_li.swap_remove(0);
    }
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
pub(crate) struct MultiRecvWait<'a> {
  /// Loop that owns the connection and its entries.
  driver: &'a Rc<RefCell<DriverInner>>,
  /// Connected descriptor shared with the handle.
  fd: SharedFd,
  /// Fixed-table index of the connection, when it owns one.
  fixed_idx: Option<u32>,
  /// Ring the selected blocks come from.
  pbuf: Rc<PbufRing>,
  /// Handle-cached receive identifier, so a later future resolves in O(1).
  cache: &'a Cell<u64>,
  /// Whether this future already created or joined the entry.
  joined: bool,
  /// Slot key of the entry this future joined.
  key: Option<ReadyKey>,
  /// Token of this caller's waker in the entry, removed when it is dropped.
  parked: Option<u64>,
}

impl<'a> MultiRecvWait<'a> {
  /// Builds a wait for the next block of `fd`.
  #[inline]
  pub(crate) fn new(
    driver: &'a Rc<RefCell<DriverInner>>,
    fd: SharedFd,
    fixed_idx: Option<u32>,
    pbuf: Rc<PbufRing>,
    cache: &'a Cell<u64>,
  ) -> Self {
    Self {
      driver,
      fd,
      fixed_idx,
      pbuf,
      cache,
      joined: false,
      key: None,
      parked: None,
    }
  }
}

impl Future for MultiRecvWait<'_> {
  type Output = MultiRecvOutcome;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let mut inner = this.driver.borrow_mut();
    let key = match this.key {
      Some(key) => key,
      None => {
        match resolve_entry(&inner, this.cache.get(), &this.fd, &this.pbuf) {
          Some(key) => key,
          None if !this.joined => {
            // A second pool may already have armed this connection; two
            // multishot entries on one socket would compete for the same
            // stream.
            if inner.recv_slab.iter().any(|(_, entry)| {
              entry
                .fd
                .as_ref()
                .is_some_and(|fd| fd.eq_slot(this.fd.slot()))
            }) {
              return Poll::Ready(MultiRecvOutcome::Busy);
            }
            this.joined = true;
            let fd = this.fd.clone_in(&mut inner);
            let key = inner.open_multi_recv(fd, this.fixed_idx, Rc::clone(&this.pbuf));
            this.cache.set(recv_udata(key));
            key
          }
          // A close removed the entry while this caller was parked.
          None => return Poll::Ready(MultiRecvOutcome::Closed),
        }
      }
    };
    this.key = Some(key);
    let mut rearm = false;
    let mut ready = None;
    let paused = {
      let Some(entry) = inner.recv_slab.get_mut(key) else {
        this.parked = None;
        return Poll::Ready(MultiRecvOutcome::Closed);
      };
      if entry.closing {
        this.parked = None;
        return Poll::Ready(MultiRecvOutcome::Closed);
      }
      if let Some(item) = entry.ready_li.pop_front() {
        rearm = entry.wants_arm();
        ready = Some(item);
        false
      } else {
        // A caller asking again after the ring ran dry re-arms the entry; any
        // single-shot receive that served the previous call has already
        // finished. The pause survives the completion that reported it, so the
        // fallback and the entry never compete for the same stream.
        if let Some(item) = entry.idle_item() {
          ready = Some(item);
          false
        } else {
          take(&mut entry.paused)
        }
      }
    };
    if rearm || paused {
      inner.recv_need_arm_li.push(key);
    }
    if let Some(item) = ready {
      this.parked = None;
      return Poll::Ready(MultiRecvOutcome::Item(item));
    }
    let Some(entry) = inner.recv_slab.get_mut(key) else {
      this.parked = None;
      return Poll::Ready(MultiRecvOutcome::Closed);
    };
    entry.waker.park_next(&mut this.parked, cx.waker());
    Poll::Pending
  }
}

/// Resolves the entry of `fd` and `pbuf`, preferring the handle's cached key.
fn resolve_entry(
  inner: &DriverInner,
  cached: u64,
  fd: &SharedFd,
  pbuf: &Rc<PbufRing>,
) -> Option<ReadyKey> {
  if cached != 0 {
    let key = recv_key(cached);
    if inner
      .recv_slab
      .get(key)
      .is_some_and(|entry| entry.serves(fd, pbuf))
    {
      return Some(key);
    }
  }
  inner
    .recv_slab
    .iter()
    .find_map(|(key, entry)| entry.serves(fd, pbuf).then_some(key))
}

impl Drop for MultiRecvWait<'_> {
  fn drop(&mut self) {
    let Some(token) = self.parked.take() else {
      return;
    };
    let Some(key) = self.key else {
      return;
    };
    release_parked(
      self.driver,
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
