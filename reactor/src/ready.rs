//! Cached socket readiness and the generation-checked slot table.

#[cfg(feature = "udp")]
use std::net::SocketAddr;
use std::{
  cell::{Cell, RefCell},
  io,
  os::fd::{AsRawFd, OwnedFd, RawFd},
  ptr,
  rc::{Rc, Weak},
  task::{Context, Poll, Waker},
};

#[cfg(feature = "tcp")]
use hio_buf::SizeClass;
use hio_slab::{GEN_MAX, READY_PER_SEG, ReadyKey};
use hio_trait::{Domain, IoError, IoResult, SockType};

/// Cached readable bit: the kernel reported the socket readable.
pub const RD_READY: u8 = 1 << 0;
/// Cached writable bit: the kernel reported the socket writable.
pub const WR_READY: u8 = 1 << 1;
/// Peer half-close bit.
pub const RD_EOF: u8 = 1 << 2;
/// Error bit, including a rejected change report.
pub const RD_ERR: u8 = 1 << 3;
/// Optimistic readable bit set when a socket is adopted.
///
/// A fresh socket carries it so a plain read may reach the kernel before the
/// first readable report arrives. The managed receive never trusts it, because
/// that path rents its block from the byte hint the kernel delivered.
pub const RD_ASSUMED: u8 = 1 << 4;

/// Readiness a plain read accepts: a kernel report or the optimistic bit.
pub const READ_MASK: u8 = RD_READY | RD_ASSUMED | RD_EOF | RD_ERR;
/// Readiness the managed receive accepts: kernel-delivered bits only.
pub const READ_KERNEL_MASK: u8 = RD_READY | RD_EOF | RD_ERR;

/// Bit of [`SockReady::interest_mode`]: the kernel holds the writable interest.
pub const INTEREST_WRITE: u8 = 1 << 0;
/// Bit of [`SockReady::interest_mode`]: the kernel holds an edge-triggered read.
pub const INTEREST_ET: u8 = 1 << 1;

/// Bit of a pending interest error still owed to the readable side.
const ERR_SIDE_RD: u8 = 1 << 0;
/// Bit of a pending interest error still owed to the writable side.
const ERR_SIDE_WR: u8 = 1 << 1;

/// Low bits of [`SockReady::rd_class`] that hold the size-class tier.
#[cfg(feature = "tcp")]
const CLASS_TIER_MASK: u8 = 0b111;
/// One unit of the consecutive-short-read counter in [`SockReady::rd_class`].
#[cfg(feature = "tcp")]
const SHORT_READ_STEP: u8 = 1 << 3;
/// Consecutive short reads that step the size class down once.
#[cfg(feature = "tcp")]
const SHORT_READ_MIN: u8 = 3;
/// Tier a fresh socket starts from: 4 KiB.
#[cfg(feature = "tcp")]
const CLASS_TIER_DEFAULT: u8 = SizeClass::K4 as u8;

/// Readiness report of one kernel event.
///
/// Each backend decodes its native event into this shape, so the cache and the
/// waker policy stay identical across loops.
#[derive(Clone, Copy)]
pub struct ReadyEvent {
  /// The kernel reported the read side ready.
  pub readable: bool,
  /// The kernel reported the write side ready.
  pub writable: bool,
  /// The peer half-closed or the stream ended.
  pub eof: bool,
  /// The kernel reported a pending error.
  pub err: bool,
  /// Readable byte count the event carried or announced.
  pub hint: Option<u32>,
}

impl ReadyEvent {
  /// Report that names no side at all.
  pub const EMPTY: Self = Self {
    readable: false,
    writable: false,
    eof: false,
    err: false,
    hint: None,
  };
}

/// Waiters parked on one readiness side of a socket.
///
/// Two tasks may wait on the same side, for example concurrent accepts on one
/// listener or a split stream reader. The first waiter stays inline, so the
/// common single-waiter socket allocates nothing, and a second concurrent waiter
/// spills into the vector instead of overwriting the first and losing its wake.
#[derive(Default)]
pub(crate) struct WakerLi {
  /// Waker of the first parked task, stored without an allocation.
  first: Option<Waker>,
  /// Additional parked tasks; empty for the common single-waiter side.
  rest_li: Vec<Waker>,
}

/// Whether two waker handles provably name one task.
///
/// Merging needs [`Waker::will_wake`], or an equal `data` payload under an
/// equal vtable pointer. The vtable guard keeps the payload meaningful: one
/// vtable gives `data` one interpretation, and under the executor's dedicated
/// poll vtable that interpretation is the task header. A bare `data` match
/// across different vtables proves nothing — a foreign executor may hand the
/// same static payload to unrelated tasks — so such handles never merge.
#[inline]
fn same_task(old: &Waker, waker: &Waker) -> bool {
  old.will_wake(waker) || (ptr::eq(old.vtable(), waker.vtable()) && old.data() == waker.data())
}

impl WakerLi {
  /// Registers `waker` unless this side already holds an entry for its task.
  ///
  /// Two handles merge only when they provably name one task: either
  /// [`Waker::will_wake`] says so, or both handles were built under the same
  /// vtable and carry the same `data` payload. The vtable guard is what keeps
  /// `data` meaningful. The workspace executor polls every task with its
  /// `TaskHdr` pointer under one dedicated vtable, so the re-polls of one task
  /// collapse onto one entry and a single wake reaches the task once. A waker
  /// from another executor may attach any meaning to `data` — `Waker::noop`
  /// shares one static payload across every caller — so a bare `data` match
  /// across different vtables would merge unrelated tasks and lose their
  /// wakes.
  ///
  /// A merged entry keeps the handle it already holds, so nothing is dropped
  /// inside the method: this runs under the `RefCell` borrow of the side's
  /// waiter list, and a waker destructor that synchronously polls the same
  /// socket would re-enter that borrow. Stored wakers leave only through
  /// [`WakerLi::take_all`], outside the borrow.
  fn park(&mut self, waker: &Waker) {
    if self
      .first
      .iter_mut()
      .chain(self.rest_li.iter_mut())
      .any(|old| same_task(old, waker))
    {
      return;
    }
    match self.first {
      None => self.first = Some(waker.clone()),
      Some(_) => self.rest_li.push(waker.clone()),
    }
  }

  /// Moves every parked waker into `out`, leaving this side empty.
  fn take_all(&mut self, out: &mut Vec<Waker>) {
    out.extend(self.first.take());
    out.append(&mut self.rest_li);
  }

  /// Whether any task is parked on this side.
  #[inline]
  fn is_empty(&self) -> bool {
    self.first.is_none() && self.rest_li.is_empty()
  }
}

/// Single-core readiness of one socket.
///
/// The handle lives on its loop thread and owns its cached bits, so a hot path
/// reads the mask straight from the handle instead of borrowing the driver or
/// walking a table. The loop keeps one weak slot per key only to resolve a
/// kernel event back to this state. The value is `!Send + !Sync` through the
/// cell and waker containers it holds.
pub struct SockReady {
  /// Cached readiness bits.
  pub(crate) mask: Cell<u8>,
  /// Readable byte count reported by the last readiness event.
  pub(crate) rd_hint: Cell<u32>,
  /// Descriptor the readiness belongs to, used to size a managed receive.
  pub(crate) fd: Cell<RawFd>,
  /// Descriptor the handle owns, taken away by a close.
  owned_fd: RefCell<Option<OwnedFd>>,
  /// Address family the socket was opened with.
  domain: Domain,
  /// Transport kind the socket was opened with.
  sock_type: SockType,
  /// Loop key of this socket, used to modify its interest.
  pub(crate) key: Cell<ReadyKey>,
  /// Set once the kernel accepted the registration of this socket.
  pub(crate) registered: Cell<bool>,
  /// Whether the writable interest is currently armed.
  pub(crate) wr_armed: Cell<bool>,
  /// Interest mode the kernel currently holds for this socket.
  ///
  /// Bits are [`INTEREST_WRITE`] and [`INTEREST_ET`]. The loop consults it so a
  /// `EPOLL_CTL_MOD` runs only when the registered mode really changes, never
  /// once per message.
  pub(crate) interest_mode: Cell<u8>,
  /// Error code of an interest change the kernel rejected, together with the
  /// sides that have not reported it yet.
  ///
  /// Both parked sides observe the failure, and each one consumes only its own
  /// bit, so a rejected change wakes the reader and the writer instead of
  /// letting the first poll swallow the error. A side that never polls keeps
  /// its bit, so its first later poll still reports the rejected change rather
  /// than trusting an interest of unknown state.
  pub(crate) interest_err: Cell<Option<(i32, u8)>>,
  /// Low three bits hold the `SizeClass` discriminant; upper bits count consecutive short reads.
  #[cfg(feature = "tcp")]
  pub(crate) rd_class: Cell<u8>,
  /// Cached Linux UDP GSO probe state (`0` unknown, `1` ok, `2` off).
  #[cfg(all(target_os = "linux", feature = "udp"))]
  pub(crate) gso_state: Cell<u8>,
  /// Peer of a connected datagram socket, or `None` while unconnected.
  ///
  /// [`crate::udp::udp_connect`] keeps it exact, so a batched send validates
  /// its destinations without a `getpeername` per call. A caller that connects
  /// the bare descriptor through `AsRawFd` bypasses the cache, so such a socket
  /// must go through [`crate::udp::udp_connect`] to keep the validation exact.
  #[cfg(feature = "udp")]
  pub(crate) peer: Cell<Option<SocketAddr>>,
  /// Set once the handle is closed; a parked waiter reports `EBADF`.
  pub(crate) closed: Cell<bool>,
  /// Tasks parked on the readable side.
  pub(crate) rd_waker: RefCell<WakerLi>,
  /// Tasks parked on the writable side.
  pub(crate) wr_waker: RefCell<WakerLi>,
}

impl SockReady {
  /// State of a freshly adopted socket.
  ///
  /// Write readiness is assumed, because a fresh socket normally accepts a
  /// first byte; read readiness is only assumed for the plain read path, while
  /// the managed receive waits for the kernel byte hint.
  #[inline]
  pub fn new(fd: OwnedFd, domain: Domain, sock_type: SockType) -> Self {
    let raw_fd = fd.as_raw_fd();
    Self {
      mask: Cell::new(WR_READY | RD_ASSUMED),
      rd_hint: Cell::new(0),
      fd: Cell::new(raw_fd),
      owned_fd: RefCell::new(Some(fd)),
      domain,
      sock_type,
      key: Cell::new(ReadyKey::new(0, 0)),
      registered: Cell::new(false),
      wr_armed: Cell::new(false),
      interest_mode: Cell::new(0),
      interest_err: Cell::new(None),
      #[cfg(feature = "tcp")]
      rd_class: Cell::new(CLASS_TIER_DEFAULT),
      #[cfg(all(target_os = "linux", feature = "udp"))]
      gso_state: Cell::new(0),
      #[cfg(feature = "udp")]
      peer: Cell::new(None),
      closed: Cell::new(false),
      rd_waker: RefCell::new(WakerLi::default()),
      wr_waker: RefCell::new(WakerLi::default()),
    }
  }

  /// Readiness state without an owning descriptor.
  ///
  /// A table-only view has no descriptor to report and no interest to change,
  /// which keeps diagnostics and tests free of a live socket.
  #[inline]
  pub fn detached(domain: Domain, sock_type: SockType) -> Self {
    Self {
      mask: Cell::new(WR_READY | RD_ASSUMED),
      rd_hint: Cell::new(0),
      fd: Cell::new(-1),
      owned_fd: RefCell::new(None),
      domain,
      sock_type,
      key: Cell::new(ReadyKey::new(0, 0)),
      registered: Cell::new(false),
      wr_armed: Cell::new(false),
      interest_mode: Cell::new(0),
      interest_err: Cell::new(None),
      #[cfg(feature = "tcp")]
      rd_class: Cell::new(CLASS_TIER_DEFAULT),
      #[cfg(all(target_os = "linux", feature = "udp"))]
      gso_state: Cell::new(0),
      #[cfg(feature = "udp")]
      peer: Cell::new(None),
      closed: Cell::new(false),
      rd_waker: RefCell::new(WakerLi::default()),
      wr_waker: RefCell::new(WakerLi::default()),
    }
  }

  /// Peer cached for a connected datagram socket.
  #[cfg(feature = "udp")]
  #[inline]
  pub(crate) fn cached_peer(&self) -> Option<SocketAddr> {
    self.peer.get()
  }

  /// Records the peer a datagram socket is fixed to, or clears it.
  #[cfg(feature = "udp")]
  #[inline]
  pub(crate) fn set_cached_peer(&self, peer: Option<SocketAddr>) {
    self.peer.set(peer);
  }

  /// Records the loop key assigned at adoption.
  #[inline]
  pub(crate) fn set_key(&self, key: ReadyKey) {
    self.key.set(key);
  }

  /// Loop key of this socket.
  #[inline]
  pub fn key(&self) -> ReadyKey {
    self.key.get()
  }

  /// Descriptor of this socket, or `-1` once closed.
  #[inline]
  pub fn raw_fd(&self) -> RawFd {
    self.fd.get()
  }

  /// Address family of this socket.
  #[inline]
  pub fn domain(&self) -> Domain {
    self.domain
  }

  /// Transport kind of this socket.
  #[inline]
  pub fn sock_type(&self) -> SockType {
    self.sock_type
  }

  /// Takes the owning descriptor, leaving this state without one.
  #[inline]
  pub(crate) fn take_fd(&self) -> Option<OwnedFd> {
    let fd = self.owned_fd.borrow_mut().take();
    self.fd.set(-1);
    fd
  }

  /// Whether the kernel already accepted this socket's registration.
  #[inline]
  pub fn registered(&self) -> bool {
    self.registered.get()
  }

  /// Records that the kernel accepted this socket's registration.
  #[inline]
  pub fn set_registered(&self, registered: bool) {
    self.registered.set(registered);
  }

  /// Whether a writer is parked on this socket.
  #[inline]
  pub fn has_write_waiter(&self) -> bool {
    !self.wr_waker.borrow().is_empty()
  }

  /// Interest mode the kernel currently holds for this socket.
  #[inline]
  pub fn interest_mode(&self) -> u8 {
    self.interest_mode.get()
  }

  /// Records the interest mode the kernel accepted.
  #[inline]
  pub fn set_interest_mode(&self, mode: u8) {
    self.interest_mode.set(mode);
  }

  /// Records that the kernel accepted the writable interest.
  #[inline]
  pub fn mark_write_armed(&self) {
    self.wr_armed.set(true);
    self
      .interest_mode
      .set(self.interest_mode.get() | INTEREST_WRITE);
  }

  /// Clears the armed flag after the interest was dropped for this socket.
  #[inline]
  pub fn mark_write_disarmed(&self) {
    self.wr_armed.set(false);
    self
      .interest_mode
      .set(self.interest_mode.get() & !INTEREST_WRITE);
  }

  /// Clears cached readiness after the kernel rejected an interest change.
  ///
  /// A rejected `EPOLL_CTL_MOD` leaves the interest the kernel actually holds
  /// unknown, so no cached ready bit may be trusted: every bit is dropped and the
  /// recorded interest mode is forgotten, which makes the next arm re-issue the
  /// kernel change instead of trusting a mode the kernel never applied. The next
  /// poll of either side then reports `code` instead of parking on a bit the
  /// kernel never armed or treating the failure as readiness.
  pub fn note_interest_error(&self, code: i32, out: &mut Vec<Waker>) {
    self.mask.set(0);
    self.interest_mode.set(0);
    self.wr_armed.set(false);
    self
      .interest_err
      .set(Some((code, ERR_SIDE_RD | ERR_SIDE_WR)));
    self.take_waker(out);
  }

  /// Drops the cached readiness a retry proved stale after an `EAGAIN`.
  ///
  /// `clear_read` names the consuming side's retry mask. An `EAGAIN` proves no
  /// error and no end of stream are pending right now, so the `RD_ERR`/`RD_EOF`
  /// bits that mask keeps would otherwise satisfy the next readiness probe and
  /// spin on repeated `EAGAIN` without ever parking.
  #[inline]
  pub(crate) fn note_eagain(&self, clear_read: u8) {
    self.clear(clear_read | RD_ERR | RD_EOF);
  }

  /// Size class the next managed read rents.
  #[cfg(feature = "tcp")]
  #[inline]
  pub(crate) fn rd_size_class(&self) -> SizeClass {
    match self.rd_class.get() & CLASS_TIER_MASK {
      0 => SizeClass::K1,
      1 => SizeClass::K2,
      2 => SizeClass::K4,
      3 => SizeClass::K16,
      _ => SizeClass::K64,
    }
  }

  /// Updates the size class after one managed read.
  ///
  /// A block filled to its whole capacity upgrades one tier, because the peer
  /// probably has at least that much queued. A run of short reads below one K1
  /// block steps the tier back down; any middle-sized read resets the run
  /// without changing the tier. `EAGAIN` never reaches this method, so a park
  /// always holds the current tier.
  #[cfg(feature = "tcp")]
  pub(crate) fn note_recv_class(&self, read: usize, cap: usize) {
    let raw = self.rd_class.get();
    let tier = raw & CLASS_TIER_MASK;
    if read != 0 && read == cap {
      self
        .rd_class
        .set(tier.saturating_add(1).min(SizeClass::K64 as u8));
      return;
    }
    if read != 0 && read < SizeClass::K1.block_size() {
      let short = raw >> 3;
      if short + 1 >= SHORT_READ_MIN {
        self.rd_class.set(tier.saturating_sub(1));
      } else {
        self.rd_class.set(tier | ((short + 1) * SHORT_READ_STEP));
      }
      return;
    }
    // A middle-sized read or end of stream proves nothing about the class, so
    // keep the tier and break the short run.
    self.rd_class.set(tier);
  }

  /// Whether any bit of `mask` is cached.
  #[inline]
  pub fn has(&self, mask: u8) -> bool {
    self.mask.get() & mask != 0
  }

  /// Drops every bit of `mask` from the cache.
  #[inline]
  pub fn clear(&self, mask: u8) {
    self.mask.set(self.mask.get() & !mask);
  }

  /// Whether a rejected interest change still owes the readable side an error.
  ///
  /// A cached ready bit would let a speculative read run first, so the read
  /// path asks this before it trusts the bit and skips the poll.
  #[cfg(feature = "tcp")]
  #[inline]
  pub(crate) fn rd_interest_err(&self) -> bool {
    self
      .interest_err
      .get()
      .is_some_and(|(_, side)| side & ERR_SIDE_RD != 0)
  }

  /// Takes the readable byte count of the last event, leaving zero behind.
  #[cfg(feature = "tcp")]
  #[inline]
  pub(crate) fn take_rd_hint(&self) -> u32 {
    self.rd_hint.replace(0)
  }

  /// Applies one readiness report and moves every woken waiter into `out`.
  ///
  /// A readable report supersedes the optimistic read bit: only a byte count
  /// the kernel actually reported may size a managed receive. `write_mask`
  /// names the bits that satisfy a writer; it differs per loop because a peer
  /// half-close says nothing about the local write side on Linux while Darwin
  /// reports it together with writability.
  pub fn on_event(&self, ev: ReadyEvent, write_mask: u8, out: &mut Vec<Waker>) {
    let mut hit_mask = 0;
    if ev.readable {
      self.mask.set(self.mask.get() & !RD_ASSUMED);
      hit_mask |= RD_READY;
    }
    if ev.writable {
      hit_mask |= WR_READY;
    }
    if ev.eof {
      hit_mask |= RD_EOF;
    }
    if ev.err {
      hit_mask |= RD_ERR;
    }
    self.mask.set(self.mask.get() | hit_mask);
    if let Some(hint) = ev.hint {
      self.rd_hint.set(hint);
    }
    if hit_mask & READ_KERNEL_MASK != 0 {
      self.rd_waker.borrow_mut().take_all(out);
    }
    if hit_mask & write_mask != 0 {
      self.wr_waker.borrow_mut().take_all(out);
    }
  }

  /// Marks a rejected change and moves every released waiter into `out`.
  pub fn on_error(&self, out: &mut Vec<Waker>) {
    self.mask.set(self.mask.get() | RD_ERR);
    self.take_waker(out);
  }

  /// Marks the handle closed and moves every parked waiter into `out`.
  ///
  /// The owning loop calls this when it is destroyed: no kernel readiness can
  /// ever be delivered again, so every remaining handle observes `EBADF` on its
  /// next poll instead of parking forever on a dead owner.
  pub fn mark_closed(&self, out: &mut Vec<Waker>) {
    self.closed.set(true);
    self.take_waker(out);
  }

  /// Moves every parked waiter of both sides into `out`.
  pub fn take_waker(&self, out: &mut Vec<Waker>) {
    self.rd_waker.borrow_mut().take_all(out);
    self.wr_waker.borrow_mut().take_all(out);
  }

  /// Polls one side of the socket.
  fn poll_side(
    &self,
    cx: &mut Context<'_>,
    mask: u8,
    side: u8,
    waker: &RefCell<WakerLi>,
  ) -> Poll<IoResult<u8>> {
    if self.closed.get() {
      return Poll::Ready(Err(IoError::closed()));
    }
    // A rejected interest change is reported once to each side: the first poll
    // of a side consumes that side's bit, while the other side still receives
    // the failure instead of parking on a descriptor the kernel never armed.
    if let Some((code, side_mask)) = self.interest_err.get()
      && side_mask & side != 0
    {
      let left = side_mask & !side;
      self.interest_err.set((left != 0).then_some((code, left)));
      return Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(code))));
    }
    let cur = self.mask.get();
    if cur & mask != 0 {
      return Poll::Ready(Ok(cur));
    }
    // The park merges into the entry it matches and never drops a waker under
    // the borrow, so its destructor cannot re-enter this socket here.
    waker.borrow_mut().park(cx.waker());
    Poll::Pending
  }

  /// Polls the readable side for any bit of `mask`.
  #[inline]
  pub fn poll_read(&self, cx: &mut Context<'_>, mask: u8) -> Poll<IoResult<u8>> {
    self.poll_side(cx, mask, ERR_SIDE_RD, &self.rd_waker)
  }

  /// Polls the writable side.
  #[inline]
  pub fn poll_write(&self, cx: &mut Context<'_>, write_mask: u8) -> Poll<IoResult<u8>> {
    self.poll_side(cx, write_mask, ERR_SIDE_WR, &self.wr_waker)
  }
}

/// One generation-guarded slot of the per-socket readiness table.
struct SockSlot {
  /// Generation of the live key, or zero while the slot is free.
  key_gen: u32,
  /// Generation the next handout at this index returns.
  next_gen: u32,
  /// Socket that owns the slot while it is live.
  ready: Weak<SockReady>,
}

impl SockSlot {
  /// A free slot whose next handout carries `next_gen`.
  const fn new(next_gen: u32) -> Self {
    Self {
      key_gen: 0,
      next_gen,
      ready: Weak::new(),
    }
  }
}

/// One segment of the readiness table, matching [`READY_PER_SEG`].
#[derive(Clone, Copy)]
struct ReadySeg {
  /// Slots of the segment currently live.
  live: u16,
  /// Whether the segment counts toward [`SockReadyTable::live_seg_cnt`].
  open: bool,
}

/// Generation-checked map from a kernel user value to one socket's readiness.
///
/// The hot paths never consult this table: each socket owns its [`SockReady`]
/// directly. Only event dispatch, adoption and release touch the slots, and
/// each slot keeps a weak handle so a socket dropped without a release cannot
/// keep its state alive.
pub struct SockReadyTable {
  /// Slots of every open segment, in index order.
  slot_li: Vec<SockSlot>,
  /// Open accounting of every segment.
  seg_li: Vec<ReadySeg>,
  /// Indices of the slots a registration may claim.
  free_li: Vec<u32>,
  /// Slots currently bound to a live socket.
  live_cnt: usize,
  /// Segments currently open, including fully free ones not yet reclaimed.
  live_seg_cnt: usize,
  /// Open segments that hold no live slot, which the idle pass may close.
  idle_seg_cnt: usize,
  /// Generation every newly opened segment starts from.
  ///
  /// A closed trailing segment takes its slots and free indices away; a later
  /// segment opened at the same array position must hand out keys above every
  /// generation the removed slots ever carried, so a stale kernel event cannot
  /// resolve to a recycled slot.
  gen_floor: u32,
}

impl SockReadyTable {
  /// Empty table that opens its first segment on demand.
  #[inline]
  pub fn new() -> Self {
    Self {
      slot_li: Vec::new(),
      seg_li: Vec::new(),
      free_li: Vec::new(),
      live_cnt: 0,
      live_seg_cnt: 0,
      idle_seg_cnt: 0,
      gen_floor: 1,
    }
  }

  /// Hands out one slot and binds it to `ready`.
  pub fn register(&mut self, ready: Weak<SockReady>) -> ReadyKey {
    let idx = match self.free_li.pop() {
      Some(idx) => idx,
      None => self.open_seg(),
    };
    let seg_idx = idx as usize / READY_PER_SEG;
    let seg = &mut self.seg_li[seg_idx];
    if !seg.open {
      seg.open = true;
      self.live_seg_cnt += 1;
    } else if seg.live == 0 {
      // A fully free segment kept open by the last idle pass receives its
      // first live slot again, so it stops being reclaimable.
      self.idle_seg_cnt -= 1;
    }
    seg.live += 1;
    let slot = &mut self.slot_li[idx as usize];
    let key = ReadyKey::new(idx, slot.next_gen);
    slot.key_gen = key.r#gen;
    // A slot handed out at the last generation is retired on release instead
    // of wrapping back to a key a stale kernel event could still carry.
    if slot.next_gen < GEN_MAX {
      slot.next_gen += 1;
    }
    slot.ready = ready;
    self.live_cnt += 1;
    key
  }

  /// Opens one segment and returns its first slot index.
  fn open_seg(&mut self) -> u32 {
    let base = self.slot_li.len() as u32;
    debug_assert_eq!(
      (base as usize) / READY_PER_SEG,
      self.seg_li.len(),
      "slots must grow in whole segments"
    );
    self
      .slot_li
      .extend((0..READY_PER_SEG).map(|_| SockSlot::new(self.gen_floor)));
    self.seg_li.push(ReadySeg {
      live: 0,
      open: false,
    });
    // `base` is handed back as the new slot, so it must never enter the claim
    // list: pushing the whole range would leave `base` on top, and the next
    // registration would pop it and overwrite this very slot. Push the rest in
    // reverse so the lowest remaining index leaves the list first.
    self
      .free_li
      .extend(((base + 1)..base + READY_PER_SEG as u32).rev());
    base
  }

  /// Releases the live slot named by `key`.
  pub fn unregister(&mut self, key: ReadyKey) -> bool {
    let Some(slot) = self.slot_li.get_mut(key.idx as usize) else {
      return false;
    };
    if slot.key_gen == 0 || slot.key_gen != key.r#gen {
      return false;
    }
    slot.key_gen = 0;
    slot.ready = Weak::new();
    self.live_cnt -= 1;
    let seg = &mut self.seg_li[key.idx as usize / READY_PER_SEG];
    seg.live -= 1;
    if seg.open && seg.live == 0 {
      self.idle_seg_cnt += 1;
    }
    if key.r#gen < GEN_MAX {
      self.free_li.push(key.idx);
    }
    true
  }

  /// Upgrades the live slot named by `key`.
  #[inline]
  pub fn lookup(&self, key: ReadyKey) -> Option<Rc<SockReady>> {
    if key.r#gen == 0 {
      return None;
    }
    let slot = self.slot_li.get(key.idx as usize)?;
    if slot.key_gen != key.r#gen {
      return None;
    }
    slot.ready.upgrade()
  }

  /// Marks every live socket closed and moves the wakers of parked waiters into
  /// `out`.
  ///
  /// The owning loop calls this while it is being destroyed: nothing can arm or
  /// deliver kernel readiness after that, so a residual handle must report
  /// `EBADF` on its next poll instead of parking forever on a dead owner.
  pub fn close_all(&mut self, out: &mut Vec<Waker>) {
    for slot in &self.slot_li {
      if slot.key_gen == 0 {
        continue;
      }
      if let Some(ready) = slot.ready.upgrade() {
        ready.mark_closed(out);
      }
    }
  }

  /// Drops fully free segments and reports how many closed.
  ///
  /// A segment whose slots used every generation can never hand out a fresh key
  /// again, so it is retired: once its last live slot is released the segment
  /// closes and a trailing one leaves the table. Its slot indices are not
  /// returned to `free_li`, because a key at `GEN_MAX` must never be handed out
  /// a second time while a stale kernel event could still carry it. Reaching
  /// that point takes `GEN_MAX` reuses of one index, and only that index is
  /// lost, so the table's usable capacity is bounded by one slot per
  /// `GEN_MAX` registrations at the same position.
  pub fn reclaim_idle(&mut self) -> usize {
    let mut keep_seg = 0;
    let mut closed_cnt = 0;
    for (seg_idx, seg) in self.seg_li.iter_mut().enumerate() {
      if seg.open && seg.live == 0 {
        let slot_base = seg_idx * READY_PER_SEG;
        let mut seg_gen = 0;
        for slot in &self.slot_li[slot_base..slot_base + READY_PER_SEG] {
          seg_gen = seg_gen.max(slot.next_gen);
        }
        // A segment whose generations are exhausted cannot seed a fresh floor,
        // so the floor keeps the highest floor a still-usable segment reported.
        if seg_gen < GEN_MAX {
          self.gen_floor = self.gen_floor.max(seg_gen);
        }
        seg.open = false;
        self.live_seg_cnt -= 1;
        self.idle_seg_cnt -= 1;
        closed_cnt += 1;
      }
      if seg.open {
        keep_seg = seg_idx + 1;
      }
    }
    // A closed trailing segment leaves the slot array, and its free indices
    // leave the claim list with it.
    if keep_seg < self.seg_li.len() {
      self.seg_li.truncate(keep_seg);
      self.slot_li.truncate(keep_seg * READY_PER_SEG);
      let slot_cap = (keep_seg * READY_PER_SEG) as u32;
      self.free_li.retain(|&idx| idx < slot_cap);
    }
    closed_cnt
  }

  /// Slots currently bound to a live socket.
  #[inline]
  pub fn live_cnt(&self) -> usize {
    self.live_cnt
  }

  /// Segments currently open.
  #[inline]
  pub fn live_seg_cnt(&self) -> usize {
    self.live_seg_cnt
  }

  /// Whether an open segment holds no live slot.
  #[inline]
  pub fn has_idle_seg(&self) -> bool {
    self.idle_seg_cnt > 0
  }
}

impl Default for SockReadyTable {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

#[cfg(test)]
mod test {
  use super::*;

  /// Stand-in readiness state bound to one table slot.
  fn sock_ready() -> Rc<SockReady> {
    Rc::new(SockReady::detached(Domain::V4, SockType::Stream))
  }

  #[test]
  fn key_differs_across_segment() {
    // The extra two slots force a third, partial segment past the two full ones.
    let sock_cnt = READY_PER_SEG * 2 + 2;
    let mut table = SockReadyTable::new();
    let mut ready_li = Vec::with_capacity(sock_cnt);
    let mut key_li = Vec::with_capacity(sock_cnt);
    for _ in 0..sock_cnt {
      let ready = sock_ready();
      key_li.push(table.register(Rc::downgrade(&ready)));
      ready_li.push(ready);
    }
    assert_eq!(table.live_cnt(), sock_cnt, "every registration stays live");
    assert_eq!(
      table.live_seg_cnt(),
      3,
      "three segments must cover the registrations"
    );
    // A handout that also left its index in the claim list would hand the same
    // slot to the next registration and overwrite the first socket.
    let mut udata_li: Vec<u64> = key_li.iter().map(|key| key.encode()).collect();
    udata_li.sort_unstable();
    udata_li.dedup();
    assert_eq!(
      udata_li.len(),
      sock_cnt,
      "consecutive registrations must never share a slot"
    );
    for (idx, (key, ready)) in key_li.iter().zip(&ready_li).enumerate() {
      assert_eq!(key.idx as usize, idx, "slots are handed out in order");
      let bound = table.lookup(*key).expect("a live key must resolve");
      assert!(
        Rc::ptr_eq(&bound, ready),
        "a key must resolve to the socket it was handed to"
      );
    }
    for key in &key_li {
      assert!(table.unregister(*key), "a live key must be released");
    }
    assert_eq!(table.live_cnt(), 0, "every slot must be released");
    assert!(
      key_li.iter().all(|key| table.lookup(*key).is_none()),
      "a released key must never resolve again"
    );
    assert_eq!(
      table.reclaim_idle(),
      3,
      "the idle pass closes every segment"
    );
    assert_eq!(table.live_seg_cnt(), 0, "no segment stays open");
    assert!(table.slot_li.is_empty(), "the slot array is truncated");
    assert!(table.free_li.is_empty(), "no stale index stays claimable");
  }

  #[test]
  fn slot_reuse_advances_the_generation() {
    let mut table = SockReadyTable::new();
    let ready = sock_ready();
    let first = table.register(Rc::downgrade(&ready));
    assert_eq!(first.idx, 0, "the first handout is the segment base");
    assert_eq!(first.r#gen, 1, "the first key carries generation one");
    table.unregister(first);
    let second = sock_ready();
    let next = table.register(Rc::downgrade(&second));
    assert_eq!(next.idx, first.idx, "the freed slot is reused first");
    assert_ne!(next.r#gen, first.r#gen, "reuse must advance the generation");
    assert!(
      table.lookup(first).is_none(),
      "a stale key must not resolve to the new socket"
    );
    assert!(
      Rc::ptr_eq(
        &table.lookup(next).expect("the fresh key must resolve"),
        &second
      ),
      "the fresh key must resolve to its own socket"
    );
    assert!(
      !table.unregister(first),
      "a stale key must not free a live slot"
    );
    assert_eq!(table.live_cnt(), 1, "the stale release changes nothing");
  }

  #[test]
  #[cfg(feature = "tcp")]
  fn event_bit_follows_the_report() {
    let ready = SockReady::detached(Domain::V4, SockType::Stream);
    ready.clear(!0);
    let mut waker_li = Vec::new();
    ready.on_event(
      ReadyEvent {
        readable: true,
        writable: false,
        eof: true,
        err: false,
        hint: Some(12),
      },
      0,
      &mut waker_li,
    );
    assert!(waker_li.is_empty(), "no waiter was parked");
    assert!(ready.has(READ_KERNEL_MASK), "the read side must be cached");
    assert!(ready.has(RD_EOF), "the half-close must be cached");
    assert_eq!(ready.take_rd_hint(), 12, "the hint must be stored");
    assert_eq!(ready.take_rd_hint(), 0, "the hint must be taken once");
  }

  #[test]
  fn rejected_change_wakes_reader_and_writer() {
    let ready = SockReady::detached(Domain::V4, SockType::Stream);
    ready.rd_waker.borrow_mut().park(Waker::noop());
    ready.wr_waker.borrow_mut().park(Waker::noop());
    let mut waker_li = Vec::new();
    ready.on_error(&mut waker_li);
    assert_eq!(waker_li.len(), 2);
    assert!(ready.has(RD_ERR), "the error must be cached");
  }

  #[test]
  fn interest_mode_tracks_the_kernel_registration() {
    let ready = SockReady::detached(Domain::V4, SockType::Stream);
    ready.set_interest_mode(INTEREST_ET);
    ready.mark_write_armed();
    assert_eq!(
      ready.interest_mode(),
      INTEREST_ET | INTEREST_WRITE,
      "arming the write side must keep the edge-triggered read bit"
    );
    ready.mark_write_disarmed();
    assert_eq!(
      ready.interest_mode(),
      INTEREST_ET,
      "dropping the write interest must leave the read mode alone"
    );
  }

  #[test]
  fn rejected_interest_clears_ready_bits_and_reports_the_error() {
    let ready = SockReady::detached(Domain::V4, SockType::Stream);
    let mut waker_li = Vec::new();
    ready.on_event(
      ReadyEvent {
        readable: true,
        writable: true,
        eof: true,
        err: false,
        hint: None,
      },
      0,
      &mut waker_li,
    );
    assert!(
      ready.has(RD_READY | WR_READY | RD_EOF),
      "the report must be cached"
    );
    ready.set_interest_mode(INTEREST_ET);
    ready.rd_waker.borrow_mut().park(Waker::noop());
    ready.note_interest_error(libc::EPERM, &mut waker_li);
    assert_eq!(waker_li.len(), 1, "only the parked reader was released");
    assert!(
      !ready.has(RD_READY | WR_READY | RD_ASSUMED | RD_EOF),
      "a rejected change must drop every cached ready bit"
    );
    assert_eq!(
      ready.interest_mode(),
      0,
      "an unknown kernel interest must be forgotten so the next arm re-issues it"
    );
    let mut cx = Context::from_waker(Waker::noop());
    match ready.poll_read(&mut cx, READ_MASK) {
      Poll::Ready(Err(err)) => assert_eq!(
        err.raw_os_error(),
        Some(libc::EPERM),
        "the next poll must report the rejected change"
      ),
      _ => panic!("a rejected interest must fail the next poll"),
    }
    assert!(
      ready.poll_read(&mut cx, READ_MASK).is_pending(),
      "the failure is reported exactly once"
    );
  }

  #[cfg(feature = "tcp")]
  #[test]
  fn size_class_upgrades_on_a_full_block_and_saturates() {
    let ready = SockReady::detached(Domain::V4, SockType::Stream);
    assert_eq!(
      ready.rd_size_class(),
      SizeClass::K4,
      "a fresh socket starts at 4 KiB"
    );
    ready.note_recv_class(SizeClass::K4.block_size(), SizeClass::K4.block_size());
    assert_eq!(ready.rd_size_class(), SizeClass::K16);
    ready.note_recv_class(SizeClass::K16.block_size(), SizeClass::K16.block_size());
    assert_eq!(ready.rd_size_class(), SizeClass::K64);
    ready.note_recv_class(SizeClass::K64.block_size(), SizeClass::K64.block_size());
    assert_eq!(
      ready.rd_size_class(),
      SizeClass::K64,
      "the largest class must saturate instead of wrapping"
    );
  }

  #[cfg(feature = "tcp")]
  #[test]
  fn size_class_downgrades_after_consecutive_short_reads() {
    let ready = SockReady::detached(Domain::V4, SockType::Stream);
    let short = 64;
    let cap = SizeClass::K4.block_size();
    // Two short reads are not yet a run.
    ready.note_recv_class(short, cap);
    ready.note_recv_class(short, cap);
    assert_eq!(ready.rd_size_class(), SizeClass::K4);
    // The third short read steps one tier down.
    ready.note_recv_class(short, cap);
    assert_eq!(ready.rd_size_class(), SizeClass::K2);
    // A middle-sized read breaks the run without changing the tier.
    ready.note_recv_class(SizeClass::K1.block_size() + 1, cap);
    assert_eq!(ready.rd_size_class(), SizeClass::K2);
    ready.note_recv_class(short, cap);
    ready.note_recv_class(short, cap);
    assert_eq!(
      ready.rd_size_class(),
      SizeClass::K2,
      "the run must restart after a middle-sized read"
    );
    ready.note_recv_class(short, cap);
    assert_eq!(ready.rd_size_class(), SizeClass::K1);
    for _ in 0..8 {
      ready.note_recv_class(short, cap);
    }
    assert_eq!(
      ready.rd_size_class(),
      SizeClass::K1,
      "the smallest class must saturate instead of wrapping"
    );
  }

  /// Re-parks of one task under the executor's poll vtable collapse onto one
  /// entry, and a genuinely different task keeps its own.
  #[test]
  fn park_merges_only_handles_that_name_one_task() {
    use core::task::{RawWaker, RawWakerVTable};

    // Two stand-in task identities plus the two vtable shapes of the executor.
    // The identities are two live allocations, so their addresses are guaranteed
    // to differ: two zero-initialized `static`s may be merged into one address,
    // which would make the fixture prove nothing. They are boxes rather than
    // leaked ones because the waker vtables below never dereference `data`, so
    // the boxes may drop at the end of the test and Miri's leak check stays
    // meaningful.
    let task = Box::new(0u8);
    let other = Box::new(0u8);
    let task_ptr: *const u8 = &raw const *task;
    let other_ptr: *const u8 = &raw const *other;
    assert_ne!(
      task_ptr, other_ptr,
      "the two task identities must not share an address"
    );
    static VT_LOCAL: RawWakerVTable =
      RawWakerVTable::new(clone_local, wake, wake_by_ref, drop_none);
    static VT_REMOTE: RawWakerVTable =
      RawWakerVTable::new(clone_remote, wake, wake_by_ref, drop_none);

    unsafe fn clone_local(data: *const ()) -> RawWaker {
      RawWaker::new(data, &VT_LOCAL)
    }
    unsafe fn clone_remote(data: *const ()) -> RawWaker {
      RawWaker::new(data, &VT_REMOTE)
    }
    unsafe fn wake(_data: *const ()) {}
    unsafe fn wake_by_ref(_data: *const ()) {}
    unsafe fn drop_none(_data: *const ()) {}

    // SAFETY: the vtables never dereference `data` and free nothing, so every
    // handle built from one of the two stand-in tokens is inert.
    let local = unsafe { Waker::from_raw(RawWaker::new(task_ptr.cast(), &VT_LOCAL)) };
    // SAFETY: same identity, cloned fresh so its handle differs.
    let local_again = unsafe { Waker::from_raw(RawWaker::new(task_ptr.cast(), &VT_LOCAL)) };
    // SAFETY: same as above, with the second stand-in task.
    let foreign = unsafe { Waker::from_raw(RawWaker::new(other_ptr.cast(), &VT_LOCAL)) };
    // SAFETY: the payload of one task under the executor's other vtable shape.
    let remote = unsafe { Waker::from_raw(RawWaker::new(task_ptr.cast(), &VT_REMOTE)) };
    assert!(
      local.will_wake(&local_again),
      "re-clones of one handle must will_wake"
    );
    assert!(
      !local.will_wake(&remote),
      "the two vtable shapes must differ in RawWaker identity"
    );

    let mut li = WakerLi::default();
    for _ in 0..8 {
      li.park(&local);
      li.park(&local_again);
    }
    assert_eq!(li.rest_li.len(), 0, "one task must hold one entry");
    let mut out = Vec::new();
    li.take_all(&mut out);
    assert_eq!(out.len(), 1, "the same task must be woken once");

    // A genuinely different task still gets its own entry.
    li.park(&local);
    li.park(&foreign);
    assert_eq!(li.rest_li.len(), 1, "a second task must be kept");

    // The payload of one task under a foreign vtable proves nothing: the
    // handles stay separate instead of merging over the shared `data`.
    let mut li = WakerLi::default();
    li.park(&local);
    li.park(&remote);
    assert_eq!(
      li.rest_li.len(),
      1,
      "same payload under different vtables must not merge"
    );
  }
}
