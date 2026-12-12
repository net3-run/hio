//! Converts a decoded HTTP/3 request head into the shared request model.
//!
//! The HTTP/3 layer already validated the QPACK field grammar and the
//! pseudo-header rules. This module folds the result into the synthetic
//! HTTP/1.1-shaped head that the router, middleware and every accessor read, so
//! HTTP/1.1, HTTP/2 and HTTP/3 share one request type. Every field is checked
//! and written in a single pass.

use hio_h3::RequestHead as H3Head;

use crate::{
  h1::{HeadBuild, RequestHead, head_byte},
  http::{TXT_DUP_HOST, TXT_EMPTY_HOST, Version},
};

/// Text returned when `:authority` disagrees with `host`.
const TXT_BAD_AUTHORITY: &str = "authority disagrees with host";

/// Builds the shared request head.
///
/// # Errors
///
/// Returns a static description when the field set repeats or empties `host` or
/// when `:authority` disagrees with `host`.
pub(crate) fn build_request(head: &H3Head) -> Result<RequestHead, &'static str> {
  let target = head
    .path
    .as_deref()
    .or(head.authority.as_deref())
    .expect("pseudo-header validation guarantees a target");
  let cap = head_byte(
    &head.method,
    target,
    head.authority.as_deref(),
    head
      .field_li
      .iter()
      .map(|field| (field.name.as_slice(), field.value.as_slice())),
  );
  let mut out = HeadBuild::new(&head.method, target, cap);
  let mut host = None;
  for field in &head.field_li {
    let name = field.name.as_slice();
    let value = field.value.as_slice();
    if name == b"host" {
      // `hio_h3` validated the whole field section, so the value is already
      // OWS-free and only the empty form is unusable.
      if host.is_some() {
        return Err(TXT_DUP_HOST);
      }
      if value.is_empty() {
        return Err(TXT_EMPTY_HOST);
      }
      host = Some(value);
    }
    out.push_field(name, value);
  }
  if let (Some(authority), Some(host)) = (head.authority.as_deref(), host)
    && !authority.eq_ignore_ascii_case(host)
  {
    return Err(TXT_BAD_AUTHORITY);
  }
  Ok(out.finish(
    head.authority.as_deref(),
    host.is_some(),
    Version::Http3,
    head.content_length,
  ))
}
