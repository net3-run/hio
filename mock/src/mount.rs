//! In-memory filesystem mount-table watch simulation ([`MountWatchDriver`]).

use std::{
  cell::{Cell, RefCell},
  collections::VecDeque,
  future::poll_fn,
  io,
  rc::{Rc, Weak},
  task::{Poll, Waker},
};

use hio_slab::{GenSlab, ReadyKey, WakerSlot};
use hio_trait::{IoResult, MountEvent, MountEventKind, MountWatchDriver, PathOwned, VolumeInfo};

use crate::{
  driver::{MockDriver, MockInner, wake_all},
  error::err,
  wait::{WaitGuard, clear_own},
};

struct MountSlot {
  queue: VecDeque<MountEvent>,
  waker: WakerSlot,
}

pub(crate) struct MountState {
  /// One dense slot per open watch, keyed by the generation-tagged watch key.
  slab: GenSlab<MountSlot>,
  mount_li: Vec<MountEvent>,
}

impl MountState {
  pub(crate) fn new() -> Self {
    Self {
      slab: GenSlab::new(),
      mount_li: vec![MountEvent {
        kind: MountEventKind::Mounted,
        mount_point: PathOwned::from("/"),
        fs_type: String::from("mockfs"),
        vol_info: VolumeInfo {
          case_insensitive: false,
          block_size: 4096,
          total_byte: 1024 * 1024 * 1024,
          avail_byte: 512 * 1024 * 1024,
        },
      }],
    }
  }

  fn open(&mut self) -> ReadyKey {
    self.slab.insert(MountSlot {
      queue: VecDeque::new(),
      waker: WakerSlot::new(),
    })
  }

  /// Releases one mount watch and hands back its parked waker.
  ///
  /// The caller wakes the waker after the borrow ends: closing the watch must
  /// release the task parked in `mount_watch_next`, or it would hang forever.
  fn close(&mut self, key: ReadyKey) -> Option<Waker> {
    self.slab.remove(key).and_then(|slot| slot.waker.take())
  }

  fn push_event(&mut self, ev: MountEvent) -> Vec<Waker> {
    match ev.kind {
      MountEventKind::Mounted => {
        if let Some(existing) = self
          .mount_li
          .iter_mut()
          .find(|cur| cur.mount_point == ev.mount_point)
        {
          *existing = ev.clone();
        } else {
          self.mount_li.push(ev.clone());
        }
      }
      MountEventKind::Remounted => {
        if let Some(existing) = self
          .mount_li
          .iter_mut()
          .find(|cur| cur.mount_point == ev.mount_point)
        {
          *existing = MountEvent {
            kind: MountEventKind::Mounted,
            mount_point: ev.mount_point.clone(),
            fs_type: ev.fs_type.clone(),
            vol_info: ev.vol_info,
          };
        }
      }
      MountEventKind::Unmounted => {
        self
          .mount_li
          .retain(|cur| cur.mount_point != ev.mount_point);
      }
      MountEventKind::Overflow => {}
    }

    let mut waker_li = Vec::new();
    for (_, slot) in self.slab.iter_mut() {
      slot.queue.push_back(ev.clone());
      if let Some(w) = slot.waker.take() {
        waker_li.push(w);
      }
    }
    waker_li
  }
}

/// Simulated mount watch handle handed out by [`MockDriver`].
pub struct MockMountWatch {
  /// Generation-tagged slot key, so a reused index never aliases an old watch.
  key: ReadyKey,
  closed: Cell<bool>,
  inner: Weak<RefCell<MockInner>>,
}

impl MockMountWatch {
  fn close_inner(&self) {
    if self.closed.get() {
      return;
    }
    let waker = if let Some(inner_rc) = self.inner.upgrade() {
      if let Ok(mut inner) = inner_rc.try_borrow_mut() {
        self.closed.set(true);
        inner.mount.close(self.key)
      } else {
        None
      }
    } else {
      self.closed.set(true);
      None
    };
    // Closing the watch must wake the task parked in `mount_watch_next`: a
    // real backend reports HUP when the watch descriptor closes, so dropping
    // the waker would park the waiter forever. The state borrow already ended
    // above, so waking cannot re-enter the borrowed state.
    if let Some(waker) = waker {
      waker.wake();
    }
  }
}

impl Drop for MockMountWatch {
  fn drop(&mut self) {
    self.close_inner();
  }
}

impl MountWatchDriver for MockDriver {
  type MountWatch = MockMountWatch;

  fn mount_watch_open(&self) -> IoResult<Self::MountWatch> {
    let key = self.inner().borrow_mut().mount.open();
    Ok(MockMountWatch {
      key,
      closed: Cell::new(false),
      inner: Rc::downgrade(self.inner()),
    })
  }

  async fn mount_watch_next(
    &self,
    watch: &Self::MountWatch,
    out_li: &mut Vec<MountEvent>,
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
          .mount
          .slab
          .get_mut(watch.key)
          .and_then(|slot| clear_own(&slot.waker, &own).0)
      };
      drop((cleared, own));
    });
    poll_fn(|cx| {
      if watch.closed.get() {
        return Poll::Ready(Err(err(
          io::ErrorKind::NotConnected,
          "mock mount watch is closed",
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
          "mount watch belongs to another MockDriver",
        )));
      }
      let mut stale_local = None;
      let stale_waker;
      let res = {
        let mut inner = self.inner().borrow_mut();
        let Some(slot) = inner.mount.slab.get_mut(watch.key) else {
          return Poll::Ready(Err(err(
            io::ErrorKind::NotConnected,
            "mock mount watch is closed",
          )));
        };
        if !slot.queue.is_empty() {
          stale_waker = slot.waker.take();
          let before = out_li.len();
          out_li.extend(slot.queue.drain(..));
          Poll::Ready(Ok(out_li.len() - before))
        } else {
          stale_local = wait_waker.refresh(cx.waker());
          stale_waker = slot.waker.refresh(cx.waker());
          Poll::Pending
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

  fn mount_watch_close(&self, watch: Self::MountWatch) -> IoResult<()> {
    watch.close_inner();
    drop(watch);
    Ok(())
  }

  async fn mount_list(&self) -> IoResult<Vec<MountEvent>> {
    Ok(self.inner().borrow().mount.mount_li.clone())
  }
}

impl MockDriver {
  /// Injects a mount event onto active mock mount watches and updates `mount_list`.
  pub fn push_mount_event(&self, ev: MountEvent) {
    let waker_li = self.inner().borrow_mut().mount.push_event(ev);
    wake_all(waker_li);
  }
}
