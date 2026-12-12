//! Device cookie middleware, its domain policy and the `DeviceId` extractor.
//!
//! # Cookie value
//!
//! The `i` cookie has a fixed layout: a sixteen-byte id in unpadded base64url
//! (22 characters) followed by the issue day as a three-byte count in unpadded
//! base64url (4 characters), with no separator. Renewal is a multi-day
//! decision, so a whole-day field is enough and keeps the value shorter than a
//! timestamp. The id is generated once per device and stays stable; the day
//! only tells the middleware when to refresh `Max-Age`, so no second marker
//! cookie is needed. Reusing the cookie within the renewal interval writes no
//! header.
//! Folding the marker into the value removes one cookie and one header on
//! renewal; the price is that the value changes when the interval expires, so
//! consumers that need a stable key must cut the prefix.
//!
//! # Edge routing
//!
//! The id never changes, but the issue day does, so the stable key is the
//! twenty-two character prefix. An edge proxy can cut it and pin a device to
//! one upstream. In nginx, put both `map` blocks in the `http` context:
//!
//! ```nginx
//! map $cookie_i $device_key {
//!   "~^\"?(?<id>[A-Za-z0-9_-]{22})" $id;
//!   default "";
//! }
//!
//! # A first request carries no cookie; fall back to the peer address so new
//! # devices still spread across upstreams.
//! map $device_key $route_key {
//!   ""      $remote_addr;
//!   default $device_key;
//! }
//!
//! upstream api {
//!   hash $route_key consistent;
//!   server 10.0.0.1:8080;
//!   server 10.0.0.2:8080;
//! }
//!
//! server {
//!   location /rpc {
//!     proxy_pass http://api;
//!   }
//! }
//! ```
//!
//! Rename the cookie in [`CookieI::with_name`], and `$cookie_i` becomes the
//! corresponding `$cookie_<name>` variable. Consistent hashing keeps the map
//! stable when an upstream is added or removed, but it can still move a small
//! share of keys. Affinity is also per top-level site because the cookie is
//! `Partitioned`, and it ends when the browser profile is reset.
//!
//! Stability is not an invariant: a new browser profile or cleared cookies
//! produce a fresh random id, the first request of a device carries none, and
//! `Partitioned` scopes the cookie to the top-level site, so the same device
//! may carry different ids in different embedding contexts.

use core::net::Ipv4Addr;
use std::{
  borrow::Cow,
  time::{SystemTime, UNIX_EPOCH},
};

use hio_api_core::{Ctx, Extract, Result as CoreResult};
use hio_http_base::{
  b64,
  cookie::{ERR_NAME, ERR_VALUE, MAX_AGE_SEC, value_ok},
  grammar::is_token,
};
use hio_srv::{AttrValue, Ctx as SrvCtx, Layer, RequestHead, Response, Service};
use itoa::Buffer;
use thiserror::Error;

/// Default device cookie name.
pub(crate) const COOKIE_NAME: &str = "i";
/// Renewal interval in seconds, about eleven days.
pub(crate) const RENEW_SEC: u32 = 999_999;
/// Seconds in one day, the granularity of the encoded issue day.
const SEC_PER_DAY: u64 = 86_400;
/// Byte length of a device id.
pub const DEVICE_ID_LEN: usize = 16;
/// Length of the unpadded base64url form of [`DEVICE_ID_LEN`] bytes.
const DEVICE_ID_B64_LEN: usize = 22;
/// Byte length of the issue day field.
const DAY_BYTE_LEN: usize = 3;
/// Largest day the three-byte field can hold.
const DAY_MAX: u32 = 0x00FF_FFFF;
/// Length of the unpadded base64url day field.
const DAY_B64_LEN: usize = 4;
/// Total length of the encoded cookie value.
const VALUE_B64_LEN: usize = DEVICE_ID_B64_LEN + DAY_B64_LEN;
/// The id has one canonical width, so the value prefix is easy to cut.
const _: () = assert!(b64::encoded_len(DEVICE_ID_LEN) == DEVICE_ID_B64_LEN);
/// The day has one canonical width, so the value suffix is easy to cut.
const _: () = assert!(b64::encoded_len(DAY_BYTE_LEN) == DAY_B64_LEN);

/// Device id attribute a middleware writes before the router sees the request.
pub(crate) const ATTR_DEVICE_ID: &str = "hio.device.id";
/// Device id flags: generated, and renewal due.
pub(crate) const ATTR_DEVICE_FLAG: &str = "hio.device.flag";
/// Flag bit: the id was generated because the request carried none.
const FLAG_NEW: u64 = 1;
/// Flag bit: a valid id is due to be reissued.
const FLAG_RENEW: u64 = 1 << 1;

/// Domain attribute policy of the device cookie.
///
/// A fixed domain is only reachable through [`CookieDomain::fixed`], so the
/// stored name is already valid and lower case when the cookie is emitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CookieDomain(DomainKind);

/// Private shape of [`CookieDomain`].
#[derive(Debug, Clone, PartialEq, Eq)]
enum DomainKind {
  /// Take the last [`CookieI::with_tld_level`] labels of the request `Host`.
  ///
  /// This is a label count, not a public-suffix lookup; raise the level for a
  /// domain such as `example.co.uk`.
  AutoTld,
  /// Always send this domain.
  Fixed(String),
  /// Omit `Domain`, so the cookie binds to the request host only.
  HostOnly,
}

impl CookieDomain {
  /// Take the last [`CookieI::with_tld_level`] labels of the request `Host`.
  pub const AUTO_TLD: Self = Self(DomainKind::AutoTld);

  /// Omit `Domain`, so the cookie binds to the request host only.
  pub const HOST_ONLY: Self = Self(DomainKind::HostOnly);

  /// Builds a validated fixed domain.
  ///
  /// The domain is stored in lower case; host names compare case-insensitively.
  ///
  /// # Errors
  ///
  /// Returns [`CookieErr::BadDomain`] when `domain` is not a valid host name.
  pub fn fixed(domain: impl Into<String>) -> Result<Self, CookieErr> {
    let domain = domain.into();
    if is_domain(&domain) {
      Ok(Self(DomainKind::Fixed(domain.to_ascii_lowercase())))
    } else {
      Err(CookieErr::BadDomain)
    }
  }
}

impl Default for CookieDomain {
  #[inline]
  fn default() -> Self {
    Self::AUTO_TLD
  }
}

/// Invalid cookie configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CookieErr {
  /// The domain is not a valid host name.
  #[error("invalid cookie domain")]
  BadDomain,
  /// A cookie name is not an RFC 9110 token.
  #[error("{}", ERR_NAME)]
  BadName,
  /// The automatic-domain label count is below two.
  #[error("tld level must be at least two")]
  BadTldLevel,
}

/// Device identity resolved for one request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceId {
  /// Raw id bytes.
  bin: [u8; DEVICE_ID_LEN],
  /// The cookie is due to be reissued.
  renew: bool,
  /// The id was generated because the request carried none.
  new: bool,
}

impl DeviceId {
  /// Raw id bytes.
  #[inline]
  pub const fn bin(&self) -> &[u8; DEVICE_ID_LEN] {
    &self.bin
  }

  /// Id encoded as unpadded base64url.
  #[inline]
  pub fn as_b64(&self) -> String {
    b64::encode(&self.bin)
  }

  /// Whether a valid id must be reissued with a fresh issue time.
  #[inline]
  pub const fn is_renew(&self) -> bool {
    self.renew
  }

  /// Whether the request carried no usable id and one was generated.
  #[inline]
  pub const fn is_new(&self) -> bool {
    self.new
  }

  /// Builds an id from its bytes and flag bits.
  #[inline]
  pub(crate) const fn from_flag(bin: [u8; DEVICE_ID_LEN], renew: bool, new: bool) -> Self {
    Self { bin, renew, new }
  }

  /// Flag bits carried through request attributes.
  #[inline]
  pub(crate) const fn flag(&self) -> u64 {
    (if self.new { FLAG_NEW } else { 0 }) | (if self.renew { FLAG_RENEW } else { 0 })
  }

  /// Resolves the id from the request cookies, generating one when unusable.
  pub(crate) fn from_head(head: &RequestHead, name: &str, renew_day: u64, now_day: u64) -> Self {
    match resolve_cookie(head, name, renew_day, now_day) {
      Some((bin, renew)) => Self::from_flag(bin, renew, false),
      None => Self::generated(),
    }
  }

  /// Generates a fresh id.
  ///
  /// The bytes identify an anonymous device; they are not a secret and do not
  /// authenticate anyone, so the fast non-cryptographic generator is enough.
  fn generated() -> Self {
    let mut bin = [0u8; DEVICE_ID_LEN];
    bin[..8].copy_from_slice(&fastrand::u64(..).to_le_bytes());
    bin[8..].copy_from_slice(&fastrand::u64(..).to_le_bytes());
    Self::from_flag(bin, false, true)
  }

  /// Cookie value carrying the id and the issue day.
  fn cookie_value(&self, now_day: u64) -> String {
    let mut out = self.as_b64();
    out.reserve(DAY_B64_LEN);
    // Three bytes hold enough days for millennia; saturate beyond that.
    let day = u32::try_from(now_day.min(u64::from(DAY_MAX))).expect("day is clamped");
    out.push_str(&b64::encode(&day.to_be_bytes()[1..]));
    out
  }
}

impl Extract for DeviceId {
  async fn from_ctx(ctx: &Ctx) -> CoreResult<Self> {
    // Without the middleware no device cookie was ever issued, so the request
    // gets a fresh identity instead of trusting a client-supplied cookie.
    let Some(AttrValue::Bin(bin)) = ctx.attr(ATTR_DEVICE_ID) else {
      return Ok(Self::generated());
    };
    let bin =
      <[u8; DEVICE_ID_LEN]>::try_from(bin.as_slice()).expect("CookieI stores a 16-byte device id");
    let flag = match ctx.attr(ATTR_DEVICE_FLAG) {
      Some(AttrValue::Uint(flag)) => *flag,
      _ => 0,
    };
    Ok(Self::from_flag(
      bin,
      flag & FLAG_RENEW != 0,
      flag & FLAG_NEW != 0,
    ))
  }
}

/// Device cookie middleware.
///
/// The middleware resolves the device id once, passes it to the router through
/// request attributes and reissues the cookie when the request carried no
/// usable id or the encoded issue time passed the renewal interval.
#[derive(Debug, Clone)]
pub struct CookieI {
  /// Device cookie name.
  name: String,
  /// Domain attribute policy.
  domain: CookieDomain,
  /// Renewal interval.
  renew_sec: u32,
  /// Label count of an automatic registrable domain.
  tld_level: usize,
}

impl Default for CookieI {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl CookieI {
  /// Builds the default middleware: cookie `i`, automatic domain.
  #[inline]
  pub fn new() -> Self {
    Self {
      name: COOKIE_NAME.to_owned(),
      domain: CookieDomain::AUTO_TLD,
      renew_sec: RENEW_SEC,
      tld_level: 2,
    }
  }

  /// Replaces the device cookie name.
  ///
  /// # Errors
  ///
  /// Returns [`CookieErr::BadName`] when `name` is not an RFC 7230 token.
  pub fn with_name(mut self, name: impl Into<String>) -> Result<Self, CookieErr> {
    let name = name.into();
    if !is_token(name.as_bytes()) {
      return Err(CookieErr::BadName);
    }
    self.name = name;
    Ok(self)
  }

  /// Replaces the domain policy.
  #[inline]
  pub fn with_domain(mut self, domain: CookieDomain) -> Self {
    self.domain = domain;
    self
  }

  /// Uses one validated fixed domain.
  ///
  /// # Errors
  ///
  /// Returns [`CookieErr::BadDomain`] when `domain` is not a valid host name.
  pub fn with_fixed_domain(mut self, domain: &str) -> Result<Self, CookieErr> {
    self.domain = CookieDomain::fixed(domain)?;
    Ok(self)
  }

  /// Replaces the renewal interval.
  ///
  /// The encoded issue day has whole-day granularity, so a sub-day interval
  /// rounds up to one day; zero renews on every request.
  #[inline]
  pub const fn with_renew_sec(mut self, sec: u32) -> Self {
    self.renew_sec = sec;
    self
  }

  /// Sets how many trailing labels form an automatic domain.
  ///
  /// # Errors
  ///
  /// Returns [`CookieErr::BadTldLevel`] when `level < 2`; a single label names a
  /// public suffix. Use [`CookieDomain::HOST_ONLY`] to bind the cookie to the
  /// exact request host instead of silently widening it.
  #[inline]
  pub fn with_tld_level(mut self, level: usize) -> Result<Self, CookieErr> {
    if level < 2 {
      return Err(CookieErr::BadTldLevel);
    }
    self.tld_level = level;
    Ok(self)
  }

  /// Domain attribute to emit for this request, if any.
  fn domain_of(&self, head: &RequestHead) -> Option<Cow<'_, str>> {
    match &self.domain.0 {
      DomainKind::HostOnly => None,
      DomainKind::Fixed(domain) => Some(Cow::Borrowed(domain.as_str())),
      DomainKind::AutoTld => head
        .header("host")
        .and_then(|host| auto_domain(host, self.tld_level))
        .map(Cow::Owned),
    }
  }
}

/// Service produced by [`CookieI`].
pub struct CookieISvc<Inner> {
  /// Wrapped service.
  inner: Inner,
  /// Middleware configuration.
  cfg: CookieI,
}

impl<Inner> Layer<Inner> for CookieI {
  type Service = CookieISvc<Inner>;

  #[inline]
  fn wrap(&self, inner: Inner) -> Self::Service {
    CookieISvc {
      inner,
      cfg: self.clone(),
    }
  }
}

impl<S, Inner: Service<S>> Service<S> for CookieISvc<Inner> {
  async fn call(&self, mut ctx: SrvCtx<S>) -> Response {
    let now_day = now_day();
    let renew_day = renew_days(self.cfg.renew_sec);
    let dev = DeviceId::from_head(ctx.head(), &self.cfg.name, renew_day, now_day);
    ctx.set_attr(ATTR_DEVICE_ID, AttrValue::bin(dev.bin()));
    ctx.set_attr(ATTR_DEVICE_FLAG, AttrValue::Uint(dev.flag()));
    let issue = dev.is_new() || dev.is_renew();
    let domain = issue.then(|| self.cfg.domain_of(ctx.head()));
    let mut resp = self.inner.call(ctx).await;
    if let Some(domain) = domain {
      let val = dev.cookie_value(now_day);
      resp = resp.set_cookie(format_cookie(
        &self.cfg.name,
        &val,
        MAX_AGE_SEC,
        domain.as_deref(),
      ));
    }
    resp
  }
}

/// One parsed `i` cookie value.
struct CookieValue {
  /// Raw id bytes.
  bin: [u8; DEVICE_ID_LEN],
  /// Issue day in whole Unix days, absent in a bare id value.
  issued: Option<u64>,
}

/// Parses the fixed `<id><day>` layout or a bare `<id>` value.
///
/// A malformed day keeps the id and only forces a reissue, so a corrupted tail
/// does not drop the device identity.
fn parse_cookie_value(val: &str) -> Option<CookieValue> {
  match val.len() {
    DEVICE_ID_B64_LEN => Some(CookieValue {
      bin: b64::decode_exact::<DEVICE_ID_LEN>(val)?,
      issued: None,
    }),
    VALUE_B64_LEN => {
      // The value is untrusted UTF-8, so the split index may fall inside a
      // multi-byte character; only a checked split may reject it.
      let (id, day) = val.split_at_checked(DEVICE_ID_B64_LEN)?;
      let bin = b64::decode_exact::<DEVICE_ID_LEN>(id)?;
      let issued = b64::decode_exact::<DAY_BYTE_LEN>(day)
        .map(|bytes| u64::from(u32::from_be_bytes([0, bytes[0], bytes[1], bytes[2]])));
      Some(CookieValue { bin, issued })
    }
    _ => None,
  }
}

/// Whether the issue day is missing, older than the renewal interval or too
/// far in the future to trust.
fn needs_renew(issued: Option<u64>, now_day: u64, renew_day: u64) -> bool {
  match issued {
    // A bare or corrupted value keeps the id but always refreshes it.
    None => true,
    Some(issued) => {
      // A day beyond the interval into the future is clock skew or tampering,
      // not a reason to trust the value until that day arrives.
      issued > now_day.saturating_add(renew_day) || now_day.saturating_sub(issued) >= renew_day
    }
  }
}

/// Rounds a renewal interval in seconds up to whole days.
fn renew_days(sec: u32) -> u64 {
  u64::from(sec).div_ceil(SEC_PER_DAY)
}

/// Resolves the device id in one pass over the request cookies.
///
/// The id is the first `name` value carrying a decodable id; an invalid
/// duplicate is skipped, so a later valid one still wins.
fn resolve_cookie(
  head: &RequestHead,
  name: &str,
  renew_day: u64,
  now_day: u64,
) -> Option<([u8; DEVICE_ID_LEN], bool)> {
  // A malformed duplicate must not hide a later valid value, so every pair
  // with this name is tried in order.
  head
    .header_all("cookie")
    .flat_map(|line| line.split(';'))
    .filter_map(|item| item.trim().split_once('='))
    .filter(|(key, _)| *key == name)
    .find_map(|(_, val)| {
      let cookie = parse_cookie_value(unquote_cookie(val))?;
      Some((cookie.bin, needs_renew(cookie.issued, now_day, renew_day)))
    })
}

/// Current Unix time in whole days.
fn now_day() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map_or(0, |elapsed| elapsed.as_secs() / SEC_PER_DAY)
}

/// Strips the optional RFC 6265 double quotes around a cookie value.
fn unquote_cookie(val: &str) -> &str {
  let val = val.trim();
  val
    .strip_prefix('"')
    .and_then(|text| text.strip_suffix('"'))
    .unwrap_or(val)
}

/// Whether `text` is a valid RFC host name usable as a cookie domain.
pub(crate) fn is_domain(text: &str) -> bool {
  if text.is_empty() || text.len() > 253 || text.starts_with('.') || text.ends_with('.') {
    return false;
  }
  let mut last = "";
  for label in text.split('.') {
    if label.is_empty()
      || label.len() > 63
      || label.starts_with('-')
      || label.ends_with('-')
      || !label
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
      return false;
    }
    last = label;
  }
  // An all-digit last label is an address, not a top-level domain.
  !last.bytes().all(|b| b.is_ascii_digit())
}

/// Returns the host name of a `Host` value, or `None` for an address or an
/// invalid name.
fn host_name(host: &str) -> Option<&str> {
  let host = host.trim();
  if host.starts_with('[') {
    return None;
  }
  let host = match host.rsplit_once(':') {
    Some((name, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => {
      if name.contains(':') {
        return None;
      }
      name
    }
    _ => host,
  };
  let host = host.strip_suffix('.').unwrap_or(host);
  if host.contains(':') || host.parse::<Ipv4Addr>().is_ok() || !is_domain(host) {
    return None;
  }
  Some(host)
}

/// Whether `host` is `localhost` or a `.localhost` subdomain.
fn is_localhost(host: &str) -> bool {
  const LOCALHOST: &str = "localhost";
  host.eq_ignore_ascii_case(LOCALHOST)
    || host
      .len()
      .checked_sub(LOCALHOST.len() + 1)
      .and_then(|idx| host.get(idx..))
      .is_some_and(|tail| tail.eq_ignore_ascii_case(".localhost"))
}

/// Registrable domain of a `Host` value built from its last `level` labels.
fn auto_domain(host: &str, level: usize) -> Option<String> {
  let host = host_name(host)?;
  if is_localhost(host) {
    return None;
  }
  let dot_cnt = host.bytes().filter(|&b| b == b'.').count();
  if dot_cnt + 1 < level {
    return None;
  }
  let start = if dot_cnt + 1 == level {
    0
  } else {
    host.rmatch_indices('.').nth(level - 1)?.0 + 1
  };
  Some(host.get(start..)?.to_ascii_lowercase())
}

/// Formats one `Set-Cookie` value with the fixed security attributes.
fn format_cookie(name: &str, val: &str, max_age: u32, domain: Option<&str>) -> String {
  debug_assert!(is_token(name.as_bytes()), "{ERR_NAME}");
  debug_assert!(value_ok(val), "{ERR_VALUE}");
  let mut out = String::with_capacity(name.len() + val.len() + 96);
  out.push_str(name);
  out.push('=');
  out.push_str(val);
  out.push_str(";Max-Age=");
  let mut buf = Buffer::new();
  out.push_str(buf.format(max_age));
  out.push(';');
  if let Some(domain) = domain {
    out.push_str("Domain=");
    out.push_str(domain);
    out.push(';');
  }
  out.push_str("Secure;Path=/;Partitioned;HttpOnly");
  out
}

#[cfg(test)]
#[path = "../tests/unit/cookie.rs"]
mod tests;
