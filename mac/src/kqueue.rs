#![cfg(target_os = "macos")]

//! `kevent64` event loop, submission queue and platform assembly of macOS.
//!
//! One `kqueue` descriptor carries the whole loop: the submission queue is a
//! user-space list of changes handed to `kevent64` on each turn, readiness comes
//! back through the same call, and the cross-thread wake handle registers a
//! single `EVFILT_USER` filter on that descriptor instead of an extra pipe or
//! event queue. A turn therefore costs one syscall for submission and harvest
//! together, and neither the change list nor the event batch allocates once the
//! loop has reached its steady state.

#[cfg(feature = "fs")]
use std::cell::OnceCell;
#[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
use std::task::Waker;
use std::{
  cell::RefCell,
  io,
  mem::{MaybeUninit, take},
  os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
  ptr,
  rc::{Rc, Weak},
  slice::from_raw_parts,
  time::Duration,
};

#[cfg(feature = "fs")]
use hio_fsblock::FsPool;
#[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
use hio_posix::aux::wake_li;
use hio_posix::aux::{AuxDrain, AuxList};
#[cfg(feature = "signal")]
use hio_posix::signal::POSIX_SUPPORTED;
#[cfg(feature = "net")]
use hio_reactor::ReactorHost;
#[cfg(feature = "net")]
use hio_reactor::ReactorInner;
#[cfg(feature = "net")]
use hio_reactor::SockReady;
#[cfg(feature = "net")]
use hio_slab::ReadyKey;
use hio_trait::{
  Cap, DriverCfg, IoDriver, IoError, IoResult, Platform, PollMode, ReactorKind, SignalSet, Topology,
};
#[cfg(feature = "net")]
use ihash::{HashMap, HashMapExt};
#[cfg(feature = "watch")]
use libc::EVFILT_FS;
#[cfg(feature = "net")]
use libc::EVFILT_READ;
#[cfg(feature = "signal")]
use libc::EVFILT_SIGNAL;
use libc::{
  EINTR, EV_ERROR, EV_RECEIPT, EVFILT_USER, F_SETFD, FD_CLOEXEC, KEVENT_FLAG_ERROR_EVENTS,
  KEVENT_FLAG_IMMEDIATE, KEVENT_FLAG_NONE, c_int, c_long, fcntl, kevent64, kevent64_s, kqueue,
  time_t, timespec,
};
#[cfg(feature = "net")]
use libc::{EV_EOF, EVFILT_WRITE};

#[cfg(feature = "net")]
use crate::net::ready_event;
#[cfg(feature = "signal")]
use crate::signal::{SignalState, shutdown_signal};
#[cfg(any(feature = "net", feature = "fs"))]
use crate::topo::mono_now_ns;
#[cfg(feature = "watch")]
use crate::{
  mount::{MountState, drain_mount_close},
  watch::{WatchState, drain_watch_close},
};
use crate::{
  topo::{MacTopo, apply_event_loop_qos},
  tune::wait_timeout,
  wake::{MacWake, WAKE_IDENT},
};

/// Reserved high bit tagging `WatchDriver` tokens in `kevent64_s::udata`.
///
/// `hio_slab::ReadyKey` limits generations to `GEN_MAX = (1 << 31) - 1`, so
/// live socket keys never set bit 63 and never collide with watch tokens.
#[cfg(feature = "watch")]
pub(crate) const WATCH_UDATA_BIT: u64 = 1u64 << 63;

/// Events harvested by one `kevent64` call.
pub(crate) const EVENT_BATCH_CAP: usize = 128;

/// Zeroed `kevent64_s` template for fixed stack arrays of changes or receipts.
pub(crate) const EMPTY_EVENT: kevent64_s = kevent64_s {
  ident: 0,
  filter: 0,
  flags: 0,
  fflags: 0,
  data: 0,
  udata: 0,
  ext: [0, 0],
};

/// Longest wait handed to the kernel, in seconds.
///
/// A longer caller timeout is clamped instead of being passed on, so a
/// `Duration::MAX` wait can never be rejected as an invalid argument.
const MAX_TIMEOUT_SEC: u64 = i32::MAX as u64;

/// Change slots retained while the loop is idle.
///
/// A burst grows the change list; once it drains, [`IoDriver::reclaim_idle`]
/// releases the buffer instead of keeping one entry per submission slot.
const IDLE_CHANGE_CAP: usize = 64;

/// User value that marks a staged change as invalidated.
///
/// A live socket key packs a generation of at least one into the upper half, so
/// it never sets bit 63 and never equals this word; a watch token does set bit
/// 63 but is submitted synchronously and never staged. Tombstoned changes stay
/// in place until the next submission compacts the staged tail once, which keeps
/// a purge from memmoving the list for every released socket.
#[cfg(feature = "net")]
const DEAD_UDATA: u64 = u64::MAX;

/// Signals this backend promises to deliver on the active build.
///
/// macOS reports every POSIX kind through `EVFILT_SIGNAL`, while `Close` and
/// `Logoff` have no native counterpart; a build without the `signal` feature
/// arms no filter at all and promises nothing.
#[cfg(feature = "signal")]
const CAP_SIGNAL: SignalSet = POSIX_SUPPORTED;
#[cfg(not(feature = "signal"))]
const CAP_SIGNAL: SignalSet = SignalSet::EMPTY;

thread_local! {
  /// Socket releases whose loop was borrowed when the handle dropped.
  ///
  /// The queue is partitioned by owning loop, so a turn touches only the
  /// entries of its own driver and never walks the releases of another one. The
  /// descriptor travels with the entry, so it stays open until the queued
  /// release removed the staged change and the slot of its socket.
  #[cfg(feature = "net")]
  static DEFER_RELEASE_LI: RefCell<Vec<DeferredGroup>> = const { RefCell::new(Vec::new()) };
}

/// Releases queued for one loop that could not borrow its state at the drop.
#[cfg(feature = "net")]
struct DeferredGroup {
  /// Loop every entry of this group belongs to.
  owner: Weak<RefCell<DriverInner>>,
  /// Releases still waiting for a turn of that loop.
  entry_li: Vec<DeferredRelease>,
}

/// One queued socket release: slot and descriptor.
#[cfg(feature = "net")]
struct DeferredRelease {
  /// Slot the release frees.
  key: ReadyKey,
  /// Descriptor that stays open until the release runs.
  fd: OwnedFd,
}

/// One socket whose staged change pair has not reached the kernel yet.
///
/// Adoption stages the read and write filter of one socket as adjacent changes,
/// so the entry records the index of the second one: a submitted prefix that
/// covers it consumed the whole pair, while a prefix ending between the two
/// filters leaves the socket unregistered.
#[cfg(feature = "net")]
pub(crate) struct PendingReg {
  /// Slot the two staged filters address.
  pub(crate) key: ReadyKey,
  /// Readiness state to mark once both filters are consumed.
  pub(crate) ready: Rc<SockReady>,
  /// Index of the write filter relative to the front of the staged list.
  ///
  /// Every submission subtracts its consumed prefix from the entries that
  /// remain, so releasing one socket never renumbers the others and a purge
  /// never has to re-derive these indices.
  pub(crate) end_idx: usize,
}

/// Marks the sockets whose staged change pair lies inside `submitted`.
///
/// The markers are written directly through the recorded readiness state, so a
/// turn never decodes the user data of a change and never looks a slot up: the
/// cost is one flag write per fully consumed pair.
///
/// A prefix that ends between the two filters of a pair leaves that pair in the
/// staged tail, which now starts at `submitted`; every surviving entry is
/// renumbered against that new front. Only an empty prefix leaves the indices
/// untouched, because it consumes no change at all.
#[cfg(feature = "net")]
pub(crate) fn mark_pending_prefix(pending_reg_li: &mut Vec<PendingReg>, submitted: usize) {
  if submitted == 0 {
    return;
  }
  let mut done = 0;
  while done < pending_reg_li.len() && pending_reg_li[done].end_idx < submitted {
    pending_reg_li[done].ready.set_registered(true);
    done += 1;
  }
  if done > 0 {
    pending_reg_li.drain(..done);
  }
  for reg in pending_reg_li.iter_mut() {
    // Entries keep stage order, so a pair the prefix did not cover ends at or
    // after the new front; a half-submitted pair ends exactly on it.
    debug_assert!(
      reg.end_idx >= submitted,
      "pending registrations are ordered by their staged index"
    );
    reg.end_idx -= submitted;
  }
}

/// Queues one slot release for the next turn of its owning loop.
#[cfg(feature = "net")]
pub(crate) fn defer_release(owner: &Weak<RefCell<DriverInner>>, key: ReadyKey, fd: OwnedFd) {
  DEFER_RELEASE_LI.with(|li| {
    let mut group_li = li.borrow_mut();
    match group_li.iter_mut().find(|group| group.owner.ptr_eq(owner)) {
      Some(group) => group.entry_li.push(DeferredRelease { key, fd }),
      None => group_li.push(DeferredGroup {
        owner: owner.clone(),
        entry_li: vec![DeferredRelease { key, fd }],
      }),
    }
  });
}

/// macOS backend selected by the runtime assembly.
pub struct MacPlatform;

impl Platform for MacPlatform {
  type Topo = MacTopo;
  type Wake = MacWake;
  type Driver = MacDriver;

  fn probe_topo() -> IoResult<MacTopo> {
    MacTopo::probe()
  }

  fn new_driver(cfg: &DriverCfg) -> IoResult<(Rc<MacDriver>, MacWake)> {
    MacDriver::new(cfg)
  }
}

/// Rewrites a requested configuration into the one `kqueue` can honour.
///
/// `kqueue` has no in-kernel submission-polling thread, no I/O polling queue and
/// no NAPI registration, so those requests fall back to interrupt waits. This
/// loop also never sets `SO_BUSY_POLL` on the sockets it adopts, so neither a
/// network poll flag nor its budget can be in force under the other modes.
fn effective_cfg(cfg: &DriverCfg) -> DriverCfg {
  let mut eff = *cfg;
  if matches!(eff.poll_mode, PollMode::SqPoll { .. } | PollMode::IoPoll) {
    eff.poll_mode = PollMode::Interrupt;
  }
  eff.napi = false;
  eff.net_busy_poll_us = 0;
  eff
}

/// State owned by the loop thread.
///
/// Declared `pub` only because the public `FsBlockHost::Owner` associated type
/// names it; the module itself stays private, so the type is not reachable from
/// outside this crate.
pub struct DriverInner {
  /// `kqueue` descriptor this loop polls and submits on.
  pub(crate) kq_fd: RawFd,
  /// Ring geometry chosen when the loop was created.
  cfg: DriverCfg,
  /// Timer-wheel tick that bounds how precisely a wait may end.
  timer_tick_ns: u64,
  /// Changes staged by the layers above, submitted on the next turn.
  ///
  /// The consumed prefix stays in place as dead space until the list drains, so
  /// a partial submission advances [`Self::change_head`] instead of shifting the
  /// tail with `Vec::drain`.
  pub(crate) change_li: Vec<kevent64_s>,
  /// Absolute index in [`Self::change_li`] of the first staged change.
  pub(crate) change_head: usize,
  /// Changes tombstoned by a release but not yet compacted out of the tail.
  #[cfg(feature = "net")]
  dead_change_cnt: usize,
  /// Staged changes that carry `EV_RECEIPT`.
  ///
  /// A receipt makes the kernel skip the scan of the call that carries it, so
  /// a staged receipt must be flushed on its own before the wait may harvest.
  /// The count turns that probe into an O(1) check instead of a per-turn scan
  /// of the staged tail.
  receipt_stage_cnt: usize,
  /// `EVFILT_USER` events this loop has reaped.
  wake_event_cnt: u64,
  /// Idle drains of pools owned by this loop.
  aux: AuxList,
  /// Wakers a turn collected, kept between turns to avoid allocating.
  #[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
  pub(crate) waker_buf: Vec<Waker>,
  /// Socket-layer state shared with the readiness engine.
  #[cfg(feature = "net")]
  pub(crate) reactor: ReactorInner,
  /// Ready-table key of every descriptor this loop adopted as a socket.
  ///
  /// The watch layer consults this map before it stages a raw-descriptor
  /// knote: an `EV_ADD` on an ident that already carries a socket filter
  /// would silently replace that filter's `udata` and lose the socket
  /// readiness.
  #[cfg(feature = "net")]
  pub(crate) sock_key_by_fd: HashMap<RawFd, ReadyKey>,
  /// Sockets whose staged filter pair has not reached the kernel yet.
  #[cfg(feature = "net")]
  pub(crate) pending_reg_li: Vec<PendingReg>,
  /// Directory, child-process and raw-descriptor watch state.
  #[cfg(feature = "watch")]
  pub(crate) watch: WatchState,
  /// Filesystem mount table watch state.
  #[cfg(feature = "watch")]
  pub(crate) mount: MountState,
  /// Process signal waiters registered on this `kqueue`.
  #[cfg(feature = "signal")]
  pub(crate) signal: SignalState,
}

impl DriverInner {
  /// Number of staged changes the kernel has not consumed yet.
  #[inline]
  pub(crate) fn staged_len(&self) -> usize {
    let live = self.change_li.len() - self.change_head;
    #[cfg(feature = "net")]
    {
      live - self.dead_change_cnt
    }
    #[cfg(not(feature = "net"))]
    {
      live
    }
  }

  /// Forgets the staged list and resets the cursor.
  fn clear_staged(&mut self) {
    self.change_li.clear();
    self.change_head = 0;
    self.receipt_stage_cnt = 0;
    #[cfg(feature = "net")]
    {
      self.dead_change_cnt = 0;
    }
  }

  /// Stages one change, keeping the receipt count current.
  ///
  /// The readiness layer is its production caller, while the loop unit tests
  /// stage changes directly even when that layer is not compiled.
  #[cfg(any(feature = "net", test))]
  pub(crate) fn stage_change(&mut self, ev: kevent64_s) {
    self.receipt_stage_cnt += usize::from((ev.flags & EV_RECEIPT) != 0);
    self.change_li.push(ev);
  }

  /// Invalidates one staged change if it still carries `udata`.
  #[cfg(feature = "net")]
  fn tombstone_change(&mut self, idx: usize, udata: u64) {
    let Some(ev) = self.change_li.get_mut(idx) else {
      return;
    };
    if ev.udata == udata {
      ev.udata = DEAD_UDATA;
      self.dead_change_cnt += 1;
    }
  }

  /// Removes every staged change still addressed to `key`.
  ///
  /// A change that never reached the kernel must not outlive its socket: the
  /// descriptor closes right after, so a later adoption that reuses its number
  /// would otherwise inherit a stale `EV_ADD` carrying an old key.
  ///
  /// The changes are only tombstoned here. The tail is compacted once, at the
  /// next submission, so releasing many sockets between two turns costs one
  /// marker write each instead of a full-list memmove or an O(K^2) re-derivation
  /// of every other registration's index.
  #[cfg(feature = "net")]
  pub(crate) fn purge_pending(&mut self, key: ReadyKey) {
    let udata = key.encode();
    let Some(pos) = self.pending_reg_li.iter().position(|reg| reg.key == key) else {
      // No staged registration names `key`; any change that still carries it is
      // stale, so it is invalidated where it sits.
      for idx in self.change_head..self.change_li.len() {
        self.tombstone_change(idx, udata);
      }
      return;
    };
    let end_idx = self.pending_reg_li.remove(pos).end_idx;
    let head = self.change_head;
    // The pair is contiguous and ends at `end_idx`. A pair that an earlier
    // submission split keeps only its write filter, and that survivor is the
    // front of its remaining run; the read filter is then already gone.
    self.tombstone_change(head + end_idx, udata);
    if end_idx > 0
      && self
        .change_li
        .get(head + end_idx - 1)
        .is_some_and(|ev| ev.udata == udata)
    {
      self.tombstone_change(head + end_idx - 1, udata);
    }
  }

  /// Compacts tombstoned changes out of the staged tail.
  ///
  /// Pending indices are relative to [`Self::change_head`], so one forward walk
  /// subtracts the dead changes that precede each registration's write filter,
  /// and one in-place pass drops every tombstone. The two walks are linear and
  /// run at most once per submission, however many sockets were released.
  #[cfg(feature = "net")]
  pub(crate) fn compact_dead_change(&mut self) {
    if self.dead_change_cnt == 0 {
      return;
    }
    let DriverInner {
      change_li,
      change_head,
      pending_reg_li,
      dead_change_cnt,
      receipt_stage_cnt,
      ..
    } = self;
    let head = *change_head;
    let tail_len = change_li.len() - head;
    let mut scan = 0usize;
    let mut removed = 0usize;
    let mut receipt_removed = 0usize;
    for reg in pending_reg_li.iter_mut() {
      // A restored buffer keeps its registrations in range by construction; the
      // clamp is a purely defensive bound that keeps a stale index from ever
      // reading past the tail.
      reg.end_idx = reg.end_idx.min(tail_len);
      while scan < reg.end_idx {
        if change_li[head + scan].udata == DEAD_UDATA {
          removed += 1;
          receipt_removed += usize::from((change_li[head + scan].flags & EV_RECEIPT) != 0);
        }
        scan += 1;
      }
      debug_assert!(
        reg.end_idx >= removed,
        "a pending index never drops below the tombstones before it"
      );
      reg.end_idx -= removed;
    }
    let mut write = head;
    for read in head..change_li.len() {
      let ev = change_li[read];
      if ev.udata != DEAD_UDATA {
        change_li[write] = ev;
        write += 1;
      }
    }
    change_li.truncate(write);
    *dead_change_cnt = 0;
    *receipt_stage_cnt -= receipt_removed;
  }
}

/// Event loop driver backed by a raw `kqueue`.
pub struct MacDriver {
  /// Disk pool of this loop, started on its first file operation.
  #[cfg(feature = "fs")]
  fs_pool: OnceCell<Rc<FsPool>>,
  /// Wake handle of this loop, cloned once at construction.
  wake: MacWake,
  /// Descriptor, staged changes and wake handle of this loop.
  inner: Rc<RefCell<DriverInner>>,
}

impl MacDriver {
  /// Creates a driver and a matching wake handle.
  ///
  /// The returned `kqueue` descriptor is the only file descriptor the loop
  /// owns: the wake path reuses it through `EVFILT_USER`, so no pipe or event
  /// descriptor is opened beside it. The calling thread becomes the event loop
  /// and receives the interactive quality-of-service class, best effort.
  ///
  /// Bounded waits keep the caller's exact duration because the constructor
  /// cannot see the timer-wheel tick. A runtime that knows its profile builds
  /// the loop through [`Self::new_with_tick`] instead.
  pub fn new(cfg: &DriverCfg) -> IoResult<(Rc<Self>, MacWake)> {
    Self::new_with_tick(cfg, 0)
  }

  /// Creates a driver and applies `timer_tick_ns` to every bounded wait.
  ///
  /// A non-zero tick rounds each bounded wait in [`IoDriver::submit_wait`] up to
  /// the wheel that will expire it; `kevent64` cannot fire a timer before that
  /// wheel advances. Zero leaves every duration untouched, so a loop that never
  /// received a profile keeps the exact timeouts it was given.
  pub fn new_with_tick(cfg: &DriverCfg, timer_tick_ns: u64) -> IoResult<(Rc<Self>, MacWake)> {
    apply_event_loop_qos();
    // SAFETY: `kqueue` takes no pointer argument and returns a fresh descriptor
    // or a negative error.
    let fd = unsafe { kqueue() };
    if fd < 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    // SAFETY: `fd` is a fresh descriptor that this function now owns, and it is
    // closed on every later error path through `OwnedFd`.
    let kq = unsafe { OwnedFd::from_raw_fd(fd) };
    // SAFETY: `kq` is a live descriptor of this process and `F_SETFD` only
    // writes the descriptor flags.
    let res = unsafe { fcntl(kq.as_raw_fd(), F_SETFD, FD_CLOEXEC) };
    if res < 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    // The wake handle keeps the descriptor open for every clone, so a sender
    // that outlives the loop normally meets only the closed flag. The check and
    // the trigger syscall are not one atomic step: a loop dropped in between can
    // let the number be closed or reused, costing a losing sender one `EBADF`
    // (reported as a no-op) or at worst one spurious wake. There is no UB and
    // nothing leaks.
    let kq_fd = kq.as_raw_fd();
    let wake = MacWake::new(kq)?;
    let inner = DriverInner {
      kq_fd,
      cfg: effective_cfg(cfg),
      timer_tick_ns,
      change_li: Vec::new(),
      change_head: 0,
      #[cfg(feature = "net")]
      dead_change_cnt: 0,
      receipt_stage_cnt: 0,
      wake_event_cnt: 0,
      aux: AuxList::new(),
      #[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
      waker_buf: Vec::new(),
      #[cfg(feature = "net")]
      reactor: ReactorInner::new(),
      #[cfg(feature = "net")]
      sock_key_by_fd: HashMap::new(),
      #[cfg(feature = "net")]
      pending_reg_li: Vec::new(),
      #[cfg(feature = "watch")]
      watch: WatchState::new(),
      #[cfg(feature = "watch")]
      mount: MountState::new(),
      #[cfg(feature = "signal")]
      signal: SignalState::new(),
    };
    let driver = Rc::new(Self {
      #[cfg(feature = "fs")]
      fs_pool: OnceCell::new(),
      // Held beside `inner` so a turn reaches the handle without cloning it.
      wake: wake.clone(),
      inner: Rc::new(RefCell::new(inner)),
    });
    Ok((driver, wake))
  }

  /// Ring geometry this loop was created with.
  #[inline]
  pub fn cfg(&self) -> DriverCfg {
    self.inner.borrow().cfg
  }

  /// Timer-wheel tick this loop rounds its bounded waits to.
  ///
  /// Zero means no floor was installed and the caller's durations pass through
  /// untouched.
  #[inline]
  pub fn timer_tick_ns(&self) -> u64 {
    self.inner.borrow().timer_tick_ns
  }

  /// Descriptor of the `kqueue` this loop drives.
  #[inline]
  pub fn kq_fd(&self) -> RawFd {
    self.wake.kq_fd()
  }

  /// `EVFILT_USER` events this loop has reaped.
  #[inline]
  pub fn wake_event_cnt(&self) -> u64 {
    self.inner.borrow().wake_event_cnt
  }

  /// Changes staged but not yet handed to the kernel.
  #[inline]
  pub fn pending_change_cnt(&self) -> usize {
    self.inner.borrow().staged_len()
  }

  /// Loop state shared with the socket, file, watch and signal layers.
  #[cfg(any(feature = "net", feature = "fs", feature = "watch", feature = "signal"))]
  #[inline]
  pub(crate) fn inner(&self) -> &Rc<RefCell<DriverInner>> {
    &self.inner
  }

  /// Hands `change_li` to the kernel and fails on the first rejected change.
  ///
  /// Only the watch layer submits changes through the driver; the signal layer
  /// goes through [`submit_change_sync_fd`] with its own descriptor.
  #[cfg(feature = "watch")]
  pub(crate) fn submit_change_sync(&self, change_li: &[kevent64_s]) -> IoResult<()> {
    submit_change_sync_fd(self.kq_fd(), change_li)
  }

  /// Dispatches one rejected change to the layer that owns its waiter.
  ///
  /// The rejection is latched before any result is reported, so a waiter never
  /// parks on a filter the kernel refused to install: signal, mount and
  /// directory watchers record the code on their slot, and a socket interest
  /// latches it on both readiness sides. Wakers leave in `waker_li`, so the
  /// caller runs them only after its own cell borrow has ended. A rejection no
  /// compiled-in layer owns is reported through `Err`.
  #[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
  fn dispatch_rejected_change(&self, ev: &kevent64_s, waker_li: &mut Vec<Waker>) -> IoResult<()> {
    #[cfg(feature = "signal")]
    if ev.filter == EVFILT_SIGNAL {
      let mut inner = self.inner.borrow_mut();
      inner.signal.on_error(ev, waker_li);
      drop(inner);
      return Ok(());
    }
    #[cfg(feature = "watch")]
    if ev.filter == EVFILT_FS {
      let mut inner = self.inner.borrow_mut();
      inner.mount.on_error(ev, waker_li);
      drop(inner);
      return Ok(());
    }
    #[cfg(feature = "watch")]
    if (ev.udata & WATCH_UDATA_BIT) != 0 {
      let mut inner = self.inner.borrow_mut();
      inner.watch.on_event(ev, waker_li);
      drop(inner);
      return Ok(());
    }
    #[cfg(feature = "net")]
    {
      let inner = self.inner.borrow();
      if let Some(ready) = inner.reactor.ready.lookup(ReadyKey::decode(ev.udata)) {
        // The rejection latches on both sides, so either waiter reports the
        // error instead of parking on a filter the kernel never installed.
        ready.note_interest_error(ev.data as i32, waker_li);
      }
      drop(inner);
      Ok(())
    }
    #[cfg(not(feature = "net"))]
    Err(IoError::from(io::Error::from_raw_os_error(
      ev.data as c_int,
    )))
  }

  /// Whether the disk pool of this loop has been started.
  #[cfg(feature = "fs")]
  #[inline]
  pub fn fs_pool_started(&self) -> bool {
    self.fs_pool.get().is_some()
  }

  /// Disk pool of this loop, started on its first file operation.
  #[cfg(feature = "fs")]
  pub fn fs_pool(&self) -> IoResult<&Rc<FsPool>> {
    if let Some(pool) = self.fs_pool.get() {
      return Ok(pool);
    }
    let pool = FsPool::start(self.local_wake(), "hio-mac-fs")?;
    // The pool drains its completions on this loop before the wait sleeps.
    self.register_aux_drain(Rc::downgrade(&pool) as Weak<dyn AuxDrain>);
    // `OnceCell::get_or_try_init` is newer than the MSRV, so the cell is
    // filled here and the stored value is handed back below.
    let _ = self.fs_pool.set(pool);
    Ok(self.fs_pool.get().expect("the disk pool was just stored"))
  }

  /// Registers an idle drain owned by this loop.
  pub fn register_aux_drain(&self, hook: Weak<dyn AuxDrain>) {
    self.inner.borrow_mut().aux.register(hook);
  }

  /// Slots currently owned by a socket operation.
  #[cfg(feature = "net")]
  #[inline]
  pub fn ready_live_cnt(&self) -> usize {
    self.inner.borrow().reactor.ready.live_cnt()
  }

  /// Readiness segments currently allocated.
  #[cfg(feature = "net")]
  #[inline]
  pub fn ready_seg_cnt(&self) -> usize {
    self.inner.borrow().reactor.ready.live_seg_cnt()
  }

  /// Runs every live auxiliary drain and reports how much it handled.
  ///
  /// The hooks are upgraded and the dead ones pruned into the scratch buffer
  /// while the cell is borrowed; each callback then runs after the borrow ends,
  /// so a hook may enter the driver again. The buffer is emptied before it goes
  /// back, so no `Rc` outlives the turn inside the loop state.
  fn drain_aux(&self) -> usize {
    // The common loop registers no hook at all, so this path allocates nothing.
    if self.inner.borrow().aux.is_empty() {
      return 0;
    }
    // The hooks are upgraded while the cell is borrowed and run after the
    // borrow ends, so a callback may enter the driver again.
    let live_li = self.inner.borrow_mut().aux.take_live();
    let drained = live_li.iter().map(|hook| hook.drain()).sum();
    self.inner.borrow_mut().aux.give_back(live_li);
    drained
  }

  /// Releases every socket whose loop was borrowed when the handle dropped.
  ///
  /// The queue is thread-local, so only entries naming this loop are drained;
  /// a release queued by another loop of the same thread stays for its own
  /// turn. The descriptor outlives the staged change and the slot it kept
  /// alive, so its number cannot be reused while an old key still points at it.
  #[cfg(feature = "net")]
  fn drain_deferred_release(&self) {
    // The common turn queues nothing, so it must not pay a weak downgrade and
    // an owner comparison for an empty queue.
    if DEFER_RELEASE_LI.with(|li| li.borrow().is_empty()) {
      return;
    }
    let me = Rc::downgrade(&self.inner);
    let pending_li = DEFER_RELEASE_LI.with(|li| {
      let mut group_li = li.borrow_mut();
      // Groups of loops that are gone release their descriptors here instead
      // of staying queued for a turn that can never run.
      group_li.retain(|group| group.owner.strong_count() > 0);
      match group_li.iter_mut().find(|group| group.owner.ptr_eq(&me)) {
        // Only this loop's entries leave the queue, so the drain never walks
        // the releases another loop of the same thread queued.
        Some(group) => take(&mut group.entry_li),
        None => Vec::new(),
      }
    });
    if pending_li.is_empty() {
      return;
    }
    let mut inner = self.inner.borrow_mut();
    for entry in pending_li {
      // A staged change that never reached the kernel must not outlive the
      // descriptor, so it leaves the list before the slot and the fd do.
      inner.purge_pending(entry.key);
      // Only a key match drops the entry: the descriptor number may already
      // belong to a later adoption.
      let fd = entry.fd.as_raw_fd();
      if inner
        .sock_key_by_fd
        .get(&fd)
        .is_some_and(|&held| held == entry.key)
      {
        inner.sock_key_by_fd.remove(&fd);
      }
      inner.reactor.ready.unregister(entry.key);
      drop(entry.fd);
    }
  }

  /// Returns an emptied change buffer to the staged list when it has room.
  fn recycle_change_li(&self, mut change_li: Vec<kevent64_s>) {
    change_li.clear();
    let mut inner = self.inner.borrow_mut();
    if inner.change_li.is_empty() {
      inner.change_head = 0;
      // The whole staged tail reached the kernel, so nothing is staged anymore.
      inner.receipt_stage_cnt = 0;
      #[cfg(feature = "net")]
      {
        inner.dead_change_cnt = 0;
      }
      inner.change_li = change_li;
    }
  }

  /// Returns a partially consumed buffer, keeping its live tail from `head`.
  ///
  /// The consumed prefix stays in place, so restoring never shifts the tail.
  /// Nothing on this single-threaded loop stages a change from inside the
  /// syscall, so the cell's list is empty when the buffer comes back; the
  /// append below only keeps a defensive path from losing entries.
  fn restore_change_li(&self, mut change_li: Vec<kevent64_s>, head: usize) {
    let mut inner = self.inner.borrow_mut();
    debug_assert!(
      inner.change_li.is_empty(),
      "no layer stages changes while the loop is inside a syscall"
    );
    if head >= change_li.len() {
      change_li.clear();
      inner.change_head = 0;
      inner.receipt_stage_cnt = 0;
      #[cfg(feature = "net")]
      {
        inner.dead_change_cnt = 0;
      }
    } else {
      inner.change_head = head;
      // The consumed prefix no longer counts toward the staged receipts; only
      // the restored tail keeps its own.
      inner.receipt_stage_cnt = change_li[head..]
        .iter()
        .filter(|ev| (ev.flags & EV_RECEIPT) != 0)
        .count();
    }
    if inner.change_li.is_empty() {
      inner.change_li = change_li;
    } else {
      let mut staged_li = take(&mut inner.change_li);
      change_li.append(&mut staged_li);
      inner.change_li = change_li;
    }
  }

  /// Wakes every collected waker and returns the emptied buffer to the loop.
  #[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
  fn wake_and_recycle(&self, mut waker_li: Vec<Waker>) {
    wake_li(&mut waker_li);
    self.recycle_waker_buf(waker_li);
  }

  /// Returns an emptied waker buffer to the loop.
  ///
  /// A burst may leave the list above the idle bound; [`Self::reclaim_idle`]
  /// releases such a buffer on the next idle pass instead of keeping it for the
  /// rest of the loop's life.
  #[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
  fn recycle_waker_buf(&self, mut waker_buf: Vec<Waker>) {
    waker_buf.clear();
    let mut inner = self.inner.borrow_mut();
    // A waker may have re-entered the driver and installed its own buffer, so
    // only an empty slot is filled here.
    if inner.waker_buf.is_empty() {
      inner.waker_buf = waker_buf;
    }
  }
}

impl Drop for MacDriver {
  fn drop(&mut self) {
    // A socket handle may outlive this loop: no readiness can be delivered once
    // its registration is gone, so every remaining handle is marked closed and
    // its parked waiters are released with `EBADF` instead of waiting forever.
    #[cfg(feature = "net")]
    {
      let waker_li = {
        let mut inner = self.inner.borrow_mut();
        let mut waker_li = Vec::new();
        inner.reactor.ready.close_all(&mut waker_li);
        waker_li
      };
      // The borrow is gone before any task runs, so a waker that re-enters the
      // driver finds the cell free. Each parked task is woken instead of merely
      // dropped: a dropped waker leaves the task parked forever, while a wake
      // makes its next poll observe the closed handle and return `EBADF`.
      for waker in waker_li {
        waker.wake();
      }
    }
    // A signal that outlived its handles would keep `SIG_IGN` installed for the
    // whole process, so every filter is deleted and every arm released here.
    #[cfg(feature = "signal")]
    {
      // The borrow is gone before any task runs, so a destructor that re-enters
      // the driver finds the cell free. Each parked task is woken instead of
      // merely dropped: a dropped waker leaves the task parked forever, while a
      // wake makes its next poll observe the released watch.
      let waker_li = {
        let mut inner = self.inner.borrow_mut();
        shutdown_signal(&mut inner)
      };
      for waker in waker_li {
        waker.wake();
      }
    }
    // A release queued by a handle of this loop can no longer reach a turn, and
    // its descriptor would otherwise stay open past the loop that registered
    // it. Entries of other loops stay queued for their own turn.
    #[cfg(feature = "net")]
    {
      let me = Rc::downgrade(&self.inner);
      DEFER_RELEASE_LI.with(|li| li.borrow_mut().retain(|group| !group.owner.ptr_eq(&me)));
    }
    // Watch closes queued by this loop can no longer reach a turn, and the
    // descriptor and kernel filter must not outlive it.
    #[cfg(feature = "watch")]
    {
      drain_mount_close(self);
      drain_watch_close(self);
    }
    // Wake handles may outlive the loop; a later wake must not touch the
    // descriptor once this loop is gone. Every handle shares one `WakeInner`,
    // so closing this loop's own handle closes them all.
    self.wake.close();
  }
}

/// Encodes a wait into the `timespec` the kernel accepts.
fn duration_to_timespec(dur: Duration) -> timespec {
  let sec = dur.as_secs();
  if sec >= MAX_TIMEOUT_SEC {
    timespec {
      tv_sec: MAX_TIMEOUT_SEC as time_t,
      tv_nsec: 0,
    }
  } else {
    timespec {
      tv_sec: sec as time_t,
      tv_nsec: dur.subsec_nanos() as c_long,
    }
  }
}

/// Submits `change_li` without waiting and reports what the kernel consumed.
///
/// The list is handed over in batches of at most `EVENT_BATCH_CAP`, matching
/// the event slots of the receipt buffer, because a longer batch could overflow
/// the error events of the changes that follow a rejected one. The returned
/// count names the changes the kernel consumed, including a chunk that held a
/// rejection: every change of a consumed chunk was applied or answered by a
/// receipt, so the caller may drop all of it.
///
/// Every change is answered with an `EV_ERROR` event, whose `data` holds the
/// error number or zero for success. A syscall failure or a non-zero receipt
/// stops the walk and is reported through `on_err`, which lets the caller
/// choose between failing and marking the affected slot.
pub(crate) fn submit_change_li(
  kq_fd: RawFd,
  change_li: &[kevent64_s],
  mut on_err: impl FnMut(&kevent64_s) -> IoResult<()>,
) -> (usize, IoResult<()>) {
  // One receipt buffer serves every batch, so a list longer than the event
  // capacity never needs a larger allocation.
  let mut err_buf = [MaybeUninit::<kevent64_s>::uninit(); EVENT_BATCH_CAP];
  let mut submitted = 0;
  for chunk in change_li.chunks(EVENT_BATCH_CAP) {
    let err_cap = chunk.len();
    let err_cnt = loop {
      // SAFETY: `kq_fd` is the live descriptor of its driver, `chunk` holds
      // `chunk.len()` readable changes and `err_buf` holds `err_cap` writable
      // event slots for the duration of the call.
      let res = unsafe {
        kevent64(
          kq_fd,
          chunk.as_ptr(),
          chunk.len() as c_int,
          err_buf.as_mut_ptr().cast(),
          err_cap as c_int,
          KEVENT_FLAG_IMMEDIATE | KEVENT_FLAG_ERROR_EVENTS,
          ptr::null(),
        )
      };
      if res >= 0 {
        // Only change errors were requested, and the kernel never reports more
        // of them than the event slots it was given.
        break (res as usize).min(err_cap);
      }
      let err = IoError::from(io::Error::last_os_error());
      if err.raw_os_error() != Some(EINTR) {
        // A failed syscall consumed nothing of this chunk.
        return (submitted, Err(err));
      }
    };
    // The kernel consumed the whole chunk, so the caller may drop it even when
    // one of its changes was rejected.
    submitted += chunk.len();
    // SAFETY: the kernel initialized the first `err_cnt` entries of `err_buf`,
    // which lives for the whole loop and is only read up to that count.
    for ev in unsafe { from_raw_parts(err_buf.as_ptr().cast::<kevent64_s>(), err_cnt) } {
      if ev.flags & EV_ERROR != 0
        && ev.data != 0
        && let Err(err) = on_err(ev)
      {
        return (submitted, Err(err));
      }
    }
  }
  (submitted, Ok(()))
}

/// Submits `change_li` synchronously and fails on the first rejected change.
#[cfg(any(feature = "watch", feature = "signal"))]
pub(crate) fn submit_change_sync_fd(kq_fd: RawFd, change_li: &[kevent64_s]) -> IoResult<()> {
  submit_change_li(kq_fd, change_li, |ev| {
    Err(IoError::from(io::Error::from_raw_os_error(
      ev.data as c_int,
    )))
  })
  .1
}

impl IoDriver for MacDriver {
  type Wake = MacWake;

  /// Capabilities promised by this build.
  ///
  /// Each flag mirrors exactly the trait implementation the matching Cargo
  /// feature compiles in, so the loop never claims a call it cannot serve.
  /// Registration of fixed descriptors and buffers, zero-copy and kernel TLS
  /// have no `kqueue` equivalent and stay off; every remaining optional field
  /// keeps the disabled default of [`Cap::new`].
  ///
  /// No runtime probe narrows these flags: both the file layer and the signal
  /// layer answer with constants, so [`IoDriver::cap`] keeps the inherited
  /// default.
  const CAP: Cap = Cap::new(ReactorKind::Kqueue)
    .with_direct_io(cfg!(feature = "fs"))
    .with_send_file(cfg!(all(feature = "tcp", feature = "fs")))
    .with_uds_pass(cfg!(feature = "uds"))
    .with_shm(cfg!(feature = "shm"))
    .with_watch(cfg!(feature = "watch"))
    .with_mount_watch(cfg!(feature = "watch"))
    .with_proc_spawn(cfg!(feature = "proc"))
    .with_tty(cfg!(feature = "tty"))
    .with_signal(CAP_SIGNAL);

  fn flush_submit(&self) -> IoResult<usize> {
    // The staged prefix leaves the cell before the syscall, mirroring
    // `submit_wait`: the layered error callback re-enters the driver, so no
    // borrow may be held across the submission.
    let (submit_cnt, kq_fd, change_li, head) = {
      let mut inner = self.inner.borrow_mut();
      #[cfg(feature = "net")]
      inner.compact_dead_change();
      let live_cnt = inner.staged_len();
      if live_cnt == 0 {
        inner.clear_staged();
        drop(inner);
        let _ = self.drain_aux();
        return Ok(0);
      }
      // A batching loop hands the kernel one submission-queue worth per turn and
      // leaves the rest staged, so the buffer is reused instead of rebuilt.
      let submit_cnt = if inner.cfg.submit_all {
        live_cnt
      } else {
        (inner.cfg.sq_cap.max(1) as usize).min(live_cnt)
      };
      let head = inner.change_head;
      let kq_fd = inner.kq_fd;
      let change_li = take(&mut inner.change_li);
      // The buffer is out of the cell, so the cursor would index an empty list.
      inner.change_head = 0;
      (submit_cnt, kq_fd, change_li, head)
    };
    // The same per-layer dispatch the wait flush uses: a rejected change is
    // latched on its owning waiter first and only then reported through the
    // flush result, so a registration the kernel refused never leaves its
    // socket parked on stale readiness bits the runtime would trust.
    #[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
    let mut waker_li = take(&mut self.inner.borrow_mut().waker_buf);
    #[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
    let (submitted, res) = submit_change_li(kq_fd, &change_li[head..head + submit_cnt], |ev| {
      self.dispatch_rejected_change(ev, &mut waker_li)?;
      Err(IoError::from(io::Error::from_raw_os_error(
        ev.data as c_int,
      )))
    });
    // Without readiness layers the first rejected change is the turn's error.
    #[cfg(not(any(feature = "net", feature = "watch", feature = "signal")))]
    let (submitted, res) = submit_change_li(kq_fd, &change_li[head..head + submit_cnt], |ev| {
      Err(IoError::from(io::Error::from_raw_os_error(
        ev.data as c_int,
      )))
    });
    // Every socket whose change the kernel consumed owns a live registration,
    // so an early close must no longer look for it in the staged list. Only the
    // consumed prefix is marked; the tail the kernel never saw is restored for
    // the next turn ahead of anything staged afterwards.
    #[cfg(feature = "net")]
    if submitted > 0 {
      mark_pending_prefix(&mut self.inner.borrow_mut().pending_reg_li, submitted);
    }
    self.restore_change_li(change_li, head + submitted);
    // Wakers collected by a latched rejection must run even though the flush
    // fails: the runtime ignores this error and relies on the latch alone.
    #[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
    self.wake_and_recycle(waker_li);
    res?;
    let _ = self.drain_aux();
    Ok(submit_cnt)
  }

  fn submit_wait(&self, timeout: Option<Duration>) -> IoResult<usize> {
    #[cfg(feature = "net")]
    self.drain_deferred_release();
    // Watch handles dropped while a previous turn held the cell settle their
    // slots and kernel filters here.
    #[cfg(feature = "watch")]
    {
      drain_mount_close(self);
      drain_watch_close(self);
    }
    let mut done = self.drain_aux();
    // With a profile tick installed, a shorter request would only wake before
    // its wheel advanced and pay another syscall; a zero tick keeps the exact
    // duration the caller asked for.
    let timeout = {
      let inner = self.inner.borrow();
      timeout.map(|dur| wait_timeout(dur, inner.timer_tick_ns))
    };
    let zero_timeout = timeout.is_some_and(|dur| dur.is_zero());
    // The change list, the descriptor and the scratch waker list are taken under
    // one cell borrow, before the syscall, so no borrow is held across it. Call
    // callbacks run during the submission and re-enter the driver, so the list
    // must leave the cell first. Its consumed prefix stays at the front; only
    // the tail from `head` is staged.
    let mut inner = self.inner.borrow_mut();
    #[cfg(feature = "net")]
    inner.compact_dead_change();
    let change_li = take(&mut inner.change_li);
    let mut head = inner.change_head;
    // The buffer is out of the cell, so the cursor would index an empty list.
    inner.change_head = 0;
    let kq_fd = inner.kq_fd;
    // The staged receipts travel with the taken buffer; the flush decision and
    // the restore paths re-derive the count from it.
    let receipt_stage_cnt = take(&mut inner.receipt_stage_cnt);
    #[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
    let mut waker_li = take(&mut inner.waker_buf);
    drop(inner);
    // XNU answers a receipt with an `EV_ERROR` event and then skips the scan of
    // its own accord, and a batch larger than the event slots would overflow
    // the receipt buffer. Both cases are submitted on their own before the
    // harvest call, which then only waits and scans. The staged receipt count
    // keeps the probe O(1) instead of rescanning the tail every turn.
    let staged = &change_li[head..];
    let needs_flush = staged.len() > EVENT_BATCH_CAP || receipt_stage_cnt > 0;
    if needs_flush {
      // Dispatch any failed change under `net`/`watch`/`signal` to the owning waiter
      // while keeping the cell borrow brief; wakers run only after dropping `inner`.
      #[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
      let (submitted, flush_res) = submit_change_li(kq_fd, &change_li[head..], |ev| {
        self
          .dispatch_rejected_change(ev, &mut waker_li)
          .map(|()| done += 1)
      });
      // Without readiness layers the first rejected change is the turn's error;
      // the consumed prefix is still dropped and the rest restored.
      #[cfg(not(any(feature = "net", feature = "watch", feature = "signal")))]
      let (submitted, flush_res) = submit_change_li(kq_fd, &change_li[head..], |ev| {
        Err(IoError::from(io::Error::from_raw_os_error(
          ev.data as c_int,
        )))
      });
      // The consumed prefix reached the kernel even when a later change of the
      // flush was rejected, so those sockets keep their registration. Only the
      // cursor moves; the tail the kernel never saw stays in the buffer.
      #[cfg(feature = "net")]
      if submitted > 0 {
        mark_pending_prefix(&mut self.inner.borrow_mut().pending_reg_li, submitted);
      }
      head += submitted;
      if let Err(err) = flush_res {
        self.restore_change_li(change_li, head);
        // The awake flag was never reset in this turn, so a sender's pending
        // `NOTIFIED` mark must stay visible to the next wait instead of being
        // cleared here.
        #[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
        self.wake_and_recycle(waker_li);
        return Err(err);
      }
    }
    // A flushed list already reached the kernel, so the harvest call scans from
    // an empty change pointer; a short list rides the same syscall as before.
    let live = &change_li[head..];
    let (change_ptr, change_cnt) = if needs_flush {
      (ptr::null(), 0)
    } else {
      (live.as_ptr(), live.len() as c_int)
    };
    // A notification that raced with this reset already covers the turn, and a
    // turn that drained auxiliary work or marked an error must not sleep either.
    // Only a turn that may sleep touches the awake flag at all, so a polling
    // turn costs no atomic swap or store.
    let may_block = done == 0 && !zero_timeout;
    let notified = may_block && self.wake.reset_to_idle();
    let block = may_block && !notified;
    let ts = if block {
      timeout.map(duration_to_timespec)
    } else {
      None
    };
    let ts_ptr = ts.as_ref().map_or(ptr::null(), ptr::from_ref);
    // The flag stays free of `KEVENT_FLAG_ERROR_EVENTS`: that option suppresses
    // every normal event ("output events only include change errors"), so a
    // harvest that used it would never deliver wake or socket events again.
    // XNU still reports a rejected change as an `EV_ERROR` event without the
    // flag and keeps processing the rest of the list; the flush path, which
    // only wants receipts, carries the flag instead.
    let flag = if block {
      KEVENT_FLAG_NONE
    } else {
      KEVENT_FLAG_IMMEDIATE
    };
    let mut event_buf = [MaybeUninit::<kevent64_s>::uninit(); EVENT_BATCH_CAP];
    // SAFETY: `kq_fd` is the live descriptor of its driver, `change_ptr` is only
    // dereferenced when `change_cnt > 0` and then names that many readable
    // changes, `event_buf` holds `EVENT_BATCH_CAP` writable event slots, and
    // `ts_ptr` is either null or names the live `ts` for the duration of the
    // call.
    let res = unsafe {
      kevent64(
        kq_fd,
        change_ptr,
        change_cnt,
        event_buf.as_mut_ptr().cast(),
        EVENT_BATCH_CAP as c_int,
        flag,
        ts_ptr,
      )
    };
    // The loop is running again the moment the syscall returns, so a turn that
    // may have slept restores the awake state even on an error path.
    if may_block {
      self.wake.set_awake();
    }
    if res < 0 {
      let err = IoError::from(io::Error::last_os_error());
      if err.raw_os_error() == Some(EINTR) {
        // A signal ended the turn. The kernel may have applied the staged
        // changes before it returned, but an `EV_ADD` of a filter that already
        // exists only updates it, so the batch goes back instead of being
        // dropped: a change the kernel never saw would otherwise leave its
        // socket unregistered, and a wait on such a socket would never wake.
        // Only the changes the kernel did not consume stay staged, so the
        // cursor keeps the prefix that the flush already reached.
        self.restore_change_li(change_li, head);
        // A waker collected by the flush has already seen its readiness marked,
        // so it must run even when the harvest call was interrupted.
        #[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
        self.wake_and_recycle(waker_li);
        return Ok(done + self.drain_aux());
      }
      // Like the interrupted turn above, the batch goes back with the tail the
      // kernel never consumed: an `EV_ADD` of a filter that already exists only
      // updates it, so re-submission is idempotent and no change is lost. The
      // cursor keeps the prefix a flush already reached, and the pending
      // registrations stay in step with it.
      self.restore_change_li(change_li, head);
      // A waker collected by the flush has already seen its readiness marked, so
      // it must run even when the harvest call fails.
      #[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
      self.wake_and_recycle(waker_li);
      return Err(err);
    }
    // The harvest call accepted the whole staged tail, so every socket it named
    // is registered with the kernel now. If a flush already submitted part of
    // the buffer, `head` starts the tail that the harvest call carried.
    #[cfg(feature = "net")]
    {
      let accepted = change_li.len() - head;
      if accepted > 0 {
        mark_pending_prefix(&mut self.inner.borrow_mut().pending_reg_li, accepted);
      }
    }
    self.recycle_change_li(change_li);
    let event_cnt = (res as usize).min(EVENT_BATCH_CAP);
    {
      let mut inner = self.inner.borrow_mut();
      // SAFETY: the kernel initialized the first `event_cnt` entries of the
      // buffer, reported no more than the slots it was given, and the buffer
      // lives until every event has been inspected.
      let event_li = unsafe { from_raw_parts(event_buf.as_ptr().cast::<kevent64_s>(), event_cnt) };
      for ev in event_li {
        if ev.filter == EVFILT_USER && ev.ident == WAKE_IDENT {
          inner.wake_event_cnt += 1;
          continue;
        }
        #[cfg(feature = "signal")]
        if ev.filter == EVFILT_SIGNAL {
          if ev.flags & EV_ERROR != 0 && ev.data == 0 {
            continue;
          }
          inner.signal.on_event(ev, &mut waker_li);
          done += 1;
          continue;
        }
        #[cfg(feature = "watch")]
        if ev.filter == EVFILT_FS {
          if ev.flags & EV_ERROR != 0 && ev.data == 0 {
            continue;
          }
          inner.mount.on_event(ev, &mut waker_li);
          done += 1;
          continue;
        }
        #[cfg(feature = "watch")]
        if (ev.udata & WATCH_UDATA_BIT) != 0 {
          if ev.flags & EV_ERROR != 0 && ev.data == 0 {
            continue;
          }
          inner.watch.on_event(ev, &mut waker_li);
          done += 1;
          continue;
        }
        #[cfg(feature = "net")]
        {
          // XNU answers a change with an `EV_ERROR` event when it was rejected,
          // and carries zero in `data` on success. A zero report is an
          // acknowledgement only: neither readiness nor an error.
          if ev.flags & EV_ERROR != 0 {
            if ev.data == 0 {
              continue;
            }
            // The rejection latches on both sides, so either waiter reports the
            // error instead of parking on a filter the kernel never installed.
            if let Some(ready) = inner.reactor.ready.lookup(ReadyKey::decode(ev.udata)) {
              ready.note_interest_error(ev.data as i32, &mut waker_li);
            }
            done += 1;
            continue;
          }
          // Another filter belongs to a layer that is not compiled in.
          if ev.filter != EVFILT_READ && ev.filter != EVFILT_WRITE {
            continue;
          }
          let eof = ev.flags & EV_EOF != 0;
          // XNU reports the pending socket error in `fflags` on EOF and reset.
          let err = eof && ev.fflags != 0;
          // The kernel byte count only describes a readable descriptor, and
          // never exceeds the 32-bit hint field.
          let rd_hint = if ev.filter == EVFILT_READ {
            Some(ev.data.clamp(0, i64::from(u32::MAX)) as u32)
          } else {
            None
          };
          if let Some(ready) = inner.reactor.ready.lookup(ReadyKey::decode(ev.udata)) {
            let report = ready_event(ev.filter, eof, err, rd_hint);
            ready.on_event(report, Self::WRITE_MASK, &mut waker_li);
          }
          done += 1;
        }
      }
    }
    // Wakers run only after the cell borrow is gone, so a woken task can enter
    // the driver again immediately.
    #[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
    self.wake_and_recycle(waker_li);
    done += self.drain_aux();
    Ok(done)
  }

  fn has_dirty_reclaim(&self) -> bool {
    let inner = self.inner.borrow();
    if inner.change_li.capacity() > IDLE_CHANGE_CAP || inner.aux.has_idle_capacity(IDLE_CHANGE_CAP)
    {
      return true;
    }
    #[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
    if inner.waker_buf.capacity() > IDLE_CHANGE_CAP {
      return true;
    }
    #[cfg(feature = "net")]
    {
      // Segments full of live sockets are the steady state and give the idle
      // pass nothing to do, however many of them there are; only a segment with
      // no live slot is worth a pass, so an active loop is never woken at the
      // idle rate.
      if inner.reactor.has_reclaim() || inner.reactor.ready.has_idle_seg() {
        return true;
      }
    }
    drop(inner);
    #[cfg(feature = "fs")]
    if let Some(pool) = self.fs_pool.get()
      && pool.has_dirty_reclaim()
    {
      return true;
    }
    false
  }

  #[inline]
  fn raw_poll_handle(&self) -> Option<usize> {
    Some(self.kq_fd() as usize)
  }

  fn reclaim_idle(&self) {
    #[cfg(any(feature = "net", feature = "fs"))]
    let now_ns = mono_now_ns();
    {
      let mut inner = self.inner.borrow_mut();
      if inner.staged_len() == 0 && inner.change_li.capacity() > IDLE_CHANGE_CAP {
        inner.change_li = Vec::new();
        inner.change_head = 0;
        #[cfg(feature = "net")]
        {
          inner.dead_change_cnt = 0;
        }
      }
      inner.aux.reclaim_idle(IDLE_CHANGE_CAP);
      #[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
      if inner.waker_buf.is_empty() && inner.waker_buf.capacity() > IDLE_CHANGE_CAP {
        inner.waker_buf = Vec::new();
      }
      #[cfg(feature = "net")]
      inner.reactor.ready.reclaim_idle();
    }
    #[cfg(feature = "net")]
    {
      // Dead hooks are pruned while the cell is borrowed, but every callback
      // runs after the borrow ends so a hook may re-enter the driver.
      let hook_li = self.inner.borrow_mut().reactor.reclaim_live();
      for hook in hook_li {
        hook.on_reclaim(now_ns);
      }
    }
    #[cfg(feature = "fs")]
    if let Some(pool) = self.fs_pool.get() {
      pool.reclaim_idle(now_ns);
    }
  }

  fn local_wake(&self) -> MacWake {
    self.wake.clone()
  }
}

#[cfg(test)]
#[expect(
  clippy::disallowed_types,
  reason = "test helpers signal a parked loop from a spawned thread with a shared flag"
)]
#[expect(
  clippy::disallowed_methods,
  reason = "the wake test rings a parked loop from a spawned thread"
)]
#[path = "../tests/unit/kqueue.rs"]
pub(crate) mod test;
