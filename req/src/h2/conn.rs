//! HTTP/2 connection handle, stream creation and shutdown.

use core::{
  cell::{Cell, RefCell},
  marker::PhantomData,
};
use std::rc::Rc;

use hio_buf::{LocalBuf, LocalBufMut};
use hio_exec::{JoinHandle, try_spawn_local};

use super::{
  CODE_CANCEL, CODE_NO_ERROR, CODE_REFUSED, FLAG_END_HEADER, FLAG_END_STREAM, FRAME_CONTINUATION,
  FRAME_GOAWAY, FRAME_HEADER, H2Io, INITIAL_WINDOW, MAX_STREAM_ID, PREFACE, SETTING_ENABLE_PUSH,
  SETTING_HEADER_TABLE, SETTING_INITIAL_WINDOW, TXT_CLOSED, TXT_GOAWAY, TXT_HEAD_LIMIT,
  TXT_MAX_STREAM,
  frame::{frame_buf, goaway_payload, head_buf, setting_frame},
  head::valid_request,
  pump::{read_pump, write_pump},
  state::{Fail, Gate, Shared, State, StreamSlot},
  stream::H2Stream,
};
use crate::{
  error::{ReqError, Result},
  h1::HeaderRef,
  hpack::{ENTRY_OVERHEAD, MAX_DYNAMIC_TABLE_SIZE},
};

/// Single-core HTTP/2 client connection.
///
/// Construction writes the client preface and the initial `SETTINGS`, then
/// spawns exactly one reader and one writer task on the current executor.
pub struct H2Conn<S: H2Io> {
  /// State shared with the tasks and every stream handle.
  shared: Rc<Shared>,
  /// Join handle of the reader task, aborted by [`H2Conn::close`].
  read_task: RefCell<Option<JoinHandle<()>>>,
  /// Join handle of the writer task, left to drain on close.
  write_task: RefCell<Option<JoinHandle<()>>>,
  /// Keeps the transport type in the signature.
  _io: PhantomData<S>,
}

impl<S: H2Io> H2Conn<S> {
  /// Opens a connection over `io`.
  ///
  /// # Errors
  ///
  /// Returns [`ReqError::Exec`] when no executor is entered on this thread.
  pub fn new(io: S) -> Result<Self> {
    let (rx, tx) = io.into_half();
    let shared = Rc::new(Shared {
      state: RefCell::new(State::new()),
      rx_seq: Cell::new(0),
      send_gate: Gate::new(),
      write_gate: Gate::new(),
    });
    {
      let mut st = shared.state.borrow_mut();
      st.out.push_back(LocalBuf::from_static(PREFACE));
      st.out.push_back(setting_frame(&[
        (SETTING_HEADER_TABLE, MAX_DYNAMIC_TABLE_SIZE as u32),
        (SETTING_ENABLE_PUSH, 0),
        (SETTING_INITIAL_WINDOW, INITIAL_WINDOW as u32),
      ]));
    }
    let read_task = try_spawn_local(read_pump(rx, Rc::clone(&shared)))?;
    let write_task = match try_spawn_local(write_pump(tx, Rc::clone(&shared))) {
      Ok(write_task) => write_task,
      // The reader owns half of an `Rc` cycle and would run unreachable, so a
      // failed writer spawn aborts it before the error is reported.
      Err(err) => {
        read_task.abort();
        return Err(err.into());
      }
    };
    Ok(Self {
      shared,
      read_task: RefCell::new(Some(read_task)),
      write_task: RefCell::new(Some(write_task)),
      _io: PhantomData,
    })
  }

  /// Whether the connection accepts another request.
  pub fn is_usable(&self) -> bool {
    let st = self.shared.state.borrow();
    !st.closed && st.fail.is_none() && !st.goaway
  }

  /// Whether the peer sent `GOAWAY`.
  pub fn goaway_received(&self) -> bool {
    self.shared.state.borrow().goaway
  }

  /// Last stream identifier carried by the peer `GOAWAY`, zero before it.
  pub fn goaway_last_id(&self) -> u32 {
    self.shared.state.borrow().goaway_last_id
  }

  /// Number of streams still tracked by the connection.
  pub fn active_cnt(&self) -> usize {
    self.shared.state.borrow().stream_map.len()
  }

  /// Whether the peer acknowledged the client `SETTINGS`.
  pub fn setting_acked(&self) -> bool {
    self.shared.state.borrow().setting_acked
  }

  /// Monotonic count of decoded wire frames received on this connection.
  #[inline]
  pub(crate) fn rx_seq(&self) -> u64 {
    self.shared.rx_seq.get()
  }

  /// Opens one request stream and queues its `HEADERS` block.
  ///
  /// `header_li` must contain `:method`, `:scheme` and `:path` (or the CONNECT
  /// pseudo-header set). `end_stream` sends `END_STREAM` on the last header
  /// frame, which is the case of a request without a body.
  ///
  /// # Errors
  ///
  /// Returns [`ReqError::InvalidHeader`] for a malformed request head and
  /// [`ReqError::H2`] once the connection is closed or received `GOAWAY`, the
  /// peer concurrent stream limit is reached, or the head exceeds the peer
  /// advertised `SETTINGS_MAX_HEADER_LIST_SIZE`.
  pub fn start_request(&self, header_li: &[HeaderRef<'_>], end_stream: bool) -> Result<H2Stream> {
    valid_request(header_li)?;
    let slot;
    {
      let mut st = self.shared.state.borrow_mut();
      if st.closed || st.fail.is_some() {
        return Err(ReqError::H2 {
          code: CODE_CANCEL,
          detail: TXT_CLOSED,
        });
      }
      if st.goaway {
        return Err(ReqError::H2 {
          code: CODE_REFUSED,
          detail: TXT_GOAWAY,
        });
      }
      // RFC 9113 section 5.1.2: "Streams that are in the 'open' state or in
      // either of the 'half-closed' states count toward the maximum number of
      // streams that an endpoint is permitted to open." A stream leaves
      // `stream_map` only after both directions ended, so the map length is
      // exactly that count: a request whose `END_STREAM` already left still
      // holds a slot while its half-closed response side stays open.
      if st.stream_map.len() >= st.peer_max_stream as usize {
        return Err(ReqError::H2 {
          code: CODE_REFUSED,
          detail: TXT_MAX_STREAM,
        });
      }
      // RFC 9113 section 6.5.2 accounts `name + value + 32` bytes per field
      // against `SETTINGS_MAX_HEADER_LIST_SIZE`. The check runs before encoding
      // because a dropped block would leave its entries inside the HPACK
      // dynamic table without the peer ever seeing them.
      let head_size = header_li
        .iter()
        .map(|field| field.name.len() + field.val.len() + ENTRY_OVERHEAD)
        .sum::<usize>();
      if head_size > st.peer_max_head {
        return Err(ReqError::H2 {
          code: CODE_CANCEL,
          detail: TXT_HEAD_LIMIT,
        });
      }
      let id = st.next_stream_id;
      if id > MAX_STREAM_ID {
        return Err(ReqError::H2 {
          code: CODE_REFUSED,
          detail: TXT_GOAWAY,
        });
      }
      st.next_stream_id += 2;
      let mut block = LocalBufMut::new();
      for field in header_li {
        st.encoder.encode_header(&mut block, field.name, field.val);
      }
      let block = block.freeze();
      let new_slot = Rc::new(StreamSlot::new(id, st.peer_win));
      new_slot.local_end.set(end_stream);
      st.stream_map.insert(id, Rc::clone(&new_slot));
      let max = st.peer_max_frame.max(1);
      let total = block.len();
      let mut off = 0usize;
      let mut first = true;
      if total == 0 {
        let mut flag = FLAG_END_HEADER;
        if end_stream {
          flag |= FLAG_END_STREAM;
        }
        st.out.push_back(frame_buf(FRAME_HEADER, flag, id, &[]));
      } else {
        while off < total {
          let take = max.min(total - off);
          let last = off + take == total;
          let mut flag = 0u8;
          if last {
            flag |= FLAG_END_HEADER;
          }
          if first && end_stream {
            flag |= FLAG_END_STREAM;
          }
          let kind = if first {
            FRAME_HEADER
          } else {
            FRAME_CONTINUATION
          };
          // The frame header and the fragment are queued separately and leave
          // in one vectored write, so a header block is never copied.
          st.out.push_back(head_buf(take, kind, flag, id));
          st.out.push_back(block.slice(off..off + take));
          off += take;
          first = false;
        }
      }
      slot = new_slot;
    }
    self.shared.write_gate.bump();
    Ok(H2Stream {
      shared: Rc::clone(&self.shared),
      slot,
    })
  }

  /// Closes the connection and fails every active stream.
  ///
  /// A `GOAWAY` frame is queued for the peer, the reader task stops, and the
  /// writer task drains what is already queued before shutting the transport
  /// down. Stream handles observe [`ReqError::H2`] with [`CODE_CANCEL`].
  pub fn close(&self) {
    let already_closed = {
      let mut st = self.shared.state.borrow_mut();
      let already_closed = st.closed;
      if !already_closed {
        st.closed = true;
        let fail = Fail {
          code: CODE_CANCEL,
          detail: TXT_CLOSED,
        };
        st.fail = Some(fail);
        self.shared.fail_all_slot(&mut st, fail);
        let payload = goaway_payload(0, CODE_NO_ERROR);
        st.out.push_back(frame_buf(FRAME_GOAWAY, 0, 0, &payload));
      }
      already_closed
    };
    // A connection that failed before still has to release every blocked sender
    // when the last handle goes away.
    if already_closed {
      self.shared.send_gate.bump();
    }
    self.shared.write_gate.bump();
    if let Some(handle) = self.read_task.borrow_mut().take() {
      handle.abort();
    }
  }
}

impl<S: H2Io> Drop for H2Conn<S> {
  fn drop(&mut self) {
    self.close();
    // The writer keeps draining the queue while the executor runs; detaching
    // the handle lets it finish even after this connection value is gone.
    let _ = self.write_task.borrow_mut().take();
  }
}
