//! Server error type.

use core::result::Result as CoreResult;

use hio_trait::IoError;
use thiserror::Error;

use crate::http::StatusCode;

/// Error reported by the HTTP/1.1 server.
#[derive(Debug, Error)]
pub enum SrvError {
  /// Transport failure.
  #[error(transparent)]
  Io(#[from] IoError),
  /// A request line or field violated the HTTP/1.1 grammar or anti-smuggling
  /// rules.
  #[error("bad request: {0}")]
  BadRequest(&'static str),
  /// The request head passed the configured ceiling.
  #[error("request head too large")]
  HeadTooLarge,
  /// The request body passed the configured ceiling.
  #[error("request body too large")]
  BodyTooLarge,
  /// A transfer coding other than `chunked` was requested.
  #[error("unsupported transfer coding: {0}")]
  Unsupported(&'static str),
  /// The peer closed the connection before the message was complete.
  #[error("unexpected end of input")]
  UnexpectedEof,
  /// The response stream was dropped before it could be sent.
  #[error("response stream closed")]
  Closed,
}

impl SrvError {
  /// Whether the request itself caused the error, so the server should answer
  /// with a status instead of closing silently.
  #[inline]
  pub const fn is_client_error(&self) -> bool {
    matches!(
      self,
      Self::BadRequest(_) | Self::HeadTooLarge | Self::BodyTooLarge | Self::Unsupported(_)
    )
  }

  /// Status code the server answers this error with.
  #[inline]
  pub const fn status(&self) -> StatusCode {
    match self {
      Self::BadRequest(_) | Self::UnexpectedEof => StatusCode::BAD_REQUEST,
      Self::HeadTooLarge => StatusCode::HEADER_TOO_LARGE,
      Self::BodyTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
      Self::Unsupported(_) => StatusCode::NOT_IMPLEMENTED,
      Self::Io(_) | Self::Closed => StatusCode::INTERNAL_SERVER_ERROR,
    }
  }
}

/// Result alias of the server crate.
pub type Result<T> = CoreResult<T, SrvError>;
