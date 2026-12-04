//! Redirect resolution and replay decisions.

use hio_trait::Clock;

use super::{
  ReqDriver,
  request::{HeaderPair, Method, Request, origin_target_buf},
  response::Response,
};
use crate::{
  auth::{SmolAuth, parse_url},
  error::{ReqError, Result, is_stale_kind},
};

/// Redirect status codes the client follows.
const REDIRECT_LI: [u16; 5] = [301, 302, 303, 307, 308];

/// Status of a response a client may follow, when it names a `Location`.
pub(super) fn redirect_status<D: ReqDriver, C: Clock + 'static>(
  resp: &Response<D, C>,
) -> Option<u16> {
  let status = resp.status.0;
  (REDIRECT_LI.contains(&status) && resp.header("location").is_some()).then_some(status)
}

/// Builds the request that follows one redirect, or `None` when it cannot be
/// replayed.
///
/// `307` and `308` keep the method and the body. Every other redirect becomes a
/// `GET` without a body, and the fields that described that body are dropped so
/// the new request never advertises bytes it does not carry.
pub(super) fn redirect_next<D: ReqDriver>(
  req: &Request<D>,
  status: u16,
  location: &str,
) -> Option<Request<D>> {
  let (auth, target) = redirect_target(&req.auth, req.target(), location).ok()?;
  let target = origin_target_buf(&target);
  let cross_origin = auth != req.auth;
  let keep_body = status == 307 || status == 308;
  let mut next = if keep_body {
    let mut next = req.try_clone()?;
    next.auth = auth;
    next.target = target;
    next
  } else {
    let method = if status == 303 || (req.method != Method::Get && req.method != Method::Head) {
      Method::Get
    } else {
      req.method.clone()
    };
    req.rebound(method, auth, target)
  };
  if cross_origin {
    strip_origin_header(&mut next.header_li);
  }
  if !keep_body {
    strip_body_header(&mut next.header_li);
  }
  Some(next)
}

/// Removes credentials and the old `Host` before a cross-origin redirect.
fn strip_origin_header(header_li: &mut Vec<HeaderPair>) {
  header_li.retain(|pair| {
    !matches!(
      pair.name.as_ref(),
      "authorization" | "proxy-authorization" | "cookie" | "host"
    )
  });
}

/// Whether `name` describes a request body.
fn is_body_field(name: &str) -> bool {
  matches!(
    name,
    "content-length"
      | "content-type"
      | "content-encoding"
      | "content-language"
      | "content-location"
      | "transfer-encoding"
  )
}

/// Removes every field that describes a dropped request body.
fn strip_body_header(header_li: &mut Vec<HeaderPair>) {
  header_li.retain(|pair| !is_body_field(&pair.name));
}

/// Resolves one `Location` value against the current request.
fn redirect_target(auth: &SmolAuth, current: &str, location: &str) -> Result<(SmolAuth, String)> {
  let absolute = location
    .get(..7)
    .is_some_and(|head| head.eq_ignore_ascii_case("http://"))
    || location
      .get(..8)
      .is_some_and(|head| head.eq_ignore_ascii_case("https://"));
  if absolute {
    let (auth, target) = parse_url(location)?;
    return Ok((auth, normalize_target(target)));
  }
  // Any other absolute URI, such as `ftp://`, cannot be followed by this
  // client; reporting the location as unusable keeps the caller from mangling
  // the target into a relative merge.
  if has_scheme_prefix(location) {
    return Err(ReqError::InvalidUrl(
      "redirect location is not http or https",
    ));
  }
  // A network-path reference borrows the scheme of the current request.
  if let Some(rest) = location.strip_prefix("//") {
    let raw = format!("{}://{rest}", auth.scheme().as_str());
    let (auth, target) = parse_url(&raw)?;
    return Ok((auth, normalize_target(target)));
  }
  // An empty or fragment-only reference keeps the whole current target; a
  // fragment never reaches the wire.
  if location.is_empty() || location.starts_with('#') {
    return Ok((auth.clone(), current.into()));
  }
  // A query-only reference keeps the current path. Its fragment never reaches
  // the wire, so it is stripped before the query is appended.
  if location.starts_with('?') {
    let path = current.split('?').next().unwrap_or("/");
    let query = strip_fragment(location);
    let mut out = String::with_capacity(path.len() + query.len());
    out.push_str(path);
    out.push_str(query);
    return Ok((auth.clone(), out));
  }
  if location.starts_with('/') {
    return Ok((auth.clone(), normalize_target(strip_fragment(location))));
  }
  // A relative path reference is merged with the directory of the target.
  let base = current.split('?').next().unwrap_or("/");
  let dir = match base.rfind('/') {
    Some(pos) => &base[..=pos],
    None => "/",
  };
  let joined = format!("{dir}{location}");
  Ok((auth.clone(), normalize_target(strip_fragment(&joined))))
}

/// Whether `target` opens with a URI scheme, per RFC 3986 appendix A.
fn has_scheme_prefix(target: &str) -> bool {
  let Some(pos) = target.find(':') else {
    return false;
  };
  let mut char_iter = target[..pos].chars();
  matches!(char_iter.next(), Some(first) if first.is_ascii_alphabetic())
    && char_iter.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, '+' | '-' | '.'))
}

/// Whether a pooled connection failed before the peer sent any response byte.
///
/// Only these failures are safe to replay on a fresh connection: the request may
/// have been written, but the peer closed the socket instead of answering, which
/// is what an idle keep-alive connection looks like after the server timed it
/// out.
pub(super) fn stale_conn_err(err: &ReqError) -> bool {
  match err {
    ReqError::UnexpectedEof => true,
    ReqError::Io(err) => is_stale_kind(err.kind()),
    _ => false,
  }
}

/// Removes the fragment of a request target.
fn strip_fragment(target: &str) -> &str {
  match target.find('#') {
    Some(idx) => &target[..idx],
    None => target,
  }
}

/// Normalizes dot segments and duplicate slashes in an origin-form target.
fn normalize_target(target: &str) -> String {
  let (path, query) = match target.split_once('?') {
    Some((path, query)) => (path, Some(query)),
    None => (target, None),
  };
  let mut seg_li: Vec<&str> = Vec::new();
  for seg in path.split('/') {
    match seg {
      "" | "." => {}
      ".." => {
        seg_li.pop();
      }
      other => seg_li.push(other),
    }
  }
  let mut out = String::with_capacity(path.len() + 2);
  out.push('/');
  for (idx, seg) in seg_li.iter().enumerate() {
    if idx > 0 {
      out.push('/');
    }
    out.push_str(seg);
  }
  if path.ends_with('/') && !seg_li.is_empty() {
    out.push('/');
  }
  if let Some(query) = query {
    out.push('?');
    out.push_str(query);
  }
  out
}
