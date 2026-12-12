//! Driving fixtures shared by the `hio_fs` integration tests.
//!
//! The mock half polls a future between simulated backend turns; the
//! operating-system half polls it between real backend turns bounded by a
//! wall-clock deadline. The mock loop is the shared `block_on_steps` fixture
//! with `driver.tick()` as the step; the wall-clock loop stays here because its
//! deadline is local.

use std::future::Future;
#[cfg(all(
  not(miri),
  any(target_os = "macos", target_os = "linux", target_os = "windows")
))]
use std::{
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
  time::{Duration, Instant},
};

use hio_mock::MockDriver;
#[cfg(all(
  not(miri),
  any(target_os = "macos", target_os = "linux", target_os = "windows")
))]
use hio_trait::IoDriver;

/// Wall-clock bound of one asynchronous operation.
#[cfg(all(
  not(miri),
  any(target_os = "macos", target_os = "linux", target_os = "windows")
))]
pub const OP_TIMEOUT: Duration = Duration::from_secs(10);

/// Wait slice between two pending polls.
#[cfg(all(
  not(miri),
  any(target_os = "macos", target_os = "linux", target_os = "windows")
))]
pub const WAIT_SLICE: Duration = Duration::from_millis(20);

/// Drives `fut` to completion by polling it between mock loop steps.
pub fn block_on_mock<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  hio_test_support::block_on_steps(fut, || {
    let _ = driver.tick();
  })
}

/// Drives `fut` to completion on `driver`, parking between polls.
#[cfg(all(
  not(miri),
  any(target_os = "macos", target_os = "linux", target_os = "windows")
))]
pub fn block_on_os<D: IoDriver, F: Future>(driver: &Rc<D>, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  let deadline = Instant::now() + OP_TIMEOUT;
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    assert!(Instant::now() < deadline, "operation exceeded the deadline");
    driver
      .submit_wait(Some(WAIT_SLICE))
      .expect("drive the loop");
  }
}
