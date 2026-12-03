//! Deterministic idle batch watch of the chaos `MockDriver`.
//!
//! Each parked socket keeps its [`MockSock`] inside a [`PagedGenSlab`], so
//! unparking or closing leaves zero leftover endpoint references and waits scan
//! only the parked entries using [`MockDriver::sock_idle_state`].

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
  /// Reclaimable table of parked mock sockets in insertion order.
  slab: PagedGenSlab<ParkedMock>,
  /// Tracked live keys for deterministic scan order during `idle_wait`.
  key_li: Vec<SlabKey>,
}

impl IdlePollDriver for MockDriver {
  type IdleSet = MockIdleSet;
  type IdleSock = MockIdleSock;

  fn idle_set_new(&self) -> IoResult<Self::IdleSet> {
    Ok(MockIdleSet {
      slab: PagedGenSlab::new(),
      key_li: Vec::new(),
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
    set.key_li.push(key);
    Ok(MockIdleSock { key })
  }

  fn idle_unpark(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) -> IoResult<Self::Sock> {
    if let Some(pos) = set.key_li.iter().position(|key| *key == idle.key) {
      set.key_li.swap_remove(pos);
    }
    let Some(parked) = set.slab.remove(idle.key) else {
      return Err(IoError::closed());
    };
    Ok(parked.sock)
  }

  fn idle_close(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) {
    if let Some(pos) = set.key_li.iter().position(|key| *key == idle.key) {
      set.key_li.swap_remove(pos);
    }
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
      for &key in &set.key_li {
        if cnt >= out.len() {
          break;
        }
        let Some(entry) = set.slab.get_mut(key) else {
          continue;
        };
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
