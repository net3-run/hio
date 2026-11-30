//! Socket guards and split-half infrastructure shared by the stream protocols.
//!
//! A split stream hands out either a [`BorrowedHalf`], which names the core and
//! the registered handle of the stream it was split from, or an [`OwnedHalf`],
//! which keeps one share of the [`SockDropGuard`] and closes the handle once the
//! last share is dropped. Both views forward the driver bridge and the offload
//! view, so a protocol layer only adds its own read or write path.

use alloc::rc::Rc;
use core::{
  error::Error,
  fmt::{Debug, Display, Formatter, Result as FmtResult},
};

use hio_trait::{AsDriverSock, AsKtlsFd, IoResult, KtlsKey, NetDriver};

use crate::{NetCore, OwnedSock};

/// Implements the driver bridge of a split half by delegating to its field.
///
/// A protocol crate names the half's driver type parameter, the half type, its
/// driver bound and the field that holds the shared [`BorrowedHalf`] or
/// [`OwnedHalf`]. The `ktls` arm also forwards the offload view, which keeps the
/// four half types of a protocol from repeating the same four forwarding
/// methods.
///
/// The expansion resolves these names at the call site, so the invoking module
/// must have `Rc` and `AsDriverSock` in scope; the `ktls` arm additionally needs
/// `AsKtlsFd`, `KtlsKey` and `IoResult`.
#[doc(hidden)]
#[macro_export]
macro_rules! forward_half {
  ($d:ident, $ty:ty, $bound:path, $field:ident) => {
    impl<$d: $bound> AsDriverSock<$d> for $ty {
      #[inline]
      fn driver(&self) -> &Rc<$d> {
        self.$field.core().driver_rc()
      }

      #[inline]
      fn driver_sock(&self) -> &$d::Sock {
        self.$field.sock()
      }
    }
  };
  ($d:ident, $ty:ty, $bound:path, $field:ident, ktls) => {
    $crate::forward_half!($d, $ty, $bound, $field);

    impl<$d: $bound> AsKtlsFd for $ty
    where
      $d::Sock: AsKtlsFd,
    {
      #[inline]
      fn ktls_raw_fd(&self) -> Option<i32> {
        AsKtlsFd::ktls_raw_fd(self.$field.sock())
      }

      #[inline]
      fn install_ktls(&self, tx: &KtlsKey, rx: &KtlsKey) -> IoResult<()> {
        AsKtlsFd::install_ktls(self.$field.sock(), tx, rx)
      }
    }
  };
}

/// Implements the rent read/write traits of every half of one split stream.
///
/// The borrowed and owning halves of a protocol differ only in the driver call
/// their bodies make: `recv`/`send` under TCP, `uds_recv`/`uds_send` under UDS.
/// The six trait impls that forward a call to those bodies are identical, so a
/// protocol crate keeps the bodies and lets this macro write the forwarding.
///
/// The invoking module names the driver type parameter and bound, the six half
/// types, the inherent body methods, and the two write-half type names used to
/// disambiguate the inherent `shutdown` from the trait one. It must also have
/// `AsyncReadRent`, `AsyncWriteRent`, `BufResult`, `IoBuf`, `IoBufMut`,
/// `IoVecBuf`, `IoVecBufMut`, `IoResult` and `Shutdown` in scope.
///
/// The invocation must sit in the module that defines the body methods, which
/// must not carry the trait method's name (`read = read` would recurse).
/// Bodies may differ beyond the driver call: TCP drains its pending managed
/// window before a read and rejects a vector read while one is pending, while
/// UDS reports both vector paths as unsupported.
#[doc(hidden)]
#[macro_export]
macro_rules! split_io {
  (
    driver = $d:ident : $bound:path;
    read_half = $rd:ty;
    write_half = $wr:ty;
    write_name = $wr_name:ident;
    owned_read = $ord:ty;
    owned_read_ref = $ord_ref:ty;
    owned_write = $owr:ty;
    owned_write_ref = $owr_ref:ty;
    owned_write_name = $owr_name:ident;
    read = $read:ident;
    read_vec = $read_vec:ident;
    write = $write:ident;
    write_vec = $write_vec:ident;
    shared_read = $sread:ident;
    shared_read_vec = $sread_vec:ident;
    shared_write = $swrite:ident;
    shared_write_vec = $swrite_vec:ident;
  ) => {
    impl<$d: $bound> AsyncReadRent for $rd {
      async fn read<B: IoBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
        self.$read(buf).await
      }

      async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
        self.$read_vec(buf).await
      }
    }

    impl<$d: $bound> AsyncWriteRent for $wr {
      async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
        self.$write(buf).await
      }

      async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
        self.$write_vec(buf).await
      }

      async fn flush(&mut self) -> IoResult<()> {
        Ok(())
      }

      async fn shutdown(&mut self) -> IoResult<()> {
        $wr_name::shutdown(self, Shutdown::Write).await
      }
    }

    impl<$d: $bound> AsyncReadRent for $ord {
      async fn read<B: IoBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
        self.$sread(buf).await
      }

      async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
        self.$sread_vec(buf).await
      }
    }

    impl<$d: $bound> AsyncReadRent for $ord_ref {
      async fn read<B: IoBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
        self.$sread(buf).await
      }

      async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
        self.$sread_vec(buf).await
      }
    }

    impl<$d: $bound> AsyncWriteRent for $owr {
      async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
        self.$swrite(buf).await
      }

      async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
        self.$swrite_vec(buf).await
      }

      async fn flush(&mut self) -> IoResult<()> {
        Ok(())
      }

      async fn shutdown(&mut self) -> IoResult<()> {
        $owr_name::shutdown(self, Shutdown::Write).await
      }
    }

    impl<$d: $bound> AsyncWriteRent for $owr_ref {
      async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
        self.$swrite(buf).await
      }

      async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
        self.$swrite_vec(buf).await
      }

      async fn flush(&mut self) -> IoResult<()> {
        Ok(())
      }

      async fn shutdown(&mut self) -> IoResult<()> {
        $owr_name::shutdown(self, Shutdown::Write).await
      }
    }
  };
}

/// Message of a guard whose handle was already released.
const TXT_GUARD: &str = "split guard released its socket with a live half";

/// Message of a reunion between halves of different streams.
const TXT_REUNITE: &str = "socket halves belong to different streams and cannot be reunited";

/// Owning guard that closes a handle once the last half is dropped.
pub struct SockDropGuard<D: NetDriver> {
  /// Owned handle, taken out by [`SockDropGuard::release`].
  inner: Option<OwnedSock<D>>,
}

impl<D: NetDriver> SockDropGuard<D> {
  /// Takes ownership of `sock` and the core that drives it.
  #[inline]
  pub fn new(core: NetCore<D>, sock: D::Sock) -> Self {
    Self {
      inner: Some(OwnedSock::new(core, sock)),
    }
  }

  /// Wraps `core` and `sock` in one guard with a share for each half.
  ///
  /// The two shares are handed to the read and the write half, and they are
  /// the only owners of the guard, so [`SockDropGuard::reunite_pair`] can take
  /// the payload back once both are joined.
  #[inline]
  pub fn split_pair(core: NetCore<D>, sock: D::Sock) -> (Rc<Self>, Rc<Self>) {
    let rd = Rc::new(Self::new(core, sock));
    let wr = Rc::clone(&rd);
    (rd, wr)
  }

  /// Takes the core and handle back from the two shares of one guard.
  ///
  /// The shares must come from one [`SockDropGuard::split_pair`] call. Every
  /// failure hands both shares back untouched in the error, so the caller can
  /// rebuild both halves and report the mismatch: shares of two different
  /// guards fail the pointer check, an external strong `Rc` clone of either
  /// share keeps the guard alive, and a guard emptied through
  /// [`SockDropGuard::release`] has no payload left to hand back.
  pub fn reunite_pair(rd: Rc<Self>, wr: Rc<Self>) -> Result<Reunited<D>, SplitMismatch<D>> {
    // Only the two halves owning one guard can be merged; any extra strong
    // share (or a foreign guard) leaves the payload out of reach.
    if !Rc::ptr_eq(&rd, &wr) || Rc::strong_count(&rd) != 2 {
      return Err(SplitMismatch { rd, wr });
    }
    // The two halves are the only owners, so dropping the write share leaves
    // the read share as the last one and the unwrap below cannot fail.
    drop(wr);
    let mut guard = match Rc::try_unwrap(rd) {
      Ok(guard) => guard,
      // The count check above proved this arm unreachable; hand back two shares
      // of the same guard instead of panicking so the caller can retry.
      Err(rd) => {
        return Err(SplitMismatch {
          rd: Rc::clone(&rd),
          wr: rd,
        });
      }
    };
    match guard.release() {
      Some(reunited) => Ok(reunited),
      // The payload was already taken; report the mismatch over the empty
      // guard so neither half is lost.
      None => {
        let guard = Rc::new(guard);
        Err(SplitMismatch {
          rd: Rc::clone(&guard),
          wr: guard,
        })
      }
    }
  }

  /// Borrows the guard payload.
  #[inline]
  fn payload(&self) -> &OwnedSock<D> {
    // A half always outlives its own share of the guard, so the payload is
    // still present while any half can reach it.
    self.inner.as_ref().expect(TXT_GUARD)
  }

  /// Driver and pools of the owning core.
  #[inline]
  pub fn core(&self) -> &NetCore<D> {
    self.payload().core()
  }

  /// Registered handle.
  #[inline]
  pub fn sock(&self) -> &D::Sock {
    self.payload().sock()
  }

  /// Takes the handle and core back, leaving the guard empty.
  #[inline]
  pub fn release(&mut self) -> Option<Reunited<D>> {
    self.inner.take().map(|owned| {
      let (core, sock) = owned.into_parts();
      Reunited { core, sock }
    })
  }

  /// Consumes the guard on a successful path and returns its live payload.
  ///
  /// # Panics
  ///
  /// Panics only when the guard payload was already taken through
  /// [`SockDropGuard::release`], which a freshly owned guard never does.
  #[inline]
  pub fn into_parts(mut self) -> Reunited<D> {
    self.release().expect(TXT_GUARD)
  }
}

/// Forwards the driver bridge to the owned handle.
impl<D: NetDriver> AsDriverSock<D> for SockDropGuard<D> {
  #[inline]
  fn driver(&self) -> &Rc<D> {
    self.payload().driver()
  }

  #[inline]
  fn driver_sock(&self) -> &D::Sock {
    self.payload().sock()
  }
}

/// Forwards the offload view to the owned handle.
impl<D: NetDriver> AsKtlsFd for SockDropGuard<D>
where
  D::Sock: AsKtlsFd,
{
  #[inline]
  fn ktls_raw_fd(&self) -> Option<i32> {
    self.payload().ktls_raw_fd()
  }

  #[inline]
  fn install_ktls(&self, tx: &KtlsKey, rx: &KtlsKey) -> IoResult<()> {
    self.payload().install_ktls(tx, rx)
  }
}

/// Borrowed view of one half of a split stream.
///
/// The view names the core and the registered handle of the stream it was split
/// from, so splitting borrows without allocating and without touching a
/// reference count. A protocol layer wraps it and adds its own read or write
/// path; the driver bridge and the offload view are shared here.
pub struct BorrowedHalf<'a, D: NetDriver> {
  /// Driver and pools of the owning core.
  core: &'a NetCore<D>,
  /// Registered handle shared with the other half.
  sock: &'a D::Sock,
}

impl<'a, D: NetDriver> BorrowedHalf<'a, D> {
  /// Builds a borrowed half over one stream's parts.
  #[inline]
  pub fn new(core: &'a NetCore<D>, sock: &'a D::Sock) -> Self {
    Self { core, sock }
  }

  /// Driver and pools of the owning core.
  #[inline]
  pub fn core(&self) -> &'a NetCore<D> {
    self.core
  }

  /// Registered handle shared with the other half.
  #[inline]
  pub fn sock(&self) -> &'a D::Sock {
    self.sock
  }
}

/// Forwards the driver bridge to the borrowed stream parts.
impl<D: NetDriver> AsDriverSock<D> for BorrowedHalf<'_, D> {
  #[inline]
  fn driver(&self) -> &Rc<D> {
    self.core.driver_rc()
  }

  #[inline]
  fn driver_sock(&self) -> &D::Sock {
    self.sock
  }
}

/// Forwards the offload view to the borrowed handle.
impl<D: NetDriver> AsKtlsFd for BorrowedHalf<'_, D>
where
  D::Sock: AsKtlsFd,
{
  #[inline]
  fn ktls_raw_fd(&self) -> Option<i32> {
    self.sock.ktls_raw_fd()
  }

  #[inline]
  fn install_ktls(&self, tx: &KtlsKey, rx: &KtlsKey) -> IoResult<()> {
    self.sock.install_ktls(tx, rx)
  }
}

/// Owning share of one half of a split stream.
///
/// The share keeps the guard alive, so the handle stays open while either half
/// is reachable and is released once the last share drops.
pub struct OwnedHalf<D: NetDriver> {
  /// Shared handle that closes when the last half drops.
  guard: Rc<SockDropGuard<D>>,
}

impl<D: NetDriver> OwnedHalf<D> {
  /// Builds an owning half over one share of a split guard.
  #[inline]
  pub fn new(guard: Rc<SockDropGuard<D>>) -> Self {
    Self { guard }
  }

  /// Driver and pools of the owning core.
  #[inline]
  pub fn core(&self) -> &NetCore<D> {
    self.guard.core()
  }

  /// Registered handle shared with the other half.
  #[inline]
  pub fn sock(&self) -> &D::Sock {
    self.guard.sock()
  }

  /// Rejoins two shares of one stream, handing both back on a mismatch.
  ///
  /// The shares must come from one [`SockDropGuard::split_pair`] call; a
  /// mismatch returns the two halves untouched, so the caller can rebuild them
  /// and report the failure.
  pub fn reunite(rd: Self, wr: Self) -> Result<Reunited<D>, (Self, Self)> {
    let Self { guard: rd } = rd;
    let Self { guard: wr } = wr;
    match SockDropGuard::reunite_pair(rd, wr) {
      Ok(reunited) => Ok(reunited),
      Err(SplitMismatch { rd, wr }) => Err((Self::new(rd), Self::new(wr))),
    }
  }
}

/// Forwards the driver bridge to the guarded handle.
impl<D: NetDriver> AsDriverSock<D> for OwnedHalf<D> {
  #[inline]
  fn driver(&self) -> &Rc<D> {
    self.guard.driver()
  }

  #[inline]
  fn driver_sock(&self) -> &D::Sock {
    self.guard.driver_sock()
  }
}

/// Forwards the offload view to the guarded handle.
impl<D: NetDriver> AsKtlsFd for OwnedHalf<D>
where
  D::Sock: AsKtlsFd,
{
  #[inline]
  fn ktls_raw_fd(&self) -> Option<i32> {
    self.guard.ktls_raw_fd()
  }

  #[inline]
  fn install_ktls(&self, tx: &KtlsKey, rx: &KtlsKey) -> IoResult<()> {
    self.guard.install_ktls(tx, rx)
  }
}

/// Payload taken back from a guard once both halves are joined.
pub struct Reunited<D: NetDriver> {
  /// Driver and pools of the owning core.
  pub core: NetCore<D>,
  /// Registered handle.
  pub sock: D::Sock,
}

/// Shares handed back when two halves of different streams are joined.
pub struct SplitMismatch<D: NetDriver> {
  /// Share owned by the read half.
  pub rd: Rc<SockDropGuard<D>>,
  /// Share owned by the write half.
  pub wr: Rc<SockDropGuard<D>>,
}

/// Error returned when two halves of different streams are reunited.
pub struct ReuniteError<R, W> {
  /// Read half handed back to the caller.
  pub rd: R,
  /// Write half handed back to the caller.
  pub wr: W,
}

impl<R, W> Debug for ReuniteError<R, W> {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("ReuniteError").finish_non_exhaustive()
  }
}

impl<R, W> Display for ReuniteError<R, W> {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.write_str(TXT_REUNITE)
  }
}

impl<R, W> Error for ReuniteError<R, W> {}
