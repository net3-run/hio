//! Response model: status, header list and buffered or streaming body.

use std::borrow::Cow;

use hio_buf::LocalBuf;
use itoa::Buffer;

use crate::{
  body::StreamBody,
  http::{HeaderLi, StatusCode},
};

/// Response body.
pub enum Body {
  /// No body follows.
  Empty,
  /// One owned in-memory body.
  Buf(LocalBuf),
  /// A chunked stream produced by a handler task.
  Stream(StreamBody),
}

/// HTTP response built by a handler or a middleware.
pub struct Response {
  /// Response status.
  status: StatusCode,
  /// Field list in insertion order; `Set-Cookie` may repeat.
  header_li: HeaderLi,
  /// Response body.
  body: Body,
}

impl Response {
  /// Builds an empty response with `status`.
  #[inline]
  pub fn new(status: StatusCode) -> Self {
    Self {
      status,
      header_li: HeaderLi::new(),
      body: Body::Empty,
    }
  }

  /// Builds a `200 OK` response with an in-memory body.
  #[inline]
  pub fn ok(body: impl Into<LocalBuf>) -> Self {
    Self::new(StatusCode::OK).body(body.into())
  }

  /// Builds a response from text, copying it into the body buffer.
  #[inline]
  pub fn text(status: StatusCode, text: impl Into<String>) -> Self {
    Self::new(status).body(LocalBuf::from_vec(text.into().into_bytes()))
  }

  /// Builds a response from an owned byte vector.
  #[inline]
  pub fn from_vec(status: StatusCode, data: impl Into<Vec<u8>>) -> Self {
    Self::new(status).body(LocalBuf::from_vec(data.into()))
  }

  /// Replaces the body.
  #[inline]
  pub fn body(mut self, body: impl Into<LocalBuf>) -> Self {
    self.body = Body::Buf(body.into());
    self
  }

  /// Builds a `200 OK` streaming response.
  #[inline]
  pub fn stream(body: StreamBody) -> Self {
    Self::new(StatusCode::OK).stream_body(body)
  }

  /// Builds a streaming response with an explicit status.
  #[inline]
  pub fn stream_with(status: StatusCode, body: StreamBody) -> Self {
    Self::new(status).stream_body(body)
  }

  /// Builds a `200 OK` streaming response whose head waits for
  /// [`crate::body::ChunkTx::write_head`].
  #[inline]
  pub fn stream_deferred(body: StreamBody) -> Self {
    Self::stream(body.deferred())
  }

  /// Replaces the body with a stream.
  #[inline]
  pub fn stream_body(mut self, body: StreamBody) -> Self {
    self.body = Body::Stream(body);
    self
  }

  /// Appends one header field.
  #[inline]
  pub fn header(
    mut self,
    name: impl Into<Cow<'static, str>>,
    val: impl Into<Cow<'static, str>>,
  ) -> Self {
    self.header_li.push((name.into(), val.into()));
    self
  }

  /// Appends one `Set-Cookie` field, keeping every earlier cookie.
  #[inline]
  pub fn set_cookie(self, val: impl Into<Cow<'static, str>>) -> Self {
    self.header("set-cookie", val)
  }

  /// Advertises HTTP/3 on `port` for one day.
  ///
  /// The value follows RFC 7838: `h3=":PORT"; ma=86400`. A reverse proxy that
  /// terminates QUIC on another port passes that port instead. A zero port is
  /// invalid, and a response that already carries an `alt-svc` field keeps it.
  #[inline]
  pub fn with_alt_svc(self, port: u16) -> Self {
    if port == 0 || self.has_alt_svc() {
      return self;
    }
    self.header("alt-svc", alt_svc_value(port))
  }

  /// Appends the pre-formatted server-wide `Alt-Svc` value unless the handler
  /// already supplied one.
  #[inline]
  pub(crate) fn with_alt_svc_value(self, value: &'static str) -> Self {
    if self.has_alt_svc() {
      return self;
    }
    self.header("alt-svc", value)
  }

  /// Whether the handler already set an `Alt-Svc` field.
  #[inline]
  fn has_alt_svc(&self) -> bool {
    self
      .header_li
      .iter()
      .any(|(name, _)| name.eq_ignore_ascii_case("alt-svc"))
  }

  /// Response status.
  #[inline]
  pub const fn status(&self) -> StatusCode {
    self.status
  }

  /// Replaces the status.
  #[inline]
  pub const fn with_status(mut self, status: StatusCode) -> Self {
    self.status = status;
    self
  }

  /// Splits the response into status, header list and body.
  #[inline]
  pub(crate) fn into_head_body(self) -> (StatusCode, HeaderLi, Body) {
    (self.status, self.header_li, self.body)
  }
}

/// Value a handler may return as a response.
pub trait IntoResponse {
  /// Converts the value into a response.
  fn into_response(self) -> Response;
}

impl IntoResponse for Response {
  #[inline]
  fn into_response(self) -> Response {
    self
  }
}

impl IntoResponse for &'static str {
  #[inline]
  fn into_response(self) -> Response {
    Response::ok(self)
  }
}

impl IntoResponse for String {
  #[inline]
  fn into_response(self) -> Response {
    Response::text(StatusCode::OK, self)
  }
}

impl IntoResponse for Vec<u8> {
  #[inline]
  fn into_response(self) -> Response {
    Response::from_vec(StatusCode::OK, self)
  }
}

impl IntoResponse for StatusCode {
  #[inline]
  fn into_response(self) -> Response {
    Response::new(self)
  }
}

impl IntoResponse for () {
  #[inline]
  fn into_response(self) -> Response {
    Response::new(StatusCode::NO_CONTENT)
  }
}

/// `ma` lifetime of the advertised alternative service, in seconds.
pub const ALT_SVC_MAX_AGE: u32 = 86_400;

/// Builds the `Alt-Svc` value that advertises HTTP/3 on `port`.
#[inline]
pub(crate) fn alt_svc_value(port: u16) -> Cow<'static, str> {
  let mut port_buf = Buffer::new();
  let mut age_buf = Buffer::new();
  let mut value = String::with_capacity(32);
  value.push_str("h3=\":");
  value.push_str(port_buf.format(port));
  value.push_str("\"; ma=");
  value.push_str(age_buf.format(ALT_SVC_MAX_AGE));
  Cow::Owned(value)
}
