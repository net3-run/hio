//! Per-core `!Send` multiplexed RPC over [`hio_quic_plain`] and [`icode`].
//!
//! Replaces gRPC/HTTP2/Protobuf on trusted datacenter networks with compact
//! little-endian frame headers, deterministic `icode` payloads, and one QUIC
//! bidirectional stream per RPC invocation (zero head-of-line blocking).

mod client;
mod codec;
mod error;
mod frame;
mod server;

pub use client::RpcClient;
pub use codec::{decode_msg, encode_msg};
pub use error::{RpcErr, RpcResult};
pub use frame::{FRAME_VER, MsgKind, RpcFrame, read_frame, write_frame};
pub use server::{RpcHandler, RpcServer, send_err};
