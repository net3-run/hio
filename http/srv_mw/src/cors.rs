//! Cross-origin resource sharing middleware.

use std::borrow::Cow;

use hio_http_base::vocab::{Method, StatusCode};
use hio_srv::{Ctx as SrvCtx, Layer, Response, Service};
use itoa::Buffer;

/// Allowed-origin policy of [`Cors`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CorsOrigin {
  /// Answer every origin with `*`.
  ///
  /// A credentialed response reflects the request origin instead, because a
  /// browser rejects `*` together with `Access-Control-Allow-Credentials`.
  Any,
  /// Reflect whatever origin the request carries.
  Echo,
  /// Reflect only the listed origins.
  Fixed(Vec<String>),
}

impl Default for CorsOrigin {
  #[inline]
  fn default() -> Self {
    Self::Any
  }
}

/// Default preflight cache lifetime in seconds.
const DEFAULT_MAX_AGE_SEC: u32 = 86_400;

/// Allowed-origin policy shared by [`Cors`] and its service.
///
/// Kept apart from the preflight strings so a wrapped service does not carry
/// the full configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
struct OriginPolicy {
  /// Allowed-origin policy.
  origin: CorsOrigin,
  /// Whether credentials may accompany the request.
  credential: bool,
}

impl OriginPolicy {
  /// Whether the response fields depend on the request origin.
  ///
  /// Such a response must always vary on `Origin`, even when the request omits
  /// it, so a shared cache cannot serve one origin's response to another.
  const fn vary_origin(&self) -> bool {
    match &self.origin {
      CorsOrigin::Any => self.credential,
      CorsOrigin::Echo | CorsOrigin::Fixed(_) => true,
    }
  }

  /// Origin value to echo for the request, if the policy allows it.
  fn allow_origin(&self, origin: Option<&str>) -> Option<Cow<'static, str>> {
    match &self.origin {
      // A credentialed response must reflect the origin: `*` is rejected by
      // browsers, and an absent origin leaves nothing to reflect.
      CorsOrigin::Any if self.credential => origin.map(|origin| Cow::Owned(origin.to_owned())),
      CorsOrigin::Any => Some(Cow::Borrowed("*")),
      CorsOrigin::Echo => origin.map(|origin| Cow::Owned(origin.to_owned())),
      CorsOrigin::Fixed(allow_li) => {
        let origin = origin?;
        allow_li
          .iter()
          .any(|allowed| allowed == origin)
          .then(|| Cow::Owned(origin.to_owned()))
      }
    }
  }

  /// Appends the origin fields shared by actual and preflight responses.
  fn origin_fields(&self, mut resp: Response, allow: Option<Cow<'static, str>>) -> Response {
    if self.vary_origin() {
      resp = resp.header("vary", "Origin");
    }
    if let Some(allow) = allow {
      resp = resp.header("access-control-allow-origin", allow);
      if self.credential {
        resp = resp.header("access-control-allow-credentials", "true");
      }
    }
    resp
  }
}

/// CORS middleware.
///
/// A preflight `OPTIONS` request is answered with `204 No Content` without
/// reaching the router; other responses gain the matching CORS fields.
#[derive(Debug, Clone)]
pub struct Cors {
  /// Allowed-origin policy.
  policy: OriginPolicy,
  /// Methods advertised to a preflight request.
  method_li: Vec<String>,
  /// Request headers advertised to a preflight request.
  header_li: Vec<String>,
  /// Preflight cache lifetime.
  max_age: u32,
}

impl Default for Cors {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl Cors {
  /// Builds the default policy: any origin without credentials, and the
  /// common methods.
  pub fn new() -> Self {
    Self {
      policy: OriginPolicy {
        origin: CorsOrigin::Any,
        credential: false,
      },
      method_li: ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"]
        .map(str::to_owned)
        .to_vec(),
      header_li: ["content-type"].map(str::to_owned).to_vec(),
      max_age: DEFAULT_MAX_AGE_SEC,
    }
  }

  /// Replaces the allowed-origin policy.
  #[inline]
  pub fn with_origin(mut self, origin: CorsOrigin) -> Self {
    self.policy.origin = origin;
    self
  }

  /// Allows one request method.
  #[inline]
  pub fn allow_method(mut self, method: impl Into<String>) -> Self {
    self.method_li.push(method.into());
    self
  }

  /// Allows one request header.
  #[inline]
  pub fn allow_header(mut self, header: impl Into<String>) -> Self {
    self.header_li.push(header.into());
    self
  }

  /// Sets whether credentials may accompany the request.
  #[inline]
  pub const fn with_credential(mut self, credential: bool) -> Self {
    self.policy.credential = credential;
    self
  }

  /// Replaces the preflight cache lifetime.
  #[inline]
  pub const fn with_max_age(mut self, sec: u32) -> Self {
    self.max_age = sec;
    self
  }
}

/// Service produced by [`Cors`].
pub struct CorsSvc<Inner> {
  /// Wrapped service.
  inner: Inner,
  /// Allowed-origin policy.
  policy: OriginPolicy,
  /// Pre-joined allowed methods.
  method_str: String,
  /// Pre-joined allowed request headers.
  header_str: String,
  /// Pre-formatted preflight cache lifetime.
  max_age_str: String,
}

impl<Inner> Layer<Inner> for Cors {
  type Service = CorsSvc<Inner>;

  #[inline]
  fn wrap(&self, inner: Inner) -> Self::Service {
    let mut buf = Buffer::new();
    CorsSvc {
      inner,
      policy: self.policy.clone(),
      method_str: self.method_li.join(", "),
      header_str: self.header_li.join(", "),
      max_age_str: buf.format(self.max_age).to_owned(),
    }
  }
}

impl<Inner> CorsSvc<Inner> {
  /// Builds the preflight response.
  fn preflight(&self, allow: Option<Cow<'static, str>>) -> Response {
    let allowed = allow.is_some();
    let resp = self
      .policy
      .origin_fields(Response::new(StatusCode::NO_CONTENT), allow);
    if !allowed {
      return resp;
    }
    resp
      .header("access-control-allow-methods", self.method_str.clone())
      .header("access-control-allow-headers", self.header_str.clone())
      .header("access-control-max-age", self.max_age_str.clone())
  }
}

impl<S, Inner: Service<S>> Service<S> for CorsSvc<Inner> {
  async fn call(&self, ctx: SrvCtx<S>) -> Response {
    // An empty `Origin` is not a usable source, and a duplicate `Origin` is
    // ambiguous: it is rejected rather than echoing whichever line came first.
    // Only `OPTIONS` carrying `Access-Control-Request-Method` is a preflight; a
    // plain `OPTIONS` reaches the router.
    //
    // Under a wildcard policy without credentials the answer is always `*`,
    // independent of the request origin, so only a preflight or an
    // origin-dependent policy needs to scan the header at all.
    let is_options = ctx.method() == Method::Options;
    let origin = if is_options || self.policy.vary_origin() {
      let mut origin_li = ctx.head().header_all("origin");
      match (origin_li.next(), origin_li.next()) {
        (Some(origin), None) if !origin.is_empty() => Some(origin),
        _ => None,
      }
    } else {
      None
    };
    let allow = self.policy.allow_origin(origin);
    if is_options && origin.is_some() && ctx.header("access-control-request-method").is_some() {
      return self.preflight(allow);
    }
    let resp = self.inner.call(ctx).await;
    self.policy.origin_fields(resp, allow)
  }
}
