#![cfg(all(target_os = "macos", feature = "watch"))]

//! macOS `kevent64` directory, process exit and raw-descriptor watches ([`WatchDriver`]).
//!
//! Every watch shares the single `kqueue` file descriptor owned by [`MacDriver`]
//! (zero background watcher threads). Directory events via `EVFILT_VNODE` on
//! XNU signal directory-level dirtiness with no kernel-provided child filename;
//! by default [`MacDirWatch`] emits directory-level dirty [`DirEvent`] values
//! with an empty `name` for zero-heap-allocation re-scans paired with
//! [`FsBulkDirDriver`](hio_trait::FsBulkDirDriver), or optional bounded snapshot
//! diffing up to [`MAX_SNAP_ENTRY`] entries via [`MacDirWatch::with_snap_cap`].

use std::{
  cell::{Cell, RefCell},
  ffi::OsString,
  fs,
  future::poll_fn,
  io,
  mem::take,
  os::{
    fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
    unix::ffi::OsStrExt,
  },
  path::{Path, PathBuf},
  rc::{Rc, Weak},
  task::{Poll, Waker},
};

#[cfg(feature = "net")]
use hio_posix::err::invalid_input;
use hio_posix::fs::path_to_cstring;
use hio_slab::{GenSlab, ReadyKey};
use hio_trait::{
  DirEvent, DirEventKind, IoError, IoResult, PathOwned, PathView, ProcExitStatus, RawPollKind,
  RawPollReady, WatchDriver, WatchFilter,
};
use libc::{
  EBADF, EINTR, ENOENT, ESRCH, EV_ADD, EV_CLEAR, EV_DELETE, EV_EOF, EV_ERROR, EV_ONESHOT,
  EVFILT_PROC, EVFILT_READ, EVFILT_VNODE, EVFILT_WRITE, NOTE_ATTRIB, NOTE_DELETE, NOTE_EXIT,
  NOTE_EXITSTATUS, NOTE_EXTEND, NOTE_RENAME, NOTE_WRITE, O_CLOEXEC, O_EVTONLY, WEXITSTATUS,
  WIFSIGNALED, WNOHANG, WTERMSIG, c_int, kevent64_s, open, pid_t, waitpid,
};

use crate::kqueue::{DriverInner, EMPTY_EVENT, MacDriver, WATCH_UDATA_BIT};

/// Maximum snapshot entries tracked per directory watch before triggering `Overflow`.
pub const MAX_SNAP_ENTRY: usize = 4096;

/// Message returned when a raw-descriptor watch targets a socket of this loop.
#[cfg(feature = "net")]
const TXT_RAW_FD_OWNED: &str = "descriptor is already registered as a socket of this loop";

/// Maps `WatchFilter` bitmask to XNU `EVFILT_VNODE` note flags.
const fn filter_to_vnode_flag(filter: WatchFilter) -> u32 {
  let mut out = 0u32;
  if filter.contains_write() || filter.contains_create() || filter.contains_remove() {
    out |= NOTE_WRITE | NOTE_EXTEND | NOTE_DELETE;
  }
  if filter.contains_rename() {
    out |= NOTE_RENAME;
  }
  if filter.contains_attrib() {
    out |= NOTE_ATTRIB;
  }
  out
}

/// Decodes XNU `EVFILT_PROC` `NOTE_EXITSTATUS` payload (encoded like `waitpid`).
fn decode_proc_status(raw_data: i64) -> ProcExitStatus {
  let st = raw_data as c_int;
  if WIFSIGNALED(st) {
    ProcExitStatus::Signaled(WTERMSIG(st))
  } else {
    ProcExitStatus::Exited(WEXITSTATUS(st))
  }
}

/// Payload of one live watch slot.
enum WatchKind {
  /// Directory watch state.
  Dir {
    pending_flag: u32,
    err: Option<c_int>,
    waker: Option<Waker>,
  },
  /// Process-exit watch state.
  Proc {
    res: Option<Result<i64, c_int>>,
    waker: Option<Waker>,
  },
  /// Raw-descriptor watch state.
  Raw {
    ready: RawPollReady,
    done: bool,
    err: Option<c_int>,
    waker: Option<Waker>,
  },
}

/// Per-driver watch table routed from `kqueue` events matching [`WATCH_UDATA_BIT`].
///
/// Slots are dense and generation tagged: a token names its slot index and the
/// generation that slot held when the token was handed out, so a late kernel
/// event for a released interest can never revive the next registration at the
/// same index. The generation bookkeeping lives in [`GenSlab`]; this table only
/// adds the tag that keeps a watch token apart from a socket key.
pub(crate) struct WatchState {
  /// Live slots, keyed by the packed index and generation.
  slot_li: GenSlab<WatchKind>,
}

impl WatchState {
  /// Empty watch table that opens its first slot on demand.
  pub(crate) fn new() -> Self {
    Self {
      slot_li: GenSlab::new(),
    }
  }

  /// Empty watch table whose first handout starts at `r#gen`.
  #[cfg(test)]
  fn with_gen(r#gen: u32) -> Self {
    Self {
      slot_li: GenSlab::with_gen(r#gen),
    }
  }

  /// Key encoded in a watch token, or `None` for a value that is not ours.
  #[inline]
  fn token_key(token: u64) -> Option<ReadyKey> {
    ((token & WATCH_UDATA_BIT) != 0).then(|| ReadyKey::decode(token & !WATCH_UDATA_BIT))
  }

  /// Reserves one free slot for `kind` and returns its tagged token.
  fn alloc(&mut self, kind: WatchKind) -> u64 {
    WATCH_UDATA_BIT | self.slot_li.insert(kind).encode()
  }

  /// Borrows the live slot named by `token`.
  fn get_mut(&mut self, token: u64) -> Option<&mut WatchKind> {
    self.slot_li.get_mut(Self::token_key(token)?)
  }

  /// Releases the live slot named by `token` and returns its payload.
  ///
  /// A token whose generation no longer matches names a released slot and is
  /// rejected without touching the current registration.
  fn remove(&mut self, token: u64) -> Option<WatchKind> {
    self.slot_li.remove(Self::token_key(token)?)
  }

  /// Records one kernel report and wakes the parked task.
  pub(crate) fn on_event(&mut self, ev: &kevent64_s, out_waker_li: &mut Vec<Waker>) {
    let Some(kind) = self.get_mut(ev.udata) else {
      return;
    };
    let is_err = (ev.flags & EV_ERROR) != 0 && ev.data != 0;
    let waker = match kind {
      WatchKind::Dir {
        pending_flag,
        err,
        waker,
      } => {
        if is_err {
          *err = Some(ev.data as c_int);
        } else {
          *pending_flag |= ev.fflags;
        }
        waker.take()
      }
      WatchKind::Proc { res, waker } => {
        if res.is_none() {
          *res = Some(if is_err {
            Err(ev.data as c_int)
          } else {
            Ok(ev.data)
          });
        }
        waker.take()
      }
      WatchKind::Raw {
        ready,
        done,
        err,
        waker,
      } => {
        if is_err {
          *err = Some(ev.data as c_int);
          ready.err = true;
        } else {
          if ev.filter == EVFILT_READ {
            ready.readable = true;
          } else if ev.filter == EVFILT_WRITE {
            ready.writable = true;
          }
          if (ev.flags & EV_EOF) != 0 {
            ready.hup = true;
            if ev.fflags != 0 {
              ready.err = true;
            }
          }
        }
        *done = true;
        waker.take()
      }
    };
    if let Some(w) = waker {
      out_waker_li.push(w);
    }
  }
}

/// Takes the waker out of a released watch payload.
fn kind_waker(kind: WatchKind) -> Option<Waker> {
  match kind {
    WatchKind::Dir { waker, .. } | WatchKind::Proc { waker, .. } | WatchKind::Raw { waker, .. } => {
      waker
    }
  }
}

/// Directory watch handle registered on one [`MacDriver`]'s `kqueue`.
pub struct MacDirWatch {
  dir_fd: Cell<Option<OwnedFd>>,
  closed: Cell<bool>,
  path: PathBuf,
  filter: WatchFilter,
  token: u64,
  driver: Weak<RefCell<DriverInner>>,
  snap_cap: usize,
  snap_li: RefCell<Option<Vec<OsString>>>,
}

impl MacDirWatch {
  /// Enables optional bounded filename diffing up to `cap.min(MAX_SNAP_ENTRY)` entries.
  ///
  /// When disabled (`cap == 0`, default), `dir_watch_next` produces directory-level
  /// dirty events with an empty `name` and zero heap allocation overhead.
  pub fn with_snap_cap(mut self, cap: usize) -> Self {
    let clamped = cap.min(MAX_SNAP_ENTRY);
    self.snap_cap = clamped;
    if clamped > 0 {
      *self.snap_li.borrow_mut() = snapshot_dir(&self.path, clamped);
    } else {
      *self.snap_li.borrow_mut() = None;
    }
    self
  }

  /// Idempotently removes the kernel `EVFILT_VNODE` filter and closes the descriptor.
  fn close_inner(&self) {
    if self.closed.get() {
      return;
    }
    let Some(inner_rc) = self.driver.upgrade() else {
      self.closed.set(true);
      let _ = self.dir_fd.take();
      return;
    };
    let stale_waker = match inner_rc.try_borrow_mut() {
      Ok(mut inner) => {
        self.closed.set(true);
        match inner.watch.remove(self.token) {
          Some(WatchKind::Dir { waker, .. }) => waker,
          _ => None,
        }
      }
      Err(_) => {
        // The loop is busy for the duration of one harvest or poll, so the
        // close is queued for its next turn instead of leaking the slot and
        // the descriptor.
        self.closed.set(true);
        defer_watch_close(&self.driver, self.token, self.dir_fd.take());
        return;
      }
    };
    // The `O_EVTONLY` descriptor carries the filter: XNU removes the knotes of
    // a descriptor when it closes, so dropping it removes the registration and
    // no `EV_DELETE` is issued.
    drop(self.dir_fd.take());
    drop(stale_waker);
  }
}

/// One watch whose release was queued because its loop was borrowed.
struct WatchDefer {
  /// Loop that owns the slot.
  owner: Weak<RefCell<DriverInner>>,
  /// Watch slot to release.
  token: u64,
  /// Descriptor whose close removes the kernel filter; `None` for a release
  /// that only frees the slot.
  fd: Option<OwnedFd>,
}

thread_local! {
  /// Watch releases waiting for a turn of their owning loop.
  static WATCH_DEFER_LI: RefCell<Vec<WatchDefer>> = const { RefCell::new(Vec::new()) };
}

/// Queues one watch release for the next turn of its loop.
fn defer_watch_close(owner: &Weak<RefCell<DriverInner>>, token: u64, fd: Option<OwnedFd>) {
  WATCH_DEFER_LI.with(|li| {
    li.borrow_mut().push(WatchDefer {
      owner: owner.clone(),
      token,
      fd,
    });
  });
}

/// Drains the watch releases queued while `driver` was borrowed.
pub(crate) fn drain_watch_close(driver: &MacDriver) {
  // The common turn queues nothing and must not pay a weak downgrade.
  if WATCH_DEFER_LI.with(|li| li.borrow().is_empty()) {
    return;
  }
  let me = Rc::downgrade(driver.inner());
  let mut pending_li = WATCH_DEFER_LI.with(|li| {
    let mut queue = li.borrow_mut();
    // This loop's entries are taken first, because during its own drop the
    // strong count is already zero while the kqueue is still open.
    let (mine, rest): (Vec<_>, Vec<_>) = take(&mut *queue)
      .into_iter()
      .partition(|entry| entry.owner.ptr_eq(&me));
    let (live, dead): (Vec<_>, Vec<_>) = rest
      .into_iter()
      .partition(|entry| entry.owner.strong_count() > 0);
    *queue = live;
    drop(dead);
    mine
  });
  if pending_li.is_empty() {
    return;
  }
  let mut stale_waker_li = Vec::new();
  {
    let Ok(mut inner) = driver.inner().try_borrow_mut() else {
      // The loop became busy again; the entries wait for the next turn.
      WATCH_DEFER_LI.with(|li| li.borrow_mut().append(&mut pending_li));
      return;
    };
    for entry in &pending_li {
      if let Some(kind) = inner.watch.remove(entry.token)
        && let Some(waker) = kind_waker(kind)
      {
        stale_waker_li.push(waker);
      }
    }
  }
  for entry in pending_li {
    // The `O_EVTONLY` descriptor carries the filter: XNU removes the knotes of
    // a descriptor when it closes, so dropping it removes the registration. A
    // slot-only release carries `None` and leaves the filter to its owner.
    drop(entry.fd);
  }
  drop(stale_waker_li);
}

impl Drop for MacDirWatch {
  fn drop(&mut self) {
    self.close_inner();
  }
}

fn snapshot_dir(path: &Path, limit: usize) -> Option<Vec<OsString>> {
  let rd = fs::read_dir(path).ok()?;
  let mut name_li = Vec::new();
  for entry in rd {
    let Ok(entry) = entry else {
      continue;
    };
    if name_li.len() >= limit {
      return None;
    }
    name_li.push(entry.file_name());
  }
  // Sort and dedup here so a stored snapshot is always diff-ready and
  // `emit_vnode_event` never re-sorts the previous snapshot.
  name_li.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
  name_li.dedup_by(|a, b| a.as_bytes() == b.as_bytes());
  Some(name_li)
}

/// Appends one event per entry that appeared in or vanished from the snapshot.
///
/// Both slices are sorted by raw `OsStr` bytes and free of duplicates, so each
/// pass is one linear merge and no hash table is needed. The create pass runs
/// before the remove pass to keep the emitted order stable.
fn diff_dir_name_li(
  prev_li: &[OsString],
  cur_li: &[OsString],
  out_li: &mut Vec<DirEvent>,
) -> usize {
  debug_assert!(prev_li.is_sorted_by(|a, b| a.as_bytes() < b.as_bytes()));
  debug_assert!(cur_li.is_sorted_by(|a, b| a.as_bytes() < b.as_bytes()));
  let before = out_li.len();

  let mut prev_idx = 0usize;
  for cur in cur_li {
    while prev_idx < prev_li.len() && prev_li[prev_idx].as_bytes() < cur.as_bytes() {
      prev_idx += 1;
    }
    if prev_li
      .get(prev_idx)
      .is_none_or(|prev| prev.as_bytes() != cur.as_bytes())
    {
      out_li.push(DirEvent {
        kind: DirEventKind::Create,
        name: PathOwned::from(cur.as_os_str()),
      });
    } else {
      prev_idx += 1;
    }
  }

  let mut cur_idx = 0usize;
  for prev in prev_li {
    while cur_idx < cur_li.len() && cur_li[cur_idx].as_bytes() < prev.as_bytes() {
      cur_idx += 1;
    }
    if cur_li
      .get(cur_idx)
      .is_none_or(|cur| cur.as_bytes() != prev.as_bytes())
    {
      out_li.push(DirEvent {
        kind: DirEventKind::Remove,
        name: PathOwned::from(prev.as_os_str()),
      });
    } else {
      cur_idx += 1;
    }
  }

  out_li.len() - before
}

fn emit_vnode_event(watch: &MacDirWatch, flag: u32, out_li: &mut Vec<DirEvent>) -> usize {
  let before = out_li.len();
  if watch.snap_cap > 0 {
    let mut snap_guard = watch.snap_li.borrow_mut();
    if let Some(prev) = snap_guard.as_mut() {
      if let Some(cur) = snapshot_dir(&watch.path, watch.snap_cap) {
        diff_dir_name_li(prev, &cur, out_li);
        *snap_guard = Some(cur);
        if out_li.len() > before {
          return out_li.len() - before;
        }
      } else {
        *snap_guard = None;
        out_li.push(DirEvent {
          kind: DirEventKind::Overflow,
          name: PathOwned::default(),
        });
        return 1;
      }
    } else {
      // Try re-seeding snapshot when directory entry count shrinks back within `snap_cap`.
      *snap_guard = snapshot_dir(&watch.path, watch.snap_cap);
      out_li.push(DirEvent {
        kind: DirEventKind::Overflow,
        name: PathOwned::default(),
      });
      return 1;
    }
  }

  if (flag & NOTE_DELETE) != 0 && watch.filter.contains_remove() {
    out_li.push(DirEvent {
      kind: DirEventKind::Remove,
      name: PathOwned::default(),
    });
  }
  if (flag & NOTE_RENAME) != 0 && watch.filter.contains_rename() {
    out_li.push(DirEvent {
      kind: DirEventKind::RenameTo,
      name: PathOwned::default(),
    });
  }
  if (flag & NOTE_ATTRIB) != 0 && watch.filter.contains_attrib() {
    out_li.push(DirEvent {
      kind: DirEventKind::Attrib,
      name: PathOwned::default(),
    });
  }
  if (flag & (NOTE_WRITE | NOTE_EXTEND)) != 0
    && (watch.filter.contains_write()
      || watch.filter.contains_create()
      || watch.filter.contains_remove())
  {
    let kind = if (flag & NOTE_EXTEND) != 0 || watch.filter.contains_write() {
      DirEventKind::Write
    } else if watch.filter.contains_create() {
      DirEventKind::Create
    } else {
      DirEventKind::Remove
    };
    out_li.push(DirEvent {
      kind,
      name: PathOwned::default(),
    });
  }
  if out_li.len() == before {
    out_li.push(DirEvent {
      kind: DirEventKind::Write,
      name: PathOwned::default(),
    });
  }
  out_li.len() - before
}

struct DirWaitGuard<'a> {
  driver: &'a MacDriver,
  token: u64,
  waker: Option<Waker>,
}

impl Drop for DirWaitGuard<'_> {
  fn drop(&mut self) {
    let Some(my_waker) = self.waker.take() else {
      return;
    };
    let mut stale_waker: Option<Waker> = None;
    if let Ok(mut inner) = self.driver.inner().try_borrow_mut()
      && let Some(WatchKind::Dir { waker, .. }) = inner.watch.get_mut(self.token)
      && waker.as_ref().is_some_and(|w| w.will_wake(&my_waker))
    {
      stale_waker = waker.take();
    }
    drop(stale_waker);
  }
}

struct ProcWaitGuard<'a> {
  driver: &'a MacDriver,
  token: u64,
  pid: u32,
  done: bool,
}

impl Drop for ProcWaitGuard<'_> {
  fn drop(&mut self) {
    let mut stale_waker: Option<Waker> = None;
    let mut already_delivered = false;
    match self.driver.inner().try_borrow_mut() {
      Ok(mut inner) => {
        if let Some(kind) = inner.watch.remove(self.token) {
          match kind {
            WatchKind::Proc { res, waker } => {
              stale_waker = waker;
              already_delivered = res.is_some();
            }
            other => stale_waker = kind_waker(other),
          }
        }
      }
      Err(_) => {
        // The loop is busy for the duration of one harvest or poll, so the slot
        // removal waits for its next turn: `WatchState` has no idle reclaim,
        // and a slot skipped here would leak for the loop's whole life.
        defer_watch_close(&Rc::downgrade(self.driver.inner()), self.token, None);
      }
    }
    drop(stale_waker);
    if !self.done && !already_delivered {
      let ev = kevent64_s {
        ident: u64::from(self.pid),
        filter: EVFILT_PROC,
        flags: EV_DELETE,
        fflags: 0,
        data: 0,
        udata: self.token,
        ext: [0, 0],
      };
      let _ = self.driver.submit_change_sync(&[ev]);
    }
  }
}

struct RawWaitGuard<'a> {
  driver: &'a MacDriver,
  token: u64,
  handle: RawFd,
  need_del_read: bool,
  need_del_write: bool,
}

impl Drop for RawWaitGuard<'_> {
  fn drop(&mut self) {
    let mut stale_waker: Option<Waker> = None;
    match self.driver.inner().try_borrow_mut() {
      Ok(mut inner) => {
        if let Some(kind) = inner.watch.remove(self.token) {
          match kind {
            WatchKind::Raw {
              ready,
              done,
              err,
              waker,
            } => {
              stale_waker = waker;
              if done && err.is_none() {
                if ready.readable {
                  self.need_del_read = false;
                }
                if ready.writable {
                  self.need_del_write = false;
                }
              }
            }
            other => stale_waker = kind_waker(other),
          }
        }
      }
      Err(_) => {
        // The loop is busy for the duration of one harvest or poll, so the slot
        // removal waits for its next turn: `WatchState` has no idle reclaim,
        // and a slot skipped here would leak for the loop's whole life.
        defer_watch_close(&Rc::downgrade(self.driver.inner()), self.token, None);
      }
    }
    drop(stale_waker);
    let mut del_li = [EMPTY_EVENT; 2];
    let mut del_cnt = 0;
    if self.need_del_read {
      del_li[del_cnt] = kevent64_s {
        ident: self.handle as u64,
        filter: EVFILT_READ,
        flags: EV_DELETE,
        fflags: 0,
        data: 0,
        udata: self.token,
        ext: [0, 0],
      };
      del_cnt += 1;
    }
    if self.need_del_write {
      del_li[del_cnt] = kevent64_s {
        ident: self.handle as u64,
        filter: EVFILT_WRITE,
        flags: EV_DELETE,
        fflags: 0,
        data: 0,
        udata: self.token,
        ext: [0, 0],
      };
      del_cnt += 1;
    }
    if del_cnt != 0 {
      let _ = self.driver.submit_change_sync(&del_li[..del_cnt]);
    }
  }
}

impl WatchDriver for MacDriver {
  type DirWatch = MacDirWatch;
  type WatchRawHandle = RawFd;

  fn dir_watch_open(&self, path: PathView<'_>, filter: WatchFilter) -> IoResult<Self::DirWatch> {
    if filter.is_empty() {
      return Err(IoError::from(io::Error::new(
        io::ErrorKind::InvalidInput,
        "dir watch filter selects no event class",
      )));
    }
    let cpath = path_to_cstring(&path)?;
    let fd = loop {
      // SAFETY: `cpath` owns a valid NUL-terminated buffer for `open`.
      let rc = unsafe { open(cpath.as_ptr(), O_EVTONLY | O_CLOEXEC) };
      if rc >= 0 {
        break rc;
      }
      let err = IoError::from(io::Error::last_os_error());
      if err.raw_os_error() != Some(EINTR) {
        return Err(err);
      }
    };
    // SAFETY: `fd` is a fresh `O_EVTONLY` descriptor returned by `open`.
    let dir_fd = unsafe { OwnedFd::from_raw_fd(fd) };
    let raw_fd = dir_fd.as_raw_fd();

    let token = self.inner().borrow_mut().watch.alloc(WatchKind::Dir {
      pending_flag: 0,
      err: None,
      waker: None,
    });
    let ev = kevent64_s {
      ident: raw_fd as u64,
      filter: EVFILT_VNODE,
      flags: EV_ADD | EV_CLEAR,
      fflags: filter_to_vnode_flag(filter),
      data: 0,
      udata: token,
      ext: [0, 0],
    };
    if let Err(err) = self.submit_change_sync(&[ev]) {
      let removed = self.inner().borrow_mut().watch.remove(token);
      drop(removed);
      return Err(err);
    }

    Ok(MacDirWatch {
      dir_fd: Cell::new(Some(dir_fd)),
      closed: Cell::new(false),
      path: path.to_path_buf(),
      filter,
      token,
      driver: Rc::downgrade(self.inner()),
      snap_cap: 0,
      snap_li: RefCell::new(None),
    })
  }

  async fn dir_watch_next(
    &self,
    watch: &Self::DirWatch,
    out_li: &mut Vec<DirEvent>,
  ) -> IoResult<usize> {
    let mut wait_guard = DirWaitGuard {
      driver: self,
      token: watch.token,
      waker: None,
    };
    let flag = poll_fn(|cx| {
      if watch.closed.get() {
        return Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(EBADF))));
      }
      let Some(owner) = watch.driver.upgrade() else {
        return Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(EBADF))));
      };
      if !Rc::ptr_eq(&owner, self.inner()) {
        return Poll::Ready(Err(IoError::from(io::Error::new(
          io::ErrorKind::InvalidInput,
          "dir watch belongs to a different MacDriver",
        ))));
      }
      let (res, stale_waker) = {
        let mut inner = self.inner().borrow_mut();
        let Some(WatchKind::Dir {
          pending_flag,
          err,
          waker,
        }) = inner.watch.get_mut(watch.token)
        else {
          return Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(EBADF))));
        };
        if let Some(code) = err.take() {
          return Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(code))));
        }
        if *pending_flag != 0 {
          let flag = *pending_flag;
          *pending_flag = 0;
          return Poll::Ready(Ok(flag));
        }
        let new_waker = cx.waker().clone();
        wait_guard.waker = Some(new_waker.clone());
        (Poll::Pending, waker.replace(new_waker))
      };
      drop(stale_waker);
      res
    })
    .await?;
    drop(wait_guard);

    Ok(emit_vnode_event(watch, flag, out_li))
  }

  fn dir_watch_close(&self, watch: Self::DirWatch) -> IoResult<()> {
    watch.close_inner();
    drop(watch);
    Ok(())
  }

  async fn proc_wait_exit(&self, pid: u32) -> IoResult<ProcExitStatus> {
    if pid == 0 || pid_t::try_from(pid).is_err() {
      return Err(IoError::from(io::Error::new(
        io::ErrorKind::InvalidInput,
        "invalid process id",
      )));
    }
    let token = self.inner().borrow_mut().watch.alloc(WatchKind::Proc {
      res: None,
      waker: None,
    });
    let mut guard = ProcWaitGuard {
      driver: self,
      token,
      pid,
      done: false,
    };
    let ev = kevent64_s {
      ident: u64::from(pid),
      filter: EVFILT_PROC,
      flags: EV_ADD | EV_ONESHOT,
      fflags: NOTE_EXIT | NOTE_EXITSTATUS,
      data: 0,
      udata: token,
      ext: [0, 0],
    };
    if let Err(err) = self.submit_change_sync(&[ev]) {
      if err.raw_os_error() == Some(ESRCH) {
        // Close the transient exit-before-register race window via non-blocking waitpid.
        let mut st: c_int = 0;
        // SAFETY: `st` points to a local writable `c_int`.
        let waited = unsafe { waitpid(pid as pid_t, &raw mut st, WNOHANG) };
        if waited == pid as pid_t {
          guard.done = true;
          return Ok(decode_proc_status(i64::from(st)));
        }
      }
      guard.done = true;
      return Err(err);
    }

    let raw_res = poll_fn(|cx| {
      let (poll, stale_waker) = {
        let mut inner = self.inner().borrow_mut();
        let Some(WatchKind::Proc { res, waker }) = inner.watch.get_mut(token) else {
          return Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(ENOENT))));
        };
        if let Some(outcome) = res.take() {
          guard.done = true;
          return Poll::Ready(outcome.map_err(|code| io::Error::from_raw_os_error(code).into()));
        }
        (Poll::Pending, waker.replace(cx.waker().clone()))
      };
      drop(stale_waker);
      poll
    })
    .await?;

    Ok(decode_proc_status(raw_res))
  }

  /// Waits for `kind` readiness on a raw non-socket `handle`.
  ///
  /// The handle must not target a descriptor this loop already registered as a
  /// socket: `kevent64` keys by `(ident, filter)`, so the `EV_ADD` below would
  /// silently replace the socket filter's `udata` and the socket would never
  /// report readiness again. Such a descriptor is rejected with `InvalidInput`.
  async fn raw_fd_wait(
    &self,
    handle: Self::WatchRawHandle,
    kind: RawPollKind,
  ) -> IoResult<RawPollReady> {
    if handle < 0 {
      return Err(IoError::from(io::Error::from_raw_os_error(EBADF)));
    }
    // `kevent64` reports `EBADF` itself, so no extra `fcntl` probe is needed.
    let want_read = matches!(kind, RawPollKind::Read | RawPollKind::ReadWrite);
    let want_write = matches!(kind, RawPollKind::Write | RawPollKind::ReadWrite);
    let token = {
      let mut inner = self.inner().borrow_mut();
      // A descriptor this loop adopted as a socket already owns the ident; a
      // same-ident knote would steal its readiness, so the request is refused.
      #[cfg(feature = "net")]
      if inner.sock_key_by_fd.contains_key(&handle) {
        return Err(invalid_input(TXT_RAW_FD_OWNED));
      }
      inner.watch.alloc(WatchKind::Raw {
        ready: RawPollReady::default(),
        done: false,
        err: None,
        waker: None,
      })
    };
    let mut guard = RawWaitGuard {
      driver: self,
      token,
      handle,
      need_del_read: want_read,
      need_del_write: want_write,
    };
    let mut change_li = [EMPTY_EVENT; 2];
    let mut change_cnt = 0;
    if want_read {
      change_li[change_cnt] = kevent64_s {
        ident: handle as u64,
        filter: EVFILT_READ,
        flags: EV_ADD | EV_CLEAR | EV_ONESHOT,
        fflags: 0,
        data: 0,
        udata: token,
        ext: [0, 0],
      };
      change_cnt += 1;
    }
    if want_write {
      change_li[change_cnt] = kevent64_s {
        ident: handle as u64,
        filter: EVFILT_WRITE,
        flags: EV_ADD | EV_CLEAR | EV_ONESHOT,
        fflags: 0,
        data: 0,
        udata: token,
        ext: [0, 0],
      };
      change_cnt += 1;
    }
    self.submit_change_sync(&change_li[..change_cnt])?;

    let out = poll_fn(|cx| {
      let (poll, stale_waker) = {
        let mut inner = self.inner().borrow_mut();
        let Some(WatchKind::Raw {
          ready,
          done,
          err,
          waker,
        }) = inner.watch.get_mut(token)
        else {
          return Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(EBADF))));
        };
        if *done {
          if let Some(code) = err.take() {
            return Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(code))));
          }
          if ready.readable {
            guard.need_del_read = false;
          }
          if ready.writable {
            guard.need_del_write = false;
          }
          return Poll::Ready(Ok(*ready));
        }
        (Poll::Pending, waker.replace(cx.waker().clone()))
      };
      drop(stale_waker);
      poll
    })
    .await?;

    // Clean up any sibling filter (e.g. `ReadWrite` satisfied on only one side).
    drop(guard);
    Ok(out)
  }
}

#[cfg(test)]
#[path = "../tests/unit/watch.rs"]
pub(crate) mod test;
