//! Pure stack-buffer RFC 1035 query encoder and reply parser.
//!
//! The encoder writes a single question into a caller-owned 512-byte array and
//! never allocates. The parser walks a received datagram in place, follows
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
const MAX_LABEL_LEN: usize = 63;
/// Longest compressed name, in bytes, including every length octet and the root.
const MAX_NAME_LEN: usize = 255;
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
/// Bits of the flag word that carry the reply code.
const RCODE_MASK: u16 = 0x000F;
/// Reply code: no error.
const RCODE_OK: u8 = 0;
/// Reply code: the name does not exist.
const RCODE_NXDOMAIN: u8 = 3;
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

/// Record type a lookup asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QType {
  /// IPv4 address record.
  A,
  /// IPv6 address record.
  Aaaa,
  /// Text record.
  Txt,
}

impl QType {
  /// Numeric record type of the wire format.
  #[inline]
  pub const fn code(self) -> u16 {
    match self {
      Self::A => TYPE_A,
      Self::Aaaa => TYPE_AAAA,
      Self::Txt => TYPE_TXT,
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
  /// Smallest TTL of the answer records, in seconds.
  pub min_ttl: u32,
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
/// `host` is a dotted name; one trailing dot is ignored, while a second one
/// yields an empty label and is rejected. Labels are limited to 63 bytes and the
/// whole name to 253 characters. The `OPT` record advertises `EDNS_UDP_SIZE`
/// bytes so a server may answer without truncating to TCP. Nothing is allocated.
///
/// # Errors
///
/// Returns [`DnsError::InvalidName`] for an empty, oversized or malformed name.
pub fn encode_query(
  buf: &mut [u8; MAX_PKT_LEN],
  id: u16,
  host: &str,
  qtype: QType,
) -> Result<usize> {
  let name = host.strip_suffix('.').unwrap_or(host);
  if name.is_empty() {
    return Err(DnsError::InvalidName);
  }
  buf[..HEADER_LEN].fill(0);
  buf[0..2].copy_from_slice(&id.to_be_bytes());
  buf[2..4].copy_from_slice(&FLAG_RD.to_be_bytes());
  buf[4..6].copy_from_slice(&1u16.to_be_bytes());
  // One additional record: the EDNS0 OPT pseudo-RR.
  buf[10..12].copy_from_slice(&1u16.to_be_bytes());
  let mut pos = HEADER_LEN;
  let mut name_len = 1;
  for label in name.split('.') {
    let len = label.len();
    if len == 0 || len > MAX_LABEL_LEN {
      return Err(DnsError::InvalidName);
    }
    name_len += 1 + len;
    if name_len > MAX_NAME_LEN || pos + 1 + len + QTAIL_LEN + EDNS_OPT_LEN > buf.len() {
      return Err(DnsError::InvalidName);
    }
    buf[pos] = len as u8;
    pos += 1;
    buf[pos..pos + len].copy_from_slice(label.as_bytes());
    pos += len;
  }
  buf[pos] = 0;
  pos += 1;
  buf[pos..pos + 2].copy_from_slice(&qtype.code().to_be_bytes());
  pos += 2;
  buf[pos..pos + 2].copy_from_slice(&CLASS_IN.to_be_bytes());
  pos += 2;
  // Root name, type OPT, the advertised UDP payload size, a zero extended RCODE
  // and version word, and an empty option list.
  buf[pos] = 0;
  pos += 1;
  buf[pos..pos + 2].copy_from_slice(&TYPE_OPT.to_be_bytes());
  pos += 2;
  buf[pos..pos + 2].copy_from_slice(&EDNS_UDP_SIZE.to_be_bytes());
  pos += 2;
  // Zero extended RCODE and version word, then an empty option list.
  buf[pos..pos + 6].fill(0);
  pos += 6;
  Ok(pos)
}

/// Shared header, question, and answer walker for DNS reply decoders.
fn parse_header_answer(
  pkt: &[u8],
  expected_id: u16,
  expected_qtype: QType,
  mut on_record: impl FnMut(u16, &[u8]) -> Result<()>,
) -> Result<(bool, u32)> {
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
  match rcode {
    RCODE_OK => {}
    RCODE_NXDOMAIN => return Err(DnsError::NxDomain),
    _ => return Err(DnsError::ServerFail),
  }
  if flag & FLAG_TC != 0 {
    return Ok((true, 0));
  }
  let question_cnt = u16::from_be_bytes([pkt[4], pkt[5]]);
  let answer_cnt = u16::from_be_bytes([pkt[6], pkt[7]]);
  let mut pos = HEADER_LEN;
  for _ in 0..question_cnt {
    pos = skip_name(pkt, pos)?;
    let qtype = take_u16(pkt, &mut pos)?;
    take_u16(pkt, &mut pos)?;
    if qtype != expected_qtype.code() {
      return Err(DnsError::MalformedPkt);
    }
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
    if class == CLASS_IN && rtype == expected_qtype.code() {
      on_record(rtype, &pkt[pos..end])?;
    }
    pos = end;
  }
  Ok((false, if answer_seen { min_ttl } else { 0 }))
}

/// Parses one reply datagram into its address records.
///
/// `expected_id` is the transaction identifier of the query that produced the
/// packet and `expected_qtype` selects the address family that is collected.
///
/// # Errors
///
/// Returns [`DnsError::MalformedPkt`] for a short or inconsistent packet,
/// [`DnsError::PointerLoop`] for an illegal compression pointer,
/// [`DnsError::NxDomain`] for `NXDOMAIN` and [`DnsError::ServerFail`] for every
/// other non-zero reply code.
pub fn decode_reply(pkt: &[u8], expected_id: u16, expected_qtype: QType) -> Result<DnsReply> {
  if expected_qtype == QType::Txt {
    return Err(DnsError::MalformedPkt);
  }
  let mut addr_li = AddrList::new();
  let (truncated, min_ttl) =
    parse_header_answer(pkt, expected_id, expected_qtype, |rtype, rdata| {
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
    })?;
  Ok(DnsReply {
    truncated,
    min_ttl,
    addr_li,
  })
}

/// Decodes UTF-8 `TXT` records from one RFC 1035 DNS reply packet.
///
/// # Errors
///
/// Returns [`DnsError::MalformedPkt`] for a short or inconsistent packet,
/// [`DnsError::PointerLoop`] for an illegal compression pointer,
/// [`DnsError::NxDomain`] for `NXDOMAIN` and [`DnsError::ServerFail`] for every
/// other non-zero reply code.
pub fn decode_txt_li(pkt: &[u8], expected_id: u16) -> Result<TxtReply> {
  let mut txt_li = Vec::new();
  let (truncated, min_ttl) = parse_header_answer(pkt, expected_id, QType::Txt, |_rtype, rdata| {
    decode_txt_rdata(rdata, &mut txt_li)
  })?;
  Ok(TxtReply {
    truncated,
    min_ttl,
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

/// Skips one possibly compressed name and returns the offset after it.
///
/// A pointer must move strictly backwards, so a cycle becomes a forward jump
/// after the first backward hop and is rejected before the jump budget can be
/// exhausted by a long chain.
fn skip_name(pkt: &[u8], start: usize) -> Result<usize> {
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
        if target >= pos {
          return Err(DnsError::PointerLoop);
        }
        jump_cnt += 1;
        if jump_cnt > MAX_PTR_JUMP {
          return Err(DnsError::PointerLoop);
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
