//! Thread-per-core HTTP/1.1 server for hio.
//!
//! The crate provides a zero-copy request parser, a generic monomorphized
//! router with middleware layers, buffered and streaming responses, optional
//! server-side TLS and graceful shutdown through [`hio_signal::ShutdownFlag`]
//! and [`hio_ctrl_c`].
//!
//! ```no_run
//! use hio_api_srv::{Response, Router, Server};
//!
//! async fn run() -> hio::IoResult<()> {
//!   let app = Router::new()
//!     .get("/health", || async { Response::ok("ok") });
//!   Server::bind("0.0.0.0:8080")?.serve(app).await
//! }
//! ```
//!
//! The router, its handlers and every layer are concrete types: the request
//! path contains no `dyn` object and no boxed future.

mod body;
mod ctx;
mod error;
pub mod h1;
mod http;
mod layer;
mod response;
mod router;
mod server;
mod write;

pub use self::{
  body::{ChunkSendErr, ChunkTx, StreamBody, StreamClosed},
  ctx::{AttrValue, Ctx, PeerAddr},
  error::{Result, SrvError},
  h1::{BodyMode, H1Cfg, H1Conn, RequestHead},
  http::{Method, StatusCode, Version},
  layer::{Layer, Service, ServiceFn},
  response::{Body, IntoResponse, Response},
  router::{Handler, Merge, MethodFilter, Nest, NoRoute, RouteNode, Router},
  server::{
    DEFAULT_DRAIN_TIMEOUT, DEFAULT_MAX_BODY_LEN, DEFAULT_MAX_HEAD_LEN, DEFAULT_MAX_HEADER_CNT,
    Server, SrvCfg,
  },
};
