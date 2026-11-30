//! In-crate assertion of the operation pool.
//!
//! `OpPool` and `OpCell` are crate-private, so the stable-address contract of
//! a lent cell is pinned from inside the crate.

use std::{cell::RefCell, rc::Rc};

use super::*;

thread_local! {
  /// Pool the tests lend cells from.
  static POOL: Rc<RefCell<OpPool<u64>>> = Rc::new(RefCell::new(OpPool::new()));
}

#[test]
fn cells_are_reused_at_a_stable_address() {
  let addr = {
    let guard = OpPool::lend(&POOL, 7u64);
    assert_eq!(guard.get(), &7);
    guard.ptr()
  };
  // The released cell is the first one handed out again, at the same address.
  let guard = OpPool::lend(&POOL, 9u64);
  assert_eq!(guard.ptr(), addr, "a released cell is lent out again");
  assert_eq!(guard.get(), &9, "the released cell holds the new value");
}
