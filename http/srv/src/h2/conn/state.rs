//! Stream, connection and header-block state of one HTTP/2 connection.

use core::cell::{Cell, RefCell};

use hio_buf::LocalBufMut;
use hio_h2::mux::{
  conn::{Conn, Slot},
  send::SendSlot,
};
use ihash::{HashMap, HashMapExt};

use crate::h1::RequestHead;

/// Request payload state of one stream.
pub(crate) struct ServerSide {
  /// Decoded request head, taken once the request ends.
  pub(crate) head: RefCell<Option<RequestHead>>,
  /// Collected request body.
  pub(crate) body: RefCell<LocalBufMut>,
  /// Declared `content-length`, if any.
  pub(crate) content_len: Cell<Option<u64>>,
  /// Whether the peer ended its side.
  pub(crate) remote_end: Cell<bool>,
  /// Whether the stream was aborted by the peer or the connection.
  pub(crate) aborted: Cell<bool>,
}

impl ServerSide {
  /// Creates the request payload state of a freshly accepted stream.
  fn new() -> Self {
    Self {
      head: RefCell::new(None),
      body: RefCell::new(LocalBufMut::new()),
      content_len: Cell::new(None),
      remote_end: Cell::new(false),
      aborted: Cell::new(false),
    }
  }

  /// Marks the stream aborted and releases its request body.
  pub(crate) fn abort(&self) {
    self.aborted.set(true);
    self.body.borrow_mut().clear();
  }
}

impl SendSlot for ServerSide {
  fn queued(&self, _off: usize, _data: &hio_buf::LocalBuf) {}
}

/// Per-stream core state shared with the wire state machine.
pub(crate) type StreamSlot = Slot<ServerSide>;

/// Creates a slot for a freshly accepted stream.
pub(crate) fn new_slot(id: u32, send_win: i64) -> StreamSlot {
  Slot::new(id, send_win, ServerSide::new())
}

/// Server-only connection state.
pub(crate) struct ServerExtra {
  /// Whether the peer opened with its mandatory `SETTINGS` frame.
  pub(crate) got_setting: bool,
  /// `last_stream_id` of the first `GOAWAY` this connection sent.
  ///
  /// RFC 9113 section 6.8 forbids a later `GOAWAY` from raising the value, so
  /// the first one is latched and every later failure reports it unchanged.
  pub(crate) goaway_last: Option<u32>,
  /// Streams whose request side is still open.
  ///
  /// Kept in step with `ServerSide::remote_end` so the read watchdog is O(1)
  /// instead of scanning every active stream per frame.
  pub(crate) open_recv_cnt: usize,
  /// Bytes still in flight on streams this server already reset.
  pub(crate) reset_win: HashMap<u32, i64>,
}

impl ServerExtra {
  /// Creates empty server state.
  fn new() -> Self {
    Self {
      got_setting: false,
      goaway_last: None,
      open_recv_cnt: 0,
      reset_win: HashMap::new(),
    }
  }
}

/// Connection state behind the `RefCell`.
pub(crate) type State = Conn<ServerSide, ServerExtra>;

/// Creates a connection state with default windows and empty queues.
pub(crate) fn new_state() -> State {
  Conn::new(ServerExtra::new())
}

/// Whether an idle read must be bounded by the connection read timeout.
///
/// A stream whose request already ended may still be served by a slow handler
/// or a streamed response, so waiting for its write window or its client is not
/// idleness and must not trip the timeout. An idle connection and a partially
/// received request stay bounded.
pub(crate) fn read_watchdog(st: &State) -> bool {
  st.stream_map.is_empty() || st.has_pending_head() || st.extra.open_recv_cnt != 0
}

/// Marks the request side of `slot` as ended.
pub(crate) fn end_recv(st: &mut State, slot: &StreamSlot) {
  if !slot.extra.remote_end.replace(true) {
    st.extra.open_recv_cnt -= 1;
  }
}
