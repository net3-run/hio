//! Static failure messages shared by every backend.
//!
//! [`IoError`](crate::IoError) carries only a kind and an optional OS code, so
//! these texts are source-level documentation at the construction site rather
//! than payload. Keeping one copy per message stops the same sentence from
//! drifting between the POSIX, Linux, Windows and mock backends.

/// A handle was reached through a driver that did not open it.
pub const TXT_FOREIGN_FILE: &str = "file belongs to another driver";

/// A file operation was attempted on an already closed handle.
pub const TXT_FILE_CLOSED: &str = "file already closed";

/// An open requested neither read nor write access.
pub const TXT_NO_ACCESS: &str = "open options grant no access";

/// A datagram send asked for a zero segment size.
pub const TXT_SEG_ZERO: &str = "segment size must be non-zero";

/// A datagram receive offered no writable capacity.
pub const TXT_UDP_EMPTY_CAP: &str = "datagram receive buffer capacity must be non-zero";

/// A batched send named no destination for its packets.
pub const TXT_BATCH_ADDR: &str =
  "a batched send needs one destination per packet or one broadcast address";

/// A buffer pool was built with a zero capacity or zero buffer length.
pub const TXT_POOL_CFG: &str = "buffer pool capacity and length must be non-zero";

/// A socket was reached through a driver that did not open it.
pub const TXT_FOREIGN_SOCK: &str = "socket does not belong to this driver";

/// A buffer pool ran out of rented buffers.
pub const TXT_POOL_EMPTY: &str = "buffer pool is exhausted";

/// A socket option value does not fit the kernel's integer type.
pub const TXT_OPT_RANGE: &str = "socket option value out of range";

/// A socket address names a family the backend does not encode.
pub const TXT_FAMILY: &str = "unsupported socket address family";

/// A coalesced send exceeds the per-call segment capacity.
pub const TXT_BATCH_CAP: &str = "coalesced segment count exceeds the per-call batch cap";
