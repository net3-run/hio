//! Handshake, flush and shutdown loops over one [`Session`].

use super::{
  drive::Session,
  state::{Step, Want},
};
use crate::error::{Result, TlsError};

/// Drives the machine until the handshake can carry application data.
pub(super) async fn handshake_via<D: Session>(mut session: D) -> Result<()> {
  loop {
    match session.step(Want::Park)? {
      Step::Control(buf) => session.transmit(buf).await?,
      Step::Record(..) | Step::RecordPair(..) => {}
      Step::Again | Step::Read(_) => {}
      Step::Parked { left } => {
        // Application data inside the last handshake packet means the
        // handshake itself finished; the parked bytes are served first.
        if left {
          return Ok(());
        }
      }
      Step::Open => return Ok(()),
      Step::Input => {
        if session.fill().await? == 0 {
          return Err(TlsError::UnexpectedEof);
        }
      }
      Step::PeerClosed => {
        // A close notification that arrives together with the last handshake
        // message still leaves a usable stream: reads report the end.
        if session.handshaking() {
          return Err(TlsError::HandshakeIncomplete);
        }
        return Ok(());
      }
      Step::Closed => return Err(TlsError::HandshakeIncomplete),
      #[cfg(all(target_os = "linux", feature = "ktls"))]
      Step::Kernel => return Ok(()),
    }
  }
}

/// Pushes every buffered control record towards the transport.
pub(super) async fn flush_via<D: Session>(mut session: D) -> Result<()> {
  session.check_alive()?;
  loop {
    match session.step(Want::Park)? {
      Step::Control(buf) => session.transmit(buf).await?,
      Step::Record(..) | Step::RecordPair(..) => {}
      Step::Again | Step::Read(_) => {}
      Step::Parked { left } => {
        if left {
          break;
        }
      }
      Step::Open | Step::Input | Step::PeerClosed | Step::Closed => break,
      #[cfg(all(target_os = "linux", feature = "ktls"))]
      Step::Kernel => break,
    }
  }
  session.flush_io().await.map_err(TlsError::from)
}

/// Queues a close notification and half-closes the transport.
///
/// A stream a cancelled transfer desynchronised skips the notification and
/// only closes the transport, so the peer observes the truncation it would have
/// received anyway.
///
/// A failed close notification does not stop the half-close: the write direction
/// must still end, because a peer waiting for the end of the stream would
/// otherwise block on a transport that is already unusable. The first error is
/// kept and returned after the transport shutdown ran.
pub(super) async fn shutdown_via<D: Session>(mut session: D) -> Result<()> {
  let mut first_err = None;
  while !session.broken() {
    let step = match session.step(Want::Close) {
      Ok(step) => step,
      Err(err) => {
        first_err = Some(err);
        break;
      }
    };
    match step {
      Step::Control(buf) => {
        if let Err(err) = session.transmit(buf).await {
          first_err = Some(err);
          break;
        }
      }
      Step::Record(..) | Step::RecordPair(..) => {}
      // A pending peer close notification is consumed so the loop can still
      // reach the write direction and queue our own notification.
      Step::Again | Step::Read(_) | Step::PeerClosed => {}
      Step::Parked { left } => {
        if left {
          break;
        }
      }
      Step::Open | Step::Input | Step::Closed => break,
      #[cfg(all(target_os = "linux", feature = "ktls"))]
      Step::Kernel => break,
    }
  }
  let shutdown = session.shutdown_io().await.map_err(TlsError::from);
  match first_err {
    // The notification failure is the reason the caller asked about, and the
    // shutdown error is a consequence of the same dead transport.
    Some(err) => Err(err),
    None => shutdown,
  }
}
