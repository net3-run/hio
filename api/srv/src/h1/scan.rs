//! Single-pass HTTP/1.1 request-head scanner.
//!
//! The scanner consumes one complete line per iteration, so a head that arrives
//! across several reads is visited once instead of once per read. Field names
//! and values stay as byte spans into the head buffer; no name or value is
//! copied into a `String`.

use core::{mem, str::from_utf8};

use memchr::memchr;
use smallvec::SmallVec;

use crate::{
  error::{Result, SrvError},
  http::{Method, Version},
};

/// Header spans kept inline before the list spills to the heap.
pub(crate) const INLINE_SPAN_CNT: usize = 8;

/// One byte of every 64-bit lane.
const SWAR_LO: u64 = 0x0101_0101_0101_0101;
/// High bit of every 64-bit lane.
const SWAR_HI: u64 = 0x8080_8080_8080_8080;
/// Low seven bits of every 64-bit lane.
const SWAR_LO7: u64 = 0x7F7F_7F7F_7F7F_7F7F;
/// Bits five, six and seven of every lane; a byte below `0x20` clears all of them.
const SWAR_CTL_MASK: u64 = 0xE0E0_E0E0_E0E0_E0E0;

/// Half-open byte range inside the backing request buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
  /// First byte.
  start: u32,
  /// One past the last byte.
  end: u32,
}

impl Span {
  /// Builds a span, rejecting a range no `u32` offset can address.
  #[inline]
  fn new(start: usize, end: usize) -> Result<Self> {
    let start = u32::try_from(start).map_err(|_| SrvError::HeadTooLarge)?;
    let end = u32::try_from(end).map_err(|_| SrvError::HeadTooLarge)?;
    Ok(Self { start, end })
  }

  /// Bytes of the span inside `raw`.
  #[inline]
  pub(crate) fn of<'a>(&self, raw: &'a [u8]) -> &'a [u8] {
    raw
      .get(self.start as usize..self.end as usize)
      .unwrap_or_default()
  }
}

/// Name and trimmed value spans of one header field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FieldSpan {
  /// Header name.
  pub(crate) name: Span,
  /// Trimmed header value.
  pub(crate) val: Span,
}

impl FieldSpan {
  /// Header name as a string.
  #[inline]
  pub(crate) fn name<'a>(&self, raw: &'a [u8]) -> &'a str {
    from_utf8(self.name.of(raw)).unwrap_or_default()
  }

  /// Trimmed header value as a string.
  #[inline]
  pub(crate) fn value<'a>(&self, raw: &'a [u8]) -> &'a str {
    from_utf8(self.val.of(raw)).unwrap_or_default()
  }
}

/// Framing of the request body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyMode {
  /// No body follows.
  Empty,
  /// Exactly the given number of bytes follow.
  Length(u64),
  /// A `Transfer-Encoding: chunked` body follows.
  Chunked,
}

/// Compile-time membership table of the RFC 9110 `tchar` set.
const TCHAR: [bool; 256] = build_tchar();

/// Builds [`TCHAR`] once at compile time.
const fn build_tchar() -> [bool; 256] {
  let mut out = [false; 256];
  let mut i = 0usize;
  while i < 256 {
    out[i] = matches!(
      i as u8,
      b'!'
        | b'#'
        | b'$'
        | b'%'
        | b'&'
        | b'\''
        | b'*'
        | b'+'
        | b'-'
        | b'.'
        | b'^'
        | b'_'
        | b'`'
        | b'|'
        | b'~'
        | b'0'..=b'9'
        | b'a'..=b'z'
        | b'A'..=b'Z'
    );
    i += 1;
  }
  out
}

/// Whether `raw` is a non-empty RFC 9110 token.
#[inline]
pub(crate) fn is_token(raw: &[u8]) -> bool {
  !raw.is_empty() && raw.iter().all(|&byte| TCHAR[byte as usize])
}

/// Repeats one byte in every lane of a 64-bit word.
#[inline]
const fn swar_repeat(byte: u8) -> u64 {
  (byte as u64).wrapping_mul(SWAR_LO)
}

/// Returns a word whose high bit is set in every lane that is not `byte`.
#[inline]
const fn swar_ne_mask(word: u64, byte: u8) -> u64 {
  let lane = word ^ swar_repeat(byte);
  let low = (lane & SWAR_LO7).wrapping_add(SWAR_LO7);
  (lane | low) & SWAR_HI
}

/// Returns a word whose high bit is set in every lane that is `byte`.
#[inline]
const fn swar_eq_mask(word: u64, byte: u8) -> u64 {
  !swar_ne_mask(word, byte) & SWAR_HI
}

/// Returns the high bit of every lane holding a forbidden control byte.
#[inline]
const fn swar_bad_ctl_mask(word: u64, allow_tab: bool) -> u64 {
  let ctl = !swar_ne_mask(word & SWAR_CTL_MASK, 0) & SWAR_HI;
  let del = swar_eq_mask(word, 0x7F);
  let bad = ctl | del;
  if allow_tab {
    bad & !swar_eq_mask(word, b'\t')
  } else {
    bad
  }
}

/// Whether one byte is a forbidden control byte.
#[inline]
const fn is_bad_ctl(byte: u8, allow_tab: bool) -> bool {
  (byte < 0x20 && !(allow_tab && byte == b'\t')) || byte == 0x7F
}

/// Whether `raw` holds a forbidden control byte, HTAB included.
#[inline]
pub(crate) fn has_bad_ctl(raw: &[u8]) -> bool {
  has_bad_ctl_impl(raw, false)
}

/// Whether `raw` holds a forbidden control byte, allowing HTAB.
#[inline]
pub(crate) fn has_bad_field_ctl(raw: &[u8]) -> bool {
  has_bad_ctl_impl(raw, true)
}

/// Shared word-at-a-time control-byte scan.
#[inline]
fn has_bad_ctl_impl(raw: &[u8], allow_tab: bool) -> bool {
  let mut idx = 0usize;
  while idx + 8 <= raw.len() {
    // SAFETY: `idx + 8 <= raw.len()`, so the eight bytes starting at
    // `raw.as_ptr().add(idx)` lie inside the slice allocation, and
    // `read_unaligned` accepts any address.
    let word = unsafe { raw.as_ptr().add(idx).cast::<u64>().read_unaligned() };
    if swar_bad_ctl_mask(u64::from_le(word), allow_tab) != 0 {
      return true;
    }
    idx += 8;
  }
  raw[idx..].iter().any(|&byte| is_bad_ctl(byte, allow_tab))
}

/// Returns the index of the first line feed.
#[inline]
pub(crate) fn find_lf(raw: &[u8]) -> Option<usize> {
  memchr(b'\n', raw)
}

/// Returns the index of the first colon.
#[inline]
fn find_colon(raw: &[u8]) -> Option<usize> {
  memchr(b':', raw)
}

/// One header line split into its name, trimmed value and offsets.
struct Field<'a> {
  /// Colon offset inside the line.
  colon: usize,
  /// Validated header name.
  name: &'a [u8],
  /// Trimmed header value.
  val: &'a [u8],
  /// Offset of the trimmed value inside the raw value.
  val_start: usize,
}

/// Splits and validates one field line.
fn field_split(line: &[u8]) -> Result<Field<'_>> {
  if matches!(line.first(), Some(b' ' | b'\t')) {
    return Err(SrvError::BadRequest("obsolete line folding"));
  }
  let Some(colon) = find_colon(line) else {
    return Err(SrvError::BadRequest("header line has no colon"));
  };
  let name = &line[..colon];
  if name.is_empty() {
    return Err(SrvError::BadRequest("empty header name"));
  }
  if matches!(name.last(), Some(b' ' | b'\t')) {
    return Err(SrvError::BadRequest("whitespace before the colon"));
  }
  if !is_token(name) {
    return Err(SrvError::BadRequest("invalid header name"));
  }
  let raw_val = &line[colon + 1..];
  let val_start = raw_val
    .iter()
    .position(|&byte| byte != b' ' && byte != b'\t')
    .unwrap_or(raw_val.len());
  let rest = &raw_val[val_start..];
  let val_end = rest
    .iter()
    .rposition(|&byte| byte != b' ' && byte != b'\t')
    .map_or(0, |pos| pos + 1);
  let val = &rest[..val_end];
  if has_bad_field_ctl(val) {
    return Err(SrvError::BadRequest("control byte in a header value"));
  }
  if from_utf8(val).is_err() {
    return Err(SrvError::BadRequest("header value is not UTF-8"));
  }
  Ok(Field {
    colon,
    name,
    val,
    val_start,
  })
}

/// Validates one trailer field and rejects a framing field inside the section.
pub(crate) fn check_trailer(line: &[u8]) -> Result<()> {
  let field = field_split(line)?;
  if field.name.eq_ignore_ascii_case(b"content-length")
    || field.name.eq_ignore_ascii_case(b"transfer-encoding")
  {
    return Err(SrvError::BadRequest("framing field in a trailer section"));
  }
  Ok(())
}

/// Trims leading and trailing SP and HTAB.
fn trim_ows(raw: &[u8]) -> &[u8] {
  let start = raw
    .iter()
    .position(|&byte| byte != b' ' && byte != b'\t')
    .unwrap_or(raw.len());
  let end = raw
    .iter()
    .rposition(|&byte| byte != b' ' && byte != b'\t')
    .map_or(start, |pos| pos + 1);
  &raw[start..end]
}

/// Completed result of one request-head scan.
pub(crate) struct HeadMeta {
  /// Bytes of the head, blank line included.
  pub(crate) head_len: usize,
  /// Protocol version.
  pub(crate) version: Version,
  /// Parsed method.
  pub(crate) method: Method,
  /// Method span.
  pub(crate) method_span: Span,
  /// Request-target span.
  pub(crate) target: Span,
  /// Whether the connection may carry another request.
  pub(crate) keep_alive: bool,
  /// Framing of the following body.
  pub(crate) body: BodyMode,
  /// Field spans in wire order.
  pub(crate) field_li: SmallVec<[FieldSpan; INLINE_SPAN_CNT]>,
}

/// Limits and incremental state of one request-head scan.
pub(crate) struct HeadScan {
  /// Largest accepted head.
  max_head_len: usize,
  /// Largest accepted field count.
  max_header_cnt: usize,
  /// Bytes already consumed as complete lines.
  line_start: usize,
  /// Number of complete lines consumed so far.
  line_cnt: usize,
  /// Parsed version.
  version: Version,
  /// Parsed method.
  method: Method,
  /// Method span.
  method_span: Span,
  /// Request-target span.
  target: Span,
  /// Field spans.
  field_li: SmallVec<[FieldSpan; INLINE_SPAN_CNT]>,
  /// Field count of the head.
  header_cnt: usize,
  /// Last accepted `Content-Length`, if any.
  content_len: Option<u64>,
  /// Whether any `Transfer-Encoding` field was seen.
  te_present: bool,
  /// Whether a `chunked` coding was seen.
  te_chunked: bool,
  /// Whether a `Host` field was seen.
  host: bool,
  /// Whether `Connection: close` was seen.
  conn_close: bool,
  /// Whether `Connection: keep-alive` was seen.
  conn_keep_alive: bool,
}

impl HeadScan {
  /// Starts a scan with explicit limits.
  pub(crate) fn new(max_head_len: usize, max_header_cnt: usize) -> Self {
    Self {
      max_head_len,
      max_header_cnt,
      line_start: 0,
      line_cnt: 0,
      version: Version::Http11,
      method: Method::Other,
      method_span: Span { start: 0, end: 0 },
      target: Span { start: 0, end: 0 },
      field_li: SmallVec::new(),
      header_cnt: 0,
      content_len: None,
      te_present: false,
      te_chunked: false,
      host: false,
      conn_close: false,
      conn_keep_alive: false,
    }
  }

  /// Consumes every complete line in `raw` and returns the head once the blank
  /// line arrives.
  pub(crate) fn feed(&mut self, raw: &[u8]) -> Result<Option<HeadMeta>> {
    loop {
      let Some(rel) = find_lf(&raw[self.line_start..]) else {
        if raw.len() > self.max_head_len {
          return Err(SrvError::HeadTooLarge);
        }
        return Ok(None);
      };
      let lf = self.line_start + rel;
      if lf == self.line_start || raw[lf - 1] != b'\r' {
        return Err(SrvError::BadRequest("line is not terminated by CRLF"));
      }
      let start = self.line_start;
      self.line_start = lf + 1;
      if self.line_cnt == 0 {
        self.parse_start_line(&raw[start..lf - 1], start)?;
        self.line_cnt = 1;
        continue;
      }
      let line = &raw[start..lf - 1];
      if line.is_empty() {
        if self.line_start > self.max_head_len {
          return Err(SrvError::HeadTooLarge);
        }
        return self.finish().map(Some);
      }
      self.parse_field(line, start)?;
      if self.line_start > self.max_head_len {
        return Err(SrvError::HeadTooLarge);
      }
    }
  }

  /// Parses `METHOD SP request-target SP HTTP/1.x`.
  fn parse_start_line(&mut self, line: &[u8], start: usize) -> Result<()> {
    if has_bad_ctl(line) {
      return Err(SrvError::BadRequest("control byte in the request line"));
    }
    let Some(sp1) = memchr(b' ', line) else {
      return Err(SrvError::BadRequest("malformed request line"));
    };
    let rest = &line[sp1 + 1..];
    let Some(sp2) = memchr(b' ', rest) else {
      return Err(SrvError::BadRequest("malformed request line"));
    };
    let method = &line[..sp1];
    if !is_token(method) {
      return Err(SrvError::BadRequest("invalid method token"));
    }
    let target = &rest[..sp2];
    if target.is_empty() || target.contains(&b' ') {
      return Err(SrvError::BadRequest("invalid request target"));
    }
    if from_utf8(target).is_err() {
      return Err(SrvError::BadRequest("request target is not UTF-8"));
    }
    let version = match &rest[sp2 + 1..] {
      b"HTTP/1.1" => Version::Http11,
      b"HTTP/1.0" => Version::Http10,
      _ => return Err(SrvError::BadRequest("unsupported HTTP version")),
    };
    self.method = Method::from_bytes(method);
    self.method_span = Span::new(start, start + method.len())?;
    let target_start = start + sp1 + 1;
    self.target = Span::new(target_start, target_start + target.len())?;
    self.version = version;
    Ok(())
  }

  /// Parses one field line and folds its framing meaning in.
  fn parse_field(&mut self, line: &[u8], start: usize) -> Result<()> {
    let field = field_split(line)?;
    let name_end = start + field.colon;
    let val_start = start + field.colon + 1 + field.val_start;
    self.field_li.push(FieldSpan {
      name: Span::new(start, name_end)?,
      val: Span::new(val_start, val_start + field.val.len())?,
    });
    self.header_cnt += 1;
    if self.header_cnt > self.max_header_cnt {
      return Err(SrvError::HeadTooLarge);
    }
    let name = field.name;
    match name.len() {
      14 if name.eq_ignore_ascii_case(b"content-length") => self.take_content_len(field.val),
      17 if name.eq_ignore_ascii_case(b"transfer-encoding") => {
        self.take_transfer_encoding(field.val)
      }
      10 if name.eq_ignore_ascii_case(b"connection") => self.take_connection(field.val),
      4 if name.eq_ignore_ascii_case(b"host") => {
        if self.host {
          return Err(SrvError::BadRequest("duplicate Host field"));
        }
        if field.val.is_empty() {
          return Err(SrvError::BadRequest("empty Host field"));
        }
        self.host = true;
        Ok(())
      }
      _ => Ok(()),
    }
  }

  /// Folds one `Content-Length` value in, rejecting every duplicate.
  fn take_content_len(&mut self, val: &[u8]) -> Result<()> {
    if val.is_empty() {
      return Err(SrvError::BadRequest("invalid Content-Length"));
    }
    let mut len = 0u64;
    for &byte in val {
      if !byte.is_ascii_digit() {
        return Err(SrvError::BadRequest("invalid Content-Length"));
      }
      len = len
        .checked_mul(10)
        .and_then(|cur| cur.checked_add(u64::from(byte - b'0')))
        .ok_or(SrvError::BadRequest("Content-Length overflows u64"))?;
    }
    if self.content_len.is_some() {
      return Err(SrvError::BadRequest("duplicate Content-Length"));
    }
    self.content_len = Some(len);
    Ok(())
  }

  /// Folds one `Transfer-Encoding` value in.
  ///
  /// Requests accept exactly one `chunked` coding and nothing else: a coding
  /// this server does not decode would move the message boundary, so it is
  /// rejected instead of guessed.
  fn take_transfer_encoding(&mut self, val: &[u8]) -> Result<()> {
    self.te_present = true;
    for token in val.split(|&byte| byte == b',') {
      let token = trim_ows(token);
      if !is_token(token) {
        return Err(SrvError::BadRequest("invalid Transfer-Encoding"));
      }
      if token.eq_ignore_ascii_case(b"chunked") {
        if self.te_chunked {
          return Err(SrvError::BadRequest("duplicate chunked coding"));
        }
        self.te_chunked = true;
      } else {
        return Err(SrvError::Unsupported("transfer coding other than chunked"));
      }
    }
    Ok(())
  }

  /// Folds one `Connection` value in.
  fn take_connection(&mut self, val: &[u8]) -> Result<()> {
    for token in val.split(|&byte| byte == b',') {
      let token = trim_ows(token);
      if !is_token(token) {
        return Err(SrvError::BadRequest("invalid Connection field"));
      }
      if token.eq_ignore_ascii_case(b"close") {
        self.conn_close = true;
      } else if token.eq_ignore_ascii_case(b"keep-alive") {
        self.conn_keep_alive = true;
      }
    }
    Ok(())
  }

  /// Resolves framing and persistence once the blank line is reached.
  fn finish(&mut self) -> Result<HeadMeta> {
    if self.te_present && self.content_len.is_some() {
      return Err(SrvError::BadRequest(
        "both Content-Length and Transfer-Encoding",
      ));
    }
    if self.version == Version::Http11 && !self.host {
      return Err(SrvError::BadRequest("missing Host field"));
    }
    if self.version == Version::Http10 && self.te_present {
      return Err(SrvError::BadRequest("Transfer-Encoding requires HTTP/1.1"));
    }
    let body = if self.te_chunked {
      BodyMode::Chunked
    } else {
      match self.content_len {
        None | Some(0) => BodyMode::Empty,
        Some(len) => BodyMode::Length(len),
      }
    };
    let keep_alive = match self.version {
      Version::Http11 => !self.conn_close,
      Version::Http10 => self.conn_keep_alive && !self.conn_close,
    };
    Ok(HeadMeta {
      head_len: self.line_start,
      version: self.version,
      method: self.method,
      method_span: self.method_span,
      target: self.target,
      keep_alive,
      body,
      field_li: mem::take(&mut self.field_li),
    })
  }
}
