//! In-memory filesystem mount-table watch simulation ([`MountWatchDriver`]).

use std::{
  future::poll_fn,
  io,
  task::{Poll, Waker},
};

use hio_slab::{GenSlab, ReadyKey, WakerSlot};
use hio_trait::{IoResult, MountEvent, MountEventKind, MountWatchDriver, PathOwned, VolumeInfo};

use crate::{
  driver::{MockDriver, MockInner, wake_all},
  error::err,
  wait::{EventSlot, WaitGuard, WatchHandle, clear_own},
};

/// Message reported once the handle was closed.
const TXT_CLOSED: &str = "mock mount watch is closed";
/// Message reported when the handle belongs to another driver.
const TXT_FOREIGN: &str = "mount watch belongs to another MockDriver";

pub(crate) struct MountState {
  /// One dense slot per open watch, keyed by the generation-tagged watch key.
  slab: GenSlab<EventSlot<MountEvent>>,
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
    EventSlot::insert(&mut self.slab)
  }

  /// Releases one mount watch and hands back its parked waker.
  fn close(&mut self, key: ReadyKey) -> Option<Waker> {
    EventSlot::remove(&mut self.slab, key)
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
      if let Some(w) = slot.push(ev.clone()) {
        waker_li.push(w);
      }
    }
    waker_li
  }
}

/// Detaches one mount slot and hands back its parked waker.
fn remove_mount(inner: &mut MockInner, key: ReadyKey) -> Option<Waker> {
  inner.mount.close(key)
}

/// Simulated mount watch handle handed out by [`MockDriver`].
pub struct MockMountWatch(pub(crate) WatchHandle);

impl MountWatchDriver for MockDriver {
  type MountWatch = MockMountWatch;

  fn mount_watch_open(&self) -> IoResult<Self::MountWatch> {
    let key = self.inner().borrow_mut().mount.open();
    Ok(MockMountWatch(WatchHandle::new(
      key,
      self.inner(),
      remove_mount,
    )))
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
          .get_mut(watch.0.key)
          .and_then(|slot| clear_own(&slot.waker, &own).0)
      };
      drop((cleared, own));
    });
    poll_fn(|cx| {
      if let Err(err) = watch.0.check_open(self, TXT_CLOSED, TXT_FOREIGN) {
        return Poll::Ready(Err(err));
      }
      let mut stale_local = None;
      let stale_waker;
      let res = {
        let mut inner = self.inner().borrow_mut();
        let Some(slot) = inner.mount.slab.get_mut(watch.0.key) else {
          return Poll::Ready(Err(err(io::ErrorKind::NotConnected, TXT_CLOSED)));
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
    watch.0.close_inner();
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
