#![cfg(feature = "idle-poll")]

//! Stub idle batch-watch implementation for the bare-metal board driver.
//!
//! Descriptor registration on bare metal belongs to the board's own polling
//! hook, so this backend reports [`ErrorKind::Unsupported`] when asked to park
//! a socket into an isolated batch watch.

use hio_trait::{ErrorKind, IdleEvent, IdleParkResult, IdlePollDriver, IoError, IoResult};

use crate::driver::BareDriver;

/// Batch watch state of a board without an idle-registration primitive.
pub struct BareIdleSet;

/// Parked handle of a board without an idle-registration primitive.
pub struct BareIdleSock;

/// Builds the unsupported error of the idle contract.
#[inline]
fn idle_unsupported() -> IoError {
  IoError::new(ErrorKind::Unsupported)
}

impl IdlePollDriver for BareDriver {
  type IdleSet = BareIdleSet;
  type IdleSock = BareIdleSock;

  #[inline]
  fn idle_set_new(&self) -> IoResult<Self::IdleSet> {
    Ok(BareIdleSet)
  }

  /// The board hook owns its descriptor registration, so the generic driver
  /// cannot move a socket into a batch watch of its own.
  #[inline]
  fn idle_park(
    &self,
    _set: &mut Self::IdleSet,
    sock: Self::Sock,
    _token: u64,
  ) -> IdleParkResult<Self::Sock, Self::IdleSock> {
    Err((sock, idle_unsupported()))
  }

  #[inline]
  fn idle_unpark(&self, _set: &mut Self::IdleSet, _idle: Self::IdleSock) -> IoResult<Self::Sock> {
    Err(idle_unsupported())
  }

  #[inline]
  fn idle_close(&self, _set: &mut Self::IdleSet, _idle: Self::IdleSock) {}

  async fn idle_wait(&self, _set: &mut Self::IdleSet, _out: &mut [IdleEvent]) -> IoResult<usize> {
    Err(idle_unsupported())
  }
}
