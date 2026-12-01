//! Thread-local HTTP client layer for hio.
//!
//! `hio_req` keeps every structure on the core that uses it: the connection
//! pool is an `Rc<RefCell<..>>`, HTTP/2 multiplexing is one reader and one
//! writer task per connection, and the middleware stack monomorphizes from
//! Rust 2024 [`AsyncFn`](https://doc.rust-lang.org/std/ops/trait.AsyncFn.html)
//! bounds. The higher layer adds URL parsing, HTTP/1.1 and HTTP/2 framing, HPACK,
//! DNS, TLS with ALPN dispatch, zero-copy file upload and optional `sonic-rs`
//! JSON.

#![deny(clippy::disallowed_types)]
#![deny(clippy::absolute_paths)]
#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::undocumented_unsafe_blocks)]

/// Bytes a `LocalBuf` keeps inline before it spills to the heap.
///
/// Mirrors the private `INLINE_CAP` of `hio_buf`; a change there must be
/// mirrored here. Both users size a whole frame and a short header string
/// against it.
const INLINE_BUF_CAP: usize = 23;

mod auth;
mod client;
mod error;
mod h1;
mod h2;
mod hpack;
pub mod mid;
mod pool;
mod reclaim;

pub use auth::{HOST_INLINE_MAX, Scheme, SmolAuth, parse_url};
pub use client::{
  AlpnPolicy, Body, Client, ClientBuilder, DefaultRequestBuilder, DefaultResponse, HeaderPair,
  Method, ReqDriver, ReqTcp, Request, RequestBuilder, Response, StatusCode, clear_default_client,
  delete, get, head, install_default_client, options, patch, post, put, request,
};
pub use error::{ReqError, Result};
pub use h1::{BodyMode, H1Cfg, H1Conn, Head, HeaderRef, Version};
// Byte-level framing and HPACK primitives: the client itself never names them
// from outside their modules, and only the crate's conformance tests and a
// caller that implements a compatible codec need them, so they stay out of the
// documented surface.
#[doc(hidden)]
pub use h1::{
  HeaderSpan, Span, encode_request, find_byte, find_colon, find_lf, has_bad_ctl, has_bad_field_ctl,
  is_tchar, is_token, request_head, write_head, write_request,
};
pub use h2::{CODE_CANCEL, H2Conn, H2Field, H2Head, H2Io, H2Stream, PREFACE};
#[doc(hidden)]
pub use hpack::{
  DynTable, HpackField, MAX_DYNAMIC_TABLE_SIZE, STATIC_TABLE, huffman_decode, huffman_encode,
  huffman_len, static_entry, static_index, static_match,
};
pub use hpack::{HpackDecoder, HpackEncoder, huffman_encode_into};
pub use pool::{ConnPool, PoolCfg, PoolReclaim, PooledConn};
