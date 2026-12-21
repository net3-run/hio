//! Encryption-free plaintext QUIC transport over [`hio_quic_core`].
//!
//! Eliminates TLS handshake and AEAD overhead for trusted datacenter networks
//! while keeping the exact `hio_quic_dcid` short-header byte offsets consumed
//! by `hio_restart`'s Linux eBPF `SK_REUSEPORT` router. Supports optional
//! CRC32C payload integrity checks and graceful connection draining via the
//! short-header flag bit (zero extra wire bytes).

mod endpoint;
mod protect;

pub use endpoint::{PlainCfg, PlainConn, PlainEndpoint, PlainStream};
pub use hio_quic_core::{
  dcid::{DCID_LEN, DCID_TAG, Dcid, DcidRoute},
  error::{Error, Result},
};
pub use protect::{PlainMode, PlainProtect};
