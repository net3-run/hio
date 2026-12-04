//! Request model, URL resolution and the shared request builder.

use core::str::from_utf8_unchecked;
use std::{
  fmt::{Debug, Display, Formatter, Result as FmtResult},
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut};
use hio_exec::SystemClock;
use hio_fs::File;
use hio_trait::{Clock, IoBuf};
use itoa::Buffer;

use super::{Client, ReqDriver, Response};
use crate::{
  auth::{SmolAuth, parse_url},
  error::{ReqError, Result},
  h1::{HeadSpec, HeaderRef, is_token},
  h2::{H2Stream, is_bad_field},
  mid::{HeaderTarget, Mid, Next, RetryReq},
};

/// Bytes requested from a file per HTTP/2 upload chunk.
pub(super) const H2_FILE_CHUNK: u64 = 16 * 1024;

/// HTTP request method.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Method {
  /// `GET`.
  Get,
  /// `POST`.
  Post,
  /// `PUT`.
  Put,
  /// `DELETE`.
  Delete,
  /// `HEAD`.
  Head,
  /// `PATCH`.
  Patch,
  /// `OPTIONS`.
  Options,
  /// Any other RFC 9110 token, validated on construction.
  Other(Box<str>),
}

impl Method {
  /// Builds a method from an RFC 9110 token.
  ///
  /// Method tokens are case-sensitive (RFC 9110 section 9.1), so a lowercase
  /// spelling is rejected instead of silently rewritten to upper case.
  ///
  /// # Errors
  ///
  /// Returns [`ReqError::InvalidMethod`] for an empty, non-token or non-upper
  /// case spelling.
  pub fn custom(name: &str) -> Result<Self> {
    let known = match name {
      "GET" => Some(Self::Get),
      "POST" => Some(Self::Post),
      "PUT" => Some(Self::Put),
      "DELETE" => Some(Self::Delete),
      "HEAD" => Some(Self::Head),
      "PATCH" => Some(Self::Patch),
      "OPTIONS" => Some(Self::Options),
      _ => None,
    };
    if let Some(method) = known {
      return Ok(method);
    }
    if !is_token(name.as_bytes()) || name.bytes().any(|byte| byte.is_ascii_lowercase()) {
      return Err(ReqError::InvalidMethod);
    }
    Ok(Self::Other(name.into()))
  }

  /// Wire spelling of the method.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Get => "GET",
      Self::Post => "POST",
      Self::Put => "PUT",
      Self::Delete => "DELETE",
      Self::Head => "HEAD",
      Self::Patch => "PATCH",
      Self::Options => "OPTIONS",
      Self::Other(name) => name,
    }
  }

  /// Whether repeating the method cannot change server state.
  #[inline]
  pub const fn is_idempotent(&self) -> bool {
    matches!(
      self,
      Self::Get | Self::Head | Self::Put | Self::Delete | Self::Options
    )
  }
}

impl Display for Method {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.write_str(self.as_str())
  }
}

/// HTTP response status code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StatusCode(pub u16);

impl StatusCode {
  /// Numeric code.
  #[inline]
  pub const fn as_u16(self) -> u16 {
    self.0
  }

  /// Reports whether the code is in the `2xx` success class.
  #[inline]
  pub const fn is_success(self) -> bool {
    self.0 >= 200 && self.0 < 300
  }
}

impl Display for StatusCode {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    Display::fmt(&self.0, f)
  }
}

/// One owned header field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderPair {
  /// Field name, stored lower case so HTTP/2 never has to rewrite it.
  pub name: Box<str>,
  /// Field value.
  pub val: Box<str>,
}

impl HeaderPair {
  /// Builds a field and lowercases its name.
  pub fn new(name: impl Into<Box<str>>, val: impl Into<Box<str>>) -> Self {
    let name = name.into();
    let lowered = if name.as_bytes().iter().any(u8::is_ascii_uppercase) {
      name.to_ascii_lowercase().into_boxed_str()
    } else {
      name
    };
    Self {
      name: lowered,
      val: val.into(),
    }
  }
}

/// Request body.
pub enum Body<D: ReqDriver> {
  /// No body follows.
  Empty,
  /// Owned in-memory body.
  Buf(LocalBuf),
  /// A range of an open file, sent with `send-file` when the transport allows.
  File {
    /// Open file.
    file: File<D>,
    /// First byte of the range.
    offset: u64,
    /// Byte count of the range.
    len: u64,
  },
}

impl<D: ReqDriver> Body<D> {
  /// Body length when a `Content-Length` field applies.
  ///
  /// The empty variant sends no framing field at all; an in-memory body of zero
  /// bytes still reports `Some(0)` so an empty `POST` carries `Content-Length: 0`.
  #[inline]
  pub fn len(&self) -> Option<u64> {
    match self {
      Self::Empty => None,
      Self::Buf(buf) => Some(buf.len() as u64),
      Self::File { len, .. } => Some(*len),
    }
  }

  /// Whether no body byte follows.
  #[inline]
  pub fn is_empty(&self) -> bool {
    matches!(self, Self::Empty)
  }

  /// Independent copy for a replay.
  fn try_clone(&self) -> Option<Self> {
    match self {
      Self::Empty => Some(Self::Empty),
      Self::Buf(buf) => Some(Self::Buf(buf.clone())),
      Self::File { .. } => None,
    }
  }
}

impl<D: ReqDriver> Debug for Body<D> {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    match self {
      Self::Empty => f.write_str("Empty"),
      Self::Buf(buf) => f.debug_tuple("Buf").field(&buf.len()).finish(),
      Self::File { offset, len, .. } => f
        .debug_struct("File")
        .field("offset", offset)
        .field("len", len)
        .finish(),
    }
  }
}

/// ALPN preference of one client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlpnPolicy {
  /// Offer and accept only HTTP/1.1.
  Http1Only,
  /// Offer `h2` and `http/1.1` and dispatch on the negotiated protocol.
  #[default]
  Auto,
  /// Use HTTP/2 without negotiation: prior knowledge on plaintext, `h2` only
  /// over TLS.
  H2PriorKnowledge,
}

/// Per-request timeout overrides.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct ReqTimeout {
  /// Overall request deadline up to response headers.
  pub(super) total: Option<Duration>,
  /// Per-read idle timeout across TLS handshake, response headers and body chunks.
  pub(super) read: Option<Duration>,
}

/// One HTTP request ready to be sent.
pub struct Request<D: ReqDriver> {
  /// Request method.
  pub(super) method: Method,
  /// Target authority.
  pub(super) auth: SmolAuth,
  /// Origin-form request target with a leading `/`.
  pub(super) target: LocalBuf,
  /// User and default fields.
  pub(super) header_li: Vec<HeaderPair>,
  /// Request body.
  pub(super) body: Body<D>,
  /// Per-request timeout overrides.
  pub(super) timeout: ReqTimeout,
}

impl<D: ReqDriver> Request<D> {
  /// Request method.
  #[inline]
  pub const fn method(&self) -> &Method {
    &self.method
  }

  /// Request authority.
  #[inline]
  pub const fn auth(&self) -> &SmolAuth {
    &self.auth
  }

  /// Origin-form target.
  #[inline]
  pub fn target(&self) -> &str {
    // SAFETY: `target` is only constructed from valid UTF-8 strings in `origin_target_buf`.
    unsafe { from_utf8_unchecked(&self.target) }
  }

  /// Whether the method is idempotent.
  #[inline]
  pub const fn is_idempotent(&self) -> bool {
    self.method.is_idempotent()
  }

  /// Independent copy when the body can be replayed.
  pub(super) fn try_clone(&self) -> Option<Self> {
    Some(Self {
      method: self.method.clone(),
      auth: self.auth.clone(),
      target: self.target.clone(),
      header_li: self.header_li.clone(),
      body: self.body.try_clone()?,
      timeout: self.timeout,
    })
  }

  /// Copy with another method, authority and target and no body.
  pub(super) fn rebound(&self, method: Method, auth: SmolAuth, target: LocalBuf) -> Self {
    Self {
      method,
      auth,
      target,
      header_li: self.header_li.clone(),
      body: Body::Empty,
      timeout: self.timeout,
    }
  }
}

impl<D: ReqDriver> RetryReq for Request<D> {
  #[inline]
  fn is_idempotent(&self) -> bool {
    self.method.is_idempotent()
  }

  #[inline]
  fn retry_clone(&self) -> Option<Self> {
    self.try_clone()
  }
}

impl<D: ReqDriver> HeaderTarget for Request<D> {
  fn has_header(&self, name: &str) -> bool {
    self
      .header_li
      .iter()
      .any(|pair| pair.name.eq_ignore_ascii_case(name))
  }

  fn put_header(&mut self, name: &str, val: &str) {
    self.header_li.push(HeaderPair::new(name, val));
  }
}

/// Body storage of one request builder.
#[doc(hidden)]
pub trait BuilderBody: Sized {
  /// No body.
  fn empty() -> Self;
  /// Adopts an owned in-memory body without a copy.
  fn from_local(buf: LocalBuf) -> Self;
  /// Copies the visible prefix of `src` into a new in-memory body.
  fn from_copy(src: &[u8]) -> Self;
}

impl<D: ReqDriver> BuilderBody for Body<D> {
  #[inline]
  fn empty() -> Self {
    Self::Empty
  }

  #[inline]
  fn from_local(buf: LocalBuf) -> Self {
    Self::Buf(buf)
  }

  #[inline]
  fn from_copy(src: &[u8]) -> Self {
    Self::Buf(LocalBuf::copy_from_slice(src))
  }
}

/// Fields of one request builder, shared by both builder flavours.
pub(super) struct BuilderState<B> {
  /// Request method.
  pub(super) method: Method,
  /// Absolute URL.
  pub(super) url: Box<str>,
  /// User fields.
  pub(super) header_li: Vec<HeaderPair>,
  /// Request body.
  pub(super) body: B,
  /// Per-request timeout overrides.
  pub(super) timeout: ReqTimeout,
}

/// Builder returned by the client and default-client request constructors.
///
/// `H` is the handle the request is sent through: a borrowed [`Client`] for the
/// typed builder, `()` for the thread-local default client. The field methods
/// live here once, so both flavours share one implementation.
#[doc(hidden)]
pub struct Builder<H, B> {
  /// Client handle, or `()` for the thread-local sender.
  pub(super) handle: H,
  /// Request fields.
  pub(super) state: BuilderState<B>,
}

impl<H, B: BuilderBody> Builder<H, B> {
  /// Starts a builder over `handle`.
  pub(super) fn start(handle: H, method: Method, url: impl Into<Box<str>>) -> Self {
    Self {
      handle,
      state: BuilderState {
        method,
        url: url.into(),
        header_li: Vec::new(),
        body: B::empty(),
        timeout: ReqTimeout::default(),
      },
    }
  }

  /// Appends one field.
  pub fn header(mut self, name: impl Into<Box<str>>, val: impl Into<Box<str>>) -> Self {
    self.state.header_li.push(HeaderPair::new(name, val));
    self
  }

  /// Sets an in-memory body by copying the visible prefix of `buf`.
  pub fn body_buf(mut self, buf: impl IoBuf) -> Self {
    self.state.body = B::from_copy(buf.as_init());
    self
  }

  /// Sets an in-memory body without a copy.
  pub fn body_local(mut self, buf: LocalBuf) -> Self {
    self.state.body = B::from_local(buf);
    self
  }

  /// Sets the per-request deadline.
  pub fn timeout(mut self, timeout: Duration) -> Self {
    self.state.timeout.total = Some(timeout);
    self
  }

  /// Sets the per-request idle timeout for TLS handshakes, response headers and
  /// body chunks.
  pub fn read_timeout(mut self, timeout: Duration) -> Self {
    self.state.timeout.read = Some(timeout);
    self
  }

  /// Serializes `val` into a JSON body.
  ///
  /// # Errors
  ///
  /// Forwards a `sonic-rs` encoding failure.
  #[cfg(feature = "json")]
  pub fn json_body<T: sonic_rs::Serialize>(mut self, val: &T) -> Result<Self> {
    // `LocalBuf` adopts the encoder vector instead of copying it a second time.
    self.state.body = B::from_local(LocalBuf::from_vec(sonic_rs::to_vec(val)?));
    self.state.header_li.push(HeaderPair::new(
      "content-type",
      "application/json; charset=utf-8",
    ));
    Ok(self)
  }
}

impl<D: ReqDriver> BuilderState<Body<D>> {
  /// Resolves the URL and assembles one request.
  pub(super) fn into_request(self) -> Result<Request<D>> {
    let Self {
      method,
      url,
      header_li,
      body,
      timeout,
    } = self;
    build_request(method, &url, header_li, body, timeout)
  }
}

/// Typed request builder of one [`Client`].
pub type RequestBuilder<'a, D, C = SystemClock> = Builder<&'a Client<D, C>, Body<D>>;

impl<D: ReqDriver, C: Clock + 'static> Builder<&Client<D, C>, Body<D>> {
  /// Sets a file range as the body.
  pub fn body_file(mut self, file: File<D>, offset: u64, len: u64) -> Self {
    self.state.body = Body::File { file, offset, len };
    self
  }

  /// Sends the request through the client pipeline.
  ///
  /// # Errors
  ///
  /// Returns URL, transport, protocol, TLS and timeout failures.
  pub async fn send(self) -> Result<Response<D, C>> {
    let Builder { handle, state } = self;
    handle.execute(state.into_request()?).await
  }

  /// Sends the request through one extra [`Mid`] middleware.
  ///
  /// The middleware wraps the concrete [`Client::execute`] service, so the
  /// chain stays monomorphic.
  ///
  /// # Errors
  ///
  /// Returns URL, transport, protocol, TLS and timeout failures, plus whatever
  /// the middleware reports.
  pub async fn send_with<M>(self, mid: M) -> Result<Response<D, C>>
  where
    M: Mid<Request<D>, Response<D, C>>,
  {
    let Builder { handle, state } = self;
    let request = state.into_request()?;
    let svc = async move |req: Request<D>| handle.execute(req).await;
    mid.run(request, Next::new(&svc)).await
  }

  /// Resolves the URL into a sendable request.
  ///
  /// # Errors
  ///
  /// Returns [`ReqError::InvalidUrl`] for a malformed URL.
  pub fn into_request(self) -> Result<Request<D>> {
    self.state.into_request()
  }
}

/// Parses `url` and assembles one request.
pub(super) fn build_request<D: ReqDriver>(
  method: Method,
  url: &str,
  header_li: Vec<HeaderPair>,
  body: Body<D>,
  timeout: ReqTimeout,
) -> Result<Request<D>> {
  let (auth, target) = parse_url(url)?;
  Ok(Request {
    method,
    auth,
    target: origin_target_buf(target),
    header_li,
    body,
    timeout,
  })
}

/// Extracts the borrowed head specification of one HTTP/1.1 request.
///
/// Returning a borrowed spec instead of a serialized buffer avoids a heap allocation
/// and per-request authority string formatting on every exchange.
pub(super) fn h1_head_spec<D: ReqDriver>(
  req: &Request<D>,
) -> HeadSpec<'_, impl Iterator<Item = (&str, &str)>> {
  let has_host = req
    .header_li
    .iter()
    .any(|pair| pair.name.eq_ignore_ascii_case("host"));
  let host = (!has_host).then(|| {
    let port = (req.auth.port() != req.auth.scheme().default_port()).then_some(req.auth.port());
    (req.auth.host(), port)
  });
  let content_len = req.body.len();
  let field_li = req.header_li.iter().filter_map(|pair| {
    if pair.name.eq_ignore_ascii_case("content-length")
      || pair.name.eq_ignore_ascii_case("transfer-encoding")
    {
      None
    } else {
      Some((pair.name.as_ref(), pair.val.as_ref()))
    }
  });
  HeadSpec {
    method: req.method.as_str(),
    target: req.target(),
    host,
    content_len,
    header_li: field_li,
  }
}

/// Whether a request carries `Connection: close`.
///
/// The field is forwarded as the caller wrote it, so the connection cannot be
/// reused by the server even though the response head never mentions it.
pub(super) fn h1_close_requested<D: ReqDriver>(req: &Request<D>) -> bool {
  req.header_li.iter().any(|pair| {
    pair.name.eq_ignore_ascii_case("connection")
      && pair
        .val
        .split(',')
        .any(|token| token.trim().eq_ignore_ascii_case("close"))
  })
}

/// Whether an HTTP/2 request omits `name` or the given `te` value.
///
/// RFC 9113 section 8.2.2 keeps `te` only when it names `trailers`, which is the
/// one transfer coding HTTP/2 carries as an ordinary field. Every other value
/// is connection-specific, like the fields that never reach the wire at all;
/// `host` is replaced by the `:authority` pseudo-header.
pub(super) fn h2_skip_field(name: &str, val: &str) -> bool {
  match name {
    "host" => true,
    "te" => !val.eq_ignore_ascii_case("trailers"),
    _ => is_bad_field(name.as_bytes()),
  }
}

/// Uploads a file range over one HTTP/2 stream.
pub(super) async fn send_file_h2<D: ReqDriver>(
  file: &File<D>,
  stream: &mut H2Stream,
  offset: u64,
  len: u64,
) -> Result<()> {
  let end = offset.saturating_add(len);
  let mut pos = offset;
  while pos < end {
    let want = (end - pos).min(H2_FILE_CHUNK);
    let want = usize::try_from(want).unwrap_or(usize::MAX);
    let buf = LocalBufMut::with_shared_cap(want);
    let (res, buf) = file.read_at(buf, pos).await;
    let got = res?;
    if got == 0 {
      return Err(ReqError::UnexpectedEof);
    }
    pos += got as u64;
    let last = pos >= end;
    stream.send_data(buf.freeze(), last).await?;
  }
  if len == 0 {
    stream.send_data(LocalBuf::new(), true).await?;
  }
  Ok(())
}

/// Normalizes a parsed target into an origin-form [`LocalBuf`].
pub(super) fn origin_target_buf(target: &str) -> LocalBuf {
  if target.is_empty() || target == "/" {
    LocalBuf::from_static(b"/")
  } else if target.starts_with('/') {
    LocalBuf::copy_from_slice(target.as_bytes())
  } else {
    let mut out = LocalBufMut::with_cap(target.len() + 1);
    out.put_u8(b'/');
    out.put_slice(target.as_bytes());
    out.freeze()
  }
}

/// Request authority text used by the `Host` field and `:authority`.
pub(super) fn authority_text(auth: &SmolAuth) -> String {
  if auth.port() == auth.scheme().default_port() {
    auth.host().into()
  } else {
    let mut out = String::with_capacity(auth.host().len() + 6);
    out.push_str(auth.host());
    out.push(':');
    let mut num = Buffer::new();
    out.push_str(num.format(auth.port()));
    out
  }
}

/// Request head fields used by the HTTP/2 exchange.
pub(super) fn h2_head_field_li<'a, D: ReqDriver>(
  req: &'a Request<D>,
  authority: &'a str,
) -> Vec<HeaderRef<'a>> {
  let mut header_li = Vec::with_capacity(4 + req.header_li.len());
  header_li.push(HeaderRef {
    name: ":method",
    val: req.method.as_str(),
  });
  header_li.push(HeaderRef {
    name: ":scheme",
    val: req.auth.scheme().as_str(),
  });
  header_li.push(HeaderRef {
    name: ":authority",
    val: authority,
  });
  header_li.push(HeaderRef {
    name: ":path",
    val: req.target(),
  });
  for pair in &req.header_li {
    if h2_skip_field(&pair.name, &pair.val) {
      continue;
    }
    header_li.push(HeaderRef {
      name: &pair.name,
      val: &pair.val,
    });
  }
  header_li
}
