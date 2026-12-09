//! Streaming response body and its sender handle.

use hio_chan::{
  LocalRx, LocalTx, SendErr, TrySendErr,
  mpsc::{self, Ring},
};

/// One frame carried from a handler task to the connection writer.
pub(crate) enum StreamFrame {
  /// The response head may now be flushed.
  Head,
  /// One response-body chunk.
  Data(Vec<u8>),
}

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
pub struct ChunkTx {
  /// Frames to the writer.
  tx: LocalTx<Ring<StreamFrame>>,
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
      .send(StreamFrame::Data(chunk.into()))
      .await
      .map_err(|_: SendErr<StreamFrame>| StreamClosed)
  }

  /// Attempts to enqueue one chunk without waiting.
  ///
  /// # Errors
  ///
  /// Returns [`ChunkSendErr::Full`] when the buffer has no room and
  /// [`ChunkSendErr::Closed`] once the writer dropped the body.
  pub fn try_send(&self, chunk: impl Into<Vec<u8>>) -> Result<(), ChunkSendErr> {
    self
      .tx
      .try_send(StreamFrame::Data(chunk.into()))
      .map_err(|err| match err {
        TrySendErr::Full(_) => ChunkSendErr::Full,
        TrySendErr::Closed(_) => ChunkSendErr::Closed,
      })
  }

  /// Releases the response head.
  ///
  /// A body built with [`StreamBody::deferred`] waits for this frame before it
  /// writes the head; chunks sent earlier are buffered and follow the head in
  /// order. A normal stream ignores it.
  ///
  /// # Errors
  ///
  /// Returns [`StreamClosed`] once the connection writer dropped the body.
  pub async fn write_head(&self) -> Result<(), StreamClosed> {
    self
      .tx
      .send(StreamFrame::Head)
      .await
      .map_err(|_: SendErr<StreamFrame>| StreamClosed)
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
    }
  }
}

/// Streaming response body.
///
/// [`StreamBody::channel`] returns the sender and the body together, so a
/// handler can move the sender into a producer task and return the body.
pub struct StreamBody {
  /// Frames from the producer.
  rx: LocalRx<Ring<StreamFrame>>,
  /// Whether the head waits for an explicit [`ChunkTx::write_head`].
  deferred: bool,
}

impl StreamBody {
  /// Creates a bounded stream with room for `cap` frames.
  ///
  /// A zero capacity is promoted to one so the stream can always make progress.
  pub fn channel(cap: usize) -> (ChunkTx, Self) {
    let (tx, rx) = mpsc::bounded_local_async::<StreamFrame>(cap.max(1));
    (
      ChunkTx { tx },
      Self {
        rx,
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

  /// Receives the next frame, or `None` once every sender dropped.
  pub(crate) async fn recv(&mut self) -> Option<StreamFrame> {
    self.rx.recv().await.ok()
  }
}
