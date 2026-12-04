//! HTTP/1.1 connection, pre-read window and chunked decoder.

use core::mem;
use std::time::Duration;

use hio_buf::{IoBufMutExt, IoPair, LocalBuf, LocalBufMut, WriteRentExt};
use hio_exec::timeout as exec_timeout;
use hio_trait::{AsyncReadRent, AsyncWriteRent, ErrorKind, IoBuf, IoBufMut, IoError};

use super::{
  TXT_BARE_LF,
  encode::{HeadSpec, encode_head_spec, write_head, write_request},
  head::{BodyMode, H1Cfg, Head},
  scan::{HeadScan, field_split, find_lf, has_bad_field_ctl},
};
use crate::error::{ReqError, Result};

/// Text of a malformed chunk-size line.
const TXT_BAD_CHUNK_SIZE: &str = "malformed chunk size";
/// Text of a chunk size that does not fit `u64`.
const TXT_CHUNK_OVERFLOW: &str = "chunk size overflows u64";
/// Text of a control byte inside a chunk extension.
const TXT_BAD_CHUNK_EXT: &str = "control byte in a chunk extension";
/// Text of a chunk that is not followed by CRLF.
const TXT_BAD_CHUNK_END: &str = "missing CRLF after chunk data";
/// Text of a framing field inside a trailer section.
const TXT_TRAILER_FRAMING: &str = "framing field in a trailer section";
/// Text of a stream that reports progress without publishing it.
const TXT_LEN_CHANGED: &str = "stream did not publish the bytes it read";
/// Text of a read window that no slice can address.
const TXT_READ_WINDOW: &str = "read window exceeds the addressable slice range";
/// Text of a new head requested before the previous body was drained.
const TXT_BODY_NOT_DRAINED: &str = "previous body was not drained";
/// Largest fixed-length body collected into the connection read window.
///
/// Collecting into the window returns a zero-copy split of the block the
/// connection already owns, and the next response on the same keep-alive
/// connection reuses that block instead of allocating one of its own. A body
/// above this cap streams into an owned buffer, so an idle connection never
/// pins a read window larger than this.
const BODY_WINDOW_MAX: usize = 256 * 1024;
/// Largest owned block the streaming body fallback pre-allocates.
///
/// A body above [`BODY_WINDOW_MAX`] fills one buffer straight from the
/// transport; capping the initial block keeps a hostile `Content-Length` from
/// reserving the whole address space up front.
const BODY_ALLOC_MAX: usize = 16 * 1024 * 1024;
/// Smallest refill the owned-body fallback requests from the transport.
///
/// A body above [`BODY_WINDOW_MAX`] grows its owned buffer in steps of at least
/// this many bytes, so a small `read_chunk` does not turn it into many syscalls.
const BODY_READ_MIN: usize = 64 * 1024;

/// Reads once from `io` into `buf[start..end]`, bounding the wait by `read_timeout` when set.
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
      Err(err) => return Err(IoError::from(err).into()),
    };
    let (res, view) = match read_timeout {
      None => io.read(slice).await,
      Some(dur) => exec_timeout(dur, io.read(slice))
        .await
        .map_err(|_| ReqError::Timeout)?,
    };
    *buf = view.into_inner();
    match res {
      Ok(cnt) => {
        if buf.len() < start + cnt {
          return Err(ReqError::H1(TXT_LEN_CHANGED));
        }
        return Ok(cnt);
      }
      Err(err) if err.kind() == ErrorKind::Interrupted => {}
      Err(err) => return Err(err.into()),
    }
  }
}

/// Read window that keeps consumed bytes out of the way without copying them.
///
/// `pos` marks the first unconsumed byte. The window is only compacted when a
/// body read needs room and an earlier prefix was already retired, so a
/// keep-alive message keeps the bytes a previous read brought in.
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
    &self.buf.as_slice()[self.pos..]
  }

  /// Unconsumed byte count.
  #[inline]
  fn avail(&self) -> usize {
    self.buf.len() - self.pos
  }

  /// Retires `cnt` bytes from the front.
  fn consume(&mut self, cnt: usize) {
    self.pos += cnt.min(self.avail());
    if self.pos == self.buf.len() {
      self.buf.clear();
      self.pos = 0;
    }
  }

  /// Moves the unconsumed prefix to the front of the window.
  fn compact(&mut self) {
    let len = self.buf.len();
    if self.pos == 0 || self.pos >= len {
      return;
    }
    self.buf.as_mut_slice().copy_within(self.pos..len, 0);
    // SAFETY: `copy_within` initialized the prefix `0..len - pos`, and the
    // retired suffix stays inside the allocation but is no longer visible.
    unsafe { self.buf.set_len(len - self.pos) };
    self.pos = 0;
  }

  /// Reads one chunk into the end of the window.
  ///
  /// The prefix, including the consumed bytes, and therefore every offset
  /// relative to [`Recv::data`], stays in place across a growth. `Ok(0)` means
  /// the stream reached its end.
  async fn fill<S: AsyncReadRent>(
    &mut self,
    io: &mut S,
    min_free: usize,
    read_timeout: Option<Duration>,
  ) -> Result<usize> {
    // Reclaim consumed prefix capacity left after `split_to_frozen` once no
    // response head slice still shares this backing block, even if `cap() == 0`.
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
      return Err(ReqError::H1(TXT_READ_WINDOW));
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
  ///
  /// The head shares the read block without a copy; the mutable window keeps
  /// the bytes that follow, which may already hold the body or the next
  /// pipelined response.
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

/// HTTP/1.1 connection over one borrowed-aside stream.
///
/// The connection owns the stream and the pre-read window. A caller reads one
/// head, streams the body through [`H1Conn::read_body_chunk`] and
/// [`H1Conn::consume_body`], and may then read the next head from the same
/// connection when the previous message was persistent.
pub struct H1Conn<S> {
  /// Transport.
  io: S,
  /// Pre-read window.
  recv: Recv,
  /// Reusable scratch buffer for encoding outgoing request heads.
  tx_buf: LocalBufMut,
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
  /// Per-read idle timeout for transport reads, `None` waits indefinitely.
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
      tx_buf: LocalBufMut::new(),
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

  /// Borrows the transport for an out-of-band operation.
  #[inline]
  pub fn io(&mut self) -> &mut S {
    &mut self.io
  }

  /// Borrows the transport immutably.
  #[inline]
  pub fn io_ref(&self) -> &S {
    &self.io
  }

  /// Whether the last parsed head allows another message on this connection.
  #[inline]
  pub const fn keep_alive(&self) -> bool {
    self.keep_alive
  }

  /// Framing of the current body.
  #[inline]
  pub const fn body_mode(&self) -> BodyMode {
    self.mode
  }

  /// Reads the next response head.
  ///
  /// `is_head` states whether the request used the HEAD method, whose response
  /// never carries a body regardless of its framing fields.
  ///
  /// # Errors
  ///
  /// Returns [`ReqError::UnexpectedEof`] when the peer closes before the blank
  /// line, [`ReqError::BodyTooLarge`] when the head passes a configured limit,
  /// [`ReqError::Smuggling`] on ambiguous framing, and the grammar errors of
  /// the status line and the fields.
  pub async fn read_head(&mut self, is_head: bool) -> Result<Head> {
    if self.mode != BodyMode::Empty {
      return Err(ReqError::H1(TXT_BODY_NOT_DRAINED));
    }
    self.rem = 0;
    self.chunk = ChunkState::Done;
    self.trailer_cnt = 0;
    let mut scan = HeadScan::new(is_head, self.cfg);
    loop {
      let completed = scan.feed(self.recv.data())?;
      let Some(meta) = completed else {
        if self.recv.data().len() > self.cfg.max_head_len() {
          return Err(ReqError::BodyTooLarge);
        }
        let cnt = self.fill(false).await?;
        if cnt == 0 {
          return Err(ReqError::UnexpectedEof);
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
      return Ok(Head::new(raw, meta));
    }
  }

  /// Reads the next final response head, skipping 1xx interim responses.
  ///
  /// A `101 Switching Protocols` head is surfaced instead of skipped because
  /// the caller has to leave HTTP/1.1 framing after it.
  pub async fn read_final_head(&mut self, is_head: bool) -> Result<Head> {
    loop {
      let head = self.read_head(is_head).await?;
      if head.status() == 101 || !(100..200).contains(&head.status()) {
        return Ok(head);
      }
    }
  }

  /// Returns a view of the next body bytes, or `None` once the body ended.
  ///
  /// The view borrows the pre-read window, so the caller must hand the byte
  /// count to [`H1Conn::consume_body`] before the next call. A chunked body
  /// yields one chunk at a time and never crosses a chunk boundary.
  ///
  /// # Errors
  ///
  /// Returns [`ReqError::UnexpectedEof`] when a framed body ends early,
  /// [`ReqError::H1`] on a malformed chunk, and [`ReqError::BodyTooLarge`] when
  /// a chunk-size line or the trailer section passes its limit.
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
      BodyMode::Eof => {
        if self.recv.avail() == 0 {
          if self.eof {
            self.mode = BodyMode::Empty;
            return Ok(None);
          }
          self.fill(true).await?;
          if self.recv.avail() == 0 {
            self.mode = BodyMode::Empty;
            return Ok(None);
          }
        }
        Ok(Some(self.recv.data()))
      }
      BodyMode::Chunked => self.next_chunk().await,
    }
  }

  /// Retires `cnt` bytes returned by [`H1Conn::read_body_chunk`].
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

  /// Collects a fixed-length or empty body directly into one owned buffer.
  ///
  /// When the pre-read window already holds every remaining byte, the slice is
  /// split zero-copy. A body up to [`BODY_WINDOW_MAX`] otherwise fills the same
  /// window, which keeps the returned split zero-copy and lets the next response
  /// reuse the block. A larger body pre-allocates the exact remaining length
  /// (capped at [`BODY_ALLOC_MAX`]) and fills it straight from the transport. Returns
  /// `Ok(None)` for chunked or EOF-framed bodies so the caller falls back to
  /// streaming collection.
  pub(crate) async fn try_take_body_buf(&mut self) -> Result<Option<LocalBuf>> {
    match self.mode {
      BodyMode::Empty => Ok(Some(LocalBuf::new())),
      BodyMode::Length(_) => {
        if self.rem == 0 {
          self.mode = BodyMode::Empty;
          return Ok(Some(LocalBuf::new()));
        }
        let rem = usize::try_from(self.rem).unwrap_or(usize::MAX);
        if self.recv.avail() < rem && rem <= BODY_WINDOW_MAX {
          self.fill_body_window(rem).await?;
        }
        if self.recv.avail() >= rem {
          let frozen = self.recv.take_head(rem);
          self.rem = 0;
          self.mode = BodyMode::Empty;
          return Ok(Some(frozen));
        }
        let init_cap = rem.min(BODY_ALLOC_MAX);
        let mut out = LocalBufMut::with_shared_cap(init_cap);
        let avail = self.recv.avail();
        if avail > 0 {
          out.put_slice(self.recv.data());
          self.recv.consume(avail);
          self.rem -= avail as u64;
        }
        while self.rem > 0 {
          if out.remaining_mut() == 0 {
            let need = usize::try_from(self.rem)
              .unwrap_or(usize::MAX)
              .min(self.cfg.read_chunk().max(BODY_READ_MIN));
            out.reserve(need);
          }
          let start = out.len();
          let want = usize::try_from(self.rem)
            .unwrap_or(usize::MAX)
            .min(out.remaining_mut());
          let end = start.saturating_add(want).min(u32::MAX as usize);
          if end <= start {
            return Err(ReqError::H1(TXT_READ_WINDOW));
          }
          let cnt = read_into(&mut self.io, &mut out, start, end, self.read_timeout).await?;
          if cnt == 0 {
            self.eof = true;
            return Err(ReqError::UnexpectedEof);
          }
          self.rem = self.rem.saturating_sub(cnt as u64);
        }
        self.mode = BodyMode::Empty;
        Ok(Some(out.freeze()))
      }
      BodyMode::Chunked | BodyMode::Eof => Ok(None),
    }
  }

  /// Grows the read window until it holds `rem` body bytes.
  ///
  /// The window is reused across keep-alive messages, so a body of the same
  /// size as the previous one costs no allocation at all. The head split leaves
  /// `pos` at zero, so the retired prefix never needs compacting here.
  async fn fill_body_window(&mut self, rem: usize) -> Result<()> {
    while self.recv.avail() < rem {
      let need = rem - self.recv.avail();
      if self
        .recv
        .fill(&mut self.io, need, self.read_timeout)
        .await?
        == 0
      {
        self.eof = true;
        return Err(ReqError::UnexpectedEof);
      }
    }
    Ok(())
  }

  /// Encodes one request head directly into the reusable scratch buffer, sends
  /// it in full, and flushes the transport.
  pub(crate) async fn send_head_with<'a, I>(&mut self, spec: HeadSpec<'a, I>) -> Result<()>
  where
    I: IntoIterator<Item = (&'a str, &'a str)>,
  {
    let mut buf = mem::take(&mut self.tx_buf);
    buf.clear();
    if let Err(err) = encode_head_spec(&mut buf, spec) {
      self.tx_buf = buf;
      return Err(err);
    }
    let (res, buf) = self.io.write_all(buf).await;
    self.tx_buf = buf;
    res?;
    self.io.flush().await?;
    Ok(())
  }

  /// Encodes one request head directly into the reusable scratch buffer, writes
  /// head + body as a single scatter pair, and flushes the transport.
  pub(crate) async fn send_request_with<'a, I, B: IoBuf>(
    &mut self,
    spec: HeadSpec<'a, I>,
    body: B,
  ) -> Result<()>
  where
    I: IntoIterator<Item = (&'a str, &'a str)>,
  {
    let mut buf = mem::take(&mut self.tx_buf);
    buf.clear();
    if let Err(err) = encode_head_spec(&mut buf, spec) {
      self.tx_buf = buf;
      return Err(err);
    }
    let (res, _, pair) = self.io.write_vec_all(IoPair::new(buf, body)).await;
    self.tx_buf = pair.into_inner().0;
    res?;
    self.io.flush().await?;
    Ok(())
  }

  /// Sends one encoded head and flushes it.
  ///
  /// # Errors
  ///
  /// Forwards a transport failure.
  pub async fn write_head(&mut self, head: LocalBuf) -> Result<()> {
    write_head(&mut self.io, head).await
  }

  /// Sends one encoded head and one body in a single scattered write.
  ///
  /// # Errors
  ///
  /// Forwards a transport failure.
  pub async fn write_request<B: IoBuf>(&mut self, head: LocalBuf, body: B) -> Result<()> {
    write_request(&mut self.io, head, body).await
  }

  /// Fills the read window and records end of input.
  ///
  /// A head read never compacts, so the line cursor of the scan stays valid
  /// while the head spans several reads; a body read retires the consumed
  /// prefix first.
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
      return Err(ReqError::UnexpectedEof);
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
              return Err(ReqError::UnexpectedEof);
            }
            self.fill(true).await?;
          }
          if &self.recv.data()[..2] != b"\r\n" {
            return Err(ReqError::H1(TXT_BAD_CHUNK_END));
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
            return Err(ReqError::BodyTooLarge);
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
          return Err(ReqError::Smuggling(TXT_BARE_LF));
        }
        return Ok(lf);
      }
      if raw.len() > self.cfg.max_head_len() {
        return Err(ReqError::BodyTooLarge);
      }
      if self.eof {
        return Err(ReqError::UnexpectedEof);
      }
      self.fill(true).await?;
    }
  }
}

/// Validates one trailer field and rejects a framing field inside the section.
fn check_trailer_line(line: &[u8]) -> Result<()> {
  let field = field_split(line)?;
  if field.name.eq_ignore_ascii_case(b"content-length")
    || field.name.eq_ignore_ascii_case(b"transfer-encoding")
  {
    return Err(ReqError::Smuggling(TXT_TRAILER_FRAMING));
  }
  Ok(())
}

/// Parses a chunk-size line with an optional chunk extension.
fn parse_chunk_size(line: &[u8]) -> Result<u64> {
  let (hex, ext) = match line.iter().position(|&byte| byte == b';') {
    Some(idx) => (&line[..idx], Some(&line[idx + 1..])),
    None => (line, None),
  };
  if hex.is_empty() {
    return Err(ReqError::H1(TXT_BAD_CHUNK_SIZE));
  }
  let mut size = 0u64;
  for &byte in hex {
    let digit = match byte {
      b'0'..=b'9' => byte - b'0',
      b'a'..=b'f' => byte - b'a' + 10,
      b'A'..=b'F' => byte - b'A' + 10,
      _ => return Err(ReqError::H1(TXT_BAD_CHUNK_SIZE)),
    };
    size = size
      .checked_mul(16)
      .and_then(|cur| cur.checked_add(u64::from(digit)))
      .ok_or(ReqError::H1(TXT_CHUNK_OVERFLOW))?;
  }
  if let Some(ext) = ext
    && has_bad_field_ctl(ext)
  {
    return Err(ReqError::Smuggling(TXT_BAD_CHUNK_EXT));
  }
  Ok(size)
}
