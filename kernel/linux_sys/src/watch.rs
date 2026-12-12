#![cfg(all(target_os = "linux", feature = "watch"))]

//! Shared Linux watch primitives for the `io_uring` and `epoll` backends.
//!
//! The directory watcher is one non-blocking `inotify` descriptor drained on
//! demand by the owning event loop, so no background watcher thread exists.
//! Process termination rides on `pidfd`, and raw descriptor readiness is
//! expressed as a poll mask the completion or readiness loop can submit. The
//! module parses nothing on its own beyond the inotify stream: every wait is
//! driven by the caller's loop through [`crate::watch::LinuxDirWatch::fd_rc`]
//! or [`crate::watch::open_pidfd`].

use std::{
  cell::{Cell, OnceCell, RefCell},
  collections::VecDeque,
  ffi::{CString, OsStr},
  future::{Future, poll_fn},
  mem::{MaybeUninit, size_of, zeroed},
  os::{
    fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
    unix::ffi::OsStrExt,
  },
  ptr,
  rc::Rc,
  slice,
  task::{Poll, Waker},
};

use hio_posix::err::{last_os_err, retry_eintr, retry_eintr_size, would_block};
use hio_trait::{
  DirEvent, DirEventKind, ErrorKind, IoError, IoResult, PathOwned, PathView, ProcExitStatus,
  RawPollKind, RawPollReady, WatchFilter,
};
use ihash::{HashMap, HashMapExt};
use libc::{
  CLD_DUMPED, CLD_EXITED, CLD_KILLED, EINVAL, ESRCH, IN_ATTRIB, IN_CLOEXEC, IN_CREATE, IN_DELETE,
  IN_DELETE_SELF, IN_IGNORED, IN_MASK_ADD, IN_MODIFY, IN_MOVED_FROM, IN_MOVED_TO, IN_NONBLOCK,
  IN_Q_OVERFLOW, P_PIDFD, POLLERR, POLLHUP, POLLIN, POLLNVAL, POLLOUT, POLLPRI, POLLRDHUP,
  POLLRDNORM, POLLWRNORM, SYS_pidfd_open, WEXITED, WEXITSTATUS, WIFEXITED, WIFSIGNALED, WNOHANG,
  WTERMSIG, c_int, c_uint, c_void, id_t, inotify_add_watch, inotify_event, inotify_init1,
  inotify_rm_watch, pid_t, read, siginfo_t, syscall, waitid, waitpid,
};

/// Bytes one `inotify` read may fill; the kernel never splits one event across
/// two reads, so a small buffer only caps how many events one drain returns.
const READ_BUF_BYTE: usize = 4096;

/// Error reported for a wait status outside the defined `CLD_*` classes.
#[inline]
fn status_error() -> IoError {
  IoError::new(ErrorKind::InvalidData)
}

/// Maps a [`WatchFilter`] to the `inotify` masks it requests.
const fn filter_to_inotify(filter: WatchFilter) -> u32 {
  let mut mask = 0u32;
  if filter.contains_create() {
    mask |= IN_CREATE;
  }
  if filter.contains_write() {
    mask |= IN_MODIFY;
  }
  if filter.contains_remove() {
    mask |= IN_DELETE | IN_DELETE_SELF;
  }
  if filter.contains_rename() {
    mask |= IN_MOVED_FROM | IN_MOVED_TO;
  }
  if filter.contains_attrib() {
    mask |= IN_ATTRIB;
  }
  mask
}

/// Walks every valid `inotify_event` record in `buf`, invoking
/// `on_record(wd, raw_mask, Some(event))` for a routable change and
/// `on_record(wd, raw_mask, None)` for a watch the kernel removed itself.
///
/// `IN_IGNORED` arrives when a watch disappears without userspace asking, for
/// example when the watched directory is removed or its file system unmounted.
/// The kernel reuses the watch descriptor afterwards, so the caller must drop it
/// from every routing table: a stale mapping would route a later watch's events
/// to the old handle.
fn parse_inotify_each(buf: &[u8], mut on_record: impl FnMut(i32, u32, Option<DirEvent>)) {
  const EV_HDR: usize = size_of::<inotify_event>();
  let mut off = 0usize;
  while buf.len().saturating_sub(off) >= EV_HDR {
    // SAFETY: the length check above proves `EV_HDR` bytes are readable at
    // `off`, and `read_unaligned` accepts an unaligned record address.
    let ev = unsafe { ptr::read_unaligned(buf.as_ptr().add(off).cast::<inotify_event>()) };
    let name_start = off + EV_HDR;
    let Some(name_end) = name_start
      .checked_add(ev.len as usize)
      .filter(|&end| end <= buf.len())
    else {
      break;
    };
    if (ev.mask & IN_IGNORED) != 0 {
      on_record(ev.wd, ev.mask, None);
      off = name_end;
      continue;
    }
    let kind = if (ev.mask & IN_Q_OVERFLOW) != 0 {
      DirEventKind::Overflow
    } else if (ev.mask & IN_MOVED_FROM) != 0 {
      DirEventKind::RenameFrom
    } else if (ev.mask & IN_MOVED_TO) != 0 {
      DirEventKind::RenameTo
    } else if (ev.mask & IN_CREATE) != 0 {
      DirEventKind::Create
    } else if (ev.mask & IN_MODIFY) != 0 {
      DirEventKind::Write
    } else if (ev.mask & IN_ATTRIB) != 0 {
      DirEventKind::Attrib
    } else if (ev.mask & (IN_DELETE | IN_DELETE_SELF)) != 0 {
      DirEventKind::Remove
    } else {
      off = name_end;
      continue;
    };
    let name = if kind == DirEventKind::Overflow {
      PathOwned::default()
    } else {
      let raw_name = &buf[name_start..name_end];
      let end = raw_name
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(raw_name.len());
      PathOwned::from(OsStr::from_bytes(&raw_name[..end]))
    };
    on_record(ev.wd, ev.mask, Some(DirEvent { kind, name }));
    off = name_end;
  }
}

/// Per-watch slot inside an [`InotifyMux`].
struct WatchEntry {
  wd: i32,
  mask: u32,
  queue: VecDeque<DirEvent>,
  waker: Option<Waker>,
}

/// Queues one routed event and hands the parked waiter to the caller.
fn enqueue(entry: &mut WatchEntry, event: DirEvent, out_waker_li: &mut Vec<Waker>) {
  entry.queue.push_back(event);
  if let Some(waker) = entry.waker.take() {
    out_waker_li.push(waker);
  }
}

/// Shared state for every directory watch riding one `inotify` descriptor.
struct MuxState {
  next_id: u64,
  watch_of: HashMap<u64, WatchEntry>,
  wd_li: HashMap<i32, Vec<u64>>,
  poll_active: bool,
}

/// Single-poller token guarding exclusive kernel wait ownership on `inotify_fd`.
struct PollerGuard<'a> {
  mux: &'a InotifyMux,
}

impl Drop for PollerGuard<'_> {
  fn drop(&mut self) {
    let wake = {
      let mut state = self.mux.state.borrow_mut();
      state.poll_active = false;
      // Hand leadership to one parked waiter so canceling the active poller
      // never strands sibling watches.
      let mut chosen = None;
      for entry in state.watch_of.values_mut() {
        if let Some(w) = entry.waker.take() {
          chosen = Some(w);
          break;
        }
      }
      chosen
    };
    if let Some(w) = wake {
      w.wake();
    }
  }
}

/// Clears the waker one [`LinuxDirWatch::wait_ready`] call installed.
///
/// A cancelled wait must not leave its waker behind: [`PollerGuard::drop`] hands
/// poller leadership to the first parked waker it finds, and waking a cancelled
/// task would strand every live sibling watch.
struct WatchWaitGuard<'a> {
  /// Multiplexer whose entry holds the waker.
  mux: &'a InotifyMux,
  /// Watch whose entry this wait parked on.
  id: u64,
  /// Waker this wait installed, absent until the first pending poll.
  waker: Option<Waker>,
}

impl Drop for WatchWaitGuard<'_> {
  fn drop(&mut self) {
    let Some(own) = self.waker.take() else {
      return;
    };
    // Every borrow of the mux state is statement-scoped, so a conflict here is
    // a topology bug; surface it instead of silently stranding this waker.
    let mut state = self.mux.state.borrow_mut();
    // Only a waker this wait installed is cleared, and the entry leaves the
    // borrow before the waker drops so its destructor may re-enter the mux.
    let stale = state.watch_of.get_mut(&self.id).and_then(|entry| {
      entry
        .waker
        .as_ref()
        .is_some_and(|waker| waker.will_wake(&own))
        .then(|| entry.waker.take())
        .flatten()
    });
    drop(state);
    drop(stale);
  }
}

/// Single `inotify` descriptor multiplexed across all directory watches on one loop.
///
/// Linux enforces a small per-user `max_user_instances` limit (default 128).
/// Sharing one `inotify` instance per event loop avoids hitting that cap when
/// watching deep directory trees, while keeping one kernel poller active at a
/// time so `epoll` never sees duplicate `EEXIST` registrations.
pub struct InotifyMux {
  inotify_fd: Rc<OwnedFd>,
  state: RefCell<MuxState>,
}

/// Returns the shared `inotify` multiplexer of one loop, opening it on the
/// first watch and reusing it for the rest of the loop's life.
#[inline]
pub fn inotify_mux(cell: &OnceCell<Rc<InotifyMux>>) -> IoResult<&Rc<InotifyMux>> {
  if let Some(mux) = cell.get() {
    return Ok(mux);
  }
  let mux = Rc::new(InotifyMux::open()?);
  let _ = cell.set(mux);
  Ok(cell.get().expect("the inotify mux was just stored"))
}

impl InotifyMux {
  /// Opens one non-blocking, close-on-exec shared `inotify` instance.
  pub fn open() -> IoResult<Self> {
    let raw = retry_eintr(|| {
      // SAFETY: `inotify_init1` takes scalar flags only and returns a fresh fd.
      unsafe { inotify_init1(IN_NONBLOCK | IN_CLOEXEC) }
    })?;
    // SAFETY: `raw` is a newly created descriptor owned solely here.
    let inotify_fd = Rc::new(unsafe { OwnedFd::from_raw_fd(raw) });
    Ok(Self {
      inotify_fd,
      state: RefCell::new(MuxState {
        next_id: 1,
        watch_of: HashMap::new(),
        wd_li: HashMap::new(),
        poll_active: false,
      }),
    })
  }

  /// Registers one directory watch on this shared `inotify` instance.
  pub fn add_watch(
    self: &Rc<Self>,
    path: PathView<'_>,
    filter: WatchFilter,
  ) -> IoResult<LinuxDirWatch> {
    let cpath = CString::new(path.as_bytes()).map_err(|_| IoError::new(ErrorKind::InvalidInput))?;
    let mask = filter_to_inotify(filter);
    // `IN_MASK_ADD` unions the mask into any existing watch on the same inode
    // instead of silently overwriting a sibling watch's events.
    // SAFETY: `cpath` is NUL-terminated and `inotify_fd` is live.
    let wd = unsafe {
      inotify_add_watch(
        self.inotify_fd.as_raw_fd(),
        cpath.as_ptr(),
        mask | IN_MASK_ADD,
      )
    };
    if wd < 0 {
      return Err(last_os_err());
    }
    let mut state = self.state.borrow_mut();
    let id = state.next_id;
    state.next_id = state.next_id.wrapping_add(1);
    state.watch_of.insert(
      id,
      WatchEntry {
        wd,
        mask,
        queue: VecDeque::new(),
        waker: None,
      },
    );
    state.wd_li.entry(wd).or_default().push(id);
    Ok(LinuxDirWatch {
      mux: Rc::clone(self),
      id,
      closed: Cell::new(false),
    })
  }

  /// Shared `inotify` descriptor polled by the active leader watch.
  #[inline]
  fn fd_rc(&self) -> Rc<OwnedFd> {
    Rc::clone(&self.inotify_fd)
  }

  /// Raw shared `inotify` descriptor.
  ///
  /// The descriptor stays open for the life of the multiplexer, so a readiness
  /// loop may register it once and never unregister it.
  #[inline]
  pub fn raw_fd(&self) -> RawFd {
    self.inotify_fd.as_raw_fd()
  }

  /// True while a task currently holds exclusive kernel-poll ownership.
  #[inline]
  fn is_poll_active(&self) -> bool {
    self.state.borrow().poll_active
  }

  /// Claims exclusive kernel-poll ownership when no other task holds it.
  fn try_claim_poller(&self) -> Option<PollerGuard<'_>> {
    let mut state = self.state.borrow_mut();
    if state.poll_active {
      return None;
    }
    state.poll_active = true;
    Some(PollerGuard { mux: self })
  }

  /// Reads all queued events from the shared `inotify` fd and routes them to watches.
  fn pump_nonblocking(&self) -> IoResult<()> {
    let mut waker_li: Vec<Waker> = Vec::new();
    let mut buf = [const { MaybeUninit::<u8>::uninit() }; READ_BUF_BYTE];
    loop {
      let n = match retry_eintr_size(|| {
        // SAFETY: `buf` owns writable stack memory and `inotify_fd` stays open.
        unsafe {
          read(
            self.inotify_fd.as_raw_fd(),
            buf.as_mut_ptr().cast::<c_void>(),
            READ_BUF_BYTE,
          )
        }
      }) {
        Ok(n) => n,
        Err(err) if would_block(&err) => break,
        Err(err) => {
          for w in waker_li {
            w.wake();
          }
          return Err(err);
        }
      };
      if n == 0 {
        break;
      }
      let mut state = self.state.borrow_mut();
      let MuxState {
        watch_of, wd_li, ..
      } = &mut *state;
      // SAFETY: `read` initialized the `n` bytes it reported.
      let bytes = unsafe { slice::from_raw_parts(buf.as_ptr().cast::<u8>(), n) };
      parse_inotify_each(bytes, |wd, raw_mask, ev| {
        let Some(ev) = ev else {
          // The kernel removed this watch on its own: every handle sharing the
          // descriptor is closed and its waiter released. Dropping the routing
          // entry also stops a reused descriptor number from reaching the old
          // handles.
          let Some(id_li) = wd_li.remove(&wd) else {
            return;
          };
          for id in id_li {
            if let Some(entry) = watch_of.remove(&id)
              && let Some(w) = entry.waker
            {
              waker_li.push(w);
            }
          }
          return;
        };
        if ev.kind == DirEventKind::Overflow {
          for entry in watch_of.values_mut() {
            enqueue(entry, ev.clone(), &mut waker_li);
          }
          return;
        }
        if let Some(id_li) = wd_li.get(&wd) {
          // The event is deep-cloned only for every matching handle but the
          // last one, which takes it by value; a directory usually has one.
          let Some(last) = id_li.iter().rposition(|&id| {
            watch_of
              .get(&id)
              .is_some_and(|entry| raw_mask & entry.mask != 0)
          }) else {
            return;
          };
          for &id in &id_li[..last] {
            let Some(entry) = watch_of.get_mut(&id) else {
              continue;
            };
            if raw_mask & entry.mask == 0 {
              continue;
            }
            enqueue(entry, ev.clone(), &mut waker_li);
          }
          if let Some(entry) = watch_of.get_mut(&id_li[last])
            && raw_mask & entry.mask != 0
          {
            enqueue(entry, ev, &mut waker_li);
          }
        }
      });
    }
    for w in waker_li {
      w.wake();
    }
    Ok(())
  }

  /// Removes a closed watch, calling `inotify_rm_watch` when no sibling shares `wd`.
  fn remove_watch(&self, id: u64) {
    let (wd, waker) = {
      let mut state = self.state.borrow_mut();
      let Some(entry) = state.watch_of.remove(&id) else {
        return;
      };
      let last = if let Some(id_li) = state.wd_li.get_mut(&entry.wd) {
        id_li.retain(|&cur| cur != id);
        if id_li.is_empty() {
          state.wd_li.remove(&entry.wd);
          true
        } else {
          false
        }
      } else {
        false
      };
      (last.then_some(entry.wd), entry.waker)
    };
    if let Some(w) = waker {
      w.wake();
    }
    if let Some(wd) = wd
      && wd >= 0
    {
      // SAFETY: `wd` was registered on `inotify_fd` and has no remaining sibling watches.
      unsafe { inotify_rm_watch(self.inotify_fd.as_raw_fd(), wd) };
    }
  }
}

/// Directory watch registered on one shared [`InotifyMux`].
pub struct LinuxDirWatch {
  mux: Rc<InotifyMux>,
  id: u64,
  closed: Cell<bool>,
}

impl LinuxDirWatch {
  /// Opens a standalone directory watch backed by its own `inotify` instance.
  pub fn open(path: PathView<'_>, filter: WatchFilter) -> IoResult<Self> {
    let mux = Rc::new(InotifyMux::open()?);
    mux.add_watch(path, filter)
  }

  /// Owning shared `inotify` multiplexer.
  #[inline]
  fn mux(&self) -> &Rc<InotifyMux> {
    &self.mux
  }

  /// Descriptor polled when this watch holds leadership.
  #[inline]
  pub fn fd_rc(&self) -> Rc<OwnedFd> {
    self.mux.fd_rc()
  }

  /// Whether this watch is registered on `mux`.
  ///
  /// A loop that owns one multiplexer registers it once, so it must tell its
  /// own watches apart from a standalone one opened outside it: the latter
  /// needs a registration that follows the watch's own lifetime.
  #[inline]
  pub fn shares_mux(&self, mux: &InotifyMux) -> bool {
    Rc::as_ptr(&self.mux) == ptr::from_ref(mux)
  }

  /// Raw descriptor of the underlying `inotify` instance.
  #[inline]
  pub fn raw_fd(&self) -> RawFd {
    self.mux.raw_fd()
  }

  /// Whether the watch was closed, either by its owner or by the kernel.
  ///
  /// A watch the kernel removed itself (`IN_IGNORED`) no longer routes events,
  /// so it reports closed even though this handle never called [`Self::close`].
  #[inline]
  pub fn is_closed(&self) -> bool {
    self.closed.get() || !self.mux.state.borrow().watch_of.contains_key(&self.id)
  }

  /// Drains only events already routed to this handle without reading `inotify_fd`.
  fn drain_queued_li(&self, out_li: &mut Vec<DirEvent>) -> IoResult<usize> {
    if self.closed.get() {
      return Err(IoError::closed());
    }
    let before = out_li.len();
    let mut state = self.mux.state.borrow_mut();
    let Some(entry) = state.watch_of.get_mut(&self.id) else {
      // The kernel removed the watch, so the handle is dead: reporting `EBADF`
      // keeps a drained-then-retried loop from spinning on an empty queue.
      return Err(IoError::closed());
    };
    out_li.extend(entry.queue.drain(..));
    Ok(out_li.len() - before)
  }

  /// Pumps `inotify_fd` (when called by the active poller or when idle) and drains
  /// queued events routed to this handle.
  fn pump_and_drain(&self, out_li: &mut Vec<DirEvent>) -> IoResult<usize> {
    if self.closed.get() {
      return Err(IoError::closed());
    }
    self.mux.pump_nonblocking()?;
    self.drain_queued_li(out_li)
  }

  /// Drains queued events routed to this handle into `out_li`, reporting how many arrived.
  pub fn drain_event_li(&self, out_li: &mut Vec<DirEvent>) -> IoResult<usize> {
    let n = self.drain_queued_li(out_li)?;
    if n > 0 || self.mux.is_poll_active() {
      return Ok(n);
    }
    self.pump_and_drain(out_li)
  }

  /// Parks until an event reaches this handle, it closes, or poller leadership opens.
  pub async fn wait_ready(&self) -> IoResult<()> {
    let mut guard = WatchWaitGuard {
      mux: &self.mux,
      id: self.id,
      waker: None,
    };
    poll_fn(|cx| {
      if self.closed.get() {
        return Poll::Ready(Err(IoError::closed()));
      }
      let (stale, replaced) = {
        let mut state = self.mux.state.borrow_mut();
        let poll_active = state.poll_active;
        let Some(entry) = state.watch_of.get_mut(&self.id) else {
          return Poll::Ready(Err(IoError::closed()));
        };
        if !entry.queue.is_empty() || !poll_active {
          return Poll::Ready(Ok(()));
        }
        if entry
          .waker
          .as_ref()
          .is_some_and(|waker| waker.will_wake(cx.waker()))
        {
          (None, None)
        } else {
          let mine = cx.waker().clone();
          let replaced = guard.waker.replace(mine.clone());
          (entry.waker.replace(mine), replaced)
        }
      };
      // Both replaced wakers leave the borrow before they drop, so a destructor
      // that re-enters the mux never observes a borrowed state.
      drop(stale);
      drop(replaced);
      Poll::Pending
    })
    .await
  }

  /// Removes the kernel watch (if last on its `wd`) and marks the handle closed.
  pub fn close(&self) {
    if self.closed.replace(true) {
      return;
    }
    self.mux.remove_watch(self.id);
  }
}

impl Drop for LinuxDirWatch {
  fn drop(&mut self) {
    self.close();
  }
}

/// Shared driver loop for `dir_watch_next` over an [`InotifyMux`].
pub async fn drive_dir_watch<F, Fut>(
  watch: &LinuxDirWatch,
  out_li: &mut Vec<DirEvent>,
  mut poll_readable: F,
) -> IoResult<usize>
where
  F: FnMut() -> Fut,
  Fut: Future<Output = IoResult<()>>,
{
  loop {
    let n = watch.drain_queued_li(out_li)?;
    if n != 0 {
      return Ok(n);
    }
    if watch.is_closed() {
      return Err(IoError::closed());
    }
    if let Some(_poller) = watch.mux().try_claim_poller() {
      // Only the poller holding `poll_active = true` may read `inotify_fd`, so
      // sibling watches never drain the fd out from under `poll_readable().await`.
      let n = watch.pump_and_drain(out_li)?;
      if n != 0 {
        return Ok(n);
      }
      poll_readable().await?;
      let n = watch.pump_and_drain(out_li)?;
      if n != 0 {
        return Ok(n);
      }
    } else {
      watch.wait_ready().await?;
    }
  }
}

/// Waits for `pid` to exit, reaping its status.
///
/// `poll_fd` parks on the `pidfd` until it reports readiness. The ring loop
/// submits a poll operation that holds its own reference, so a cancelled wait
/// keeps the descriptor open until that request completes; the epoll loop
/// unregisters the descriptor before the wait future releases it.
pub async fn wait_proc_exit<F, Fut>(pid: u32, mut poll_fd: F) -> IoResult<ProcExitStatus>
where
  F: FnMut(Rc<OwnedFd>) -> Fut,
  Fut: Future<Output = IoResult<u32>>,
{
  let fd = match open_pidfd(pid) {
    Ok(fd) => Rc::new(fd),
    Err(err) => {
      if err.raw_os_error() == Some(ESRCH)
        && let Some(status) = try_reap_pid(pid)?
      {
        return Ok(status);
      }
      return Err(err);
    }
  };
  loop {
    if let Some(status) = reap_pidfd(fd.as_raw_fd(), pid)? {
      return Ok(status);
    }
    poll_fd(Rc::clone(&fd)).await?;
  }
}

/// Waits once on `handle` for `kind` and decodes the readiness report.
///
/// `poll_mask` submits the wait for a poll mask and reports the mask the kernel
/// returned. Both Linux loops report the same poll bit values, so one decoder
/// serves the `epoll` and `io_uring` paths.
pub async fn wait_raw_fd<F, Fut>(
  handle: RawFd,
  kind: RawPollKind,
  poll_mask: F,
) -> IoResult<RawPollReady>
where
  F: FnOnce(u32) -> Fut,
  Fut: Future<Output = IoResult<u32>>,
{
  if handle < 0 {
    return Err(IoError::closed());
  }
  let revent_mask = poll_mask(raw_poll_mask(kind)).await?;
  Ok(decode_poll_ready(revent_mask))
}

/// Opens a `pidfd` that becomes readable when `pid` exits.
///
/// Passing `0` for the flags always sets `O_CLOEXEC` and works from Linux 5.3
/// (and 4.9 backports) without requiring the Linux 5.10 `PIDFD_NONBLOCK` flag:
/// reaping always uses `WNOHANG` and waiting for readiness goes through
/// `epoll` or `io_uring`. Kernels older than 5.3 report `ENOSYS`, which surfaces
/// as [`io::ErrorKind::Unsupported`]; an already-reaped process reports `ESRCH`.
pub fn open_pidfd(pid: u32) -> IoResult<OwnedFd> {
  if pid == 0 || pid_t::try_from(pid).is_err() {
    return Err(IoError::new(ErrorKind::InvalidInput));
  }
  // SAFETY: `pidfd_open` takes scalar arguments only; a successful call returns
  // a fresh descriptor that no other owner holds.
  let raw = unsafe { syscall(SYS_pidfd_open, pid as c_int, 0 as c_uint) };
  if raw < 0 {
    return Err(last_os_err());
  }
  // SAFETY: the kernel descriptor number fits the `int` return type it is
  // reported through.
  let raw = raw as c_int;
  // SAFETY: `raw` is a fresh descriptor and this value is its only owner.
  Ok(unsafe { OwnedFd::from_raw_fd(raw) })
}

/// Reaps the child behind `pidfd` without blocking, reporting `None` while it
/// still runs.
///
/// `pid` identifies the same child, so a kernel that lacks `waitid(P_PIDFD)`
/// can fall back to `waitpid`.
pub fn reap_pidfd(pidfd: RawFd, pid: u32) -> IoResult<Option<ProcExitStatus>> {
  let mut info: siginfo_t = {
    // SAFETY: every field of `siginfo_t` is plain data, so an all-zero value is
    // a valid initialized record for `waitid` to fill.
    unsafe { zeroed() }
  };
  if let Err(err) = retry_eintr(|| {
    // SAFETY: `info` is a writable record and `pidfd` is a live descriptor for
    // the whole call.
    unsafe { waitid(P_PIDFD, pidfd as id_t, &raw mut info, WEXITED | WNOHANG) }
  }) {
    if err.raw_os_error() == Some(EINVAL) {
      // Kernels such as Linux 5.3 or 4.9 backports can provide
      // `pidfd_open`/`pidfd_poll` without `waitid(P_PIDFD)`, reporting
      // `EINVAL`; reap the child through `waitpid` instead.
      return try_reap_pid(pid);
    }
    return Err(err);
  }
  // SAFETY: `waitid` filled `info` before succeeding, and the child class
  // fields are valid for every completed `waitid` call.
  let exited_pid = unsafe { info.si_pid() };
  if exited_pid == 0 {
    return Ok(None);
  }
  // SAFETY: the same completed wait filled the exit-status union.
  let status = unsafe { info.si_status() };
  match info.si_code {
    CLD_EXITED => Ok(Some(ProcExitStatus::Exited(status))),
    CLD_KILLED | CLD_DUMPED => Ok(Some(ProcExitStatus::Signaled(status))),
    _ => Err(status_error()),
  }
}

/// Reaps `pid` through `waitpid` when a `pidfd` cannot be opened.
///
/// This closes the transient window where the child exit lands before the
/// watch registers.
pub fn try_reap_pid(pid: u32) -> IoResult<Option<ProcExitStatus>> {
  if pid == 0 || pid_t::try_from(pid).is_err() {
    return Err(IoError::new(ErrorKind::InvalidInput));
  }
  let mut status: c_int = 0;
  let res = retry_eintr(|| {
    // SAFETY: `status` is a writable local and `pid` is a valid positive id.
    unsafe { waitpid(pid as pid_t, &raw mut status, WNOHANG) }
  })?;
  if res == 0 {
    return Ok(None);
  }
  if res != pid as pid_t {
    return Err(status_error());
  }
  if WIFEXITED(status) {
    Ok(Some(ProcExitStatus::Exited(WEXITSTATUS(status))))
  } else if WIFSIGNALED(status) {
    Ok(Some(ProcExitStatus::Signaled(WTERMSIG(status))))
  } else {
    Err(status_error())
  }
}

/// Translates a readiness direction into the poll mask a kernel wait uses.
#[inline]
pub fn raw_poll_mask(kind: RawPollKind) -> u32 {
  match kind {
    RawPollKind::Read => POLLIN as u32,
    RawPollKind::Write => POLLOUT as u32,
    RawPollKind::ReadWrite => (POLLIN | POLLOUT) as u32,
  }
}

/// Decodes the readiness flags of one poll result.
#[inline]
pub fn decode_poll_ready(revent_mask: u32) -> RawPollReady {
  RawPollReady {
    readable: (revent_mask & (POLLIN as u32 | POLLRDNORM as u32 | POLLPRI as u32)) != 0,
    writable: (revent_mask & (POLLOUT as u32 | POLLWRNORM as u32)) != 0,
    hup: (revent_mask & (POLLHUP as u32 | POLLRDHUP as u32)) != 0,
    err: (revent_mask & (POLLERR as u32 | POLLNVAL as u32)) != 0,
  }
}

#[cfg(test)]
#[path = "../tests/unit/watch_mux.rs"]
mod test;
