//! Borrowed and owned halves of a [`UnixStream`].
//!
//! [`UnixStream::split`] hands out two views that borrow the stream, so
//! splitting allocates nothing and costs no reference count.
//! [`UnixStream::into_split`] hands out two values that each own a share of the
//! handle, which lets two tasks read and write at the same time without a lock
//! or an atomic: the last half dropped closes the descriptor through
//! [`SockDropGuard`].
//!
//! The shared half views of `hio_net` carry the driver and the handle, so this
//! module only adds the local receive and send path. One read and one write may
//! be outstanding at a time. The shared-reference implementations of the owned
//! halves exist so one task can read while another writes, not so two tasks can
//! park on the same direction, because the readiness layer keeps a single waiter
//! per direction.

use std::{rc::Rc, result::Result as StdResult};

pub(crate) use hio_net::SockDropGuard;
use hio_net::{BorrowedHalf, NetCore, OwnedHalf, ReuniteError, Reunited, forward_half};
use hio_trait::{
  AsDriverSock, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoResult, IoVecBuf,
  IoVecBufMut, Shutdown, UdsDriver,
};

use crate::stream::{UnixStream, vec_unsupported};

/// Borrowed read half of a [`UnixStream`].
pub struct ReadHalf<'a, D: UdsDriver> {
  /// Shared view of the core and the registered handle.
  half: BorrowedHalf<'a, D>,
}

impl<'a, D: UdsDriver> ReadHalf<'a, D> {
  /// Builds a read half over the given stream parts.
  #[inline]
  pub(crate) fn new(core: &'a NetCore<D>, sock: &'a D::Sock) -> Self {
    Self {
      half: BorrowedHalf::new(core, sock),
    }
  }

  /// Half-closes or fully closes the connection.
  ///
  /// # Errors
  ///
  /// Reports a failed shut-down call.
  pub async fn shutdown(&self, how: Shutdown) -> IoResult<()> {
    self
      .half
      .core()
      .driver()
      .uds_shutdown(self.half.sock(), how)
      .await
  }
}

impl<D: UdsDriver> AsyncReadRent for ReadHalf<'_, D> {
  async fn read<B: IoBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    self
      .half
      .core()
      .driver()
      .uds_recv(self.half.sock(), buf)
      .await
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (Err(vec_unsupported()), buf)
  }
}

forward_half!(D, ReadHalf<'_, D>, UdsDriver, half);

/// Borrowed write half of a [`UnixStream`].
pub struct WriteHalf<'a, D: UdsDriver> {
  /// Shared view of the core and the registered handle.
  half: BorrowedHalf<'a, D>,
}

impl<'a, D: UdsDriver> WriteHalf<'a, D> {
  /// Builds a write half over the given stream parts.
  #[inline]
  pub(crate) fn new(core: &'a NetCore<D>, sock: &'a D::Sock) -> Self {
    Self {
      half: BorrowedHalf::new(core, sock),
    }
  }

  /// Half-closes or fully closes the connection.
  ///
  /// # Errors
  ///
  /// Reports a failed shut-down call.
  pub async fn shutdown(&self, how: Shutdown) -> IoResult<()> {
    self
      .half
      .core()
      .driver()
      .uds_shutdown(self.half.sock(), how)
      .await
  }
}

impl<D: UdsDriver> AsyncWriteRent for WriteHalf<'_, D> {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    self
      .half
      .core()
      .driver()
      .uds_send(self.half.sock(), buf)
      .await
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    (Err(vec_unsupported()), buf)
  }

  async fn flush(&mut self) -> IoResult<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> IoResult<()> {
    WriteHalf::shutdown(self, Shutdown::Write).await
  }
}

forward_half!(D, WriteHalf<'_, D>, UdsDriver, half);

/// Owning read half of a [`UnixStream`].
pub struct OwnedReadHalf<D: UdsDriver> {
  /// Shared handle that closes when the last half drops.
  half: OwnedHalf<D>,
}

impl<D: UdsDriver> OwnedReadHalf<D> {
  /// Builds a read half over a shared guard.
  #[inline]
  pub(crate) fn new(guard: Rc<SockDropGuard<D>>) -> Self {
    Self {
      half: OwnedHalf::new(guard),
    }
  }

  /// Shared body of the plain read path, callable through a borrowed half.
  ///
  /// The driver is reached through a shared borrow, so the owned and the
  /// shared-reference impls of [`AsyncReadRent`] run this one body.
  async fn read_shared<B: IoBufMut>(&self, buf: B) -> BufResult<usize, B> {
    let half = &self.half;
    half.core().driver().uds_recv(half.sock(), buf).await
  }

  /// Shared body of the vector read path, callable through a borrowed half.
  async fn read_vec_shared<B: IoVecBufMut>(&self, buf: B) -> BufResult<usize, B> {
    (Err(vec_unsupported()), buf)
  }

  /// Half-closes or fully closes the connection.
  ///
  /// # Errors
  ///
  /// Reports a failed shut-down call.
  pub async fn shutdown(&self, how: Shutdown) -> IoResult<()> {
    let half = &self.half;
    half.core().driver().uds_shutdown(half.sock(), how).await
  }

  /// Rejoins this half with the write half of the same stream.
  ///
  /// # Errors
  ///
  /// Returns [`ReuniteError`] with both halves intact when they came from
  /// different streams.
  #[expect(
    clippy::type_complexity,
    reason = "the error keeps both halves so a mismatch loses neither side"
  )]
  pub fn reunite(
    self,
    wr: OwnedWriteHalf<D>,
  ) -> StdResult<UnixStream<D>, ReuniteError<OwnedReadHalf<D>, OwnedWriteHalf<D>>> {
    let Self { half: rd } = self;
    let OwnedWriteHalf { half: wr } = wr;
    match OwnedHalf::reunite(rd, wr) {
      Ok(Reunited { core, sock }) => Ok(UnixStream::from_raw_sock(core, sock)),
      Err((rd, wr)) => Err(ReuniteError {
        rd: OwnedReadHalf { half: rd },
        wr: OwnedWriteHalf { half: wr },
      }),
    }
  }
}

impl<D: UdsDriver> AsyncReadRent for OwnedReadHalf<D> {
  async fn read<B: IoBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    self.read_shared(buf).await
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    self.read_vec_shared(buf).await
  }
}

impl<D: UdsDriver> AsyncReadRent for &OwnedReadHalf<D> {
  async fn read<B: IoBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    self.read_shared(buf).await
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    self.read_vec_shared(buf).await
  }
}

forward_half!(D, OwnedReadHalf<D>, UdsDriver, half);

/// Owning write half of a [`UnixStream`].
pub struct OwnedWriteHalf<D: UdsDriver> {
  /// Shared handle that closes when the last half drops.
  half: OwnedHalf<D>,
}

impl<D: UdsDriver> OwnedWriteHalf<D> {
  /// Builds a write half over a shared guard.
  #[inline]
  pub(crate) fn new(guard: Rc<SockDropGuard<D>>) -> Self {
    Self {
      half: OwnedHalf::new(guard),
    }
  }

  /// Shared body of the plain send path, callable through a borrowed half.
  ///
  /// The driver is reached through a shared borrow, so the owned and the
  /// shared-reference impls of [`AsyncWriteRent`] run this one body.
  async fn write_shared<B: IoBuf>(&self, buf: B) -> BufResult<usize, B> {
    let half = &self.half;
    half.core().driver().uds_send(half.sock(), buf).await
  }

  /// Shared body of the vector send path, callable through a borrowed half.
  async fn write_vec_shared<B: IoVecBuf>(&self, buf: B) -> BufResult<usize, B> {
    (Err(vec_unsupported()), buf)
  }

  /// Half-closes or fully closes the connection.
  ///
  /// # Errors
  ///
  /// Reports a failed shut-down call.
  pub async fn shutdown(&self, how: Shutdown) -> IoResult<()> {
    let half = &self.half;
    half.core().driver().uds_shutdown(half.sock(), how).await
  }
}

impl<D: UdsDriver> AsyncWriteRent for OwnedWriteHalf<D> {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    self.write_shared(buf).await
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    self.write_vec_shared(buf).await
  }

  async fn flush(&mut self) -> IoResult<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> IoResult<()> {
    OwnedWriteHalf::shutdown(self, Shutdown::Write).await
  }
}

impl<D: UdsDriver> AsyncWriteRent for &OwnedWriteHalf<D> {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    self.write_shared(buf).await
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    self.write_vec_shared(buf).await
  }

  async fn flush(&mut self) -> IoResult<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> IoResult<()> {
    OwnedWriteHalf::shutdown(self, Shutdown::Write).await
  }
}

forward_half!(D, OwnedWriteHalf<D>, UdsDriver, half);
