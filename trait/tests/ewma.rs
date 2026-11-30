//! Integer EWMA water mark: peak capture, smoothing and reclaim target.

use hio_trait::{AuxDrain, EwmaWatermark};

#[test]
fn observe_captures_a_burst_peak_between_ticks() {
  let mut mark = EwmaWatermark::new();
  mark.note(20);
  // The drain before the tick must not hide the peak.
  let target = mark.observe(2, 10);
  assert_eq!(mark.peak(), 2, "the peak resets to the observed live count");
  assert_eq!(mark.ewma(), 5);
  assert_eq!(target, 6);
}

#[test]
fn slow_window_halves_the_estimate() {
  let mut mark = EwmaWatermark::with_window(10);
  mark.observe(100, 1);
  assert_eq!(mark.ewma(), 25);
  // A sample at least one window later halves the old estimate before folding.
  mark.observe(100, 11);
  assert_eq!(mark.ewma(), 62);
  assert_eq!(mark.target(100), 115);
}

struct OnlyDrain(usize);

impl AuxDrain for OnlyDrain {
  fn drain(&self) -> usize {
    self.0
  }
}

#[test]
fn aux_drain_release_defaults_to_a_noop() {
  let hook = OnlyDrain(3);
  assert_eq!(hook.drain(), 3);
  hook.release();
}
