//! Deterministic idle batch watch of the chaos backend.
//!
//! The fabric lives in memory, so a parked connection only leaves the endpoint
//! in the set and exposes its token. A wait scans the parked endpoints for a
//! queued byte or a peer hang-up, which makes the idle path testable without a
//! kernel and keeps the whole flow deterministic.

use std::{
  cell::RefCell,
  future::poll_fn,
  rc::{Rc, Weak},
  task::Poll,
};

use hio_trait::{
  IdleEvent, IdleParkResult, IdlePollDriver, IoError, IoResult, text::TXT_FOREIGN_SOCK,
};

use super::{MockDriver, MockInner, MockSock};

/// One parked endpoint.
struct ParkedEp {
  /// Endpoint owned by the set until it is unparked or closed.
  ep_id: u64,
  /// Caller token reported with the readiness event.
  token: u64,
  /// Whether this parked socket can still deliver its one-shot readiness event.
  armed: bool,
}

/// Handle naming one parked connection.
pub struct MockIdleSock {
  /// Endpoint the set keeps parked.
  ep_id: u64,
}

/// Batch watch state of one loop.
pub struct MockIdleSet {
  /// Loop that owns every parked endpoint.
  owner: Weak<RefCell<MockInner>>,
  /// Parked endpoints in arrival order.
  parked_li: Vec<ParkedEp>,
}

impl MockIdleSet {
  /// Removes the parked endpoint identified by `ep_id`.
  fn take(&mut self, ep_id: u64) -> Option<u64> {
    let pos = self.parked_li.iter().position(|ep| ep.ep_id == ep_id)?;
    Some(self.parked_li.swap_remove(pos).ep_id)
  }
}

impl Drop for MockIdleSet {
  fn drop(&mut self) {
    let Some(owner) = self.owner.upgrade() else {
      return;
    };
    let waker_li = {
      let mut inner = owner.borrow_mut();
      for ep in self.parked_li.drain(..) {
        inner.close_ep(ep.ep_id);
      }
      inner.take_read_waker_li()
    };
    super::wake_all(waker_li);
  }
}

impl IdlePollDriver for MockDriver {
  type IdleSet = MockIdleSet;
  type IdleSock = MockIdleSock;

  fn idle_set_new(&self) -> IoResult<Self::IdleSet> {
    Ok(MockIdleSet {
      owner: Rc::downgrade(self.inner()),
      parked_li: Vec::new(),
    })
  }

  fn idle_park(
    &self,
    set: &mut Self::IdleSet,
    sock: Self::Sock,
    token: u64,
  ) -> IdleParkResult<Self::Sock, Self::IdleSock> {
    if !sock.belongs_to(&self.inner) || !set.owner.ptr_eq(&Rc::downgrade(&self.inner)) {
      return Err((sock, IoError::invalid_input(TXT_FOREIGN_SOCK)));
    }
    if self.inner.borrow().net.idle_state(sock.ep_id).is_none() {
      return Err((sock, IoError::closed()));
    }
    let ep_id = sock.into_parked();
    set.parked_li.push(ParkedEp {
      ep_id,
      token,
      armed: true,
    });
    Ok(MockIdleSock { ep_id })
  }

  fn idle_unpark(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) -> IoResult<Self::Sock> {
    if !set.owner.ptr_eq(&Rc::downgrade(&self.inner)) {
      return Err(IoError::invalid_input(TXT_FOREIGN_SOCK));
    }
    let ep_id = set.take(idle.ep_id).ok_or_else(IoError::closed)?;
    let owner = set.owner.upgrade().ok_or_else(IoError::closed)?;
    Ok(MockSock::new(ep_id, owner))
  }

  fn idle_close(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) {
    if !set.owner.ptr_eq(&Rc::downgrade(&self.inner)) {
      return;
    }
    if let Some(ep_id) = set.take(idle.ep_id)
      && let Some(owner) = set.owner.upgrade()
    {
      let waker_li = {
        let mut inner = owner.borrow_mut();
        inner.close_ep(ep_id);
        inner.take_read_waker_li()
      };
      super::wake_all(waker_li);
    }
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
      let mut inner = self.inner.borrow_mut();
      let mut cnt = 0usize;
      for ep in &mut set.parked_li {
        if cnt >= out.len() {
          break;
        }
        if ep.armed
          && let Some((true, hup)) = inner.net.idle_state(ep.ep_id)
        {
          ep.armed = false;
          out[cnt] = IdleEvent {
            token: ep.token,
            hup,
          };
          cnt += 1;
        }
      }
      if cnt > 0 {
        Poll::Ready(Ok(cnt))
      } else {
        inner.park_read_waker(cx.waker());
        Poll::Pending
      }
    })
    .await
  }
}
