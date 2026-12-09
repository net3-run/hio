//! HTTP/1.1 request framing: parser, connection window and body readers.

mod conn;
pub(crate) mod scan;

use core::{
  fmt::{Debug, Formatter, Result as FmtResult},
  str::from_utf8,
};

use hio_buf::LocalBuf;
use smallvec::SmallVec;

pub use self::conn::H1Conn;
use self::scan::{FieldSpan, INLINE_SPAN_CNT};

/// Default ceiling of one request head.
pub const DEFAULT_MAX_HEAD_LEN: usize = 64 * 1024;
/// Default ceiling of the field count of one request head.
pub const DEFAULT_MAX_HEADER_CNT: usize = 128;
/// Default read size requested from the transport.
pub const DEFAULT_READ_CHUNK: usize = 8 * 1024;

pub use self::scan::BodyMode;
use crate::http::{Method, Version};

/// Parsed request head that owns its backing bytes.
///
/// Field names and values are views into [`RequestHead::raw`], so a head costs
/// one read-window split and a small inline span list.
pub struct RequestHead {
  /// Backing storage of the start line and every field.
  raw: LocalBuf,
  /// Protocol version.
  version: Version,
  /// Parsed method.
  method: Method,
  /// Method span.
  method_span: self::scan::Span,
  /// Request-target span.
  target: self::scan::Span,
  /// Whether the connection may carry another request.
  keep_alive: bool,
  /// Framing of the following body.
  body: BodyMode,
  /// Field spans in wire order.
  field_li: SmallVec<[FieldSpan; INLINE_SPAN_CNT]>,
}

impl RequestHead {
  /// Builds a head from its backing bytes and a completed scan.
  pub(crate) fn new(raw: LocalBuf, meta: self::scan::HeadMeta) -> Self {
    Self {
      raw,
      version: meta.version,
      method: meta.method,
      method_span: meta.method_span,
      target: meta.target,
      keep_alive: meta.keep_alive,
      body: meta.body,
      field_li: meta.field_li,
    }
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

  /// Parsed method.
  #[inline]
  pub const fn method(&self) -> Method {
    self.method
  }

  /// Method token as it appeared on the wire.
  #[inline]
  pub fn method_str(&self) -> &str {
    from_utf8(self.method_span.of(self.raw.as_slice())).unwrap_or_default()
  }

  /// Full request target, query string included.
  #[inline]
  pub fn target(&self) -> &str {
    from_utf8(self.target.of(self.raw.as_slice())).unwrap_or_default()
  }

  /// Request path without the query string.
  ///
  /// An absolute-form target keeps only the path after its authority, and the
  /// asterisk-form target of `OPTIONS *` stays `*`.
  #[inline]
  pub fn path(&self) -> &str {
    let target = self.target();
    let target = strip_absolute(target);
    match target.find('?') {
      Some(idx) => &target[..idx],
      None => target,
    }
  }

  /// Query string without the leading `?`, or an empty string.
  #[inline]
  pub fn query(&self) -> &str {
    let target = self.target();
    match target.find('?') {
      Some(idx) => &target[idx + 1..],
      None => "",
    }
  }

  /// Whether the connection may carry another request.
  #[inline]
  pub const fn keep_alive(&self) -> bool {
    self.keep_alive
  }

  /// Framing of the following body.
  #[inline]
  pub const fn body_mode(&self) -> BodyMode {
    self.body
  }

  /// First value of the field named `name`, compared case-insensitively.
  pub fn header(&self, name: &str) -> Option<&str> {
    self
      .field_li
      .iter()
      .find(|field| field.name(self.raw.as_slice()).eq_ignore_ascii_case(name))
      .map(|field| field.value(self.raw.as_slice()))
  }

  /// Every value of the field named `name`, compared case-insensitively.
  pub fn header_all<'s, 'n>(&'s self, name: &'n str) -> impl Iterator<Item = &'s str> + 's
  where
    'n: 's,
  {
    self
      .field_li
      .iter()
      .filter(move |field| field.name(self.raw.as_slice()).eq_ignore_ascii_case(name))
      .map(|field| field.value(self.raw.as_slice()))
  }

  /// Every field as a name/value pair in wire order.
  pub fn header_li(&self) -> impl Iterator<Item = (&str, &str)> + '_ {
    self.field_li.iter().map(|field| {
      (
        field.name(self.raw.as_slice()),
        field.value(self.raw.as_slice()),
      )
    })
  }
}

impl Clone for RequestHead {
  fn clone(&self) -> Self {
    Self {
      raw: self.raw.clone(),
      version: self.version,
      method: self.method,
      method_span: self.method_span,
      target: self.target,
      keep_alive: self.keep_alive,
      body: self.body,
      field_li: self.field_li.clone(),
    }
  }
}

impl Debug for RequestHead {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("RequestHead")
      .field("version", &self.version)
      .field("method", &self.method)
      .field("target", &self.target())
      .field("keep_alive", &self.keep_alive)
      .field("body", &self.body)
      .field("field_cnt", &self.field_li.len())
      .finish()
  }
}

/// Removes a `scheme://authority` prefix from an absolute-form target.
fn strip_absolute(target: &str) -> &str {
  let rest = match target
    .strip_prefix("http://")
    .or_else(|| target.strip_prefix("https://"))
  {
    Some(rest) => rest,
    None => return target,
  };
  match rest.find('/') {
    Some(idx) => &rest[idx..],
    None => "/",
  }
}

/// Parser limits of one connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct H1Cfg {
  /// Largest accepted request head.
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

  /// Replaces the read size; zero is promoted to one byte.
  #[inline]
  pub const fn with_read_chunk(mut self, len: usize) -> Self {
    self.read_chunk = if len == 0 { 1 } else { len };
    self
  }

  /// Largest accepted request head.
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
