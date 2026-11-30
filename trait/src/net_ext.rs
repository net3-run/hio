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
