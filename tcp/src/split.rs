//! Borrowed and owned halves of a [`TcpStream`].
//!
//! [`TcpStream::split`] hands out two views that borrow the stream, so
//! splitting allocates nothing and costs no reference count. [`TcpStream::into_split`]
//! hands out two values that each own a share of the handle, which lets two
//! tasks read and write at the same time without a lock or an atomic: the last
//! half dropped closes the descriptor through [`SockDropGuard`].
//!
//! The shared half views of `hio_net` carry the driver and the handle, so this
//! module only adds the receive window and the TCP send path.
//!
//! A read half never holds its receive window across an `.await`, so a
//! cancelled read cannot leave the cell locked. One read and one write may be
//! outstanding at a time: the shared-reference implementations exist so one
//! task can read while another writes, not so two tasks can park on the same
//! direction, because the readiness layer keeps a single waiter per direction.
//!
//! [`AsyncWriteRent::write`] on every half always takes the plain send path;
//! the inherent `write_zc` selects zero copy for payloads of at least
//! [`crate::SEND_ZC_THRESHOLD`] bytes.

use std::{cell::RefCell, net::SocketAddr, rc::Rc};

pub(crate) use hio_net::SockDropGuard;
use hio_net::{
  BorrowedHalf, NetCore, OwnedHalf, ReuniteError, Reunited, forward_half, read_half_impl,
  write_half_impl,
};
use hio_trait::{
  AsDriverSock, AsKtlsFd, AsyncReadManaged, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf,
  IoBufMut, IoResult, IoVecBuf, IoVecBufMut, KtlsKey, Shutdown, TcpDriver,
};

use crate::stream::{
  RxSlot, TcpStream, consume_pending, drain_pending, fill_window, local_addr_of, peer_addr_of,
  pending_vec_err, recv_managed_of, send_adaptive, window_pending,
};

/// Emits the address lookups shared by the four TCP halves.
///
/// Every half reaches the registered handle through the same `half` field, so
/// the two lookups are written once instead of four times.
macro_rules! tcp_addr {
  ($($ty:ty),+ $(,)?) => {
    $(
      impl<D: TcpDriver> $ty {
        /// Local address of the connection.
        ///
        /// # Errors
        ///
        /// Reports a failed lookup.
        #[inline]
        pub fn local_addr(&self) -> IoResult<SocketAddr> {
          local_addr_of(self.half.core(), self.half.sock())
        }

        /// Peer address of the connection.
        ///
        /// # Errors
        ///
        /// Reports a failed lookup.
        #[inline]
        pub fn peer_addr(&self) -> IoResult<SocketAddr> {
          peer_addr_of(self.half.core(), self.half.sock())
        }
      }
    )+
  };
}

/// Emits the managed receive shared by the two TCP read halves.
macro_rules! tcp_recv_managed {
  ($($ty:ty),+ $(,)?) => {
    $(
      impl<D: TcpDriver> $ty {
        /// Receives one managed block rented from the core pool.
        ///
        /// # Errors
        ///
        /// Reports an exhausted pool or a failed receive.
        ///
        /// A window left pending by [`AsyncReadManaged::fill_buf`] is not
        /// consulted here, so drain it before mixing the two receive styles.
        pub async fn recv_managed(&self) -> IoResult<D::ManagedBuf> {
          recv_managed_of(self.half.core(), self.half.sock()).await
        }
      }
    )+
  };
}

/// Emits the zero-copy opt-in shared by the two TCP write halves.
macro_rules! tcp_write_zc {
  ($($ty:ty),+ $(,)?) => {
    $(
      impl<D: TcpDriver> $ty {
        /// Sends `buf`, taking the zero-copy path for payloads of at least
        /// [`crate::SEND_ZC_THRESHOLD`] bytes and the plain send path below it.
        ///
        /// [`AsyncWriteRent::write`] always takes the plain send path; this
        /// method is the opt-in for large payloads.
        ///
        /// # Errors
        ///
        /// Returns the transport failure beside the untouched buffer.
        pub async fn write_zc<B: IoBuf>(&self, buf: B) -> BufResult<usize, B> {
          send_adaptive(self.half.core().driver(), self.half.sock(), buf).await
        }
      }
    )+
  };
}

/// Emits the shut-down path shared by the two TCP write halves.
macro_rules! tcp_shutdown {
  ($($ty:ty),+ $(,)?) => {
    $(
      impl<D: TcpDriver> $ty {
        /// Half-closes or fully closes the connection.
        ///
        /// # Errors
        ///
        /// Reports a failed shut-down call.
        pub async fn shutdown(&self, how: Shutdown) -> IoResult<()> {
          let half = &self.half;
          half.core().driver().tcp_shutdown(half.sock(), how).await
        }
      }
    )+
  };
}

/// Borrowed read half of a [`TcpStream`].
pub struct ReadHalf<'a, D: TcpDriver> {
  /// Shared view of the core and the registered handle.
  half: BorrowedHalf<'a, D>,
  /// Receive window slot shared with the write half through the stream.
  rx: &'a mut RxSlot<D>,
}

impl<'a, D: TcpDriver> ReadHalf<'a, D> {
  /// Builds a read half over the given stream parts.
  #[inline]
  pub(crate) fn new(core: &'a NetCore<D>, sock: &'a D::Sock, rx: &'a mut RxSlot<D>) -> Self {
    Self {
      half: BorrowedHalf::new(core, sock),
      rx,
    }
  }

  /// Drains a pending managed window, then receives into `buf`.
  async fn read_impl<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    if let Some(cnt) = drain_pending(self.rx, &mut buf) {
      return (Ok(cnt), buf);
    }
    self
      .half
      .core()
      .driver()
      .tcp_recv(self.half.sock(), buf)
      .await
  }

  /// Vector receive, rejected while a managed window is still pending.
  async fn read_vec_impl<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    if window_pending(self.rx) {
      return (Err(pending_vec_err()), buf);
    }
    self
      .half
      .core()
      .driver()
      .tcp_recv_vec(self.half.sock(), buf)
      .await
  }
}

impl<D: TcpDriver> AsyncReadManaged for ReadHalf<'_, D> {
  async fn fill_buf(&mut self) -> IoResult<&[u8]> {
    fill_window(self.rx, self.half.core(), self.half.sock()).await
  }

  fn consume(&mut self, amt: usize) {
    consume_pending(self.rx, amt);
  }
}

forward_half!(D, ReadHalf<'_, D>, TcpDriver, half, ktls);

/// Borrowed write half of a [`TcpStream`].
pub struct WriteHalf<'a, D: TcpDriver> {
  /// Shared view of the core and the registered handle.
  half: BorrowedHalf<'a, D>,
}

impl<'a, D: TcpDriver> WriteHalf<'a, D> {
  /// Builds a write half over the given stream parts.
  #[inline]
  pub(crate) fn new(core: &'a NetCore<D>, sock: &'a D::Sock) -> Self {
    Self {
      half: BorrowedHalf::new(core, sock),
    }
  }

  /// Plain send path; [`AsyncWriteRent::write`] always takes it.
  async fn write_impl<B: IoBuf>(&self, buf: B) -> BufResult<usize, B> {
    self
      .half
      .core()
      .driver()
      .tcp_send(self.half.sock(), buf)
      .await
  }

  /// Vector send path.
  async fn write_vec_impl<B: IoVecBuf>(&self, buf: B) -> BufResult<usize, B> {
    self
      .half
      .core()
      .driver()
      .tcp_send_vec(self.half.sock(), buf)
      .await
  }
}

forward_half!(D, WriteHalf<'_, D>, TcpDriver, half, ktls);

/// Owning read half of a [`TcpStream`].
pub struct OwnedReadHalf<D: TcpDriver> {
  /// Receive window slot moved out of the stream.
  ///
  /// Declared before the handle so the window block returns to the pool before
  /// the last share can release the core that owns that pool.
  rx: RefCell<RxSlot<D>>,
  /// Shared handle that closes when the last half drops.
  half: OwnedHalf<D>,
}

impl<D: TcpDriver> OwnedReadHalf<D> {
  /// Builds a read half over a shared guard.
  #[inline]
  pub(crate) fn new(guard: Rc<SockDropGuard<D>>, rx: RxSlot<D>) -> Self {
    Self {
      rx: RefCell::new(rx),
      half: OwnedHalf::new(guard),
    }
  }

  /// Rejoins this half with the write half of the same stream.
  ///
  /// The pending receive window moves into the rebuilt stream.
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
  ) -> Result<TcpStream<D>, ReuniteError<OwnedReadHalf<D>, OwnedWriteHalf<D>>> {
    let Self { half: rd, rx } = self;
    let OwnedWriteHalf { half: wr } = wr;
    match OwnedHalf::reunite(rd, wr) {
      Ok(Reunited { core, sock }) => Ok(TcpStream::from_window(core, sock, rx.into_inner())),
      Err((rd, wr)) => Err(ReuniteError {
        rd: OwnedReadHalf { half: rd, rx },
        wr: OwnedWriteHalf { half: wr },
      }),
    }
  }
}

impl<D: TcpDriver> OwnedReadHalf<D> {
  /// Shared body of the plain read path, callable through a borrowed half.
  ///
  /// The window slot is taken through the cell instead of `get_mut`, so the
  /// owned and the shared-reference impls run this one body.
  async fn read_shared<B: IoBufMut>(&self, mut buf: B) -> BufResult<usize, B> {
    let pending = {
      let mut rx = self.rx.borrow_mut();
      drain_pending(&mut rx, &mut buf)
    };
    if let Some(cnt) = pending {
      return (Ok(cnt), buf);
    }
    let half = &self.half;
    half.core().driver().tcp_recv(half.sock(), buf).await
  }

  /// Shared body of the vector read path, callable through a borrowed half.
  async fn read_vec_shared<B: IoVecBufMut>(&self, buf: B) -> BufResult<usize, B> {
    if window_pending(&self.rx.borrow()) {
      return (Err(pending_vec_err()), buf);
    }
    let half = &self.half;
    half.core().driver().tcp_recv_vec(half.sock(), buf).await
  }
}

impl<D: TcpDriver> AsyncReadManaged for OwnedReadHalf<D> {
  async fn fill_buf(&mut self) -> IoResult<&[u8]> {
    fill_window(self.rx.get_mut(), self.half.core(), self.half.sock()).await
  }

  fn consume(&mut self, amt: usize) {
    consume_pending(self.rx.get_mut(), amt);
  }
}

forward_half!(D, OwnedReadHalf<D>, TcpDriver, half, ktls);

/// Owning write half of a [`TcpStream`].
pub struct OwnedWriteHalf<D: TcpDriver> {
  /// Shared handle that closes when the last half drops.
  half: OwnedHalf<D>,
}

impl<D: TcpDriver> OwnedWriteHalf<D> {
  /// Shared body of the plain send path, callable through a borrowed half.
  ///
  /// The driver is reached through a shared borrow, so the owned and the
  /// shared-reference impls of [`AsyncWriteRent`] run this one body.
  async fn write_shared<B: IoBuf>(&self, buf: B) -> BufResult<usize, B> {
    let half = &self.half;
    half.core().driver().tcp_send(half.sock(), buf).await
  }

  /// Shared body of the vector send path, callable through a borrowed half.
  async fn write_vec_shared<B: IoVecBuf>(&self, buf: B) -> BufResult<usize, B> {
    let half = &self.half;
    half.core().driver().tcp_send_vec(half.sock(), buf).await
  }

  /// Builds a write half over a shared guard.
  #[inline]
  pub(crate) fn new(guard: Rc<SockDropGuard<D>>) -> Self {
    Self {
      half: OwnedHalf::new(guard),
    }
  }
}

forward_half!(D, OwnedWriteHalf<D>, TcpDriver, half, ktls);

tcp_addr!(
  ReadHalf<'_, D>,
  WriteHalf<'_, D>,
  OwnedReadHalf<D>,
  OwnedWriteHalf<D>
);
tcp_recv_managed!(ReadHalf<'_, D>, OwnedReadHalf<D>);
tcp_write_zc!(WriteHalf<'_, D>, OwnedWriteHalf<D>);
tcp_shutdown!(WriteHalf<'_, D>, OwnedWriteHalf<D>);

read_half_impl! {
  driver = D: TcpDriver;
  ReadHalf<'_, D> => read_impl, read_vec_impl,
  OwnedReadHalf<D> => read_shared, read_vec_shared,
  &OwnedReadHalf<D> => read_shared, read_vec_shared,
}

write_half_impl! {
  driver = D: TcpDriver;
  WriteHalf<'_, D> => write_impl, write_vec_impl, WriteHalf,
  OwnedWriteHalf<D> => write_shared, write_vec_shared, OwnedWriteHalf,
  &OwnedWriteHalf<D> => write_shared, write_vec_shared, OwnedWriteHalf,
}
