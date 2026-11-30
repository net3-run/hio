//! In-crate assertion of the wake handle.
//!
//! `WakeInner` is private, so the thread bounds of the shared wake state are
//! pinned from inside the crate.

use super::*;

fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn wake_handle_send_sync() {
  assert_send_sync::<WakeInner>();
  assert_send_sync::<WinWake>();
}
