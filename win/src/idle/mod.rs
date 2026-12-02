#![cfg(all(target_os = "windows", feature = "idle-poll"))]

//! Batch watch of idle connections on the Windows completion loop.
//!
//! Each parked socket keeps one zero-byte overlapped `WSARecv` probe armed on
//! the shared completion port. The harvest loop routes completed idle slots in
//! O(1) directly into this set's ready queue and wakes the single parked waiter,
//! so `idle_wait` never re-polls parked sockets in O(N) and handles arbitrarily
//! many connections in one set.

mod defer;
mod state;

use std::{
  cell::RefCell,
  future::poll_fn,
  mem::size_of,
  ptr::eq,
  rc::{Rc, Weak},
  task::Poll,
  vec::Vec,
};

pub(crate) use defer::{cancel_all_idle, drain_defer_abandon};
use defer::{cancel_ov, push_defer_abandon};
use hio_slab::SlabKey;
use hio_trait::{
  IdleEvent, IdleParkResult, IdlePollDriver, IoError, IoResult, text::TXT_FOREIGN_SOCK,
};
pub(crate) use state::{IdleSlotEntry, on_idle_complete};
use state::{ParkedSock, WinIdleInner, is_disconnect_err, queued_byte_cnt_raw};

use crate::{
  iocp::{DriverInner, OvState, WinDriver, orphan_slot},
  net::{KIND_IDLE_RECV, WinSock, sock_target, submit_zero_recv},
};

/// Message reported when a parked handle cannot be resolved again.
const TXT_NO_PARKED: &str = "the socket is not parked in this idle set";

/// Handle naming one parked connection.
///
/// The socket stays in the set's paged table, so only its 8-byte key leaves.
pub struct WinIdleSock {
  /// Generation-guarded key inside [`WinIdleInner::sock_slab`].
  key: SlabKey,
}

const _: () = assert!(size_of::<WinIdleSock>() <= 8);

/// Batch watch state of one loop.
pub struct WinIdleSet {
  /// Loop that owns every parked probe.
  owner: Weak<RefCell<DriverInner>>,
  /// Shared table and ready queue updated by IOCP completions.
  inner: Rc<RefCell<WinIdleInner>>,
}

impl Drop for WinIdleSet {
  fn drop(&mut self) {
    let Some(owner) = self.owner.upgrade() else {
      return;
    };
    let mut idle_inner = self.inner.borrow_mut();
    idle_inner.waiter = None;
    idle_inner.ready_li.clear();
    if idle_inner.sock_slab.is_empty() {
      return;
    }
    // Cancel every pending probe while its socket is still live so no handle
    // closes under an active kernel overlay.
    match owner.try_borrow_mut() {
      Ok(mut drv_inner) => {
        let mut cancel_li = Vec::new();
        for (_, parked) in idle_inner.sock_slab.iter_mut() {
          if let Some(slot_key) = parked.armed_slot.take() {
            let _ = drv_inner.idle_map.remove(&slot_key);
            if let Some(ov_ptr) = orphan_slot(&mut drv_inner, slot_key, ()) {
              cancel_li.push((parked.sock.raw_handle(), ov_ptr));
            }
          }
        }
        drop(drv_inner);
        for (handle, ov_ptr) in cancel_li {
          cancel_ov(handle, Some(ov_ptr));
        }
      }
      Err(_) => {
        // Re-entrant drop while the driver cell is borrowed: move each armed
        // socket to `DEFER_ABANDON` so `CancelIoEx` runs before its socket drops.
        let key_li: Vec<SlabKey> = idle_inner.sock_slab.iter().map(|(key, _)| key).collect();
        for key in key_li {
          if let Some(parked) = idle_inner.sock_slab.remove(key)
            && let Some(slot_key) = parked.armed_slot
          {
            push_defer_abandon(&owner, slot_key, parked.sock);
          }
        }
      }
    }
  }
}

impl WinDriver {
  /// Disarms a pending probe before its handle leaves the set.
  fn disarm_probe(&self, parked: &mut ParkedSock) {
    if let Some(slot_key) = parked.armed_slot.take() {
      let ov_ptr = {
        let mut inner = self.inner().borrow_mut();
        let _ = inner.idle_map.remove(&slot_key);
        orphan_slot(&mut inner, slot_key, ())
      };
      cancel_ov(parked.sock.raw_handle(), ov_ptr);
    }
  }
}

impl WinIdleSet {
  /// Parks `sock` as immediately ready and wakes any waiting `idle_wait`.
  fn park_ready(&self, sock: WinSock, token: u64, hup: bool) -> WinIdleSock {
    let (sock_key, waker) = {
      let mut inner = self.inner.borrow_mut();
      let sock_key = inner.sock_slab.insert(ParkedSock {
        sock,
        armed_slot: None,
      });
      let waker = inner.push_ready(sock_key, IdleEvent { token, hup });
      (sock_key, waker)
    };
    if let Some(waker) = waker {
      waker.wake();
    }
    WinIdleSock { key: sock_key }
  }
}

impl IdlePollDriver for WinDriver {
  type IdleSet = WinIdleSet;
  type IdleSock = WinIdleSock;

  fn idle_set_new(&self) -> IoResult<Self::IdleSet> {
    Ok(WinIdleSet {
      owner: Rc::downgrade(self.inner()),
      inner: Rc::new(RefCell::new(WinIdleInner::new())),
    })
  }

  fn idle_park(
    &self,
    set: &mut Self::IdleSet,
    sock: Self::Sock,
    token: u64,
  ) -> IdleParkResult<Self::Sock, Self::IdleSock> {
    if !eq(set.owner.as_ptr(), Rc::as_ptr(self.inner())) {
      return Err((sock, IoError::invalid_input(TXT_FOREIGN_SOCK)));
    }
    let raw = match sock_target(self, &sock) {
      Ok(raw) => raw,
      Err(err) => return Err((sock, err)),
    };
    match submit_zero_recv(self, &sock, raw, KIND_IDLE_RECV) {
      OvState::Pending(slot_key) => {
        let handle = sock.raw_handle();
        let sock_key = set.inner.borrow_mut().sock_slab.insert(ParkedSock {
          sock,
          armed_slot: Some(slot_key),
        });
        self.inner().borrow_mut().idle_map.insert(
          slot_key,
          IdleSlotEntry {
            set: Rc::downgrade(&set.inner),
            sock_key,
            token,
            handle,
          },
        );
        Ok(WinIdleSock { key: sock_key })
      }
      OvState::Ready(Ok(_)) => {
        let hup = queued_byte_cnt_raw(raw) == 0;
        Ok(set.park_ready(sock, token, hup))
      }
      OvState::Ready(Err(err)) => {
        if is_disconnect_err(&err) {
          Ok(set.park_ready(sock, token, true))
        } else {
          Err((sock, err))
        }
      }
    }
  }

  fn idle_unpark(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) -> IoResult<Self::Sock> {
    if !eq(set.owner.as_ptr(), Rc::as_ptr(self.inner())) {
      return Err(IoError::invalid_input(TXT_FOREIGN_SOCK));
    }
    let mut parked = set
      .inner
      .borrow_mut()
      .remove_parked(idle.key)
      .ok_or_else(|| IoError::invalid_input(TXT_NO_PARKED))?;
    self.disarm_probe(&mut parked);
    Ok(parked.sock)
  }

  fn idle_close(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) {
    if !eq(set.owner.as_ptr(), Rc::as_ptr(self.inner())) {
      return;
    }
    let Some(mut parked) = set.inner.borrow_mut().remove_parked(idle.key) else {
      return;
    };
    self.disarm_probe(&mut parked);
  }

  async fn idle_wait<'a>(
    &'a self,
    set: &'a mut Self::IdleSet,
    out: &'a mut [IdleEvent],
  ) -> IoResult<usize> {
    if out.is_empty() {
      return Ok(0);
    }
    poll_fn(|cx| {
      let mut inner = set.inner.borrow_mut();
      let mut cnt = 0usize;
      while cnt < out.len() {
        let Some((sock_key, ev)) = inner.ready_li.pop_front() else {
          break;
        };
        if inner.sock_slab.get(sock_key).is_none() {
          continue;
        }
        out[cnt] = ev;
        cnt += 1;
      }
      if cnt > 0 {
        return Poll::Ready(Ok(cnt));
      }
      let next = cx.waker();
      if !inner
        .waiter
        .as_ref()
        .is_some_and(|held| held.will_wake(next))
      {
        inner.waiter = Some(next.clone());
      }
      Poll::Pending
    })
    .await
  }
}
