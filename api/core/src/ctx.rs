//! Single-core request context, response-header handles and extractor cache.

use core::{
  any::{Any, TypeId},
  cell::{Cell, RefCell},
  future::Future,
  mem,
  net::IpAddr,
  ops::Deref,
  result::Result as CoreResult,
};
use std::{borrow::Cow, rc::Rc};

use hio_buf::LocalBuf;
use hio_http_base::{
  cookie::{ERR_NAME, ERR_VALUE, MAX_AGE_SEC, value_ok},
  grammar::is_token,
  vocab::{Method, StatusCode},
};
use hio_srv::{AttrValue, Ctx as SrvCtx, PeerAddr, RequestHead, Version};
use hio_sync::Notify;
use ihash::{HashMap, HashMapExt};
use smallvec::SmallVec;

use crate::{
  error::{Result, StatusErr},
  state::State,
};

/// One deferred extractor of the current batch.
struct ExtSlot {
  /// Whether the owner already stored a value or an error.
  done: Cell<bool>,
  /// Successful result, type-erased.
  val: RefCell<Option<Rc<dyn Any>>>,
  /// Failed result, shared by every waiter.
  err: RefCell<Option<StatusErr>>,
  /// Wakes every task waiting on this extractor.
  notify: Notify,
}

impl ExtSlot {
  /// Creates an empty slot.
  fn new() -> Self {
    Self {
      done: Cell::new(false),
      val: RefCell::new(None),
      err: RefCell::new(None),
      notify: Notify::new(),
    }
  }

  /// Reads the stored result.
  fn result<T: 'static>(&self) -> CoreResult<Rc<T>, StatusErr> {
    if let Some(val) = self.val.borrow().as_ref() {
      return match Rc::clone(val).downcast::<T>() {
        Ok(val) => Ok(val),
        // The slot is keyed by `TypeId::of::<T>()`, so the value is this type.
        Err(_) => unreachable!("extractor slot keyed by TypeId"),
      };
    }
    match self.err.borrow().as_ref() {
      Some(err) => Err(err.clone()),
      // `done` is set only after a value or an error was stored.
      None => unreachable!("done implies a value or an error"),
    }
  }
}

/// Fails a slot whose owner disappears before storing a result.
struct ExtGuard<'a> {
  /// Slot owned by the task.
  slot: &'a ExtSlot,
  /// Cleared once the owner stored its result.
  armed: bool,
}

impl Drop for ExtGuard<'_> {
  fn drop(&mut self) {
    if !self.armed || self.slot.done.get() {
      return;
    }
    *self.slot.err.borrow_mut() = Some(State::Internal.into());
    self.slot.done.set(true);
    self.slot.notify.notify_waiter_li();
  }
}

/// State of one extractor inside the batch cache.
enum ExtEntry {
  /// Extraction still runs; waiters share the slot.
  Pending(Rc<ExtSlot>),
  /// Extracted value, type-erased and reused by the batch.
  Ready(Rc<dyn Any>),
  /// Extraction failed; later calls reuse the same error.
  Err(StatusErr),
}

/// One response header field.
type Header = (Cow<'static, str>, Cow<'static, str>);
/// Late response fields of one batch.
type HeaderLi = Vec<Header>;

/// Request context shared by every call of one batch.
///
/// The context never crosses a core: it holds plain `Rc`, `Cell` and
/// `RefCell` state only.
pub struct Ctx {
  /// Connected peer.
  peer: PeerAddr,
  /// Request attributes attached by middleware before the router.
  attr_li: SmallVec<[(&'static str, AttrValue); 4]>,
  /// Parsed request head.
  head: RequestHead,
  /// Collected request body.
  body: LocalBuf,
  /// Response fields appended by write-head handlers.
  header_li: RefCell<HeaderLi>,
  /// Response status override.
  status: Cell<Option<StatusCode>>,
  /// Extractor state keyed by type.
  ext: RefCell<HashMap<TypeId, ExtEntry>>,
}

impl Ctx {
  /// Builds the batch context from the server request context.
  pub(crate) fn from_srv<S>(srv: &SrvCtx<S>) -> Self {
    Self {
      peer: srv.peer(),
      attr_li: srv.attr_li().map(|(key, val)| (key, val.clone())).collect(),
      head: srv.head().clone(),
      body: srv.body_buf().clone(),
      header_li: RefCell::new(Vec::new()),
      status: Cell::new(None),
      ext: RefCell::new(HashMap::new()),
    }
  }

  /// Connected peer.
  #[inline]
  pub const fn peer(&self) -> PeerAddr {
    self.peer
  }

  /// Peer IP address of the connection.
  #[inline]
  pub const fn ip(&self) -> IpAddr {
    self.peer.ip()
  }

  /// First attribute named `key`, if a mounted middleware attached one.
  #[inline]
  pub fn attr(&self, key: &str) -> Option<&AttrValue> {
    self
      .attr_li
      .iter()
      .find(|(name, _)| *name == key)
      .map(|(_, val)| val)
  }

  /// Request attributes attached by middleware before the router.
  #[inline]
  pub fn attr_li(&self) -> impl Iterator<Item = (&'static str, &AttrValue)> {
    self.attr_li.iter().map(|(key, val)| (*key, val))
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

  /// Request path.
  #[inline]
  pub fn path(&self) -> &str {
    self.head.path()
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

  /// First value of the field named `name`, compared case-insensitively.
  #[inline]
  pub fn header(&self, name: &str) -> Option<&str> {
    self.head.header(name)
  }

  /// Appends one response field.
  ///
  /// The field reaches the wire only when the call is marked by
  /// [`crate::RpcHandler::writes_head`] and runs before its terminal frame.
  /// A batch without a write-head call sends its head before any call starts.
  fn add_header(&self, name: impl Into<Cow<'static, str>>, val: impl Into<Cow<'static, str>>) {
    self.header_li.borrow_mut().push((name.into(), val.into()));
  }

  /// Overrides the response status.
  ///
  /// The same write-head rule as [`Ctx::add_header`] applies.
  #[inline]
  fn set_status(&self, status: StatusCode) {
    self.status.set(Some(status));
  }

  /// Extracts one value, computing it once per batch.
  ///
  /// The first task that asks for `T` runs [`Extract::from_ctx`]; concurrent
  /// tasks wait on the same slot and reuse its result or error. The returned
  /// [`StatusErr`] converts into [`crate::ApiErr`] for every business error
  /// type, so a business function can forward it with `?` from either
  /// [`Result<T>`] or [`Result<T, BizErr>`].
  pub async fn extract<T: Extract + 'static>(&self) -> CoreResult<Rc<T>, StatusErr> {
    let id = TypeId::of::<T>();
    let (slot, owner) = {
      let mut ext = self.ext.borrow_mut();
      match ext.get(&id) {
        Some(ExtEntry::Ready(val)) => {
          return match Rc::clone(val).downcast::<T>() {
            Ok(val) => Ok(val),
            Err(_) => unreachable!("extractor cache keyed by TypeId"),
          };
        }
        Some(ExtEntry::Err(err)) => return Err(err.clone()),
        Some(ExtEntry::Pending(slot)) => (Rc::clone(slot), false),
        None => {
          let slot = Rc::new(ExtSlot::new());
          ext.insert(id, ExtEntry::Pending(Rc::clone(&slot)));
          (slot, true)
        }
      }
    };
    if !owner {
      loop {
        if slot.done.get() {
          return slot.result::<T>();
        }
        slot.notify.notified().await;
      }
    }
    let mut guard = ExtGuard {
      slot: &slot,
      armed: true,
    };
    let result = match T::from_ctx(self).await {
      Ok(val) => {
        let val = Rc::new(val);
        let any: Rc<dyn Any> = val.clone();
        *slot.val.borrow_mut() = Some(Rc::clone(&any));
        self.ext.borrow_mut().insert(id, ExtEntry::Ready(any));
        Ok(val)
      }
      Err(err) => {
        let err = StatusErr::from(err);
        *slot.err.borrow_mut() = Some(err.clone());
        self.ext.borrow_mut().insert(id, ExtEntry::Err(err.clone()));
        Err(err)
      }
    };
    slot.done.set(true);
    guard.armed = false;
    slot.notify.notify_waiter_li();
    result
  }

  /// Moves the response fields accumulated so far out of the context.
  pub(crate) fn take_header_li(&self) -> HeaderLi {
    mem::take(&mut self.header_li.borrow_mut())
  }

  /// Response status override accumulated so far.
  pub(crate) fn status_override(&self) -> Option<StatusCode> {
    self.status.get()
  }
}

/// Value a request context can extract once per batch.
pub trait Extract: Sized + 'static {
  /// Computes the value from the request context.
  ///
  /// An extractor must not request itself, directly or through another
  /// extractor, because the owning call would then wait on its own slot; a
  /// cycle between two extractors deadlocks the same way.
  fn from_ctx(ctx: &Ctx) -> impl Future<Output = Result<Self>>;
}

/// Extracted value handed to a business function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ext<T>(pub Rc<T>);

impl<T> Deref for Ext<T> {
  type Target = T;

  #[inline]
  fn deref(&self) -> &Self::Target {
    &self.0
  }
}

/// Handle that appends response headers.
pub struct SetHeader {
  /// Request context of the batch.
  ctx: Rc<Ctx>,
}

impl SetHeader {
  /// Wraps a request context.
  #[inline]
  pub const fn new(ctx: Rc<Ctx>) -> Self {
    Self { ctx }
  }

  /// Appends one header field.
  #[inline]
  pub fn set(&self, name: impl Into<Cow<'static, str>>, val: impl Into<Cow<'static, str>>) {
    self.ctx.add_header(name, val);
  }

  /// Overrides the response status.
  #[inline]
  pub fn status(&self, status: StatusCode) {
    self.ctx.set_status(status);
  }
}

/// Handle that appends `Set-Cookie` fields.
pub struct SetCookie {
  /// Request context of the batch.
  ctx: Rc<Ctx>,
}

impl SetCookie {
  /// Wraps a request context.
  #[inline]
  pub const fn new(ctx: Rc<Ctx>) -> Self {
    Self { ctx }
  }

  /// Appends one raw cookie value.
  #[inline]
  pub fn raw(&self, val: impl Into<Cow<'static, str>>) {
    self.ctx.add_header("set-cookie", val);
  }

  /// Sets one session cookie for the current path.
  ///
  /// `name` must be an RFC 7230 token and `val` must not contain control bytes
  /// or `;`; either would break the field or inject another attribute. Debug
  /// builds assert this.
  pub fn set(&self, name: &str, val: &str) {
    debug_assert!(is_token(name.as_bytes()), "{ERR_NAME}");
    debug_assert!(value_ok(val), "{ERR_VALUE}");
    self.raw(format!("{name}={val}; Path=/"));
  }

  /// Sets one long-lived secure cookie.
  ///
  /// `name` must be an RFC 7230 token and `val` must not contain control bytes
  /// or `;`; debug builds assert this.
  pub fn set_max(&self, name: &str, val: &str) {
    debug_assert!(is_token(name.as_bytes()), "{ERR_NAME}");
    debug_assert!(value_ok(val), "{ERR_VALUE}");
    self.raw(format!(
      "{name}={val}; Max-Age={MAX_AGE_SEC}; Path=/; HttpOnly; Secure; SameSite=Lax; Partitioned"
    ));
  }

  /// Deletes one cookie.
  ///
  /// `name` must be an RFC 7230 token; debug builds assert this.
  pub fn remove(&self, name: &str) {
    debug_assert!(is_token(name.as_bytes()), "{ERR_NAME}");
    self.raw(format!("{name}=; Max-Age=0; Path=/"));
  }
}
