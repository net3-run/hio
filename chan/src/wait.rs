//! Wait registries: stack-pinned async and blocking nodes, plus inline `SingleWait`.

use core::{
  cell::Cell,
  sync::atomic::{AtomicU64, Ordering},
};
use std::thread_local;

pub use crate::wait_multi::MultiWait;

mod link;
mod node;
mod reg;
mod single;

pub(crate) use link::{Link, LinkList};
pub use node::{BlockNode, WaitNode};
pub(crate) use node::{WaitHandle, node_waker, replace_wait_handle};
pub use reg::WaitReg;
pub use single::{DummyWait, SingleWait};
#[cfg(test)]
use single::{SW_EMPTY, SW_FUTEX};

pub(crate) const NODE_INIT: u8 = 0;
pub(crate) const NODE_WAIT: u8 = 1;
pub(crate) const NODE_WOKEN: u8 = 2;
pub(crate) const NODE_CLOSED: u8 = 3;

/// Process-unique non-zero thread identifier cached in TLS for same-core wake detection.
#[inline]
pub(crate) fn current_tid() -> u64 {
  static NEXT_TID: AtomicU64 = AtomicU64::new(1);
  thread_local! {
    static LOCAL_TID: Cell<u64> = const { Cell::new(0) };
  }
  LOCAL_TID.with(|cell| {
    let tid = cell.get();
    if tid != 0 {
      return tid;
    }
    let next = NEXT_TID.fetch_add(1, Ordering::Relaxed);
    cell.set(next);
    next
  })
}

#[cfg(test)]
mod test {
  use core::task::Waker;

  use super::*;

  /// A blocking registration must clear the async wake token, otherwise the
  /// lockless `fast == SW_FUTEX` path stays off for the rest of the channel.
  #[test]
  fn blocking_registration_clears_stale_async_token() {
    let reg = SingleWait::new();
    let wait = WaitNode::new_async();
    // SAFETY: both nodes live on this stack frame until the test returns.
    unsafe {
      assert!(reg.reg_async(&wait, Waker::noop()));
      assert!(reg.wake_one().is_some());
      let _ = reg.cancel_async(&wait);
      let block = BlockNode::new();
      assert!(reg.reg_blocking(&block));
      assert_eq!(
        reg.state.st.load(Ordering::Acquire),
        SW_FUTEX,
        "the stale SW_WOKEN_BIT must not survive a blocking registration"
      );
      assert_eq!(reg.wake_one(), Some(false));
      assert_eq!(reg.state.st.load(Ordering::Acquire), SW_EMPTY);
    }
  }
}
