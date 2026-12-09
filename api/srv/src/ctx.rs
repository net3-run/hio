//! Per-request context: connection peer, parsed head, body and local state.

use core::{
  cell::Cell,
  fmt::{Display, Formatter, Result as FmtResult},
  net::{IpAddr, SocketAddr},
};
use std::rc::Rc;

use hio_buf::LocalBuf;

use crate::{
  h1::RequestHead,
  http::{Method, Version},
};

/// Address of the connected peer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PeerAddr(SocketAddr);

impl PeerAddr {
  /// Wraps one socket address.
  #[inline]
  pub const fn new(addr: SocketAddr) -> Self {
    Self(addr)
  }

  /// Inner socket address.
  #[inline]
  pub const fn get(self) -> SocketAddr {
    self.0
  }

  /// IP address of the peer.
  #[inline]
  pub const fn ip(self) -> IpAddr {
    self.0.ip()
  }

  /// Port of the peer.
  #[inline]
  pub const fn port(self) -> u16 {
    self.0.port()
  }
}

impl Display for PeerAddr {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    Display::fmt(&self.0, f)
  }
}

impl From<SocketAddr> for PeerAddr {
  #[inline]
  fn from(addr: SocketAddr) -> Self {
    Self(addr)
  }
}

impl From<PeerAddr> for SocketAddr {
  #[inline]
  fn from(addr: PeerAddr) -> Self {
    addr.0
  }
}

/// Named extension value a middleware may attach to a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttrValue {
  /// UTF-8 text.
  Text(String),
  /// Unsigned integer.
  Uint(u64),
  /// Boolean.
  Bool(bool),
  /// Raw bytes.
  Bytes(Vec<u8>),
}

/// One named extension entry.
type Attr = (String, AttrValue);

/// Request context passed to handlers and middleware.
///
/// The context owns the parsed head and the collected request body. `state` is
/// shared with the router by reference count, so a handler reads it without a
/// clone and mutation stays explicit through the user's own interior
/// mutability.
pub struct Ctx<S> {
  /// Connected peer.
  peer: PeerAddr,
  /// Parsed request head.
  head: RequestHead,
  /// Collected request body.
  body: LocalBuf,
  /// Router state shared by every request.
  state: Rc<S>,
  /// Bytes stripped from the front of the path by a nested router.
  strip: usize,
  /// Path captures of the route that matched.
  param_li: Vec<(String, String)>,
  /// Named extension values attached by middleware.
  attr_li: Vec<Attr>,
  /// Whether a route already handled the request; shared with every clone so a
  /// merging router sees the outcome of a speculative dispatch.
  matched: Rc<Cell<bool>>,
}

impl<S> Ctx<S> {
  /// Builds a context for one parsed request.
  pub(crate) fn new(peer: PeerAddr, head: RequestHead, body: LocalBuf, state: Rc<S>) -> Self {
    Self {
      peer,
      head,
      body,
      state,
      strip: 0,
      param_li: Vec::new(),
      attr_li: Vec::new(),
      matched: Rc::new(Cell::new(false)),
    }
  }

  /// Connected peer.
  #[inline]
  pub const fn peer(&self) -> PeerAddr {
    self.peer
  }

  /// Parsed method.
  #[inline]
  pub const fn method(&self) -> Method {
    self.head.method()
  }

  /// Method token as it appeared on the wire.
  #[inline]
  pub fn method_str(&self) -> &str {
    self.head.method_str()
  }

  /// Protocol version.
  #[inline]
  pub const fn version(&self) -> Version {
    self.head.version()
  }

  /// Request path with the nested-router prefix removed.
  ///
  /// A nested router mounted exactly at its prefix sees `/`, so a root route
  /// inside it matches.
  #[inline]
  pub fn path(&self) -> &str {
    let path = self.head.path();
    match path.get(self.strip..) {
      Some("") | None => "/",
      Some(rest) => rest,
    }
  }

  /// Full request target, query string included.
  #[inline]
  pub fn target(&self) -> &str {
    self.head.target()
  }

  /// Query string without the leading `?`.
  #[inline]
  pub fn query(&self) -> &str {
    self.head.query()
  }

  /// Parsed head.
  #[inline]
  pub const fn head(&self) -> &RequestHead {
    &self.head
  }

  /// Collected request body.
  #[inline]
  pub fn body(&self) -> &[u8] {
    self.body.as_slice()
  }

  /// Collected request body as its owning buffer.
  #[inline]
  pub const fn body_buf(&self) -> &LocalBuf {
    &self.body
  }

  /// First value of the field named `name`, compared case-insensitively.
  #[inline]
  pub fn header(&self, name: &str) -> Option<&str> {
    self.head.header(name)
  }

  /// Router state.
  #[inline]
  pub fn state(&self) -> &S {
    &self.state
  }

  /// Path capture named `name`, if the matched route declared it.
  pub fn param(&self, name: &str) -> Option<&str> {
    self
      .param_li
      .iter()
      .find(|(key, _)| key == name)
      .map(|(_, val)| val.as_str())
  }

  /// Named extension value.
  pub fn attr(&self, name: &str) -> Option<&AttrValue> {
    self
      .attr_li
      .iter()
      .find(|(key, _)| key == name)
      .map(|(_, val)| val)
  }

  /// Inserts or replaces one named extension value.
  pub fn set_attr(&mut self, name: impl Into<String>, val: AttrValue) {
    let name = name.into();
    if let Some(entry) = self.attr_li.iter_mut().find(|(key, _)| *key == name) {
      entry.1 = val;
    } else {
      self.attr_li.push((name, val));
    }
  }

  /// Appends one path capture of the matched route.
  pub(crate) fn push_param(&mut self, name: &str, val: &str) {
    self.param_li.push((name.to_owned(), val.to_owned()));
  }

  /// Replaces the router state when a nested or merged router owns its own.
  #[inline]
  pub(crate) fn replace_state(&mut self, state: Rc<S>) {
    self.state = state;
  }

  /// Removes the leading `len` bytes of the path for a nested router.
  #[inline]
  pub(crate) fn push_strip(&mut self, len: usize) {
    self.strip = self.strip.saturating_add(len);
  }

  /// Records that a route handled the request.
  #[inline]
  pub(crate) fn mark_matched(&mut self) {
    self.matched.set(true);
  }

  /// Whether a route already handled the request.
  #[inline]
  pub(crate) fn is_matched(&self) -> bool {
    self.matched.get()
  }
}

impl<S> Clone for Ctx<S> {
  fn clone(&self) -> Self {
    Self {
      peer: self.peer,
      head: self.head.clone(),
      body: self.body.clone(),
      state: Rc::clone(&self.state),
      strip: self.strip,
      param_li: self.param_li.clone(),
      attr_li: self.attr_li.clone(),
      matched: Rc::clone(&self.matched),
    }
  }
}
