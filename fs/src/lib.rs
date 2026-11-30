//! Asynchronous file-system layer for hio.
//!
//! One open handle, one positional transfer pair and one set of free operations
//! cover what a storage engine asks of a disk: read and write at an offset,
//! three durability levels, space reservation, cache hints, directory creation,
//! rename and listing. The layer names no operating system anywhere, so the same
//! call drives a mock, a kqueue backend and an io_uring backend.
//!
//! - [`OpenOpt`] binds the options of one open to its driver and returns a
//!   [`File`] directly; [`File`] implements the positional rental traits, so a
//!   generic helper accepts it without naming the driver.
//! - [`DirectBufWriter`] turns arbitrary small slices into whole sectors for a
//!   file opened with unbuffered transfers, while [`FileBufReader`] and
//!   [`FileBufWriter`] borrow one pooled block at a time instead of owning a
//!   private buffer.
//! - [`send_file`] joins a file and a socket only when both belong to the same
//!   driver, and [`send_file_fallback`] copies through a buffer pool for a
//!   backend without a kernel send-file call.
//!
//! Every path parameter keeps its own lifetime, so a path built in a short-lived
//! local can be handed to any operation without extending a driver borrow.
//!
//! On a bare-metal target the crate compiles under `#![no_std]` with `alloc`:
//! every path argument goes through [`PathArg`], which accepts the portable
//! path views there and any `AsRef<Path>` in the hosted build, which also adds
//! the `ext` and `watch` helpers.

#![cfg_attr(not(feature = "std"), no_std)]
#![deny(clippy::disallowed_types)]
#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::undocumented_unsafe_blocks)]

extern crate alloc;

mod buf_io;
mod error;
#[cfg(all(feature = "ext", feature = "std"))]
pub mod ext;
mod file;
mod op;
mod opt;
mod sched;
mod send_file;
#[cfg(all(feature = "watch", feature = "std"))]
pub mod watch;

pub use buf_io::{DirectBufWriter, FileBufReader, FileBufWriter, FlushMode};
pub use error::{FsError, Result};
pub use file::File;
pub use op::{
  PathArg, create_dir, create_dir_all, list_file_li, metadata, read, read_dir, remove_dir,
  remove_file, rename, sync_dir, write, write_owned,
};
pub use opt::OpenOpt;
pub use sched::{DEFAULT_MAX_INFLIGHT_COST, IoPermit, IoPermitFut, IoSched};
pub use send_file::{send_file, send_file_fallback};
