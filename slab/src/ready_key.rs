//! Generation-guarded readiness key shared by edge-triggered event backends.
//!
//! A `kevent64` loop or an `epoll` registration can report one user value per
//! event, so the readiness layer packs the slot index and its generation into
//! one `u64`. Only the key encoding and the segment size live here: each
//! backend owns the slot array and its platform commit policy, while the key
//! layout stays a single shared ABI.

use hio_trait::assert_size;

use crate::key;

/// Packed readiness handle stored in an `EV_ADD` `udata` or a completion key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReadyKey {
  /// Index of the slot inside its table.
  pub idx: u32,
  /// Generation that guards against a recycled index.
  ///
  /// `gen` is a keyword in edition 2024, so the field keeps the name through
  /// raw-identifier syntax.
  pub r#gen: u32,
}

impl ReadyKey {
  /// Packs an index and a generation.
  #[inline]
  pub const fn new(idx: u32, r#gen: u32) -> Self {
    Self { idx, r#gen }
  }

  /// Packs the key into one raw word.
  #[inline]
  pub const fn encode(self) -> u64 {
    key::pack(self.idx, self.r#gen)
  }

  /// Unpacks a key written by [`ReadyKey::encode`].
  #[inline]
  pub const fn decode(raw: u64) -> Self {
    let (idx, r#gen) = key::unpack(raw);
    Self { idx, r#gen }
  }
}

assert_size!(ReadyKey, 8);

/// Number of readiness slots in one segment.
pub const READY_PER_SEG: usize = 64;

/// Largest generation a readiness key ever carries.
///
/// Backends reserve the top bit of their generation word for an idle flag, so
/// the handout after this one retires the slot instead of wrapping to a key a
/// stale kernel event could still carry.
pub const GEN_MAX: u32 = (1 << 31) - 1;
