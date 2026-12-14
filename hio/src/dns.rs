//! Thread-free DNS resolver bound to the active platform driver.

pub use hio_dns::{
  AddrList, DEFAULT_CACHE_ENTRY, DEFAULT_TIMEOUT, DnsCache, DnsCfg, DnsError, DnsReply, QueryKey,
  Result, TxtReply,
};
#[cfg(feature = "tcp")]
pub use hio_dns::{connect_happy, connect_happy_with};

use crate::rt::PlatDriver;

/// Platform-specialized resolver sharing the per-core network buffers and cache.
pub type Resolver = hio_dns::Resolver<PlatDriver>;
