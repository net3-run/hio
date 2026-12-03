//! Managed receive-buffer pool aliases and size-class selection.

#[cfg(feature = "tcp")]
use hio_buf::SizeClass;
use hio_buf::{ManagedBuf, ManagedBufPool};

/// Handle to one managed buffer pool owned by a loop.
pub type WinBufPool = ManagedBufPool;

/// Buffer borrowed from a [`WinBufPool`] and returned on drop.
pub type WinManagedBuf = ManagedBuf;

/// Smallest pool class that holds a receive hinted at `hint` bytes.
///
/// `FIONREAD` reports the exact readable byte count of the socket, so a managed
/// receive borrows the smallest block that covers it instead of a fixed
/// per-connection buffer.
#[cfg(feature = "tcp")]
pub(crate) const fn class_for_hint(hint: u32) -> SizeClass {
  if hint <= SizeClass::K1.block_size() as u32 {
    SizeClass::K1
  } else if hint <= SizeClass::K2.block_size() as u32 {
    SizeClass::K2
  } else if hint <= SizeClass::K4.block_size() as u32 {
    SizeClass::K4
  } else if hint <= SizeClass::K16.block_size() as u32 {
    SizeClass::K16
  } else {
    SizeClass::K64
  }
}
