//! RFC 9113 frame layout, encoding helpers and the read-ahead frame reader.

use core::{mem, ops::Range};
use std::time::Duration;

use hio_buf::{IoBufMutExt, LocalBuf, LocalBufMut};
use hio_exec::{Deadline, timeout_at as exec_timeout_at, try_now_ns};
use hio_trait::{AsyncReadRent, ErrorKind, IoError, IoResult};

/// Client connection preface of RFC 9113 section 3.4.
pub const PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

/// Default and minimum legal `SETTINGS_MAX_FRAME_SIZE` of RFC 9113.
pub const MAX_FRAME_SIZE: usize = 16_384;

/// Maximum legal `SETTINGS_MAX_FRAME_SIZE` of RFC 9113 (16 MiB - 1).
pub const MAX_FRAME_SIZE_LIMIT: usize = 0x00ff_ffff;

/// Largest header block assembled across `CONTINUATION` frames.
pub const MAX_HEADER_BLOCK: usize = 64 * 1024;

/// Initial flow-control window of the connection and of every new stream.
pub const INITIAL_WINDOW: i64 = 65_535;

/// Largest value a 31-bit flow-control window or stream identifier may hold.
pub const MAX_WINDOW: i64 = 0x7fff_ffff;

/// Largest legal stream identifier.
pub const MAX_STREAM_ID: u32 = 0x7fff_ffff;

/// Length of one frame header.
pub const FRAME_HEAD_LEN: usize = 9;

/// Upper bound on the eager read-ahead window so a large configured
/// `max_frame_size` never pins tens of megabytes on an idle connection.
const MAX_READ_AHEAD: usize = 256 * 1024;

/// Bytes one default read-ahead window holds.
///
/// Two default-sized frames fit with their headers, so a full frame never
/// forces the window to grow (and copy its pending prefix) on every read.
const READ_AHEAD: usize = 2 * (MAX_FRAME_SIZE + FRAME_HEAD_LEN);

/// Returns whether `size` is within the legal RFC 9113 `SETTINGS_MAX_FRAME_SIZE` range.
#[inline]
#[must_use]
pub const fn valid_max_frame_size(size: usize) -> bool {
  size >= MAX_FRAME_SIZE && size <= MAX_FRAME_SIZE_LIMIT
}

/// Computes the bounded read-ahead window for `max_frame_size`.
#[inline]
const fn read_ahead_for(max_frame_size: usize) -> usize {
  let two = max_frame_size
    .saturating_add(FRAME_HEAD_LEN)
    .saturating_mul(2);
  if two < MAX_READ_AHEAD {
    two
  } else {
    MAX_READ_AHEAD
  }
}

/// Spare bytes a refill keeps writable, so the transport never gets a tiny slice.
const MIN_READ: usize = 4096;

/// Converts a duration into nanoseconds, saturating at `u64::MAX`.
#[inline]
fn dur_to_ns(dur: Duration) -> u64 {
  u64::try_from(dur.as_nanos()).unwrap_or(u64::MAX)
}

/// `DATA` frame type.
pub const FRAME_DATA: u8 = 0x0;
/// `HEADERS` frame type.
pub const FRAME_HEADER: u8 = 0x1;
/// `PRIORITY` frame type.
pub const FRAME_PRIORITY: u8 = 0x2;
/// `RST_STREAM` frame type.
pub const FRAME_RST_STREAM: u8 = 0x3;
/// `SETTINGS` frame type.
pub const FRAME_SETTING: u8 = 0x4;
/// `PUSH_PROMISE` frame type.
pub const FRAME_PUSH_PROMISE: u8 = 0x5;
/// `PING` frame type.
pub const FRAME_PING: u8 = 0x6;
/// `GOAWAY` frame type.
pub const FRAME_GOAWAY: u8 = 0x7;
/// `WINDOW_UPDATE` frame type.
pub const FRAME_WINDOW_UPDATE: u8 = 0x8;
/// `CONTINUATION` frame type.
pub const FRAME_CONTINUATION: u8 = 0x9;

/// `END_STREAM` flag.
pub const FLAG_END_STREAM: u8 = 0x1;
/// `ACK` flag of `SETTINGS` and `PING`.
pub const FLAG_ACK: u8 = 0x1;
/// `END_HEADERS` flag.
pub const FLAG_END_HEADER: u8 = 0x4;
/// `PADDED` flag.
pub const FLAG_PADDED: u8 = 0x8;
/// `PRIORITY` flag of a `HEADERS` frame.
pub const FLAG_PRIORITY: u8 = 0x20;

/// `NO_ERROR` code.
pub const CODE_NO_ERROR: u32 = 0x0;
/// `PROTOCOL_ERROR` code.
pub const CODE_PROTOCOL: u32 = 0x1;
/// `INTERNAL_ERROR` code.
pub const CODE_INTERNAL: u32 = 0x2;
/// `FLOW_CONTROL_ERROR` code.
pub const CODE_FLOW: u32 = 0x3;
/// `STREAM_CLOSED` code.
pub const CODE_STREAM_CLOSED: u32 = 0x5;
/// `FRAME_SIZE_ERROR` code.
pub const CODE_FRAME_SIZE: u32 = 0x6;
/// `REFUSED_STREAM` code.
pub const CODE_REFUSED: u32 = 0x7;
/// `CANCEL` code.
pub const CODE_CANCEL: u32 = 0x8;
/// `COMPRESSION_ERROR` code.
pub const CODE_COMPRESSION: u32 = 0x9;
/// `ENHANCE_YOUR_CALM` code.
pub const CODE_CALM: u32 = 0xb;

/// `SETTINGS_HEADER_TABLE_SIZE` identifier.
pub const SETTING_HEADER_TABLE: u16 = 0x1;
/// `SETTINGS_ENABLE_PUSH` identifier.
pub const SETTING_ENABLE_PUSH: u16 = 0x2;
/// `SETTINGS_MAX_CONCURRENT_STREAMS` identifier.
pub const SETTING_MAX_STREAM: u16 = 0x3;
/// `SETTINGS_INITIAL_WINDOW_SIZE` identifier.
pub const SETTING_INITIAL_WINDOW: u16 = 0x4;
/// `SETTINGS_MAX_FRAME_SIZE` identifier.
pub const SETTING_MAX_FRAME: u16 = 0x5;
/// `SETTINGS_MAX_HEADER_LIST_SIZE` identifier.
pub const SETTING_MAX_HEAD: u16 = 0x6;

/// One decoded frame.
pub struct Frame {
  /// Frame type.
  pub kind: u8,
  /// Frame flag.
  pub flag: u8,
  /// Stream identifier.
  pub id: u32,
  /// Payload bytes.
  pub payload: LocalBuf,
}

/// Range of the payload bytes that remain after stripping padding.
///
/// A `HEADERS` caller must additionally skip the five-byte priority block when
/// [`FLAG_PRIORITY`] is set; a `DATA` frame never carries one.
#[must_use]
pub fn body_range(frame: &Frame) -> Option<Range<usize>> {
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
#[must_use]
pub fn read_u32(raw: &[u8]) -> u32 {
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
#[must_use]
pub fn frame_buf(kind: u8, flag: u8, id: u32, payload: &[u8]) -> LocalBuf {
  let total = FRAME_HEAD_LEN + payload.len();
  if total <= LocalBuf::INLINE_CAP {
    let mut arr = [0u8; LocalBuf::INLINE_CAP];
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
#[must_use]
pub fn head_buf(len: usize, kind: u8, flag: u8, id: u32) -> LocalBuf {
  LocalBuf::copy_from_slice(&frame_head(len, kind, flag, id))
}

/// Builds a `DATA` frame head; the payload is queued separately and never copied.
#[must_use]
pub fn data_head(len: usize, flag: u8, id: u32) -> LocalBuf {
  head_buf(len, FRAME_DATA, flag, id)
}

/// Builds the `GOAWAY` payload for `last_id` and `code`.
#[must_use]
pub fn goaway_payload(last_id: u32, code: u32) -> [u8; 8] {
  let mut out = [0u8; 8];
  out[..4].copy_from_slice(&(last_id & MAX_STREAM_ID).to_be_bytes());
  out[4..].copy_from_slice(&code.to_be_bytes());
  out
}

/// Builds one `SETTINGS` frame from `pair_li`.
#[must_use]
pub fn setting_frame(pair_li: &[(u16, u32)]) -> LocalBuf {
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
/// zero-copy [`LocalBuf`] slice of that window, so small frames cost no read
/// syscall and no allocation of their own.
pub struct FrameReader {
  /// Unparsed bytes at the front of the visible prefix plus spare capacity.
  buf: LocalBufMut,
  /// Set while a transport read owns the window, so a cancelled read leaves the
  /// reader unusable instead of resuming at an arbitrary byte offset.
  poisoned: bool,
  /// Deadline of the current header block, armed by its first byte and cleared
  /// once the block ends. An absolute nanosecond point on the executor clock,
  /// so a virtual driver clock and a huge duration both stay well defined.
  head_deadline: Option<u64>,
  /// Set while the frame at the front of the window carries a body, so its
  /// payload never re-arms the header budget.
  head_skip: bool,
  /// Maximum frame payload size accepted by this reader.
  max_frame_size: usize,
  /// Bounded read-ahead window size derived from `max_frame_size`.
  read_ahead: usize,
}

impl FrameReader {
  /// Creates an empty window with the default 16 KiB frame limit.
  #[must_use]
  pub fn new() -> Self {
    Self {
      buf: LocalBufMut::new(),
      poisoned: false,
      head_deadline: None,
      head_skip: false,
      max_frame_size: MAX_FRAME_SIZE,
      read_ahead: READ_AHEAD,
    }
  }

  /// Creates an empty window configured with an RFC 9113 `max_frame_size`.
  ///
  /// # Errors
  ///
  /// Returns [`ErrorKind::InvalidInput`] when `max_frame_size` is outside
  /// `MAX_FRAME_SIZE..=MAX_FRAME_SIZE_LIMIT`.
  pub fn with_max_frame_size(max_frame_size: usize) -> IoResult<Self> {
    if !valid_max_frame_size(max_frame_size) {
      return Err(IoError::new(ErrorKind::InvalidInput));
    }
    Ok(Self {
      buf: LocalBufMut::new(),
      poisoned: false,
      head_deadline: None,
      head_skip: false,
      max_frame_size,
      read_ahead: read_ahead_for(max_frame_size),
    })
  }

  /// Configured maximum frame payload size.
  #[inline]
  #[must_use]
  pub const fn max_frame_size(&self) -> usize {
    self.max_frame_size
  }

  /// Bounded eager read-ahead window size.
  #[inline]
  #[must_use]
  pub const fn read_ahead(&self) -> usize {
    self.read_ahead
  }

  /// Updates the maximum frame payload size and its bounded read-ahead window.
  ///
  /// # Errors
  ///
  /// Returns [`ErrorKind::InvalidInput`] when `max_frame_size` is outside
  /// `MAX_FRAME_SIZE..=MAX_FRAME_SIZE_LIMIT`.
  pub fn set_max_frame_size(&mut self, max_frame_size: usize) -> IoResult<()> {
    if !valid_max_frame_size(max_frame_size) {
      return Err(IoError::new(ErrorKind::InvalidInput));
    }
    self.max_frame_size = max_frame_size;
    self.read_ahead = read_ahead_for(max_frame_size);
    Ok(())
  }
}

impl Default for FrameReader {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// Reads one frame, returning `None` on a clean end of input.
///
/// # Errors
///
/// Returns [`ErrorKind::InvalidData`] for a frame header above the reader's
/// configured maximum frame size, [`ErrorKind::UnexpectedEof`] for a connection
/// that ended inside a frame, and the transport failure unchanged. An
/// interrupted read is retried on the same window, so it never surfaces to the
/// caller.
///
/// The window is moved into the transport for the duration of a read. Dropping
/// the future at that point would silently lose the buffered prefix, so the
/// reader is poisoned and every later call reports
/// [`ErrorKind::ConnectionAborted`] instead of parsing the stream from an
/// arbitrary offset.
pub async fn read_frame<R: AsyncReadRent>(
  rx: &mut R,
  fr: &mut FrameReader,
) -> IoResult<Option<Frame>> {
  read_frame_bounded(rx, fr, None).await
}

/// Reads one frame, bounding the current header block by `head_timeout`.
///
/// The budget arms on the first byte of a frame and covers a whole
/// `HEADERS`/`CONTINUATION` chain, so a slow peer cannot drip a header block
/// past it. Any other frame type clears the budget once its nine-byte header
/// arrived, so a body stays governed only by the caller's read timeout. Passing
/// `None` waits without a header budget.
///
/// # Errors
///
/// Inherits the errors of [`read_frame`] and returns [`ErrorKind::TimedOut`]
/// once `head_timeout` expires before the frame completes.
pub async fn read_frame_bounded<R: AsyncReadRent>(
  rx: &mut R,
  fr: &mut FrameReader,
  head_timeout: Option<Duration>,
) -> IoResult<Option<Frame>> {
  if fr.poisoned {
    return Err(IoError::new(ErrorKind::ConnectionAborted));
  }
  loop {
    // The first byte of a frame starts the budget for its header block.
    if let Some(dur) = head_timeout
      && fr.head_deadline.is_none()
      && !fr.head_skip
      && !fr.buf.is_empty()
      && let Ok(now) = try_now_ns()
    {
      // Without an executor there is no clock to arm, so a pure synchronous
      // read keeps the caller's own timeout only.
      fr.head_deadline = Some(now.saturating_add(dur_to_ns(dur)));
    }
    if fr.buf.len() >= FRAME_HEAD_LEN {
      let mut head = [0u8; FRAME_HEAD_LEN];
      head.copy_from_slice(&fr.buf.as_slice()[..FRAME_HEAD_LEN]);
      let len = (usize::from(head[0]) << 16) | (usize::from(head[1]) << 8) | usize::from(head[2]);
      if len > fr.max_frame_size {
        return Err(IoError::new(ErrorKind::InvalidData));
      }
      let kind = head[3];
      let flag = head[4];
      // A header block keeps its budget through the payload; any other frame
      // clears it before its body bytes arrive, so a large `DATA` frame is
      // governed only by the caller's read timeout.
      if kind != FRAME_HEADER && kind != FRAME_CONTINUATION {
        fr.head_deadline = None;
        fr.head_skip = true;
      }
      let total = FRAME_HEAD_LEN + len;
      if fr.buf.len() >= total {
        let id = read_u32(&head[5..]) & MAX_STREAM_ID;
        let frame = fr.buf.split_to_frozen(total);
        let payload = frame.slice(FRAME_HEAD_LEN..);
        if matches!(kind, FRAME_HEADER | FRAME_CONTINUATION) && flag & FLAG_END_HEADER != 0 {
          fr.head_deadline = None;
        }
        // The frame is consumed, so the next frame may arm its own budget.
        fr.head_skip = false;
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
      fr.buf.reserve(fr.read_ahead);
    }
    // One read fills the spare capacity; a short read keeps the prefix and loops.
    let len = fr.buf.len();
    let cap = fr.buf.cap();
    let buf = mem::take(&mut fr.buf);
    // Poisoning before the read and clearing it only after the window is back
    // makes cancellation observable without a guard that borrows the reader.
    fr.poisoned = true;
    let read = rx.read(buf.slice_mut(len..cap));
    let (res, view) = match fr
      .head_deadline
      .and_then(|d| try_now_ns().ok().map(|n| (d, n)))
    {
      Some((deadline, now)) => {
        // Stop before the read when the budget already elapsed, so a readable
        // socket cannot serve one more round past the deadline.
        if now >= deadline {
          return Err(IoError::new(ErrorKind::TimedOut));
        }
        match exec_timeout_at(Deadline::Ns(deadline), read).await {
          Ok(pair) => pair,
          Err(_) => return Err(IoError::new(ErrorKind::TimedOut)),
        }
      }
      None => read.await,
    };
    fr.buf = view.into_inner();
    fr.poisoned = false;
    match res {
      Ok(0) => {
        // No byte arrived: a clean close only when no frame is half buffered.
        if fr.buf.is_empty() {
          return Ok(None);
        }
        return Err(IoError::new(ErrorKind::UnexpectedEof));
      }
      Ok(_) => {}
      // A signal interrupted the syscall and no byte was consumed, so the same
      // window is re-offered to the transport.
      Err(err) if err.kind() == ErrorKind::Interrupted => {}
      Err(err) => return Err(err),
    }
  }
}
