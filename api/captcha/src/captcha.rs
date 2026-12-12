//! Captcha retry token carried by the `c` request header.

use core::result::Result as CoreResult;

use hio_api_core::{Ctx, Extract, Result, State, StatusErr};
use hio_http_base::b64;
use hio_srv::RequestHead;

/// Captcha token header name.
pub const CAPTCHA_HEADER: &str = "c";

/// Captcha token of the request.
///
/// An absent header yields an empty token, while a present but malformed
/// base64url value fails extraction with [`State::ArgsInvalid`], so the two
/// cases stay distinguishable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptchaToken(pub Option<Vec<u8>>);

impl CaptchaToken {
  /// Builds an empty token.
  #[inline]
  pub const fn none() -> Self {
    Self(None)
  }

  /// Parses the token from a request head.
  ///
  /// # Errors
  ///
  /// Returns [`State::ArgsInvalid`] when the header is present but is not
  /// canonical unpadded base64url.
  pub fn from_head(head: &RequestHead) -> CoreResult<Self, StatusErr> {
    let Some(text) = head.header(CAPTCHA_HEADER) else {
      return Ok(Self::none());
    };
    let text = text.trim();
    if text.is_empty() {
      // A present but empty header is malformed, not a valid empty token.
      return Err(State::ArgsInvalid.into());
    }
    match b64::decode(text) {
      Some(bin) => Ok(Self(Some(bin))),
      None => Err(State::ArgsInvalid.into()),
    }
  }

  /// Token bytes, if the header was present and valid.
  #[inline]
  pub fn as_ref(&self) -> Option<&[u8]> {
    self.0.as_deref()
  }

  /// Whether the request carried a valid token.
  #[inline]
  pub const fn is_some(&self) -> bool {
    self.0.is_some()
  }

  /// Token bytes, or [`State::Captcha`] when the request carried none.
  ///
  /// The [`StatusErr`] converts into [`hio_api_core::ApiErr`] for every business
  /// error type, so a business function can forward it with `?`.
  ///
  /// # Errors
  ///
  /// Returns [`State::Captcha`] when the token is absent.
  pub fn require(&self) -> CoreResult<&[u8], StatusErr> {
    self
      .0
      .as_deref()
      .ok_or_else(|| StatusErr::from(State::Captcha))
  }
}

impl Extract for CaptchaToken {
  async fn from_ctx(ctx: &Ctx) -> Result<Self> {
    Self::from_head(ctx.head()).map_err(Into::into)
  }
}
