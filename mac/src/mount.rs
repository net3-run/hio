#![cfg(all(target_os = "macos", feature = "watch"))]

//! macOS `kqueue` `EVFILT_FS` and `getfsstat` mount table watch ([`MountWatchDriver`]).
//!
//! XNU keys `kqueue` events by `(ident, filter)` so at most one `(0, EVFILT_FS)`
//! filter lives on each `MacDriver`. [`MountState`] reference-counts active
//! [`MacMountWatch`] handles, registering `EVFILT_FS` on `0 -> 1` and removing it
//! on `1 -> 0`, while every watch diffs `getfsstat(..., MNT_NOWAIT)` snapshots.

use std::{
  cell::{Cell, RefCell},
  ffi::{CString, OsStr},
  future::poll_fn,
  io,
  mem::{MaybeUninit, swap, take},
  os::{fd::RawFd, unix::ffi::OsStrExt},
  ptr::{null, null_mut},
  rc::{Rc, Weak},
  slice,
  task::{Poll, Waker},
};

use hio_buf::page_byte;
use hio_slab::{GenSlab, ReadyKey};
use hio_trait::{
  IoError, IoResult, MountEvent, MountEventKind, MountWatchDriver, PathOwned, VolumeInfo,
  diff_mount_li,
};
use libc::{
  _PC_CASE_SENSITIVE, EBADF, EINTR, EV_ADD, EV_CLEAR, EV_DELETE, EV_ERROR, EVFILT_FS,
  KEVENT_FLAG_ERROR_EVENTS, KEVENT_FLAG_IMMEDIATE, MNT_NOWAIT, c_char, c_int, getfsstat, kevent64,
  kevent64_s, pathconf, statfs,
};

use crate::kqueue::{DriverInner, MacDriver};

/// XNU `<sys/mount.h>` `VQ_MOUNT` notification bit.
const VQ_MOUNT: u32 = 0x0008;
/// XNU `<sys/mount.h>` `VQ_UNMOUNT` notification bit.
const VQ_UNMOUNT: u32 = 0x0010;
/// XNU `<sys/mount.h>` `VQ_UPDATE` notification bit.
const VQ_UPDATE: u32 = 0x0100;
/// Combined filesystem change fflags registered on `EVFILT_FS`.
const FS_EVENT_MASK: u32 = VQ_MOUNT | VQ_UNMOUNT | VQ_UPDATE;
/// Extra slots added over the initial `getfsstat` mount count estimate.
const MOUNT_SLACK: usize = 16;

fn c_char_byte_slice(raw: &[c_char]) -> &[u8] {
  let len = raw.iter().position(|&ch| ch == 0).unwrap_or(raw.len());
  // SAFETY: `c_char` and `u8` have identical size and alignment 1, and `len <= raw.len()`.
  unsafe { slice::from_raw_parts(raw.as_ptr().cast::<u8>(), len) }
}

fn query_case_insensitive(raw_path: &[c_char]) -> bool {
  let pc = if raw_path.contains(&0) {
    // SAFETY: the kernel guarantees NUL termination of `f_mntonname`
    // (MNTONNAME semantics), and the branch only short-circuits when the
    // terminator was found inside the fixed buffer.
    unsafe { pathconf(raw_path.as_ptr(), _PC_CASE_SENSITIVE) }
  } else {
    let byte_slice = c_char_byte_slice(raw_path);
    let Ok(cpath) = CString::new(byte_slice) else {
      return false;
    };
    // SAFETY: `cpath` is a valid NUL-terminated buffer.
    unsafe { pathconf(cpath.as_ptr(), _PC_CASE_SENSITIVE) }
  };
  pc == 0
}

fn snapshot_mount_li() -> IoResult<Vec<MountEvent>> {
  let est = loop {
    // SAFETY: `bufsize == 0` queries current mount count without writing memory.
    let rc = unsafe { getfsstat(null_mut(), 0, MNT_NOWAIT) };
    if rc >= 0 {
      break rc as usize;
    }
    let err = IoError::from(io::Error::last_os_error());
    if err.raw_os_error() != Some(EINTR) {
      return Err(err);
    }
  };
  let mut cap = est.saturating_add(MOUNT_SLACK).max(MOUNT_SLACK);
  let (buf, init_cnt) = loop {
    let mut buf: Vec<MaybeUninit<statfs>> = Vec::with_capacity(cap);
    let buf_byte = c_int::try_from(cap.saturating_mul(size_of::<statfs>())).unwrap_or(c_int::MAX);
    let max_fit = (buf_byte as usize) / size_of::<statfs>();
    let cnt = loop {
      // SAFETY: `buf` provides `max_fit` writable `statfs` slots for `buf_byte` bytes.
      let rc = unsafe { getfsstat(buf.as_mut_ptr().cast::<statfs>(), buf_byte, MNT_NOWAIT) };
      if rc >= 0 {
        break rc as usize;
      }
      let err = IoError::from(io::Error::last_os_error());
      if err.raw_os_error() != Some(EINTR) {
        return Err(err);
      }
    };
    if cnt < max_fit || buf_byte == c_int::MAX {
      let init_cnt = cnt.min(max_fit);
      // SAFETY: kernel initialized the first `init_cnt` elements of `buf`.
      unsafe { buf.set_len(init_cnt) };
      break (buf, init_cnt);
    }
    cap = cap.saturating_mul(2);
  };

  let mut out_li = Vec::with_capacity(init_cnt);
  for slot in &buf[..init_cnt] {
    // SAFETY: every element in `0..init_cnt` is valid initialized `statfs`.
    let st = unsafe { slot.assume_init_ref() };
    let mnt_byte_slice = c_char_byte_slice(&st.f_mntonname);
    if mnt_byte_slice.is_empty() {
      continue;
    }
    let fs_byte_slice = c_char_byte_slice(&st.f_fstypename);
    let mount_point = PathOwned::from(OsStr::from_bytes(mnt_byte_slice));
    let fs_type = String::from_utf8_lossy(fs_byte_slice).into_owned();
    // A file system that reports no preferred block size still needs a positive
    // granularity, and the base page is the only one the kernel guarantees.
    let block_size = if st.f_bsize == 0 {
      page_byte() as u64
    } else {
      u64::from(st.f_bsize)
    };
    let total_byte = st.f_blocks.saturating_mul(block_size);
    let avail_byte = st.f_bavail.saturating_mul(block_size);
    let case_insensitive = query_case_insensitive(&st.f_mntonname);
    out_li.push(MountEvent {
      kind: MountEventKind::Mounted,
      mount_point,
      fs_type,
      vol_info: VolumeInfo {
        case_insensitive,
        block_size,
        total_byte,
        avail_byte,
      },
    });
  }
  compact_mount_li(&mut out_li);
  Ok(out_li)
}

/// Sorts a snapshot by raw mount-point bytes and keeps one record per point.
///
/// A mount point can appear several times when mounts are stacked; the last
/// record wins because it is the visible mount. The sort is stable so records
/// sharing one mount point keep the kernel's enumeration order for any slice
/// length. `dedup_by` passes the later, about-to-be-removed record first and
/// the earlier kept record second, so swapping them moves the later record into
/// the kept position before the displaced older record is dropped.
fn compact_mount_li(entry_li: &mut Vec<MountEvent>) {
  entry_li.sort_by(|a, b| a.mount_point.as_bytes().cmp(b.mount_point.as_bytes()));
  entry_li.dedup_by(|cur, kept| {
    if cur.mount_point.as_bytes() == kept.mount_point.as_bytes() {
      swap(cur, kept);
      true
    } else {
      false
    }
  });
}

struct MountSlot {
  dirty: bool,
  err: Option<c_int>,
  waker: Option<Waker>,
}

/// Shared `EVFILT_FS` registration state inside [`DriverInner`].
///
/// Slots are dense and keyed by a generation-guarded [`GenSlab`] handle, so an
/// event that marks every active watch walks one vector and never touches a
/// hash table. The public handle id is the packed key, which resolves back to
/// its slot in O(1) and makes a late close of a released watch a no-op.
pub(crate) struct MountState {
  /// Live slots, keyed by the packed index and generation.
  slot_li: GenSlab<MountSlot>,
  filter_armed: bool,
}

impl MountState {
  pub(crate) fn new() -> Self {
    Self {
      slot_li: GenSlab::new(),
      filter_armed: false,
    }
  }

  /// Packs one live slot into the `u64` handle id.
  #[inline]
  fn id_of(key: ReadyKey) -> u64 {
    let raw = GenSlab::<MountSlot>::to_usize(key).expect("a 64-bit key fits usize");
    u64::try_from(raw).expect("a usize fits u64")
  }

  fn alloc_id(&mut self) -> u64 {
    let key = self.slot_li.insert(MountSlot {
      dirty: false,
      err: None,
      waker: None,
    });
    Self::id_of(key)
  }

  fn slot_mut(&mut self, id: u64) -> Option<&mut MountSlot> {
    let raw = usize::try_from(id).ok()?;
    self.slot_li.get_mut(GenSlab::<MountSlot>::from_usize(raw))
  }

  fn remove(&mut self, id: u64) -> Option<MountSlot> {
    let raw = usize::try_from(id).ok()?;
    self.slot_li.remove(GenSlab::<MountSlot>::from_usize(raw))
  }

  fn is_empty(&self) -> bool {
    self.slot_li.is_empty()
  }

  fn mark_all(&mut self, err_code: Option<c_int>, out_waker_li: &mut Vec<Waker>) {
    for (_, slot) in self.slot_li.iter_mut() {
      if let Some(code) = err_code {
        slot.err = Some(code);
      } else {
        slot.dirty = true;
      }
      if let Some(w) = slot.waker.take() {
        out_waker_li.push(w);
      }
    }
  }

  pub(crate) fn on_event(&mut self, ev: &kevent64_s, out_waker_li: &mut Vec<Waker>) {
    let err_code = ((ev.flags & EV_ERROR) != 0 && ev.data != 0).then_some(ev.data as c_int);
    self.mark_all(err_code, out_waker_li);
  }

  pub(crate) fn on_error(&mut self, ev: &kevent64_s, out_waker_li: &mut Vec<Waker>) {
    self.mark_all(Some(ev.data as c_int), out_waker_li);
  }
}

/// Handle watching macOS filesystem mount and unmount notifications on one [`MacDriver`].
pub struct MacMountWatch {
  id: u64,
  closed: Cell<bool>,
  driver: Weak<RefCell<DriverInner>>,
  prev_li: RefCell<Vec<MountEvent>>,
}

impl MacMountWatch {
  /// Idempotently detaches this watch and removes `EVFILT_FS` when the last handle closes.
  fn close_inner(&self) {
    if self.closed.get() {
      return;
    }
    let Some(inner_rc) = self.driver.upgrade() else {
      self.closed.set(true);
      return;
    };
    let mut kq_to_disarm: Option<RawFd> = None;
    let mut stale_waker: Option<Waker> = None;
    if let Ok(mut inner) = inner_rc.try_borrow_mut() {
      self.closed.set(true);
      if let Some(mut slot) = inner.mount.remove(self.id) {
        stale_waker = slot.waker.take();
      }
      if inner.mount.is_empty() && inner.mount.filter_armed {
        inner.mount.filter_armed = false;
        kq_to_disarm = Some(inner.kq_fd);
      }
    } else {
      // The loop is busy for the duration of one harvest or poll, so the close
      // is queued for its next turn instead of leaking the slot. The filter is
      // removed by the drain once the last handle is gone.
      self.closed.set(true);
      defer_mount_close(&self.driver, self.id);
      drop(inner_rc);
      return;
    }
    if let Some(kq) = kq_to_disarm {
      delete_fs_filter(kq);
    }
    drop(stale_waker);
  }
}

/// One mount watch whose close was queued because its loop was borrowed.
struct MountDefer {
  /// Loop that owns the slot.
  owner: Weak<RefCell<DriverInner>>,
  /// Slot to release.
  id: u64,
}

thread_local! {
  /// Mount watch closes waiting for a turn of their owning loop.
  static MOUNT_DEFER_LI: RefCell<Vec<MountDefer>> = const { RefCell::new(Vec::new()) };
}

/// Queues one mount watch close for the next turn of its loop.
fn defer_mount_close(owner: &Weak<RefCell<DriverInner>>, id: u64) {
  MOUNT_DEFER_LI.with(|li| {
    li.borrow_mut().push(MountDefer {
      owner: owner.clone(),
      id,
    });
  });
}

/// Removes the shared `EVFILT_FS` registration.
fn delete_fs_filter(kq: RawFd) {
  let ev = kevent64_s {
    ident: 0,
    filter: EVFILT_FS,
    flags: EV_DELETE,
    fflags: 0,
    data: 0,
    udata: 0,
    ext: [0, 0],
  };
  let mut err_ev = [MaybeUninit::<kevent64_s>::uninit(); 1];
  // SAFETY: `kq` is live, `&raw const ev` points to 1 valid change, `err_ev` is writable.
  unsafe {
    let _ = kevent64(
      kq,
      &raw const ev,
      1,
      err_ev.as_mut_ptr().cast(),
      1,
      KEVENT_FLAG_IMMEDIATE | KEVENT_FLAG_ERROR_EVENTS,
      null(),
    );
  }
}

/// Releases the mount watch closes queued while `driver` was borrowed.
pub(crate) fn drain_mount_close(driver: &MacDriver) {
  // The common turn queues nothing and must not pay a weak downgrade.
  if MOUNT_DEFER_LI.with(|li| li.borrow().is_empty()) {
    return;
  }
  let me = Rc::downgrade(driver.inner());
  let mut pending_li = MOUNT_DEFER_LI.with(|li| {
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
  let mut kq_to_disarm = None;
  let mut stale_waker_li = Vec::new();
  {
    let Ok(mut inner) = driver.inner().try_borrow_mut() else {
      // The loop became busy again; the entries wait for the next turn.
      MOUNT_DEFER_LI.with(|li| li.borrow_mut().append(&mut pending_li));
      return;
    };
    for entry in &pending_li {
      if let Some(mut slot) = inner.mount.remove(entry.id)
        && let Some(waker) = slot.waker.take()
      {
        stale_waker_li.push(waker);
      }
      if inner.mount.is_empty() && inner.mount.filter_armed {
        inner.mount.filter_armed = false;
        kq_to_disarm = Some(inner.kq_fd);
      }
    }
  }
  if let Some(kq) = kq_to_disarm {
    delete_fs_filter(kq);
  }
  drop(stale_waker_li);
}

impl Drop for MacMountWatch {
  fn drop(&mut self) {
    self.close_inner();
  }
}

struct MountWaitGuard<'a> {
  driver: &'a MacDriver,
  id: u64,
  waker: Option<Waker>,
}

impl Drop for MountWaitGuard<'_> {
  fn drop(&mut self) {
    let Some(my_waker) = self.waker.take() else {
      return;
    };
    let mut stale_waker: Option<Waker> = None;
    if let Ok(mut inner) = self.driver.inner().try_borrow_mut()
      && let Some(slot) = inner.mount.slot_mut(self.id)
      && slot.waker.as_ref().is_some_and(|w| w.will_wake(&my_waker))
    {
      stale_waker = slot.waker.take();
    }
    drop(stale_waker);
  }
}

impl MountWatchDriver for MacDriver {
  type MountWatch = MacMountWatch;

  fn mount_watch_open(&self) -> IoResult<Self::MountWatch> {
    let init_li = snapshot_mount_li()?;
    let mut inner = self.inner().borrow_mut();
    let need_arm = !inner.mount.filter_armed;
    let id = inner.mount.alloc_id();
    drop(inner);

    if need_arm {
      let ev = kevent64_s {
        ident: 0,
        filter: EVFILT_FS,
        flags: EV_ADD | EV_CLEAR,
        fflags: FS_EVENT_MASK,
        data: 0,
        udata: 0,
        ext: [0, 0],
      };
      if let Err(err) = self.submit_change_sync(&[ev]) {
        let removed = self.inner().borrow_mut().mount.remove(id);
        drop(removed);
        return Err(err);
      }
      self.inner().borrow_mut().mount.filter_armed = true;
    }

    Ok(MacMountWatch {
      id,
      closed: Cell::new(false),
      driver: Rc::downgrade(self.inner()),
      prev_li: RefCell::new(init_li),
    })
  }

  async fn mount_watch_next(
    &self,
    watch: &Self::MountWatch,
    out_li: &mut Vec<MountEvent>,
  ) -> IoResult<usize> {
    loop {
      let mut wait_guard = MountWaitGuard {
        driver: self,
        id: watch.id,
        waker: None,
      };
      poll_fn(|cx| {
        if watch.closed.get() {
          return Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(EBADF))));
        }
        let Some(owner) = watch.driver.upgrade() else {
          return Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(EBADF))));
        };
        if !Rc::ptr_eq(&owner, self.inner()) {
          return Poll::Ready(Err(IoError::from(io::Error::new(
            io::ErrorKind::InvalidInput,
            "mount watch belongs to a different MacDriver",
          ))));
        }
        let (res, stale_waker) = {
          let mut inner = self.inner().borrow_mut();
          let Some(slot) = inner.mount.slot_mut(watch.id) else {
            return Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(EBADF))));
          };
          if let Some(code) = slot.err.take() {
            return Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(code))));
          }
          if slot.dirty {
            slot.dirty = false;
            return Poll::Ready(Ok(()));
          }
          let new_waker = cx.waker().clone();
          wait_guard.waker = Some(new_waker.clone());
          (Poll::Pending, slot.waker.replace(new_waker))
        };
        drop(stale_waker);
        res
      })
      .await?;
      drop(wait_guard);

      let cur_li = match snapshot_mount_li() {
        Ok(entry_li) => entry_li,
        Err(err) => {
          if let Ok(mut inner) = self.inner().try_borrow_mut()
            && let Some(slot) = inner.mount.slot_mut(watch.id)
          {
            slot.dirty = true;
          }
          return Err(err);
        }
      };
      let mut prev_guard = watch.prev_li.borrow_mut();
      let added = diff_mount_li(prev_guard.as_slice(), &cur_li, out_li);
      *prev_guard = cur_li;
      if added > 0 {
        return Ok(added);
      }
    }
  }

  fn mount_watch_close(&self, watch: Self::MountWatch) -> IoResult<()> {
    watch.close_inner();
    drop(watch);
    Ok(())
  }

  async fn mount_list(&self) -> IoResult<Vec<MountEvent>> {
    snapshot_mount_li()
  }
}

#[cfg(test)]
#[path = "../tests/unit/mount.rs"]
pub(crate) mod test;
