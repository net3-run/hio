//! Shared network socket base for hio.
//!
//! The crate compiles under `#![no_std]` with `alloc`: address parsing,
//! buffer pools and the linear socket handle name no standard-library type.
//! The `std` feature, on by default, only adds the conversions between
//! [`NetError`] and the standard IO error.

#![cfg_attr(not(feature = "std"), no_std)]
#![deny(clippy::disallowed_types)]
#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::undocumented_unsafe_blocks)]

extern crate alloc;

mod addr;
mod error;
mod pool;
mod serve;
mod sock;
mod split;

pub use addr::{SingleAddrIter, ToSockAddr};
pub use error::{NetError, Result};
pub use pool::{DEFAULT_DRIVER_BUF_CAP, DEFAULT_DRIVER_BUF_LEN, NetBufPool, NetBufPoolCfg};
pub use serve::{Acceptor, DEFAULT_BACKLOG, serve, serve_concurrent, serve_with};
pub use sock::{NetCore, OwnedSock, SockOpt, Unbound};
pub use split::{BorrowedHalf, OwnedHalf, ReuniteError, Reunited, SockDropGuard, SplitMismatch};
