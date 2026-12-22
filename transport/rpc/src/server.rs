//! Per-core `!Send` RPC server dispatching each QUIC bidi stream independently.

use std::{future::Future, rc::Rc};

use hio_exec::spawn_local;
use hio_quic_core::error::Error as QuicErr;
use hio_quic_plain::{EndpointCaps, EndpointStats, PlainEndpoint, PlainStream};
use hio_trait::UdpDriver;

use crate::{
  error::{RpcErr, RpcResult},
  frame::{MsgKind, RpcFrame, read_frame, write_frame},
};

/// Application handler invoked per incoming RPC stream.
pub trait RpcHandler<D: UdpDriver + 'static> {
  /// Handles one RPC call (unary or streaming) over `stream`.
  fn handle(&self, first: RpcFrame, stream: PlainStream<D>) -> impl Future<Output = RpcResult<()>>;
}

/// Per-core `!Send` RPC server bound to a [`PlainEndpoint`].
pub struct RpcServer<D: UdpDriver> {
  endpoint: Rc<PlainEndpoint<D>>,
}

impl<D: UdpDriver + 'static> RpcServer<D> {
  /// Wraps a bound plaintext QUIC endpoint.
  pub fn new(endpoint: PlainEndpoint<D>) -> Self {
    Self {
      endpoint: Rc::new(endpoint),
    }
  }

  /// Signals graceful hot-restart draining: stops accepting new connections while in-flight RPCs finish.
  pub fn begin_drain(&self) {
    self.endpoint.begin_drain();
  }

  /// Returns `true` when this server is draining.
  pub fn is_draining(&self) -> bool {
    self.endpoint.is_draining()
  }

  /// Returns the probed batch/GSO/GRO capabilities of the underlying endpoint.
  pub fn caps(&self) -> EndpointCaps {
    self.endpoint.caps()
  }

  /// Returns cumulative batch/offload/pool telemetry of the underlying endpoint.
  pub fn stats(&self) -> EndpointStats {
    self.endpoint.stats()
  }

  /// Runs the accept loop until draining or endpoint closure.
  pub async fn serve<H: RpcHandler<D> + Clone + 'static>(&self, handler: H) -> RpcResult<()> {
    loop {
      let conn = match self.endpoint.accept().await {
        Ok(c) => c,
        Err(QuicErr::Draining) => return Ok(()),
        Err(e) => return Err(RpcErr::Transport(e.to_string().into())),
      };
      let h = handler.clone();
      spawn_local(async move {
        while let Ok(mut stream) = conn.accept_bidi().await {
          let h_inner = h.clone();
          spawn_local(async move {
            let Ok(Some(first)) = read_frame(&mut stream).await else {
              return;
            };
            if first.kind == MsgKind::Cancel {
              return;
            }
            let _ = h_inner.handle(first, stream).await;
          });
        }
      });
    }
  }
}

/// Convenience helper sending an error response frame and closing the stream.
pub async fn send_err<D: UdpDriver + 'static>(
  stream: &mut PlainStream<D>,
  service_id: u32,
  method_id: u32,
  code: u16,
  msg: &str,
) -> RpcResult<()> {
  write_frame(
    stream,
    &RpcFrame {
      kind: MsgKind::RespErr,
      service_id,
      method_id,
      err_code: code,
      deadline_ms: None,
      hlc_ms: None,
      payload: msg.as_bytes().to_vec(),
    },
    true,
  )
  .await
}
