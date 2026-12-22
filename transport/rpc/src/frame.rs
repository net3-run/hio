//! Compact little-endian RPC frame format over bidirectional QUIC streams.

use std::io::ErrorKind;

use hio_quic_core::error::Error as QuicErr;
use hio_quic_plain::PlainStream;
use hio_trait::UdpDriver;

use crate::error::{RpcErr, RpcResult};

/// Wire version byte for RPC frames.
pub const FRAME_VER: u8 = 1;
/// Flag bit indicating an optional `deadline_ms: u64` field follows the fixed header.
const FLAG_DEADLINE: u8 = 0x01;
/// Flag bit indicating an optional `hlc_ms: u64` field follows.
const FLAG_HLC: u8 = 0x02;
/// Fixed header prefix size in bytes (`ver + kind + flags + err_code + service_id + method_id + payload_len`).
const FIXED_HEAD_LEN: usize = 1 + 1 + 1 + 2 + 4 + 4 + 4;
/// Maximum allowed single RPC payload size (16 MiB).
const MAX_PAYLOAD_LEN: usize = 16 * 1024 * 1024;

/// RPC frame message kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsgKind {
  /// Single unary request frame.
  UnaryReq,
  /// Streaming request or response item frame.
  StreamItem,
  /// End-of-stream marker with optional empty payload.
  StreamEnd,
  /// Successful unary response frame.
  RespOk,
  /// Error response frame carrying `err_code` and UTF-8 message bytes.
  RespErr,
  /// Cancellation signal from caller.
  Cancel,
}

impl MsgKind {
  const fn code(self) -> u8 {
    match self {
      Self::UnaryReq => 1,
      Self::StreamItem => 2,
      Self::StreamEnd => 3,
      Self::RespOk => 4,
      Self::RespErr => 5,
      Self::Cancel => 6,
    }
  }

  const fn from_code(code: u8) -> Option<Self> {
    match code {
      1 => Some(Self::UnaryReq),
      2 => Some(Self::StreamItem),
      3 => Some(Self::StreamEnd),
      4 => Some(Self::RespOk),
      5 => Some(Self::RespErr),
      6 => Some(Self::Cancel),
      _ => None,
    }
  }
}

/// Decoded RPC frame carrying optional deadline and HLC metadata slots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RpcFrame {
  /// Message kind.
  pub kind: MsgKind,
  /// Logical service identifier.
  pub service_id: u32,
  /// Logical method identifier inside the service.
  pub method_id: u32,
  /// Status/error code (`0` for success).
  pub err_code: u16,
  /// Optional wall-clock deadline in Unix milliseconds (omitted when no timeout).
  pub deadline_ms: Option<u64>,
  /// Optional HLC physical timestamp slot in milliseconds.
  pub hlc_ms: Option<u64>,
  /// Encoded payload bytes (typically `icode`).
  pub payload: Vec<u8>,
}

impl RpcFrame {
  /// Encodes this frame into a contiguous little-endian wire buffer.
  pub fn encode(&self) -> RpcResult<Vec<u8>> {
    if self.payload.len() > MAX_PAYLOAD_LEN {
      return Err(RpcErr::Codec(Box::from("rpc payload exceeds limit")));
    }
    let mut flags = 0_u8;
    let mut extra = 0_usize;
    if self.deadline_ms.is_some() {
      flags |= FLAG_DEADLINE;
      extra += 8;
    }
    if self.hlc_ms.is_some() {
      flags |= FLAG_HLC;
      extra += 8;
    }
    let mut out = Vec::with_capacity(FIXED_HEAD_LEN + extra + self.payload.len());
    out.push(FRAME_VER);
    out.push(self.kind.code());
    out.push(flags);
    out.extend_from_slice(&self.err_code.to_le_bytes());
    out.extend_from_slice(&self.service_id.to_le_bytes());
    out.extend_from_slice(&self.method_id.to_le_bytes());
    out.extend_from_slice(&(self.payload.len() as u32).to_le_bytes());
    if let Some(d) = self.deadline_ms {
      out.extend_from_slice(&d.to_le_bytes());
    }
    if let Some(h) = self.hlc_ms {
      out.extend_from_slice(&h.to_le_bytes());
    }
    out.extend_from_slice(&self.payload);
    Ok(out)
  }
}

/// Writes one RPC frame onto `stream`.
pub async fn write_frame<D: UdpDriver + 'static>(
  stream: &mut PlainStream<D>,
  frame: &RpcFrame,
  finish: bool,
) -> RpcResult<()> {
  let bytes = frame.encode()?;
  let res = if finish {
    stream.send_and_finish(&bytes).await
  } else {
    stream.send(&bytes).await
  };
  res.map_err(map_quic_err)
}

/// Reads the next RPC frame from `stream`, or returns `Ok(None)` on clean EOF.
pub async fn read_frame<D: UdpDriver + 'static>(
  stream: &mut PlainStream<D>,
) -> RpcResult<Option<RpcFrame>> {
  let first = stream.recv_chunk(1).await.map_err(map_quic_err)?;
  if first.is_empty() {
    return Ok(None);
  }
  let mut head = Vec::with_capacity(FIXED_HEAD_LEN);
  head.push(first[0]);
  let rest = stream
    .recv_exact(FIXED_HEAD_LEN - 1)
    .await
    .map_err(map_quic_err)?;
  head.extend_from_slice(&rest);

  if head[0] != FRAME_VER {
    return Err(RpcErr::Codec(
      format!("unsupported rpc frame version {}", head[0]).into(),
    ));
  }
  let kind = MsgKind::from_code(head[1])
    .ok_or_else(|| RpcErr::Codec(format!("unknown rpc msg kind {}", head[1]).into()))?;
  let flags = head[2];
  let err_code = u16::from_le_bytes([head[3], head[4]]);
  let service_id = u32::from_le_bytes([head[5], head[6], head[7], head[8]]);
  let method_id = u32::from_le_bytes([head[9], head[10], head[11], head[12]]);
  let payload_len = u32::from_le_bytes([head[13], head[14], head[15], head[16]]) as usize;
  if payload_len > MAX_PAYLOAD_LEN {
    return Err(RpcErr::Codec(Box::from("rpc payload exceeds limit")));
  }
  let deadline_ms = if flags & FLAG_DEADLINE != 0 {
    let b = stream.recv_exact(8).await.map_err(map_quic_err)?;
    Some(u64::from_le_bytes([
      b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
    ]))
  } else {
    None
  };
  let hlc_ms = if flags & FLAG_HLC != 0 {
    let b = stream.recv_exact(8).await.map_err(map_quic_err)?;
    Some(u64::from_le_bytes([
      b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
    ]))
  } else {
    None
  };
  let payload = if payload_len > 0 {
    stream.recv_exact(payload_len).await.map_err(map_quic_err)?
  } else {
    Vec::new()
  };

  Ok(Some(RpcFrame {
    kind,
    service_id,
    method_id,
    err_code,
    deadline_ms,
    hlc_ms,
    payload,
  }))
}

fn map_quic_err(err: QuicErr) -> RpcErr {
  match err {
    QuicErr::Draining => RpcErr::Draining,
    QuicErr::Closed => RpcErr::Closed,
    QuicErr::StreamReset(_) | QuicErr::StreamStop(_) => RpcErr::Canceled,
    QuicErr::Io(io) if io.kind() == ErrorKind::TimedOut => RpcErr::Timeout,
    other => RpcErr::Transport(other.to_string().into()),
  }
}
