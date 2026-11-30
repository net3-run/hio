//! Shared accept loops of the stream listeners.
//!
//! A TCP and a Unix listener differ only in how they accept and in what they
//! accept, so the accept-then-handle loops live here once. [`Acceptor`] carries
//! them as default methods, and the free functions behind them stay available
//! for a caller that only borrowed an acceptor. [`serve`] keeps the whole flow
//! on the owning core, while [`serve_concurrent`] spawns one local task per
//! accepted connection.

use alloc::rc::Rc;
use core::future::Future;

use hio_exec::try_spawn_local;
use hio_trait::{IoError, IoResult};

use self::{
  serve as run_serve, serve_concurrent as run_serve_concurrent, serve_with as run_serve_with,
};

/// Default connection backlog of the convenience listener constructors.
pub const DEFAULT_BACKLOG: i32 = 1024;

/// Source of accepted connections consumed by the shared accept loops.
pub trait Acceptor: Sized {
  /// Connection handed to the handler.
  type Conn;

  /// Waits for one connection.
  fn accept_next(&self) -> impl Future<Output = IoResult<Self::Conn>>;

  /// Accepts connections and runs `handler` on this core for each of them.
  ///
  /// A handler failure closes only the connection it was handed: the failure is
  /// dropped and the loop keeps accepting, so one bad exchange can never stop
  /// the listener. Only the accept step ends the loop, because a failed accept
  /// means the listening handle itself is gone. A caller that needs the
  /// failures uses [`Acceptor::serve_with`].
  ///
  /// # Errors
  ///
  /// Returns the accept error.
  fn serve<F>(self, handler: F) -> impl Future<Output = IoResult<()>>
  where
    F: AsyncFnMut(Self::Conn) -> IoResult<()>,
  {
    async move { run_serve(&self, handler).await }
  }

  /// Accepts connections and reports every handler failure to `on_err`.
  ///
  /// The accept contract matches [`Acceptor::serve`], and `on_err` runs on the
  /// core that handled the connection, so a counter, a metric or a log sink
  /// needs no synchronization.
  ///
  /// # Errors
  ///
  /// Returns the accept error.
  fn serve_with<F, E>(self, handler: F, on_err: E) -> impl Future<Output = IoResult<()>>
  where
    F: AsyncFnMut(Self::Conn) -> IoResult<()>,
    E: FnMut(IoError),
  {
    async move { run_serve_with(&self, handler, on_err).await }
  }

  /// Accepts connections and spawns one local task per connection.
  ///
  /// Every accepted connection is handled by an independent task on this core,
  /// so a slow handler does not delay the accept loop. A spawn failure ends the
  /// loop and is returned; handler errors are confined to their own task.
  ///
  /// # Errors
  ///
  /// Returns the accept error or the executor spawn error.
  fn serve_concurrent<F>(self, handler: F) -> impl Future<Output = IoResult<()>>
  where
    Self::Conn: 'static,
    F: AsyncFn(Self::Conn) -> IoResult<()> + 'static,
  {
    async move { run_serve_concurrent(&self, handler).await }
  }
}

/// Accepts connections and runs `handler` on this core for each of them.
///
/// A handler failure closes only the connection it was handed: the failure is
/// dropped and the loop keeps accepting, so one bad exchange can never stop the
/// listener. Only the accept step ends the loop, because a failed accept means
/// the listening handle itself is gone. A caller that needs the failures uses
/// [`serve_with`].
///
/// The handler is monomorphised into the loop, so a connection costs no
/// allocation and no task.
///
/// # Errors
///
/// Returns the accept error.
pub async fn serve<L, F>(listener: &L, mut handler: F) -> IoResult<()>
where
  L: Acceptor,
  F: AsyncFnMut(L::Conn) -> IoResult<()>,
{
  loop {
    let conn = listener.accept_next().await?;
    let _ = handler(conn).await;
  }
}

/// Accepts connections and reports every handler failure to `on_err`.
///
/// The accept contract is the same as [`serve`]: a handler failure ends only its
/// own connection, and only a failed accept returns. `on_err` runs on the core
/// that handled the connection, so a counter, a metric or a log sink needs no
/// synchronization.
///
/// # Errors
///
/// Returns the accept error.
pub async fn serve_with<L, F, E>(listener: &L, mut handler: F, mut on_err: E) -> IoResult<()>
where
  L: Acceptor,
  F: AsyncFnMut(L::Conn) -> IoResult<()>,
  E: FnMut(IoError),
{
  loop {
    let conn = listener.accept_next().await?;
    if let Err(err) = handler(conn).await {
      on_err(err);
    }
  }
}

/// Accepts connections and spawns one local task per connection.
///
/// Every accepted connection is handled by an independent task on this core, so
/// a slow handler does not delay the accept loop. A spawn failure ends the loop
/// and is returned; handler errors are confined to their own task.
///
/// # Errors
///
/// Returns the accept error or the executor spawn error.
pub async fn serve_concurrent<L, F>(listener: &L, handler: F) -> IoResult<()>
where
  L: Acceptor,
  L::Conn: 'static,
  F: AsyncFn(L::Conn) -> IoResult<()> + 'static,
{
  let handler = Rc::new(handler);
  loop {
    let conn = listener.accept_next().await?;
    let handler = Rc::clone(&handler);
    try_spawn_local(async move { (*handler)(conn).await })?;
  }
}
