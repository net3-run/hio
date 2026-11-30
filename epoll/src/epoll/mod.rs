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

mod defer;
mod lifecycle;
mod wait;

#[cfg(feature = "net")]
use defer::{WRITE_INTEREST, read_et_enabled, sock_interest};
#[cfg(feature = "watch")]
pub(crate) use defer::{defer_mount_release, defer_watch_release};
#[cfg(feature = "net")]
pub(crate) use defer::{defer_release, defer_write_interest};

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
#[path = "../../tests/unit/epoll.rs"]
mod test;
