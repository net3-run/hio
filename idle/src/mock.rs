//! Deterministic idle batch watch of the chaos `MockDriver`.
//!
//! Each parked socket keeps its [`MockSock`] inside a [`PagedGenSlab`], so
//! unparking or closing leaves zero leftover endpoint references and waits scan
//! only live parked entries using [`MockDriver::sock_idle_state`].

use std::{future::poll_fn, task::Poll};

use hio_mock::{MockDriver, MockSock};
use hio_slab::{PagedGenSlab, SlabKey};
use hio_trait::{IoError, IoResult};

use crate::{IdleEvent, IdleParkResult, IdlePollDriver};

/// One parked endpoint inside [`MockIdleSet`].
struct ParkedMock {
  /// Owned mock socket kept alive while parked.
  sock: MockSock,
  /// Caller token reported alongside readiness events.
  token: u64,
  /// One-shot readiness guard reset when re-parked via unpark + park.
  armed: bool,
}

/// Handle naming one parked connection inside [`MockIdleSet`].
pub struct MockIdleSock {
  /// Generation-checked slot key inside `MockIdleSet`.
  key: SlabKey,
}

/// Batch watch state of one mock loop.
pub struct MockIdleSet {
  /// Reclaimable table of parked mock sockets.
  slab: PagedGenSlab<ParkedMock>,
}

impl IdlePollDriver for MockDriver {
  type IdleSet = MockIdleSet;
  type IdleSock = MockIdleSock;

  fn idle_set_new(&self) -> IoResult<Self::IdleSet> {
    Ok(MockIdleSet {
      slab: PagedGenSlab::new(),
    })
  }

  fn idle_park(
    &self,
    set: &mut Self::IdleSet,
    sock: Self::Sock,
    token: u64,
  ) -> IdleParkResult<Self::Sock, Self::IdleSock> {
    match self.sock_idle_state(&sock) {
      Ok(Some(_)) => {}
      Ok(None) => return Err((sock, IoError::closed())),
      Err(err) => return Err((sock, err)),
    }
    let key = set.slab.insert(ParkedMock {
      sock,
      token,
      armed: true,
    });
    Ok(MockIdleSock { key })
  }

  fn idle_unpark(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) -> IoResult<Self::Sock> {
    set
      .slab
      .remove(idle.key)
      .map(|parked| parked.sock)
      .ok_or_else(IoError::closed)
  }

  fn idle_close(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) {
    let _ = set.slab.remove(idle.key);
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
      let mut cnt = 0usize;
      for (_, entry) in set.slab.iter_mut() {
        if cnt >= out.len() {
          break;
        }
        if !entry.armed {
          continue;
        }
        if let Ok(Some((true, hup))) = self.sock_idle_state(&entry.sock) {
          entry.armed = false;
          out[cnt] = IdleEvent {
            token: entry.token,
            hup,
          };
          cnt += 1;
        }
      }
      if cnt > 0 {
        Poll::Ready(Ok(cnt))
      } else {
        self.park_read_waker(cx.waker());
        Poll::Pending
      }
    })
    .await
  }
}
