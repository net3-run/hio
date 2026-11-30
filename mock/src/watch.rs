//! In-memory directory, child-process exit and raw-descriptor watch simulation ([`WatchDriver`]).

use std::{
  cell::{Cell, RefCell},
  collections::VecDeque,
  future::poll_fn,
  io,
  mem::take,
  path::PathBuf,
  rc::{Rc, Weak},
  task::{Poll, Waker},
};

use hio_slab::{GenSlab, ReadyKey, WakerSlot};
use hio_trait::{
  DirEvent, DirEventKind, IoResult, PathOwned, PathView, ProcExitStatus, RawPollKind, RawPollReady,
  WatchDriver, WatchFilter,
};

use crate::{
  driver::{MockDriver, MockInner, wake_all},
  error::err,
  wait::{WaitGuard, clear_own},
};

struct DirSlot {
  path: PathBuf,
  filter: WatchFilter,
  queue: VecDeque<DirEvent>,
  waker: WakerSlot,
}

/// Proc exit waiters of one pid.
///
/// A pid may have several concurrent waiters, so the slot keeps a waker list
/// instead of a single [`WakerSlot`]; each waiter removes only its own entry.
struct ProcWaitSlot {
  status: Option<ProcExitStatus>,
  waker_li: Vec<Waker>,
}

struct RawWaitSlot {
  ready: Option<RawPollReady>,
  waker: WakerSlot,
}

/// Direction watches, process exits and raw readiness of one mock driver.
///
/// Directory watches are keyed directly by their generation-tagged slab key, so
/// a recycled index can never resolve a closed handle. Pid and raw descriptor
/// handles are arbitrary caller values, not slab indices, so each keeps a tiny
/// `Vec<(id, ReadyKey)>` side table; the mock has few waiters, and a linear scan
/// with `swap_remove` stays cheap without adding a second hash map.
pub(crate) struct WatchState {
  dir_slab: GenSlab<DirSlot>,
  proc_slab: GenSlab<ProcWaitSlot>,
  proc_li: Vec<(u32, ReadyKey)>,
  raw_slab: GenSlab<RawWaitSlot>,
  raw_li: Vec<(u64, ReadyKey)>,
}

impl WatchState {
  pub(crate) fn new() -> Self {
    Self {
      dir_slab: GenSlab::new(),
      proc_slab: GenSlab::new(),
      proc_li: Vec::new(),
      raw_slab: GenSlab::new(),
      raw_li: Vec::new(),
    }
  }

  fn open_dir(&mut self, path: PathView<'_>, filter: WatchFilter) -> ReadyKey {
    self.dir_slab.insert(DirSlot {
      path: path.to_path_buf(),
      filter,
      queue: VecDeque::new(),
      waker: WakerSlot::new(),
    })
  }

  /// Releases one directory watch and hands back its parked waker.
  ///
  /// The caller wakes the waker after the borrow ends: closing the watch must
  /// release the task parked in `dir_watch_next`, or it would hang forever.
  fn close_dir(&mut self, key: ReadyKey) -> Option<Waker> {
    self.dir_slab.remove(key).and_then(|slot| slot.waker.take())
  }

  pub(crate) fn push_dir_event(&mut self, path: PathView<'_>, ev: DirEvent) -> Vec<Waker> {
    let mut waker_li = Vec::new();
    for (_, slot) in self.dir_slab.iter_mut() {
      if slot.path == path && filter_accepts(slot.filter, ev.kind) {
        slot.queue.push_back(ev.clone());
        if let Some(w) = slot.waker.take() {
          waker_li.push(w);
        }
      }
    }
    waker_li
  }

  /// Resolves the proc slot of `pid`, creating it on first use.
  fn proc_key(&mut self, pid: u32) -> ReadyKey {
    if let Some(&(_, key)) = self.proc_li.iter().find(|(cur, _)| *cur == pid) {
      return key;
    }
    let key = self.proc_slab.insert(ProcWaitSlot {
      status: None,
      waker_li: Vec::new(),
    });
    self.proc_li.push((pid, key));
    key
  }

  /// Looks up a proc slot without creating one.
  fn proc_key_of(&self, pid: u32) -> Option<ReadyKey> {
    self
      .proc_li
      .iter()
      .find(|(cur, _)| *cur == pid)
      .map(|&(_, key)| key)
  }

  fn remove_proc(&mut self, pid: u32) {
    if let Some(pos) = self.proc_li.iter().position(|(cur, _)| *cur == pid) {
      let (_, key) = self.proc_li.swap_remove(pos);
      self.proc_slab.remove(key);
    }
  }

  pub(crate) fn set_proc_exit(&mut self, pid: u32, status: ProcExitStatus) -> Vec<Waker> {
    let key = self.proc_key(pid);
    let Some(slot) = self.proc_slab.get_mut(key) else {
      return Vec::new();
    };
    slot.status = Some(status);
    take(&mut slot.waker_li)
  }

  /// Resolves the raw readiness slot of `handle`, creating it on first use.
  fn raw_key(&mut self, handle: u64) -> ReadyKey {
    if let Some(&(_, key)) = self.raw_li.iter().find(|(cur, _)| *cur == handle) {
      return key;
    }
    let key = self.raw_slab.insert(RawWaitSlot {
      ready: None,
      waker: WakerSlot::new(),
    });
    self.raw_li.push((handle, key));
    key
  }

  /// Looks up a raw readiness slot without creating one.
  fn raw_key_of(&self, handle: u64) -> Option<ReadyKey> {
    self
      .raw_li
      .iter()
      .find(|(cur, _)| *cur == handle)
      .map(|&(_, key)| key)
  }

  fn remove_raw(&mut self, handle: u64) {
    if let Some(pos) = self.raw_li.iter().position(|(cur, _)| *cur == handle) {
      let (_, key) = self.raw_li.swap_remove(pos);
      self.raw_slab.remove(key);
    }
  }

  pub(crate) fn set_raw_fd_ready(&mut self, handle: u64, ready: RawPollReady) -> Option<Waker> {
    let key = self.raw_key(handle);
    let slot = self.raw_slab.get_mut(key)?;
    slot.ready = Some(ready);
    slot.waker.take()
  }
}

fn filter_accepts(filter: WatchFilter, kind: DirEventKind) -> bool {
  match kind {
    DirEventKind::Create => filter.contains_create(),
    DirEventKind::Write => filter.contains_write(),
    DirEventKind::Remove => filter.contains_remove(),
    DirEventKind::RenameFrom | DirEventKind::RenameTo => filter.contains_rename(),
    DirEventKind::Attrib => filter.contains_attrib(),
    DirEventKind::Overflow => true,
  }
}

/// Simulated directory watch handle handed out by [`MockDriver`].
pub struct MockDirWatch {
  /// Generation-tagged slot key, so a reused index never aliases an old watch.
  key: ReadyKey,
  closed: Cell<bool>,
  inner: Weak<RefCell<MockInner>>,
}

impl MockDirWatch {
  fn close_inner(&self) {
    if self.closed.get() {
      return;
    }
    let waker = if let Some(inner_rc) = self.inner.upgrade() {
      if let Ok(mut inner) = inner_rc.try_borrow_mut() {
        self.closed.set(true);
        inner.watch.close_dir(self.key)
      } else {
        None
      }
    } else {
      self.closed.set(true);
      None
    };
    // Closing the watch must wake the task parked in `dir_watch_next`: a real
    // backend reports HUP when the watch descriptor closes, so dropping the
    // waker would park the waiter forever. The state borrow already ended
    // above, so waking cannot re-enter the borrowed state.
    if let Some(waker) = waker {
      waker.wake();
    }
  }
}

impl Drop for MockDirWatch {
  fn drop(&mut self) {
    self.close_inner();
  }
}

impl WatchDriver for MockDriver {
  type DirWatch = MockDirWatch;
  type WatchRawHandle = u64;

  fn dir_watch_open(&self, path: PathView<'_>, filter: WatchFilter) -> IoResult<Self::DirWatch> {
    if filter.is_empty() {
      return Err(err(
        io::ErrorKind::InvalidInput,
        "dir watch filter selects no event class",
      ));
    }
    let key = self.inner().borrow_mut().watch.open_dir(path, filter);
    Ok(MockDirWatch {
      key,
      closed: Cell::new(false),
      inner: Rc::downgrade(self.inner()),
    })
  }

  async fn dir_watch_next(
    &self,
    watch: &Self::DirWatch,
    out_li: &mut Vec<DirEvent>,
  ) -> IoResult<usize> {
    let wait_waker = WakerSlot::new();
    let mut guard = WaitGuard::new(|| {
      let Some(own) = wait_waker.take() else {
        return;
      };
      let cleared = {
        let Ok(mut inner) = self.inner().try_borrow_mut() else {
          return;
        };
        inner
          .watch
          .dir_slab
          .get_mut(watch.key)
          .and_then(|slot| clear_own(&slot.waker, &own).0)
      };
      drop((cleared, own));
    });
    poll_fn(|cx| {
      if watch.closed.get() {
        return Poll::Ready(Err(err(
          io::ErrorKind::NotConnected,
          "mock dir watch is closed",
        )));
      }
      let Some(owner) = watch.inner.upgrade() else {
        return Poll::Ready(Err(err(
          io::ErrorKind::NotConnected,
          "mock driver was dropped",
        )));
      };
      if !Rc::ptr_eq(&owner, self.inner()) {
        return Poll::Ready(Err(err(
          io::ErrorKind::InvalidInput,
          "dir watch belongs to another MockDriver",
        )));
      }
      let mut stale_local = None;
      let stale_waker;
      let res = {
        let mut inner = self.inner().borrow_mut();
        let overflow_pct = inner.ext_cfg.watch_overflow_pct;
        let reorder_pct = inner.ext_cfg.watch_reorder_pct;
        let has_item = inner
          .watch
          .dir_slab
          .get(watch.key)
          .is_some_and(|slot| !slot.queue.is_empty());
        if !has_item {
          let Some(slot) = inner.watch.dir_slab.get_mut(watch.key) else {
            return Poll::Ready(Err(err(
              io::ErrorKind::NotConnected,
              "mock dir watch is closed",
            )));
          };
          stale_local = wait_waker.refresh(cx.waker());
          stale_waker = slot.waker.refresh(cx.waker());
          Poll::Pending
        } else if inner.chaos.roll_pct(overflow_pct) {
          stale_waker = inner.watch.dir_slab.get_mut(watch.key).and_then(|slot| {
            slot.queue.clear();
            slot.waker.take()
          });
          inner.ext_stat.watch_overflow_cnt += 1;
          out_li.push(DirEvent {
            kind: DirEventKind::Overflow,
            name: PathOwned::default(),
          });
          Poll::Ready(Ok(1))
        } else {
          let do_reorder = inner.chaos.roll_pct(reorder_pct);
          let mut drained = {
            let Some(slot) = inner.watch.dir_slab.get_mut(watch.key) else {
              return Poll::Ready(Err(err(
                io::ErrorKind::NotConnected,
                "mock dir watch is closed",
              )));
            };
            stale_waker = slot.waker.take();
            slot.queue.drain(..).collect::<Vec<_>>()
          };
          if do_reorder && drained.len() > 1 {
            let pick = inner.chaos.pick_idx(drained.len());
            if pick != 0 {
              drained.swap(0, pick);
            }
          }
          let cnt = drained.len();
          out_li.extend(drained);
          Poll::Ready(Ok(cnt))
        }
      };
      drop(stale_local);
      drop(stale_waker);
      if res.is_ready() {
        guard.disarm();
      }
      res
    })
    .await
  }

  fn dir_watch_close(&self, watch: Self::DirWatch) -> IoResult<()> {
    watch.close_inner();
    drop(watch);
    Ok(())
  }

  async fn proc_wait_exit(&self, pid: u32) -> IoResult<ProcExitStatus> {
    if pid == 0 {
      return Err(err(io::ErrorKind::InvalidInput, "invalid pid"));
    }
    let wait_waker = WakerSlot::new();
    let mut guard = WaitGuard::new(|| {
      let Some(own) = wait_waker.take() else {
        return;
      };
      let mut removed = None;
      {
        let Ok(mut inner) = self.inner().try_borrow_mut() else {
          return;
        };
        let Some(key) = inner.watch.proc_key_of(pid) else {
          return;
        };
        let mut drop_entry = false;
        if let Some(slot) = inner.watch.proc_slab.get_mut(key) {
          if let Some(pos) = slot.waker_li.iter().position(|cur| cur.will_wake(&own)) {
            removed = Some(slot.waker_li.swap_remove(pos));
          }
          drop_entry = slot.status.is_none() && slot.waker_li.is_empty();
        }
        if drop_entry {
          inner.watch.remove_proc(pid);
        }
      }
      drop((removed, own));
    });
    poll_fn(|cx| {
      let mut stale_local = None;
      let mut stale = None;
      let res = {
        let mut inner = self.inner().borrow_mut();
        let key = inner.watch.proc_key(pid);
        let Some(slot) = inner.watch.proc_slab.get_mut(key) else {
          return Poll::Ready(Err(err(
            io::ErrorKind::NotConnected,
            "mock proc wait is closed",
          )));
        };
        if let Some(status) = slot.status {
          Poll::Ready(Ok(status))
        } else {
          stale_local = wait_waker.refresh(cx.waker());
          if let Some(prev) = stale_local.as_ref()
            && let Some(pos) = slot.waker_li.iter().position(|cur| cur.will_wake(prev))
          {
            stale = Some(slot.waker_li.swap_remove(pos));
          }
          if !slot
            .waker_li
            .iter()
            .any(|existing| existing.will_wake(cx.waker()))
          {
            slot.waker_li.push(cx.waker().clone());
          }
          Poll::Pending
        }
      };
      drop(stale_local);
      drop(stale);
      if res.is_ready() {
        guard.disarm();
      }
      res
    })
    .await
  }

  async fn raw_fd_wait(
    &self,
    handle: Self::WatchRawHandle,
    kind: RawPollKind,
  ) -> IoResult<RawPollReady> {
    let wait_waker = WakerSlot::new();
    let mut guard = WaitGuard::new(|| {
      let Some(own) = wait_waker.take() else {
        return;
      };
      let cleared = {
        let Ok(mut inner) = self.inner().try_borrow_mut() else {
          return;
        };
        let mut drop_entry = false;
        let mut cleared = None;
        if let Some(key) = inner.watch.raw_key_of(handle)
          && let Some(slot) = inner.watch.raw_slab.get_mut(key)
        {
          let (taken, empty) = clear_own(&slot.waker, &own);
          cleared = taken;
          drop_entry = slot.ready.is_none() && empty;
        }
        if drop_entry {
          inner.watch.remove_raw(handle);
        }
        cleared
      };
      drop((cleared, own));
    });
    poll_fn(|cx| {
      let mut stale_local = None;
      let (res, stale_waker) = {
        let mut inner = self.inner().borrow_mut();
        let key = inner.watch.raw_key(handle);
        let Some(slot) = inner.watch.raw_slab.get_mut(key) else {
          return Poll::Ready(Err(err(
            io::ErrorKind::NotConnected,
            "mock raw wait is closed",
          )));
        };
        let matched = slot.ready.filter(|ready| match kind {
          RawPollKind::Read => ready.readable || ready.hup || ready.err,
          RawPollKind::Write => ready.writable || ready.hup || ready.err,
          RawPollKind::ReadWrite => ready.readable || ready.writable || ready.hup || ready.err,
        });
        if let Some(ready) = matched {
          let old = slot.waker.take();
          inner.watch.remove_raw(handle);
          (Poll::Ready(Ok(ready)), old)
        } else {
          stale_local = wait_waker.refresh(cx.waker());
          let old = slot.waker.refresh(cx.waker());
          (Poll::Pending, old)
        }
      };
      drop(stale_local);
      drop(stale_waker);
      if res.is_ready() {
        guard.disarm();
      }
      res
    })
    .await
  }
}

impl MockDriver {
  /// Injects one directory event onto watches tracking `path` matching `filter`.
  pub fn push_dir_event(&self, path: PathView<'_>, ev: DirEvent) {
    let waker_li = self.inner().borrow_mut().watch.push_dir_event(path, ev);
    wake_all(waker_li);
  }

  /// Marks simulated child `pid` exited with `status` and wakes waiting futures.
  pub fn set_proc_exit(&self, pid: u32, status: ProcExitStatus) {
    let waker_li = self.inner().borrow_mut().watch.set_proc_exit(pid, status);
    wake_all(waker_li);
  }

  /// Delivers simulated readiness flags to `raw_fd_wait` waiters on `handle`.
  pub fn set_raw_fd_ready(&self, handle: u64, ready: RawPollReady) {
    let waker = self
      .inner()
      .borrow_mut()
      .watch
      .set_raw_fd_ready(handle, ready);
    if let Some(w) = waker {
      w.wake();
    }
  }
}
