//! Integer exponentially weighted moving average of a live resource count.
//!
//! [`PagedSlab`](https://docs.rs/hio_slab) and the hio buffer pool both size
//! their reclaim target from the recent high-water mark of live pages or
//! blocks. They share this helper so the smoothing, the peak reset and the
//! reclaim threshold stay identical and allocation free.

/// Default slow window: one second in nanoseconds.
const DEFAULT_WINDOW_NS: u64 = 1_000_000_000;

/// Integer EWMA high-water helper with an explicit observation window.
///
/// A sample taken at least `window_ns` after the previous one halves the old
/// estimate, while a sample inside the window keeps three quarters of it. The
/// target adds a quarter of the smoothed peak as headroom, so a burst is served
/// from already mapped memory before a new mapping is requested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EwmaWatermark {
  /// Smoothed live count.
  ewma: usize,
  /// Largest live count seen since the previous observation.
  peak: usize,
  /// Timestamp of the previous observation, zero before the first one.
  last_ns: u64,
  /// Minimum elapsed time that switches to the slow smoothing step.
  window_ns: u64,
}

impl EwmaWatermark {
  /// Creates an empty estimate with a one-second slow window.
  #[inline]
  pub const fn new() -> Self {
    Self::with_window(DEFAULT_WINDOW_NS)
  }

  /// Creates an empty estimate with an explicit slow window in nanoseconds.
  #[inline]
  pub const fn with_window(window_ns: u64) -> Self {
    Self {
      ewma: 0,
      peak: 0,
      last_ns: 0,
      window_ns,
    }
  }

  /// Records a live count observed between ticks.
  ///
  /// Keeping the transient high-water mark means a burst that peaks and drains
  /// between two observations still raises the next target.
  #[inline]
  pub fn note(&mut self, live: usize) {
    self.peak = self.peak.max(live);
  }

  /// Folds `live` into the estimate and returns the current target.
  ///
  /// `now_ns` is a monotonic nanosecond reading; only its difference from the
  /// previous call matters, so the origin is irrelevant.
  #[inline]
  pub fn observe(&mut self, live: usize, now_ns: u64) -> usize {
    let sample = self.peak.max(live);
    self.peak = live;
    if self.last_ns != 0 && now_ns.saturating_sub(self.last_ns) >= self.window_ns {
      self.ewma = (self.ewma + sample) / 2;
    } else {
      self.ewma = (self.ewma * 3 + sample) / 4;
    }
    self.last_ns = now_ns;
    self.target(live)
  }

  /// Target derived from the current estimate with `live` as the floor.
  #[inline]
  pub fn target(&self, live: usize) -> usize {
    self.ewma.max(live) + (self.ewma >> 2)
  }

  /// Current smoothed estimate.
  #[inline]
  pub const fn ewma(&self) -> usize {
    self.ewma
  }

  /// Largest live count seen since the previous observation.
  #[inline]
  pub const fn peak(&self) -> usize {
    self.peak
  }

  /// Timestamp of the previous observation.
  #[inline]
  pub const fn last_ns(&self) -> u64 {
    self.last_ns
  }

  /// Drops the estimate, keeping the configured window.
  #[inline]
  pub fn reset(&mut self) {
    self.ewma = 0;
    self.peak = 0;
    self.last_ns = 0;
  }
}

impl Default for EwmaWatermark {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}
