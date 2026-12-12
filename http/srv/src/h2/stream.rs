//! Response writing: buffered, streaming and deferred heads over one stream.

use std::rc::Rc;

use hio_buf::LocalBuf;
use hio_exec::{Either, select};
use hio_h2::{
  frame::{CODE_INTERNAL, FRAME_RST_STREAM},
  mux::send::{SendEnd, send_body},
};

use super::{
  conn::{Shared, StreamSlot},
  head::encode_response,
};
use crate::{
  body::{StreamBody, buffer_until_release},
  http::{HeaderLi, StatusCode, clamp_status},
  response::{Body, Response},
};

/// `DATA` frames one stream queues before yielding the write path.
///
/// A buffered body larger than the connection window would otherwise fill the
/// outbound queue in one poll and starve every stream that waits for the same
/// connection credit.
const DATA_FAIR_CNT: usize = 4;

/// Writes one response over one HTTP/2 stream.
pub(super) async fn write_response(
  shared: &Rc<Shared>,
  slot: &Rc<StreamSlot>,
  resp: Response,
  is_head: bool,
) {
  let (status, header_li, body) = resp.into_head_body();
  let status = clamp_status(status);
  match body {
    Body::Empty => buffered(shared, slot, status, header_li, None, is_head).await,
    Body::Buf(buf) => buffered(shared, slot, status, header_li, Some(buf), is_head).await,
    Body::Stream(body) => streaming(shared, slot, status, header_li, body, is_head).await,
  }
  finish_stream(shared, slot);
}

/// Writes a response whose body is already complete.
async fn buffered(
  shared: &Rc<Shared>,
  slot: &Rc<StreamSlot>,
  status: StatusCode,
  header_li: HeaderLi,
  body: Option<LocalBuf>,
  is_head: bool,
) {
  let bodyless = is_head || status.is_bodyless();
  let (content_len, payload) = match body {
    None => (Some(0), None),
    Some(buf) => (Some(buf.len() as u64), Some(buf)),
  };
  let end = bodyless || payload.as_ref().is_none_or(LocalBuf::is_empty);
  if !queue_head(shared, slot, status, &header_li, content_len, end) {
    return;
  }
  if !end && let Some(payload) = payload {
    send_data(shared, slot, payload, true).await;
  }
}

/// Writes a streaming response, honoring a deferred head barrier.
async fn streaming(
  shared: &Rc<Shared>,
  slot: &Rc<StreamSlot>,
  mut status: StatusCode,
  mut header_li: HeaderLi,
  body: StreamBody,
  is_head: bool,
) {
  let StreamBody {
    mut rx,
    head: deferred,
    deferred: is_deferred,
  } = body;
  let mut pending: Vec<LocalBuf> = Vec::new();
  if is_deferred {
    // Chunks sent before the release are buffered by the shared helper, which
    // drains until the head is released or the last sender drops and also wakes
    // when the stream is aborted.
    let ok = buffer_until_release(&deferred, &mut rx, &mut pending, async || {
      let seen = slot.gate.ver();
      if slot.extra.aborted.get() {
        return;
      }
      slot.gate.wait(seen).await;
    })
    .await;
    if !ok {
      return;
    }
    deferred.apply(&mut status, &mut header_li);
    status = clamp_status(status);
  }
  let bodyless = is_head || status.is_bodyless();
  if !queue_head(shared, slot, status, &header_li, None, bodyless) {
    return;
  }
  if bodyless {
    return;
  }
  for data in pending.drain(..) {
    if data.is_empty() {
      continue;
    }
    if !send_data(shared, slot, data, false).await {
      return;
    }
  }
  loop {
    if slot.extra.aborted.get() {
      return;
    }
    let seen = slot.gate.ver();
    match select(slot.gate.wait(seen), rx.recv()).await {
      Either::Left(()) => {}
      Either::Right(Some(data)) => {
        if data.is_empty() {
          continue;
        }
        if !send_data(shared, slot, data, false).await {
          return;
        }
      }
      Either::Right(None) => break,
    }
  }
  if !slot.extra.aborted.get() {
    send_data(shared, slot, LocalBuf::new(), true).await;
  }
}

/// Queues one header block, splitting it across `CONTINUATION` frames.
fn queue_head(
  shared: &Rc<Shared>,
  slot: &Rc<StreamSlot>,
  status: StatusCode,
  header_li: &HeaderLi,
  content_len: Option<u64>,
  end_stream: bool,
) -> bool {
  let mut st = shared.state.borrow_mut();
  if st.closed || slot.extra.aborted.get() {
    return false;
  }
  let peer_max_head = st.peer_max_head;
  let Some(block) = encode_response(
    &mut st.encoder,
    status,
    header_li,
    content_len,
    peer_max_head,
  ) else {
    // The head exceeds the peer's advertised limit, so the block was never
    // encoded; reset the stream instead of sending fields it would reject.
    st.out
      .push_frame(FRAME_RST_STREAM, 0, slot.id, &CODE_INTERNAL.to_be_bytes());
    slot.extra.abort();
    drop(st);
    shared.write_gate.bump();
    return false;
  };
  let max = st.peer_max_frame;
  st.out.push_head(slot.id, &block, end_stream, max);
  drop(st);
  shared.write_gate.bump();
  true
}

/// Sends `data` as `DATA` frames, waiting for peer flow-control credit.
async fn send_data(
  shared: &Rc<Shared>,
  slot: &Rc<StreamSlot>,
  data: LocalBuf,
  end_stream: bool,
) -> bool {
  if data.is_empty() && !end_stream {
    return true;
  }
  matches!(
    send_body(&**shared, slot, &data, 0, end_stream, DATA_FAIR_CNT).await,
    Ok(SendEnd::Done)
  )
}

/// Marks the local side finished and retires the stream from the map.
fn finish_stream(shared: &Rc<Shared>, slot: &Rc<StreamSlot>) {
  slot.local_end.set(true);
  let mut st = shared.state.borrow_mut();
  st.remove_slot(slot);
  drop(st);
  shared.drain_gate.bump();
}
