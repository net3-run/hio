//! TCP socket and stream layer for hio.
//!
//! One flat API is exported at the crate root: the stream and listener entry
//! points, the linear socket builder, and the borrowed and owned split halves.
//! The module layout stays private so the internal split between listener,
//! socket, stream and halves can change without breaking a caller.

#![deny(clippy::disallowed_types)]
#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::undocumented_unsafe_blocks)]

mod error;
mod listener;
mod sock;
mod split;
mod stream;

pub use error::TcpError;
pub use listener::TcpListener;
pub use sock::TcpSock;
pub use split::{OwnedReadHalf, OwnedWriteHalf, ReadHalf, WriteHalf};
pub use stream::{SEND_ZC_THRESHOLD, TcpStream};
