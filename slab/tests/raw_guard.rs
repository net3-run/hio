//! Raw restore guard: disarm hands the token back, drop restores it exactly once.

use core::cell::Cell;

use hio_slab::RawGuard;

#[test]
fn disarm_returns_the_token_without_restoring() {
  let restored = Cell::new(0usize);
  let guard = RawGuard::new(7usize, |raw| {
    restored.set(restored.get() + 1);
    assert_eq!(raw, 7, "the restore callback sees the held token");
  });
  assert_eq!(*guard.raw(), 7);
  let raw = guard.disarm();
  assert_eq!(raw, 7);
  assert_eq!(
    restored.get(),
    0,
    "a disarmed guard must not run its restore callback"
  );
}

#[test]
fn drop_restores_the_token_once() {
  let restored = Cell::new(0usize);
  {
    let mut guard = RawGuard::new(String::from("token"), |raw| {
      restored.set(restored.get() + 1);
      assert_eq!(raw, "token!");
    });
    guard.raw_mut().push('!');
  }
  assert_eq!(
    restored.get(),
    1,
    "a dropped guard restores its token exactly once"
  );
}
