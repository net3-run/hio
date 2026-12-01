//! Zero-copy HTTP/1.1 framing.
//!
//! The scanner kernel walks eight bytes per iteration with SWAR arithmetic to
//! classify control bytes, while `memchr` locates line feeds and colons with
//! SIMD. A parsed head keeps one reference-counted `LocalBuf` window and up to
//! sixteen spans inline, so no field name or value is copied into a `String` or
//! a `Vec`.
//!
//! The connection carries the pre-read window across the head, the body and the
//! next keep-alive message. A body view borrows the bytes already received, and
//! the chunked decoder validates size lines and trailers in place, so a body is
//! never coalesced into an intermediate allocation.

/// Borrowed name and value of one header field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeaderRef<'a> {
  /// Header name.
  pub name: &'a str,
  /// Trimmed header value.
  pub val: &'a str,
}

pub(crate) use self::encode::HeadSpec;
pub use self::{
  conn::H1Conn,
  encode::{encode_request, request_head, write_head, write_request},
  head::{BodyMode, H1Cfg, Head, Version},
  scan::{
    HeaderSpan, Span, find_byte, find_colon, find_lf, has_bad_ctl, has_bad_field_ctl, is_tchar,
    is_token,
  },
};

mod conn;
mod encode;
mod head;
mod scan;

/// Header spans kept inline before a heap spill.
const INLINE_SPAN_CNT: usize = 16;

/// Text of a line that does not end in CRLF.
const TXT_BARE_LF: &str = "line is not terminated by CRLF";
/// Text of a header name outside the token grammar.
const TXT_BAD_NAME: &str = "invalid header name";
/// Text of a control byte inside a header value.
const TXT_BAD_VALUE: &str = "control byte in a header value";
