//! Local stream contract: Unix domain sockets behind a portable path address.
//!
//! One interface covers every system that offers local stream sockets. The
//! address is always a [`PathView`], so no descriptor type, address structure or
//! platform constant leaks into a caller: a backend that cannot serve a path
//! returns an [`IoResult`] instead of forcing a compile-time gate on the caller.
//!
//! The handles reuse [`NetDriver`] types. Binding and listening belong to this
//! trait because they only make sense for a local stream, while accepting hands
//! out the same unbound handle a remote accept uses.

use alloc::vec::Vec;
use core::future::Future;

use crate::{BufResult, IoBuf, IoBufMut, IoResult, NetDriver, PathView, Shutdown};

/// Local stream operations layered on top of [`NetDriver`].
///
/// The asynchronous methods carry no `Send` bound, matching the rest of the
/// contract: a single-core driver keeps its completion state on its own thread.
pub trait UdsDriver: NetDriver {
  /// Creates and binds a listening handle at `path`.
  ///
  /// The handle is already owned by the driver, so a caller can listen on it
  /// without a separate adoption step. The backend is responsible for removing
  /// a stale entry at `path` when its platform requires that before binding.
  fn uds_bind(&self, path: PathView<'_>) -> IoResult<Self::Sock>;

  /// Starts listening on a handle produced by [`UdsDriver::uds_bind`].
  fn uds_listen(&self, sock: &Self::Sock, backlog: i32) -> IoResult<()>;

  /// Waits for one incoming connection on `listener`.
  ///
  /// The accepted handle is still unregistered and is adopted later through
  /// [`NetDriver::sock_adopt`], exactly like a remote stream accept.
  fn uds_accept_unbound<'a>(
    &'a self,
    listener: &'a Self::Sock,
  ) -> impl Future<Output = IoResult<Self::UnboundSock>> + use<'a, Self>;

  /// Connects to the local endpoint at `path`.
  ///
  /// `path` has its own lifetime, distinct from the driver borrow, so a caller
  /// may build the path in a short-lived local without extending the driver
  /// borrow to match it.
  fn uds_connect<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<Self::Sock>> + use<'a, 'b, Self>;

  /// Receives into `buf`, returning how many bytes arrived.
  fn uds_recv<'a, B: IoBufMut>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, Self, B>;

  /// Sends `buf`.
  fn uds_send<'a, B: IoBuf>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, Self, B>;

  /// Half-closes or fully closes `sock`.
  fn uds_shutdown<'a>(
    &'a self,
    sock: &'a Self::Sock,
    how: Shutdown,
  ) -> impl Future<Output = IoResult<()>> + use<'a, Self>;
}

/// Atomic multi-handle passing layered onto [`UdsDriver`].
///
/// Transports OS descriptors (`SCM_RIGHTS` on Unix, pushed `DuplicateHandle` on
/// Windows) atomically with one message payload.
pub trait UdsHandlePassDriver: UdsDriver {
  /// Native handle type transferred across the local stream.
  type RawHandle: Copy;

  /// Sends `buf` together with all handles in `handle_li` within one message.
  ///
  /// Errors or cancellations must not close handles still owned by the caller.
  fn uds_send_with_handle<'a, B: IoBuf>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
    handle_li: &'a [Self::RawHandle],
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, Self, B>;

  /// Receives payload bytes into `buf` and appends transferred handles to `out_handle_li`.
  ///
  /// Truncated control messages must close partial kernel handles cleanly to
  /// prevent descriptor leaks.
  fn uds_recv_with_handle<'a, B: IoBufMut>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
    out_handle_li: &'a mut Vec<Self::RawHandle>,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, Self, B>;
}
