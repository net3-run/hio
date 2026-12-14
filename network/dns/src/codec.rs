//! Pure RFC 1035 query encoder and reply parser.
//!
//! The encoder appends a single question to a caller-supplied buffer and never
//! allocates on its own. The parser walks a received datagram in place, follows
//! compression pointers through a bounded jump table and copies only the final
//! address records into a fresh list.
//!
//! A malicious packet can point a name at itself or at a forward offset, so the
//! jump guard rejects a forward jump, an out-of-bounds target or more than
//! [`MAX_PTR_JUMP`] hops before any name has been consumed.

use std::{
  net::{IpAddr, Ipv4Addr, Ipv6Addr},
  str::from_utf8,
};

use hio_buf::LocalBufMut;

use crate::{
  AddrList,
  error::{DnsError, Result},
};

/// Bytes of the fixed DNS header.
pub(crate) const HEADER_LEN: usize = 12;
/// Largest UDP payload advertised through EDNS0, per RFC 6891.
pub(crate) const EDNS_UDP_SIZE: u16 = 1232;
/// Bytes an EDNS0 `OPT` pseudo-record adds after the question.
pub const EDNS_OPT_LEN: usize = 11;
/// Largest datagram the UDP path carries, matching the advertised EDNS0 size.
pub const MAX_PKT_LEN: usize = EDNS_UDP_SIZE as usize;
/// Longest single label, in bytes.
pub(crate) const MAX_LABEL_LEN: usize = 63;
/// Longest compressed name, in bytes, including every length octet and the root.
pub(crate) const MAX_NAME_LEN: usize = 255;
/// Maximum compression-pointer hops accepted while reading one name.
pub const MAX_PTR_JUMP: u16 = 16;
/// Query flag: recursion desired.
const FLAG_RD: u16 = 0x0100;
/// Reply flag: message is a response.
const FLAG_QR: u16 = 0x8000;
/// Reply flag: response was truncated.
const FLAG_TC: u16 = 0x0200;
/// Answer class: internet.
const CLASS_IN: u16 = 1;
/// Record type: IPv4 address.
const TYPE_A: u16 = 1;
/// Record type: text strings.
const TYPE_TXT: u16 = 16;
/// Record type: IPv6 address.
const TYPE_AAAA: u16 = 28;
/// Record type: EDNS0 option pseudo-record, which carries no answer TTL.
const TYPE_OPT: u16 = 41;
/// Record type: start of authority, the negative-cache TTL source.
const TYPE_SOA: u16 = 6;
/// Bytes of the fixed part of an SOA RDATA after its two names.
const SOA_FIXED_LEN: usize = 20;
/// Bits of the flag word that carry the reply code.
const RCODE_MASK: u16 = 0x000F;
/// Reply code: no error.
const RCODE_OK: u8 = 0;
/// Reply code: the name does not exist.
/// Response code meaning the queried domain does not exist.
pub const RCODE_NXDOMAIN: u8 = 3;
/// Bytes a question adds after its final name octet: root, type and class.
const QTAIL_LEN: usize = 5;
/// Top two bits of a name octet.
const LABEL_TOP_MASK: u8 = 0xC0;
/// Top two bits of a plain label length.
const LABEL_PLAIN: u8 = 0x00;
/// Top two bits of a compression pointer.
const LABEL_PTR: u8 = 0xC0;
/// Low six bits of the first pointer octet.
const PTR_LOW_MASK: u8 = 0x3F;
/// Shift of the second pointer octet.
const PTR_SHIFT: u32 = 8;

/// Address record type a resolver may ask for.
///
/// The resolver only collects addresses, so the text type stays out of this
/// vocabulary. `decode_txt_li` passes `TYPE_TXT` to the shared walker
/// directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AddrQType {
  /// IPv4 address record.
  A,
  /// IPv6 address record.
  Aaaa,
}

impl AddrQType {
  /// Numeric record type of the wire format.
  #[inline]
  pub const fn code(self) -> u16 {
    match self {
      Self::A => TYPE_A,
      Self::Aaaa => TYPE_AAAA,
    }
  }

  /// Whether `addr` belongs to the family this record type carries.
  #[inline]
  pub const fn matches(self, addr: IpAddr) -> bool {
    matches!(
      (self, addr),
      (Self::A, IpAddr::V4(_)) | (Self::Aaaa, IpAddr::V6(_))
    )
  }
}

/// Parsed address records of one reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DnsReply {
  /// Whether the server set the truncation flag.
  pub truncated: bool,
  /// Reply code of the header, `RCODE_NXDOMAIN` naming a missing name.
  pub rcode: u8,
  /// Smallest TTL of the answer records, in seconds.
  pub min_ttl: u32,
  /// RFC 2308 negative TTL from the authority SOA, when present.
  pub neg_ttl: Option<u32>,
  /// Address records of the requested family, in packet order.
  pub addr_li: AddrList,
}

/// Parsed `TXT` records of one reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxtReply {
  /// Whether the server set the truncation flag.
  pub truncated: bool,
  /// Smallest TTL of the answer records, in seconds.
  pub min_ttl: u32,
  /// UTF-8 text records in packet order.
  pub txt_li: Vec<String>,
}

/// Writes one recursive query with an EDNS0 `OPT` record into `buf`.
///
/// `host` is a dotted name; one trailing dot is ignored. Each label is checked
/// against `MAX_LABEL_LEN` and the wire form against `MAX_NAME_LEN` during
/// the single encoding pass, so any `&str` produces a legal query or an error.
/// The `OPT` record advertises `EDNS_UDP_SIZE` bytes so a server may answer
/// without truncating to TCP. Nothing is allocated outside `buf`.
///
/// # Errors
///
/// Returns [`DnsError::InvalidName`] for an empty, oversized or malformed name.
pub fn encode_query(buf: &mut LocalBufMut, id: u16, host: &str, qtype: AddrQType) -> Result<usize> {
  encode_query_raw(buf, id, host, qtype.code())
}

/// Encodes one RFC 1035 `TXT` query packet with EDNS0 OPT record into `buf`.
///
/// # Errors
///
/// Returns [`DnsError::InvalidName`] for an empty, oversized or malformed name.
pub fn encode_txt_query(buf: &mut LocalBufMut, id: u16, host: &str) -> Result<usize> {
  encode_query_raw(buf, id, host, TYPE_TXT)
}

/// Encodes one DNS query packet for an explicit numeric `QTYPE` into `buf`.
fn encode_query_raw(buf: &mut LocalBufMut, id: u16, host: &str, qtype_code: u16) -> Result<usize> {
  let name = host.strip_suffix('.').unwrap_or(host);
  // The validated wire form fits the advertised datagram.
  const _: () = assert!(
    HEADER_LEN + MAX_NAME_LEN + QTAIL_LEN + EDNS_OPT_LEN <= MAX_PKT_LEN,
    "a validated query always fits the advertised EDNS0 datagram"
  );
  // The question starts at the current length, so a caller may keep a prefix.
  let start = buf.len();
  let mut head = [0u8; HEADER_LEN];
  head[0..2].copy_from_slice(&id.to_be_bytes());
  head[2..4].copy_from_slice(&FLAG_RD.to_be_bytes());
  head[4..6].copy_from_slice(&1u16.to_be_bytes());
  // One additional record: the EDNS0 OPT pseudo-RR.
  head[10..12].copy_from_slice(&1u16.to_be_bytes());
  buf.put_slice(&head);
  let mut wire_len = 1usize; // Terminating root octet.
  for label in name.split('.') {
    let len = label.len();
    if len == 0 || len > MAX_LABEL_LEN {
      return Err(DnsError::InvalidName);
    }
    wire_len += 1 + len;
    if wire_len > MAX_NAME_LEN {
      return Err(DnsError::InvalidName);
    }
    buf.put_u8(len as u8);
    buf.put_slice(label.as_bytes());
  }
  buf.put_u8(0);
  buf.put_slice(&qtype_code.to_be_bytes());
  buf.put_slice(&CLASS_IN.to_be_bytes());
  // Root name, type OPT, the advertised UDP payload size, a zero extended RCODE
  // and version word, and an empty option list.
  buf.put_u8(0);
  buf.put_slice(&TYPE_OPT.to_be_bytes());
  buf.put_slice(&EDNS_UDP_SIZE.to_be_bytes());
  buf.put_slice(&[0u8; EDNS_OPT_LEN - 5]);
  Ok(buf.len() - start)
}

/// Header fields and timings shared by the reply decoders.
struct ReplyHead {
  /// Whether the server set the truncation flag.
  truncated: bool,
  /// Reply code of the header.
  rcode: u8,
  /// Smallest TTL of the answer records.
  min_ttl: u32,
  /// RFC 2308 negative TTL from the authority SOA, when present.
  neg_ttl: Option<u32>,
}

/// Shared header, question, answer and authority walker for DNS reply decoders.
fn parse_header_answer(
  pkt: &[u8],
  expected_id: u16,
  expected_name: &str,
  qtype_code: u16,
  mut on_record: impl FnMut(u16, &[u8]) -> Result<()>,
) -> Result<ReplyHead> {
  if pkt.len() < HEADER_LEN {
    return Err(DnsError::MalformedPkt);
  }
  let id = u16::from_be_bytes([pkt[0], pkt[1]]);
  if id != expected_id {
    return Err(DnsError::MalformedPkt);
  }
  let flag = u16::from_be_bytes([pkt[2], pkt[3]]);
  if flag & FLAG_QR == 0 {
    return Err(DnsError::MalformedPkt);
  }
  let rcode = (flag & RCODE_MASK) as u8;
  if rcode != RCODE_OK && rcode != RCODE_NXDOMAIN {
    return Err(DnsError::ServerFail);
  }
  if flag & FLAG_TC != 0 {
    return Ok(ReplyHead {
      truncated: true,
      rcode,
      min_ttl: 0,
      neg_ttl: None,
    });
  }
  let question_cnt = u16::from_be_bytes([pkt[4], pkt[5]]);
  let answer_cnt = u16::from_be_bytes([pkt[6], pkt[7]]);
  let authority_cnt = u16::from_be_bytes([pkt[8], pkt[9]]);
  // A reply carries exactly the question that was asked. Any other count can
  // only come from a stale or forged datagram, whose answers must never reach
  // the cache.
  if question_cnt != 1 {
    return Err(DnsError::MalformedPkt);
  }
  let mut pos = check_question_name(pkt, HEADER_LEN, expected_name)?;
  let qtype = take_u16(pkt, &mut pos)?;
  let qclass = take_u16(pkt, &mut pos)?;
  // Every query this resolver sends asks for the internet class, so a reply
  // that echoes any other class cannot answer it and must not reach the cache.
  if qtype != qtype_code || qclass != CLASS_IN {
    return Err(DnsError::MalformedPkt);
  }
  let mut min_ttl = u32::MAX;
  let mut answer_seen = false;
  for _ in 0..answer_cnt {
    pos = skip_name(pkt, pos)?;
    let rtype = take_u16(pkt, &mut pos)?;
    let class = take_u16(pkt, &mut pos)?;
    let ttl = take_u32(pkt, &mut pos)?;
    let rd_len = usize::from(take_u16(pkt, &mut pos)?);
    let Some(end) = pos.checked_add(rd_len) else {
      return Err(DnsError::MalformedPkt);
    };
    if end > pkt.len() {
      return Err(DnsError::MalformedPkt);
    }
    if rtype != TYPE_OPT {
      answer_seen = true;
      min_ttl = min_ttl.min(ttl);
    }
    if class == CLASS_IN && rtype == qtype_code {
      on_record(rtype, &pkt[pos..end])?;
    }
    pos = end;
  }
  // RFC 2308 section 5: the authority SOA bounds how long a negative answer is
  // cached, at the smaller of the record TTL and the SOA MINIMUM field.
  let mut neg_ttl = None;
  for _ in 0..authority_cnt {
    pos = skip_name(pkt, pos)?;
    let rtype = take_u16(pkt, &mut pos)?;
    let class = take_u16(pkt, &mut pos)?;
    let ttl = take_u32(pkt, &mut pos)?;
    let rd_len = usize::from(take_u16(pkt, &mut pos)?);
    let Some(end) = pos.checked_add(rd_len) else {
      return Err(DnsError::MalformedPkt);
    };
    if end > pkt.len() {
      return Err(DnsError::MalformedPkt);
    }
    if class == CLASS_IN && rtype == TYPE_SOA {
      let ttl = ttl.min(soa_minimum(pkt, pos, end)?);
      neg_ttl = Some(neg_ttl.map_or(ttl, |cur: u32| cur.min(ttl)));
    }
    pos = end;
  }
  Ok(ReplyHead {
    truncated: false,
    rcode,
    min_ttl: if answer_seen { min_ttl } else { 0 },
    neg_ttl,
  })
}

/// Reads the MINIMUM field at the end of one SOA RDATA spanning `start..end`.
fn soa_minimum(pkt: &[u8], start: usize, end: usize) -> Result<u32> {
  let mut pos = skip_name(pkt, start)?;
  pos = skip_name(pkt, pos)?;
  // A SOA RDATA is two names plus five 32-bit fields; the last one is MINIMUM.
  if pos.checked_add(SOA_FIXED_LEN) != Some(end) {
    return Err(DnsError::MalformedPkt);
  }
  take_u32(pkt, &mut pos)?;
  take_u32(pkt, &mut pos)?;
  take_u32(pkt, &mut pos)?;
  take_u32(pkt, &mut pos)?;
  take_u32(pkt, &mut pos)
}

/// Parses one reply datagram into its address records.
///
/// `expected_id` is the transaction identifier of the query that produced the
/// packet, `expected_name` is its normalized question name and
/// `expected_qtype` selects the address family that is collected.
///
/// # Errors
///
/// Returns [`DnsError::MalformedPkt`] for a short, inconsistent or illegally
/// compressed packet and [`DnsError::ServerFail`] for a reply code other than
/// `NOERROR`/`NXDOMAIN`.
/// A negative answer is returned with `rcode` set and an empty address list;
/// the caller decides whether it is a cacheable failure.
pub fn decode_reply(
  pkt: &[u8],
  expected_id: u16,
  expected_name: &str,
  expected_qtype: AddrQType,
) -> Result<DnsReply> {
  let mut addr_li = AddrList::new();
  let head = parse_header_answer(
    pkt,
    expected_id,
    expected_name,
    expected_qtype.code(),
    |rtype, rdata| {
      let addr = match (rtype, rdata.len()) {
        (TYPE_A, 4) => IpAddr::V4(Ipv4Addr::new(rdata[0], rdata[1], rdata[2], rdata[3])),
        (TYPE_AAAA, 16) => {
          let mut octet = [0u8; 16];
          octet.copy_from_slice(rdata);
          IpAddr::V6(Ipv6Addr::from(octet))
        }
        // Only an address record of the requested family reaches this closure,
        // so a length that does not match its family is malformed.
        _ => return Err(DnsError::MalformedPkt),
      };
      if !addr_li.contains(&addr) {
        addr_li.push(addr);
      }
      Ok(())
    },
  )?;
  Ok(DnsReply {
    truncated: head.truncated,
    rcode: head.rcode,
    min_ttl: head.min_ttl,
    neg_ttl: head.neg_ttl,
    addr_li,
  })
}

/// Decodes UTF-8 `TXT` records from one RFC 1035 DNS reply packet.
///
/// # Errors
///
/// Returns [`DnsError::MalformedPkt`] for a short, inconsistent or illegally
/// compressed packet, [`DnsError::NxDomain`] for `NXDOMAIN` and
/// [`DnsError::ServerFail`] for every other non-zero reply code.
pub fn decode_txt_li(pkt: &[u8], expected_id: u16, expected_name: &str) -> Result<TxtReply> {
  let mut txt_li = Vec::new();
  let head = parse_header_answer(
    pkt,
    expected_id,
    expected_name,
    TYPE_TXT,
    |_rtype, rdata| decode_txt_rdata(rdata, &mut txt_li),
  )?;
  if head.rcode == RCODE_NXDOMAIN {
    return Err(DnsError::NxDomain);
  }
  Ok(TxtReply {
    truncated: head.truncated,
    min_ttl: head.min_ttl,
    txt_li,
  })
}

/// Parses one TXT record payload consisting of one or more length-prefixed chunks.
fn decode_txt_rdata(rdata: &[u8], out_li: &mut Vec<String>) -> Result<()> {
  if !rdata.is_empty() {
    let first_len = usize::from(rdata[0]);
    if 1 + first_len == rdata.len() {
      if let Ok(text) = from_utf8(&rdata[1..])
        && !text.is_empty()
      {
        out_li.push(text.to_owned());
      }
      return Ok(());
    }
  }
  let mut off = 0usize;
  let mut combined = Vec::new();
  while off < rdata.len() {
    let seg_len = usize::from(rdata[off]);
    off += 1;
    let Some(next) = off.checked_add(seg_len) else {
      return Err(DnsError::MalformedPkt);
    };
    if next > rdata.len() {
      return Err(DnsError::MalformedPkt);
    }
    combined.extend_from_slice(&rdata[off..next]);
    off = next;
  }
  if !combined.is_empty()
    && let Ok(text) = String::from_utf8(combined)
  {
    out_li.push(text);
  }
  Ok(())
}

/// Reads one big-endian `u16` and advances `pos`.
fn take_u16(pkt: &[u8], pos: &mut usize) -> Result<u16> {
  if *pos + 2 > pkt.len() {
    return Err(DnsError::MalformedPkt);
  }
  let val = u16::from_be_bytes([pkt[*pos], pkt[*pos + 1]]);
  *pos += 2;
  Ok(val)
}

/// Reads one big-endian `u32` and advances `pos`.
fn take_u32(pkt: &[u8], pos: &mut usize) -> Result<u32> {
  if *pos + 4 > pkt.len() {
    return Err(DnsError::MalformedPkt);
  }
  let val = u32::from_be_bytes([pkt[*pos], pkt[*pos + 1], pkt[*pos + 2], pkt[*pos + 3]]);
  *pos += 4;
  Ok(val)
}

/// Walks one possibly compressed name, handing every plain label to `on_label`.
///
/// A pointer must move strictly backwards, so a cycle becomes a forward jump
/// after the first backward hop and is rejected before the jump budget can be
/// exhausted by a long chain. Returns the offset just past the name.
fn walk_name(
  pkt: &[u8],
  start: usize,
  mut on_label: impl FnMut(&[u8]) -> Result<()>,
) -> Result<usize> {
  let mut pos = start;
  let mut after = None;
  let mut name_len = 1usize;
  let mut jump_cnt = 0u16;
  loop {
    if pos >= pkt.len() {
      return Err(DnsError::MalformedPkt);
    }
    let octet = pkt[pos];
    match octet & LABEL_TOP_MASK {
      LABEL_PLAIN => {
        let len = usize::from(octet);
        if len == 0 {
          return Ok(after.unwrap_or(pos + 1));
        }
        let next = pos + 1 + len;
        if next > pkt.len() {
          return Err(DnsError::MalformedPkt);
        }
        name_len += 1 + len;
        if name_len > MAX_NAME_LEN {
          return Err(DnsError::MalformedPkt);
        }
        on_label(&pkt[pos + 1..next])?;
        pos = next;
      }
      LABEL_PTR => {
        if pos + 2 > pkt.len() {
          return Err(DnsError::MalformedPkt);
        }
        let target = (usize::from(octet & PTR_LOW_MASK) << PTR_SHIFT) | usize::from(pkt[pos + 1]);
        if target >= pkt.len() {
          return Err(DnsError::MalformedPkt);
        }
        // A forward pointer or a chain longer than the hop bound cannot name
        // already seen bytes, so it is just as unparsable as a short packet.
        if target >= pos {
          return Err(DnsError::MalformedPkt);
        }
        jump_cnt += 1;
        if jump_cnt > MAX_PTR_JUMP {
          return Err(DnsError::MalformedPkt);
        }
        if after.is_none() {
          after = Some(pos + 2);
        }
        pos = target;
      }
      _ => return Err(DnsError::MalformedPkt),
    }
  }
}

/// Skips one possibly compressed name and returns the offset after it.
fn skip_name(pkt: &[u8], start: usize) -> Result<usize> {
  walk_name(pkt, start, |_| Ok(()))
}

/// Checks one question name against the expected dotted name.
///
/// Labels compare ASCII case-insensitively and follow the compression and
/// bounds rules of [`walk_name`]. An empty `expected` names the root.
fn check_question_name(pkt: &[u8], start: usize, expected: &str) -> Result<usize> {
  let mut rest = expected.as_bytes();
  let end = walk_name(pkt, start, |label| {
    let Some((field, tail)) = rest.split_at_checked(label.len()) else {
      return Err(DnsError::MalformedPkt);
    };
    if !field.eq_ignore_ascii_case(label) {
      return Err(DnsError::MalformedPkt);
    }
    rest = match tail {
      [] => &[],
      [b'.', more @ ..] => more,
      _ => return Err(DnsError::MalformedPkt),
    };
    Ok(())
  })?;
  if rest.is_empty() {
    Ok(end)
  } else {
    Err(DnsError::MalformedPkt)
  }
}
