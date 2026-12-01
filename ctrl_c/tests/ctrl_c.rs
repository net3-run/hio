use hio::Runtime;
use hio_ctrl_c::CtrlC;

/// Clones must observe the same latch, so another core or a render loop sees a
/// signal handled on the runtime thread.
#[test]
fn clones_share_the_latch() {
  let sig = CtrlC::new();
  assert!(!sig.hit());
  let other = sig.clone();
  other.set();
  assert!(sig.hit());
  assert!(sig.flag().hit());
}

/// Outside a hio runtime no handler can be armed; the OS default termination
/// must stay in effect.
#[test]
fn watch_without_runtime_is_off() {
  assert!(!CtrlC::new().watch());
  assert!(!CtrlC::new().watch_shutdown());
  assert!(!hio_ctrl_c::watch_with(|| {}));
  assert!(!hio_ctrl_c::watch_shutdown_with(|| {}));
}

/// Inside a runtime both entry points arm without reporting an interrupt.
#[test]
fn watch_arms_inside_runtime() {
  let rt = Runtime::new().expect("hio runtime");
  rt.block_on(async {
    let sig = CtrlC::new();
    assert!(sig.watch());
    assert!(sig.watch_shutdown());
    assert!(!sig.hit());
  });
}
