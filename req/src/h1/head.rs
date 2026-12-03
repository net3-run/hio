//! Parsed response head, protocol version and parser limits.

use core::fmt::{Debug, Formatter, Result as FmtResult};

use hio_buf::LocalBuf;
use smallvec::SmallVec;

use super::{
  HeaderRef, INLINE_SPAN_CNT,
  scan::{HeadMeta, HeadScan, HeaderSpan},
};
use crate::error::{ReqError, Result};

/// Default ceiling of one message head, trailer section included.
const DEFAULT_MAX_HEAD_LEN: usize = 64 * 1024;
/// Default ceiling of the field count of one message head.
const DEFAULT_MAX_HEADER_CNT: usize = 128;
/// Default read size requested from the transport.
const DEFAULT_READ_CHUNK: usize = 8 * 1024;

/// Text of a head that ends before its blank line.
const TXT_UNTERMINATED: &str = "unterminated message head";

/// Protocol version of a parsed message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
  /// HTTP/1.0.
  Http10,
  /// HTTP/1.1.
  Http11,
}

/// Framing of the body that follows a head.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyMode {
  /// No body follows.
  Empty,
  /// Exactly the given number of bytes follow.
  Length(u64),
  /// A `Transfer-Encoding: chunked` body follows.
  Chunked,
  /// The body lasts until the peer closes the stream.
  Eof,
}

/// Parser limits of one connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct H1Cfg {
  /// Largest accepted message head, trailer section included.
  max_head_len: usize,
  /// Largest accepted field count of one head or trailer section.
  max_header_cnt: usize,
  /// Bytes requested from the transport per read.
  read_chunk: usize,
}

impl H1Cfg {
  /// Limits with the crate defaults.
  #[inline]
  pub const fn new() -> Self {
    Self {
      max_head_len: DEFAULT_MAX_HEAD_LEN,
      max_header_cnt: DEFAULT_MAX_HEADER_CNT,
      read_chunk: DEFAULT_READ_CHUNK,
    }
  }

  /// Replaces the head-size ceiling.
  #[inline]
  pub const fn with_max_head_len(mut self, len: usize) -> Self {
    self.max_head_len = len;
    self
  }

  /// Replaces the field-count ceiling.
  #[inline]
  pub const fn with_max_header_cnt(mut self, cnt: usize) -> Self {
    self.max_header_cnt = cnt;
    self
  }

  /// Replaces the read size; zero is promoted to one byte so a read never
  /// reports a false end of input.
  #[inline]
  pub const fn with_read_chunk(mut self, len: usize) -> Self {
    self.read_chunk = if len == 0 { 1 } else { len };
    self
  }

  /// Largest accepted message head.
  #[inline]
  pub const fn max_head_len(&self) -> usize {
    self.max_head_len
  }

  /// Largest accepted field count.
  #[inline]
  pub const fn max_header_cnt(&self) -> usize {
    self.max_header_cnt
  }

  /// Bytes requested from the transport per read.
  #[inline]
  pub const fn read_chunk(&self) -> usize {
    self.read_chunk
  }
}

impl Default for H1Cfg {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// Parsed response head that owns its backing bytes.
pub struct Head {
  /// Backing storage of every name and value.
  raw: LocalBuf,
  /// Protocol version.
  version: Version,
  /// Three-digit status code.
  status: u16,
  /// Whether the connection may carry another message.
  keep_alive: bool,
  /// Framing of the following body.
  body: BodyMode,
  /// Field spans into `raw`.
  span_li: SmallVec<[HeaderSpan; INLINE_SPAN_CNT]>,
}

impl Head {
  /// Builds a head from its backing bytes and a completed scan.
  pub(super) fn new(raw: LocalBuf, meta: HeadMeta) -> Self {
    Self {
      raw,
      version: meta.version,
      status: meta.status,
      keep_alive: meta.keep_alive,
      body: meta.body,
      span_li: meta.span_li,
    }
  }

  /// Parses `raw` as one complete response head.
  ///
  /// Bytes after the blank line are ignored and stay outside every span. Field
  /// values must be UTF-8, so a stray `obs-text` byte that is not part of a
  /// UTF-8 sequence is rejected; names are ASCII tokens by grammar.
  ///
  /// # Errors
  ///
  /// Returns the same framing, grammar and smuggling errors as
  /// [`H1Conn::read_head`](super::H1Conn::read_head), plus [`ReqError::H1`] when no blank line terminates
  /// the buffer.
  pub fn parse(raw: LocalBuf, is_head: bool) -> Result<Self> {
    let mut scan = HeadScan::new(is_head, H1Cfg::new());
    let Some(meta) = scan.feed(&raw)? else {
      return Err(ReqError::H1(TXT_UNTERMINATED));
    };
    Ok(Self::new(raw, meta))
  }

  /// Parses a borrowed slice as one complete response head.
  ///
  /// The slice is copied into the backing buffer once; the per-field views
  /// still allocate nothing.
  #[inline]
  pub fn parse_slice(raw: &[u8], is_head: bool) -> Result<Self> {
    Self::parse(LocalBuf::copy_from_slice(raw), is_head)
  }

  /// Backing bytes of the head.
  #[inline]
  pub fn raw(&self) -> &[u8] {
    self.raw.as_slice()
  }

  /// Protocol version.
  #[inline]
  pub const fn version(&self) -> Version {
    self.version
  }

  /// Three-digit status code.
  #[inline]
  pub const fn status(&self) -> u16 {
    self.status
  }

  /// Whether the connection may carry another message.
  #[inline]
  pub const fn keep_alive(&self) -> bool {
    self.keep_alive
  }

  /// Framing of the following body.
  #[inline]
  pub const fn body_mode(&self) -> BodyMode {
    self.body
  }

  /// Field spans in wire order.
  #[inline]
  pub fn header_span_li(&self) -> &[HeaderSpan] {
    &self.span_li
  }

  /// Borrowed views of every field in wire order.
  pub fn header_ref_li(&self) -> impl Iterator<Item = HeaderRef<'_>> + '_ {
    self.span_li.iter().map(|span| HeaderRef {
      name: span.name(&self.raw),
      val: span.value(&self.raw),
    })
  }

  /// First value of the field named `name`, compared case-insensitively.
  pub fn header(&self, name: &str) -> Option<&str> {
    self
      .span_li
      .iter()
      .find(|span| span.name(&self.raw).eq_ignore_ascii_case(name))
      .map(|span| span.value(&self.raw))
  }

  /// Every value of the field named `name`, compared case-insensitively.
  ///
  /// The field name and the head are borrowed with independent lifetimes; the
  /// iterator itself stays valid for the borrow of the head only, which the
  /// `'n: 's` bound keeps provable for the captured name.
  pub fn header_all<'s, 'n>(&'s self, name: &'n str) -> impl Iterator<Item = &'s str> + 's
  where
    'n: 's,
  {
    self
      .span_li
      .iter()
      .filter(move |span| span.name(&self.raw).eq_ignore_ascii_case(name))
      .map(|span| span.value(&self.raw))
  }
}

impl Debug for Head {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("Head")
      .field("version", &self.version)
      .field("status", &self.status)
      .field("keep_alive", &self.keep_alive)
      .field("body", &self.body)
      .field("header_cnt", &self.span_li.len())
      .finish()
  }
}
