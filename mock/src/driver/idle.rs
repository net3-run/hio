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

use hio_trait::{IdleEvent, IdleParkResult, IdlePollDriver, IoError, IoResult};

use super::{MockDriver, MockInner, MockSock};

/// One parked endpoint.
struct ParkedEp {
  /// Endpoint owned by the set until it is unparked or closed.
  ep_id: u64,
  /// Caller token reported with the readiness event.
  token: u64,
}

/// Handle naming one parked connection.
pub struct MockIdleSock {
  /// Endpoint the set keeps parked.
  ep_id: u64,
  /// Caller token the endpoint was parked under.
  token: u64,
}

/// Batch watch state of one loop.
pub struct MockIdleSet {
  /// Loop that owns every parked endpoint.
  owner: Weak<RefCell<MockInner>>,
  /// Parked endpoints in arrival order.
  parked: Vec<ParkedEp>,
}

impl MockIdleSet {
  /// Removes the endpoint parked under `token`.
  fn take(&mut self, token: u64) -> Option<u64> {
    let pos = self.parked.iter().position(|ep| ep.token == token)?;
    Some(self.parked.swap_remove(pos).ep_id)
  }
}

impl Drop for MockIdleSet {
  fn drop(&mut self) {
    let Some(owner) = self.owner.upgrade() else {
      return;
    };
    let mut inner = owner.borrow_mut();
    for ep in self.parked.drain(..) {
      inner.close_ep(ep.ep_id);
    }
  }
}

impl IdlePollDriver for MockDriver {
  type IdleSet = MockIdleSet;
  type IdleSock = MockIdleSock;

  fn idle_set_new(&self) -> IoResult<Self::IdleSet> {
    Ok(MockIdleSet {
      owner: Rc::downgrade(self.inner()),
      parked: Vec::new(),
    })
  }

  fn idle_park(
    &self,
    set: &mut Self::IdleSet,
    sock: Self::Sock,
    token: u64,
  ) -> IdleParkResult<Self::Sock, Self::IdleSock> {
    let ep_id = sock.into_parked();
    set.parked.push(ParkedEp { ep_id, token });
    Ok(MockIdleSock { ep_id, token })
  }

  fn idle_unpark(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) -> IoResult<Self::Sock> {
    let _ = set.take(idle.token);
    let owner = set.owner.upgrade().ok_or_else(IoError::closed)?;
    Ok(MockSock::new(idle.ep_id, owner))
  }

  fn idle_close(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) {
    if set.take(idle.token).is_some()
      && let Some(owner) = set.owner.upgrade()
    {
      owner.borrow_mut().close_ep(idle.ep_id);
    }
  }

  async fn idle_wait<'a>(
    &'a self,
    set: &'a mut Self::IdleSet,
    out: &'a mut [IdleEvent],
  ) -> IoResult<usize> {
    if out.is_empty() || set.parked.is_empty() {
      return Ok(0);
    }
    poll_fn(|cx| {
      let mut inner = self.inner.borrow_mut();
      let mut cnt = 0usize;
      for ep in &set.parked {
        if cnt >= out.len() {
          break;
        }
        if let Some((true, hup)) = inner.net.idle_state(ep.ep_id) {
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
