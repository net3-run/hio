//! Frame layout, encoding helpers and the read-ahead frame reader.

use core::{mem, ops::Range};

use hio_buf::{IoBufMutExt, LocalBuf, LocalBufMut};
use hio_trait::{AsyncReadRent, ErrorKind, IoError, IoResult};

use super::{
  FLAG_PADDED, FRAME_DATA, FRAME_HEAD_LEN, FRAME_SETTING, MAX_FRAME_SIZE, MAX_STREAM_ID, MIN_READ,
  READ_AHEAD,
};
use crate::INLINE_BUF_CAP;

/// One decoded frame.
pub(super) struct Frame {
  /// Frame type.
  pub(super) kind: u8,
  /// Frame flag.
  pub(super) flag: u8,
  /// Stream identifier.
  pub(super) id: u32,
  /// Payload bytes.
  pub(super) payload: LocalBuf,
}

/// Range of the payload bytes that remain after padding and a priority block.
pub(super) fn body_range(frame: &Frame) -> Option<Range<usize>> {
  let len = frame.payload.len();
  let mut start = 0usize;
  let mut end = len;
  if frame.flag & FLAG_PADDED != 0 {
    let pad = usize::from(*frame.payload.first()?);
    if pad > len - 1 {
      return None;
    }
    start = 1;
    end = len - pad;
  }
  Some(start..end)
}

/// Reads one big-endian 32-bit value from the first four bytes.
#[inline]
pub(super) fn read_u32(raw: &[u8]) -> u32 {
  u32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]])
}

/// Builds the nine-byte frame header.
fn frame_head(len: usize, kind: u8, flag: u8, id: u32) -> [u8; FRAME_HEAD_LEN] {
  let mut out = [0u8; FRAME_HEAD_LEN];
  out[0] = (len >> 16) as u8;
  out[1] = (len >> 8) as u8;
  out[2] = len as u8;
  out[3] = kind;
  out[4] = flag;
  out[5..].copy_from_slice(&(id & MAX_STREAM_ID).to_be_bytes());
  out
}

/// Appends the nine-byte frame header.
fn put_frame_head(dst: &mut LocalBufMut, len: usize, kind: u8, flag: u8, id: u32) {
  dst.put_slice(&frame_head(len, kind, flag, id));
}

/// Builds one complete frame, staying on the stack when it fits inline.
pub(super) fn frame_buf(kind: u8, flag: u8, id: u32, payload: &[u8]) -> LocalBuf {
  let total = FRAME_HEAD_LEN + payload.len();
  if total <= INLINE_BUF_CAP {
    let mut arr = [0u8; INLINE_BUF_CAP];
    arr[..FRAME_HEAD_LEN].copy_from_slice(&frame_head(payload.len(), kind, flag, id));
    arr[FRAME_HEAD_LEN..total].copy_from_slice(payload);
    return LocalBuf::copy_from_slice(&arr[..total]);
  }
  let mut dst = LocalBufMut::with_shared_cap(total);
  put_frame_head(&mut dst, payload.len(), kind, flag, id);
  dst.put_slice(payload);
  dst.freeze()
}

/// Builds a frame header whose payload is queued separately and never copied.
pub(super) fn head_buf(len: usize, kind: u8, flag: u8, id: u32) -> LocalBuf {
  LocalBuf::copy_from_slice(&frame_head(len, kind, flag, id))
}

/// Builds a `DATA` frame head; the payload is queued separately and never copied.
pub(super) fn data_head(len: usize, flag: u8, id: u32) -> LocalBuf {
  head_buf(len, FRAME_DATA, flag, id)
}

/// Builds the `GOAWAY` payload for `last_id` and `code`.
pub(super) fn goaway_payload(last_id: u32, code: u32) -> [u8; 8] {
  let mut out = [0u8; 8];
  out[..4].copy_from_slice(&(last_id & MAX_STREAM_ID).to_be_bytes());
  out[4..].copy_from_slice(&code.to_be_bytes());
  out
}

/// Builds one `SETTINGS` frame from `pair_li`.
pub(super) fn setting_frame(pair_li: &[(u16, u32)]) -> LocalBuf {
  let mut dst = LocalBufMut::with_shared_cap(FRAME_HEAD_LEN + pair_li.len() * 6);
  put_frame_head(&mut dst, pair_li.len() * 6, FRAME_SETTING, 0, 0);
  for &(key, val) in pair_li {
    dst.put_slice(&key.to_be_bytes());
    dst.put_slice(&val.to_be_bytes());
  }
  dst.freeze()
}

/// Read-ahead window shared by every frame the reader pumps.
///
/// One transport read fills spare capacity, and each complete frame becomes a
/// zero-copy [`LocalBuf`] slice of that window, so small frames cost no read syscall
/// and no allocation of their own.
pub(super) struct FrameReader {
  /// Unparsed bytes at the front of the visible prefix plus spare capacity.
  buf: LocalBufMut,
}

impl FrameReader {
  /// Creates an empty window that allocates on the first read.
  pub(super) fn new() -> Self {
    Self {
      buf: LocalBufMut::new(),
    }
  }
}

/// Reads one frame, returning `None` on a clean end of input.
pub(super) async fn read_frame<R: AsyncReadRent>(
  rx: &mut R,
  fr: &mut FrameReader,
) -> IoResult<Option<Frame>> {
  loop {
    if fr.buf.len() >= FRAME_HEAD_LEN {
      let mut head = [0u8; FRAME_HEAD_LEN];
      head.copy_from_slice(&fr.buf.as_slice()[..FRAME_HEAD_LEN]);
      let len = (usize::from(head[0]) << 16) | (usize::from(head[1]) << 8) | usize::from(head[2]);
      if len > MAX_FRAME_SIZE {
        return Err(IoError::new(ErrorKind::InvalidData));
      }
      let total = FRAME_HEAD_LEN + len;
      if fr.buf.len() >= total {
        let kind = head[3];
        let flag = head[4];
        let id = read_u32(&head[5..]) & MAX_STREAM_ID;
        let frame = fr.buf.split_to_frozen(total);
        let payload = frame.slice(FRAME_HEAD_LEN..);
        return Ok(Some(Frame {
          kind,
          flag,
          id,
          payload,
        }));
      }
      // A large frame needs a window that can hold it whole.
      if fr.buf.cap() < total {
        fr.buf.reserve(total - fr.buf.len());
      }
    }
    if fr.buf.remaining_mut() < MIN_READ {
      let spare = fr.buf.remaining_mut();
      fr.buf.reserve(READ_AHEAD.saturating_sub(spare));
    }
    // One read fills the spare capacity; a short read keeps the prefix and loops.
    let len = fr.buf.len();
    let cap = fr.buf.cap();
    let buf = mem::take(&mut fr.buf);
    let (res, view) = rx.read(buf.slice_mut(len..cap)).await;
    fr.buf = view.into_inner();
    match res {
      Ok(0) => {
        // No byte arrived: a clean close only when no frame is half buffered.
        if fr.buf.is_empty() {
          return Ok(None);
        }
        return Err(IoError::new(ErrorKind::UnexpectedEof));
      }
      Ok(_) => {}
      Err(err) => return Err(err),
    }
  }
}
