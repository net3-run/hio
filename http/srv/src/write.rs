//! Response head encoding and body writing.

use core::future::pending;

use hio_buf::{IoPair, LocalBuf, LocalBufMut, WriteRentExt};
use hio_http_base::grammar::{has_bad_field_ctl, is_hop_field, is_token};
use hio_trait::{AsyncWriteRent, AsyncWriteRentVec};
use itoa::Buffer;

use crate::{
  body::{StreamBody, buffer_until_release},
  error::{Result, SrvError},
  http::{HeaderLi, StatusCode, Version, clamp_status, drop_invalid_field},
  response::{Body, Response},
};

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
pub(crate) async fn write_response<S: AsyncWriteRentVec>(
  io: &mut S,
  resp: Response,
  meta: RespMeta,
) -> Result<bool> {
  let (status, header_li, body) = resp.into_head_body();
  let status = clamp_status(status);
  let stream = matches!(&body, Body::Stream(_));
  let force_close = stream && meta.version == Version::Http10;
  let keep = meta.req_keep_alive && meta.keep_alive && !force_close;

  match body {
    Body::Empty => {
      let bodyless = meta.is_head || status.is_bodyless();
      let head = encode_head(
        status,
        &header_li,
        Some(0),
        meta,
        Framing {
          bodyless,
          keep,
          chunked: false,
        },
      )?;
      let (res, _) = io.write_all(head).await;
      res.map_err(SrvError::Io)?;
      Ok(keep)
    }
    Body::Buf(buf) => {
      let bodyless = meta.is_head || status.is_bodyless();
      let head = encode_head(
        status,
        &header_li,
        Some(buf.len() as u64),
        meta,
        Framing {
          bodyless,
          keep,
          chunked: false,
        },
      )?;
      if bodyless {
        let (res, _) = io.write_all(head).await;
        res.map_err(SrvError::Io)?;
        return Ok(keep);
      }
      // One scattered write carries the head and the buffered body together.
      let (res, ..) = io.write_vec_all(IoPair::new(head, buf)).await;
      res.map_err(SrvError::Io)?;
      Ok(keep)
    }
    Body::Stream(body) => {
      if body.deferred {
        return write_deferred_stream(io, status, header_li, body, meta).await;
      }
      let bodyless = meta.is_head || status.is_bodyless();
      let chunked = meta.version == Version::Http11 && !bodyless;
      let head = encode_head(
        status,
        &header_li,
        None,
        meta,
        Framing {
          bodyless,
          keep,
          chunked,
        },
      )?;
      let (res, _) = io.write_all(head).await;
      res.map_err(SrvError::Io)?;
      if bodyless {
        return Ok(keep);
      }
      let StreamBody { mut rx, .. } = body;
      while let Some(data) = rx.recv().await {
        write_data(io, data, chunked).await?;
      }
      finish_stream(io, chunked).await?;
      Ok(keep)
    }
  }
}

/// Writes a deferred stream: the head is encoded only after `ChunkTx::write_head`
/// or the last sender dropped, so late headers and status changes reach the
/// wire.
async fn write_deferred_stream<S: AsyncWriteRentVec>(
  io: &mut S,
  mut status: StatusCode,
  mut header_li: HeaderLi,
  body: StreamBody,
  meta: RespMeta,
) -> Result<bool> {
  let StreamBody {
    mut rx,
    head: deferred,
    ..
  } = body;
  // Chunks sent before the release are buffered by the shared helper. An HTTP/1
  // response has no stream to cancel, so its abort signal never resolves.
  let mut pending_li: Vec<LocalBuf> = Vec::new();
  let _ = buffer_until_release(&deferred, &mut rx, &mut pending_li, async || {
    pending::<()>().await;
  })
  .await;

  deferred.apply(&mut status, &mut header_li);
  let status = clamp_status(status);
  let bodyless = meta.is_head || status.is_bodyless();
  let chunked = meta.version == Version::Http11 && !bodyless;
  let keep = meta.req_keep_alive && meta.keep_alive && meta.version == Version::Http11;
  let head = encode_head(
    status,
    &header_li,
    None,
    meta,
    Framing {
      bodyless,
      keep,
      chunked,
    },
  )?;
  let (res, _) = io.write_all(head).await;
  res.map_err(SrvError::Io)?;
  if bodyless {
    return Ok(keep);
  }
  for data in pending_li.drain(..) {
    write_data(io, data, chunked).await?;
  }
  while let Some(data) = rx.recv().await {
    write_data(io, data, chunked).await?;
  }
  finish_stream(io, chunked).await?;
  Ok(keep)
}

/// Writes one chunk in the transport framing.
async fn write_data<S: AsyncWriteRentVec>(io: &mut S, data: LocalBuf, chunked: bool) -> Result<()> {
  // An empty chunk is not a chunk. Encoding it would emit the terminating
  // `0\r\n\r\n` and end the response before the handler finished.
  if data.is_empty() {
    return Ok(());
  }
  if !chunked {
    let (res, _) = io.write_all(data).await;
    return res.map_err(SrvError::Io);
  }
  let mut prefix = LocalBufMut::with_cap(18);
  push_hex(&mut prefix, data.len() as u64);
  prefix.put_slice(b"\r\n");
  // One scattered write carries the size line, payload and trailing CRLF, so a
  // chunk costs one submission instead of three.
  let (res, ..) = io
    .write_vec_all([prefix.freeze(), data, LocalBuf::from_static(b"\r\n")])
    .await;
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
  body_len: Option<u64>,
  meta: RespMeta,
  framing: Framing,
) -> Result<LocalBuf> {
  let cap = 256
    + header_li
      .iter()
      .map(|(name, val)| name.len() + val.len() + 4)
      .sum::<usize>();
  let mut out = LocalBufMut::with_cap(cap);
  out.put_slice(if meta.version == Version::Http10 {
    b"HTTP/1.0 "
  } else {
    b"HTTP/1.1 "
  });
  push_int(&mut out, status.as_u16());
  out.put_u8(b' ');
  out.put_slice(status.reason().as_bytes());
  out.put_slice(b"\r\n");
  for (name, val) in header_li {
    let name = name.as_ref();
    let val = val.as_ref();
    if is_framing_header(name) {
      continue;
    }
    if !is_token(name.as_bytes()) || has_bad_field_ctl(val.as_bytes()) {
      drop_invalid_field(name);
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
      && let Some(len) = body_len
    {
      out.put_slice(b"Content-Length: ");
      push_int(&mut out, len);
      out.put_slice(b"\r\n");
    }
  } else if framing.chunked {
    out.put_slice(b"Transfer-Encoding: chunked\r\n");
  } else if let Some(len) = body_len {
    out.put_slice(b"Content-Length: ");
    push_int(&mut out, len);
    out.put_slice(b"\r\n");
  }
  out.put_slice(b"\r\n");
  Ok(out.freeze())
}

/// Whether the server owns a framing field and must not copy a user value.
fn is_framing_header(name: &str) -> bool {
  name.eq_ignore_ascii_case("content-length") || is_hop_field(name.as_bytes())
}

/// Appends a decimal integer.
fn push_int<T: itoa::Integer>(out: &mut LocalBufMut, val: T) {
  let mut buf = Buffer::new();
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

#[cfg(test)]
#[path = "../tests/unit/write_field.rs"]
mod tests;
