//! Connection, stream and flow-control state shared by the multiplexer.

use core::{
  cell::{Cell, RefCell},
  pin::pin,
};
use std::{collections::VecDeque, rc::Rc};

use hio_buf::{LocalBuf, LocalBufMut};
use hio_sync::Notify;
use ihash::{HashMap, HashMapExt};

use super::{INITIAL_WINDOW, MAX_FRAME_SIZE, head::H2Head};
use crate::{
  error::ReqError,
  hpack::{HpackDecoder, HpackEncoder},
};

/// A generation-based broadcast gate.
///
/// A waiter snapshots the generation before it checks the guarded condition and
/// registers on the notifier only while the snapshot is current, so a bump
/// between the check and the registration can never be lost. Each wait owns its
/// own intrusive node, so two waits that share one task waker, such as two
/// streams driven by the same future, never wake or cancel each other.
pub(super) struct Gate {
  /// Monotonic generation, bumped on every state change.
  ver: Cell<u64>,
  /// Broadcast notifier that wakes the waits of the current generation.
  notify: Notify,
}

impl Gate {
  /// Creates an idle gate.
  pub(super) const fn new() -> Self {
    Self {
      ver: Cell::new(0),
      notify: Notify::new(),
    }
  }

  /// Current generation.
  #[inline]
  pub(super) fn ver(&self) -> u64 {
    self.ver.get()
  }

  /// Publishes the state change and wakes every registered waiter.
  pub(super) fn bump(&self) {
    self.ver.set(self.ver.get().wrapping_add(1));
    self.notify.notify_waiter_li();
  }

  /// Resolves once the generation differs from `seen`.
  pub(super) async fn wait(&self, seen: u64) {
    if self.ver.get() != seen {
      return;
    }
    let notified = self.notify.notified();
    let mut notified = pin!(notified);
    // Register without a waker first and re-check afterwards: a bump between the
    // read above and this registration would otherwise drain an empty chain and
    // leave this wait asleep. A stored permit means the wait is already ready.
    if notified.as_mut().enable() {
      return;
    }
    if self.ver.get() != seen {
      return;
    }
    notified.await;
  }
}

/// Copyable stream failure turned into [`ReqError::H2`] on demand.
#[derive(Debug, Clone, Copy)]
pub(super) struct Fail {
  /// HTTP/2 error code, zero for a local cancellation.
  pub(super) code: u32,
  /// Violated rule.
  pub(super) detail: &'static str,
}

impl Fail {
  /// Builds the public error value.
  #[inline]
  pub(super) const fn err(self) -> ReqError {
    ReqError::H2 {
      code: self.code,
      detail: self.detail,
    }
  }
}

/// Connection flow-control window pair.
#[derive(Debug, Clone, Copy)]
pub(super) struct Window {
  /// Bytes this client may still send.
  pub(super) send_win: i64,
  /// Bytes the peer may still send.
  pub(super) recv_win: i64,
}

impl Window {
  /// Creates the default 65535-byte connection window.
  #[inline]
  const fn new() -> Self {
    Self {
      send_win: INITIAL_WINDOW,
      recv_win: INITIAL_WINDOW,
    }
  }
}

/// Receive state of one stream.
pub(super) struct RecvBuf {
  /// Decoded response head, taken once by the caller.
  pub(super) head: Option<H2Head>,
  /// Whether the final response head arrived, even after the caller took it.
  pub(super) head_done: bool,
  /// Informational `1xx` heads dropped so far.
  pub(super) info_cnt: usize,
  /// Body chunks in arrival order.
  pub(super) chunk_li: VecDeque<LocalBuf>,
  /// Whether the peer sent `END_STREAM`.
  pub(super) end: bool,
  /// Failure, which the reader turns into an error.
  pub(super) fail: Option<Fail>,
}

impl RecvBuf {
  /// Creates an empty receive side.
  const fn new() -> Self {
    Self {
      head: None,
      head_done: false,
      info_cnt: 0,
      chunk_li: VecDeque::new(),
      end: false,
      fail: None,
    }
  }
}

/// Result of one non-blocking look at a stream receive side.
pub(super) enum ChunkPoll {
  /// A chunk is ready.
  Chunk(LocalBuf),
  /// The peer ended the stream and every chunk was consumed.
  End,
  /// The stream failed.
  Fail(Fail),
  /// Nothing is ready yet.
  Wait,
}

/// Shared state of one stream, referenced by the map and the handle.
pub(super) struct StreamSlot {
  /// Stream identifier.
  pub(super) id: u32,
  /// Wakes the handle when a head, a chunk, an end or a failure arrives.
  pub(super) gate: Gate,
  /// Receive side.
  pub(super) recv: RefCell<RecvBuf>,
  /// Bytes this client may still send on the stream.
  pub(super) send_win: Cell<i64>,
  /// Bytes the peer may still send on the stream.
  pub(super) recv_win: Cell<i64>,
  /// Bytes consumed by the caller but not yet acknowledged.
  pub(super) recv_credit: Cell<usize>,
  /// Bytes of the in-progress body the local side already queued.
  pub(super) send_off: Cell<usize>,
  /// Body a cancelled send queued its prefix from, held to compare the resume.
  pub(super) send_buf: RefCell<Option<LocalBuf>>,
  /// Whether the local side sent `END_STREAM`.
  pub(super) local_end: Cell<bool>,
  /// Whether the stream was removed from the connection map.
  pub(super) removed: Cell<bool>,
}

impl StreamSlot {
  /// Creates a slot for a freshly opened stream.
  pub(super) fn new(id: u32, send_win: i64) -> Self {
    Self {
      id,
      gate: Gate::new(),
      recv: RefCell::new(RecvBuf::new()),
      send_win: Cell::new(send_win),
      recv_win: Cell::new(INITIAL_WINDOW),
      recv_credit: Cell::new(0),
      send_off: Cell::new(0),
      send_buf: RefCell::new(None),
      local_end: Cell::new(false),
      removed: Cell::new(false),
    }
  }

  /// Marks the stream failed and releases its queued blocks.
  pub(super) fn fail(&self, fail: Fail) {
    let mut recv = self.recv.borrow_mut();
    recv.chunk_li.clear();
    recv.end = true;
    if recv.fail.is_none() {
      recv.fail = Some(fail);
    }
  }
}

/// Header block that waits for its `CONTINUATION` frames.
pub(super) struct PendingHead {
  /// Stream the block belongs to.
  pub(super) id: u32,
  /// Whether the `HEADERS` frame carried `END_STREAM`.
  pub(super) end_stream: bool,
  /// Fragments accepted so far, counting the initial `HEADERS` frame.
  pub(super) frag_cnt: usize,
  /// Bytes assembled so far; every fragment appends in place.
  pub(super) block: LocalBufMut,
}

/// Connection state behind the `RefCell`.
pub(super) struct State {
  /// Whether the connection failed or was closed.
  pub(super) closed: bool,
  /// Failure that closed the connection.
  pub(super) fail: Option<Fail>,
  /// Whether a `GOAWAY` frame arrived.
  pub(super) goaway: bool,
  /// Stream identifier carried by the `GOAWAY` frame.
  pub(super) goaway_last_id: u32,
  /// Next client-initiated stream identifier.
  pub(super) next_stream_id: u32,
  /// Connection window.
  pub(super) conn_win: Window,
  /// Received bytes not yet acknowledged on the connection.
  pub(super) conn_credit: usize,
  /// Initial send window announced by the peer for new streams.
  pub(super) peer_win: i64,
  /// Largest frame the peer accepts.
  pub(super) peer_max_frame: usize,
  /// Largest header list the peer accepts, informational only.
  pub(super) peer_max_head: usize,
  /// Concurrent streams the peer accepts; unlimited until it says otherwise.
  pub(super) peer_max_stream: u32,
  /// Decoder of response header blocks.
  pub(super) decoder: HpackDecoder,
  /// Encoder of request header blocks.
  pub(super) encoder: HpackEncoder,
  /// Active stream slots.
  pub(super) stream_map: HashMap<u32, Rc<StreamSlot>>,
  /// Frames waiting for the writer task.
  pub(super) out: VecDeque<LocalBuf>,
  /// Whether the peer acknowledged the client settings.
  pub(super) setting_acked: bool,
  /// Partially assembled header block.
  pub(super) pending_head: Option<PendingHead>,
}

impl State {
  /// Creates a connection state with default windows and empty queues.
  pub(super) fn new() -> Self {
    Self {
      closed: false,
      fail: None,
      goaway: false,
      goaway_last_id: 0,
      next_stream_id: 1,
      conn_win: Window::new(),
      conn_credit: 0,
      peer_win: INITIAL_WINDOW,
      peer_max_frame: MAX_FRAME_SIZE,
      peer_max_head: usize::MAX,
      peer_max_stream: u32::MAX,
      decoder: HpackDecoder::new(),
      encoder: HpackEncoder::new(),
      stream_map: HashMap::new(),
      out: VecDeque::new(),
      setting_acked: false,
      pending_head: None,
    }
  }
}

/// Connection state shared by the reader, the writer and every stream handle.
pub(super) struct Shared {
  /// Multiplexer state.
  pub(super) state: RefCell<State>,
  /// Monotonic count of decoded wire frames received on this connection.
  pub(super) rx_seq: Cell<u64>,
  /// Wakes senders when connection or stream windows grow.
  pub(super) send_gate: Gate,
  /// Wakes the writer when a frame is queued or the connection closes.
  pub(super) write_gate: Gate,
}
