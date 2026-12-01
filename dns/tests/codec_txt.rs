//! `TXT` reply decoding against the public codec API.
//!
//! The packet builder replicates the RFC 1035 flag and type constants the
//! crate keeps private, because only the public `decode_txt_li` surface is
//! exercised here.

use hio_dns::{DnsError, EDNS_OPT_LEN, MAX_PKT_LEN, QType, decode_txt_li, encode_query};

/// Query flag: recursion desired.
const FLAG_RD: u16 = 0x0100;
/// Reply flag: message is a response.
const FLAG_QR: u16 = 0x8000;
/// Reply flag: response was truncated.
const FLAG_TC: u16 = 0x0200;
/// Reply flag: recursion available.
const FLAG_RA: u16 = 0x0080;
/// Bits of the flag word that carry the reply code.
const RCODE_MASK: u16 = 0x000F;
/// Reply code: no error.
const RCODE_OK: u8 = 0;
/// Record type: text strings.
const TYPE_TXT: u16 = 16;
/// Answer class: internet.
const CLASS_IN: u16 = 1;

/// Builds a reply flag word with no error and an optional truncation flag.
fn reply_flag(truncated: bool, rcode: u8) -> u16 {
  let base = FLAG_QR | FLAG_RD | FLAG_RA | (rcode as u16 & RCODE_MASK);
  if truncated { base | FLAG_TC } else { base }
}

/// Builds one TXT reply that echoes the encoded question and answers `rdata_li`.
fn build_txt_reply(id: u16, rdata_li: &[&[u8]]) -> Vec<u8> {
  let mut query = [0u8; MAX_PKT_LEN];
  let qlen = encode_query(&mut query, id, "txt.example", QType::Txt).expect("encode query");
  // Echo only the question; the queried EDNS0 OPT is not part of a reply.
  let mut pkt = query[..qlen - EDNS_OPT_LEN].to_vec();
  pkt[2..4].copy_from_slice(&reply_flag(false, RCODE_OK).to_be_bytes());
  pkt[6..8].copy_from_slice(&(rdata_li.len() as u16).to_be_bytes());
  pkt[10..12].fill(0);
  for rdata in rdata_li {
    // Name pointer to offset 12.
    pkt.extend_from_slice(&[0xC0, 0x0C]);
    pkt.extend_from_slice(&TYPE_TXT.to_be_bytes());
    pkt.extend_from_slice(&CLASS_IN.to_be_bytes());
    pkt.extend_from_slice(&60u32.to_be_bytes());
    pkt.extend_from_slice(&(rdata.len() as u16).to_be_bytes());
    pkt.extend_from_slice(rdata);
  }
  pkt
}

#[test]
fn decode_txt_single_multi_and_malformed() {
  let single = b"\x05hello";
  let multi = b"\x03abc\x03def";
  let pkt = build_txt_reply(0, &[single, multi]);
  let reply = decode_txt_li(&pkt, 0).expect("decode txt");
  assert!(!reply.truncated);
  assert_eq!(reply.min_ttl, 60);
  assert_eq!(reply.txt_li, vec!["hello".to_owned(), "abcdef".to_owned()]);

  // Declared chunk length exceeds RDATA bounds.
  let bad = build_txt_reply(7, &[b"\x10short"]);
  assert!(matches!(
    decode_txt_li(&bad, 7),
    Err(DnsError::MalformedPkt)
  ));
}
