//! Hybrid cache hints, write policies, NVMe admission pickers, and bandwidth throttling.

use core::cell::Cell;

use crate::key::{BlockKey, BlockKind};

/// Per-request caching priority hint aligned with `foyer` hints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CacheHint {
  /// Default caching behavior across both memory and NVMe tiers.
  #[default]
  Normal,
  /// Bypass cache insertion on miss (e.g. cold range scans) without polluting hot entries.
  LowBypass,
  /// High-priority metadata/index/filter block: promoted immediately in S3-FIFO and
  /// prioritized during NVMe admission.
  MetaHigh,
}

/// Strategy controlling when blocks loaded from `RangeLoader` reach NVMe `RegionCache`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WritePolicy {
  /// Queue entries evicted from `S3Fifo` onto the bounded async NVMe write queue (Foyer default).
  ///
  /// Avoids read-path NVMe write amplification and keeps sequential scans from thrashing flash.
  #[default]
  WriteOnEviction,
  /// Enqueue newly fetched blocks immediately onto the bounded async NVMe write queue
  /// without blocking the read path.
  WriteThrough,
}

/// Policy deciding whether a candidate block should be written to NVMe cache.
pub trait AdmissionPicker {
  /// Returns `true` when `key` of `byte_len` with `hint` should enter the NVMe write queue.
  fn admit(&self, key: BlockKey, byte_len: usize, hint: CacheHint) -> bool;
}

/// Admits every non-bypassed block to NVMe cache.
#[derive(Debug, Clone, Copy, Default)]
pub struct AlwaysAdmit;

impl AdmissionPicker for AlwaysAdmit {
  #[inline]
  fn admit(&self, _key: BlockKey, _byte_len: usize, hint: CacheHint) -> bool {
    hint != CacheHint::LowBypass
  }
}

/// Rejects every NVMe write (memory-only tier mode).
#[derive(Debug, Clone, Copy, Default)]
pub struct RejectAllAdmit;

impl AdmissionPicker for RejectAllAdmit {
  #[inline]
  fn admit(&self, _key: BlockKey, _byte_len: usize, _hint: CacheHint) -> bool {
    false
  }
}

/// Probabilistic NVMe admission picker that always admits metadata blocks.
///
/// `rate_bps` is expressed in basis points (`0..=10_000`), where `10_000` admits
/// 100% of blocks and `0` admits only `MetaHigh` / non-data metadata blocks.
#[derive(Debug, Clone, Copy)]
pub struct ProbabilisticAdmit {
  rate_bps: u32,
}

impl ProbabilisticAdmit {
  /// Basis points representing 100% admission.
  pub const FULL_BPS: u32 = 10_000;

  /// Creates a picker admitting `rate_bps / 10_000` of normal data blocks.
  #[inline]
  #[must_use]
  pub const fn new(rate_bps: u32) -> Self {
    Self {
      rate_bps: if rate_bps > Self::FULL_BPS {
        Self::FULL_BPS
      } else {
        rate_bps
      },
    }
  }

  /// Configured data admission rate in basis points.
  #[inline]
  #[must_use]
  pub const fn rate_bps(self) -> u32 {
    self.rate_bps
  }
}

impl AdmissionPicker for ProbabilisticAdmit {
  #[inline]
  fn admit(&self, key: BlockKey, _byte_len: usize, hint: CacheHint) -> bool {
    if hint == CacheHint::LowBypass {
      return false;
    }
    if hint == CacheHint::MetaHigh
      || matches!(
        key.block_kind,
        BlockKind::Meta | BlockKind::Index | BlockKind::Filter
      )
    {
      return true;
    }
    if self.rate_bps >= Self::FULL_BPS {
      return true;
    }
    if self.rate_bps == 0 {
      return false;
    }
    fastrand::u32(0..Self::FULL_BPS) < self.rate_bps
  }
}

/// Integer fixed-point token-bucket bandwidth throttle for NVMe cache writes.
///
/// A zero `bytes_per_sec` disables throttling cleanly without checking clocks.
#[derive(Debug)]
pub struct Throttle {
  bytes_per_sec: u64,
  burst_byte: u64,
  tokens: Cell<u64>,
  rem_scaled: Cell<u128>,
  last_ns: Cell<u64>,
}

impl Throttle {
  /// Creates an unlimited throttle.
  #[inline]
  #[must_use]
  pub const fn unlimited() -> Self {
    Self::new(0, 0)
  }

  /// Creates a throttle allowing `bytes_per_sec` sustained and `burst_byte` peak burst.
  #[inline]
  #[must_use]
  pub const fn new(bytes_per_sec: u64, burst_byte: u64) -> Self {
    let cap = if burst_byte == 0 {
      bytes_per_sec
    } else {
      burst_byte
    };
    Self {
      bytes_per_sec,
      burst_byte: cap,
      tokens: Cell::new(cap),
      rem_scaled: Cell::new(0),
      last_ns: Cell::new(0),
    }
  }

  /// Configured sustained write bandwidth limit (`0` = unlimited).
  #[inline]
  #[must_use]
  pub const fn bytes_per_sec(&self) -> u64 {
    self.bytes_per_sec
  }

  /// Attempts to consume `byte_len` tokens at monotonic `now_ns`.
  #[inline]
  pub fn try_consume(&self, byte_len: usize, now_ns: u64) -> bool {
    if self.bytes_per_sec == 0 {
      return true;
    }
    let need = byte_len as u64;
    if need > self.burst_byte {
      return false;
    }
    let prev = self.last_ns.get();
    if prev == 0 {
      self.last_ns.set(now_ns);
    } else if now_ns > prev {
      let elapsed_ns = u128::from(now_ns - prev);
      self.last_ns.set(now_ns);
      let scaled = elapsed_ns
        .saturating_mul(u128::from(self.bytes_per_sec))
        .saturating_add(self.rem_scaled.get());
      let added = (scaled / 1_000_000_000) as u64;
      self.rem_scaled.set(scaled % 1_000_000_000);
      let cur = self.tokens.get().saturating_add(added).min(self.burst_byte);
      self.tokens.set(cur);
    }
    let cur = self.tokens.get();
    if cur < need {
      return false;
    }
    self.tokens.set(cur - need);
    true
  }
}

impl Default for Throttle {
  #[inline]
  fn default() -> Self {
    Self::unlimited()
  }
}
