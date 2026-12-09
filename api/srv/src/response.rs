//! Response model: status, header list and buffered or streaming body.

use hio_buf::LocalBuf;

use crate::{body::StreamBody, http::StatusCode};

/// Header fields in insertion order.
pub(crate) type HeaderLi = Vec<(String, String)>;

/// Response body.
pub enum Body {
  /// No body follows.
  Empty,
  /// One owned in-memory body.
  Buf(LocalBuf),
  /// A chunked stream produced by a handler task.
  Stream(StreamBody),
}

impl Body {
  /// Length of a buffered body, or `None` for a stream.
  #[inline]
  pub fn len(&self) -> Option<u64> {
    match self {
      Self::Empty => Some(0),
      Self::Buf(buf) => Some(buf.len() as u64),
      Self::Stream(_) => None,
    }
  }

  /// Whether the body carries no buffered byte.
  #[inline]
  pub fn is_empty(&self) -> bool {
    matches!(self, Self::Empty) || matches!(self, Self::Buf(buf) if buf.is_empty())
  }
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
      header_li: Vec::new(),
      body: Body::Empty,
    }
  }

  /// Builds a `200 OK` response with an in-memory body.
  #[inline]
  pub fn ok(body: impl Into<LocalBuf>) -> Self {
    Self::new(StatusCode::OK).body(body.into())
  }

  /// Builds a `200 OK` response from text, copying it into the body buffer.
  #[inline]
  pub fn text(status: StatusCode, text: impl Into<String>) -> Self {
    Self::new(status).body(LocalBuf::from_vec(text.into().into_bytes()))
  }

  /// Builds a response from owned bytes.
  #[inline]
  pub fn bytes(status: StatusCode, bytes: impl Into<Vec<u8>>) -> Self {
    Self::new(status).body(LocalBuf::from_vec(bytes.into()))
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
  pub fn header(mut self, name: impl Into<String>, val: impl Into<String>) -> Self {
    self.header_li.push((name.into(), val.into()));
    self
  }

  /// Appends one `Set-Cookie` field, keeping every earlier cookie.
  #[inline]
  pub fn set_cookie(self, val: impl Into<String>) -> Self {
    self.header("set-cookie", val)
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

  /// Header fields in insertion order.
  #[inline]
  pub fn header_li(&self) -> &[(String, String)] {
    &self.header_li
  }

  /// Response body.
  #[inline]
  pub const fn body_ref(&self) -> &Body {
    &self.body
  }

  /// Splits the response into its parts for the connection writer.
  #[inline]
  pub(crate) fn into_parts(self) -> (StatusCode, HeaderLi, Body) {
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
    Response::bytes(StatusCode::OK, self)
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
