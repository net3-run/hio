//! Low-level idle batch poller contract of the chaos `MockDriver`.
//!
//! The generic state machine lives in `hio_slab`; this backend only tracks the
//! armed `(endpoint, key)` pairs and reports fabric readiness.

use std::rc::Rc;

use hio_trait::{Domain, ErrorKind, IDLE_DRAIN_CAP, IdlePoll, IoError, IoResult};
use ihash::HashMap;

use crate::{MockDriver, MockSock};

/// Armed `(endpoint, caller key)` pairs of one private mock poller.
#[derive(Default)]
pub struct MockPoll {
  /// Armed endpoints and their caller keys.
  armed: HashMap<u64, u64>,
}

impl IdlePoll for MockDriver {
  type PollState = MockPoll;
  type Parked = MockSock;

  /// A mock interest is removed from the armed set when it is dispatched.
  const AUTO_DEL_ON_FIRE: bool = true;

  fn idle_poll_new(&self) -> IoResult<(Self::Sock, Self::PollState)> {
    let owner = Rc::clone(&self.inner);
    let ep_id = owner.borrow_mut().net.open_poll_ep();
    Ok((MockSock::new(ep_id, owner), MockPoll::default()))
  }

  #[inline]
  fn idle_sock_domain(&self, sock: &Self::Sock) -> Domain {
    self.inner.borrow().net.ep_domain(sock.ep_id)
  }

  #[inline]
  fn idle_detach(&self, sock: Self::Sock) -> Result<Self::Parked, (Self::Sock, IoError)> {
    Ok(sock)
  }

  #[inline]
  fn idle_attach(&self, parked: Self::Parked, _domain: Domain) -> IoResult<Self::Sock> {
    Ok(parked)
  }

  fn idle_watch(
    &self,
    _poll: &Self::Sock,
    state: &mut Self::PollState,
    sock: &Self::Sock,
    key: u64,
  ) -> IoResult<()> {
    if self.inner.borrow().net.idle_state(sock.ep_id).is_none() {
      return Err(IoError::closed());
    }
    state.armed.insert(sock.ep_id, key);
    Ok(())
  }

  fn idle_unwatch_sock(&self, _poll: &Self::Sock, state: &mut Self::PollState, sock: &Self::Sock) {
    state.armed.remove(&sock.ep_id);
  }

  fn idle_rewatch(
    &self,
    _poll: &Self::Sock,
    state: &mut Self::PollState,
    parked: &Self::Parked,
    key: u64,
  ) -> IoResult<bool> {
    state.armed.insert(parked.ep_id, key);
    Ok(false)
  }

  #[inline]
  fn idle_cancel_queued(&self, _state: &mut Self::PollState, _parked: &Self::Parked) -> bool {
    false
  }

  fn idle_unwatch(&self, _poll: &Self::Sock, state: &mut Self::PollState, parked: &Self::Parked) {
    state.armed.remove(&parked.ep_id);
  }

  fn idle_drain(
    &self,
    _poll: &Self::Sock,
    state: &mut Self::PollState,
    max_cnt: usize,
    mut on_event: impl FnMut(u64, bool),
  ) -> IoResult<usize> {
    let max_cnt = max_cnt.min(IDLE_DRAIN_CAP);
    let mut cnt = 0usize;
    let inner = self.inner.borrow();
    state.armed.retain(|&ep_id, &mut key| {
      if cnt >= max_cnt {
        return true;
      }
      match inner.net.idle_state(ep_id) {
        Some((true, hup)) => {
          on_event(key, hup);
          cnt += 1;
          false
        }
        Some(_) => true,
        // A closed endpoint is dropped silently; the caller's close path owns it.
        None => false,
      }
    });
    Ok(cnt)
  }

  #[inline]
  fn idle_release(&self, state: &mut Self::PollState) {
    state.armed.shrink_to_fit();
  }

  #[inline]
  fn idle_now_ns(&self) -> u64 {
    self.now_ns()
  }

  #[inline]
  fn idle_clear_read_ready(&self, poll: &Self::Sock) -> bool {
    self.inner.borrow_mut().net.poll_clear(poll.ep_id)
  }

  fn idle_recv(&self, parked: &mut Self::Parked, buf: &mut [u8]) -> IoResult<usize> {
    let mut inner = self.inner.borrow_mut();
    // An empty ring must report `WouldBlock`, while a closed read side must
    // report EOF (`Ok(0)`); `read_ready` already distinguishes the two.
    if !inner.net.read_ready(parked.ep_id) {
      return Err(IoError::new(ErrorKind::WouldBlock));
    }
    inner.net.read_stream(parked.ep_id, buf)
  }

  fn idle_send(&self, parked: &Self::Parked, buf: &[u8]) -> IoResult<usize> {
    self.inner.borrow_mut().net.write_stream(parked.ep_id, buf)
  }
}

hio_slab::impl_idle_poll_driver!(MockDriver);
