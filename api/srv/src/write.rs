//! Response head encoding and body writing.

use hio_buf::{LocalBuf, LocalBufMut, WriteRentExt};
use hio_exec::{Either, select};
use hio_trait::AsyncWriteRent;

use crate::{
  body::StreamBody,
  error::{Result, SrvError},
  h1::scan::{has_bad_field_ctl, is_token},
  http::{StatusCode, Version},
  response::{Body, HeaderLi, Response},
};

/// Largest byte count buffered while a deferred head waits for its release.
const DEFERRED_PENDING_MAX: usize = 1024 * 1024;

/// Framing decision of one response.
#[derive(Debug, Clone, Copy)]
struct Framing {
  /// Whether no body may be written.
  bodyless: bool,
  /// Whether the connection stays open.
  keep: bool,
  /// Whether the stream uses chunked transfer coding.
  chunked: bool,
}

/// Per-response facts the writer needs from the request.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RespMeta {
  /// Request version.
  pub(crate) version: Version,
  /// Whether the request method was `HEAD`.
  pub(crate) is_head: bool,
  /// Whether the request allows another message on this connection.
  pub(crate) req_keep_alive: bool,
  /// Whether the server configuration allows persistent connections.
  pub(crate) keep_alive: bool,
}

/// Writes one response and reports whether the connection stays open.
pub(crate) async fn write_response<S: AsyncWriteRent>(
  io: &mut S,
  resp: Response,
  meta: RespMeta,
) -> Result<bool> {
  let (status, header_li, body) = resp.into_parts();
  // A status outside the three-digit range cannot be framed on the wire, so an
  // invalid handler value degrades to a server error instead of a malformed
  // status line.
  let status = if (100..=599).contains(&status.as_u16()) {
    status
  } else {
    StatusCode::INTERNAL_SERVER_ERROR
  };
  let bodyless = meta.is_head || status.is_bodyless();
  let stream = matches!(&body, Body::Stream(_));
  let force_close = stream && meta.version == Version::Http10;
  let keep = meta.req_keep_alive && meta.keep_alive && !force_close;
  let chunked = stream && meta.version == Version::Http11 && !bodyless;

  let head = encode_head(
    status,
    &header_li,
    &body,
    meta,
    Framing {
      bodyless,
      keep,
      chunked,
    },
  )?;

  if bodyless {
    let (res, _) = io.write_all(head).await;
    res.map_err(SrvError::Io)?;
    return Ok(keep);
  }

  match body {
    Body::Empty => {
      let (res, _) = io.write_all(head).await;
      res.map_err(SrvError::Io)?;
    }
    Body::Buf(buf) => {
      let (res, head) = io.write_all(head).await;
      res.map_err(SrvError::Io)?;
      drop(head);
      let (res, _) = io.write_all(buf).await;
      res.map_err(SrvError::Io)?;
    }
    Body::Stream(body) => {
      write_stream(io, head, body, chunked).await?;
    }
  }
  Ok(keep)
}

/// Writes a streaming body, honoring a deferred head release.
async fn write_stream<S: AsyncWriteRent>(
  io: &mut S,
  head: LocalBuf,
  body: StreamBody,
  chunked: bool,
) -> Result<()> {
  let StreamBody {
    rx,
    head: head_gate,
    deferred,
  } = body;
  if !deferred {
    let (res, _) = io.write_all(head).await;
    res.map_err(SrvError::Io)?;
    while let Ok(data) = rx.recv().await {
      write_data(io, data, chunked).await?;
    }
    return finish_stream(io, chunked).await;
  }

  // Before the head is released, chunks are buffered so they can follow it in
  // order. The write-head signal has its own broadcast, so the producer can
  // release the head even while the bounded data channel is full. Buffering
  // stops at a fixed ceiling; a handler that never releases the head then
  // stalls until the drain timeout instead of growing without bound.
  let mut pending_li: Vec<Vec<u8>> = Vec::new();
  let mut pending_len = 0usize;
  let mut head_sent = false;
  while !head_sent {
    match select(head_gate.notified(), rx.recv()).await {
      Either::Left(()) => head_sent = true,
      Either::Right(Ok(data)) => {
        pending_len = pending_len.saturating_add(data.len());
        pending_li.push(data);
        if pending_len >= DEFERRED_PENDING_MAX {
          head_gate.notified().await;
          head_sent = true;
        }
      }
      Either::Right(Err(_)) => break,
    }
  }
  let (res, _) = io.write_all(head).await;
  res.map_err(SrvError::Io)?;
  for data in pending_li.drain(..) {
    write_data(io, data, chunked).await?;
  }
  while let Ok(data) = rx.recv().await {
    write_data(io, data, chunked).await?;
  }
  finish_stream(io, chunked).await
}

/// Writes one chunk in the transport framing.
async fn write_data<S: AsyncWriteRent>(io: &mut S, data: Vec<u8>, chunked: bool) -> Result<()> {
  if !chunked {
    let (res, _) = io.write_all(data).await;
    return res.map_err(SrvError::Io);
  }
  let mut frame = LocalBufMut::with_cap(18 + data.len() + 2);
  push_hex(&mut frame, data.len() as u64);
  frame.put_slice(b"\r\n");
  frame.put_slice(&data);
  frame.put_slice(b"\r\n");
  let (res, _) = io.write_all(frame.freeze()).await;
  res.map_err(SrvError::Io)
}

/// Writes the terminating chunk of a chunked body.
async fn finish_stream<S: AsyncWriteRent>(io: &mut S, chunked: bool) -> Result<()> {
  if !chunked {
    return Ok(());
  }
  let (res, _) = io.write_all(LocalBuf::from_static(b"0\r\n\r\n")).await;
  res.map_err(SrvError::Io)
}

/// Encodes the status line, user fields, connection policy and framing.
fn encode_head(
  status: StatusCode,
  header_li: &HeaderLi,
  body: &Body,
  meta: RespMeta,
  framing: Framing,
) -> Result<LocalBuf> {
  let cap = 256
    + header_li
      .iter()
      .map(|(name, val)| name.len() + val.len() + 4)
      .sum::<usize>();
  let mut out = LocalBufMut::with_cap(cap);
  out.put_slice(match meta.version {
    Version::Http10 => b"HTTP/1.0 ",
    Version::Http11 => b"HTTP/1.1 ",
  });
  push_u16(&mut out, status.as_u16());
  out.put_u8(b' ');
  out.put_slice(status.reason().as_bytes());
  out.put_slice(b"\r\n");
  for (name, val) in header_li {
    if is_framing_header(name) {
      continue;
    }
    if !is_token(name.as_bytes()) || has_bad_field_ctl(val.as_bytes()) {
      continue;
    }
    out.put_slice(name.as_bytes());
    out.put_slice(b": ");
    out.put_slice(val.as_bytes());
    out.put_slice(b"\r\n");
  }
  out.put_slice(if framing.keep {
    b"Connection: keep-alive\r\n"
  } else {
    b"Connection: close\r\n"
  });
  if framing.bodyless {
    if !status.is_bodyless()
      && let Some(len) = body.len()
    {
      out.put_slice(b"Content-Length: ");
      push_u64(&mut out, len);
      out.put_slice(b"\r\n");
    }
  } else if framing.chunked {
    out.put_slice(b"Transfer-Encoding: chunked\r\n");
  } else if let Some(len) = body.len() {
    out.put_slice(b"Content-Length: ");
    push_u64(&mut out, len);
    out.put_slice(b"\r\n");
  }
  out.put_slice(b"\r\n");
  Ok(out.freeze())
}

/// Whether the server owns a framing field and must not copy a user value.
fn is_framing_header(name: &str) -> bool {
  name.eq_ignore_ascii_case("connection")
    || name.eq_ignore_ascii_case("content-length")
    || name.eq_ignore_ascii_case("transfer-encoding")
}

/// Appends a decimal `u64`.
fn push_u64(out: &mut LocalBufMut, val: u64) {
  let mut buf = itoa::Buffer::new();
  out.put_slice(buf.format(val).as_bytes());
}

/// Appends a decimal `u16`.
fn push_u16(out: &mut LocalBufMut, val: u16) {
  let mut buf = itoa::Buffer::new();
  out.put_slice(buf.format(val).as_bytes());
}

/// Appends a lower-case hexadecimal `u64`.
fn push_hex(out: &mut LocalBufMut, mut val: u64) {
  let mut buf = [0u8; 16];
  let mut idx = buf.len();
  loop {
    idx -= 1;
    buf[idx] = match (val & 0xF) as u8 {
      digit @ 0..=9 => b'0' + digit,
      digit => b'a' + (digit - 10),
    };
    val >>= 4;
    if val == 0 {
      break;
    }
  }
  out.put_slice(&buf[idx..]);
}
