//! HTTP/2 request stream handle.

use std::rc::Rc;

use hio_buf::LocalBuf;

use super::{
  CODE_CANCEL, CODE_PROTOCOL, FLAG_END_STREAM, FRAME_RST_STREAM, TXT_CLOSED, TXT_LOCAL_END,
  TXT_NO_HEAD, TXT_SEND_RESUME,
  frame::{data_head, frame_buf},
  head::H2Head,
  state::{ChunkPoll, Shared, StreamSlot},
};
use crate::error::{ReqError, Result};

/// One request stream of a [`H2Conn`](super::H2Conn).
///
/// The handle borrows no I/O: reads pull from the slot the reader task fills and
/// writes enqueue frames for the writer task. Dropping a stream that did not
/// finish cancels it on the wire.
pub struct H2Stream {
  /// Connection state.
  pub(super) shared: Rc<Shared>,
  /// Stream slot shared with the connection map.
  pub(super) slot: Rc<StreamSlot>,
}

impl H2Stream {
  /// Stream identifier.
  #[inline]
  pub fn id(&self) -> u32 {
    self.slot.id
  }

  /// Whether the peer sent `END_STREAM`.
  pub fn is_remote_end(&self) -> bool {
    self.slot.recv.borrow().end
  }

  /// Reads the response head.
  ///
  /// # Errors
  ///
  /// Returns [`ReqError::H2`] for a reset, a connection failure, or a stream
  /// that ended before any head arrived.
  pub async fn recv_head(&mut self) -> Result<H2Head> {
    let mut seen = self.slot.gate.ver();
    loop {
      {
        let mut recv = self.slot.recv.borrow_mut();
        if let Some(head) = recv.head.take() {
          return Ok(head);
        }
        if let Some(fail) = recv.fail {
          return Err(fail.err());
        }
        if recv.end {
          return Err(ReqError::H2 {
            code: CODE_PROTOCOL,
            detail: TXT_NO_HEAD,
          });
        }
      }
      self.slot.gate.wait(seen).await;
      seen = self.slot.gate.ver();
    }
  }

  /// Returns the next body chunk, or `None` once `END_STREAM` arrived.
  ///
  /// The chunk is a zero-copy view of the read-ahead block, so no byte is
  /// copied. Every returned chunk immediately credits the stream window; a
  /// credit crosses its batching threshold only once a full half window
  /// accumulated. The connection window refills itself as frames arrive.
  ///
  /// # Errors
  ///
  /// Returns [`ReqError::H2`] for a reset or a connection failure.
  pub async fn next_chunk(&mut self) -> Result<Option<LocalBuf>> {
    let mut seen = self.slot.gate.ver();
    loop {
      match self.take_chunk() {
        ChunkPoll::Chunk(chunk) => {
          let len = chunk.len();
          self.consume_credit(len);
          self.remove_if_done();
          return Ok(Some(chunk));
        }
        ChunkPoll::End => {
          self.remove_if_done();
          return Ok(None);
        }
        ChunkPoll::Fail(fail) => return Err(fail.err()),
        ChunkPoll::Wait => {
          self.slot.gate.wait(seen).await;
          seen = self.slot.gate.ver();
        }
      }
    }
  }

  /// Pops one ready chunk without holding a borrow across an await.
  fn take_chunk(&self) -> ChunkPoll {
    let mut recv = self.slot.recv.borrow_mut();
    if let Some(chunk) = recv.chunk_li.pop_front() {
      return ChunkPoll::Chunk(chunk);
    }
    if let Some(fail) = recv.fail {
      return ChunkPoll::Fail(fail);
    }
    if recv.end {
      ChunkPoll::End
    } else {
      ChunkPoll::Wait
    }
  }

  /// Sends `data` as `DATA` frames, splitting by the peer frame size and both
  /// flow-control windows.
  ///
  /// The send waits on the connection gate when either window is exhausted, and
  /// resumes as soon as a `WINDOW_UPDATE` or a settings change wakes it.
  ///
  /// The byte offset the local side already queued stays in the stream slot,
  /// together with the body it came from, so a future cancelled while it waited
  /// for flow-control credit can be polled again with the identical body and
  /// continues where it stopped instead of queueing the prefix twice. A caller
  /// that abandons the body instead must drop the stream: a shorter body, or one
  /// whose queued prefix differs byte for byte, is rejected rather than resumed
  /// into a spliced payload.
  ///
  /// # Errors
  ///
  /// Returns [`ReqError::H2`] when the stream or connection failed, when the
  /// local side already sent `END_STREAM`, or when `data` no longer matches the
  /// prefix a cancelled send already queued.
  pub async fn send_data(&mut self, data: LocalBuf, end_stream: bool) -> Result<()> {
    if self.slot.local_end.get() {
      return Err(ReqError::H2 {
        code: CODE_PROTOCOL,
        detail: TXT_LOCAL_END,
      });
    }
    let total = data.len();
    let mut off = self.slot.send_off.get();
    if off > 0 {
      // A cancelled send already published this many bytes of an earlier body.
      // Resuming into a different payload would splice two bodies, so the newly
      // passed buffer must repeat the queued prefix exactly; the comparison is
      // cold (only a resumed send reaches it) and covers a shorter body too.
      let held = self.slot.send_buf.borrow();
      let same = held
        .as_ref()
        .is_some_and(|old| off <= total && old.as_slice().get(..off) == data.as_slice().get(..off));
      if !same {
        return Err(ReqError::H2 {
          code: CODE_PROTOCOL,
          detail: TXT_SEND_RESUME,
        });
      }
    }
    let mut sent_end = false;
    // Set once this call queued its first frame, which is when the body handle
    // has to be retained for a later resume comparison.
    let mut body_held = false;
    let mut seen = self.shared.send_gate.ver();
    loop {
      if let Some(fail) = self.slot.recv.borrow().fail {
        return Err(fail.err());
      }
      let allowed = {
        let st = self.shared.state.borrow();
        if st.closed || st.fail.is_some() {
          return Err(ReqError::H2 {
            code: CODE_CANCEL,
            detail: TXT_CLOSED,
          });
        }
        let win = st.conn_win.send_win.min(self.slot.send_win.get()).max(0) as usize;
        let left = total - off;
        win.min(st.peer_max_frame.max(1)).min(left)
      };
      if allowed == 0 {
        if total == off {
          break;
        }
        self.shared.send_gate.wait(seen).await;
        seen = self.shared.send_gate.ver();
        continue;
      }
      let last = off + allowed == total;
      let flag = if end_stream && last {
        FLAG_END_STREAM
      } else {
        0
      };
      let frag = data.slice(off..off + allowed);
      {
        let mut st = self.shared.state.borrow_mut();
        st.conn_win.send_win -= allowed as i64;
        self
          .slot
          .send_win
          .set(self.slot.send_win.get() - allowed as i64);
        st.out.push_back(data_head(allowed, flag, self.slot.id));
        st.out.push_back(frag);
      }
      self.shared.write_gate.bump();
      if flag != 0 {
        sent_end = true;
      }
      off += allowed;
      // Publishing after the queue push means a cancelled future leaves the
      // exact prefix it already handed to the writer. The body handle is
      // retained alongside the offset so a resumed send can prove it repeats
      // that prefix; the clone only bumps the buffer's owner count.
      self.slot.send_off.set(off);
      if !body_held {
        self.slot.send_buf.replace(Some(data.clone()));
        body_held = true;
      }
    }
    if end_stream && !sent_end {
      {
        let mut st = self.shared.state.borrow_mut();
        st.out
          .push_back(data_head(0, FLAG_END_STREAM, self.slot.id));
      }
      self.shared.write_gate.bump();
    }
    // The whole body is queued, so no resume can follow and the retained handle
    // must not keep the payload alive. A cancelled run may have left both set.
    self.slot.send_off.set(0);
    self.slot.send_buf.replace(None);
    if end_stream {
      self.slot.local_end.set(true);
      self.remove_if_done();
    }
    Ok(())
  }

  /// Credits the stream receive window for `len` consumed bytes.
  ///
  /// The connection window refills itself as frames arrive, so only the stream
  /// level stays tied to what the application actually consumed; a credit is
  /// acknowledged once a full half window accumulated.
  fn consume_credit(&self, len: usize) {
    if len == 0 {
      return;
    }
    let mut st = self.shared.state.borrow_mut();
    if st.closed {
      return;
    }
    self.shared.credit_stream(&mut st, &self.slot, len);
  }

  /// Removes the stream from the connection map once both directions ended.
  fn remove_if_done(&self) {
    let mut st = self.shared.state.borrow_mut();
    self.shared.maybe_remove(&mut st, &self.slot);
  }
}

impl Drop for H2Stream {
  fn drop(&mut self) {
    let mut st = self.shared.state.borrow_mut();
    let (remote_end, failed) = {
      let mut recv = self.slot.recv.borrow_mut();
      let remote_end = recv.end;
      recv.chunk_li.clear();
      (remote_end, recv.fail.is_some())
    };
    st.stream_map.remove(&self.slot.id);
    self.slot.removed.set(true);
    // The connection window was credited for every queued byte on arrival, so
    // releasing the blocks needs no credit repair; the stream-level credit of a
    // stream that is gone is no longer useful.
    self.slot.recv_credit.set(0);
    let local_end = self.slot.local_end.get();
    if !st.closed && !failed && !(remote_end && local_end) {
      st.out.push_back(frame_buf(
        FRAME_RST_STREAM,
        0,
        self.slot.id,
        &CODE_CANCEL.to_be_bytes(),
      ));
    }
    // Return connection credit the half-window threshold has not reached yet.
    self.shared.flush_conn_credit(&mut st);
    drop(st);
    self.shared.write_gate.bump();
    self.slot.gate.bump();
  }
}
