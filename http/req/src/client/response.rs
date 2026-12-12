//! Response head, body streaming and collection.

use std::{
  fmt::{Debug, Formatter, Result as FmtResult},
  future::Future,
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut};
use hio_exec::{SystemClock, timeout as exec_timeout};
use hio_h2::hpack::HpackField;
use hio_trait::Clock;

use super::{
  ReqDriver,
  conn::{H1Lease, H2Sock},
  request::{HeaderPair, StatusCode},
};
use crate::{
  error::{ReqError, Result},
  h1::{Head, HeaderRef},
  h2::{H2Conn, H2Head, H2Stream, field_name, field_val},
};

/// Owned response head.
#[expect(
  clippy::large_enum_variant,
  reason = "H2Head inlines sixteen fields so a common header block never touches the heap; boxing it would add the per-response allocation this avoids"
)]
pub(super) enum HeadView {
  /// HTTP/1.1 head, stored inline with 8 inline header spans.
  H1(Head),
  /// HTTP/2 head.
  H2(H2Head),
}

impl HeadView {
  /// Number of regular fields in the head.
  fn field_cnt(&self) -> usize {
    match self {
      Self::H1(head) => head.field_cnt(),
      Self::H2(head) => head.field_li().len(),
    }
  }
}

/// Borrowed iterator over every field of a response head.
enum HeaderIter<'a> {
  /// Spans into the HTTP/1.1 backing buffer.
  H1 {
    /// Parsed head.
    head: &'a Head,
    /// Next span index.
    pos: usize,
  },
  /// Decoded HTTP/2 fields.
  H2 {
    /// Fields in wire order.
    field_li: &'a [HpackField],
    /// Next field index.
    pos: usize,
  },
}

impl<'a> HeaderIter<'a> {
  /// Starts an iterator over `head`.
  fn new(head: &'a HeadView) -> Self {
    match head {
      HeadView::H1(head) => Self::H1 { head, pos: 0 },
      HeadView::H2(head) => Self::H2 {
        field_li: head.field_li(),
        pos: 0,
      },
    }
  }
}

impl<'a> Iterator for HeaderIter<'a> {
  type Item = HeaderRef<'a>;

  fn next(&mut self) -> Option<Self::Item> {
    match self {
      Self::H1 { head, pos } => {
        let span = head.header_span_li().get(*pos)?;
        *pos += 1;
        // SAFETY: the H1 scanner built every span over `head.raw()` and
        // validated each name and value as UTF-8.
        Some(unsafe {
          HeaderRef {
            name: span.name_unchecked(head.raw()),
            val: span.value_unchecked(head.raw()),
          }
        })
      }
      Self::H2 { field_li, pos } => {
        let field = field_li.get(*pos)?;
        *pos += 1;
        Some(HeaderRef {
          name: field_name(field),
          val: field_val(field),
        })
      }
    }
  }

  fn size_hint(&self) -> (usize, Option<usize>) {
    let left = match self {
      Self::H1 { head, pos } => head.field_cnt() - pos,
      Self::H2 { field_li, pos } => field_li.len() - pos,
    };
    (left, Some(left))
  }
}

impl ExactSizeIterator for HeaderIter<'_> {}

/// Response body state.
pub(super) enum RespBody<D: ReqDriver, C: Clock + 'static = SystemClock> {
  /// HTTP/1.1 connection leased for the body.
  H1 {
    /// Leased connection (inlined to avoid per-request boxing on pooled hits).
    lease: H1Lease<D, C>,
    /// Whether the connection may carry another message.
    keep_alive: bool,
    /// Whether the body was drained.
    done: bool,
  },
  /// HTTP/2 stream of a multiplexed connection.
  H2 {
    /// Connection that keeps the stream alive.
    conn: Rc<H2Conn<H2Sock<D>>>,
    /// Stream handle.
    stream: H2Stream,
    /// Whether the body was drained.
    done: bool,
  },
}

/// Awaits one HTTP/2 read operation under an optional idle timeout.
///
/// When the timeout expires on a connection that has no other active stream or
/// received zero wire frames during the wait window, the connection itself is
/// closed so dead or post-sleep sockets are immediately evicted from the pool.
pub(super) async fn h2_read_timed<D: ReqDriver, T, F>(
  conn: &H2Conn<H2Sock<D>>,
  read_timeout: Option<Duration>,
  fut: F,
) -> Result<T>
where
  F: Future<Output = Result<T>>,
{
  let Some(dur) = read_timeout else {
    return fut.await;
  };
  let seq = conn.rx_seq();
  match exec_timeout(dur, fut).await {
    Ok(res) => res,
    Err(_) => {
      if !dur.is_zero() && (conn.active_cnt() <= 1 || conn.rx_seq() == seq) {
        conn.close();
      }
      Err(ReqError::Timeout)
    }
  }
}

/// Reads the next HTTP/2 body chunk under `read_timeout`, marking `done` at end or error.
async fn h2_next_chunk<D: ReqDriver>(
  conn: &H2Conn<H2Sock<D>>,
  stream: &mut H2Stream,
  done: &mut bool,
  read_timeout: Option<Duration>,
) -> Result<Option<LocalBuf>> {
  if *done {
    return Ok(None);
  }
  match h2_read_timed(conn, read_timeout, stream.next_chunk()).await {
    Ok(Some(chunk)) => Ok(Some(chunk)),
    Ok(None) => {
      *done = true;
      Ok(None)
    }
    Err(err) => {
      *done = true;
      Err(err)
    }
  }
}

impl<D: ReqDriver, C: Clock + 'static> RespBody<D, C> {
  /// Consumes the next body chunk, handing its bytes to `sink`.
  ///
  /// An HTTP/1.1 chunk is offered straight from the connection read window,
  /// because the window is reused by the next read, and retired right after
  /// the sink ran. An HTTP/2 chunk is the pooled frame block itself, so a sink
  /// that ignores it drains the body without a copy.
  async fn advance<F: FnOnce(&[u8])>(
    &mut self,
    sink: F,
    read_timeout: Option<Duration>,
  ) -> Result<bool> {
    match self {
      Self::H1 {
        lease,
        keep_alive,
        done,
      } => {
        if *done {
          return Ok(false);
        }
        let mut ended = false;
        let mut failure = None;
        {
          let Some(conn) = lease.conn_mut() else {
            *done = true;
            return Ok(false);
          };
          match conn.read_body_chunk().await {
            Ok(Some(body_chunk)) => {
              let cnt = body_chunk.len();
              sink(body_chunk);
              conn.consume_body(cnt);
            }
            Ok(None) => ended = true,
            Err(err) => failure = Some(err),
          }
        }
        if ended {
          *done = true;
          lease.release(*keep_alive);
        }
        if let Some(err) = failure {
          *done = true;
          lease.release(false);
          return Err(err);
        }
        Ok(!ended)
      }
      Self::H2 { conn, stream, done } => {
        match h2_next_chunk(conn, stream, done, read_timeout).await? {
          Some(chunk) => {
            sink(&chunk);
            Ok(true)
          }
          None => Ok(false),
        }
      }
    }
  }

  /// Appends the next body chunk to `out`, returning false once it ended.
  async fn append_next(
    &mut self,
    out: &mut LocalBufMut,
    read_timeout: Option<Duration>,
  ) -> Result<bool> {
    self
      .advance(|chunk| out.put_slice(chunk), read_timeout)
      .await
  }

  /// Discards the next body chunk, returning false once the body ended.
  async fn skip(&mut self, read_timeout: Option<Duration>) -> Result<bool> {
    self.advance(|_| {}, read_timeout).await
  }
}

/// Response of a [`Client`](super::Client) request.
pub struct Response<D: ReqDriver, C: Clock + 'static = SystemClock> {
  /// Status code.
  pub(super) status: StatusCode,
  /// Parsed head.
  pub(super) head: HeadView,
  /// Body state.
  pub(super) body: RespBody<D, C>,
  /// Per-read idle timeout for subsequent body reads.
  pub(super) read_timeout: Option<Duration>,
}

impl<D: ReqDriver, C: Clock + 'static> Response<D, C> {
  /// Response status.
  #[inline]
  pub const fn status(&self) -> StatusCode {
    self.status
  }

  /// Returns the per-read idle timeout applied to body reads.
  #[inline]
  pub const fn read_timeout(&self) -> Option<Duration> {
    self.read_timeout
  }

  /// Updates the per-read idle timeout for subsequent body reads.
  pub fn set_read_timeout(&mut self, timeout: Option<Duration>) {
    self.read_timeout = timeout;
    if let RespBody::H1 { lease, .. } = &mut self.body
      && let Some(conn) = lease.conn_mut()
    {
      conn.set_read_timeout(timeout);
    }
  }

  /// First value of the field named `name`, compared case-insensitively.
  pub fn header(&self, name: &str) -> Option<&str> {
    match &self.head {
      HeadView::H1(head) => head.header(name),
      HeadView::H2(head) => head.header_str(name),
    }
  }

  /// Every field in wire order.
  pub fn header_li(&self) -> impl Iterator<Item = HeaderRef<'_>> + '_ {
    HeaderIter::new(&self.head)
  }

  /// Owned copy of every field in wire order.
  pub(super) fn header_li_owned(&self) -> Vec<HeaderPair<'static>> {
    let mut out = Vec::with_capacity(self.head.field_cnt());
    out.extend(
      self
        .header_li()
        .map(|field| HeaderPair::owned(field.name, field.val)),
    );
    out
  }

  /// Returns the next body chunk, or `None` once the body ended.
  ///
  /// An HTTP/2 chunk is the pooled frame block itself, so it costs no copy. An
  /// HTTP/1.1 chunk is copied out of the connection read window because the
  /// window is reused by the next read.
  ///
  /// The future is not cancellation-safe on HTTP/1.1: dropping it while a
  /// transport read is in flight poisons the connection read window, and the
  /// connection then reports `ConnectionAborted` and must be closed.
  ///
  /// # Errors
  ///
  /// Returns a framing, transport or stream failure.
  pub async fn chunk_managed(&mut self) -> Result<Option<LocalBuf>> {
    if let RespBody::H2 { conn, stream, done } = &mut self.body {
      return h2_next_chunk(conn, stream, done, self.read_timeout).await;
    }
    let mut out = LocalBufMut::new();
    Ok(
      self
        .body
        .append_next(&mut out, self.read_timeout)
        .await?
        .then(|| out.freeze()),
    )
  }

  /// Collects the whole body into one buffer.
  ///
  /// The buffer is grown in place, so an HTTP/1.1 body is copied once instead
  /// of once into a chunk and once into the collection.
  ///
  /// The future is not cancellation-safe on HTTP/1.1: dropping it while a
  /// transport read is in flight poisons the connection read window, and the
  /// connection then reports `ConnectionAborted` and must be closed.
  ///
  /// # Errors
  ///
  /// Returns the first body failure.
  pub async fn into_buf(mut self) -> Result<LocalBuf> {
    match &mut self.body {
      RespBody::H1 {
        lease,
        keep_alive,
        done,
      } => {
        if !*done && let Some(conn) = lease.conn_mut() {
          match conn.try_take_body_buf().await {
            Ok(Some(buf)) => {
              *done = true;
              lease.release(*keep_alive);
              return Ok(buf);
            }
            Ok(None) => {}
            Err(err) => {
              *done = true;
              lease.release(false);
              return Err(err);
            }
          }
        }
      }
      RespBody::H2 { conn, stream, done } => {
        let Some(first) = h2_next_chunk(conn, stream, done, self.read_timeout).await? else {
          return Ok(LocalBuf::new());
        };
        let Some(second) = h2_next_chunk(conn, stream, done, self.read_timeout).await? else {
          return Ok(first);
        };
        let mut out = LocalBufMut::with_shared_cap(first.len() + second.len());
        out.put_slice(&first);
        out.put_slice(&second);
        while let Some(chunk) = h2_next_chunk(conn, stream, done, self.read_timeout).await? {
          out.put_slice(&chunk);
        }
        return Ok(out.freeze());
      }
    }
    let mut out = LocalBufMut::new();
    while self.body.append_next(&mut out, self.read_timeout).await? {}
    Ok(out.freeze())
  }

  /// Decodes the whole body as JSON.
  ///
  /// # Errors
  ///
  /// Returns a body failure or a `sonic-rs` decoding failure.
  #[cfg(feature = "json")]
  pub async fn json<T>(self) -> Result<T>
  where
    T: for<'de> sonic_rs::Deserialize<'de>,
  {
    let buf = self.into_buf().await?;
    Ok(sonic_rs::from_slice(buf.as_slice())?)
  }

  /// Discards the remaining body.
  ///
  /// Dropping the response would close the connection; draining it lets the
  /// connection return to the pool. A dropped drain future poisons the HTTP/1.1
  /// read window, so the caller must close the connection instead of pooling it.
  pub(super) async fn drain(&mut self) -> Result<()> {
    while self.body.skip(self.read_timeout).await? {}
    Ok(())
  }
}

impl<D: ReqDriver, C: Clock + 'static> Debug for Response<D, C> {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("Response")
      .field("status", &self.status)
      .field("header_cnt", &self.head.field_cnt())
      .finish()
  }
}
