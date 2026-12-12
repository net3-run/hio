//! Pending-registration marking assertions of the socket layer.
//!
//! The staged-registration helper is private to the event loop, so the tests
//! compile only through the `#[path]` include of `src/net.rs` and keep their
//! private access.

use std::rc::Rc;

use hio_reactor::SockReady;
use hio_slab::ReadyKey;
use hio_trait::{Domain, DriverCfg, SockType};

use crate::kqueue::{MacDriver, PendingReg};

/// Readiness state a pending registration marks.
fn sock_ready() -> Rc<SockReady> {
  Rc::new(SockReady::detached(Domain::V4, SockType::Stream))
}

/// One pending registration whose last staged change sits at `end_idx`.
fn pending_reg(ready: &Rc<SockReady>, end_idx: usize) -> PendingReg {
  PendingReg {
    key: ReadyKey::new(0, 1),
    ready: Rc::clone(ready),
    end_idx,
  }
}

/// Registration is complete once the single staged change reaches the kernel.
#[test]
fn mark_registered_needs_the_staged_change() {
  let ready = sock_ready();
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  driver.inner().borrow_mut().pending_reg_li = vec![pending_reg(&ready, 1)];
  driver.inner().borrow_mut().mark_pending_prefix(0);
  assert!(
    !ready.registered(),
    "an empty submitted prefix consumes nothing"
  );
  driver.inner().borrow_mut().mark_pending_prefix(1);
  assert!(
    ready.registered(),
    "the consumed change marks the socket registered"
  );
  assert!(
    driver.inner().borrow().pending_reg_li.is_empty(),
    "a consumed change leaves the pending list"
  );
}

/// A consumed prefix leaves the sockets of the unconsumed suffix pending.
#[test]
fn mark_registered_keeps_the_unconsumed_suffix() {
  let first = sock_ready();
  let second = sock_ready();
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  driver.inner().borrow_mut().pending_reg_li =
    vec![pending_reg(&first, 1), pending_reg(&second, 2)];
  driver.inner().borrow_mut().mark_pending_prefix(1);
  assert!(first.registered(), "the consumed change marks its socket");
  assert!(
    !second.registered(),
    "a change past the submitted prefix stays unregistered"
  );
  {
    let inner = driver.inner().borrow();
    assert_eq!(inner.pending_reg_li.len(), 1);
    assert_eq!(
      inner.pending_reg_li[0].end_idx, 1,
      "the remaining change is renumbered against the new front"
    );
  }
  driver.inner().borrow_mut().mark_pending_prefix(1);
  assert!(
    second.registered(),
    "the remaining change marks its socket once consumed"
  );
  assert!(driver.inner().borrow().pending_reg_li.is_empty());
}
