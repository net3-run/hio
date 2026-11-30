//! Frame dispatch: connection and stream event handling.

use core::mem;
use std::rc::Rc;

use hio_buf::{LocalBuf, LocalBufMut};

use super::{
  CODE_CALM, CODE_COMPRESSION, CODE_FLOW, CODE_FRAME_SIZE, CODE_PROTOCOL, CODE_REFUSED,
  CODE_STREAM_CLOSED, FLAG_ACK, FLAG_END_HEADER, FLAG_END_STREAM, FLAG_PRIORITY,
  FRAME_CONTINUATION, FRAME_DATA, FRAME_GOAWAY, FRAME_HEADER, FRAME_PING, FRAME_PRIORITY,
  FRAME_PUSH_PROMISE, FRAME_RST_STREAM, FRAME_SETTING, FRAME_WINDOW_UPDATE, INITIAL_WINDOW,
  MAX_FRAME_SIZE, MAX_HEAD_FRAG, MAX_HEADER_BLOCK, MAX_INFO_CNT, MAX_STREAM_ID, MAX_WINDOW,
  SETTING_ENABLE_PUSH, SETTING_HEADER_TABLE, SETTING_INITIAL_WINDOW, SETTING_MAX_FRAME,
  SETTING_MAX_HEAD, SETTING_MAX_STREAM, TXT_BAD_HEAD, TXT_DATA_CLOSED, TXT_FRAME_SIZE,
  TXT_HEAD_BLOCK, TXT_HEAD_CLOSED, TXT_HEAD_FRAG, TXT_IDLE_STREAM, TXT_INFO_END, TXT_INFO_FLOOD,
  TXT_INTERLEAVE, TXT_NO_PENDING, TXT_PADDING, TXT_PEER_SETTING, TXT_PUSH_OFF, TXT_SETTING_LEN,
  TXT_STREAM_ZERO, TXT_TRAILER_END, TXT_WINDOW_OVER, TXT_WINDOW_ZERO,
  frame::{Frame, body_range, frame_buf, goaway_payload, read_u32},
  head::{build_head, valid_trailer},
  state::{Fail, PendingHead, Shared, State, StreamSlot},
};

/// Stream reset by the peer.
const TXT_RST_BY_PEER: &str = "stream reset by the peer";
/// Stream the peer left unprocessed before `GOAWAY`.
const TXT_GOAWAY_UNPROCESSED: &str = "stream not processed before GOAWAY";

impl Shared {
  /// Queues one frame and wakes the writer.
  fn push(&self, st: &mut State, buf: LocalBuf) {
    st.out.push_back(buf);
    self.write_gate.bump();
  }

  /// Queues one control frame built from `payload`.
  fn push_frame(&self, st: &mut State, kind: u8, flag: u8, id: u32, payload: &[u8]) {
    self.push(st, frame_buf(kind, flag, id, payload));
  }

  /// Queues a `WINDOW_UPDATE` for `id`.
  fn push_window(&self, st: &mut State, id: u32, inc: usize) {
    self.push_frame(st, FRAME_WINDOW_UPDATE, 0, id, &(inc as u32).to_be_bytes());
  }

  /// Sends one frame and returns whether the connection stays alive.
  pub(super) fn handle_frame(&self, frame: Frame) -> bool {
    let mut st = self.state.borrow_mut();
    if st.closed {
      return false;
    }
    // RFC 9113 section 4.3: no frame other than CONTINUATION may interleave
    // with an open header block.
    if st.pending_head.is_some() && frame.kind != FRAME_CONTINUATION {
      return self.fail_conn(&mut st, CODE_PROTOCOL, TXT_INTERLEAVE);
    }
    match frame.kind {
      FRAME_DATA => self.on_data(&mut st, frame),
      FRAME_HEADER => self.on_head(&mut st, frame),
      FRAME_PRIORITY => self.on_priority(&mut st, frame),
      FRAME_RST_STREAM => self.on_rst(&mut st, frame),
      FRAME_SETTING => self.on_setting(&mut st, frame),
      FRAME_PUSH_PROMISE => self.on_push(&mut st, frame),
      FRAME_PING => self.on_ping(&mut st, frame),
      FRAME_GOAWAY => self.on_goaway(&mut st, frame),
      FRAME_WINDOW_UPDATE => self.on_window(&mut st, frame),
      FRAME_CONTINUATION => self.on_continuation(&mut st, frame),
      _ => true,
    }
  }

  /// Handles one `DATA` frame.
  fn on_data(&self, st: &mut State, frame: Frame) -> bool {
    if frame.id == 0 {
      return self.fail_conn(st, CODE_PROTOCOL, TXT_STREAM_ZERO);
    }
    if is_idle_id(st, frame.id) {
      return self.fail_conn(st, CODE_PROTOCOL, TXT_IDLE_STREAM);
    }
    let Some(range) = body_range(&frame) else {
      return self.fail_conn(st, CODE_PROTOCOL, TXT_PADDING);
    };
    let data = frame.payload.slice(range);
    // RFC 9113 section 6.1: the entire DATA payload spends flow control,
    // including the pad length byte and the padding itself, so only the
    // application-visible bytes below use the depadded length.
    let full = frame.payload.len() as i64;
    if full > st.conn_win.recv_win {
      return self.fail_conn(st, CODE_FLOW, TXT_WINDOW_OVER);
    }
    let Some(slot) = st.stream_map.get(&frame.id).cloned() else {
      // DATA for a closed stream still counts against the connection window,
      // so the credit is returned immediately instead of being withheld.
      if full > 0 {
        self.push_window(st, 0, full as usize);
      }
      return true;
    };
    if full > slot.recv_win.get() {
      // The stream overran its own window, but the peer still spent these bytes
      // of the connection window, so the credit is queued before the reset.
      st.conn_win.recv_win -= full;
      st.conn_credit += full as usize;
      self.reset_stream(st, &slot, CODE_FLOW, TXT_WINDOW_OVER);
      return true;
    }
    // The connection window is self-managing: every byte received is credited
    // here as it arrives, so an application that parks a response without
    // reading its body can never stall the other streams of the connection.
    st.conn_win.recv_win -= full;
    st.conn_credit += full as usize;
    slot.recv_win.set(slot.recv_win.get() - full);
    let end = frame.flag & FLAG_END_STREAM != 0;
    let (failed, ended) = {
      let recv = slot.recv.borrow();
      (recv.fail.is_some(), recv.end)
    };
    if failed || ended {
      // The payload dies with the stream, but the bytes were received, so the
      // connection window still owes the peer its credit.
      if ended && !failed {
        self.reset_stream(st, &slot, CODE_STREAM_CLOSED, TXT_DATA_CLOSED);
      }
      self.maybe_flush_conn_credit(st);
      return true;
    }
    // Padding never reaches the application, so its share of the stream window
    // returns through the same batched credit path as consumed bytes.
    let pad = frame.payload.len() - data.len();
    {
      let mut recv = slot.recv.borrow_mut();
      recv.chunk_li.push_back(data);
      if end {
        recv.end = true;
      }
    }
    self.credit_stream(st, &slot, pad);
    if end {
      self.maybe_remove(st, &slot);
    }
    self.maybe_flush_conn_credit(st);
    slot.gate.bump();
    true
  }

  /// Handles one `HEADERS` frame.
  fn on_head(&self, st: &mut State, frame: Frame) -> bool {
    if frame.id == 0 {
      return self.fail_conn(st, CODE_PROTOCOL, TXT_STREAM_ZERO);
    }
    // Push is disabled and this client only opens odd identifiers in order, so
    // no `HEADERS` frame can ever name a stream that is still idle.
    if is_idle_id(st, frame.id) {
      return self.fail_conn(st, CODE_PROTOCOL, TXT_IDLE_STREAM);
    }
    let Some(range) = body_range(&frame) else {
      return self.fail_conn(st, CODE_PROTOCOL, TXT_PADDING);
    };
    let start = if frame.flag & FLAG_PRIORITY != 0 {
      range.start + 5
    } else {
      range.start
    };
    if start > range.end {
      return self.fail_conn(st, CODE_FRAME_SIZE, TXT_PADDING);
    }
    let block = if start == range.end {
      LocalBuf::new()
    } else {
      frame.payload.slice(start..range.end)
    };
    if block.len() > MAX_HEADER_BLOCK {
      return self.fail_conn(st, CODE_CALM, TXT_HEAD_BLOCK);
    }
    let end_stream = frame.flag & FLAG_END_STREAM != 0;
    if frame.flag & FLAG_END_HEADER != 0 {
      let slot = st.stream_map.get(&frame.id).cloned();
      return self.apply_head(st, slot.as_ref(), block, end_stream);
    }
    // The block is copied into a growable buffer, so every `CONTINUATION`
    // appends in place instead of rebuilding a fresh allocation per frame.
    let mut pending = LocalBufMut::with_shared_cap(block.len());
    pending.put_slice(block.as_slice());
    st.pending_head = Some(PendingHead {
      id: frame.id,
      end_stream,
      frag_cnt: 1,
      block: pending,
    });
    true
  }

  /// Handles one `PRIORITY` frame, whose tree is ignored per RFC 9113.
  fn on_priority(&self, st: &mut State, frame: Frame) -> bool {
    if frame.id == 0 {
      return self.fail_conn(st, CODE_PROTOCOL, TXT_STREAM_ZERO);
    }
    if frame.payload.len() != 5 {
      // A reset is only meaningful for a stream this client tracks: emitting
      // `RST_STREAM` toward an idle stream is itself a violation, and a
      // retired stream no longer has a slot to fail, so the wrong frame size
      // is simply ignored there.
      if let Some(slot) = st.stream_map.get(&frame.id).cloned() {
        self.reset_stream(st, &slot, CODE_FRAME_SIZE, TXT_FRAME_SIZE);
      }
    }
    true
  }

  /// Handles one `RST_STREAM` frame.
  fn on_rst(&self, st: &mut State, frame: Frame) -> bool {
    if frame.id == 0 {
      return self.fail_conn(st, CODE_PROTOCOL, TXT_STREAM_ZERO);
    }
    if frame.payload.len() != 4 {
      return self.fail_conn(st, CODE_FRAME_SIZE, TXT_FRAME_SIZE);
    }
    if is_idle_id(st, frame.id) {
      return self.fail_conn(st, CODE_PROTOCOL, TXT_IDLE_STREAM);
    }
    let code = read_u32(frame.payload.as_slice());
    if let Some(slot) = st.stream_map.get(&frame.id).cloned() {
      self.fail_slot(
        st,
        &slot,
        Fail {
          code,
          detail: TXT_RST_BY_PEER,
        },
      );
    }
    true
  }

  /// Handles one `SETTINGS` frame and acknowledges a non-ACK one.
  fn on_setting(&self, st: &mut State, frame: Frame) -> bool {
    if frame.id != 0 {
      return self.fail_conn(st, CODE_PROTOCOL, TXT_STREAM_ZERO);
    }
    let raw = frame.payload.as_slice();
    if frame.flag & FLAG_ACK != 0 {
      if !raw.is_empty() {
        return self.fail_conn(st, CODE_FRAME_SIZE, TXT_FRAME_SIZE);
      }
      st.setting_acked = true;
      return true;
    }
    if raw.len() % 6 != 0 {
      return self.fail_conn(st, CODE_FRAME_SIZE, TXT_SETTING_LEN);
    }
    for pair in raw.as_chunks::<6>().0 {
      let key = u16::from_be_bytes([pair[0], pair[1]]);
      let val = read_u32(&pair[2..6]);
      if !self.apply_setting(st, key, val) {
        return false;
      }
    }
    self.push_frame(st, FRAME_SETTING, FLAG_ACK, 0, &[]);
    true
  }

  /// Applies one setting pair, returning whether the connection stays alive.
  fn apply_setting(&self, st: &mut State, key: u16, val: u32) -> bool {
    match key {
      SETTING_HEADER_TABLE => {
        st.encoder.set_max_size(val as usize);
        true
      }
      SETTING_ENABLE_PUSH => {
        // RFC 9113 section 6.5.2: a legal value from a server is only zero;
        // push stays disabled and a later `PUSH_PROMISE` is rejected by
        // `on_push` either way.
        if val != 0 {
          return self.fail_conn(st, CODE_PROTOCOL, TXT_PEER_SETTING);
        }
        true
      }
      SETTING_MAX_STREAM => {
        st.peer_max_stream = val;
        // A lowered limit leaves the already open streams alone: RFC 9113
        // section 6.5.2 only forbids new ones above the new ceiling.
        true
      }
      SETTING_INITIAL_WINDOW => {
        if i64::from(val) > MAX_WINDOW {
          return self.fail_conn(st, CODE_FLOW, TXT_WINDOW_OVER);
        }
        let next = i64::from(val);
        let delta = next - st.peer_win;
        if st
          .stream_map
          .values()
          .any(|slot| slot.send_win.get() + delta > MAX_WINDOW)
        {
          return self.fail_conn(st, CODE_FLOW, TXT_WINDOW_OVER);
        }
        st.peer_win = next;
        for slot in st.stream_map.values() {
          slot.send_win.set(slot.send_win.get() + delta);
        }
        self.send_gate.bump();
        true
      }
      SETTING_MAX_FRAME => {
        if !(MAX_FRAME_SIZE as u32..=0x00ff_ffff).contains(&val) {
          return self.fail_conn(st, CODE_PROTOCOL, TXT_FRAME_SIZE);
        }
        st.peer_max_frame = val as usize;
        true
      }
      SETTING_MAX_HEAD => {
        st.peer_max_head = val as usize;
        true
      }
      _ => true,
    }
  }

  /// Handles one `PUSH_PROMISE` frame, which this client never allows.
  fn on_push(&self, st: &mut State, frame: Frame) -> bool {
    if frame.id == 0 {
      return self.fail_conn(st, CODE_PROTOCOL, TXT_STREAM_ZERO);
    }
    self.fail_conn(st, CODE_PROTOCOL, TXT_PUSH_OFF)
  }

  /// Handles one `PING` frame and acknowledges a non-ACK one.
  fn on_ping(&self, st: &mut State, frame: Frame) -> bool {
    if frame.id != 0 {
      return self.fail_conn(st, CODE_PROTOCOL, TXT_STREAM_ZERO);
    }
    if frame.payload.len() != 8 {
      return self.fail_conn(st, CODE_FRAME_SIZE, TXT_FRAME_SIZE);
    }
    if frame.flag & FLAG_ACK == 0 {
      self.push_frame(st, FRAME_PING, FLAG_ACK, 0, frame.payload.as_slice());
    }
    true
  }

  /// Handles one `GOAWAY` frame by failing unprocessed streams.
  fn on_goaway(&self, st: &mut State, frame: Frame) -> bool {
    if frame.id != 0 {
      return self.fail_conn(st, CODE_PROTOCOL, TXT_STREAM_ZERO);
    }
    if frame.payload.len() < 8 {
      return self.fail_conn(st, CODE_FRAME_SIZE, TXT_FRAME_SIZE);
    }
    let last = read_u32(frame.payload.as_slice()) & MAX_STREAM_ID;
    st.goaway = true;
    st.goaway_last_id = last;
    let id_li: Vec<u32> = st
      .stream_map
      .keys()
      .copied()
      .filter(|&id| id > last)
      .collect();
    for id in id_li {
      if let Some(slot) = st.stream_map.remove(&id) {
        self.fail_slot(
          st,
          &slot,
          Fail {
            code: CODE_REFUSED,
            detail: TXT_GOAWAY_UNPROCESSED,
          },
        );
      }
    }
    true
  }

  /// Handles one `WINDOW_UPDATE` frame.
  fn on_window(&self, st: &mut State, frame: Frame) -> bool {
    // RFC 9113 section 6.9 makes a wrong payload length a connection error
    // regardless of the stream the frame names.
    if frame.payload.len() != 4 {
      return self.fail_conn(st, CODE_FRAME_SIZE, TXT_FRAME_SIZE);
    }
    if frame.id != 0 && is_idle_id(st, frame.id) {
      return self.fail_conn(st, CODE_PROTOCOL, TXT_IDLE_STREAM);
    }
    let inc = read_u32(frame.payload.as_slice()) & MAX_STREAM_ID;
    if inc == 0 {
      if frame.id == 0 {
        return self.fail_conn(st, CODE_PROTOCOL, TXT_WINDOW_ZERO);
      }
      if let Some(slot) = st.stream_map.get(&frame.id).cloned() {
        self.reset_stream(st, &slot, CODE_PROTOCOL, TXT_WINDOW_ZERO);
      }
      return true;
    }
    if frame.id == 0 {
      let next = st.conn_win.send_win + i64::from(inc);
      if next > MAX_WINDOW {
        return self.fail_conn(st, CODE_FLOW, TXT_WINDOW_OVER);
      }
      st.conn_win.send_win = next;
    } else if let Some(slot) = st.stream_map.get(&frame.id) {
      let next = slot.send_win.get() + i64::from(inc);
      if next > MAX_WINDOW {
        let slot = Rc::clone(slot);
        self.reset_stream(st, &slot, CODE_FLOW, TXT_WINDOW_OVER);
        return true;
      }
      slot.send_win.set(next);
    }
    self.send_gate.bump();
    true
  }

  /// Handles one `CONTINUATION` frame.
  fn on_continuation(&self, st: &mut State, frame: Frame) -> bool {
    let Some(mut pending) = st.pending_head.take() else {
      return self.fail_conn(st, CODE_PROTOCOL, TXT_NO_PENDING);
    };
    if pending.id != frame.id {
      return self.fail_conn(st, CODE_PROTOCOL, TXT_NO_PENDING);
    }
    // A peer that drips nine-byte zero-length fragments must hit this frame
    // count before the byte limit alone can turn each frame into a buffer
    // append; zero-length fragments count like any other.
    if pending.frag_cnt >= MAX_HEAD_FRAG {
      return self.fail_conn(st, CODE_FRAME_SIZE, TXT_HEAD_FRAG);
    }
    if pending.block.len() + frame.payload.len() > MAX_HEADER_BLOCK {
      return self.fail_conn(st, CODE_CALM, TXT_HEAD_BLOCK);
    }
    pending.block.put_slice(frame.payload.as_slice());
    pending.frag_cnt += 1;
    if frame.flag & FLAG_END_HEADER == 0 {
      st.pending_head = Some(pending);
      return true;
    }
    let PendingHead {
      id,
      end_stream,
      block,
      ..
    } = pending;
    let block = block.freeze();
    let Some(slot) = st.stream_map.get(&id).cloned() else {
      return self.apply_head(st, None, block, end_stream);
    };
    self.apply_head(st, Some(&slot), block, end_stream)
  }

  /// Decodes one complete header block into the stream slot.
  ///
  /// The block is always decoded, even when the stream was already removed, so
  /// the connection-scoped HPACK dynamic table stays in sync. A malformed head
  /// resets only its own stream; a decompression failure is a connection error.
  fn apply_head(
    &self,
    st: &mut State,
    slot: Option<&Rc<StreamSlot>>,
    block: LocalBuf,
    end: bool,
  ) -> bool {
    let field_li = match st.decoder.decode_buf(&block, MAX_HEADER_BLOCK) {
      Ok(field_li) => field_li,
      Err(_) => {
        return self.fail_conn(st, CODE_COMPRESSION, TXT_BAD_HEAD);
      }
    };
    let Some(slot) = slot else {
      return true;
    };
    let (head_done, ended) = {
      let recv = slot.recv.borrow();
      (recv.head_done, recv.end)
    };
    // RFC 9113 section 5.1: any frame other than `RST_STREAM` after the peer
    // ended the stream is a stream error, so the block above was still decoded
    // to keep the connection-scoped dynamic table in sync.
    if ended {
      self.reset_stream(st, slot, CODE_STREAM_CLOSED, TXT_HEAD_CLOSED);
      return true;
    }
    if head_done {
      // Only a trailer section may follow the final response head, and it must
      // end the stream itself.
      if !end {
        self.reset_stream(st, slot, CODE_PROTOCOL, TXT_TRAILER_END);
        return true;
      }
      if let Err(detail) = valid_trailer(&field_li) {
        self.reset_stream(st, slot, CODE_PROTOCOL, detail);
        return true;
      }
      slot.recv.borrow_mut().end = true;
      self.maybe_remove(st, slot);
      slot.gate.bump();
      return true;
    }
    let head = match build_head(field_li) {
      Ok(head) => head,
      Err(detail) => {
        self.reset_stream(st, slot, CODE_PROTOCOL, detail);
        return true;
      }
    };
    // RFC 9113 section 8.1: an informational `1xx` head only precedes the final
    // response and never ends the stream. A peer that sets `END_STREAM` on one
    // gets a stream error; a peer that keeps them coming hits the cap instead of
    // spending the connection on blocks the application never sees.
    if (100..200).contains(&head.status()) {
      if end {
        self.reset_stream(st, slot, CODE_PROTOCOL, TXT_INFO_END);
        return true;
      }
      let cnt = {
        let mut recv = slot.recv.borrow_mut();
        recv.info_cnt += 1;
        recv.info_cnt
      };
      if cnt > MAX_INFO_CNT {
        self.reset_stream(st, slot, CODE_CALM, TXT_INFO_FLOOD);
      }
      return true;
    }
    {
      let mut recv = slot.recv.borrow_mut();
      recv.head = Some(head);
      recv.head_done = true;
      if end {
        recv.end = true;
      }
    }
    if end {
      self.maybe_remove(st, slot);
    }
    slot.gate.bump();
    true
  }

  /// Removes `slot` once both directions ended.
  pub(super) fn maybe_remove(&self, st: &mut State, slot: &Rc<StreamSlot>) {
    if !slot.local_end.get() {
      return;
    }
    if !slot.recv.borrow().end {
      return;
    }
    if !slot.removed.replace(true) {
      st.stream_map.remove(&slot.id);
    }
  }

  /// Fails one stream, queuing `RST_STREAM` with `code`.
  fn reset_stream(&self, st: &mut State, slot: &Rc<StreamSlot>, code: u32, detail: &'static str) {
    self.fail_slot(st, slot, Fail { code, detail });
    self.push_frame(st, FRAME_RST_STREAM, 0, slot.id, &code.to_be_bytes());
  }

  /// Fails one stream in place and releases its queued blocks.
  ///
  /// The queued bytes were already credited to the connection window on
  /// arrival, so dropping them needs no credit repair; flushing here returns
  /// whatever credit the half-window threshold had not reached yet.
  fn fail_slot(&self, st: &mut State, slot: &Rc<StreamSlot>, fail: Fail) {
    slot.fail(fail);
    st.stream_map.remove(&slot.id);
    slot.removed.set(true);
    slot.gate.bump();
    // A sender blocked on this stream or on the connection window must observe
    // the failure.
    self.send_gate.bump();
    self.flush_conn_credit(st);
  }

  /// Fails every tracked stream in one pass and wakes blocked senders once.
  pub(super) fn fail_all_slot(&self, st: &mut State, fail: Fail) {
    for (_, slot) in mem::take(&mut st.stream_map) {
      slot.fail(fail);
      slot.removed.set(true);
      slot.gate.bump();
    }
    self.send_gate.bump();
  }

  /// Sends a connection `WINDOW_UPDATE` for every pending credit.
  pub(super) fn flush_conn_credit(&self, st: &mut State) {
    if st.closed || st.conn_credit == 0 {
      return;
    }
    let inc = st.conn_credit;
    st.conn_credit = 0;
    st.conn_win.recv_win += inc as i64;
    self.push_window(st, 0, inc);
  }

  /// Flushes the connection credit once it reaches half a window.
  fn maybe_flush_conn_credit(&self, st: &mut State) {
    if st.conn_credit * 2 >= INITIAL_WINDOW as usize {
      self.flush_conn_credit(st);
    }
  }

  /// Accumulates `len` into the stream credit of `slot`, sending one stream
  /// `WINDOW_UPDATE` once a full half window accumulated.
  pub(super) fn credit_stream(&self, st: &mut State, slot: &Rc<StreamSlot>, len: usize) {
    if len == 0 {
      return;
    }
    let credit = slot.recv_credit.get() + len;
    let half = (INITIAL_WINDOW / 2) as usize;
    if credit >= half {
      slot.recv_credit.set(0);
      slot.recv_win.set(slot.recv_win.get() + credit as i64);
      self.push_window(st, slot.id, credit);
    } else {
      slot.recv_credit.set(credit);
    }
  }

  /// Fails the whole connection with `code` and queues a `GOAWAY`.
  pub(super) fn fail_conn(&self, st: &mut State, code: u32, detail: &'static str) -> bool {
    if st.closed {
      return false;
    }
    let fail = Fail { code, detail };
    st.closed = true;
    st.fail = Some(fail);
    self.fail_all_slot(st, fail);
    let payload = goaway_payload(0, code);
    st.out.push_back(frame_buf(FRAME_GOAWAY, 0, 0, &payload));
    self.write_gate.bump();
    false
  }

  /// Fails every stream after the transport ended, without a `GOAWAY`.
  pub(super) fn fail_link(&self, fail: Fail) {
    let mut st = self.state.borrow_mut();
    if st.closed {
      return;
    }
    st.closed = true;
    st.fail = Some(fail);
    self.fail_all_slot(&mut st, fail);
    drop(st);
    self.write_gate.bump();
  }
}

/// Whether `id` names a stream this client never opened.
///
/// RFC 9113 section 5.1: a frame addressed to an idle stream is a connection
/// error. The client only opens odd identifiers in order, so anything even or
/// above the next identifier stays idle forever.
#[inline]
fn is_idle_id(st: &State, id: u32) -> bool {
  id >= st.next_stream_id || id % 2 == 0
}
