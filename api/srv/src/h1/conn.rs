//! HTTP/1.1 connection window and request-body readers.

use core::mem;
use std::time::Duration;

use hio_buf::{IoBufMutExt, LocalBuf, LocalBufMut};
use hio_exec::timeout as exec_timeout;
use hio_trait::{AsyncReadRent, AsyncWriteRent, ErrorKind, IoBufMut, IoError};

use super::{
  BodyMode, H1Cfg, RequestHead,
  scan::{find_lf, has_bad_field_ctl},
};
use crate::error::{Result, SrvError};

/// Text of a malformed chunk-size line.
const TXT_BAD_CHUNK_SIZE: &str = "malformed chunk size";
/// Text of a chunk size that does not fit `u64`.
const TXT_CHUNK_OVERFLOW: &str = "chunk size overflows u64";
/// Text of a control byte inside a chunk extension.
const TXT_BAD_CHUNK_EXT: &str = "control byte in a chunk extension";
/// Text of a chunk that is not followed by CRLF.
const TXT_BAD_CHUNK_END: &str = "missing CRLF after chunk data";
/// Text of a stream that reports progress without publishing it.
const TXT_LEN_CHANGED: &str = "stream did not publish the bytes it read";
/// Text of a read window that no slice can address.
const TXT_READ_WINDOW: &str = "read window exceeds the addressable slice range";
/// Text of a head requested before the previous body was drained.
const TXT_BODY_NOT_DRAINED: &str = "previous body was not drained";
/// Smallest owned block the fixed-length body fallback allocates up front.
const BODY_ALLOC_MIN: usize = 64 * 1024;

/// Reads once from `io` into `buf[start..end]`.
async fn read_into<S: AsyncReadRent>(
  io: &mut S,
  buf: &mut LocalBufMut,
  start: usize,
  end: usize,
  read_timeout: Option<Duration>,
) -> Result<usize> {
  loop {
    let owned = mem::take(buf);
    let slice = match owned.try_slice_mut(start..end) {
      Ok(slice) => slice,
      Err(err) => return Err(SrvError::Io(IoError::from(err))),
    };
    let (res, view) = match read_timeout {
      None => io.read(slice).await,
      Some(dur) => match exec_timeout(dur, io.read(slice)).await {
        Ok(pair) => pair,
        Err(_) => return Err(SrvError::UnexpectedEof),
      },
    };
    *buf = view.into_inner();
    match res {
      Ok(cnt) => {
        if buf.len() < start + cnt {
          return Err(SrvError::BadRequest(TXT_LEN_CHANGED));
        }
        return Ok(cnt);
      }
      Err(err) if err.kind() == ErrorKind::Interrupted => {}
      Err(err) => return Err(SrvError::Io(err)),
    }
  }
}

/// Read window that keeps consumed bytes out of the way without copying.
struct Recv {
  /// Backing read buffer.
  buf: LocalBufMut,
  /// First unconsumed byte.
  pos: usize,
}

impl Recv {
  /// Creates an empty window.
  #[inline]
  fn new() -> Self {
    Self {
      buf: LocalBufMut::new(),
      pos: 0,
    }
  }

  /// Unconsumed bytes.
  #[inline]
  fn data(&self) -> &[u8] {
    self.buf.as_slice().get(self.pos..).unwrap_or_default()
  }

  /// Unconsumed byte count.
  #[inline]
  fn avail(&self) -> usize {
    self.buf.len().saturating_sub(self.pos)
  }

  /// Retires `cnt` bytes from the front.
  fn consume(&mut self, cnt: usize) {
    self.pos = self.pos.saturating_add(cnt.min(self.avail()));
    if self.pos >= self.buf.len() {
      self.buf.clear();
      self.pos = 0;
    }
  }

  /// Moves the unconsumed prefix to the front of the window.
  fn compact(&mut self) {
    let len = self.buf.len();
    if self.pos == 0 {
      return;
    }
    if self.pos >= len {
      self.pos = 0;
      return;
    }
    self.buf.as_mut_slice().copy_within(self.pos..len, 0);
    // SAFETY: `copy_within` initialized the prefix `0..len - pos`, and the
    // retired suffix stays inside the allocation but is no longer visible.
    unsafe { self.buf.set_len(len - self.pos) };
    self.pos = 0;
  }

  /// Reads one chunk into the end of the window.
  async fn fill<S: AsyncReadRent>(
    &mut self,
    io: &mut S,
    min_free: usize,
    read_timeout: Option<Duration>,
  ) -> Result<usize> {
    if self.buf.is_empty() {
      self.buf.clear();
      self.pos = 0;
    }
    if self.buf.buf_cap() - self.buf.len() < min_free {
      self.buf.reserve(min_free);
    }
    let cap = self.buf.buf_cap();
    let start = self.buf.len();
    if cap > u32::MAX as usize {
      return Err(SrvError::BadRequest(TXT_READ_WINDOW));
    }
    match read_into(io, &mut self.buf, start, cap, read_timeout).await {
      Ok(cnt) => Ok(cnt),
      Err(err) => {
        self.pos = 0;
        Err(err)
      }
    }
  }

  /// Freezes the first `self.pos` retired bytes and then the head.
  fn take_head(&mut self, len: usize) -> LocalBuf {
    if self.pos > 0 {
      drop(self.buf.split_to_frozen(self.pos));
      self.pos = 0;
    }
    self.buf.split_to_frozen(len)
  }
}

/// One step of the chunked decoder.
#[derive(Debug, Clone, Copy)]
enum ChunkState {
  /// Reading the chunk-size line.
  Size,
  /// Emitting the given number of chunk-data bytes.
  Data(u64),
  /// Expecting the CRLF that closes chunk data.
  DataEnd,
  /// Reading field lines up to the blank line.
  Trailer,
  /// The terminating chunk and its trailer section were consumed.
  Done,
}

/// HTTP/1.1 connection over one stream.
///
/// The connection owns the pre-read window. A caller reads one head, drains or
/// collects the body, and may then read the next head from the same connection
/// when the previous request was persistent.
pub struct H1Conn<S> {
  /// Transport.
  io: S,
  /// Pre-read window.
  recv: Recv,
  /// Parser limits.
  cfg: H1Cfg,
  /// Framing of the current body.
  mode: BodyMode,
  /// Bytes left in a fixed-length body.
  rem: u64,
  /// Chunked decoder state.
  chunk: ChunkState,
  /// Field count of the current trailer section.
  trailer_cnt: usize,
  /// Whether the transport reported end of input.
  eof: bool,
  /// Persistence of the last parsed head.
  keep_alive: bool,
  /// Per-read idle timeout, `None` waits indefinitely.
  read_timeout: Option<Duration>,
}

impl<S: AsyncReadRent + AsyncWriteRent> H1Conn<S> {
  /// Wraps `io` with the default limits.
  #[inline]
  pub fn new(io: S) -> Self {
    Self::with_cfg(io, H1Cfg::new())
  }

  /// Wraps `io` with explicit limits.
  pub fn with_cfg(io: S, cfg: H1Cfg) -> Self {
    Self {
      io,
      recv: Recv::new(),
      cfg,
      mode: BodyMode::Empty,
      rem: 0,
      chunk: ChunkState::Done,
      trailer_cnt: 0,
      eof: false,
      keep_alive: false,
      read_timeout: None,
    }
  }

  /// Sets the per-read idle timeout applied to subsequent transport reads.
  #[inline]
  pub const fn set_read_timeout(&mut self, timeout: Option<Duration>) {
    self.read_timeout = timeout;
  }

  /// Returns the current per-read idle timeout.
  #[inline]
  pub const fn read_timeout(&self) -> Option<Duration> {
    self.read_timeout
  }

  /// Borrows the transport for a response write or an out-of-band operation.
  #[inline]
  pub fn io_mut(&mut self) -> &mut S {
    &mut self.io
  }

  /// Borrows the transport immutably.
  #[inline]
  pub fn io_ref(&self) -> &S {
    &self.io
  }

  /// Whether the last parsed head allows another request on this connection.
  #[inline]
  pub const fn keep_alive(&self) -> bool {
    self.keep_alive
  }

  /// Framing of the current body.
  #[inline]
  pub const fn body_mode(&self) -> BodyMode {
    self.mode
  }

  /// Reads the next request head.
  ///
  /// The future is not cancellation-safe: dropping it while a transport read is
  /// in flight may discard the read window, so a cancelled caller must close
  /// the connection instead of reusing it.
  ///
  /// # Errors
  ///
  /// Returns [`SrvError::UnexpectedEof`] when the peer closes before the blank
  /// line, [`SrvError::HeadTooLarge`] when the head passes a configured limit,
  /// and [`SrvError::BadRequest`] on ambiguous framing or a grammar violation.
  pub async fn read_head(&mut self) -> Result<RequestHead> {
    if self.mode != BodyMode::Empty {
      return Err(SrvError::BadRequest(TXT_BODY_NOT_DRAINED));
    }
    self.rem = 0;
    self.chunk = ChunkState::Done;
    self.trailer_cnt = 0;
    let mut scan = super::scan::HeadScan::new(self.cfg.max_head_len(), self.cfg.max_header_cnt());
    loop {
      let completed = scan.feed(self.recv.data())?;
      let Some(meta) = completed else {
        if self.recv.data().len() > self.cfg.max_head_len() {
          return Err(SrvError::HeadTooLarge);
        }
        let cnt = self.fill(false).await?;
        if cnt == 0 {
          return Err(SrvError::UnexpectedEof);
        }
        continue;
      };
      let raw = self.recv.take_head(meta.head_len);
      self.mode = meta.body;
      self.rem = match meta.body {
        BodyMode::Length(len) => len,
        _ => 0,
      };
      self.chunk = match meta.body {
        BodyMode::Chunked => ChunkState::Size,
        _ => ChunkState::Done,
      };
      self.keep_alive = meta.keep_alive;
      return Ok(RequestHead::new(raw, meta));
    }
  }

  /// Reads the whole request body into one owned buffer.
  ///
  /// A fixed-length body that already sits in the pre-read window is split
  /// zero-copy. A chunked body is decoded in place and copied into the result
  /// once. `max_len` bounds the decoded body; a larger body is rejected before
  /// its allocation can exhaust memory.
  ///
  /// # Errors
  ///
  /// Returns [`SrvError::BodyTooLarge`] when the body passes `max_len`,
  /// [`SrvError::UnexpectedEof`] on a short body, and
  /// [`SrvError::BadRequest`] on a malformed chunked body.
  pub async fn read_body(&mut self, max_len: usize) -> Result<LocalBuf> {
    match self.mode {
      BodyMode::Empty => Ok(LocalBuf::new()),
      BodyMode::Length(rem) => self.take_length_body(rem, max_len).await,
      BodyMode::Chunked => {
        let mut out = LocalBufMut::new();
        loop {
          let cnt = {
            let Some(chunk) = self.read_body_chunk().await? else {
              break;
            };
            let cnt = chunk.len();
            if cnt > max_len.saturating_sub(out.len()) {
              return Err(SrvError::BodyTooLarge);
            }
            out.put_slice(chunk);
            cnt
          };
          self.consume_body(cnt);
        }
        Ok(out.freeze())
      }
    }
  }

  /// Collects one fixed-length body.
  async fn take_length_body(&mut self, rem: u64, max_len: usize) -> Result<LocalBuf> {
    if rem == 0 {
      self.mode = BodyMode::Empty;
      return Ok(LocalBuf::new());
    }
    if rem > max_len as u64 {
      return Err(SrvError::BodyTooLarge);
    }
    let rem = usize::try_from(rem).map_err(|_| SrvError::BodyTooLarge)?;
    if self.recv.avail() >= rem {
      let body = self.recv.take_head(rem);
      self.mode = BodyMode::Empty;
      return Ok(body);
    }
    let mut out = LocalBufMut::with_cap(rem.min(BODY_ALLOC_MIN));
    let avail = self.recv.avail();
    if avail > 0 {
      out.put_slice(self.recv.data());
      self.recv.consume(avail);
    }
    while out.len() < rem {
      if out.remaining_mut() == 0 {
        let grow = (rem - out.len()).clamp(1, BODY_ALLOC_MIN);
        out.reserve(grow);
      }
      let start = out.len();
      let want = rem - start;
      let end = start.saturating_add(want.min(out.remaining_mut()));
      if end <= start {
        return Err(SrvError::BadRequest(TXT_READ_WINDOW));
      }
      let cnt = read_into(&mut self.io, &mut out, start, end, self.read_timeout).await?;
      if cnt == 0 {
        self.eof = true;
        return Err(SrvError::UnexpectedEof);
      }
    }
    self.mode = BodyMode::Empty;
    Ok(out.freeze())
  }

  /// Returns a view of the next body bytes, or `None` once the body ended.
  ///
  /// A chunked body yields one chunk at a time and never crosses a chunk
  /// boundary. The caller must hand the byte count to [`Self::consume_body`]
  /// before the next call.
  ///
  /// # Errors
  ///
  /// Returns [`SrvError::UnexpectedEof`] when a framed body ends early and
  /// [`SrvError::BadRequest`] on a malformed chunk.
  pub async fn read_body_chunk(&mut self) -> Result<Option<&[u8]>> {
    match self.mode {
      BodyMode::Empty => Ok(None),
      BodyMode::Length(_) => {
        if self.rem == 0 {
          self.mode = BodyMode::Empty;
          return Ok(None);
        }
        Ok(Some(self.body_view(self.rem).await?))
      }
      BodyMode::Chunked => self.next_chunk().await,
    }
  }

  /// Retires `cnt` bytes returned by [`Self::read_body_chunk`].
  pub fn consume_body(&mut self, cnt: usize) {
    let cnt = cnt.min(self.recv.avail());
    self.recv.consume(cnt);
    match self.mode {
      BodyMode::Length(_) => {
        self.rem = self.rem.saturating_sub(cnt as u64);
        if self.rem == 0 {
          self.mode = BodyMode::Empty;
        }
      }
      BodyMode::Chunked => {
        if let ChunkState::Data(left) = self.chunk {
          let left = left.saturating_sub(cnt as u64);
          self.chunk = if left == 0 {
            ChunkState::DataEnd
          } else {
            ChunkState::Data(left)
          };
        }
      }
      _ => {}
    }
  }

  /// Fills the read window and records end of input.
  async fn fill(&mut self, compact: bool) -> Result<usize> {
    if compact {
      self.recv.compact();
    }
    let cnt = self
      .recv
      .fill(&mut self.io, self.cfg.read_chunk(), self.read_timeout)
      .await?;
    if cnt == 0 {
      self.eof = true;
    }
    Ok(cnt)
  }

  /// Returns up to `left` body bytes, filling the window when it is empty.
  async fn body_view(&mut self, left: u64) -> Result<&[u8]> {
    if self.recv.avail() == 0 {
      self.fill(true).await?;
    }
    if self.recv.avail() == 0 {
      return Err(SrvError::UnexpectedEof);
    }
    let take = self
      .recv
      .avail()
      .min(usize::try_from(left).unwrap_or(usize::MAX));
    Ok(&self.recv.data()[..take])
  }

  /// Drives the chunked decoder until it can hand out data or the body ends.
  async fn next_chunk(&mut self) -> Result<Option<&[u8]>> {
    loop {
      match self.chunk {
        ChunkState::Done => {
          self.mode = BodyMode::Empty;
          return Ok(None);
        }
        ChunkState::Size => {
          let lf = self.ensure_line().await?;
          let size = parse_chunk_size(&self.recv.data()[..lf - 1])?;
          self.recv.consume(lf + 1);
          self.chunk = if size == 0 {
            ChunkState::Trailer
          } else {
            ChunkState::Data(size)
          };
        }
        ChunkState::Data(left) => return Ok(Some(self.body_view(left).await?)),
        ChunkState::DataEnd => {
          while self.recv.avail() < 2 {
            if self.eof {
              return Err(SrvError::UnexpectedEof);
            }
            self.fill(true).await?;
          }
          if &self.recv.data()[..2] != b"\r\n" {
            return Err(SrvError::BadRequest(TXT_BAD_CHUNK_END));
          }
          self.recv.consume(2);
          self.chunk = ChunkState::Size;
        }
        ChunkState::Trailer => {
          let lf = self.ensure_line().await?;
          let empty = {
            let line = &self.recv.data()[..lf - 1];
            if line.is_empty() {
              true
            } else {
              check_trailer_line(line)?;
              false
            }
          };
          self.recv.consume(lf + 1);
          if empty {
            self.chunk = ChunkState::Done;
            self.mode = BodyMode::Empty;
            return Ok(None);
          }
          self.trailer_cnt += 1;
          if self.trailer_cnt > self.cfg.max_header_cnt() {
            return Err(SrvError::HeadTooLarge);
          }
        }
      }
    }
  }

  /// Ensures the window holds one complete CRLF-terminated line and returns
  /// the offset of its line feed.
  async fn ensure_line(&mut self) -> Result<usize> {
    loop {
      let raw = self.recv.data();
      if let Some(lf) = find_lf(raw) {
        if lf == 0 || raw[lf - 1] != b'\r' {
          return Err(SrvError::BadRequest("line is not terminated by CRLF"));
        }
        return Ok(lf);
      }
      if raw.len() > self.cfg.max_head_len() {
        return Err(SrvError::HeadTooLarge);
      }
      if self.eof {
        return Err(SrvError::UnexpectedEof);
      }
      self.fill(true).await?;
    }
  }
}

/// Validates one trailer field and rejects a framing field inside the section.
fn check_trailer_line(line: &[u8]) -> Result<()> {
  super::scan::check_trailer(line)
}

/// Parses a chunk-size line with an optional chunk extension.
fn parse_chunk_size(line: &[u8]) -> Result<u64> {
  let (hex, ext) = match line.iter().position(|&byte| byte == b';') {
    Some(idx) => (&line[..idx], Some(&line[idx + 1..])),
    None => (line, None),
  };
  if hex.is_empty() {
    return Err(SrvError::BadRequest(TXT_BAD_CHUNK_SIZE));
  }
  let mut size = 0u64;
  for &byte in hex {
    let digit = match byte {
      b'0'..=b'9' => byte - b'0',
      b'a'..=b'f' => byte - b'a' + 10,
      b'A'..=b'F' => byte - b'A' + 10,
      _ => return Err(SrvError::BadRequest(TXT_BAD_CHUNK_SIZE)),
    };
    size = size
      .checked_mul(16)
      .and_then(|cur| cur.checked_add(u64::from(digit)))
      .ok_or(SrvError::BadRequest(TXT_CHUNK_OVERFLOW))?;
  }
  if let Some(ext) = ext
    && has_bad_field_ctl(ext)
  {
    return Err(SrvError::BadRequest(TXT_BAD_CHUNK_EXT));
  }
  Ok(size)
}
