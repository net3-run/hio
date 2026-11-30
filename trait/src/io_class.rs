//! Cross-platform user-space I/O priority class definitions for [`hio_fs`].

/// Maximum number of I/O scheduling classes registered per core.
pub const MAX_IO_CLASS: usize = 8;

/// Default fair share for [`IoClass`].
pub const DEFAULT_IO_SHARE: u32 = 1000;

/// Default fixed baseline cost added to every request.
const DEFAULT_BASE_COST: u64 = 4096;
/// Default per-byte cost multiplier of a read.
const DEFAULT_READ_UNIT: u64 = 1;
/// Default per-byte cost multiplier of a write.
const DEFAULT_WRITE_UNIT: u64 = 2;

/// Identifier of an I/O priority class within `0..MAX_IO_CLASS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IoClass(u8);

impl IoClass {
  /// Foreground low-latency random reads and point lookups.
  pub const LATENCY: Self = Self(0);
  /// Sequential WAL writes and memtable streaming flushes.
  pub const STREAMING: Self = Self(1);
  /// Background compaction reads/writes and cold maintenance.
  pub const BACKGROUND: Self = Self(2);
  /// Maximum supported class slots.
  pub const MAX: usize = MAX_IO_CLASS;

  /// Converts a raw index in `0..MAX_IO_CLASS` into an [`IoClass`].
  #[inline]
  pub const fn from_raw(id: u8) -> Option<Self> {
    if (id as usize) < MAX_IO_CLASS {
      Some(Self(id))
    } else {
      None
    }
  }

  /// Returns the zero-based raw class identifier.
  #[inline]
  pub const fn as_u8(self) -> u8 {
    self.0
  }

  /// Returns the zero-based table index.
  #[inline]
  pub const fn index(self) -> usize {
    self.0 as usize
  }
}

impl Default for IoClass {
  #[inline]
  fn default() -> Self {
    Self::LATENCY
  }
}

/// Direction of a scheduled disk I/O operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IoOpKind {
  /// Positional or vectored read.
  Read,
  /// Positional or vectored write or durability flush.
  Write,
}

/// Per-class scheduler weighting and asymmetric read/write cost parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IoClassCfg {
  /// Relative fair share (`>= 1`).
  pub share: u32,
  /// Fixed baseline IOPS cost added per request regardless of byte length.
  pub base_cost: u64,
  /// Per-byte unit cost multiplier for reads.
  pub read_unit: u64,
  /// Per-byte unit cost multiplier for writes (typically higher than reads).
  pub write_unit: u64,
}

impl IoClassCfg {
  /// Creates a configuration with explicit share and asymmetric read/write byte multipliers.
  #[inline]
  pub const fn new(share: u32, base_cost: u64, read_unit: u64, write_unit: u64) -> Self {
    Self {
      share: if share == 0 { 1 } else { share },
      base_cost,
      read_unit,
      write_unit,
    }
  }

  /// Computes request cost units for `kind` transferring `byte_cnt` bytes.
  #[inline]
  pub const fn request_cost(&self, kind: IoOpKind, byte_cnt: usize) -> u64 {
    let unit = match kind {
      IoOpKind::Read => self.read_unit,
      IoOpKind::Write => self.write_unit,
    };
    let cost = self
      .base_cost
      .saturating_add((byte_cnt as u64).saturating_mul(unit));
    if cost == 0 { 1 } else { cost }
  }
}

impl Default for IoClassCfg {
  #[inline]
  fn default() -> Self {
    Self {
      share: DEFAULT_IO_SHARE,
      base_cost: DEFAULT_BASE_COST,
      read_unit: DEFAULT_READ_UNIT,
      write_unit: DEFAULT_WRITE_UNIT,
    }
  }
}
