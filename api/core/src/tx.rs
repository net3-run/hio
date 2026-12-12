//! Frame senders and the write-head barrier.

use core::{
  cell::{Cell, RefCell},
  marker::PhantomData,
};
use std::rc::Rc;

use hio_buf::LocalBuf;
use hio_srv::{ChunkSendErr, ChunkTx, StreamClosed};
use icode::{Buffer, Encode};

use crate::{
  ctx::Ctx,
  error::{ApiErr, Result as ApiResult},
  frame::{encode_parts, encode_parts_into, frame_cap, frame_len},
  state::State,
};

thread_local! {
  /// Scratch encoder reused by every frame written on this core.
  static ENC_BUF: RefCell<icode::Buffer> = RefCell::new(Buffer::new());
}

/// Largest frame that fits in [`LocalBuf`]'s inline storage.
const SMALL_FRAME_CAP: usize = LocalBuf::INLINE_CAP;

/// Encodes one frame into a [`LocalBuf`], allocating only past the inline size.
fn frame_buf(call_id: u32, state: State, payload: &[u8]) -> LocalBuf {
  if frame_len(call_id, payload.len()) <= SMALL_FRAME_CAP {
    let mut buf = [0u8; SMALL_FRAME_CAP];
    let len = encode_parts_into(&mut buf, call_id, state, payload);
    return LocalBuf::copy_from_slice(&buf[..len]);
  }
  let mut out = Vec::with_capacity(frame_cap(payload.len()));
  encode_parts(&mut out, call_id, state, payload);
  LocalBuf::from_vec(out)
}

/// State shared by every call of one batch.
pub(crate) struct BatchShared {
  /// Response stream sender.
  tx: ChunkTx,
  /// Batch context that accumulates late response fields.
  ctx: Rc<Ctx>,
  /// Write-head calls still running.
  pending_head_cnt: Cell<usize>,
  /// Whether the head was already released.
  released: Cell<bool>,
}

impl BatchShared {
  /// Builds the shared state of one batch.
  pub(crate) fn new(tx: ChunkTx, ctx: Rc<Ctx>, pending_head_cnt: usize) -> Self {
    Self {
      tx,
      ctx,
      pending_head_cnt: Cell::new(pending_head_cnt),
      released: Cell::new(false),
    }
  }

  /// Accounts one finished write-head call and releases the head at zero.
  ///
  /// This path is synchronous so it also runs from `Drop`: a panicking or
  /// cancelled call cannot leave the counter above zero and deadlock the head.
  fn account_head(&self) {
    if self.released.get() {
      return;
    }
    let left = self.pending_head_cnt.get() - 1;
    self.pending_head_cnt.set(left);
    if left == 0 {
      self.release();
    }
  }

  /// Moves the accumulated fields out and releases the deferred head once.
  fn release(&self) {
    if self.released.replace(true) {
      return;
    }
    for (name, val) in self.ctx.take_header_li() {
      self.tx.header(name, val);
    }
    if let Some(status) = self.ctx.status_override() {
      self.tx.set_status(status);
    }
    let _ = self.tx.release_head();
  }
}

/// State of the call that owns one sender.
struct CallState {
  /// Call id written into every frame.
  call_id: u32,
  /// Whether the call may append response headers.
  head: bool,
  /// Whether this call already left the head barrier.
  accounted: Cell<bool>,
  /// Whether a terminal frame already closed the call.
  closed: Cell<bool>,
  /// Batch state shared with the sibling calls.
  shared: Rc<BatchShared>,
}

impl CallState {
  /// Leaves the write-head barrier once.
  fn leave_head(&self) {
    if self.head && !self.accounted.replace(true) {
      self.shared.account_head();
    }
  }
}

impl Drop for CallState {
  fn drop(&mut self) {
    self.leave_head();
  }
}

/// Sender of the response frames of one call.
#[derive(Clone)]
pub struct FrameTx {
  /// Call state shared by every clone of this sender.
  call: Rc<CallState>,
}

impl FrameTx {
  /// Builds the sender of one call.
  pub(crate) fn new(call_id: u32, shared: Rc<BatchShared>, head: bool) -> Self {
    Self {
      call: Rc::new(CallState {
        call_id,
        head,
        accounted: Cell::new(false),
        closed: Cell::new(false),
        shared,
      }),
    }
  }

  /// Sends one frame.
  ///
  /// A frame after a terminal one is ignored: `Ok`, `Err`, `StreamEnd` and
  /// every status end the call, so only `StreamItem` may repeat.
  ///
  /// A write-head call never blocks while the head is still deferred: when the
  /// channel is full it first leaves the barrier, so the connection writer can
  /// drain and the call cannot deadlock against itself.
  ///
  /// # Errors
  ///
  /// Returns [`StreamClosed`] once the connection writer dropped the body.
  pub async fn send_state(&self, state: State, payload: Vec<u8>) -> Result<(), StreamClosed> {
    if !self.begin(state) {
      return Ok(());
    }
    self
      .enqueue(frame_buf(self.call.call_id, state, &payload))
      .await
  }

  /// Sends one status frame without a payload.
  ///
  /// # Errors
  ///
  /// Returns [`StreamClosed`] once the connection writer dropped the body.
  pub async fn send_status(&self, state: State) -> Result<(), StreamClosed> {
    self.send_state(state, Vec::new()).await
  }

  /// Sends one `Ok` frame.
  ///
  /// # Errors
  ///
  /// Returns [`StreamClosed`] once the connection writer dropped the body.
  pub async fn ok<T: Encode + ?Sized>(&self, val: &T) -> Result<(), StreamClosed> {
    self.send_value(State::Ok, val).await
  }

  /// Sends the terminal frame of a unary call.
  ///
  /// # Errors
  ///
  /// Returns [`StreamClosed`] once the connection writer dropped the body.
  pub async fn reply<T: Encode, E: Encode>(
    &self,
    result: ApiResult<T, E>,
  ) -> Result<(), StreamClosed> {
    match result {
      Ok(val) => self.send_value(State::Ok, &val).await,
      Err(err) => self.send_err(err).await,
    }
  }

  /// Sends the terminal frame of a server-streaming call.
  ///
  /// A normal return becomes [`State::StreamEnd`]; an error becomes its
  /// status or [`State::Err`] frame.
  ///
  /// # Errors
  ///
  /// Returns [`StreamClosed`] once the connection writer dropped the body.
  pub async fn reply_stream<E: Encode>(
    &self,
    result: ApiResult<(), E>,
  ) -> Result<(), StreamClosed> {
    match result {
      Ok(()) => self.send_status(State::StreamEnd).await,
      Err(err) => self.send_err(err).await,
    }
  }

  /// Creates the typed streaming sender of this call.
  #[inline]
  pub fn stream_tx<T>(&self) -> StreamTx<T> {
    StreamTx {
      tx: self.clone(),
      mark: PhantomData,
    }
  }

  /// Marks a terminal frame and reports whether the frame should be sent.
  fn begin(&self, state: State) -> bool {
    if self.call.closed.get() {
      return false;
    }
    if state.is_terminal() {
      self.call.closed.set(true);
    }
    true
  }

  /// Encodes and sends one value without an intermediate payload vector.
  async fn send_value<T: Encode + ?Sized>(
    &self,
    state: State,
    val: &T,
  ) -> Result<(), StreamClosed> {
    if !self.begin(state) {
      return Ok(());
    }
    let buf = ENC_BUF.with_borrow_mut(|enc| {
      let raw = enc.encode(val);
      frame_buf(self.call.call_id, state, raw)
    });
    self.enqueue(buf).await
  }

  /// Sends one terminal error frame, encoding a business error in place.
  async fn send_err<E: Encode>(&self, err: ApiErr<E>) -> Result<(), StreamClosed> {
    match err {
      ApiErr::Status(state, raw) => self.send_state(state, raw).await,
      ApiErr::Biz(err) => self.send_value(State::Err, &err).await,
    }
  }

  /// Enqueues one encoded frame, leaving the head barrier on backpressure.
  async fn enqueue(&self, buf: LocalBuf) -> Result<(), StreamClosed> {
    let shared = &self.call.shared;
    let buf = if self.call.head && !shared.released.get() {
      match shared.tx.try_send(buf) {
        Ok(()) => return Ok(()),
        Err(ChunkSendErr::Closed) => return Err(StreamClosed),
        Err(ChunkSendErr::Full(buf)) => {
          self.call.leave_head();
          buf
        }
      }
    } else {
      buf
    };
    shared.tx.send(buf).await.map_err(|_| StreamClosed)
  }
}

/// Typed sender of server-streaming items.
///
/// Each [`StreamTx::send`] writes one [`State::StreamItem`] frame for the same
/// call id. A failed send means the client is gone, so the producer should
/// stop at once.
pub struct StreamTx<T> {
  /// Frame sender of the call.
  tx: FrameTx,
  /// Item type marker.
  mark: PhantomData<fn(&T)>,
}

impl<T> Clone for StreamTx<T> {
  fn clone(&self) -> Self {
    Self {
      tx: self.tx.clone(),
      mark: PhantomData,
    }
  }
}

impl<T: Encode> StreamTx<T> {
  /// Sends one item.
  ///
  /// # Errors
  ///
  /// Returns [`StreamClosed`] once the connection writer dropped the body.
  pub async fn send(&self, item: &T) -> Result<(), StreamClosed> {
    self.tx.send_value(State::StreamItem, item).await
  }
}
