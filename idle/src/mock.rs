//! Deterministic idle batch watch of the chaos `MockDriver`.

use std::{future::poll_fn, task::Poll};

use hio_mock::{MockDriver, MockSock};
use hio_slab::PagedGenSlab;
use hio_trait::{ErrorKind, IoError, IoResult};

use crate::{IdleEvent, IdleKey, IdleParkResult, IdlePollDriver};

/// One parked endpoint inside [`MockIdleSet`].
struct ParkedMock<T> {
  /// Owned mock socket kept alive while parked.
  sock: MockSock,
  /// One-shot readiness guard reset via [`IdlePollDriver::idle_rearm`].
  armed: bool,
  /// Caller-supplied inline metadata.
  user: T,
}

/// Batch watch state of one mock loop.
pub struct MockIdleSet<T = ()> {
  /// Reclaimable table of parked mock sockets and inline metadata.
  slab: PagedGenSlab<ParkedMock<T>>,
}

impl IdlePollDriver for MockDriver {
  type IdleSet<T> = MockIdleSet<T>;

  fn idle_set_new<T>(&self) -> IoResult<Self::IdleSet<T>> {
    Ok(MockIdleSet {
      slab: PagedGenSlab::new(),
    })
  }

  #[inline]
  fn idle_len<T>(set: &Self::IdleSet<T>) -> usize {
    set.slab.len()
  }

  #[inline]
  fn idle_page_cnt<T>(set: &Self::IdleSet<T>) -> usize {
    set.slab.page_cnt()
  }

  fn idle_park<T>(
    &self,
    set: &mut Self::IdleSet<T>,
    sock: Self::Sock,
    meta: T,
  ) -> IdleParkResult<(Self::Sock, T)> {
    match self.sock_idle_state(&sock) {
      Ok(Some(_)) => {}
      Ok(None) => return Err(((sock, meta), IoError::closed())),
      Err(err) => return Err(((sock, meta), err)),
    }
    let key = set.slab.insert(ParkedMock {
      sock,
      armed: true,
      user: meta,
    });
    Ok(IdleKey(key))
  }

  #[inline]
  fn idle_get<T>(set: &Self::IdleSet<T>, key: IdleKey) -> Option<&T> {
    set.slab.get(key.0).map(|entry| &entry.user)
  }

  #[inline]
  fn idle_get_mut<T>(set: &mut Self::IdleSet<T>, key: IdleKey) -> Option<&mut T> {
    set.slab.get_mut(key.0).map(|entry| &mut entry.user)
  }

  #[inline]
  fn idle_try_recv<T>(
    &self,
    set: &mut Self::IdleSet<T>,
    key: IdleKey,
    _buf: &mut [u8],
  ) -> IoResult<usize> {
    if set.slab.get(key.0).is_none() {
      return Err(IoError::closed());
    }
    // The mock fabric executes I/O only through futures; returning `WouldBlock`
    // exercises callers' unpark fallback cleanly.
    Err(IoError::new(ErrorKind::WouldBlock))
  }

  #[inline]
  fn idle_try_send<T>(
    &self,
    set: &mut Self::IdleSet<T>,
    key: IdleKey,
    _buf: &[u8],
  ) -> IoResult<usize> {
    if set.slab.get(key.0).is_none() {
      return Err(IoError::closed());
    }
    Err(IoError::new(ErrorKind::WouldBlock))
  }

  fn idle_rearm<T>(&self, set: &mut Self::IdleSet<T>, key: IdleKey) -> IoResult<()> {
    let Some(entry) = set.slab.get_mut(key.0) else {
      return Err(IoError::closed());
    };
    entry.armed = true;
    Ok(())
  }

  fn idle_unpark<T>(&self, set: &mut Self::IdleSet<T>, key: IdleKey) -> IoResult<(Self::Sock, T)> {
    let Some(parked) = set.slab.remove(key.0) else {
      return Err(IoError::closed());
    };
    Ok((parked.sock, parked.user))
  }

  #[inline]
  fn idle_close<T>(&self, set: &mut Self::IdleSet<T>, key: IdleKey) -> Option<T> {
    set.slab.remove(key.0).map(|parked| parked.user)
  }

  #[inline]
  fn idle_reclaim<T>(&self, set: &mut Self::IdleSet<T>) -> usize {
    set.slab.reclaim_idle()
  }

  async fn idle_wait<'a, T>(
    &'a self,
    set: &'a mut Self::IdleSet<T>,
    out: &'a mut [IdleEvent],
  ) -> IoResult<usize> {
    if out.is_empty() {
      return Ok(0);
    }
    poll_fn(|cx| {
      let mut cnt = 0usize;
      for (key, entry) in set.slab.iter_mut() {
        if cnt >= out.len() {
          break;
        }
        if !entry.armed {
          continue;
        }
        if let Ok(Some((true, hup))) = self.sock_idle_state(&entry.sock) {
          entry.armed = false;
          out[cnt] = IdleEvent {
            key: IdleKey(key),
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
