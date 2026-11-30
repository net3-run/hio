//! Driver over one state machine and the transport directions it reads and
//! writes.
//!
//! The same [`Session`] runs a whole [`TlsStream`](super::TlsStream) and each
//! half of a split one. It hands the caller the state machine plus the two
//! transport directions; every `.await` happens inside a primitive that touches
//! only one direction, never while the state machine is borrowed.

use std::cell::RefCell;

use hio_buf::{PooledBuf, Slice, WriteRentExt};
use hio_sync::Mutex;
use hio_trait::{AsyncReadRent, AsyncWriteRent, IoResult};
#[cfg(all(target_os = "linux", feature = "ktls"))]
use hio_trait::{BufResult, IoBuf, IoBufMut, IoVecBuf, IoVecBufMut};

use super::{
  TlsIo,
  state::{Step, TlsCore, Want},
};
use crate::error::{Result, TlsError};

/// One driven TLS session.
pub(super) trait Session {
  /// Whether record protection belongs to the kernel.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  fn kernel(&self) -> bool;
  /// Whether the record stream is still aligned.
  fn check_alive(&self) -> Result<()>;
  /// Whether a transfer already desynchronised the stream.
  fn broken(&self) -> bool;
  /// Whether the peer sent a close notification.
  fn peer_closed(&self) -> bool;
  /// Whether the handshake still has records to exchange.
  fn handshaking(&self) -> bool;
  /// Runs one state-machine step.
  fn step(&mut self, want: Want<'_>) -> Result<Step>;
  /// Runs `f` on the state machine without awaiting.
  fn with_core<R>(&mut self, f: impl FnOnce(&mut TlsCore) -> R) -> R;

  /// Writes every ciphertext byte of `buf`.
  ///
  /// A failed or cancelled write poisons the connection, because the peer may
  /// have received part of a record the machine already considers sent.
  async fn write_cipher(&mut self, buf: PooledBuf) -> (IoResult<()>, PooledBuf);

  /// Writes two ciphertext blocks in one vectored call.
  ///
  /// A failed or cancelled write poisons the connection for the same reason as
  /// [`Self::write_cipher`]: the machine already advanced past both records.
  async fn write_cipher_vec(&mut self, pair: [PooledBuf; 2]) -> (IoResult<()>, [PooledBuf; 2]);

  /// Sends two encoded records in one vectored submission.
  ///
  /// Both blocks are dropped as soon as the transport returns them, so an idle
  /// connection never keeps a pooled block alive.
  async fn transmit_pair(&mut self, first: PooledBuf, second: PooledBuf) -> Result<()> {
    let (res, back) = self.write_cipher_vec([first, second]).await;
    drop(back);
    res.map_err(TlsError::from)
  }

  /// Pushes buffered bytes towards the transport.
  async fn flush_io(&mut self) -> IoResult<()>;
  /// Ends the output direction.
  async fn shutdown_io(&mut self) -> IoResult<()>;
  /// Reads plaintext straight from the transport after offload.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_read<B: IoBufMut>(&mut self, buf: B) -> BufResult<usize, B>;
  /// Reads a scattered vector straight from the transport after offload.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B>;
  /// Writes one buffer straight to the transport after offload.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B>;
  /// Writes a scattered vector straight to the transport after offload.
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B>;

  /// Sends one encoded record.
  async fn transmit(&mut self, buf: PooledBuf) -> Result<()> {
    let (res, back) = self.write_cipher(buf).await;
    drop(back);
    res.map_err(TlsError::from)
  }

  /// Reads one block of ciphertext into the state window.
  ///
  /// Dropping the future mid-read poisons the connection, because the bytes
  /// prepared for it are gone with it.
  async fn fill(&mut self) -> Result<usize>;
}

/// Session over a transport the caller owns outright.
pub(super) struct Whole<'a, S> {
  /// Wrapped transport.
  pub(super) io: &'a mut S,
  /// Shared TLS state.
  pub(super) core: &'a mut TlsCore,
}

impl<S: TlsIo> Session for Whole<'_, S> {
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  #[inline]
  fn kernel(&self) -> bool {
    self.core.kernel()
  }

  #[inline]
  fn check_alive(&self) -> Result<()> {
    self.core.check_alive()
  }

  #[inline]
  fn broken(&self) -> bool {
    self.core.broken()
  }

  #[inline]
  fn peer_closed(&self) -> bool {
    self.core.peer_closed()
  }

  #[inline]
  fn handshaking(&self) -> bool {
    self.core.handshaking()
  }

  #[inline]
  fn step(&mut self, want: Want<'_>) -> Result<Step> {
    self.core.step(want)
  }

  #[inline]
  fn with_core<R>(&mut self, f: impl FnOnce(&mut TlsCore) -> R) -> R {
    f(self.core)
  }

  async fn fill(&mut self) -> Result<usize> {
    let Some((buf, pos, prev)) = self.core.take_window()? else {
      return Ok(0);
    };
    let cap = buf.cap();
    let view = match Slice::new_mut(buf, prev, cap) {
      Ok(view) => view,
      Err(_) => {
        // The block left with the rejected slice, so live ciphertext is lost;
        // poisoning reports that instead of desynchronising silently.
        self.core.broken = true;
        return Err(TlsError::RecordOverflow);
      }
    };
    let (res, view) = {
      let Self { io, core } = self;
      let mut abort = AbortGuard::new(&mut core.broken);
      let (res, view) = io.read(view).await;
      abort.defuse();
      (res, view)
    };
    let buf = view.into_inner();
    match res {
      Ok(cnt) => {
        self.core.commit_window(buf, pos, prev, cnt);
        Ok(cnt)
      }
      Err(err) => {
        self.core.restore_window(buf, pos, prev);
        Err(err.into())
      }
    }
  }

  async fn write_cipher(&mut self, buf: PooledBuf) -> (IoResult<()>, PooledBuf) {
    let Self { io, core } = self;
    let mut abort = AbortGuard::new(&mut core.broken);
    let res = write_guarded(&mut abort, io, buf).await;
    drop(abort);
    res
  }

  async fn write_cipher_vec(&mut self, pair: [PooledBuf; 2]) -> (IoResult<()>, [PooledBuf; 2]) {
    let Self { io, core } = self;
    let mut abort = AbortGuard::new(&mut core.broken);
    let res = write_vec_guarded(&mut abort, io, pair).await;
    drop(abort);
    res
  }

  async fn flush_io(&mut self) -> IoResult<()> {
    self.io.flush().await
  }

  async fn shutdown_io(&mut self) -> IoResult<()> {
    self.io.shutdown().await
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_read<B: IoBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    self.io.read(buf).await
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    self.io.read_vec(buf).await
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    self.io.write(buf).await
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    self.io.write_vec(buf).await
  }
}

/// State shared by the two halves of a split stream.
pub(super) struct SplitShared<R, W> {
  /// Shared TLS state and record windows.
  pub(super) core: RefCell<TlsCore>,
  /// Lock that serialises ciphertext reads.
  pub(super) rx: Mutex<R>,
  /// Lock that serialises record and alert writes.
  pub(super) tx: Mutex<W>,
}

/// Session over the state shared by a split stream.
pub(super) struct SplitIo<'a, R, W> {
  /// Shared state of the two halves.
  pub(super) shared: &'a SplitShared<R, W>,
}

impl<R: AsyncReadRent, W: AsyncWriteRent> Session for SplitIo<'_, R, W> {
  #[cfg(all(target_os = "linux", feature = "ktls"))]
  #[inline]
  fn kernel(&self) -> bool {
    self.shared.core.borrow().kernel()
  }

  #[inline]
  fn check_alive(&self) -> Result<()> {
    self.shared.core.borrow().check_alive()
  }

  #[inline]
  fn broken(&self) -> bool {
    self.shared.core.borrow().broken()
  }

  #[inline]
  fn peer_closed(&self) -> bool {
    self.shared.core.borrow().peer_closed()
  }

  #[inline]
  fn handshaking(&self) -> bool {
    self.shared.core.borrow().handshaking()
  }

  #[inline]
  fn step(&mut self, want: Want<'_>) -> Result<Step> {
    self.shared.core.borrow_mut().step(want)
  }

  #[inline]
  fn with_core<R2>(&mut self, f: impl FnOnce(&mut TlsCore) -> R2) -> R2 {
    let mut core = self.shared.core.borrow_mut();
    f(&mut core)
  }

  async fn fill(&mut self) -> Result<usize> {
    // The lock covers prepare, read and commit, so two fills that race never
    // swap each other's ciphertext window.
    let mut hold = self.shared.rx.lock().await;
    // The sibling half may have aborted the shared machine while this fill
    // waited for the direction; fail before the transport is touched.
    self.check_alive()?;
    let Some((buf, pos, prev)) = self.with_core(TlsCore::take_window)? else {
      return Ok(0);
    };
    let cap = buf.cap();
    let view = match Slice::new_mut(buf, prev, cap) {
      Ok(view) => view,
      Err(_) => {
        self.with_core(|core| core.broken = true);
        return Err(TlsError::RecordOverflow);
      }
    };
    let mut abort = AbortGuard::new(self.shared);
    let (res, view) = hold.read(view).await;
    abort.defuse();
    drop(abort);
    drop(hold);
    let buf = view.into_inner();
    match res {
      Ok(cnt) => {
        self.with_core(|core| core.commit_window(buf, pos, prev, cnt));
        Ok(cnt)
      }
      Err(err) => {
        self.with_core(|core| core.restore_window(buf, pos, prev));
        Err(err.into())
      }
    }
  }

  async fn write_cipher(&mut self, buf: PooledBuf) -> (IoResult<()>, PooledBuf) {
    // The machine already advanced past this record, so a writer cancelled even
    // while queued must poison the stream: dropping its ciphertext would leave
    // the peer expecting a record that never arrives.
    let mut abort = AbortGuard::new(self.shared);
    let mut hold = self.shared.tx.lock().await;
    // The sibling half may have aborted the shared machine while this write
    // waited for the direction; fail before the transport is touched.
    if let Err(err) = self.check_alive() {
      return (Err(err.into()), buf);
    }
    let res = write_guarded(&mut abort, &mut *hold, buf).await;
    drop(abort);
    drop(hold);
    res
  }

  async fn write_cipher_vec(&mut self, pair: [PooledBuf; 2]) -> (IoResult<()>, [PooledBuf; 2]) {
    // Both records already advanced the machine, so even a writer cancelled
    // while queued must poison the shared stream.
    let mut abort = AbortGuard::new(self.shared);
    let mut hold = self.shared.tx.lock().await;
    // The sibling half may have aborted the shared machine while this write
    // waited for the direction; fail before the transport is touched.
    if let Err(err) = self.check_alive() {
      return (Err(err.into()), pair);
    }
    let res = write_vec_guarded(&mut abort, &mut *hold, pair).await;
    drop(abort);
    drop(hold);
    res
  }

  async fn flush_io(&mut self) -> IoResult<()> {
    let mut hold = self.shared.tx.lock().await;
    hold.flush().await
  }

  async fn shutdown_io(&mut self) -> IoResult<()> {
    let mut hold = self.shared.tx.lock().await;
    hold.shutdown().await
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_read<B: IoBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut hold = self.shared.rx.lock().await;
    hold.read(buf).await
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut hold = self.shared.rx.lock().await;
    hold.read_vec(buf).await
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut hold = self.shared.tx.lock().await;
    hold.write(buf).await
  }

  #[cfg(all(target_os = "linux", feature = "ktls"))]
  async fn kernel_write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut hold = self.shared.tx.lock().await;
    hold.write_vec(buf).await
  }
}

/// Runs one ciphertext write through `io`, poisoning the session unless it
/// completes.
///
/// A failed or cancelled transfer may have published part of a record the
/// machine already considers sent, so dropping the guard leaves the stream
/// poisoned.
async fn write_guarded<A, W>(
  abort: &mut AbortGuard<A>,
  io: &mut W,
  buf: PooledBuf,
) -> (IoResult<()>, PooledBuf)
where
  A: Abort,
  W: AsyncWriteRent,
{
  let (res, back) = io.write_all(buf).await;
  if res.is_ok() {
    abort.defuse();
  }
  (res, back)
}

/// Runs one vectored ciphertext write through `io`, poisoning the session
/// unless it completes.
async fn write_vec_guarded<A, W>(
  abort: &mut AbortGuard<A>,
  io: &mut W,
  pair: [PooledBuf; 2],
) -> (IoResult<()>, [PooledBuf; 2])
where
  A: Abort,
  W: AsyncWriteRent,
{
  let (res, _, back) = io.write_vec_all(pair).await;
  if res.is_ok() {
    abort.defuse();
  }
  (res, back)
}

/// Target that records an interrupted transfer.
trait Abort {
  /// Marks the connection unusable.
  fn abort(&mut self);
}

impl Abort for &mut bool {
  #[inline]
  fn abort(&mut self) {
    **self = true;
  }
}

impl<R, W> Abort for &SplitShared<R, W> {
  #[inline]
  fn abort(&mut self) {
    self.core.borrow_mut().broken = true;
  }
}

/// Marks a connection unusable unless the guarded transfer completed.
///
/// A cancelled or failed transfer may have consumed or published part of a
/// record, so the state machine no longer agrees with the peer on the next
/// record boundary. The guard records that instead of letting a later call read
/// misaligned bytes.
///
/// A whole stream hands the guard a borrow of its `broken` flag; a split half
/// hands it the shared state, because no borrow of the core may live across an
/// `.await`.
struct AbortGuard<A: Abort> {
  /// Connection that records the interruption.
  target: A,
  /// Whether the guarded transfer completed.
  armed: bool,
}

impl<A: Abort> AbortGuard<A> {
  /// Guards a transfer owned by `target`.
  #[inline]
  fn new(target: A) -> Self {
    Self {
      target,
      armed: true,
    }
  }

  /// Records that the guarded transfer completed.
  #[inline]
  fn defuse(&mut self) {
    self.armed = false;
  }
}

impl<A: Abort> Drop for AbortGuard<A> {
  fn drop(&mut self) {
    if self.armed {
      self.target.abort();
    }
  }
}
