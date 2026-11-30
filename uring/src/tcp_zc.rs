#![cfg(all(target_os = "linux", feature = "tcp"))]

//! Managed provided-buffer receives and kernel zero-copy sends.
//!
//! A managed receive carries `IOSQE_BUFFER_SELECT`, so the kernel takes its
//! block from the pool's provided buffer ring and reports the selected
//! identifier in the completion flags. An exhausted ring surfaces as
//! `-ENOBUFS`; the driver publishes one spare block and retries, which keeps the
//! connection alive and the error invisible to the caller.
//!
//! A send of at least [`SEND_ZC_MIN_LEN`] bytes uses `IORING_OP_SEND_ZC`. Its
//! first completion reports the queued byte count, and the notification that
//! follows proves the device finished reading the buffer. The owner token is
//! therefore held until that second completion, even when the future is dropped
//! in between. A kernel that rejects the entry degrades to the plain send path
//! once per core.

use std::{cell::Cell, io, mem::MaybeUninit, rc::Rc};

use hio_slab::SlotKey;
use hio_trait::{BufResult, IoBuf, IoError, IoResult, TcpDriver, text::TXT_POOL_EMPTY};
use libc::MSG_NOSIGNAL;

use crate::{
  bufring::PbufRing,
  cancel::{BufRawGuard, CTX_BYTE_CNT, MAX_RW_LEN, OpFuture, UringOp, closed_err, res_len},
  net::{SharedFd, UringBufPool, UringManagedBuf, UringSock},
  recvm::{MultiRecvOutcome, MultiRecvWait, RecvItem, empty_buf},
  uring::{
    UringDriver,
    abi::{
      IORING_CQE_BUFFER_SHIFT, IORING_CQE_F_BUF_MORE, IORING_CQE_F_BUFFER, Sqe,
      op_code::{OP_RECV, OP_SEND_ZC},
    },
  },
};

/// Smallest payload that makes the zero-copy entry worthwhile.
const SEND_ZC_MIN_LEN: usize = 4096;

/// This core's `IORING_OP_SEND_ZC` support has not been asked yet.
const ZC_UNKNOWN: u8 = 0;
/// The kernel accepts the zero-copy entry.
const ZC_OK: u8 = 1;
/// The kernel rejected the entry; never ask again on this core.
const ZC_OFF: u8 = 2;

thread_local! {
  /// Whether this core's kernel accepts `IORING_OP_SEND_ZC`, probed once and
  /// then remembered, including a rejection observed at run time.
  static SEND_ZC_STATE: Cell<u8> = const { Cell::new(ZC_UNKNOWN) };
}

/// Whether the zero-copy send entry may be used on this core.
#[inline]
fn send_zc_ok(driver: &UringDriver) -> bool {
  SEND_ZC_STATE.with(|state| {
    let cur = state.get();
    if cur == ZC_UNKNOWN {
      let ok = driver.supports_op(OP_SEND_ZC);
      state.set(if ok { ZC_OK } else { ZC_OFF });
      ok
    } else {
      cur == ZC_OK
    }
  })
}

/// Result of one provided-buffer receive.
enum RecvOutcome {
  /// The kernel selected a block and wrote `res` bytes into it.
  Buf(UringManagedBuf),
  /// The ring published no block when the receive was submitted.
  Enobufs,
  /// The kernel cannot select from this ring, or reported no selection.
  Unsupported,
  /// Any other failure.
  Err(IoError),
}

/// Receive that lets the kernel pick a block from buffer group `bgid`.
struct RecvSelectOp {
  /// Connected descriptor, shared with the handle.
  fd: SharedFd,
  /// Fixed-table index of the socket, when it owns one.
  fixed_idx: Option<u32>,
  /// Ring the selected block comes from.
  pbuf: Rc<PbufRing>,
}

impl UringOp for RecvSelectOp {
  type Raw = (Rc<PbufRing>, SharedFd);
  type Output = RecvOutcome;

  #[inline]
  fn kind(&self) -> u8 {
    OP_RECV
  }

  #[inline]
  fn aux(&self) -> u16 {
    self.pbuf.bgid()
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let len = self.pbuf.buf_len().min(MAX_RW_LEN as u32);
    let sqe = Sqe::prep_recv_select(self.fd.as_raw_fd(), self.pbuf.bgid(), len, 0, key.encode())
      .with_maybe_fixed(self.fixed_idx);
    (sqe, (self.pbuf, self.fd))
  }

  unsafe fn complete(raw: Self::Raw, res: i32, cqe_flag: u32) -> Self::Output {
    let (pbuf, fd) = raw;
    // The completion proves the kernel finished with the descriptor.
    drop(fd);
    if res == -libc::ENOBUFS {
      return RecvOutcome::Enobufs;
    }
    if res == -libc::EINVAL || res == -libc::EOPNOTSUPP {
      return RecvOutcome::Unsupported;
    }
    if res < 0 {
      return RecvOutcome::Err(IoError::from(io::Error::from_raw_os_error(-res)));
    }
    if cqe_flag & IORING_CQE_F_BUFFER == 0 {
      // A graceful end of stream selects no block, so it is reported as an
      // empty managed buffer instead of reaching the plain receive path.
      if res == 0 {
        return match pbuf.empty_buf() {
          Some(buf) => RecvOutcome::Buf(buf),
          None => RecvOutcome::Err(io::Error::other(TXT_POOL_EMPTY).into()),
        };
      }
      // A completion with data but no selected block cannot be satisfied from
      // the ring, so the plain receive path finishes the call.
      return RecvOutcome::Unsupported;
    }
    let bid = (cqe_flag >> IORING_CQE_BUFFER_SHIFT) as u16;
    let buf = if pbuf.is_inc() {
      // A small payload is handed out as a zero-copy window into the block and
      // a larger one as a private copy; the block returns to the ring on the
      // last completion, deferred while a window still reads it.
      let buf = pbuf.consume_inc(bid, res as usize);
      if cqe_flag & IORING_CQE_F_BUF_MORE == 0 {
        pbuf.retire_bid(bid);
      }
      buf
    } else {
      pbuf.take_buf(bid, res as usize)
    };
    match buf {
      Some(buf) => RecvOutcome::Buf(buf),
      None => RecvOutcome::Err(io::Error::other(TXT_POOL_EMPTY).into()),
    }
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    RecvOutcome::Err(err)
  }

  fn drop_completed(raw: Self::Raw, res: i32, cqe_flag: u32) {
    let (pbuf, _fd) = raw;
    if res >= 0 && cqe_flag & IORING_CQE_F_BUFFER != 0 && cqe_flag & IORING_CQE_F_BUF_MORE == 0 {
      // The future vanished before harvesting the selected block, so the block
      // returns to the ring without reaching a caller; no window can be out,
      // so this is a plain recycle.
      pbuf.recycle_bid((cqe_flag >> IORING_CQE_BUFFER_SHIFT) as u16);
    }
  }
}

/// Sends one contiguous buffer with kernel zero-copy semantics.
struct SendZcOp<B: IoBuf> {
  /// Connected descriptor, shared with the handle.
  fd: SharedFd,
  /// Fixed-table index of the socket, when it owns one.
  fixed_idx: Option<u32>,
  /// Registered buffer slot containing the payload, when one does.
  buf_index: Option<u16>,
  /// Source buffer, held until the notification completes.
  buf: B,
}

impl<B: IoBuf> UringOp for SendZcOp<B> {
  type Raw = (BufRawGuard<B>, SharedFd);
  type Output = BufResult<usize, B>;

  #[inline]
  fn kind(&self) -> u8 {
    OP_SEND_ZC
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let (raw, ptr, len) = self.buf.into_raw();
    let len = len.min(MAX_RW_LEN) as u32;
    let sqe = match self.buf_index {
      // A registered slot lets the kernel pin the page once for every send that
      // stays inside it instead of pinning the payload per transfer.
      Some(buf_index) => Sqe::prep_send_zc_fixed(
        self.fd.as_raw_fd(),
        ptr,
        len,
        MSG_NOSIGNAL,
        buf_index,
        key.encode(),
      ),
      None => Sqe::prep_send_zc(self.fd.as_raw_fd(), ptr, len, MSG_NOSIGNAL, key.encode()),
    }
    .with_maybe_fixed(self.fixed_idx);
    // SAFETY: `raw` is the token of the matching split call and is un-restored.
    (sqe, (unsafe { BufRawGuard::new(raw) }, self.fd))
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    let (guard, fd) = raw;
    // The notification that lands here proves the kernel finished with both the
    // descriptor and the buffer.
    drop(fd);
    // SAFETY: `guard` owns the token from one un-restored `into_raw` on this
    // buffer, and this is its only restore.
    let buf = unsafe { guard.into_buf() };
    (res_len(res), buf)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    (Err(err), self.buf)
  }
}

/// Receives one block from the pool's provided buffer ring.
///
/// A connection keeps one multishot receive entry while its pool stays alive,
/// so a sustained stream pays one submission instead of one per read. A kernel
/// that rejects the multishot form, or a ring that runs dry, degrades to the
/// single-shot `IOSQE_BUFFER_SELECT` path for the call that observed it.
pub(crate) async fn tcp_recv_managed(
  driver: &UringDriver,
  sock: &UringSock,
  pool: &UringBufPool,
) -> IoResult<UringManagedBuf> {
  let (fd, fixed_idx) = driver.sock_target_rc(sock)?;
  let Some(pbuf) = pool.ensure_pbuf_ring() else {
    return recv_direct(driver, sock, pool).await;
  };
  if !pbuf.is_active() {
    return recv_direct(driver, sock, pool).await;
  }
  // Blocks returned since the last turn become visible before the entry is
  // armed again, so a burst of drops costs one tail store.
  pbuf.flush_tail();
  if !driver.recv_multi_off.get() {
    let wait = MultiRecvWait::new(
      &driver.inner,
      fd.clone(),
      fixed_idx,
      Rc::clone(&pbuf),
      sock.multi_slot(),
    )
    .await;
    match wait {
      MultiRecvOutcome::Item(RecvItem::Buf(buf)) => return Ok(buf),
      MultiRecvOutcome::Item(RecvItem::Eof) => return empty_buf(&pbuf),
      MultiRecvOutcome::Item(RecvItem::Enobufs) => {
        // The multishot entry ended because no block was published; refill the
        // ring and finish this call through the single-shot entry.
        pbuf.refill_on_enobufs();
        return recv_select_loop(driver, sock, pool, fd, fixed_idx, pbuf).await;
      }
      MultiRecvOutcome::Item(RecvItem::Unsupported) => {
        // The kernel does not know the multishot form; retire it for the whole
        // loop so later calls go straight to the single-shot entry.
        driver.recv_multi_off.set(true);
        return recv_select_loop(driver, sock, pool, fd, fixed_idx, pbuf).await;
      }
      MultiRecvOutcome::Item(RecvItem::Err(err)) => return Err(err),
      // Another pool already owns the connection's multishot entry.
      MultiRecvOutcome::Busy => {
        return recv_select_loop(driver, sock, pool, fd, fixed_idx, pbuf).await;
      }
      MultiRecvOutcome::Closed => return Err(closed_err()),
    }
  }
  recv_select_loop(driver, sock, pool, fd, fixed_idx, pbuf).await
}

/// Receives one block through the single-shot entry, refilling a dry ring.
async fn recv_select_loop(
  driver: &UringDriver,
  sock: &UringSock,
  pool: &UringBufPool,
  fd: SharedFd,
  fixed_idx: Option<u32>,
  pbuf: Rc<PbufRing>,
) -> IoResult<UringManagedBuf> {
  loop {
    pbuf.flush_tail();
    let op = RecvSelectOp {
      fd: fd.clone(),
      fixed_idx,
      pbuf: Rc::clone(&pbuf),
    };
    match OpFuture::new(&driver.inner, op).await {
      RecvOutcome::Buf(buf) => return Ok(buf),
      RecvOutcome::Enobufs => {
        if pbuf.refill_on_enobufs() {
          continue;
        }
        // The ring cannot grow any further, so the plain path serves the call
        // instead of surfacing the kernel error.
        return recv_direct(driver, sock, pool).await;
      }
      RecvOutcome::Unsupported => return recv_direct(driver, sock, pool).await,
      RecvOutcome::Err(err) => return Err(err),
    }
  }
}

/// Receives into a buffer rented directly from the pool.
async fn recv_direct(
  driver: &UringDriver,
  sock: &UringSock,
  pool: &UringBufPool,
) -> IoResult<UringManagedBuf> {
  let Some(buf) = pool.alloc_direct() else {
    return Err(IoError::from(io::Error::new(
      io::ErrorKind::OutOfMemory,
      TXT_POOL_EMPTY,
    )));
  };
  match driver.tcp_recv(sock, buf).await {
    (Ok(_), buf) => Ok(buf),
    (Err(err), _) => Err(err),
  }
}

/// Sends `buf`, using the zero-copy entry when the payload is large enough.
pub(crate) async fn tcp_send_zc<B: IoBuf>(
  driver: &UringDriver,
  sock: &UringSock,
  buf: B,
) -> BufResult<usize, B> {
  let (fd, fixed_idx) = match driver.sock_target_rc(sock) {
    Ok(target) => target,
    Err(err) => return (Err(err), buf),
  };
  if buf.buf_len() < SEND_ZC_MIN_LEN || !send_zc_ok(driver) {
    return driver.tcp_send(sock, buf).await;
  }
  let buf_index = driver.send_buf_index(buf.as_init().as_ptr(), buf.buf_len());
  let op = SendZcOp {
    fd,
    fixed_idx,
    buf_index,
    buf,
  };
  match OpFuture::new(&driver.inner, op).await {
    (Err(err), buf) if matches!(err.raw_os_error(), Some(libc::EINVAL | libc::EOPNOTSUPP)) => {
      // The kernel does not know the entry after all; stop trying on this core
      // and carry the same payload on the plain send path.
      SEND_ZC_STATE.with(|state| state.set(ZC_OFF));
      driver.tcp_send(sock, buf).await
    }
    out => out,
  }
}
