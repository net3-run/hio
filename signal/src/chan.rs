//! Bridges [`crate::Signal`] and [`crate::Control`] onto [`hio_chan`] queues and close handles.

use std::{future::pending, rc::Rc};

use hio_chan::{AsyncRx, MAsyncRx, MAsyncTx, mpmc, mpsc};
use hio_trait::{SignalDriver, SignalKind, SignalSet};

use crate::{
  error::SignalError,
  flag::{SignalWatch, spawn_watch},
  signal::{Control, ControlEvent, Signal},
};

/// Forwards every item `next` yields into `tx` until the channel closes.
///
/// The loop stops when the paired receivers drop, when the source reports its
/// own end, or when a send observes the closed flag. Both signal bridges share
/// this body, so the close contract is written once.
async fn forward<T, F>(mut next: F, tx: MAsyncTx<mpsc::Seg<T>>)
where
  T: Send,
  F: AsyncFnMut() -> Option<T>,
{
  loop {
    if tx.is_closed() {
      break;
    }
    let Some(item) = next().await else {
      break;
    };
    if tx.try_send(item).is_err() {
      break;
    }
  }
}

/// Opens `set` synchronously and forwards deliveries into `tx` until closed.
///
/// The watch stops on the next delivery after all receivers paired with `tx`
/// drop (or immediately via [`SignalWatch::cancel`]/[`SignalWatch::abort`]), or
/// when the underlying driver shuts down. When no executor context is entered,
/// the newly armed watch is released immediately before returning
/// [`SignalError::NoRuntime`].
pub fn watch_to_chan<D: SignalDriver>(
  driver: Rc<D>,
  set: SignalSet,
  tx: MAsyncTx<mpsc::Seg<SignalKind>>,
) -> Result<SignalWatch, SignalError> {
  let sig = Signal::open_supported(driver, set)?;
  spawn_watch(forward(async move || sig.recv().await.ok(), tx))
}

/// Watch paired with a stream of delivered signal kinds.
pub type SignalKindChan = (SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>);

/// Watch paired with a stream of service control events.
pub type ControlChan = (SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>);

/// Arms `set` synchronously and returns a watch plus an unbounded [`AsyncRx`] stream.
///
/// Dropping the returned [`AsyncRx`] stops the forwarding task on the next
/// signal delivery or when [`SignalWatch::cancel`]/[`SignalWatch::abort`] is called.
pub fn watch_chan<D: SignalDriver>(
  driver: Rc<D>,
  set: SignalSet,
) -> Result<SignalKindChan, SignalError> {
  let (tx, rx) = mpsc::unbounded_async();
  let watch = watch_to_chan(driver, set, tx)?;
  Ok((watch, rx))
}

/// Arms `set` synchronously and closes the paired broadcast handle on first delivery.
fn watch_close_set<D: SignalDriver>(
  driver: Rc<D>,
  set: SignalSet,
) -> Result<(SignalWatch, MAsyncRx<mpmc::Null>), SignalError> {
  let sig = Signal::open_supported(driver, set)?;
  let (close_tx, close_rx) = mpmc::null_async();
  let watch = spawn_watch(async move {
    // Only a delivered signal performs the close broadcast. A driver failure
    // parks this task while it still owns `close_tx`, so the paired receivers
    // never mistake a broken backend for a shutdown signal; cancelling or
    // aborting the watch then drops the handle and performs the documented
    // close broadcast.
    if sig.recv().await.is_ok() {
      close_tx.close();
    } else {
      pending::<()>().await;
    }
  })?;
  Ok((watch, close_rx))
}

/// Arms [`SignalSet::TERM`] synchronously and broadcasts close across `MAsyncRx` waiters.
///
/// Multiple worker tasks or threads may clone the returned [`MAsyncRx`] and
/// await shutdown concurrently with zero polling loops. Calling
/// [`SignalWatch::cancel`] or [`SignalWatch::abort`] drops the close handle and
/// also broadcasts close to waiting receivers.
pub fn watch_shutdown_close<D: SignalDriver>(
  driver: Rc<D>,
) -> Result<(SignalWatch, MAsyncRx<mpmc::Null>), SignalError> {
  watch_close_set(driver, SignalSet::TERM)
}

/// Arms [`SignalSet::SHUTDOWN`] synchronously and broadcasts close across `MAsyncRx` waiters.
///
/// Cancelling or aborting the returned [`SignalWatch`] drops the close handle
/// and broadcasts close to waiting receivers.
pub fn watch_shutdown_all_close<D: SignalDriver>(
  driver: Rc<D>,
) -> Result<(SignalWatch, MAsyncRx<mpmc::Null>), SignalError> {
  watch_close_set(driver, SignalSet::SHUTDOWN)
}

/// Arms [`Control`] synchronously and forwards service [`ControlEvent`] items into an [`AsyncRx`].
///
/// Dropping the returned [`AsyncRx`] stops the forwarding task on the next
/// signal delivery or when [`SignalWatch::cancel`]/[`SignalWatch::abort`] is called.
pub fn watch_control_chan<D: SignalDriver>(driver: Rc<D>) -> Result<ControlChan, SignalError> {
  let ctrl = Control::open(driver)?;
  let (tx, rx) = mpsc::unbounded_async();
  let watch = spawn_watch(forward(async move || ctrl.recv().await.ok(), tx))?;
  Ok((watch, rx))
}
