use core::task::Waker;

use super::*;

/// A blocking registration must clear the async wake token, otherwise the
/// lockless `fast == SW_FUTEX` path stays off for the rest of the channel.
#[test]
fn blocking_registration_clears_stale_async_token() {
  let reg = SingleWait::new();
  // SAFETY: `BlockNode` stays on this stack frame until the test returns.
  unsafe {
    assert!(reg.reg_async(&(), Waker::noop()));
    assert!(reg.wake_one().is_some());
    let _ = reg.cancel_async(&());
    let block = BlockNode::new();
    assert!(reg.reg_blocking(&block));
    assert_eq!(
      reg.inner.state.st.load(Ordering::Acquire),
      SW_FUTEX,
      "the stale SW_WOKEN_BIT must not survive a blocking registration"
    );
    assert_eq!(reg.wake_one(), Some(false));
    assert_eq!(reg.inner.state.st.load(Ordering::Acquire), SW_EMPTY);
  }
}
