//! Thread-free DNS resolver bound to the active platform driver.

pub use hio_dns::{
  AAAA_HEAD_START, AddrList, CONNECT_DELAY, DEFAULT_ATTEMPT_CNT, DEFAULT_CACHE_ENTRY,
  DEFAULT_TIMEOUT, DnsCache, DnsCfg, DnsError, DnsReply, FALLBACK_NAMESERVER, MAX_PKT_LEN,
  MAX_PTR_JUMP, QType, QueryKey, Result, TxtReply, decode_reply, decode_txt_li, encode_query,
  interleave_addr_li, load_system_cfg, parse_host_file, parse_resolv_conf, race_connect,
  race_resolve,
};
#[cfg(feature = "tcp")]
pub use hio_dns::{connect_happy, connect_happy_with, race_resolve_auto};

use crate::rt::PlatDriver;
#[cfg(not(target_os = "none"))]
pub use crate::rt::{current_resolver, try_current_resolver};

/// Platform-specialized resolver sharing the per-core network buffers and cache.
pub type Resolver = hio_dns::Resolver<PlatDriver>;
