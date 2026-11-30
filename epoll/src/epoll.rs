#![cfg(target_os = "linux")]

//! `epoll` event loop and platform assembly of the Linux readiness backend.
//!
//! One `epoll` descriptor carries the whole loop: every socket registers one
//! edge-triggered read interest at adoption, readiness comes back through
//! `epoll_pwait2` (with an `epoll_wait` millisecond fallback on kernels older
//! than 5.11), and the cross-thread wake handle is a single `eventfd`
//! registered on the same descriptor. Edge triggering reports a readiness
//! transition once; the readiness cache and the read-side invariant in
//! `crate::net` carry the "may still hold data" knowledge to the next wait.
//! `HIO_EPOLL_ET=0` opts a loop back into level triggering at construction.

#[cfg(any(feature = "fs", feature = "watch"))]
use std::cell::OnceCell;
#[cfg(feature = "net")]
use std::env;
use std::{
  cell::{Cell, RefCell},
  io,
  mem::take,
  os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
  ptr,
  rc::{Rc, Weak},
  task::Waker,
  time::Duration,
};

#[cfg(feature = "fs")]
use hio_fsblock::FsPool;
#[cfg(feature = "signal")]
use hio_linux_sys::signal::LinuxSignalState;
use hio_linux_sys::topo::LinuxTopo as EpollTopo;
#[cfg(any(feature = "net", feature = "fs"))]
use hio_linux_sys::topo::mono_now_ns;
#[cfg(feature = "watch")]
use hio_linux_sys::watch::InotifyMux;
use hio_posix::aux::{AuxDrain, AuxList, wake_li};
#[cfg(feature = "signal")]
use hio_posix::signal::POSIX_SUPPORTED;
use hio_reactor::ReactorInner;
#[cfg(feature = "net")]
use hio_reactor::{INTEREST_ET, INTEREST_WRITE, ReactorHost, SockReady};
#[cfg(any(feature = "net", feature = "watch"))]
use hio_slab::ReadyKey;
#[cfg(feature = "net")]
use hio_trait::ReclaimHook;
use hio_trait::{
  Cap, DriverCfg, IoDriver, IoError, IoResult, Platform, ReactorKind, SignalSet, Topology,
};
#[cfg(any(feature = "net", feature = "watch"))]
use libc::EPOLL_CTL_DEL;
#[cfg(feature = "net")]
use libc::{EBADF, EPOLL_CTL_MOD, EPOLLET, EPOLLOUT, EPOLLRDHUP};
use libc::{
  EINTR, ENOSYS, EPOLL_CLOEXEC, EPOLL_CTL_ADD, EPOLLIN, SYS_epoll_pwait2, c_int, c_void,
  epoll_create1, epoll_ctl, epoll_event, epoll_wait, syscall,
};

#[cfg(feature = "watch")]
use crate::mount::MountState;
#[cfg(feature = "net")]
use crate::net::ready_event;
use crate::wake::{EpollWake, WAKE_UDATA};
#[cfg(feature = "watch")]
use crate::watch::WatchState;

/// Bit that marks a user value as a watch token instead of a socket key.
#[cfg(feature = "watch")]
pub(crate) const WATCH_TAG_BIT: u64 = 1u64 << 63;

/// User value every mount-watch interest registers with.
///
/// A live watch token always carries a nonzero generation in bits 32..62, and a
/// socket key never sets bit 63, so this value names a mount interest without
/// overlapping either kind. Mount changes are namespace-wide, so one shared
/// value is enough: a report raises every open mount watch.
#[cfg(feature = "watch")]
pub(crate) const MOUNT_UDATA: u64 = WATCH_TAG_BIT | 1;

/// Signals the compiled readiness backend can deliver.
#[cfg(feature = "signal")]
const CAP_SIGNAL: SignalSet = POSIX_SUPPORTED;

/// Signals the compiled readiness backend can deliver.
#[cfg(not(feature = "signal"))]
const CAP_SIGNAL: SignalSet = SignalSet::EMPTY;

/// Events harvested by one `epoll_wait` call.
const EVENT_BATCH_CAP: usize = 128;

/// Event slots retained while the loop is idle.
///
/// A burst grows the batch; once it drains, [`IoDriver::reclaim_idle`] releases
/// the buffer instead of keeping one slot per event seen.
const IDLE_EVENT_CAP: usize = 32;

/// Longest wait handed to the kernel, in milliseconds.
///
/// A longer caller timeout is clamped instead of being passed on, so a
/// `Duration::MAX` wait can never overflow the signed kernel argument.
const MAX_TIMEOUT_MS: i32 = i32::MAX;

/// Nanoseconds in one second, the unit the kernel widens `tv_sec` into.
const NS_PER_SEC: i64 = 1_000_000_000;

/// Largest second count the kernel can widen into its s64 nanosecond timeout.
///
/// `epoll_pwait2` computes `tv_sec * 10^9` as an s64 ktime, so a second count
/// past `i64::MAX / 10^9` would wrap into a negative timeout that returns
/// immediately and turns the caller's wait into a busy loop.
const MAX_WAIT_SEC: u64 = (i64::MAX / NS_PER_SEC) as u64;

/// Whether this kernel provides the nanosecond `epoll_pwait2` syscall.
///
/// The first wait probes it once; an `ENOSYS` answer pins the answer for the
/// life of the loop, so an old kernel pays a single failed syscall and every
/// later turn reaches `epoll_wait` directly.
const PWAIT2_UNKNOWN: u8 = 0;
/// The kernel answered an `epoll_pwait2` probe, so every wait uses it.
const PWAIT2_READY: u8 = 1;
/// The kernel reports `ENOSYS`, so every wait uses the millisecond call.
const PWAIT2_ABSENT: u8 = 2;

/// Nanosecond timeout the raw `epoll_pwait2` syscall reads.
///
/// The syscall takes the 64-bit `__kernel_timespec` layout on every
/// architecture, which differs from `libc::timespec` on 32-bit targets.
#[repr(C)]
struct KernelTimespec {
  /// Whole seconds of the timeout.
  sec: i64,
  /// Nanoseconds within the second.
  nsec: i64,
}

/// Read interest every adopted socket registers.
///
/// Errors and hang-ups are always reported, so only the two data directions and
/// the peer half-close need to be requested. The read side is edge-triggered
/// unless the loop opted out with `HIO_EPOLL_ET=0`.
#[cfg(feature = "net")]
#[inline]
fn sock_interest(et_read: bool) -> u32 {
  let base = EPOLLIN as u32 | EPOLLRDHUP as u32;
  if et_read { base | EPOLLET as u32 } else { base }
}

/// Write interest, armed only while a writer is parked.
///
/// Level-triggered `EPOLLOUT` is true for almost every socket, so registering it
/// with the read interest would keep `epoll_wait` from ever sleeping. It stays
/// level-triggered even when the read side is edge-triggered.
#[cfg(feature = "net")]
const WRITE_INTEREST: u32 = EPOLLOUT as u32;

/// Whether this loop registers socket read interests as edge-triggered.
///
/// `HIO_EPOLL_ET=0` opts out at runtime for a kernel or workload that needs the
/// level-triggered contract. The answer is read once when the loop is built, so
/// no wait or dispatch path ever consults the environment.
#[cfg(feature = "net")]
fn read_et_enabled() -> bool {
  match env::var_os("HIO_EPOLL_ET") {
    Some(value) => value != "0",
    None => true,
  }
}

thread_local! {
  /// Interest changes that could not borrow a loop from inside its own turn.
  #[cfg(feature = "net")]
  static DEFER_INTEREST_LI: RefCell<Vec<DeferredInterest>> = const { RefCell::new(Vec::new()) };
  /// Slot releases whose loop was borrowed when the handle dropped.
  #[cfg(feature = "net")]
  static DEFER_RELEASE_LI: RefCell<Vec<DeferredRelease>> = const { RefCell::new(Vec::new()) };
  /// Mount watch releases whose loop was borrowed when the handle dropped.
  ///
  /// The descriptor travels with the slot, so it stays open until the queued
  /// release actually removes the interest.
  #[cfg(feature = "watch")]
  static DEFER_MOUNT_LI: RefCell<Vec<DeferredMountRelease>> = const { RefCell::new(Vec::new()) };
  /// Watch registration releases whose loop was borrowed when the guard
  /// dropped, such as a future dropped from inside one of its completions.
  #[cfg(feature = "watch")]
  static DEFER_WATCH_LI: RefCell<Vec<DeferredWatchRelease>> = const { RefCell::new(Vec::new()) };
}

/// One queued write-interest change: owning loop and slot.
///
/// The descriptor is looked up from the live slot when the entry is drained, so
/// a change queued for a socket that was released in the meantime is dropped
/// instead of touching a reused descriptor number.
#[cfg(feature = "net")]
struct DeferredInterest {
  /// Loop that queued the change.
  owner: Weak<RefCell<DriverInner>>,
  /// Slot whose interest the change addresses.
  key: ReadyKey,
  /// Whether the writable interest is armed or dropped.
  on: bool,
}

/// One queued slot release: owning loop, slot and descriptor.
///
/// The descriptor stays open until the kernel registration and the slot are
/// gone, so no later adoption can reuse its number under a stale interest.
#[cfg(feature = "net")]
struct DeferredRelease {
  /// Loop that queued the release.
  owner: Weak<RefCell<DriverInner>>,
  /// Slot the release frees.
  key: ReadyKey,
  /// Descriptor that stays open until the release runs.
  fd: OwnedFd,
}

/// Queues one writable-interest change for the next turn of its owning loop.
#[cfg(feature = "net")]
pub(crate) fn defer_write_interest(owner: &Weak<RefCell<DriverInner>>, key: ReadyKey, on: bool) {
  DEFER_INTEREST_LI.with(|li| {
    li.borrow_mut().push(DeferredInterest {
      owner: owner.clone(),
      key,
      on,
    })
  });
}

/// Queues one slot release for the next turn of its owning loop.
#[cfg(feature = "net")]
pub(crate) fn defer_release(owner: &Weak<RefCell<DriverInner>>, key: ReadyKey, fd: OwnedFd) {
  DEFER_RELEASE_LI.with(|li| {
    li.borrow_mut().push(DeferredRelease {
      owner: owner.clone(),
      key,
      fd,
    })
  });
}

/// One queued mount watch release: owning loop, slot and descriptor.
#[cfg(feature = "watch")]
type DeferredMountRelease = (Weak<RefCell<DriverInner>>, ReadyKey, Rc<OwnedFd>);

/// One queued watch registration release: owning loop, token and descriptor.
///
/// The descriptor is only a number here because the caller keeps it open for
/// the whole registration; the queued release removes the interest by token.
#[cfg(feature = "watch")]
type DeferredWatchRelease = (Weak<RefCell<DriverInner>>, u64, RawFd);

/// Queues one mount watch release for the next turn of its owning loop.
///
/// The owning loop travels with the entry, so a loop that drains the queue
/// never removes a slot of another driver that happens to share the thread.
#[cfg(feature = "watch")]
pub(crate) fn defer_mount_release(
  owner: Weak<RefCell<DriverInner>>,
  slot: ReadyKey,
  fd: Rc<OwnedFd>,
) {
  DEFER_MOUNT_LI.with(|li| li.borrow_mut().push((owner, slot, fd)));
}

/// Queues one watch registration release for the next turn of its loop.
#[cfg(feature = "watch")]
pub(crate) fn defer_watch_release(owner: Weak<RefCell<DriverInner>>, token: u64, fd: RawFd) {
  DEFER_WATCH_LI.with(|li| li.borrow_mut().push((owner, token, fd)));
}

/// Linux readiness backend selected by the runtime assembly.
pub struct EpollPlatform;

/// State shared by every handle of one loop.
///
/// Declared `pub` only because the public `FsBlockHost::Owner` associated type
/// names it; the module itself stays private, so the type is not reachable from
/// outside this crate.
pub struct DriverInner {
  /// Descriptor every interest is registered on.
  ep_fd: OwnedFd,
  /// Event batch reused by every turn.
  event_li: Vec<epoll_event>,
  /// Socket-layer state shared with the readiness engine.
  pub(crate) reactor: ReactorInner,
  /// Whether socket read interests are registered edge-triggered.
  #[cfg(feature = "net")]
  et_read: bool,
  /// Directory, process and raw-descriptor watches registered by this loop.
  #[cfg(feature = "watch")]
  pub(crate) watch: WatchState,
  /// Mount-table watches registered by this loop.
  #[cfg(feature = "watch")]
  pub(crate) mount: MountState,
  /// Auxiliary drain hooks, drained around every wait.
  aux: AuxList,
  /// Waker list reused by every turn instead of allocating per turn.
  pub(crate) waker_li: Vec<Waker>,
}

impl DriverInner {
  /// Registers `fd` with the interest mask of an adopted socket.
  #[cfg(feature = "net")]
  pub(crate) fn register_sock(&mut self, fd: RawFd, ready: &Rc<SockReady>) -> IoResult<ReadyKey> {
    let key = self.reactor.ready.register(Rc::downgrade(ready));
    if let Err(err) = self.register_fd(fd, key.encode(), sock_interest(self.et_read)) {
      self.reactor.ready.unregister(key);
      return Err(err);
    }
    // The kernel now holds exactly this read mode, so a later change starts
    // from the mode it really registered instead of a guessed default.
    ready.set_interest_mode(if self.et_read { INTEREST_ET } else { 0 });
    Ok(key)
  }

  /// Registers one descriptor with `data` as the value `epoll_wait` reports.
  pub(crate) fn register_fd(&mut self, fd: RawFd, data: u64, interest: u32) -> IoResult<()> {
    let mut ev = epoll_event {
      events: interest,
      u64: data,
    };
    // SAFETY: `ep_fd` is a live epoll descriptor, `fd` is open for this call,
    // and `ev` is one fully initialized event.
    let rc = unsafe { epoll_ctl(self.ep_fd.as_raw_fd(), EPOLL_CTL_ADD, fd, &raw mut ev) };
    if rc == 0 {
      return Ok(());
    }
    Err(IoError::from(io::Error::last_os_error()))
  }

  /// Arms or drops the writable interest of one adopted socket.
  #[cfg(feature = "net")]
  pub(crate) fn set_write_interest(&mut self, key: ReadyKey, fd: RawFd, on: bool) -> IoResult<()> {
    let mut ev = epoll_event {
      events: sock_interest(self.et_read) | if on { WRITE_INTEREST } else { 0 },
      u64: key.encode(),
    };
    // SAFETY: `ep_fd` is a live epoll descriptor, `fd` was registered by this
    // loop, and `ev` is one fully initialized event.
    let rc = unsafe { epoll_ctl(self.ep_fd.as_raw_fd(), EPOLL_CTL_MOD, fd, &raw mut ev) };
    if rc == 0 {
      return Ok(());
    }
    Err(IoError::from(io::Error::last_os_error()))
  }

  /// Removes `fd` from the loop; a missing interest is not an error.
  #[cfg(any(feature = "net", feature = "watch"))]
  pub(crate) fn unregister_fd(&mut self, fd: RawFd) {
    // SAFETY: `ep_fd` is a live epoll descriptor and `fd` was registered by
    // this loop before the call.
    let _ = unsafe { epoll_ctl(self.ep_fd.as_raw_fd(), EPOLL_CTL_DEL, fd, ptr::null_mut()) };
  }

  /// Releases the readiness slot of a closed socket.
  #[cfg(feature = "net")]
  pub(crate) fn unregister_sock(&mut self, key: ReadyKey, fd: RawFd) {
    self.unregister_fd(fd);
    self.reactor.ready.unregister(key);
  }

  /// Adds one weak reclaim hook; dead hooks are pruned on the idle pass.
  #[cfg(feature = "net")]
  pub(crate) fn add_reclaim(&mut self, hook: Weak<dyn ReclaimHook>) {
    self.reactor.add_reclaim(hook);
  }
}

/// Linux readiness backend: one `epoll` loop per core.
pub struct EpollDriver {
  inner: Rc<RefCell<DriverInner>>,
  /// Signal watches owned by this loop.
  ///
  /// Declared before `wake` so its fallback drop runs while the event
  /// descriptor the handler writes into can still be open.
  #[cfg(feature = "signal")]
  pub(crate) signal: Rc<RefCell<LinuxSignalState>>,
  wake: EpollWake,
  /// Geometry this driver was built with.
  cfg: DriverCfg,
  /// Cached availability of the nanosecond wait, as one `PWAIT2_*` state.
  ///
  /// The loop is thread-per-core, so a plain `Cell` is enough and the probe
  /// costs no atomic operation.
  pwait2: Cell<u8>,
  /// Whether any signal watch is armed.
  ///
  /// Cached so a turn without a watch skips the signal state borrow entirely;
  /// it is refreshed whenever a watch is armed, released or drained.
  #[cfg(feature = "signal")]
  pub(crate) signal_armed: Cell<bool>,
  /// Disk pool of this loop, started on its first file operation.
  #[cfg(feature = "fs")]
  fs_pool: OnceCell<Rc<FsPool>>,
  /// Shared `inotify` multiplexer for directory watches on this loop.
  #[cfg(feature = "watch")]
  inotify: OnceCell<Rc<InotifyMux>>,
}

impl EpollDriver {
  /// Opens the epoll descriptor, registers the wake event and builds the loop.
  fn new(cfg: &DriverCfg) -> IoResult<(Rc<Self>, EpollWake)> {
    // SAFETY: `EPOLL_CLOEXEC` is a flag with no pointer argument; a successful
    // call returns a fresh descriptor that no other owner holds.
    let raw_fd = unsafe { epoll_create1(EPOLL_CLOEXEC) };
    if raw_fd < 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    // SAFETY: `raw_fd` is fresh and this value is its only owner.
    let ep_fd = unsafe { OwnedFd::from_raw_fd(raw_fd) };
    let wake = EpollWake::new()?;
    // A fresh loop starts at the idle size so it reports clean; a saturated turn
    // grows the batch to `EVENT_BATCH_CAP` and the idle pass shrinks it back.
    let mut inner = DriverInner {
      ep_fd,
      event_li: vec![epoll_event { events: 0, u64: 0 }; IDLE_EVENT_CAP],
      reactor: ReactorInner::new(),
      #[cfg(feature = "net")]
      et_read: read_et_enabled(),
      #[cfg(feature = "watch")]
      watch: WatchState::new(),
      #[cfg(feature = "watch")]
      mount: MountState::new(),
      aux: AuxList::new(),
      waker_li: Vec::new(),
    };
    inner.register_fd(wake.fd(), WAKE_UDATA, EPOLLIN as u32)?;
    let driver = Rc::new(Self {
      inner: Rc::new(RefCell::new(inner)),
      #[cfg(feature = "signal")]
      signal: LinuxSignalState::new(wake.fd()),
      wake,
      cfg: *cfg,
      pwait2: Cell::new(PWAIT2_UNKNOWN),
      #[cfg(feature = "signal")]
      signal_armed: Cell::new(false),
      #[cfg(feature = "fs")]
      fs_pool: OnceCell::new(),
      #[cfg(feature = "watch")]
      inotify: OnceCell::new(),
    });
    Ok((Rc::clone(&driver), driver.wake.clone()))
  }

  /// Shared `inotify` multiplexer of this loop, opened on first watch.
  #[cfg(feature = "watch")]
  pub(crate) fn inotify_mux(&self) -> IoResult<&Rc<InotifyMux>> {
    hio_linux_sys::watch::inotify_mux(&self.inotify)
  }

  /// Geometry this driver was built with.
  #[inline]
  pub fn cfg(&self) -> DriverCfg {
    self.cfg
  }

  /// Number of socket slots currently registered on this loop.
  ///
  /// A release queued from inside a turn only lands on the next turn of the
  /// owning loop, so this count also reports how many queued releases are
  /// still pending.
  #[cfg(feature = "net")]
  #[inline]
  pub fn live_slot_cnt(&self) -> usize {
    self.inner.borrow().reactor.ready.live_cnt()
  }

  /// Inner loop state, shared with the handles adopted by this driver.
  #[cfg(any(feature = "net", feature = "fs", feature = "watch"))]
  #[inline]
  pub(crate) fn inner(&self) -> &Rc<RefCell<DriverInner>> {
    &self.inner
  }

  /// Registers one weak auxiliary drain hook.
  pub fn register_aux_drain(&self, hook: Weak<dyn AuxDrain>) {
    self.inner.borrow_mut().aux.register(hook);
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
    let pool = FsPool::start(self.local_wake(), "hio-epoll-fs")?;
    // The pool drains its completions on this loop before the wait sleeps.
    self.register_aux_drain(Rc::downgrade(&pool) as Weak<dyn AuxDrain>);
    let _ = self.fs_pool.set(pool);
    Ok(self.fs_pool.get().expect("the disk pool was just stored"))
  }

  /// Drives one signal-state drain under its borrow and refreshes the armed
  /// cache.
  ///
  /// The state borrow ends before the cache is refreshed and before the
  /// caller runs the collected wakers, so a woken task may enter the loop
  /// again immediately.
  #[cfg(feature = "signal")]
  fn drain_signal(&self, out_waker_li: &mut Vec<Waker>) -> usize {
    let mut state = self.signal.borrow_mut();
    let hit = if state.is_armed() {
      state.drain(out_waker_li)
    } else {
      0
    };
    let armed = state.is_armed();
    // The borrow must end before the cache is refreshed.
    drop(state);
    self.signal_armed.set(armed);
    hit
  }

  /// Waits for readiness and dispatches every event of the turn.
  fn wait(&self, timeout: Option<Duration>) -> IoResult<usize> {
    // Deferred interest changes are applied under the borrow, then the hooks
    // are upgraded and run after it ended: a hook may drain a pool whose
    // payload destructors enter this driver again.
    // Wakers of released mount slots leave the loop borrow here, before their
    // destructors can re-enter the driver.
    #[cfg(feature = "watch")]
    let mut released_waker_li = Vec::new();
    // Wakers released by a rejected deferred interest change; they run after
    // the loop borrow so a woken task may enter the driver again.
    #[cfg(feature = "net")]
    let mut deferred_waker_li = Vec::new();
    // Queues are thread-local, so every queue entry names the loop that owns
    // it: another loop of this thread must never drain or remove its slots.
    // A clean turn owns no queued entry, so it pays no weak downgrade and no
    // queue borrow; the scan only tells whether a drain is worth entering.
    #[cfg(any(feature = "net", feature = "watch"))]
    let mut defer_pending = false;
    #[cfg(feature = "net")]
    {
      defer_pending |= !DEFER_INTEREST_LI.with(|li| li.borrow().is_empty());
      defer_pending |= !DEFER_RELEASE_LI.with(|li| li.borrow().is_empty());
    }
    #[cfg(feature = "watch")]
    {
      defer_pending |= !DEFER_MOUNT_LI.with(|li| li.borrow().is_empty());
      defer_pending |= !DEFER_WATCH_LI.with(|li| li.borrow().is_empty());
    }
    #[cfg(any(feature = "net", feature = "watch"))]
    let me = defer_pending.then(|| Rc::downgrade(&self.inner));
    let (raced, live_li) = {
      let mut inner = self.inner.borrow_mut();
      #[cfg(any(feature = "net", feature = "watch"))]
      if let Some(me) = &me {
        #[cfg(feature = "net")]
        if !DEFER_INTEREST_LI.with(|li| li.borrow().is_empty()) {
          DEFER_INTEREST_LI.with(|li| {
            let mut queue = li.borrow_mut();
            let mut keep_li = Vec::new();
            for entry in queue.drain(..) {
              if !entry.owner.ptr_eq(me) {
                keep_li.push(entry);
                continue;
              }
              // The descriptor comes from the live slot, so a change queued for a
              // socket that was released before this turn is dropped instead of
              // touching a reused descriptor number.
              if let Some(ready) = inner.reactor.ready.lookup(entry.key) {
                let fd = ready.raw_fd();
                if fd >= 0 {
                  match inner.set_write_interest(entry.key, fd, entry.on) {
                    Ok(()) => {
                      if entry.on {
                        ready.mark_write_armed();
                      } else {
                        ready.mark_write_disarmed();
                      }
                    }
                    Err(err) => {
                      // A failed arm leaves no interest behind; a failed drop
                      // keeps the armed flag so the next writable report retries
                      // the removal instead of busy-looping on an interest the
                      // kernel still holds.
                      if entry.on {
                        ready.mark_write_disarmed();
                      }
                      ready.note_interest_error(
                        err.raw_os_error().unwrap_or(EBADF),
                        &mut deferred_waker_li,
                      );
                    }
                  }
                }
              }
            }
            if !keep_li.is_empty() {
              queue.extend(keep_li);
            }
          });
        }
        #[cfg(feature = "net")]
        if !DEFER_RELEASE_LI.with(|li| li.borrow().is_empty()) {
          DEFER_RELEASE_LI.with(|li| {
            let mut queue = li.borrow_mut();
            let mut keep_li = Vec::new();
            for entry in queue.drain(..) {
              if !entry.owner.ptr_eq(me) {
                keep_li.push(entry);
                continue;
              }
              // The kernel registration and the slot leave first, and only then
              // is the descriptor dropped: its number must stay taken until no
              // stale interest points at it anymore.
              inner.unregister_sock(entry.key, entry.fd.as_raw_fd());
              drop(entry.fd);
            }
            if !keep_li.is_empty() {
              queue.extend(keep_li);
            }
          });
        }
        #[cfg(feature = "watch")]
        if !DEFER_MOUNT_LI.with(|li| li.borrow().is_empty()) {
          // A release queued by a handle of another loop stays in the queue, so
          // this loop never removes a slot that belongs to a different driver.
          let pending_li = DEFER_MOUNT_LI.with(|li| take(&mut *li.borrow_mut()));
          let mut keep_li = Vec::new();
          for (owner, slot, fd) in pending_li {
            if owner.ptr_eq(me) {
              inner.unregister_fd(fd.as_raw_fd());
              if let Some(waker) = inner.mount.remove(slot) {
                released_waker_li.push(waker);
              }
            } else {
              keep_li.push((owner, slot, fd));
            }
          }
          if !keep_li.is_empty() {
            DEFER_MOUNT_LI.with(|li| li.borrow_mut().extend(keep_li));
          }
        }
        #[cfg(feature = "watch")]
        if !DEFER_WATCH_LI.with(|li| li.borrow().is_empty()) {
          // A guard that dropped while this loop was borrowed queued its
          // registration here; the interest and the slot leave under one borrow,
          // and the waker runs after it.
          let pending_li = DEFER_WATCH_LI.with(|li| take(&mut *li.borrow_mut()));
          let mut keep_li = Vec::new();
          for (owner, token, fd) in pending_li {
            if owner.ptr_eq(me) {
              inner.unregister_fd(fd);
              if let Some(slot) = inner.watch.remove(token) {
                released_waker_li.extend(slot.waker);
              }
            } else {
              keep_li.push((owner, token, fd));
            }
          }
          if !keep_li.is_empty() {
            DEFER_WATCH_LI.with(|li| li.borrow_mut().extend(keep_li));
          }
        }
      }
      (self.wake.reset_to_idle(), inner.aux.take_live())
    };
    #[cfg(feature = "watch")]
    drop(released_waker_li);
    #[cfg(feature = "net")]
    wake_li(&mut deferred_waker_li);
    let aux_before: usize = live_li.iter().map(|hook| hook.drain()).sum();
    self.inner.borrow_mut().aux.give_back(live_li);
    // A delivery latched before this turn must not be followed by a sleep that
    // would delay the task waiting for it, so the turn ends without a kernel
    // wait. The drain runs outside the loop borrow, and the wakers run after
    // the signal state borrow ended, so a woken task may enter the loop again.
    #[cfg(feature = "signal")]
    if self.signal_armed.get() {
      let mut waker_li = Vec::new();
      let hit = self.drain_signal(&mut waker_li);
      if hit != 0 {
        wake_li(&mut waker_li);
        self.wake.set_awake();
        return Ok(hit);
      }
    }
    // A notification that raced with the idle transition must not be slept
    // through, so the turn degrades to a non-blocking harvest.
    let wait_timeout = if aux_before != 0 || raced {
      Some(Duration::ZERO)
    } else {
      timeout
    };
    // The wait needs only the descriptor and the event batch, so the loop is
    // released before the kernel parks this core instead of staying borrowed
    // for the whole sleep. The batch leaves the loop as well, so the bodies
    // that apply an event may borrow it mutably; it is put back once every
    // event of the turn has been dispatched.
    let (ep_fd, mut event_li) = {
      let mut inner = self.inner.borrow_mut();
      (inner.ep_fd.as_raw_fd(), take(&mut inner.event_li))
    };
    let cap = event_li.len();
    let n = loop {
      match self.wait_once(ep_fd, &mut event_li, wait_timeout) {
        Ok(n) => break n,
        Err(err) if err.raw_os_error() == Some(EINTR) => continue,
        Err(err) => {
          // The loop was marked idle before the call, so it must end the turn
          // running: an error must never leave the flag asleep outside the
          // `IDLE -> NOTIFIED -> AWAKE` cycle every sender relies on. The
          // event batch goes back too, so the next turn harvests into it.
          self.inner.borrow_mut().event_li = event_li;
          self.wake.set_awake();
          return Err(err);
        }
      }
    };
    // One borrow dispatches the whole batch, restores the buffer and updates
    // the wake state, so the loop is never taken three times for one turn.
    let mut inner = self.inner.borrow_mut();
    let mut waker_li = take(&mut inner.waker_li);
    let mut wake_cnt = 0usize;
    for &ev in event_li.iter().take(n) {
      if ev.u64 == WAKE_UDATA {
        wake_cnt += 1;
        continue;
      }
      #[cfg(feature = "watch")]
      if ev.u64 == MOUNT_UDATA {
        inner.mount.on_event(&mut waker_li);
        continue;
      }
      #[cfg(feature = "watch")]
      if (ev.u64 & WATCH_TAG_BIT) != 0 {
        inner.watch.on_event(ev.u64, ev.events, &mut waker_li);
        continue;
      }
      #[cfg(feature = "net")]
      if let Some(ready) = inner.reactor.ready.lookup(ReadyKey::decode(ev.u64)) {
        let report = ready_event(ev.events);
        ready.on_event(report, Self::WRITE_MASK, &mut waker_li);
        if ev.events & WRITE_INTEREST != 0
          && !ready.has_write_waiter()
          && ready.interest_mode() & INTEREST_WRITE != 0
        {
          // Nobody consumed the writable edge: park-time interest is done.
          // The mode bit gates the `EPOLL_CTL_MOD`, so a report that carries
          // no interest to drop never turns into a kernel call.
          match inner.set_write_interest(ready.key(), ready.raw_fd(), false) {
            Ok(()) => ready.mark_write_disarmed(),
            Err(err) => {
              ready.note_interest_error(err.raw_os_error().unwrap_or(EBADF), &mut waker_li);
            }
          }
        }
      }
    }
    // A saturated batch means the next turn needs every slot too, so grow the
    // buffer here, after the events were read; `reclaim_idle` shrinks it back
    // to `IDLE_EVENT_CAP` once the loop drains.
    if n == cap && cap < EVENT_BATCH_CAP {
      event_li.resize(EVENT_BATCH_CAP, epoll_event { events: 0, u64: 0 });
    }
    inner.event_li = event_li;
    // Consume the counter before re-arming. `set_awake` stores `AWAKE` and thus
    // clears a `NOTIFIED` bit set before that store, so it is only safe at this
    // point of the turn: the loop drains its source after this call, which picks
    // up any work published before the store, while a wake that sets the bit
    // after the store is seen by the next `reset_to_idle`, which then skips the
    // sleep. The wake descriptor is registered level-triggered (`EPOLLIN`
    // without `EPOLLET`), so a write racing this drain also leaves the counter
    // readable and the next wait returns immediately.
    if wake_cnt != 0 {
      self.wake.drain();
    }
    self.wake.set_awake();
    drop(inner);
    // A signal that interrupted the wait, or arrived beside the events this
    // turn harvested, is latched before the wakers run: a woken task may enter
    // the loop again as soon as the list drains, so the state borrow ends first.
    #[cfg(feature = "signal")]
    let sig_hit = if self.signal_armed.get() {
      self.drain_signal(&mut waker_li)
    } else {
      0
    };
    #[cfg(not(feature = "signal"))]
    let sig_hit = 0usize;
    wake_li(&mut waker_li);
    waker_li.clear();
    // The post-wake drain runs without the driver borrow for the same reason as
    // the pre-wait drain.
    let live_li = self.inner.borrow_mut().aux.take_live();
    let aux_cnt: usize = live_li.iter().map(|hook| hook.drain()).sum();
    self.inner.borrow_mut().aux.give_back(live_li);
    if let Ok(mut inner) = self.inner.try_borrow_mut() {
      inner.waker_li = waker_li;
    }
    Ok(n + aux_cnt + sig_hit)
  }

  /// Runs one blocking wait with the widest timeout the kernel accepts.
  ///
  /// A kernel older than 5.11 answers the nanosecond syscall with `ENOSYS`;
  /// the answer is cached so only the first turn pays the probe and every
  /// later turn reaches `epoll_wait` directly.
  fn wait_once(
    &self,
    ep_fd: RawFd,
    event_li: &mut [epoll_event],
    timeout: Option<Duration>,
  ) -> IoResult<usize> {
    let event_cap = event_li.len() as c_int;
    if self.pwait2.get() != PWAIT2_ABSENT {
      let timeout_ts = duration_to_timespec(timeout);
      let timeout_ptr = timeout_ts.as_ref().map_or(ptr::null(), ptr::from_ref);
      // SAFETY: `ep_fd` is a live epoll descriptor, `event_li` holds
      // `event_cap` writable slots, `timeout_ptr` is either null or names one
      // initialized `KernelTimespec`, and the null signal mask with a zero
      // size makes the kernel skip the set without reading either argument.
      let rc = unsafe {
        syscall(
          SYS_epoll_pwait2,
          ep_fd,
          event_li.as_mut_ptr(),
          event_cap,
          timeout_ptr,
          ptr::null::<c_void>(),
          0usize,
        )
      };
      if rc >= 0 {
        if self.pwait2.get() == PWAIT2_UNKNOWN {
          self.pwait2.set(PWAIT2_READY);
        }
        return Ok(rc as usize);
      }
      let err = io::Error::last_os_error();
      if err.raw_os_error() != Some(ENOSYS) {
        // Any other answer proves the syscall exists, even when this call
        // failed; a later turn may still succeed with the same arguments.
        if self.pwait2.get() == PWAIT2_UNKNOWN {
          self.pwait2.set(PWAIT2_READY);
        }
        return Err(IoError::from(err));
      }
      // The kernel predates the nanosecond wait, so never probe it again.
      self.pwait2.set(PWAIT2_ABSENT);
    }
    let timeout_ms = duration_to_ms(timeout);
    // SAFETY: `ep_fd` is a live epoll descriptor and `event_li` holds
    // `event_cap` writable slots for the whole call.
    let rc = unsafe { epoll_wait(ep_fd, event_li.as_mut_ptr(), event_cap, timeout_ms) };
    if rc >= 0 {
      Ok(rc as usize)
    } else {
      Err(IoError::from(io::Error::last_os_error()))
    }
  }
}

impl Platform for EpollPlatform {
  type Topo = EpollTopo;
  type Wake = EpollWake;
  type Driver = EpollDriver;

  fn probe_topo() -> IoResult<EpollTopo> {
    EpollTopo::probe()
  }

  fn new_driver(cfg: &DriverCfg) -> IoResult<(Rc<EpollDriver>, EpollWake)> {
    EpollDriver::new(cfg)
  }
}

impl IoDriver for EpollDriver {
  type Wake = EpollWake;

  /// Readiness backend: every capability the compiled feature set promises.
  ///
  /// The readiness loop never registers fixed descriptor slots or fixed
  /// buffers, never sends zero-copy, and never asks the kernel for UDP
  /// segmentation or receive coalescing, so those flags stay at their
  /// disabled default. `send_file` uses `libc::sendfile`, which needs both the
  /// file and the stream layers.
  const CAP: Cap = Cap::new(ReactorKind::Epoll)
    .with_direct_io(cfg!(feature = "fs"))
    .with_udp_gso(cfg!(feature = "udp"))
    .with_udp_gro(cfg!(feature = "udp"))
    .with_send_file(cfg!(all(feature = "fs", feature = "tcp")))
    .with_uds_pass(cfg!(feature = "uds"))
    .with_shm(cfg!(feature = "shm"))
    .with_watch(cfg!(feature = "watch"))
    .with_mount_watch(cfg!(feature = "watch"))
    .with_proc_spawn(cfg!(feature = "proc"))
    .with_tty(cfg!(feature = "tty"))
    .with_signal(CAP_SIGNAL);

  /// The readiness backend has no probed feature that can degrade, so the
  /// effective value is the compile-time promise.
  #[inline]
  fn cap(&self) -> Cap {
    Self::CAP
  }

  /// Readiness needs no submission: interests are registered at adoption.
  ///
  /// A latched signal delivery still counts as harvested work, so the caller
  /// does not treat the turn as idle and sleep through a ready task.
  #[inline]
  fn flush_submit(&self) -> IoResult<usize> {
    #[cfg(feature = "signal")]
    let hit = if self.signal_armed.get() {
      let mut waker_li = Vec::new();
      let hit = self.drain_signal(&mut waker_li);
      // The borrow is gone, so a woken task may enter the loop again.
      wake_li(&mut waker_li);
      hit
    } else {
      0
    };
    #[cfg(not(feature = "signal"))]
    let hit = 0usize;
    Ok(hit)
  }

  fn submit_wait(&self, timeout: Option<Duration>) -> IoResult<usize> {
    self.wait(timeout)
  }

  fn reclaim_idle(&self) {
    #[cfg(any(feature = "net", feature = "fs"))]
    let now_ns = mono_now_ns();
    {
      let mut inner = self.inner.borrow_mut();
      #[cfg(feature = "net")]
      inner.reactor.ready.reclaim_idle();
      if inner.event_li.len() > IDLE_EVENT_CAP {
        inner.event_li.truncate(IDLE_EVENT_CAP);
        inner.event_li.shrink_to_fit();
      }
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

  #[inline]
  fn has_dirty_reclaim(&self) -> bool {
    let inner = self.inner.borrow();
    // Registered hooks and an oversized event list both need an idle pass even
    // when the readiness table has nothing to give back.
    let dirty = inner.reactor.has_reclaim() || inner.event_li.len() > IDLE_EVENT_CAP;
    #[cfg(feature = "net")]
    let dirty = dirty || inner.reactor.ready.has_idle_seg();
    drop(inner);
    #[cfg(feature = "fs")]
    if self
      .fs_pool
      .get()
      .is_some_and(|pool| pool.has_dirty_reclaim())
    {
      return true;
    }
    dirty
  }

  #[inline]
  fn raw_poll_handle(&self) -> Option<usize> {
    Some(self.inner.borrow().ep_fd.as_raw_fd() as usize)
  }

  fn local_wake(&self) -> EpollWake {
    self.wake.clone()
  }
}

impl Drop for EpollDriver {
  fn drop(&mut self) {
    // A socket handle may outlive this loop. Nothing can arm or deliver kernel
    // readiness once the registration is gone, so every remaining handle is
    // marked closed and its parked waiters are released with `EBADF` instead of
    // waiting forever on a dead owner.
    #[cfg(feature = "net")]
    {
      let mut waker_li = Vec::new();
      self
        .inner
        .borrow_mut()
        .reactor
        .ready
        .close_all(&mut waker_li);
      // The borrow is gone before any task runs, so a waker that re-enters the
      // driver finds the cell free. Each parked task is woken instead of merely
      // dropped: a dropped waker leaves the task parked forever, while a wake
      // makes its next poll observe the closed handle and return `EBADF`.
      for waker in waker_li {
        waker.wake();
      }
    }
    // The handler must stop touching this loop's event descriptor before the
    // loop goes away, so every watch is released while the descriptor is still
    // open. The wakers leave the borrow behind, then wake their tasks: a
    // dropped waker would leave a signal waiter parked forever, while a wake
    // makes its next poll observe the released watch.
    #[cfg(feature = "signal")]
    {
      let mut waker_li = Vec::new();
      let mut state = self.signal.borrow_mut();
      state.shutdown(&mut waker_li);
      drop(state);
      self.signal_armed.set(false);
      for waker in waker_li {
        waker.wake();
      }
    }
    // A release queued by a handle of this loop can no longer reach a turn, and
    // its descriptor would otherwise stay open past the loop that registered
    // it; the close below removes the interests anyway. Entries of other loops
    // stay queued for their own turn.
    #[cfg(any(feature = "net", feature = "watch"))]
    {
      let me = Rc::downgrade(&self.inner);
      #[cfg(feature = "net")]
      {
        DEFER_INTEREST_LI.with(|li| li.borrow_mut().retain(|entry| !entry.owner.ptr_eq(&me)));
        DEFER_RELEASE_LI.with(|li| li.borrow_mut().retain(|entry| !entry.owner.ptr_eq(&me)));
      }
      #[cfg(feature = "watch")]
      {
        DEFER_MOUNT_LI.with(|li| li.borrow_mut().retain(|(owner, ..)| !owner.ptr_eq(&me)));
        DEFER_WATCH_LI.with(|li| li.borrow_mut().retain(|(owner, ..)| !owner.ptr_eq(&me)));
      }
    }
    self.wake.close();
  }
}

/// Converts a caller timeout into the nanosecond argument of `epoll_pwait2`.
///
/// `None` becomes a null timespec, which blocks until an event arrives. The
/// seconds field is clamped to [`MAX_WAIT_SEC`] so the kernel's ktime
/// widening of `tv_sec * 10^9` cannot wrap into a negative timeout that
/// returns immediately; the clamped value still parks for about 292 years,
/// far past any real caller deadline.
fn duration_to_timespec(timeout: Option<Duration>) -> Option<KernelTimespec> {
  let dur = timeout?;
  // The clamp keeps the widening below the s64 product, which also keeps the
  // narrowing cast inside `i64`.
  let sec = dur.as_secs().min(MAX_WAIT_SEC);
  Some(KernelTimespec {
    sec: sec as i64,
    nsec: i64::from(dur.subsec_nanos()),
  })
}

/// Converts a caller timeout into the signed millisecond argument of
/// `epoll_wait`.
///
/// The value rounds up, so a non-zero sub-millisecond wait still parks for one
/// millisecond instead of degrading into a busy poll. A zero timeout stays zero
/// (non-blocking), and a `Duration::MAX` wait is clamped to the largest signed
/// millisecond count.
fn duration_to_ms(timeout: Option<Duration>) -> c_int {
  match timeout {
    None => -1,
    Some(dur) => {
      let ms = dur.as_nanos().div_ceil(1_000_000);
      if ms >= MAX_TIMEOUT_MS as u128 {
        MAX_TIMEOUT_MS
      } else {
        ms as c_int
      }
    }
  }
}

#[cfg(all(test, feature = "net"))]
#[path = "../tests/unit/epoll.rs"]
mod test;
