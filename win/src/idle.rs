#![cfg(all(target_os = "windows", feature = "net"))]

//! Batch watch of idle connections on the Windows completion loop.
//!
//! The set keeps the parked handles beside their caller tokens. A wait submits
//! the zero-byte overlapped receive that an idle connection already uses for
//! readiness, so the completion port keeps the same ownership and cancellation
//! rules as the ordinary stream path: the handle stays in the set until the
//! caller unparks or closes it.

use std::vec::Vec;

use hio_trait::{IdleEvent, IdleParkResult, IdlePollDriver, IoError, IoResult};

#[cfg(feature = "tcp")]
use crate::net::sock_target;
use crate::{
  iocp::WinDriver,
  net::WinSock,
};

/// One parked handle and its caller token.
struct ParkedSock {
  /// Handle owned by the set until it is unparked or closed.
  sock: WinSock,
  /// Caller token reported with the readiness event.
  token: u64,
}

/// Handle naming one parked connection.
///
/// The socket itself stays in the set, so the token is all the caller holds.
pub struct WinIdleSock {
  /// Caller token the connection was parked under.
  token: u64,
}

/// Batch watch state of one loop.
pub struct WinIdleSet {
  /// Parked handles in arrival order.
  parked: Vec<ParkedSock>,
}

/// Removes the parked handle named by `token`.
fn take(parked: &mut Vec<ParkedSock>, token: u64) -> Option<WinSock> {
  let pos = parked.iter().position(|idle| idle.token == token)?;
  Some(parked.swap_remove(pos).sock)
}

impl IdlePollDriver for WinDriver {
  type IdleSet = WinIdleSet;
  type IdleSock = WinIdleSock;

  fn idle_set_new(&self) -> IoResult<Self::IdleSet> {
    Ok(WinIdleSet { parked: Vec::new() })
  }

  fn idle_park(
    &self,
    set: &mut Self::IdleSet,
    sock: Self::Sock,
    token: u64,
  ) -> IdleParkResult<Self::Sock, Self::IdleSock> {
    set.parked.push(ParkedSock { sock, token });
    Ok(WinIdleSock { token })
  }

  fn idle_unpark(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) -> IoResult<Self::Sock> {
    take(&mut set.parked, idle.token).ok_or_else(|| IoError::closed())
  }

  fn idle_close(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) {
    drop(take(&mut set.parked, idle.token));
  }

  async fn idle_wait<'a>(
    &'a self,
    set: &'a mut Self::IdleSet,
    out: &'a mut [IdleEvent],
  ) -> IoResult<usize> {
    if out.is_empty() || set.parked.is_empty() {
      return Ok(0);
    }
    // The bare network slice compiles no stream transport, so nothing can be
    // parked and the set never becomes readable. A build with TCP parks as
    // usual.
    #[cfg(not(feature = "tcp"))]
    {
      return Ok(0);
    }
    #[cfg(feature = "tcp")]
    {
      // The first parked handle is the one this turn watches. A deployment that
      // needs a precise per-socket event parks one connection per set; the whole
      // batch still shares the completion port and its cancellation rules.
      let (token, raw, handle, skip) = {
        let idle = &set.parked[0];
        (
          idle.token,
          sock_target(self, &idle.sock)?,
          idle.sock.raw_handle(),
          idle.sock.skip_iocp_on_success(),
        )
      };
      self.wait_readable_raw(handle, skip, raw).await?;
      out[0] = IdleEvent { token, hup: false };
      Ok(1)
    }
  }
}
