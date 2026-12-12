//! Per-call status code carried inside one response frame.

use core::fmt::{Display, Formatter, Result as FmtResult};

use icode::Encode;

use crate::error::ApiErr;

/// Status of one RPC call inside the response stream.
///
/// The numeric values are part of the wire protocol and never change.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
  /// Unary success; the payload is the encoded return value.
  Ok = 0,
  /// One server-streaming item; the payload is the encoded item.
  StreamItem = 1,
  /// A server stream ended normally; the payload is empty.
  StreamEnd = 2,
  /// The call returned a business error; the payload is its encoding.
  Err = 3,
  /// Human verification is required; the payload is the optional challenge.
  Captcha = 10,
  /// The caller is not signed in or the session expired.
  NeedSignin = 11,
  /// The caller lacks the required permission.
  NoPermission = 12,
  /// The caller exceeded a rate limit.
  RateLimit = 13,
  /// The function id is unknown or retired.
  MissFunc = 100,
  /// The request body or one argument failed to decode.
  ArgsInvalid = 101,
  /// The batch or one argument exceeded its limit.
  BatchLimit = 102,
  /// The server hit an unexpected internal failure.
  Internal = 103,
  /// A middleware rejected or failed the call.
  MiddlewareErr = 104,
}

impl State {
  /// Decodes a wire status byte.
  #[inline]
  pub const fn from_u8(raw: u8) -> Option<Self> {
    match raw {
      0 => Some(Self::Ok),
      1 => Some(Self::StreamItem),
      2 => Some(Self::StreamEnd),
      3 => Some(Self::Err),
      10 => Some(Self::Captcha),
      11 => Some(Self::NeedSignin),
      12 => Some(Self::NoPermission),
      13 => Some(Self::RateLimit),
      100 => Some(Self::MissFunc),
      101 => Some(Self::ArgsInvalid),
      102 => Some(Self::BatchLimit),
      103 => Some(Self::Internal),
      104 => Some(Self::MiddlewareErr),
      _ => None,
    }
  }

  /// Wire byte of this status.
  #[inline]
  pub const fn as_u8(self) -> u8 {
    self as u8
  }

  /// Whether the status ends its call.
  ///
  /// Only [`State::StreamItem`] may follow another frame of the same call.
  #[inline]
  pub const fn is_terminal(self) -> bool {
    !matches!(self, Self::StreamItem)
  }

  /// Builds a status error carrying `val` encoded with icode.
  #[inline]
  pub fn with<E, T: Encode + ?Sized>(self, val: &T) -> ApiErr<E> {
    ApiErr::Status(self, icode::encode(val))
  }
}

impl Display for State {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    let name = match self {
      Self::Ok => "ok",
      Self::StreamItem => "stream item",
      Self::StreamEnd => "stream end",
      Self::Err => "business error",
      Self::Captcha => "captcha",
      Self::NeedSignin => "need signin",
      Self::NoPermission => "no permission",
      Self::RateLimit => "rate limit",
      Self::MissFunc => "miss func",
      Self::ArgsInvalid => "args invalid",
      Self::BatchLimit => "batch limit",
      Self::Internal => "internal",
      Self::MiddlewareErr => "middleware error",
    };
    f.write_str(name)
  }
}
