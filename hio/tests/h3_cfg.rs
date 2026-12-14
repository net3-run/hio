//! HTTP/3 facade types are reachable through `hio::srv` without extra crates.

#![cfg(feature = "srv-h3")]

use hio::srv::{ALPN_H3, EndpointCfg, H3Cfg, H3ConnCfg, ServerCfg};

#[test]
fn h3_builders_come_from_the_facade() {
  let conn = H3ConnCfg::default();
  let quic: Option<ServerCfg> = None;
  let cfg: Option<H3Cfg> = None;
  let _ = EndpointCfg::default();
  assert_eq!(ALPN_H3, b"h3");
  assert!(conn.max_header_cnt > 0);
  assert!(cfg.is_none() && quic.is_none());
}
