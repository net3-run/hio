//! Parked-connection contract for idle-aware event loops.
//!
//! A server that keeps thousands of connections open spends most of its loop
//! time polling descriptors that carry no traffic. An idle set lets the loop
//! move a socket out of its hot registration into one compact batch wait: the
//! socket is parked with a caller token, the loop watches the whole set with one
//! kernel call, and only the tokens that actually became ready are reported.
//!
//! The contract names no platform type, so a completion loop, a readiness loop
//! and the in-memory mock implement it with their own handles.

use core::future::Future;

use crate::{IoError, IoResult, NetDriver};

/// One ready connection reported by [`IdlePollDriver::idle_wait`].
///
/// `token` is the caller value passed to [`IdlePollDriver::idle_park`], and
/// `hup` marks a peer hang-up or error report, so a caller can close the
/// connection instead of attempting a read that would only confirm the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdleEvent {
  /// Caller token of the parked socket.
  pub token: u64,
  /// Whether the peer hung up or the socket reported an error.
  pub hup: bool,
}

/// Outcome of parking a socket into an idle set.
///
/// A failure hands the unchanged socket back beside the error, so a caller never
/// loses a live connection to a rejected registration.
pub type IdleParkResult<S, I> = Result<I, (S, IoError)>;

/// Parking of idle sockets on top of a network driver.
///
/// The associated handles own their platform state, so a caller never names a
/// descriptor, an `epoll` event or a completion ring. Parking moves ownership of
/// the socket into the set, and only unparking or closing gives it back.
pub trait IdlePollDriver: NetDriver {
  /// Batch watch state owned by one loop thread.
  type IdleSet: 'static;

  /// One parked socket, owned by the set until it is unparked or closed.
  type IdleSock: 'static;

  /// Creates an empty batch watch.
  fn idle_set_new(&self) -> IoResult<Self::IdleSet>;

  /// Moves `sock` out of the loop registration into `set` under `token`.
  ///
  /// On success the socket is only reachable through the returned handle and
  /// [`Self::idle_wait`] may report its token. On failure the socket comes back
  /// beside the error, unchanged, so the caller never loses a live connection.
  fn idle_park(
    &self,
    set: &mut Self::IdleSet,
    sock: Self::Sock,
    token: u64,
  ) -> IdleParkResult<Self::Sock, Self::IdleSock>;

  /// Takes `idle` back out of `set` and re-registers it on the loop.
  fn idle_unpark(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) -> IoResult<Self::Sock>;

  /// Closes `idle` without re-registering it.
  fn idle_close(&self, set: &mut Self::IdleSet, idle: Self::IdleSock);

  /// Waits until at least one parked socket is ready and writes its event.
  ///
  /// The returned count never exceeds `out.len()`. A call that finds nothing
  /// ready parks until a later readiness report, so the caller can treat a
  /// non-zero result as work and a zero-length `out` as a plain yield.
  fn idle_wait<'a>(
    &'a self,
    set: &'a mut Self::IdleSet,
    out: &'a mut [IdleEvent],
  ) -> impl Future<Output = IoResult<usize>> + use<'a, Self>;
}

/// Stream transport that can tell a caller whether a read would block.
///
/// A protocol layer such as TLS may hold decrypted bytes that the transport no
/// longer owns. The helper lets a generic reader ask the transport to become
/// readable only when it really has to park, without naming the concrete type.
pub trait AsyncReadable {
  /// Whether a read would make progress without waiting for the transport.
  fn has_buffered_read(&self) -> bool;

  /// Waits until a read would make progress.
  fn readable(&self) -> impl Future<Output = IoResult<()>>;
}
