//! Streaming response body, deferred head state and sender handle.

use core::{
  cell::{Cell, RefCell},
  future::Future,
};
use std::{borrow::Cow, rc::Rc};

use hio_buf::LocalBuf;
use hio_exec::{Either, select};
// `hio_chan` bounds its item type by `Send`, which `LocalBuf` deliberately is
// not. This single-core channel accepts the zero-copy local block directly and
// never crosses a thread; the endpoints are `!Send` for the same reason.
use hio_sync::{
  Notify, SendError, TrySendError,
  mpsc::{self, Receiver, Sender},
};

use crate::http::{HeaderLi, StatusCode};

/// One wakeup while a deferred head waits for its release.
enum HeadStep {
  /// The head was released or the last sender dropped.
  Release,
  /// One chunk arrived, or the channel closed.
  Chunk(Option<LocalBuf>),
}

/// Buffers response chunks until the deferred head is released.
///
/// The channel is drained continuously while the head waits, so a producer
/// that fills it before calling [`ChunkTx::write_head`] never blocks the
/// connection. `abort` resolves when the connection or the stream went away;
/// the helper then returns `false` without touching the channel, and it is
/// polled before every wait so a cancelled stream never blocks on a producer
/// that will not run again.
pub(crate) async fn buffer_until_release<A>(
  deferred: &DeferredHead,
  rx: &mut Receiver<LocalBuf>,
  pending: &mut Vec<LocalBuf>,
  abort: A,
) -> bool
where
  A: AsyncFn(),
{
  while !deferred.is_released() && deferred.tx_cnt() != 0 {
    let step = async {
      match select(deferred.notified(), rx.recv()).await {
        Either::Left(()) => HeadStep::Release,
        Either::Right(chunk) => HeadStep::Chunk(chunk),
      }
    };
    match select(abort(), step).await {
      Either::Left(()) => return false,
      Either::Right(HeadStep::Release) => {}
      Either::Right(HeadStep::Chunk(Some(data))) => pending.push(data),
      // `tx_cnt` counts every live sender, so a still-open channel cannot
      // report its senders gone.
      Either::Right(HeadStep::Chunk(None)) => {
        unreachable!("a channel with live senders cannot be closed")
      }
    }
  }
  true
}

/// Error reported when the response stream no longer has a receiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamClosed;

/// Error reported by the non-blocking sender.
///
/// [`ChunkSendErr::Full`] hands the unsent buffer back so the caller can
/// retry on the awaiting path without a clone.
#[derive(Debug)]
pub enum ChunkSendErr {
  /// The channel buffer is full, carrying the unsent buffer.
  Full(LocalBuf),
  /// The connection writer already dropped the receiver.
  Closed,
}

/// Shared state of a deferred response head.
///
/// The writer and every sender clone share this cell. A release or the last
/// sender dropping wakes the writer, so a handler may either release the head
/// explicitly or disappear without deadlocking the connection.
pub(crate) struct DeferredHead {
  /// Whether [`ChunkTx::write_head`] already ran.
  released: Cell<bool>,
  /// Number of live [`ChunkTx`] handles.
  tx_cnt: Cell<usize>,
  /// Single-waiter wake for release or sender-count change.
  notify: Notify,
  /// Status override applied when the head is encoded.
  status: Cell<Option<StatusCode>>,
  /// Header fields appended when the head is encoded.
  header_li: RefCell<HeaderLi>,
}

impl DeferredHead {
  /// Creates the state for one original sender handle.
  fn new() -> Rc<Self> {
    Rc::new(Self {
      released: Cell::new(false),
      tx_cnt: Cell::new(1),
      notify: Notify::new(),
      status: Cell::new(None),
      header_li: RefCell::new(HeaderLi::new()),
    })
  }

  /// Releases the head and wakes the writer.
  fn release(&self) {
    if !self.released.replace(true) {
      self.notify.notify_one();
    }
  }

  /// Registers one sender clone.
  fn tx_inc(&self) {
    self.tx_cnt.set(self.tx_cnt.get() + 1);
  }

  /// Unregisters one sender handle and wakes the writer when the last one is
  /// gone.
  fn tx_dec(&self) {
    let left = self.tx_cnt.get().saturating_sub(1);
    self.tx_cnt.set(left);
    if left == 0 {
      self.notify.notify_one();
    }
  }

  /// Whether the head was released.
  pub(crate) fn is_released(&self) -> bool {
    self.released.get()
  }

  /// Number of live sender handles.
  pub(crate) fn tx_cnt(&self) -> usize {
    self.tx_cnt.get()
  }

  /// Waits for one release or sender-count notification.
  pub(crate) fn notified(&self) -> impl Future<Output = ()> + '_ {
    self.notify.notified()
  }

  /// Appends one field that will be encoded into the head.
  fn push_header(&self, name: impl Into<Cow<'static, str>>, val: impl Into<Cow<'static, str>>) {
    self.header_li.borrow_mut().push((name.into(), val.into()));
  }

  /// Overrides the status encoded into the head.
  fn set_status(&self, status: StatusCode) {
    self.status.set(Some(status));
  }

  /// Applies every late head change to the response parts.
  pub(crate) fn apply(&self, status: &mut StatusCode, header_li: &mut HeaderLi) {
    if let Some(late) = self.status.get() {
      *status = late;
    }
    header_li.extend(self.header_li.borrow_mut().drain(..));
  }
}

/// Sender handle of a streaming response body.
///
/// A handler clones the handle into the task that produces chunks. When the
/// connection writer fails (a client that reset the connection, for example) it
/// drops the receiver, so the next [`ChunkTx::send`] or [`ChunkTx::try_send`]
/// fails and the producer can cancel its work immediately.
///
/// A deferred response may still add headers or change the status until
/// [`ChunkTx::write_head`] runs: the writer encodes the head only after the
/// release, so a write-head barrier above the server can collect `Set-Cookie`
/// fields or a final status first.
pub struct ChunkTx {
  /// Chunks to the writer.
  tx: Sender<LocalBuf>,
  /// Shared deferred-head state.
  head: Rc<DeferredHead>,
}

impl ChunkTx {
  /// Sends one chunk, waiting for room when the channel is full.
  ///
  /// # Errors
  ///
  /// Returns [`StreamClosed`] once the connection writer dropped the body.
  pub async fn send(&self, chunk: impl Into<LocalBuf>) -> Result<(), StreamClosed> {
    self
      .tx
      .send(chunk.into())
      .await
      .map_err(|_: SendError<LocalBuf>| StreamClosed)
  }

  /// Attempts to enqueue one chunk without waiting.
  ///
  /// # Errors
  ///
  /// Returns [`ChunkSendErr::Full`] with the unsent buffer when the channel
  /// has no room, and [`ChunkSendErr::Closed`] once the writer dropped the
  /// body.
  pub fn try_send(&self, chunk: impl Into<LocalBuf>) -> Result<(), ChunkSendErr> {
    self.tx.try_send(chunk.into()).map_err(|err| match err {
      TrySendError::Full(buf) => ChunkSendErr::Full(buf),
      TrySendError::Closed(_) => ChunkSendErr::Closed,
    })
  }

  /// Appends one header field before the head is released.
  ///
  /// A field appended after [`ChunkTx::write_head`] may already have missed the
  /// encoded head; keep head changes before the release.
  pub fn header(&self, name: impl Into<Cow<'static, str>>, val: impl Into<Cow<'static, str>>) {
    self.head.push_header(name, val);
  }

  /// Appends one `Set-Cookie` field before the head is released.
  pub fn set_cookie(&self, val: impl Into<Cow<'static, str>>) {
    self.head.push_header("set-cookie", val);
  }

  /// Replaces the status encoded into the head.
  pub fn set_status(&self, status: StatusCode) {
    self.head.set_status(status);
  }

  /// Releases the response head of a deferred body without waiting.
  ///
  /// Returns `false` once the connection writer dropped the body. This is the
  /// synchronous half of [`ChunkTx::write_head`], so a `Drop` guard above the
  /// server can still release the head while unwinding or cancelling a task.
  #[must_use]
  pub fn release_head(&self) -> bool {
    if self.is_closed() {
      return false;
    }
    self.head.release();
    true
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
    if self.release_head() {
      Ok(())
    } else {
      Err(StreamClosed)
    }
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
    self.head.tx_inc();
    Self {
      tx: self.tx.clone(),
      head: Rc::clone(&self.head),
    }
  }
}

impl Drop for ChunkTx {
  fn drop(&mut self) {
    self.head.tx_dec();
  }
}

/// Streaming response body.
///
/// [`StreamBody::channel`] returns the sender and the body together, so a
/// handler can move the sender into a producer task and return the body.
pub struct StreamBody {
  /// Chunks from the producer.
  pub(crate) rx: Receiver<LocalBuf>,
  /// Shared deferred-head state.
  pub(crate) head: Rc<DeferredHead>,
  /// Whether the head waits for an explicit [`ChunkTx::write_head`].
  pub(crate) deferred: bool,
}

impl StreamBody {
  /// Creates a bounded stream with room for `cap` chunks.
  ///
  /// # Panics
  ///
  /// `cap` must be at least one. A zero-capacity channel could never deliver a
  /// chunk, so the underlying `hio_sync::mpsc::channel` panics instead of
  /// silently promoting the capacity.
  pub fn channel(cap: usize) -> (ChunkTx, Self) {
    let (tx, rx) = mpsc::channel::<LocalBuf>(cap);
    let head = DeferredHead::new();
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
