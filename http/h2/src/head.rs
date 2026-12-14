//! Header-block continuation assembly shared by the client and the server.

use hio_buf::{LocalBuf, LocalBufMut};

use crate::frame::{FRAME_HEAD_LEN, MAX_HEADER_BLOCK};

/// Largest number of empty fragments one header block may spend.
///
/// RFC 9113 lets a sender split a header block across frames of any size, so a
/// fragment count says nothing about a well-behaved peer. Only zero-length
/// fragments can spin without consuming the byte budget, and each costs a
/// nine-byte frame head on the wire, so the wire budget bounds them.
pub(crate) const MAX_EMPTY_FRAG: usize = (MAX_HEADER_BLOCK / FRAME_HEAD_LEN) + 4;

/// Why one continuation payload was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HeadFragErr {
  /// The block spent its whole budget of zero-length fragments.
  Empty,
  /// Appending the payload would exceed the header-block byte limit.
  Block,
}

/// Header block that waits for its `CONTINUATION` frames.
pub(crate) struct PendingHead {
  /// Stream the block belongs to.
  pub(crate) id: u32,
  /// Whether the `HEADERS` frame carried `END_STREAM`.
  pub(crate) end_stream: bool,
  /// Zero-length fragments accepted so far, counting an empty `HEADERS` frame.
  empty_frag_cnt: usize,
  /// Bytes assembled so far; every fragment appends in place.
  block: LocalBufMut,
}

impl PendingHead {
  /// Starts assembly from the first `HEADERS` fragment.
  pub(crate) fn new(id: u32, end_stream: bool, block: LocalBuf) -> Self {
    let mut buf = LocalBufMut::with_shared_cap(block.len());
    buf.put_slice(block.as_slice());
    Self {
      id,
      end_stream,
      empty_frag_cnt: usize::from(block.is_empty()),
      block: buf,
    }
  }

  /// Appends one `CONTINUATION` payload.
  ///
  /// # Errors
  ///
  /// Returns [`HeadFragErr::Empty`] once zero-length fragments exceed the wire
  /// budget and [`HeadFragErr::Block`] when the block would pass its byte cap.
  pub(crate) fn push(&mut self, payload: &[u8]) -> Result<(), HeadFragErr> {
    if payload.is_empty() && self.empty_frag_cnt >= MAX_EMPTY_FRAG {
      return Err(HeadFragErr::Empty);
    }
    if self.block.len() + payload.len() > MAX_HEADER_BLOCK {
      return Err(HeadFragErr::Block);
    }
    self.block.put_slice(payload);
    if payload.is_empty() {
      self.empty_frag_cnt += 1;
    }
    Ok(())
  }

  /// Consumes the assembly into the completed block.
  pub(crate) fn finish(self) -> (u32, bool, LocalBuf) {
    (self.id, self.end_stream, self.block.freeze())
  }
}
