//! Shared pack core of the generation-guarded keys.
//!
//! [`crate::slot::SlotKey`] and [`crate::ready_key::ReadyKey`] share one wire
//! layout: the low half of a `u64` carries the slot index, the high half the
//! generation. Only the pack and unpack of that word live here, so the two
//! keys can never drift apart.

/// Packs an index and a generation into one raw word.
#[inline]
pub(crate) const fn pack(idx: u32, r#gen: u32) -> u64 {
  ((r#gen as u64) << u32::BITS) | (idx as u64)
}

/// Splits a raw word written by [`pack`] back into index and generation.
#[inline]
pub(crate) const fn unpack(raw: u64) -> (u32, u32) {
  (raw as u32, (raw >> u32::BITS) as u32)
}
