//! TCP socket, listener and stream layer bound to the active platform driver.

pub use hio_net::DEFAULT_BACKLOG;
pub use hio_tcp::{SEND_ZC_THRESHOLD, TcpError};

use crate::rt::PlatDriver;

/// Platform-specialized linear TCP socket.
pub type TcpSock = hio_tcp::TcpSock<PlatDriver>;

/// Platform-specialized TCP listener.
pub type TcpListener = hio_tcp::TcpListener<PlatDriver>;

/// Platform-specialized TCP stream.
pub type TcpStream = hio_tcp::TcpStream<PlatDriver>;

/// Platform-specialized owning read half of a [`TcpStream`].
pub type OwnedReadHalf = hio_tcp::OwnedReadHalf<PlatDriver>;

/// Platform-specialized owning write half of a [`TcpStream`].
pub type OwnedWriteHalf = hio_tcp::OwnedWriteHalf<PlatDriver>;

/// Borrowed read half of a [`TcpStream`].
pub type ReadHalf<'a> = hio_tcp::ReadHalf<'a, PlatDriver>;

/// Borrowed write half of a [`TcpStream`].
pub type WriteHalf<'a> = hio_tcp::WriteHalf<'a, PlatDriver>;

/// Error returning the two halves of different streams on a failed reunite.
pub type ReuniteError = hio_net::ReuniteError<OwnedReadHalf, OwnedWriteHalf>;
