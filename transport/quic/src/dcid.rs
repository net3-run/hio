//! Destination connection IDs with the hot-restart routing layout.
//!
//! The eight-byte server DCID is byte-compatible with the eBPF `SK_REUSEPORT`
//! program of `hio_srv`: byte 0 is the magic/version tag `0x41`, byte 1 the
//! generation, byte 2 the owning core, and bytes 3..8 a random suffix that keeps
//! two connections on the same core from sharing a routing key. The routing
//! program reads the tag, generation and core at offsets 1, 2 and 3 of a 1-RTT
//! short-header packet, so a packet in flight during a restart still reaches the
//! process and core that own its keys.

use graviola_quic::random;
pub(crate) use hio_quic_dcid::{
  DCID_LEN, DCID_TAG, DcidRoute, SUFFIX_LEN, SUFFIX_OFF, is_long_header,
};

use crate::error::{Error, Result};

/// Smallest datagram a stateless reset can occupy.
pub const STATELESS_RESET_MIN: usize = 21;

/// Server-issued connection ID: a routing prefix plus a random suffix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Dcid {
  /// Generation and core that own the connection.
  pub route: DcidRoute,
  /// Random anti-correlation suffix.
  pub suffix: [u8; SUFFIX_LEN],
}

impl Dcid {
  /// Builds a DCID with a fresh cryptographic suffix.
  pub fn generate(route: DcidRoute) -> Result<Self> {
    let mut suffix = [0_u8; SUFFIX_LEN];
    fill_random(&mut suffix)?;
    Ok(Self { route, suffix })
  }

  /// Encodes the fixed eight-byte wire form.
  #[inline]
  pub fn encode(self) -> [u8; DCID_LEN] {
    let mut out = [0_u8; DCID_LEN];
    out[..SUFFIX_OFF].copy_from_slice(&self.route.encode_prefix());
    out[SUFFIX_OFF..].copy_from_slice(&self.suffix);
    out
  }
}

/// Fills `out` from the operating-system CSPRNG.
pub fn fill_random(out: &mut [u8]) -> Result<()> {
  random::fill(out).map_err(|_| Error::Protocol("system random source failed"))
}

/// Returns a fresh random connection ID of `len` bytes.
///
/// Client-chosen connection IDs need no routing layout, so their length is the
/// caller's choice; the server's own IDs always use [`DCID_LEN`].
pub fn random_cid(len: usize) -> Result<Vec<u8>> {
  let mut cid = vec![0_u8; len];
  fill_random(&mut cid)?;
  // A client connection ID must not accidentally resemble a server tag.
  if len == DCID_LEN && cid[0] == DCID_TAG {
    cid[0] ^= 0x80;
  }
  Ok(cid)
}
