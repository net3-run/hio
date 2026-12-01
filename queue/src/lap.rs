//! Ticket arithmetic of a bounded ring whose tickets skip unused tail positions.
//!
//! A ring of exact capacity `cap` owns a power-of-two slot array `buf_cap >= cap`,
//! so a ticket masks straight to its slot. Tickets advance by one, except that
//! the last live position jumps to position zero of the next lap. One lap then
//! spans `buf_cap` tickets while holding exactly `cap` items, and a slot stamp
//! alone tells whether the ring is full or empty: a producer's fast path never
//! reads the consumer's counter, which keeps every counter on its writer's
//! cache line; only a full-ring slow path re-reads it.

/// Ticket arithmetic shared by the bounded rings.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LapSkip {
  /// Exact logical capacity.
  cap: u64,
  /// `buf_cap - 1`: index bitmask into the power-of-two slot array.
  mask: u64,
  /// `buf_cap - cap`: tickets skipped whenever a lap ends.
  skip: u64,
  /// `log2(buf_cap)`.
  lap_shift: u32,
}

impl LapSkip {
  /// Two slots at least: with a single slot the "full" stamp `pos + 1` would
  /// equal the released stamp `pos + buf_cap`.
  const MIN_BUF_CAP: u64 = 2;

  /// Builds the arithmetic of a ring with exact capacity `cap.max(1)`.
  pub(crate) fn new(cap: usize) -> Self {
    let cap = cap.max(1) as u64;
    let buf_cap = cap.max(Self::MIN_BUF_CAP).next_power_of_two();
    Self {
      cap,
      mask: buf_cap - 1,
      skip: buf_cap - cap,
      lap_shift: buf_cap.trailing_zeros(),
    }
  }

  /// Exact logical capacity.
  #[inline]
  pub(crate) fn cap(&self) -> u64 {
    self.cap
  }

  /// Tickets one lap spans: the stamp gap between two uses of one slot.
  #[inline]
  pub(crate) fn lap_span(&self) -> u64 {
    self.mask + 1
  }

  /// Physical slot index of `ticket`.
  #[inline]
  pub(crate) fn idx(&self, ticket: u64) -> usize {
    (ticket & self.mask) as usize
  }

  /// The ticket following `ticket`.
  #[inline]
  pub(crate) fn next(&self, ticket: u64) -> u64 {
    // Power-of-two rings leave zero tail gap, so advancing is one increment.
    if self.skip == 0 {
      return ticket.wrapping_add(1);
    }
    // Positions `cap..buf_cap` own no slot, so the last live position wraps
    // straight to position 0 of the next lap.
    let at_lap_end = (ticket & self.mask) + 1 == self.cap;
    ticket.wrapping_add(1 + if at_lap_end { self.skip } else { 0 })
  }

  /// Items queued between the `head` and `tail` tickets.
  #[inline]
  pub(crate) fn len(&self, head: u64, tail: u64) -> usize {
    // Tickets skip `skip` at every lap: drop that much per lap difference.
    let lap_diff = (tail >> self.lap_shift).wrapping_sub(head >> self.lap_shift);
    let diff = tail
      .wrapping_sub(head)
      .wrapping_sub(lap_diff.wrapping_mul(self.skip));
    // The consumer releases a slot stamp and advances `head` before the producer
    // publishes `tail` (batch pushes store it once at the end), so a live
    // difference can be transiently negative. A signed reinterpretation keeps
    // that state readable: clamp it to zero instead of wrapping to `usize::MAX`.
    (diff as i64).max(0) as usize
  }
}

/// Items queued between `head` and `tail` when a lap holds `cap` live positions
/// inside a `mask + 1` ticket span.
///
/// Shared by the SPSC and MPSC rings: both cache a peer cursor that may trail
/// the real one, and both need the same wrap-aware count.
#[inline]
pub(crate) fn occupancy_of(head: u64, tail: u64, cap: u64, mask: u64) -> usize {
  let hix = head & mask;
  let tix = tail & mask;
  let len = if hix < tix {
    tix - hix
  } else if hix > tix {
    cap - (hix - tix)
  } else if tail == head {
    0
  } else {
    cap
  };
  len as usize
}
