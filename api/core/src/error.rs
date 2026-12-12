//! Error model and wire-decoding errors.

use core::{
  error::Error as CoreError,
  fmt::{Debug, Display, Formatter, Result as FmtResult},
  result::Result as CoreResult,
};

use icode::Encode;
use thiserror::Error;

use crate::state::State;

/// Error returned by one RPC call.
///
/// [`ApiErr::Status`] carries a framework status and an already encoded
/// payload. [`ApiErr::Biz`] carries the strongly typed business error, encoded
/// only when the frame is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiErr<E = ()> {
  /// Framework status with its optional payload.
  Status(State, Vec<u8>),
  /// Strongly typed business error.
  Biz(E),
}

/// Result alias of one RPC call.
pub type Result<T, E = ()> = CoreResult<T, ApiErr<E>>;

impl<E> From<State> for ApiErr<E> {
  #[inline]
  fn from(state: State) -> Self {
    Self::Status(state, Vec::new())
  }
}

// `State` deliberately does not implement `Encode`, so this blanket impl and
// the `From<State>` impl above cannot overlap.
impl<E: Encode> From<E> for ApiErr<E> {
  #[inline]
  fn from(err: E) -> Self {
    Self::Biz(err)
  }
}

impl<E: Display> Display for ApiErr<E> {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    match self {
      Self::Status(state, _) => write!(f, "rpc status: {state}"),
      Self::Biz(err) => write!(f, "rpc business error: {err}"),
    }
  }
}

impl<E: Debug + Display> CoreError for ApiErr<E> {}

/// Framework status failure of a context extractor.
///
/// [`StatusErr`] converts into [`ApiErr`] for every business error type, so a
/// business function may forward it with `?` whether it returns
/// [`Result<T>`] or [`Result<T, BizErr>`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusErr(pub State, pub Vec<u8>);

impl Display for StatusErr {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    write!(f, "rpc status: {}", self.0)
  }
}

impl CoreError for StatusErr {}

impl From<State> for StatusErr {
  #[inline]
  fn from(state: State) -> Self {
    Self(state, Vec::new())
  }
}

impl From<ApiErr<()>> for StatusErr {
  fn from(err: ApiErr<()>) -> Self {
    match err {
      ApiErr::Status(state, raw) => Self(state, raw),
      ApiErr::Biz(()) => Self(State::Internal, Vec::new()),
    }
  }
}

// `StatusErr` deliberately does not implement `Encode`, so this impl and the
// `From<E: Encode>` impl above cannot overlap.
impl<E> From<StatusErr> for ApiErr<E> {
  #[inline]
  fn from(err: StatusErr) -> Self {
    Self::Status(err.0, err.1)
  }
}

/// Malformed response frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FrameErr {
  /// The buffer ended inside a varint, a state byte or a payload.
  #[error("truncated frame")]
  Truncated,
  /// A varint did not fit the target integer width.
  #[error("varint overflow")]
  Overflow,
  /// A varint used more bytes than its value needs.
  #[error("non-canonical varint")]
  NonCanonical,
  /// The state byte is not a known [`State`].
  #[error("unknown frame state {0}")]
  BadState(u8),
}
