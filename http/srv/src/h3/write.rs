//! HTTP/3 response writing with the same deferred-head and streaming semantics
//! as the HTTP/1.1 and HTTP/2 writers.
//!
//! The writer selects the peer's `STOP_SENDING` signal against the next body
//! chunk, so a cancelled response drops the channel receiver immediately: the
//! producer's [`crate::body::ChunkTx::send`] then fails with
//! [`crate::body::StreamClosed`] instead of waiting for a reader that will never
//! run again.

use hio_buf::LocalBuf;
use hio_exec::{Either, select};
use hio_h3::{HeaderField, ResponseHead, ResponseWriter};
use hio_sync::mpsc::Receiver;
use itoa::Buffer;

use crate::{
  body::{StreamBody, buffer_until_release},
  http::{HeaderLi, StatusCode, clamp_status, keep_response_field},
  response::{Body, Response},
};

/// Writes one response, dropping the body receiver when the peer stops it.
pub(crate) async fn write_response(writer: ResponseWriter, resp: Response, is_head: bool) {
  let (status, header_li, body) = resp.into_head_body();
  let status = clamp_status(status);
  match body {
    Body::Empty => {
      let head = build_head(status, &header_li, Some(0));
      let _ = writer.write_head(head, true).await;
    }
    Body::Buf(buf) => {
      let head = build_head(status, &header_li, Some(buf.len() as u64));
      if is_head || status.is_bodyless() {
        let _ = writer.write_head(head, true).await;
      } else if writer.write_head(head, false).await.is_ok() {
        let _ = writer.write_chunk(&buf, true).await;
      }
    }
    Body::Stream(body) => {
      // A deferred head must be released even for HEAD: the status and any
      // `Set-Cookie` the handler added are only known after the release.
      if body.deferred {
        write_deferred(writer, status, header_li, body, is_head).await;
        return;
      }
      if is_head || status.is_bodyless() {
        let head = build_head(status, &header_li, None);
        let _ = writer.write_head(head, true).await;
        return;
      }
      let StreamBody { mut rx, .. } = body;
      let head = build_head(status, &header_li, None);
      if writer.write_head(head, false).await.is_ok() {
        stream_chunk_li(&writer, &mut rx).await;
      }
    }
  }
}

/// Writes a deferred stream after its head is released.
async fn write_deferred(
  writer: ResponseWriter,
  mut status: StatusCode,
  mut header_li: HeaderLi,
  body: StreamBody,
  is_head: bool,
) {
  let StreamBody {
    mut rx,
    head: deferred,
    ..
  } = body;
  let mut pending_li: Vec<LocalBuf> = Vec::new();
  let released = buffer_until_release(&deferred, &mut rx, &mut pending_li, || async {
    let _ = writer.stopped().await;
  })
  .await;
  if !released {
    return;
  }
  deferred.apply(&mut status, &mut header_li);
  let status = clamp_status(status);
  let head = build_head(status, &header_li, None);
  if is_head || status.is_bodyless() {
    let _ = writer.write_head(head, true).await;
    return;
  }
  if writer.write_head(head, false).await.is_err() {
    return;
  }
  for data in pending_li {
    if !data.is_empty() && writer.write_data(&data).await.is_err() {
      return;
    }
  }
  stream_chunk_li(&writer, &mut rx).await;
}

/// Forwards every chunk until the stream ends or the peer stops it.
async fn stream_chunk_li(writer: &ResponseWriter, rx: &mut Receiver<LocalBuf>) {
  loop {
    match select(writer.stopped(), rx.recv()).await {
      Either::Left(_) => return,
      Either::Right(None) => {
        let _ = writer.finish();
        return;
      }
      Either::Right(Some(data)) => {
        if data.is_empty() {
          continue;
        }
        if writer.write_data(&data).await.is_err() {
          return;
        }
      }
    }
  }
}

/// Encodes the status, filtered fields and framing length.
fn build_head(status: StatusCode, header_li: &HeaderLi, content_len: Option<u64>) -> ResponseHead {
  let mut field_li = Vec::with_capacity(header_li.len() + 1);
  for (name, val) in header_li {
    let val = val.as_ref();
    let Some(name) = keep_response_field(name.as_ref(), val) else {
      continue;
    };
    // A short field stays inline; a long one copies once into its shared block
    // instead of allocating a `Vec` that would only be copied into that block.
    field_li.push(HeaderField::new(
      LocalBuf::copy_from_slice(name.as_bytes()),
      LocalBuf::copy_from_slice(val.as_bytes()),
    ));
  }
  if !status.is_bodyless()
    && let Some(len) = content_len
  {
    let mut num = Buffer::new();
    field_li.push(HeaderField::new(
      LocalBuf::from_static(b"content-length"),
      LocalBuf::copy_from_slice(num.format(len).as_bytes()),
    ));
  }
  ResponseHead {
    status: status.as_u16(),
    field_li,
  }
}

#[cfg(test)]
#[path = "../../tests/unit/h3_field.rs"]
mod tests;
