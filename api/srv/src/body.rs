//! Streaming response body and its sender handle.

use std::rc::Rc;

use hio_chan::{
  LocalRx, LocalTx, SendErr, TrySendErr,
  mpsc::{self, Ring},
};
use hio_sync::Notify;

/// Error reported when the response stream no longer has a receiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamClosed;

/// Error reported by the non-blocking sender.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkSendErr {
  /// The channel buffer is full.
  Full,
  /// The connection writer already dropped the receiver.
  Closed,
}

/// Sender handle of a streaming response body.
///
/// A handler clones the handle into the task that produces chunks. When the
/// connection writer fails (a client that reset the connection, for example) it
/// drops the receiver, so the next [`ChunkTx::send`] or [`ChunkTx::try_send`]
/// fails and the producer can cancel its work immediately.
///
/// The write-head signal travels beside the data channel: a handler can release
/// a deferred head even while the data channel is full, so the producer never
/// blocks on a head it was supposed to send itself.
pub struct ChunkTx {
  /// Chunks to the writer.
  tx: LocalTx<Ring<Vec<u8>>>,
  /// Broadcast that releases a deferred head.
  head: Rc<Notify>,
}

impl ChunkTx {
  /// Sends one chunk, waiting for room when the channel is full.
  ///
  /// # Errors
  ///
  /// Returns [`StreamClosed`] once the connection writer dropped the body.
  pub async fn send(&self, chunk: impl Into<Vec<u8>>) -> Result<(), StreamClosed> {
    self
      .tx
      .send(chunk.into())
      .await
      .map_err(|_: SendErr<Vec<u8>>| StreamClosed)
  }

  /// Attempts to enqueue one chunk without waiting.
  ///
  /// # Errors
  ///
  /// Returns [`ChunkSendErr::Full`] when the buffer has no room and
  /// [`ChunkSendErr::Closed`] once the writer dropped the body.
  pub fn try_send(&self, chunk: impl Into<Vec<u8>>) -> Result<(), ChunkSendErr> {
    self.tx.try_send(chunk.into()).map_err(|err| match err {
      TrySendErr::Full(_) => ChunkSendErr::Full,
      TrySendErr::Closed(_) => ChunkSendErr::Closed,
    })
  }

  /// Releases the response head of a deferred body.
  ///
  /// Chunks sent before this call are buffered by the writer and follow the
  /// head in order. A normal stream ignores it.
  ///
  /// # Errors
  ///
  /// Returns [`StreamClosed`] once the connection writer dropped the body.
  pub async fn write_head(&self) -> Result<(), StreamClosed> {
    if self.tx.is_closed() {
      return Err(StreamClosed);
    }
    self.head.notify_waiter_li();
    Ok(())
  }

  /// Whether the connection writer already dropped the body.
  #[inline]
  pub fn is_closed(&self) -> bool {
    self.tx.is_closed()
  }
}

impl Clone for ChunkTx {
  #[inline]
  fn clone(&self) -> Self {
    Self {
      tx: self.tx.clone(),
      head: Rc::clone(&self.head),
    }
  }
}

/// Streaming response body.
///
/// [`StreamBody::channel`] returns the sender and the body together, so a
/// handler can move the sender into a producer task and return the body.
pub struct StreamBody {
  /// Chunks from the producer.
  pub(crate) rx: LocalRx<Ring<Vec<u8>>>,
  /// Broadcast that releases a deferred head.
  pub(crate) head: Rc<Notify>,
  /// Whether the head waits for an explicit [`ChunkTx::write_head`].
  pub(crate) deferred: bool,
}

impl StreamBody {
  /// Creates a bounded stream with room for `cap` chunks.
  ///
  /// A zero capacity is promoted to one so the stream can always make progress.
  pub fn channel(cap: usize) -> (ChunkTx, Self) {
    let (tx, rx) = mpsc::bounded_local_async::<Vec<u8>>(cap.max(1));
    let head = Rc::new(Notify::new());
    (
      ChunkTx {
        tx,
        head: Rc::clone(&head),
      },
      Self {
        rx,
        head,
        deferred: false,
      },
    )
  }

  /// Delays the response head until the producer releases it.
  #[inline]
  pub fn deferred(mut self) -> Self {
    self.deferred = true;
    self
  }

  /// Whether the head waits for an explicit release.
  #[inline]
  pub const fn is_deferred(&self) -> bool {
    self.deferred
  }
}
