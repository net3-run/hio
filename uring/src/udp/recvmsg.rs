//! Multishot `recvmsg` machinery for managed datagram receives.
//!
//! The socket keeps one multishot `recvmsg` entry armed, the kernel selects
//! blocks from the managed pool provided buffer ring, and every completion is
//! parsed into a pooled payload with its source address and ancillary metadata.
//! A kernel that rejects the form retires it for the whole loop, and every
//! managed receive then runs the single-shot `recvmsg` entry instead.

use super::*;
use crate::uring::inner::FdEntry;

/// Bytes every selected block reserves ahead of the payload.
///
/// The submission names one address region and one ancillary region, so the
/// kernel writes its [`IoUringRecvmsgOut`], the peer address and the ancillary
/// data there and starts the payload behind the whole reservation.
const RECVMSG_NAME_RESERVE: usize = size_of::<libc::sockaddr_storage>();

/// Ancillary bytes every selected block reserves ahead of the payload.
///
/// A plain datagram receive carries no ancillary interest, but the reservation
/// keeps the block layout one formula for every completion.
const RECVMSG_CTRL_RESERVE: usize = CTRL_BYTE_CNT;

/// Header plus reservations of one selected block.
const RECVMSG_HEAD_RESERVE: usize =
  size_of::<IoUringRecvmsgOut>() + RECVMSG_NAME_RESERVE + RECVMSG_CTRL_RESERVE;

const _: () = assert!(RECVMSG_HEAD_RESERVE > size_of::<IoUringRecvmsgOut>());

/// Packs one slot key into the multishot `recvmsg` identifier range.
#[inline]
fn recvmsg_udata(key: ReadyKey) -> u64 {
  UDATA_RECVMSG_BASE | key.encode()
}

/// Unpacks a `recvmsg` identifier written by [`recvmsg_udata`].
#[inline]
fn recvmsg_key(user_data: u64) -> ReadyKey {
  ReadyKey::decode(user_data & !UDATA_RECVMSG_BASE)
}

/// Decoded kernel header of one block a multishot `recvmsg` selected.
struct RecvmsgHead<'a> {
  /// Peer address length the kernel reported before truncation.
  namelen: usize,
  /// Ancillary length the kernel reported before truncation.
  controllen: usize,
  /// `MSG_*` bits the receive reported.
  flag: u32,
  /// Bytes behind the header and the two reservations.
  payload: &'a [u8],
}

/// Parses the kernel header of one block a multishot `recvmsg` selected.
///
/// The block holds [`IoUringRecvmsgOut`], the address and ancillary regions the
/// submission reserved and the payload, and the completion result covers
/// exactly that stride, so the payload is the tail behind the reservation. A
/// block shorter than the header or the reservation parses as `None` instead of
/// handing out bytes the kernel never wrote.
#[inline]
fn parse_recvmsg_out(
  block: &[u8],
  name_reserve: usize,
  ctrl_reserve: usize,
) -> Option<RecvmsgHead<'_>> {
  let hdr_len = size_of::<IoUringRecvmsgOut>();
  if block.len() < hdr_len {
    return None;
  }
  let word = |off: usize| -> u32 {
    // SAFETY: `off + 4` stays inside the header the length check above proves,
    // so the four bytes are always present.
    u32::from_ne_bytes(unsafe { block[off..off + 4].try_into().unwrap_unchecked() })
  };
  let namelen = word(0) as usize;
  let controllen = word(4) as usize;
  let flag = word(12);
  let head = hdr_len
    .checked_add(name_reserve)?
    .checked_add(ctrl_reserve)?;
  if block.len() < head {
    return None;
  }
  Some(RecvmsgHead {
    namelen,
    controllen,
    flag,
    payload: &block[head..],
  })
}

/// Decodes the source address, ancillary metadata and payload of one selected
/// block.
///
/// The address region holds the kernel encoding of the peer, which is decoded
/// through the same [`SockAddrBuf`] path the single-shot receive uses. The
/// ancillary region is walked with [`decode_cmsg`] over a header that names
/// only the control buffer, so the coalescing segment size and the ECN bits are
/// read without a second parser. A block whose address is present but cannot be
/// decoded reports `None`, which retires the entry instead of handing out a
/// datagram without its source.
fn decode_recvmsg_meta(block: &[u8]) -> Option<(UdpPktMeta, &[u8])> {
  let RecvmsgHead {
    namelen,
    controllen,
    flag,
    payload,
  } = parse_recvmsg_out(block, RECVMSG_NAME_RESERVE, RECVMSG_CTRL_RESERVE)?;
  let hdr_len = size_of::<IoUringRecvmsgOut>();
  // The kernel reports the untruncated length, so only the prefix it could
  // write fits the reservation; a zero length means no name was filled.
  let name_len = namelen.min(RECVMSG_NAME_RESERVE);
  let addr = if name_len == 0 {
    META_ZERO.addr
  } else {
    let mut sa = SockAddrBuf::empty();
    // SAFETY: `name_len` cannot exceed the reservation the parse proved lies
    // inside `block`, and `sa` is a full `sockaddr_storage` destination.
    unsafe {
      copy_nonoverlapping(
        block.as_ptr().add(hdr_len),
        sa.as_mut_ptr().cast::<u8>(),
        name_len,
      )
    };
    sa.set_len(name_len as libc::socklen_t);
    sa.to_addr().ok()?
  };
  let (gso_seg, ecn) = decode_ctrl(block, controllen);
  Some((
    UdpPktMeta {
      addr,
      len: payload.len(),
      gso_seg,
      ecn,
      // A block selected from the buffer group carries the datagram prefix that
      // fit; a larger datagram sets `MSG_TRUNC` in the reported flags.
      truncated: flag & libc::MSG_TRUNC as u32 != 0,
    },
    payload,
  ))
}

/// Decodes the ancillary region of one selected block.
///
/// Only the control bytes the kernel reported are exposed, so a stale tail of
/// the reservation can never be read as an ancillary message. The segment size
/// and ECN bits are the values the single-shot path reports for the same
/// datagram.
fn decode_ctrl(block: &[u8], controllen: usize) -> (u16, u8) {
  let len = controllen.min(RECVMSG_CTRL_RESERVE);
  if len < size_of::<libc::cmsghdr>() {
    return (0, 0);
  }
  // SAFETY: `msghdr` is a plain C structure that is valid when zeroed, and the
  // two fields below point at a live control region inside `block` whose length
  // the parse proved.
  let mut hdr: libc::msghdr = unsafe { zeroed() };
  // SAFETY: the parse proved the whole reservation, control region included,
  // lies inside `block`, so this offset names live bytes of it.
  let ctrl = unsafe {
    block
      .as_ptr()
      .add(size_of::<IoUringRecvmsgOut>() + RECVMSG_NAME_RESERVE)
      .cast_mut()
      .cast()
  };
  hdr.msg_control = ctrl;
  hdr.msg_controllen = len as _;
  decode_cmsg(&hdr)
}

/// One datagram a multishot `recvmsg` entry received.
///
/// The kernel wrote the payload into a block of the provided buffer ring; the
/// completion parse copied only the payload into a pooled rental and kept the
/// source address and ancillary metadata beside it, so a queued datagram costs
/// one rental and no per-datagram allocation.
struct RecvmsgItem {
  /// Source address, payload length, segment size and ECN bits.
  pub(crate) meta: UdpPktMeta,
  /// Pooled block holding the payload.
  pub(crate) buf: UringManagedBuf,
}

/// What one managed `recvmsg` produced.
///
/// Datagrams queue as [`RecvmsgItem`]; the outcomes a caller observes on an
/// empty queue are the entry flags the stream entry of [`crate::recvm`] also
/// reports: a pause after the ring ran dry, a retirement after the kernel
/// rejected the form, and a raw per-socket error.
pub(crate) struct MultiRecvMsg {
  /// Bound descriptor, kept open while the entry is armed.
  ///
  /// A close detaches it, so the entry never keeps a closed socket alive.
  fd: Option<SharedFd>,
  /// Fixed-table index of the socket, when it owns one.
  fixed_idx: Option<u32>,
  /// Ring the kernel selects blocks from.
  pbuf: Rc<PbufRing>,
  /// Kernel-visible header naming the address and ancillary reservations.
  ///
  /// The kernel reads the reservation lengths when it accepts the entry, so
  /// the header lives behind the entry key and not behind one call frame.
  msg: Box<libc::msghdr>,
  /// Datagrams no caller has taken yet, each copied into one pooled block.
  ready_li: VecDeque<RecvmsgItem>,
  /// Callers parked for the next datagram.
  pub(crate) waker: MultiWaker,
  /// Whether the multishot entry is currently in the ring.
  ///
  /// This stays true until the kernel reports the entry's last completion, so
  /// teardown never unregisters the provided buffer ring under a live entry.
  armed: bool,
  /// Whether the kernel rejected the multishot form for this socket.
  retired: bool,
  /// Whether the entry is waiting for the completion of our own cancel.
  cancelling: bool,
  /// Whether the socket closed and the entry waits for its last completion.
  closing: bool,
  /// Raw OS error that ended this socket, reported by later polls.
  ///
  /// A per-socket failure says nothing about the multishot form other sockets
  /// use, so it never retires the form for the whole loop.
  terminal: Option<i32>,
}

impl MultiRecvMsg {
  /// Whether the entry is still armed in the kernel.
  #[inline]
  pub(crate) fn is_armed(&self) -> bool {
    self.armed
  }

  /// Whether the entry still needs an arm entry in the ring.
  ///
  /// A block that cannot carry the kernel header plus both reservations would
  /// make the kernel reject every datagram, so the entry stays disarmed and
  /// the single-shot managed receive keeps serving the socket. An incremental
  /// ring is disarmed for the same reason: it keeps a selected block with the
  /// kernel and appends the next datagram behind the previous one, while the
  /// completion parse reads one whole block from its base.
  fn wants_arm(&self) -> bool {
    self.fd.is_some()
      && !self.armed
      && !self.retired
      && !self.cancelling
      && !self.closing
      && self.terminal.is_none()
      && !self.pbuf.is_inc()
      && self.pbuf.buf_len() as usize >= RECVMSG_HEAD_RESERVE
      && self.ready_li.len() < MULTI_READY_MAX
  }

  /// Outcome a poll reports when no queued datagram remains.
  ///
  /// `None` means the caller parks or falls back through the entry's pause
  /// flag, both of which the caller inspects itself.
  fn idle_outcome(&self) -> Option<RecvmsgOutcome> {
    if self.retired {
      Some(RecvmsgOutcome::Unsupported)
    } else {
      self
        .terminal
        .map(|code| RecvmsgOutcome::Err(IoError::from(io::Error::from_raw_os_error(code))))
    }
  }

  /// Whether this entry serves `fd` and `pbuf`.
  #[inline]
  fn serves(&self, fd: &SharedFd, pbuf: &Rc<PbufRing>) -> bool {
    self.fd.as_ref().is_some_and(|cur| cur.eq_slot(fd.slot())) && Rc::ptr_eq(&self.pbuf, pbuf)
  }
}

impl DriverInner {
  /// Stores a multishot `recvmsg` entry for one socket and queues its arm.
  pub(crate) fn open_multi_recvmsg(
    &mut self,
    fd: SharedFd,
    fixed_idx: Option<u32>,
    pbuf: Rc<PbufRing>,
  ) -> ReadyKey {
    let key = self.recvmsg_slab.insert(MultiRecvMsg {
      fd: Some(fd),
      fixed_idx,
      pbuf,
      // SAFETY: `msghdr` is a plain C structure that is valid when zeroed, and
      // the pump restates every field the kernel reads before it arms the entry.
      msg: Box::new(unsafe { zeroed() }),
      ready_li: VecDeque::new(),
      waker: MultiWaker::new(),
      armed: false,
      retired: false,
      cancelling: false,
      closing: false,
      terminal: None,
    });
    self.recvmsg_need_arm_li.push(key);
    key
  }

  /// Removes every `recvmsg` entry of `fd`, cancels its kernel operation and
  /// hands back its parked wakers so the caller wakes them outside this borrow.
  pub(crate) fn drop_multi_recvmsg(&mut self, slot: u32) -> Vec<Waker> {
    let key_li: Vec<ReadyKey> = self
      .recvmsg_slab
      .iter()
      .filter(|(_, entry)| entry.fd.as_ref().is_some_and(|cur| cur.eq_slot(slot)))
      .map(|(key, _)| key)
      .collect();
    let mut out = Vec::new();
    for key in key_li {
      let Some(entry) = self.recvmsg_slab.get_mut(key) else {
        continue;
      };
      entry.closing = true;
      if let Some(fd) = entry.fd.take() {
        // The reference leaves the entry here, inside the driver borrow, so it
        // is released into the slot table instead of dropping re-entrantly.
        drop(fd.release_in(&mut self.fd_slab));
      }
      // Pooled payloads already queued belong to no caller any more; dropping
      // the rentals returns their blocks to the pool right here.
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
          self.cancel_li.push(recvmsg_udata(key));
        }
      } else {
        // Nothing is in the kernel, so no completion can arrive to retire it.
        self.recvmsg_slab.remove(key);
      }
    }
    out
  }

  /// Arms every multishot `recvmsg` entry the dirty queue still names.
  ///
  /// `waker_li` receives the parked callers of entries the loop retired, since
  /// those entries will never arm and their callers have to fall back.
  pub(crate) fn pump_multi_recvmsg(&mut self, waker_li: &mut Vec<Waker>) {
    // A loop whose kernel rejected the multishot form never arms another entry.
    // Callers already waiting for an arm are woken exactly once here, so they
    // repoll and fall back instead of waiting for a completion that cannot
    // arrive; a queue that is already empty costs no walk of the slab.
    if self.recvmsg_multi_off {
      if !self.recvmsg_need_arm_li.is_empty() {
        self.recvmsg_need_arm_li.clear();
        for (_, entry) in self.recvmsg_slab.iter_mut() {
          entry.waker.drain(waker_li);
        }
      }
      return;
    }
    // Blocks a dropped caller left behind may still be unpublished; one tail
    // store per turn covers the whole burst before the next submission. A loop
    // without a pending tail pays no weak-upgrade walk at all.
    if self.pbuf_tail_dirty.load(Ordering::Relaxed) > 0 {
      for weak in &self.pbuf_ring_li {
        if let Some(pbuf) = weak.upgrade() {
          pbuf.flush_tail();
        }
      }
    }
    if self.recvmsg_need_arm_li.is_empty() {
      return;
    }
    if self.ring.sq_free() == 0 {
      let _ = self.ring.submit_and_wait(0, Some(Duration::ZERO));
    }
    let DriverInner {
      recvmsg_slab,
      recvmsg_need_arm_li,
      ring,
      ..
    } = self;
    while !recvmsg_need_arm_li.is_empty() {
      let key = recvmsg_need_arm_li[0];
      let Some(entry) = recvmsg_slab.get_mut(key) else {
        recvmsg_need_arm_li.swap_remove(0);
        continue;
      };
      if !entry.wants_arm() {
        recvmsg_need_arm_li.swap_remove(0);
        continue;
      }
      if ring.sq_free() == 0 {
        // The remaining dirty entries stay queued for the next turn.
        break;
      }
      let Some(fd) = entry.fd.as_ref() else {
        recvmsg_need_arm_li.swap_remove(0);
        continue;
      };
      // The reservation lengths are re-stated on every arm, so a re-armed
      // entry never depends on the header an earlier construction left
      // behind; the kernel reads them when it accepts the entry.
      let msg = &mut *entry.msg;
      msg.msg_namelen = RECVMSG_NAME_RESERVE as _;
      msg.msg_controllen = RECVMSG_CTRL_RESERVE as _;
      // The kernel receives into the selected block, so the header names no
      // buffers of its own and an empty scatter list asks for the block size.
      msg.msg_name = null_mut();
      msg.msg_control = null_mut();
      msg.msg_iov = null_mut();
      msg.msg_iovlen = 0;
      let sqe = Sqe::prep_recvmsg_multishot(
        fd.as_raw_fd(),
        msg,
        entry.pbuf.bgid(),
        0,
        recvmsg_udata(key),
      )
      .with_maybe_fixed(entry.fixed_idx);
      if ring.push_sqe(sqe).is_err() {
        break;
      }
      entry.armed = true;
      recvmsg_need_arm_li.swap_remove(0);
    }
  }
}

/// Submission queues a multishot `recvmsg` completion may feed.
///
/// Both queues belong to the loop and are passed together so a completion never
/// has to borrow the whole driver state.
pub(crate) struct RecvmsgQueue<'a> {
  /// Entries the completion asks to arm again.
  pub(crate) need_arm_li: &'a mut Vec<ReadyKey>,
  /// Entries the completion asks to cancel.
  pub(crate) cancel_li: &'a mut Vec<u64>,
}

/// Applies one multishot `recvmsg` completion to its entry.
///
/// Reports whether the completion named a live entry, so the loop counts it as
/// harvested work. An entry whose socket closed still recycles the block it
/// selected, so no provided buffer is lost on the way out. A completion that
/// proves the form is unavailable sets `multi_off`, which makes the whole loop
/// skip multishot for every datagram socket from then on.
pub(crate) fn apply_recvmsg_completion(
  recvmsg_slab: &mut GenSlab<MultiRecvMsg>,
  queue: RecvmsgQueue<'_>,
  fd_slab: &mut Slab<FdEntry>,
  multi_off: &mut bool,
  raw_cqe: Cqe,
  waker_li: &mut Vec<Waker>,
) -> bool {
  let RecvmsgQueue {
    need_arm_li,
    cancel_li,
  } = queue;
  let key = recvmsg_key(raw_cqe.user_data);
  let Some(entry) = recvmsg_slab.get_mut(key) else {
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
      // reaching anyone; the payload was never parsed, so the whole block
      // recycles at once through the dropped rental.
      if let Some(block) = entry.pbuf.take_buf(bid, raw_cqe.res as usize) {
        drop(block);
      }
    }
    if !entry.armed {
      // The closing entry retires here, so its descriptor reference is released
      // into the table instead of dropping a value that would borrow it again.
      if let Some(entry) = recvmsg_slab.remove(key)
        && let Some(fd) = entry.fd
      {
        drop(fd.release_in(fd_slab));
      }
    }
    return true;
  }
  if raw_cqe.res >= 0 {
    match cqe.bid {
      Some(bid) if cqe.more => match entry.pbuf.take_buf(bid, raw_cqe.res as usize) {
        Some(block) => {
          // The parse reads the kernel block in place and only the payload is
          // copied into a pooled rental, whose drop returns it to the pool
          // without allocating per datagram.
          match decode_recvmsg_meta(&block) {
            Some((meta, payload)) => match entry.pbuf.rent_pooled(payload) {
              Some(buf) => {
                entry.ready_li.push_back(RecvmsgItem { meta, buf });
                entry.waker.drain(waker_li);
              }
              None => {
                // The pool has no block for the payload, so the datagram cannot
                // be handed out from this entry. Retiring the entry downgrades
                // the socket to the single-shot managed receive instead of
                // re-arming a request the ring cannot feed.
                entry.retired = true;
                entry.waker.drain(waker_li);
              }
            },
            // A block whose header or address cannot be decoded cannot serve
            // any datagram, so the form retires and the single-shot path takes
            // over.
            None => {
              entry.retired = true;
              entry.waker.drain(waker_li);
            }
          }
        }
        // A bid the ring cannot resolve means the selection is out of step
        // with the ring, so the form retires instead of losing datagrams.
        None => {
          entry.retired = true;
          entry.waker.drain(waker_li);
        }
      },
      // An armed datagram entry reports every datagram with a continuation, so
      // a completion that ends the entry means the kernel executed the
      // submission single-shot: the old-kernel signature, retired for good in
      // favour of the single-shot managed receive.
      Some(bid) => {
        entry.retired = true;
        *multi_off = true;
        // The block holds a raw payload without the kernel header, so it is
        // recycled unparsed through the dropped rental.
        if let Some(block) = entry.pbuf.take_buf(bid, raw_cqe.res as usize) {
          drop(block);
        }
        entry.waker.drain(waker_li);
      }
      // Data without a selected block cannot be handed out from this ring, so
      // the form retires and the single-shot receive keeps serving the socket.
      None => {
        entry.retired = true;
        entry.waker.drain(waker_li);
      }
    }
    if entry.ready_li.len() >= MULTI_READY_MAX && entry.armed && !entry.cancelling {
      // Bound the queue: stop selecting blocks until a caller drains one. The
      // entry stays armed, because the kernel may still deliver completions
      // that name the blocks it already selected; the cancel's last completion
      // clears both flags in the branch above.
      entry.cancelling = true;
      cancel_li.push(recvmsg_udata(key));
    }
    return true;
  }
  let code = -raw_cqe.res;
  if code == ENOBUFS {
    // The kernel ends a multishot receive when its next buffer fetch finds the
    // ring empty, which happens whenever as many datagrams as ring blocks are
    // pending at once. Re-arming the same socket afterwards was observed to
    // deliver nothing (issue 198), so the entry retires and the socket falls
    // back to the single-shot managed receive: a full ring is a capacity fact,
    // not a transient one, and a request per drained queue would meet the same
    // wall.
    entry.retired = true;
    entry.waker.drain(waker_li);
  } else if code == EINVAL || code == EOPNOTSUPP {
    // This kernel has no multishot `recvmsg`; every parked caller falls back
    // and the entry stops re-arming. The rejection is a property of the kernel,
    // so the whole loop switches to the single-shot managed receive for good.
    entry.retired = true;
    *multi_off = true;
    entry.waker.drain(waker_li);
  } else if was_cancelling && code == libc::ECANCELED {
    // Our own backpressure cancel ended the entry; a drained caller re-arms it.
  } else {
    // The kernel does not report socket errors as a rejected form, so this
    // failure belongs to one socket. Later polls repeat it, while the
    // multishot form stays available for every other socket on this loop.
    entry.terminal = Some(code);
    entry.waker.drain(waker_li);
  }
  true
}

/// What one caller of [`UdpRecvmsgWait`] observed.
enum RecvmsgOutcome {
  /// One datagram with its source metadata and pooled payload.
  Datagram(RecvmsgItem),
  /// The entry retired or the loop already retired the form, so this call is
  /// served through the single-shot receive.
  ///
  /// A loop-wide rejection is recorded by the completion itself, so the outcome
  /// only tells this caller to fall back.
  Unsupported,
  /// Another pool already owns the socket's entry.
  Busy,
  /// The socket closed while the caller was parked.
  Closed,
  /// A failure that belongs to this socket only.
  Err(IoError),
}

/// Future that yields the next datagram of one socket's multishot entry.
///
/// The first poll joins (or opens) the entry, every later poll either takes a
/// queued datagram or parks on the entry. Dropping this future leaves the armed
/// entry alive, so a datagram the kernel already selected still reaches the next
/// caller instead of being lost.
struct UdpRecvmsgWait<'a> {
  /// Loop that owns the socket and its entries.
  driver: &'a Rc<RefCell<DriverInner>>,
  /// Bound descriptor shared with the handle.
  fd: SharedFd,
  /// Fixed-table index of the socket, when it owns one.
  fixed_idx: Option<u32>,
  /// Ring the kernel selects blocks from.
  pbuf: Rc<PbufRing>,
  /// Handle-cached entry identifier, so a later future resolves in O(1).
  cache: &'a Cell<u64>,
  /// Whether this future already created or joined the entry.
  joined: bool,
  /// Slot key of the entry this future joined.
  key: Option<ReadyKey>,
  /// Token of this caller's waker in the entry, removed when it is dropped.
  parked: Option<u64>,
}

impl<'a> UdpRecvmsgWait<'a> {
  /// Builds a wait for the next datagram of `fd`.
  #[inline]
  fn new(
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

impl Future for UdpRecvmsgWait<'_> {
  type Output = RecvmsgOutcome;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let mut inner = this.driver.borrow_mut();
    let off = inner.recvmsg_multi_off;
    let key = match this.key {
      Some(key) => key,
      None => {
        // No entry is opened once the loop retired the form; the single-shot
        // receive serves this call and every later one.
        if off {
          return Poll::Ready(RecvmsgOutcome::Unsupported);
        }
        match resolve_recvmsg_entry(&inner, this.cache.get(), &this.fd, &this.pbuf) {
          Some(key) => key,
          None if !this.joined => {
            // A second pool may already have armed this socket; two multishot
            // entries on one socket would compete for the same datagrams.
            if inner.recvmsg_slab.iter().any(|(_, entry)| {
              entry
                .fd
                .as_ref()
                .is_some_and(|fd| fd.eq_slot(this.fd.slot()))
            }) {
              return Poll::Ready(RecvmsgOutcome::Busy);
            }
            this.joined = true;
            let fd = this.fd.clone_in(&mut inner);
            let key = inner.open_multi_recvmsg(fd, this.fixed_idx, Rc::clone(&this.pbuf));
            this.cache.set(recvmsg_udata(key));
            key
          }
          // A close removed the entry while this caller was parked.
          None => return Poll::Ready(RecvmsgOutcome::Closed),
        }
      }
    };
    this.key = Some(key);
    let mut arm = false;
    let mut ready = None;
    {
      let Some(entry) = inner.recvmsg_slab.get_mut(key) else {
        this.parked = None;
        return Poll::Ready(RecvmsgOutcome::Closed);
      };
      if entry.closing {
        this.parked = None;
        return Poll::Ready(RecvmsgOutcome::Closed);
      }
      if let Some(item) = entry.ready_li.pop_front() {
        // A retired form never arms again, so a datagram already queued is
        // still handed out while the entry stays disarmed.
        arm = !off && entry.wants_arm();
        ready = Some(RecvmsgOutcome::Datagram(item));
      } else if let Some(out) = entry.idle_outcome() {
        ready = Some(out);
      } else if off {
        // Nothing queued and no arm can be requested, so this call falls back
        // instead of parking on a completion that cannot arrive.
        ready = Some(RecvmsgOutcome::Unsupported);
      }
    }
    if arm {
      inner.recvmsg_need_arm_li.push(key);
    }
    if let Some(out) = ready {
      this.parked = None;
      return Poll::Ready(out);
    }
    let Some(entry) = inner.recvmsg_slab.get_mut(key) else {
      this.parked = None;
      return Poll::Ready(RecvmsgOutcome::Closed);
    };
    entry.waker.park_next(&mut this.parked, cx.waker());
    Poll::Pending
  }
}

/// Resolves the `recvmsg` entry of `fd` and `pbuf`, preferring the cached key.
fn resolve_recvmsg_entry(
  inner: &DriverInner,
  cached: u64,
  fd: &SharedFd,
  pbuf: &Rc<PbufRing>,
) -> Option<ReadyKey> {
  if cached != 0 {
    let key = recvmsg_key(cached);
    if inner
      .recvmsg_slab
      .get(key)
      .is_some_and(|entry| entry.serves(fd, pbuf))
    {
      return Some(key);
    }
  }
  inner
    .recvmsg_slab
    .iter()
    .find_map(|(key, entry)| entry.serves(fd, pbuf).then_some(key))
}

impl Drop for UdpRecvmsgWait<'_> {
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
      |inner, key| {
        inner
          .recvmsg_slab
          .get_mut(key)
          .map(|entry| &mut entry.waker)
      },
      defer_parked_recvmsg_drop,
    );
  }
}

/// Receives one datagram through the socket's multishot `recvmsg` entry.
///
/// Reports `None` when this call has to continue through the single-shot
/// managed receive: a pool without a provided buffer ring, a block too small for
/// the kernel header, a loop that already retired the form, a ring that ran dry,
/// or another pool owning the socket's entry.
pub(super) async fn udp_recvmsg_managed(
  driver: &UringDriver,
  sock: &UringSock,
  pool: &UringBufPool,
) -> Option<IoResult<(UdpPktMeta, UringManagedBuf)>> {
  let (fd, fixed_idx) = match driver.sock_target_rc(sock) {
    Ok(target) => target,
    Err(err) => return Some(Err(err)),
  };
  let pbuf = pool.ensure_pbuf_ring()?;
  // A block that cannot carry the kernel header plus both reservations would
  // make the kernel reject every datagram of the entry. An incremental ring
  // keeps a selected block with the kernel and appends the next datagram behind
  // the previous one, while the completion parse reads one whole block from its
  // base, so such a pool stays on the single-shot managed receive.
  if !pbuf.is_active() || pbuf.is_inc() || (pbuf.buf_len() as usize) < RECVMSG_HEAD_RESERVE {
    return None;
  }
  // Blocks returned since the last turn become visible before the entry arms.
  pbuf.flush_tail();
  if driver.inner.borrow().recvmsg_multi_off {
    return None;
  }
  match UdpRecvmsgWait::new(
    &driver.inner,
    fd,
    fixed_idx,
    Rc::clone(&pbuf),
    sock.multi_slot(),
  )
  .await
  {
    RecvmsgOutcome::Datagram(RecvmsgItem { meta, buf }) => Some(Ok((meta, buf))),
    // The entry retired, or the loop already retired the form; the completion
    // recorded a loop-wide rejection itself, so this call only falls back.
    RecvmsgOutcome::Unsupported => None,
    // Another pool already owns the socket's multishot entry.
    RecvmsgOutcome::Busy => None,
    RecvmsgOutcome::Closed => Some(Err(closed_err())),
    RecvmsgOutcome::Err(err) => Some(Err(err)),
  }
}

/// The datagram pump tests cover the multishot machinery, which needs both the
/// datagram and the provided-buffer features.
#[cfg(all(test, not(miri), feature = "tcp"))]
#[path = "../../tests/unit/udp.rs"]
mod test;
