//! SWAR scanner kernel, head parser and field-line grammar.

use core::{mem, str::from_utf8};

use memchr::memchr;
use smallvec::SmallVec;

use super::{
  INLINE_SPAN_CNT, TXT_BAD_NAME, TXT_BAD_VALUE, TXT_BARE_LF,
  head::{BodyMode, H1Cfg, Version},
};
use crate::error::{ReqError, Result};

/// One byte of every 64-bit lane.
const SWAR_LO: u64 = 0x0101_0101_0101_0101;
/// High bit of every 64-bit lane.
const SWAR_HI: u64 = 0x8080_8080_8080_8080;
/// Low seven bits of every 64-bit lane.
const SWAR_LO7: u64 = 0x7F7F_7F7F_7F7F_7F7F;
/// Bits five, six and seven of every lane; a byte below `0x20` clears all of them.
const SWAR_CTL_MASK: u64 = 0xE0E0_E0E0_E0E0_E0E0;

/// Text of an obsolete folded header line.
const TXT_OBS_FOLD: &str = "obsolete line folding";
/// Text of a header line without a colon.
const TXT_NO_COLON: &str = "header line has no colon";
/// Text of an empty header name.
const TXT_EMPTY_NAME: &str = "empty header name";
/// Text of whitespace between a header name and its colon.
const TXT_WS_BEFORE_COLON: &str = "whitespace before the colon";
/// Text of a header value that is not UTF-8.
const TXT_VALUE_UTF8: &str = "header value is not UTF-8";
/// Text of a malformed `Content-Length`.
const TXT_BAD_CL: &str = "invalid Content-Length";
/// Text of two `Content-Length` fields with different values.
const TXT_CL_MISMATCH: &str = "conflicting Content-Length fields";
/// Text of a message that carries both `Content-Length` and
/// `Transfer-Encoding`.
const TXT_CL_AND_TE: &str = "both Content-Length and Transfer-Encoding";
/// Text of an unsupported transfer coding.
const TXT_BAD_TE: &str = "unsupported Transfer-Encoding";
/// Text of a second `chunked` coding.
const TXT_DUP_CHUNKED: &str = "duplicate chunked coding";
/// Text of a transfer coding this client cannot decode.
const TXT_TE_CODING: &str = "transfer coding other than chunked";
/// Text of a malformed `Connection` field.
const TXT_BAD_CONNECTION: &str = "invalid Connection field";
/// Text of a malformed status line.
const TXT_BAD_STATUS_LINE: &str = "malformed status line";

/// Repeats one byte in every lane of a 64-bit word.
#[inline]
const fn swar_repeat(byte: u8) -> u64 {
  (byte as u64).wrapping_mul(SWAR_LO)
}

/// Returns a word whose high bit is set in every lane that is not `byte`.
#[inline]
const fn swar_ne_mask(word: u64, byte: u8) -> u64 {
  let lane = word ^ swar_repeat(byte);
  // Adding `0x7F` to the low seven bits stays below `0x100`, so no carry
  // crosses a lane. A lane holding `byte` keeps its high bit clear.
  let low = (lane & SWAR_LO7).wrapping_add(SWAR_LO7);
  (lane | low) & SWAR_HI
}

/// Returns a word whose high bit is set in every lane that is `byte`.
#[inline]
const fn swar_eq_mask(word: u64, byte: u8) -> u64 {
  !swar_ne_mask(word, byte) & SWAR_HI
}

/// Returns the high bit of every lane that is a forbidden control byte.
///
/// A byte below `0x20` clears bits five, six and seven, so the masked word has
/// a zero lane exactly there. `allow_tab` exempts HTAB, which RFC 9110 permits
/// inside a field value; CR, LF and NUL stay forbidden in both modes.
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

/// Returns the index of the first `needle`.
///
/// The caller owns the semantics of the found byte: [`find_lf`] hands the
/// index to the parser, which rejects a line feed that is not preceded by a
/// carriage return.
#[inline]
pub fn find_byte(raw: &[u8], needle: u8) -> Option<usize> {
  memchr(needle, raw)
}

/// Returns the index of the first line feed.
///
/// Every head and chunk line must end in CRLF; the parser checks the byte
/// before the returned index and rejects a bare CR elsewhere with
/// [`has_bad_ctl`].
#[inline]
pub fn find_lf(raw: &[u8]) -> Option<usize> {
  find_byte(raw, b'\n')
}

/// Returns the index of the first colon.
#[inline]
pub fn find_colon(raw: &[u8]) -> Option<usize> {
  find_byte(raw, b':')
}

/// Whether `raw` holds a forbidden control byte, HTAB included.
///
/// Every byte below `0x20`, the DEL byte and therefore CR, LF and NUL are
/// rejected. This is the mode used for a start line and an outbound method.
#[inline]
pub fn has_bad_ctl(raw: &[u8]) -> bool {
  has_bad_ctl_impl(raw, false)
}

/// Whether `raw` holds a forbidden control byte, allowing HTAB.
///
/// RFC 9110 lets a field value carry HTAB between visible characters, but CR,
/// LF and NUL stay forbidden so a value can never inject a line break.
#[inline]
pub fn has_bad_field_ctl(raw: &[u8]) -> bool {
  has_bad_ctl_impl(raw, true)
}

/// Shared word-at-a-time control-byte scan.
#[inline]
fn has_bad_ctl_impl(raw: &[u8], allow_tab: bool) -> bool {
  let mut idx = 0usize;
  while idx + 8 <= raw.len() {
    // SAFETY: `idx + 8 <= raw.len()`, so the eight bytes starting at
    // `raw.as_ptr().add(idx)` lie inside the slice's allocation, and
    // `read_unaligned` accepts any address.
    let word = unsafe { raw.as_ptr().add(idx).cast::<u64>().read_unaligned() };
    if swar_bad_ctl_mask(u64::from_le(word), allow_tab) != 0 {
      return true;
    }
    idx += 8;
  }
  raw[idx..].iter().any(|&byte| is_bad_ctl(byte, allow_tab))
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

/// Whether one byte belongs to the RFC 9110 `tchar` set.
#[inline]
pub const fn is_tchar(byte: u8) -> bool {
  TCHAR[byte as usize]
}

/// Whether `raw` is a non-empty RFC 9110 token.
#[inline]
pub fn is_token(raw: &[u8]) -> bool {
  // The table lookup has no branch and lets the compiler vectorize the scan.
  !raw.is_empty() && raw.iter().all(|&byte| TCHAR[byte as usize])
}

/// Half-open byte range inside the backing head buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
  /// First byte.
  start: u32,
  /// One past the last byte.
  end: u32,
}

impl Span {
  /// Builds a span, rejecting a range that no `u32` offset can address.
  #[inline]
  fn new(start: usize, end: usize) -> Result<Self> {
    let start = u32::try_from(start).map_err(|_| ReqError::BodyTooLarge)?;
    let end = u32::try_from(end).map_err(|_| ReqError::BodyTooLarge)?;
    Ok(Self { start, end })
  }

  /// Bytes of the span inside `raw`.
  ///
  /// A `raw` shorter than the span yields an empty slice instead of panicking,
  /// so a caller that pairs a span with the wrong head fails closed.
  #[inline]
  fn of<'a>(&self, raw: &'a [u8]) -> &'a [u8] {
    raw
      .get(self.start as usize..self.end as usize)
      .unwrap_or_default()
  }

  /// First byte offset.
  #[inline]
  pub const fn start(self) -> u32 {
    self.start
  }

  /// One past the last byte offset.
  #[inline]
  pub const fn end(self) -> u32 {
    self.end
  }
}

/// Name and value span of one parsed header field.
///
/// The spans index the backing buffer of the `Head` that produced them, so a
/// field costs sixteen bytes and no allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeaderSpan {
  /// Header name.
  name: Span,
  /// Trimmed header value.
  val: Span,
}

impl HeaderSpan {
  /// Header name as a string.
  ///
  /// The parser validates a name as an ASCII token. The check repeats here
  /// because a caller may pair the span with a different buffer; a mismatched
  /// buffer yields an empty string instead of undefined behaviour.
  #[inline]
  pub fn name<'a>(&self, raw: &'a [u8]) -> &'a str {
    from_utf8(self.name.of(raw)).unwrap_or_default()
  }

  /// Trimmed header value as a string.
  ///
  /// The parser rejects a value that is not UTF-8; a caller that pairs the span
  /// with a different buffer receives an empty string.
  #[inline]
  pub fn value<'a>(&self, raw: &'a [u8]) -> &'a str {
    from_utf8(self.val.of(raw)).unwrap_or_default()
  }

  /// Name span inside the backing buffer.
  #[inline]
  pub const fn name_span(&self) -> Span {
    self.name
  }
}

/// Result of one completed head scan.
pub(super) struct HeadMeta {
  /// Bytes of the head, blank line included.
  pub(super) head_len: usize,
  /// Protocol version.
  pub(super) version: Version,
  /// Three-digit status code.
  pub(super) status: u16,
  /// Whether the connection may carry another message.
  pub(super) keep_alive: bool,
  /// Framing of the following body.
  pub(super) body: BodyMode,
  /// Field spans.
  pub(super) span_li: SmallVec<[HeaderSpan; INLINE_SPAN_CNT]>,
}

/// Incremental head parser that never rescans a byte.
///
/// [`HeadScan::feed`] consumes one complete line per iteration, so a head that
/// arrives across short reads is parsed once in total rather than once per
/// read.
pub(super) struct HeadScan {
  /// Parser limits.
  cfg: H1Cfg,
  /// Whether the request that produced the response used HEAD.
  is_head: bool,
  /// Bytes of the buffer already consumed as complete lines.
  line_start: usize,
  /// Number of complete lines consumed so far.
  line_cnt: usize,
  /// Parsed version.
  version: Version,
  /// Parsed status code.
  status: u16,
  /// Field spans relative to the start of the head.
  span_li: SmallVec<[HeaderSpan; INLINE_SPAN_CNT]>,
  /// Field count of the head.
  header_cnt: usize,
  /// Last accepted `Content-Length`, if any.
  content_len: Option<u64>,
  /// Whether any `Transfer-Encoding` field was seen.
  te_present: bool,
  /// Whether a `chunked` coding was seen.
  te_chunked: bool,
  /// Whether a coding this client cannot decode was seen.
  te_other: bool,
  /// Whether `Connection: close` was seen.
  conn_close: bool,
  /// Whether `Connection: keep-alive` was seen.
  conn_keep_alive: bool,
}

impl HeadScan {
  /// Starts a scan of one response head.
  pub(super) fn new(is_head: bool, cfg: H1Cfg) -> Self {
    Self {
      cfg,
      is_head,
      line_start: 0,
      line_cnt: 0,
      version: Version::Http11,
      status: 0,
      span_li: SmallVec::new(),
      header_cnt: 0,
      content_len: None,
      te_present: false,
      te_chunked: false,
      te_other: false,
      conn_close: false,
      conn_keep_alive: false,
    }
  }

  /// Consumes every complete line in `raw`, returning the head once its blank
  /// line arrives.
  ///
  /// `raw` must start at the head start and may grow between calls; the scan
  /// keeps its cursor, so no byte is visited twice.
  pub(super) fn feed(&mut self, raw: &[u8]) -> Result<Option<HeadMeta>> {
    loop {
      let Some(rel) = find_lf(&raw[self.line_start..]) else {
        if raw.len() > self.cfg.max_head_len() {
          return Err(ReqError::BodyTooLarge);
        }
        return Ok(None);
      };
      let lf = self.line_start + rel;
      if lf == self.line_start || raw[lf - 1] != b'\r' {
        return Err(ReqError::Smuggling(TXT_BARE_LF));
      }
      let start = self.line_start;
      self.line_start = lf + 1;
      if self.line_cnt == 0 {
        self.parse_start_line(&raw[start..lf - 1])?;
        self.line_cnt = 1;
        continue;
      }
      let line = &raw[start..lf - 1];
      if line.is_empty() {
        if self.line_start > self.cfg.max_head_len() {
          return Err(ReqError::BodyTooLarge);
        }
        return self.finish().map(Some);
      }
      self.parse_header(line, start)?;
      if self.line_start > self.cfg.max_head_len() {
        return Err(ReqError::BodyTooLarge);
      }
    }
  }

  /// Parses `HTTP/1.x SP status [SP reason]`.
  fn parse_start_line(&mut self, line: &[u8]) -> Result<()> {
    if line.len() < 12 || &line[..7] != b"HTTP/1." {
      return Err(ReqError::H1(TXT_BAD_STATUS_LINE));
    }
    self.version = match line[7] {
      b'0' => Version::Http10,
      b'1' => Version::Http11,
      _ => return Err(ReqError::H1(TXT_BAD_STATUS_LINE)),
    };
    if line[8] != b' ' {
      return Err(ReqError::H1(TXT_BAD_STATUS_LINE));
    }
    let mut status = 0u16;
    for &byte in &line[9..12] {
      if !byte.is_ascii_digit() {
        return Err(ReqError::InvalidStatus);
      }
      status = status * 10 + u16::from(byte - b'0');
    }
    if !(100..=599).contains(&status) {
      return Err(ReqError::InvalidStatus);
    }
    match line.get(12) {
      None => {}
      Some(b' ') => {
        if has_bad_field_ctl(&line[13..]) {
          return Err(ReqError::Smuggling(TXT_BAD_STATUS_LINE));
        }
      }
      Some(_) => return Err(ReqError::H1(TXT_BAD_STATUS_LINE)),
    }
    self.status = status;
    Ok(())
  }

  /// Parses one field line and folds its framing meaning in.
  fn parse_header(&mut self, line: &[u8], start: usize) -> Result<()> {
    let field = field_split(line)?;
    let name_end = start + field.colon;
    let val_start = start + field.colon + 1 + field.val_start;
    let name_span = Span::new(start, name_end)?;
    let val_span = Span::new(val_start, val_start + field.val.len())?;
    self.span_li.push(HeaderSpan {
      name: name_span,
      val: val_span,
    });
    self.header_cnt += 1;
    if self.header_cnt > self.cfg.max_header_cnt() {
      return Err(ReqError::BodyTooLarge);
    }
    let name = field.name;
    // Dispatch on the length first so a common unrelated field never runs the
    // case-insensitive comparison.
    match name.len() {
      14 if name.eq_ignore_ascii_case(b"content-length") => self.take_content_len(field.val),
      17 if name.eq_ignore_ascii_case(b"transfer-encoding") => {
        self.take_transfer_encoding(field.val)
      }
      10 if name.eq_ignore_ascii_case(b"connection") => self.take_connection(field.val),
      _ => Ok(()),
    }
  }

  /// Folds one `Content-Length` value in.
  fn take_content_len(&mut self, val: &[u8]) -> Result<()> {
    if val.is_empty() {
      return Err(ReqError::Smuggling(TXT_BAD_CL));
    }
    let mut len = 0u64;
    for &byte in val {
      if !byte.is_ascii_digit() {
        return Err(ReqError::Smuggling(TXT_BAD_CL));
      }
      len = len
        .checked_mul(10)
        .and_then(|cur| cur.checked_add(u64::from(byte - b'0')))
        .ok_or(ReqError::Smuggling(TXT_BAD_CL))?;
    }
    match self.content_len {
      Some(prev) if prev != len => Err(ReqError::Smuggling(TXT_CL_MISMATCH)),
      _ => {
        self.content_len = Some(len);
        Ok(())
      }
    }
  }

  /// Folds one `Transfer-Encoding` value in.
  ///
  /// RFC 9112 section 6.1 puts `chunked` last and allows a coding before it,
  /// such as `gzip, chunked`, so a preceding coding is legal wire syntax and is
  /// remembered rather than rejected: the body is still framed by `chunked`,
  /// and `finish` reports that this client decodes no such coding. A coding
  /// after `chunked` would move the message boundary, so it stays a smuggling
  /// rejection.
  fn take_transfer_encoding(&mut self, val: &[u8]) -> Result<()> {
    self.te_present = true;
    for token in val.split(|&byte| byte == b',') {
      let token = trim_ows(token);
      if !is_token(token) {
        return Err(ReqError::Smuggling(TXT_BAD_TE));
      }
      if token.eq_ignore_ascii_case(b"chunked") {
        if self.te_chunked {
          return Err(ReqError::Smuggling(TXT_DUP_CHUNKED));
        }
        self.te_chunked = true;
      } else if self.te_chunked {
        return Err(ReqError::Smuggling(TXT_BAD_TE));
      } else {
        self.te_other = true;
      }
    }
    Ok(())
  }

  /// Folds one `Connection` value in.
  fn take_connection(&mut self, val: &[u8]) -> Result<()> {
    for token in val.split(|&byte| byte == b',') {
      let token = trim_ows(token);
      if !is_token(token) {
        return Err(ReqError::InvalidHeader(TXT_BAD_CONNECTION));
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
      return Err(ReqError::Smuggling(TXT_CL_AND_TE));
    }
    if self.te_other {
      return Err(ReqError::Unsupported(TXT_TE_CODING));
    }
    let keep_alive = match self.version {
      Version::Http11 => !self.conn_close,
      Version::Http10 => self.conn_keep_alive && !self.conn_close,
    };
    let body = if self.is_head || self.status < 200 || self.status == 204 || self.status == 304 {
      BodyMode::Empty
    } else if self.te_chunked {
      BodyMode::Chunked
    } else if let Some(len) = self.content_len {
      if len == 0 {
        BodyMode::Empty
      } else {
        BodyMode::Length(len)
      }
    } else {
      BodyMode::Eof
    };
    let keep_alive = keep_alive && body != BodyMode::Eof;
    Ok(HeadMeta {
      head_len: self.line_start,
      version: self.version,
      status: self.status,
      keep_alive,
      body,
      span_li: mem::take(&mut self.span_li),
    })
  }
}

/// One header line split into its name, trimmed value and offsets.
pub(super) struct Field<'a> {
  /// Colon offset inside the line.
  pub(super) colon: usize,
  /// Validated header name.
  pub(super) name: &'a [u8],
  /// Trimmed header value.
  pub(super) val: &'a [u8],
  /// Offset of the trimmed value inside the raw value.
  pub(super) val_start: usize,
}

/// Splits and validates one field line.
pub(super) fn field_split(line: &[u8]) -> Result<Field<'_>> {
  if matches!(line.first(), Some(b' ' | b'\t')) {
    return Err(ReqError::Smuggling(TXT_OBS_FOLD));
  }
  let Some(colon) = find_colon(line) else {
    return Err(ReqError::H1(TXT_NO_COLON));
  };
  let name = &line[..colon];
  if name.is_empty() {
    return Err(ReqError::Smuggling(TXT_EMPTY_NAME));
  }
  if matches!(name.last(), Some(b' ' | b'\t')) {
    return Err(ReqError::Smuggling(TXT_WS_BEFORE_COLON));
  }
  if !is_token(name) {
    return Err(ReqError::InvalidHeader(TXT_BAD_NAME));
  }
  let raw_val = &line[colon + 1..];
  let val_start = raw_val
    .iter()
    .position(|&byte| byte != b' ' && byte != b'\t')
    .unwrap_or(raw_val.len());
  // Trim the trailing OWS from the already-trimmed front instead of rescanning
  // the leading run a second time.
  let rest = &raw_val[val_start..];
  let val_end = rest
    .iter()
    .rposition(|&byte| byte != b' ' && byte != b'\t')
    .map_or(0, |pos| pos + 1);
  let val = &rest[..val_end];
  if has_bad_field_ctl(val) {
    return Err(ReqError::Smuggling(TXT_BAD_VALUE));
  }
  if from_utf8(val).is_err() {
    return Err(ReqError::InvalidHeader(TXT_VALUE_UTF8));
  }
  Ok(Field {
    colon,
    name,
    val,
    val_start,
  })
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
