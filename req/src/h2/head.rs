//! Decoded response head and header-list validation.

use core::{
  fmt::{Debug, Formatter, Result as FmtResult},
  result::Result as StdResult,
  str::from_utf8,
};

use hio_buf::LocalBuf;

use super::TXT_BAD_HEAD;
use crate::{
  auth::is_host_byte,
  error::{ReqError, Result},
  h1::{HeaderRef, has_bad_field_ctl, is_token},
  hpack::HpackField,
};

/// Second copy of a pseudo-header.
const TXT_DUP_PSEUDO: &str = "duplicate pseudo-header";
/// Malformed `:authority` pseudo-header.
const TXT_BAD_AUTHORITY: &str = "invalid :authority";

/// One header field of a response head.
#[derive(Debug)]
pub struct H2Field {
  /// Field name, lower case as the wire requires.
  name: LocalBuf,
  /// Field value.
  val: LocalBuf,
}

impl H2Field {
  /// Field name bytes.
  #[inline]
  pub fn name(&self) -> &[u8] {
    self.name.as_slice()
  }

  /// Field name as text, empty when it is not UTF-8.
  #[inline]
  pub fn name_str(&self) -> &str {
    from_utf8(self.name.as_slice()).unwrap_or_default()
  }

  /// Field value bytes.
  #[inline]
  pub fn val(&self) -> &[u8] {
    self.val.as_slice()
  }

  /// Field value as text, empty when it is not UTF-8.
  #[inline]
  pub fn val_str(&self) -> &str {
    from_utf8(self.val.as_slice()).unwrap_or_default()
  }
}

/// Decoded response head of one HTTP/2 stream.
///
/// Pseudo-headers other than `:status` are rejected, so `status()` is the only
/// pseudo value a caller ever needs. Every regular field is a [`LocalBuf`];
/// a value longer than the inline payload is a zero-copy view of the read-ahead
/// block the header was decoded from, so it keeps that block alive.
pub struct H2Head {
  /// Three-digit status code.
  status: u16,
  /// Regular header fields in wire order.
  field_li: Vec<H2Field>,
}

impl H2Head {
  /// Three-digit status code.
  #[inline]
  pub const fn status(&self) -> u16 {
    self.status
  }

  /// Regular header fields in wire order.
  #[inline]
  pub fn field_li(&self) -> &[H2Field] {
    &self.field_li
  }

  /// First value of the field named `name`, compared case-insensitively.
  pub fn header(&self, name: &str) -> Option<&[u8]> {
    self
      .field_li
      .iter()
      .find(|field| field.name().eq_ignore_ascii_case(name.as_bytes()))
      .map(H2Field::val)
  }

  /// Text of the first field named `name`.
  pub fn header_str(&self, name: &str) -> Option<&str> {
    self.header(name).and_then(|raw| from_utf8(raw).ok())
  }
}

impl Debug for H2Head {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("H2Head")
      .field("status", &self.status)
      .field("field_cnt", &self.field_li.len())
      .finish()
  }
}

/// Turns a decoded HPACK field list into a response head.
pub(super) fn build_head(field_li: Vec<HpackField>) -> StdResult<H2Head, &'static str> {
  let mut status = None;
  let mut out = Vec::new();
  let mut regular = false;
  for field in field_li {
    let name = field.name.as_slice();
    if name == b":status" {
      if regular || status.is_some() {
        return Err(TXT_BAD_HEAD);
      }
      let val = field.val.as_slice();
      if val.len() != 3 || !val.iter().all(u8::is_ascii_digit) {
        return Err(TXT_BAD_HEAD);
      }
      let code =
        u16::from(val[0] - b'0') * 100 + u16::from(val[1] - b'0') * 10 + u16::from(val[2] - b'0');
      if !(100..=599).contains(&code) {
        return Err(TXT_BAD_HEAD);
      }
      status = Some(code);
      continue;
    }
    if name.first() == Some(&b':') {
      return Err(TXT_BAD_HEAD);
    }
    regular = true;
    if !valid_response_field(name, field.val.as_slice()) {
      return Err(TXT_BAD_HEAD);
    }
    out.push(H2Field {
      name: field.name,
      val: field.val,
    });
  }
  let Some(status) = status else {
    return Err(TXT_BAD_HEAD);
  };
  Ok(H2Head {
    status,
    field_li: out,
  })
}

/// Validates one trailer section, which never carries a pseudo-header.
pub(super) fn valid_trailer(field_li: &[HpackField]) -> StdResult<(), &'static str> {
  for field in field_li {
    let name = field.name.as_slice();
    if name.first() == Some(&b':') || !valid_response_field(name, field.val.as_slice()) {
      return Err(TXT_BAD_HEAD);
    }
  }
  Ok(())
}

/// Header fields that RFC 9113 forbids in an HTTP/2 message.
const BAD_FIELD_LI: [&[u8]; 5] = [
  b"connection",
  b"keep-alive",
  b"proxy-connection",
  b"transfer-encoding",
  b"upgrade",
];

/// Whether `name` is a connection-specific field of HTTP/1.1.
pub(crate) fn is_bad_field(name: &[u8]) -> bool {
  BAD_FIELD_LI.contains(&name)
}

/// Whether a field name and value satisfy the HTTP/2 field grammar.
fn valid_field(name: &[u8], val: &[u8]) -> bool {
  !name.is_empty()
    && name.iter().all(|byte| !byte.is_ascii_uppercase())
    && is_token(name)
    && !has_bad_field_ctl(val)
}

/// Whether a response field is legal, including the connection-specific ban.
///
/// `te: trailers` is the one accepted spelling of a connection-specific field,
/// mirroring the request-side exception of RFC 9113 section 8.2.1.
fn valid_response_field(name: &[u8], val: &[u8]) -> bool {
  valid_field(name, val) && !is_bad_field(name) && (name != b"te" || val == b"trailers")
}

/// Whether a request header list carries the mandatory pseudo-headers.
pub(super) fn valid_request(header_li: &[HeaderRef<'_>]) -> Result<()> {
  let mut method = None;
  let mut scheme = None;
  let mut path = None;
  let mut authority = None;
  let mut regular = false;
  for field in header_li {
    let name = field.name;
    let val = field.val;
    if let Some(rest) = name.strip_prefix(':') {
      if regular {
        return Err(ReqError::InvalidHeader(
          "pseudo-header after a regular field",
        ));
      }
      match rest {
        "method" => {
          if method.is_some() {
            return Err(ReqError::InvalidHeader(TXT_DUP_PSEUDO));
          }
          method = Some(val);
        }
        "scheme" => {
          if scheme.is_some() {
            return Err(ReqError::InvalidHeader(TXT_DUP_PSEUDO));
          }
          scheme = Some(val);
        }
        "path" => {
          if path.is_some() {
            return Err(ReqError::InvalidHeader(TXT_DUP_PSEUDO));
          }
          path = Some(val);
        }
        "authority" => {
          if authority.is_some() {
            return Err(ReqError::InvalidHeader(TXT_DUP_PSEUDO));
          }
          authority = Some(val);
        }
        _ => return Err(ReqError::InvalidHeader("unknown pseudo-header")),
      }
    } else {
      regular = true;
      if !valid_field(name.as_bytes(), val.as_bytes()) {
        return Err(ReqError::InvalidHeader("invalid request field"));
      }
      if is_bad_field(name.as_bytes()) {
        return Err(ReqError::InvalidHeader("connection-specific request field"));
      }
      if name == "te" && val != "trailers" {
        return Err(ReqError::InvalidHeader("te must be trailers"));
      }
    }
  }
  let Some(method) = method else {
    return Err(ReqError::InvalidHeader("missing :method"));
  };
  if !is_token(method.as_bytes()) {
    return Err(ReqError::InvalidMethod);
  }
  if method == "CONNECT" {
    if authority.is_none() || scheme.is_some() || path.is_some() {
      return Err(ReqError::InvalidHeader("malformed CONNECT pseudo-headers"));
    }
    // RFC 9113 section 8.3: the mandatory `:authority` carries host:port, so
    // it must be non-empty and only hold RFC 3986 authority bytes.
    let authority = authority.unwrap_or_default();
    if !valid_authority(authority.as_bytes()) {
      return Err(ReqError::InvalidHeader(TXT_BAD_AUTHORITY));
    }
    return Ok(());
  }
  let Some(scheme) = scheme else {
    return Err(ReqError::InvalidHeader("missing :scheme"));
  };
  let Some(path) = path else {
    return Err(ReqError::InvalidHeader("missing :path"));
  };
  if !is_token(scheme.as_bytes()) {
    return Err(ReqError::InvalidHeader("invalid :scheme"));
  }
  // HTAB passes the field-value scan, so space and tab are rejected explicitly.
  if path.is_empty()
    || path.contains(' ')
    || path.contains('\t')
    || has_bad_field_ctl(path.as_bytes())
  {
    return Err(ReqError::InvalidHeader("invalid :path"));
  }
  if let Some(authority) = authority
    && (authority.contains(' ')
      || authority.contains('\t')
      || has_bad_field_ctl(authority.as_bytes()))
  {
    return Err(ReqError::InvalidHeader(TXT_BAD_AUTHORITY));
  }
  Ok(())
}

/// Whether `raw` is a non-empty RFC 3986 authority component.
///
/// The check is a byte-set scan that reuses the host-character predicate of
/// `crate::auth`, so both sides of the client accept the same bytes: the
/// unreserved and sub-delimiter sets plus the authority delimiters
/// `% : @ [ ]`. No whitespace or control byte can pass.
fn valid_authority(raw: &[u8]) -> bool {
  !raw.is_empty()
    && raw
      .iter()
      .all(|&byte| is_host_byte(byte) || matches!(byte, b'%' | b':' | b'@' | b'[' | b']'))
}
