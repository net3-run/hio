//! Request-head encoding and write helpers.

use hio_buf::{IoPair, LocalBuf, LocalBufMut, WriteRentExt};
use hio_trait::{AsyncWriteRent, IoBuf};
use itoa::Buffer;

use super::{
  TXT_BAD_NAME, TXT_BAD_VALUE,
  scan::{has_bad_field_ctl, is_token},
};
use crate::error::{ReqError, Result};

/// Fast check whether `method` is a standard uppercase HTTP method token.
#[inline]
fn is_valid_method(method: &str) -> bool {
  matches!(
    method,
    "GET" | "POST" | "PUT" | "DELETE" | "HEAD" | "PATCH" | "OPTIONS"
  ) || is_token(method.as_bytes())
}

/// Rejects an empty target or any ASCII control / SP / DEL byte in one pass.
#[inline]
fn is_valid_target(raw: &[u8]) -> bool {
  !raw.is_empty() && raw.iter().all(|&byte| byte > b' ' && byte != 0x7F)
}

/// Text of a rejected request target.
const TXT_BAD_TARGET: &str = "invalid request target";

/// Borrowed HTTP/1.1 request head specification for direct formatting into a reusable buffer.
pub(crate) struct HeadSpec<'a, I> {
  /// HTTP method token.
  pub(crate) method: &'a str,
  /// Origin-form request target.
  pub(crate) target: &'a str,
  /// Optional synthesized `host` header `(name, optional_port)`.
  pub(crate) host: Option<(&'a str, Option<u16>)>,
  /// Optional synthesized `content-length` value.
  pub(crate) content_len: Option<u64>,
  /// Forwarded caller headers (already filtered for conflicts).
  pub(crate) header_li: I,
}

/// Writes one request line, optional synthesized `host` / `content-length`,
/// and field iterator into `dst` with zero intermediate heap allocations.
pub(crate) fn encode_head_spec<'a, I>(dst: &mut LocalBufMut, spec: HeadSpec<'a, I>) -> Result<()>
where
  I: IntoIterator<Item = (&'a str, &'a str)>,
{
  let HeadSpec {
    method,
    target,
    host,
    content_len,
    header_li,
  } = spec;
  if !is_valid_method(method) {
    return Err(ReqError::InvalidMethod);
  }
  if !is_valid_target(target.as_bytes()) {
    return Err(ReqError::InvalidHeader(TXT_BAD_TARGET));
  }
  dst.reserve(method.len() + target.len() + 64);
  dst.put_slice(method.as_bytes());
  dst.put_u8(b' ');
  dst.put_slice(target.as_bytes());
  dst.put_slice(b" HTTP/1.1\r\n");
  let mut num = Buffer::new();
  if let Some((host_name, port)) = host {
    if has_bad_field_ctl(host_name.as_bytes()) {
      return Err(ReqError::Smuggling(TXT_BAD_VALUE));
    }
    dst.put_slice(b"host: ");
    dst.put_slice(host_name.as_bytes());
    if let Some(port) = port {
      dst.put_u8(b':');
      dst.put_slice(num.format(port).as_bytes());
    }
    dst.put_slice(b"\r\n");
  }
  if let Some(len) = content_len {
    dst.put_slice(b"content-length: ");
    dst.put_slice(num.format(len).as_bytes());
    dst.put_slice(b"\r\n");
  }
  for (name, val) in header_li {
    if !is_token(name.as_bytes()) {
      return Err(ReqError::InvalidHeader(TXT_BAD_NAME));
    }
    if has_bad_field_ctl(val.as_bytes()) {
      return Err(ReqError::Smuggling(TXT_BAD_VALUE));
    }
    dst.put_slice(name.as_bytes());
    dst.put_slice(b": ");
    dst.put_slice(val.as_bytes());
    dst.put_slice(b"\r\n");
  }
  dst.put_slice(b"\r\n");
  Ok(())
}

/// Writes one request line and its fields into `dst`.
///
/// Validation runs before the first byte is appended only in the sense that a
/// failure leaves the buffer usable for a caller that discards it; the caller
/// owns `dst` and should stop on error.
///
/// # Errors
///
/// Returns [`ReqError::InvalidMethod`] for a method outside the token grammar,
/// [`ReqError::InvalidHeader`] for a rejected target or field name, and
/// [`ReqError::Smuggling`] for a field value that could inject a line break.
pub fn encode_request(
  dst: &mut LocalBufMut,
  method: &str,
  target: &str,
  header_li: &[(&str, &str)],
) -> Result<()> {
  encode_head_spec(
    dst,
    HeadSpec {
      method,
      target,
      host: None,
      content_len: None,
      header_li: header_li.iter().copied(),
    },
  )
}

/// Encodes one request head into a fresh read-only buffer.
///
/// # Errors
///
/// Inherits the errors of [`encode_request`].
pub fn request_head(method: &str, target: &str, header_li: &[(&str, &str)]) -> Result<LocalBuf> {
  let mut dst = LocalBufMut::new();
  encode_request(&mut dst, method, target, header_li)?;
  Ok(dst.freeze())
}

/// Writes one owned head in full and flushes the stream.
///
/// # Errors
///
/// Forwards a transport failure.
pub async fn write_head<S: AsyncWriteRent>(io: &mut S, head: LocalBuf) -> Result<()> {
  let (res, _head) = io.write_all(head).await;
  res?;
  io.flush().await?;
  Ok(())
}

/// Writes one owned head and one body as a two-entry scatter without copying
/// either into a combined buffer.
///
/// # Errors
///
/// Forwards a transport failure.
pub async fn write_request<S: AsyncWriteRent, B: IoBuf>(
  io: &mut S,
  head: LocalBuf,
  body: B,
) -> Result<()> {
  let (res, _, _pair) = io.write_vec_all(IoPair::new(head, body)).await;
  res?;
  io.flush().await?;
  Ok(())
}
