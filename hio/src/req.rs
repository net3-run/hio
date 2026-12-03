//! Thread-local HTTP client bound to the active platform driver.

pub use hio_req::{
  AlpnPolicy, ConnPool, DefaultRequestBuilder, DefaultResponse, HOST_INLINE_MAX, HeaderPair,
  Method, PoolCfg, PoolReclaim, PooledConn, ReqDriver, ReqError, ReqTcp, Result, Scheme, SmolAuth,
  StatusCode, clear_default_client, delete, get, head, install_default_client, mid, parse_url,
  post, put, request,
};

use crate::rt::PlatDriver;

/// Platform-specialized request body.
pub type Body = hio_req::Body<PlatDriver>;

/// Platform-specialized request client.
pub type Client = hio_req::Client<PlatDriver>;

/// Platform-specialized request client builder.
pub type ClientBuilder = hio_req::ClientBuilder<PlatDriver>;

/// Platform-specialized request.
pub type Request = hio_req::Request<PlatDriver>;

/// Platform-specialized request builder.
pub type RequestBuilder<'a> = hio_req::RequestBuilder<'a, PlatDriver>;

/// Platform-specialized response.
pub type Response = hio_req::Response<PlatDriver>;
