//! UDP socket and batch datagram layer for hio.
//!
//! One flat API is exported at the crate root: the bound socket, the connected
//! wrapper, the two batch containers and the shared failure type. The module
//! layout stays private so the internal split between socket, batch and error
//! can change without breaking a caller.
//!
//! The layer adds no transport policy of its own. It binds, tunes, receives and
//! sends over whatever [`hio_trait::UdpDriver`] the core runs on, and keeps the
//! two speeds a datagram stack needs: an asynchronous path that parks the task,
//! and a non-blocking path that issues one system call and reports an empty
//! socket instead of waiting. Coalesced sends and batched receives are driven
//! through [`UdpSendBatch`] and [`UdpRecvBatch`], which recycle the core buffer
//! pool at the 2 KB class that holds one Ethernet frame plus its headers.

#![deny(clippy::disallowed_types)]
#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::undocumented_unsafe_blocks)]

mod batch;
mod error;
mod sock;

pub use batch::{BATCH_CAP, UdpRecvBatch, UdpSendBatch};
pub use error::{Result, UdpError};
pub use sock::{ConnectedUdp, UdpSock};
