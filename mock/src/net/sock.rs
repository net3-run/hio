//! Socket handles and the cross-thread endpoint release queue.

use std::{
  cell::RefCell,
  fmt::{Debug, Formatter, Result as FmtResult},
  marker::PhantomData,
  rc::Rc,
  sync::Arc,
  thread::{self, ThreadId},
};

use hio_queue::{MpscSeg, RawQueue};
use hio_trait::{AsKtlsFd, Domain, SockCfg, SockType};

use crate::driver::{MockInner, wake_all};

/// Endpoints released by unbound handles dropped on any thread.
///
/// A handle may move to another thread before it is adopted, so the queue is
/// shared rather than thread-local: `Drop` only appends a bare endpoint id and
/// the owning driver reclaims it on its next loop step. This alias is the one
/// core-crossing type of the mock, so the workspace-wide ban on `Arc` is
/// lifted for it alone: the lock-free `MpscSeg` from `hio_queue` carries the
/// endpoint ids a `Send` unbound handle released on a foreign thread back to
/// the owning loop, with no lock and no allocation until the first push.
#[expect(
  clippy::disallowed_types,
  reason = "the Send unbound handle must queue its endpoint id for the owning thread"
)]
pub(crate) type ReleaseQueue = Arc<MpscSeg<u64>>;

/// Creates the release queue of one driver.
#[expect(
  clippy::disallowed_types,
  reason = "the Send unbound handle must queue its endpoint id for the owning thread"
)]
pub(crate) fn new_release_queue() -> ReleaseQueue {
  Arc::new(MpscSeg::new())
}

/// Records an accepted handle dropped before adoption.
fn note_release(queue: &ReleaseQueue, ep_id: u64) {
  queue.push(ep_id);
}

/// Takes every endpoint reported since the previous drain.
pub(crate) fn drain_released(queue: &ReleaseQueue) -> Vec<u64> {
  let mut ep_li = Vec::new();
  while let Some(ep_id) = queue.try_pop() {
    ep_li.push(ep_id);
  }
  ep_li
}

/// Handle opened by a driver but not yet registered on a loop.
#[derive(Debug)]
pub struct MockUnboundSock {
  pub(crate) driver_id: u64,
  pub(crate) ep_id: Option<u64>,
  pub(crate) domain: Domain,
  pub(crate) ty: SockType,
  pub(crate) cfg: SockCfg,
  pub(crate) owner_tid: ThreadId,
  pub(crate) adopted: bool,
  /// Endpoint release queue of the owning driver, shared across threads.
  release: ReleaseQueue,
}

impl MockUnboundSock {
  /// Builds a handle for a socket that no loop owns yet.
  pub(crate) fn local(
    driver_id: u64,
    domain: Domain,
    ty: SockType,
    cfg: SockCfg,
    release: ReleaseQueue,
  ) -> Self {
    Self {
      driver_id,
      ep_id: None,
      domain,
      ty,
      cfg,
      owner_tid: thread::current().id(),
      adopted: false,
      release,
    }
  }

  /// Builds a handle around an accepted endpoint of this driver.
  pub(crate) fn accepted(
    driver_id: u64,
    ep_id: u64,
    domain: Domain,
    ty: SockType,
    cfg: SockCfg,
    release: ReleaseQueue,
  ) -> Self {
    Self {
      driver_id,
      ep_id: Some(ep_id),
      domain,
      ty,
      cfg,
      owner_tid: thread::current().id(),
      adopted: false,
      release,
    }
  }
}

impl Drop for MockUnboundSock {
  fn drop(&mut self) {
    if self.adopted {
      return;
    }
    let Some(ep_id) = self.ep_id else {
      return;
    };
    // Linear ownership crosses threads: an accepted handle dropped anywhere must
    // still release its endpoint, so the id is queued unconditionally and the
    // owning driver reclaims it on the next step.
    note_release(&self.release, ep_id);
  }
}

/// Socket handle registered on one driver.
///
/// The handle keeps the driver state alive, so dropping it releases the endpoint
/// even when no executor runs the close future, matching the platform backends
/// whose handle closes its descriptor on drop.
pub struct MockSock {
  pub(crate) ep_id: u64,
  /// State of the driver that owns the endpoint.
  owner: Rc<RefCell<MockInner>>,
  /// Set when the endpoint moves into an idle batch watch instead of closing.
  parked: bool,
  _not_send: PhantomData<*mut ()>,
}

impl MockSock {
  #[inline]
  pub(crate) fn new(ep_id: u64, owner: Rc<RefCell<MockInner>>) -> Self {
    Self {
      ep_id,
      owner,
      parked: false,
      _not_send: PhantomData,
    }
  }

  /// Whether this handle was created by `inner`.
  #[inline]
  pub(crate) fn belongs_to(&self, inner: &Rc<RefCell<MockInner>>) -> bool {
    Rc::ptr_eq(&self.owner, inner)
  }

  /// Hands the endpoint id to an idle batch watch without closing it.
  ///
  /// The handle's driver reference is released as usual, but the endpoint stays
  /// registered until the watch unparks or closes it.
  #[inline]
  pub(crate) fn into_parked(mut self) -> u64 {
    self.parked = true;
    self.ep_id
  }
}

impl Drop for MockSock {
  fn drop(&mut self) {
    if self.parked {
      return;
    }
    let waker_li = {
      let mut inner = self.owner.borrow_mut();
      inner.close_ep(self.ep_id);
      inner.take_read_waker_li()
    };
    wake_all(waker_li);
  }
}

/// The fabric lives in memory, so it never carries a kernel TLS offload.
impl AsKtlsFd for MockSock {}

impl Debug for MockSock {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("MockSock")
      .field("ep_id", &self.ep_id)
      .finish()
  }
}
