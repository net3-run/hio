//! Pending-registration marking assertions of the socket layer.
//!
//! The staged-pair helper is private to the event loop, so the tests compile
//! only through the `#[path]` include of `src/net.rs` and keep their private
//! access.

use std::rc::Rc;

use hio_reactor::SockReady;
use hio_slab::ReadyKey;
use hio_trait::{Domain, SockType};

use crate::kqueue::{PendingReg, mark_pending_prefix};

/// Readiness state a pending registration marks.
fn sock_ready() -> Rc<SockReady> {
  Rc::new(SockReady::detached(Domain::V4, SockType::Stream))
}

/// One pending registration whose write filter sits at `end_idx`.
fn pending_reg(ready: &Rc<SockReady>, end_idx: usize) -> PendingReg {
  PendingReg {
    key: ReadyKey::new(0, 1),
    ready: Rc::clone(ready),
    end_idx,
  }
}

#[test]
fn mark_registered_needs_read_and_write_filter() {
  let ready = sock_ready();
  // The write filter of the pair is the second staged change.
  let mut pending_li = vec![pending_reg(&ready, 1)];
  mark_pending_prefix(&mut pending_li, 0);
  assert!(
    !ready.registered(),
    "an empty submitted prefix consumes nothing"
  );
  // A prefix that ends between the two filters leaves the socket unregistered.
  mark_pending_prefix(&mut pending_li, 1);
  assert!(
    !ready.registered(),
    "a submitted prefix ending between the filters must not count as registered"
  );
  // The consumed pair leaves the pending list and marks the socket directly.
  mark_pending_prefix(&mut pending_li, 2);
  assert!(
    ready.registered(),
    "a consumed pair must mark the socket registered"
  );
  assert!(
    pending_li.is_empty(),
    "a consumed pair leaves the pending list"
  );
}

#[test]
fn mark_registered_keeps_the_unconsumed_suffix() {
  let first = sock_ready();
  let second = sock_ready();
  let mut pending_li = vec![pending_reg(&first, 1), pending_reg(&second, 3)];
  mark_pending_prefix(&mut pending_li, 2);
  assert!(first.registered(), "the consumed pair marks its socket");
  assert!(
    !second.registered(),
    "a pair past the submitted prefix stays unregistered"
  );
  assert_eq!(
    pending_li.len(),
    1,
    "only the consumed pair leaves the list"
  );
  assert_eq!(
    pending_li[0].end_idx, 1,
    "the remaining pair is renumbered against the new front"
  );
  // Two more changes were staged for the remaining pair; the second one
  // completes it.
  mark_pending_prefix(&mut pending_li, 2);
  assert!(
    second.registered(),
    "the remaining pair marks its socket once consumed"
  );
  assert!(pending_li.is_empty());
}
