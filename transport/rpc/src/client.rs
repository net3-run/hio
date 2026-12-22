//! Per-core `!Send` RPC client supporting unary, streaming, timeout, cancel, and drain detection.

use std::{io::ErrorKind, time::Duration};

use hio_exec::timeout;
use hio_quic_core::error::Error as QuicErr;
use hio_quic_plain::{PlainConn, PlainStream};
use hio_trait::UdpDriver;

use crate::{
  codec::{decode_msg, encode_msg},
  error::{RpcErr, RpcResult},
  frame::{MsgKind, RpcFrame, read_frame, write_frame},
};

/// Client bound to one [`PlainConn`] supporting all 4 gRPC-style call patterns.
pub struct RpcClient<D: UdpDriver> {
  conn: PlainConn<D>,
}

impl<D: UdpDriver> Clone for RpcClient<D> {
  fn clone(&self) -> Self {
    Self {
      conn: self.conn.clone(),
    }
  }
}

impl<D: UdpDriver + 'static> RpcClient<D> {
  /// Wraps an established plaintext QUIC connection.
  pub fn new(conn: PlainConn<D>) -> Self {
    Self { conn }
  }

  /// Returns `true` when the remote server generation has entered hot-restart drain.
  pub fn is_peer_draining(&self) -> bool {
    self.conn.is_peer_draining()
  }

  /// Executes a unary RPC call encoded with `icode`, with optional explicit timeout.
  pub async fn unary<Req: icode::Encode, Resp: for<'a> icode::Decode<'a>>(
    &self,
    service_id: u32,
    method_id: u32,
    req: &Req,
    deadline: Option<Duration>,
  ) -> RpcResult<Resp> {
    let payload = encode_msg(req)?;
    let mut stream = self.open_stream()?;
    let frame = RpcFrame {
      kind: MsgKind::UnaryReq,
      service_id,
      method_id,
      err_code: 0,
      deadline_ms: deadline.map(|d| d.as_millis() as u64),
      hlc_ms: None,
      payload,
    };
    let fut = async {
      write_frame(&mut stream, &frame, true).await?;
      let resp = read_frame(&mut stream).await?.ok_or(RpcErr::Closed)?;
      match resp.kind {
        MsgKind::RespOk => decode_msg(&resp.payload),
        MsgKind::RespErr => Err(RpcErr::Status {
          code: resp.err_code,
          msg: String::from_utf8_lossy(&resp.payload).into_owned().into(),
        }),
        MsgKind::Cancel => Err(RpcErr::Canceled),
        _ => Err(RpcErr::Codec(Box::from("unexpected unary response kind"))),
      }
    };
    match deadline {
      Some(dur) => timeout(dur, fut).await.map_err(|_| RpcErr::Timeout)?,
      None => fut.await,
    }
  }

  /// Opens a raw bidirectional stream for server-streaming, client-streaming, or bidi-streaming calls.
  pub fn open_stream(&self) -> RpcResult<PlainStream<D>> {
    self.conn.open_bidi().map_err(|e| match e {
      QuicErr::Draining => RpcErr::Draining,
      QuicErr::Closed => RpcErr::Closed,
      QuicErr::StreamReset(_) | QuicErr::StreamStop(_) => RpcErr::Canceled,
      QuicErr::Io(io) if io.kind() == ErrorKind::TimedOut => RpcErr::Timeout,
      other => RpcErr::Transport(other.to_string().into()),
    })
  }

  /// Sends a cancellation frame on `stream`.
  pub async fn cancel(
    &self,
    stream: &mut PlainStream<D>,
    service_id: u32,
    method_id: u32,
  ) -> RpcResult<()> {
    write_frame(
      stream,
      &RpcFrame {
        kind: MsgKind::Cancel,
        service_id,
        method_id,
        err_code: 0,
        deadline_ms: None,
        hlc_ms: None,
        payload: Vec::new(),
      },
      true,
    )
    .await
  }
}
