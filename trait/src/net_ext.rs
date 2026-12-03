//! Socket helpers shared by the POSIX and Windows network stacks.

use std::net::SocketAddr;

/// Largest UDP payload one coalesced IPv4 packet can carry (65_535 - 20 - 8).
pub const GSO_MAX_PAYLOAD_V4: u16 = 65_507;

/// Largest UDP payload one coalesced IPv6 packet can carry with a standard
/// header (65_535 - 40 - 8).
pub const GSO_MAX_PAYLOAD_V6: u16 = 65_487;

/// Largest payload one coalesced `sendmsg` may carry towards `addr`.
///
/// The IPv4 cap also covers an IPv4-mapped IPv6 peer, which travels as an IPv4
/// packet on the wire.
#[inline]
pub fn max_gso_payload(addr: SocketAddr) -> usize {
  match addr {
    SocketAddr::V4(_) => usize::from(GSO_MAX_PAYLOAD_V4),
    SocketAddr::V6(v6) if v6.ip().to_ipv4_mapped().is_some() => usize::from(GSO_MAX_PAYLOAD_V4),
    SocketAddr::V6(_) => usize::from(GSO_MAX_PAYLOAD_V6),
  }
}

/// Payload bytes one coalesced send window may carry.
///
/// The window is a whole number of `seg`-byte segments, bounded below by one
/// segment and above by `seg_cap`, the most segments one system call accepts.
/// A segment larger than the IP/UDP payload budget therefore degrades to one
/// plain datagram instead of being split.
///
/// `seg` must be non-zero; every caller rejects a zero segment size first.
#[inline]
pub fn gso_window(seg: usize, max_payload: usize, seg_cap: usize) -> usize {
  seg.saturating_mul((max_payload / seg).clamp(1, seg_cap))
}

/// Number of leading segments that fit one coalesced packet of `max_payload`.
///
/// The first entry of a non-empty table is always accepted, so a segment larger
/// than the payload budget still travels alone through the plain datagram path.
/// `seg_li` must already be capped to one batch.
#[inline]
pub fn gso_fit_cnt(seg_li: &[&[u8]], max_payload: usize) -> usize {
  let mut cnt = 0usize;
  let mut byte_cnt = 0usize;
  for seg in seg_li {
    let Some(next) = byte_cnt.checked_add(seg.len()) else {
      break;
    };
    if next > max_payload && cnt > 0 {
      break;
    }
    byte_cnt = next;
    cnt += 1;
  }
  cnt
}

/// Sums the payload lengths of the first `cnt` segments of a coalesced send.
#[inline]
pub fn batch_byte_cnt(seg_li: &[&[u8]], cnt: usize) -> usize {
  seg_li.iter().take(cnt).map(|seg| seg.len()).sum()
}
