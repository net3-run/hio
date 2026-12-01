//! Owning read and write halves of a split stream.
//!
//! Both halves share one TLS state and two single-core locks, one per
//! direction, so a read and a write run at the same time without ever borrowing
//! the state machine across an `.await`.

use std::rc::Rc;

use hio_trait::{
  AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoResult, IoVecBuf, IoVecBufMut,
};

use super::{
  drive::{SplitIo, SplitShared},
  handshake::{flush_via, shutdown_via},
  rw::{read_vec_via, read_via, write_vec_via, write_via},
};

/// Emits the accessors both halves of a split stream expose.
///
/// The read half and the write half wrap the same shared state, so the methods
/// that read it are written once here instead of twice.
macro_rules! half_accessor {
  () => {
    /// Whether record protection moved into the kernel.
    #[inline]
    pub fn is_ktls_offloaded(&self) -> bool {
      self.shared.core.borrow().kernel()
    }

    /// Bytes the userspace TLS machine still occupies, or zero after offload.
    #[inline]
    pub fn user_tls_size(&self) -> usize {
      self.shared.core.borrow().user_tls_size()
    }

    /// Application protocol the handshake negotiated.
    ///
    /// The halves answer from the one-byte tag recorded at the end of the
    /// handshake, so this works without the rustls machine. A protocol outside
    /// `h2` and `http/1.1` reads `None` here; the whole stream reported it before
    /// the split.
    #[inline]
    pub fn alpn_protocol(&self) -> Option<&[u8]> {
      self.shared.core.borrow().alpn.as_slice()
    }

    /// Borrows the shared driver.
    #[inline]
    fn driver(&self) -> SplitIo<'_, R, W> {
      SplitIo {
        shared: &*self.shared,
      }
    }
  };
}

/// Owning read half of a [`TlsStream`](super::TlsStream).
///
/// The half shares the TLS state and both transport directions with its write
/// counterpart, so a read and a write make progress at the same time. Only one
/// transfer at a time uses each direction; the locks queue the rest.
pub struct TlsReadHalf<R: AsyncReadRent, W: AsyncWriteRent> {
  /// State shared with the write counterpart.
  shared: Rc<SplitShared<R, W>>,
}

impl<R: AsyncReadRent, W: AsyncWriteRent> TlsReadHalf<R, W> {
  /// Builds a read half over the shared state.
  #[inline]
  pub(super) fn new(shared: Rc<SplitShared<R, W>>) -> Self {
    Self { shared }
  }

  half_accessor!();
}

impl<R: AsyncReadRent, W: AsyncWriteRent> AsyncReadRent for TlsReadHalf<R, W> {
  async fn read<B: IoBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    read_via(self.driver(), buf).await
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    read_vec_via(self.driver(), buf).await
  }
}

/// Owning write half of a [`TlsStream`](super::TlsStream).
pub struct TlsWriteHalf<R: AsyncReadRent, W: AsyncWriteRent> {
  /// State shared with the read counterpart.
  shared: Rc<SplitShared<R, W>>,
}

impl<R: AsyncReadRent, W: AsyncWriteRent> TlsWriteHalf<R, W> {
  /// Builds a write half over the shared state.
  #[inline]
  pub(super) fn new(shared: Rc<SplitShared<R, W>>) -> Self {
    Self { shared }
  }

  half_accessor!();
}

impl<R: AsyncReadRent, W: AsyncWriteRent> AsyncWriteRent for TlsWriteHalf<R, W> {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    write_via(self.driver(), buf).await
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    write_vec_via(self.driver(), buf).await
  }

  async fn flush(&mut self) -> IoResult<()> {
    flush_via(self.driver()).await.map_err(Into::into)
  }

  async fn shutdown(&mut self) -> IoResult<()> {
    shutdown_via(self.driver()).await.map_err(Into::into)
  }
}
