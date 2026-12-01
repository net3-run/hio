//! Operation futures of the chaos driver.

use std::{
  future::Future,
  pin::Pin,
  task::{Context, Poll, Waker},
};

use hio_slab::{RawGuard, SlotKey};
use hio_trait::{
  BufResult, IoBuf, IoBufMut, IoResult, IoSliceMutRaw, IoSliceRaw, IoVecBuf, IoVecBufMut, UdpBatch,
  UdpBatchMut, UdpPktMeta, check_udp_batch_cap,
};

use super::*;
use crate::net;

/// Shared polling and drop state of one operation future.
struct FutCore<'a> {
  driver: &'a MockDriver,
  key: SlotKey,
  done: bool,
}

impl<'a> FutCore<'a> {
  fn new(driver: &'a MockDriver, key: SlotKey) -> Self {
    Self {
      driver,
      key,
      done: false,
    }
  }

  fn poll_done(&mut self, cx: &mut Context<'_>) -> Poll<SideResult> {
    let poll = self
      .driver
      .inner
      .borrow_mut()
      .poll_out(self.key, cx.waker());
    if poll.is_ready() {
      self.done = true;
    }
    poll
  }
}

/// Owner token of a read buffer the device may still touch.
///
/// The shared guard restores the buffer and releases it exactly once when the
/// orphan entry is dropped after the completion.
type BufOrphan<B> = RawGuard<<B as IoBuf>::Raw, fn(<B as IoBuf>::Raw)>;

/// Arms the shared guard around one un-restored read token.
#[inline]
fn buf_orphan<B: IoBuf>(raw: B::Raw) -> BufOrphan<B> {
  /// Rebuilds and releases the buffer from its token.
  fn restore<B: IoBuf>(raw: B::Raw) {
    // SAFETY: the token came from one un-restored `into_raw` call.
    drop(unsafe { B::from_raw(raw) });
  }
  RawGuard::new(raw, restore::<B> as fn(_))
}

/// Owner token of a writable buffer the device may still touch.
type BufMutOrphan<B> = RawGuard<<B as IoBuf>::Raw, fn(<B as IoBuf>::Raw)>;

/// Arms the shared guard around one un-restored writable token.
#[inline]
fn buf_mut_orphan<B: IoBufMut>(raw: B::Raw) -> BufMutOrphan<B> {
  /// Rebuilds and releases the buffer from its token.
  fn restore<B: IoBufMut>(raw: B::Raw) {
    // SAFETY: the token came from one un-restored `into_raw_mut` call.
    drop(unsafe { B::from_raw(raw) });
  }
  RawGuard::new(raw, restore::<B> as fn(_))
}

/// Owner token of a scatter/gather read the device may still touch.
type VecOrphan<B> = RawGuard<<B as IoVecBuf>::Raw, fn(<B as IoVecBuf>::Raw)>;

/// Arms the shared guard around one un-restored scatter/gather read token.
#[inline]
fn vec_orphan<B: IoVecBuf>(raw: B::Raw) -> VecOrphan<B> {
  /// Rebuilds and releases the container from its token.
  fn restore<B: IoVecBuf>(raw: B::Raw) {
    // SAFETY: the token came from one un-restored `into_raw_vec` call.
    drop(unsafe { B::from_raw(raw) });
  }
  RawGuard::new(raw, restore::<B> as fn(_))
}

/// Owner token of a scatter/gather write the device may still touch.
type VecMutOrphan<B> = RawGuard<<B as IoVecBufMut>::Raw, fn(<B as IoVecBufMut>::Raw)>;

/// Arms the shared guard around one un-restored scatter/gather write token.
#[inline]
fn vec_mut_orphan<B: IoVecBufMut>(raw: B::Raw) -> VecMutOrphan<B> {
  /// Rebuilds and releases the container from its token.
  fn restore<B: IoVecBufMut>(raw: B::Raw) {
    // SAFETY: the token came from one un-restored `into_raw_mut_vec` call.
    drop(unsafe { B::from_raw(raw) });
  }
  RawGuard::new(raw, restore::<B> as fn(_))
}

/// Owner token of a datagram batch the device may still touch.
type BatchOrphan<B> = RawGuard<<B as UdpBatch>::Raw, fn(<B as UdpBatch>::Raw)>;

/// Arms the shared guard around one un-restored datagram batch token.
#[inline]
fn batch_orphan<B: UdpBatch>(raw: B::Raw) -> BatchOrphan<B> {
  /// Rebuilds and releases the batch from its token.
  fn restore<B: UdpBatch>(raw: B::Raw) {
    // SAFETY: the token came from one un-restored `into_raw_batch` call.
    drop(unsafe { B::from_raw_batch(raw) });
  }
  RawGuard::new(raw, restore::<B> as fn(_))
}

/// Owner token of a writable datagram batch the device may still touch.
type BatchMutOrphan<B> = RawGuard<<B as UdpBatchMut>::Raw, fn(<B as UdpBatchMut>::Raw)>;

/// Arms the shared guard around one un-restored writable batch token.
#[inline]
fn batch_mut_orphan<B: UdpBatchMut>(raw: B::Raw) -> BatchMutOrphan<B> {
  /// Rebuilds and releases the batch from its token.
  fn restore<B: UdpBatchMut>(raw: B::Raw) {
    // SAFETY: the token came from one un-restored `into_raw_mut_batch` call.
    drop(unsafe { B::from_raw_mut_batch(raw) });
  }
  RawGuard::new(raw, restore::<B> as fn(_))
}

/// Future of an operation that owns no split buffer.
pub(crate) struct OpFuture<'a, B: 'static> {
  core: FutCore<'a>,
  buf: Option<B>,
}

impl<'a, B: 'static> OpFuture<'a, B> {
  fn new(driver: &'a MockDriver, key: SlotKey, buf: B) -> Self {
    Self {
      core: FutCore::new(driver, key),
      buf: Some(buf),
    }
  }
}

impl<B: 'static> Unpin for OpFuture<'_, B> {}

impl<B: 'static> Future for OpFuture<'_, B> {
  type Output = SideResult;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    self.get_mut().core.poll_done(cx)
  }
}

impl<B: 'static> Drop for OpFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(buf) = self.buf.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, buf);
      drop(stale);
    }
  }
}

/// Future of a read that hands its buffer back when the transfer ends.
pub(crate) struct ReadFuture<'a, B: IoBufMut> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
}

impl<'a, B: IoBufMut> ReadFuture<'a, B> {
  fn new(driver: &'a MockDriver, key: SlotKey, raw: B::Raw) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
    }
  }
}

impl<B: IoBufMut> Unpin for ReadFuture<'_, B> {}

impl<B: IoBufMut> Future for ReadFuture<'_, B> {
  type Output = BufResult<usize, B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `IoBufMut::into_raw_mut` call and is restored
    // exactly once here.
    let mut buf = unsafe { B::from_raw(raw) };
    match res {
      Ok(OpDone::Len(len)) => {
        // SAFETY: the completion initialized `len` bytes inside the capacity and
        // `len` never exceeds it.
        unsafe { SetLen::set_len(&mut buf, len) };
        Poll::Ready((Ok(len), buf))
      }
      Ok(_) => Poll::Ready((Err(invalid_data()), buf)),
      Err(err) => Poll::Ready((Err(err), buf)),
    }
  }
}

impl<B: IoBufMut> Drop for ReadFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, buf_mut_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Future of a write that hands its buffer back when the transfer ends.
pub(crate) struct WriteFuture<'a, B: IoBuf> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
}

impl<'a, B: IoBuf> WriteFuture<'a, B> {
  fn new(driver: &'a MockDriver, key: SlotKey, raw: B::Raw) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
    }
  }
}

impl<B: IoBuf> Unpin for WriteFuture<'_, B> {}

impl<B: IoBuf> Future for WriteFuture<'_, B> {
  type Output = BufResult<usize, B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `IoBuf::into_raw` call and is restored exactly
    // once here.
    let buf = unsafe { B::from_raw(raw) };
    match res {
      Ok(OpDone::Len(len)) => Poll::Ready((Ok(len), buf)),
      Ok(_) => Poll::Ready((Err(invalid_data()), buf)),
      Err(err) => Poll::Ready((Err(err), buf)),
    }
  }
}

impl<B: IoBuf> Drop for WriteFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, buf_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Future of a datagram receive that also reports the packet metadata.
pub(super) struct RecvFromFuture<'a, B: IoBufMut> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
}

impl<'a, B: IoBufMut> RecvFromFuture<'a, B> {
  fn new(driver: &'a MockDriver, key: SlotKey, raw: B::Raw) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
    }
  }
}

impl<B: IoBufMut> Unpin for RecvFromFuture<'_, B> {}

impl<B: IoBufMut> Future for RecvFromFuture<'_, B> {
  type Output = BufResult<UdpPktMeta, B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `IoBufMut::into_raw_mut` call and is restored
    // exactly once here.
    let mut buf = unsafe { B::from_raw(raw) };
    match res {
      Ok(OpDone::RecvFrom(meta)) => {
        // SAFETY: the completion initialized `meta.len` bytes inside the capacity
        // and `meta.len` never exceeds it.
        unsafe { SetLen::set_len(&mut buf, meta.len) };
        Poll::Ready((Ok(meta), buf))
      }
      Ok(_) => Poll::Ready((Err(invalid_data()), buf)),
      Err(err) => Poll::Ready((Err(err), buf)),
    }
  }
}

impl<B: IoBufMut> Drop for RecvFromFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, buf_mut_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Future of a scatter/gather read.
pub(crate) struct VecReadFuture<'a, B: IoVecBufMut> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
}

impl<'a, B: IoVecBufMut> VecReadFuture<'a, B> {
  fn new(driver: &'a MockDriver, key: SlotKey, raw: B::Raw) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
    }
  }
}

impl<B: IoVecBufMut> Unpin for VecReadFuture<'_, B> {}

impl<B: IoVecBufMut> Future for VecReadFuture<'_, B> {
  type Output = BufResult<usize, B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `IoVecBufMut::into_raw_mut_vec` call and is
    // restored exactly once here.
    let mut buf = unsafe { B::from_raw(raw) };
    match res {
      Ok(OpDone::Len(len)) => {
        // SAFETY: the completion filled `len` bytes across the elements and
        // `len` never exceeds their summed capacity.
        unsafe { buf.set_vec_len(len) };
        Poll::Ready((Ok(len), buf))
      }
      Ok(_) => Poll::Ready((Err(invalid_data()), buf)),
      Err(err) => Poll::Ready((Err(err), buf)),
    }
  }
}

impl<B: IoVecBufMut> Drop for VecReadFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, vec_mut_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Future of a scatter/gather write.
pub(crate) struct VecWriteFuture<'a, B: IoVecBuf> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
}

impl<'a, B: IoVecBuf> VecWriteFuture<'a, B> {
  fn new(driver: &'a MockDriver, key: SlotKey, raw: B::Raw) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
    }
  }
}

impl<B: IoVecBuf> Unpin for VecWriteFuture<'_, B> {}

impl<B: IoVecBuf> Future for VecWriteFuture<'_, B> {
  type Output = BufResult<usize, B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `IoVecBuf::into_raw_vec` call and is restored
    // exactly once here.
    let buf = unsafe { B::from_raw(raw) };
    match res {
      Ok(OpDone::Len(len)) => Poll::Ready((Ok(len), buf)),
      Ok(_) => Poll::Ready((Err(invalid_data()), buf)),
      Err(err) => Poll::Ready((Err(err), buf)),
    }
  }
}

impl<B: IoVecBuf> Drop for VecWriteFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, vec_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Future of a batched datagram receive.
pub(super) struct BatchReadFuture<'a, B: UdpBatchMut> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
}

impl<'a, B: UdpBatchMut> BatchReadFuture<'a, B> {
  fn new(driver: &'a MockDriver, key: SlotKey, raw: B::Raw) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
    }
  }
}

impl<B: UdpBatchMut> Unpin for BatchReadFuture<'_, B> {}

impl<B: UdpBatchMut> Future for BatchReadFuture<'_, B> {
  type Output = BufResult<usize, B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `UdpBatchMut::into_raw_mut_batch` call and is
    // restored exactly once here.
    let mut buf = unsafe { B::from_raw_mut_batch(raw) };
    match res {
      Ok(OpDone::Batch(meta_li)) => {
        let cnt = meta_li.len();
        // SAFETY: `meta_li` holds one entry per datagram actually written, each
        // reported length fits its slot and the bytes below it are initialized.
        unsafe { buf.set_batch_len(&meta_li) };
        Poll::Ready((Ok(cnt), buf))
      }
      Ok(_) => Poll::Ready((Err(invalid_data()), buf)),
      Err(err) => Poll::Ready((Err(err), buf)),
    }
  }
}

impl<B: UdpBatchMut> Drop for BatchReadFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, batch_mut_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Future of a batched datagram send.
pub(super) struct BatchWriteFuture<'a, B: UdpBatch> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
}

impl<'a, B: UdpBatch> BatchWriteFuture<'a, B> {
  fn new(driver: &'a MockDriver, key: SlotKey, raw: B::Raw) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
    }
  }
}

impl<B: UdpBatch> Unpin for BatchWriteFuture<'_, B> {}

impl<B: UdpBatch> Future for BatchWriteFuture<'_, B> {
  type Output = BufResult<usize, B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `UdpBatch::into_raw_batch` call and is restored
    // exactly once here.
    let buf = unsafe { B::from_raw_batch(raw) };
    match res {
      Ok(OpDone::Len(cnt)) => Poll::Ready((Ok(cnt), buf)),
      Ok(_) => Poll::Ready((Err(invalid_data()), buf)),
      Err(err) => Poll::Ready((Err(err), buf)),
    }
  }
}

impl<B: UdpBatch> Drop for BatchWriteFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, batch_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Future of a scatter/gather datagram receive returning the packet metadata.
pub(crate) struct VecRecvFromFuture<'a, B: IoVecBufMut> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
}

impl<'a, B: IoVecBufMut> VecRecvFromFuture<'a, B> {
  fn new(driver: &'a MockDriver, key: SlotKey, raw: B::Raw) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
    }
  }
}

impl<B: IoVecBufMut> Unpin for VecRecvFromFuture<'_, B> {}

impl<B: IoVecBufMut> Future for VecRecvFromFuture<'_, B> {
  type Output = BufResult<(usize, SocketAddr), B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `IoVecBufMut::into_raw_mut_vec` call and is restored once.
    let mut buf = unsafe { B::from_raw(raw) };
    match res {
      Ok(OpDone::RecvFrom(meta)) => {
        // SAFETY: the completion filled `meta.len` bytes within summed capacity.
        unsafe { buf.set_vec_len(meta.len) };
        Poll::Ready((Ok((meta.len, meta.addr)), buf))
      }
      Ok(_) => Poll::Ready((Err(invalid_data()), buf)),
      Err(err) => Poll::Ready((Err(err), buf)),
    }
  }
}

impl<B: IoVecBufMut> Drop for VecRecvFromFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, vec_mut_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Future of a handle-passing UDS receive appending received handles into `out_handle_li`.
pub(crate) struct PassRecvFuture<'a, B: IoBufMut> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
  out_handle_li: &'a mut Vec<u64>,
}

impl<'a, B: IoBufMut> PassRecvFuture<'a, B> {
  pub(crate) fn new(
    driver: &'a MockDriver,
    key: SlotKey,
    raw: B::Raw,
    out_handle_li: &'a mut Vec<u64>,
  ) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
      out_handle_li,
    }
  }
}

impl<B: IoBufMut> Unpin for PassRecvFuture<'_, B> {}

impl<B: IoBufMut> Future for PassRecvFuture<'_, B> {
  type Output = BufResult<usize, B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `IoBufMut::into_raw_mut` call and is restored once.
    let mut buf = unsafe { B::from_raw(raw) };
    match res {
      Ok(OpDone::Pass(len, handle_li)) => {
        // SAFETY: `len` payload bytes were copied within buffer capacity.
        unsafe { SetLen::set_len(&mut buf, len) };
        this.out_handle_li.extend(handle_li);
        Poll::Ready((Ok(len), buf))
      }
      Ok(_) => Poll::Ready((Err(invalid_data()), buf)),
      Err(err) => Poll::Ready((Err(err), buf)),
    }
  }
}

impl<B: IoBufMut> Drop for PassRecvFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, buf_mut_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Future of a receive into a pooled buffer.
pub(super) struct ManagedFuture<'a, B: IoBufMut> {
  core: FutCore<'a>,
  raw: Option<B::Raw>,
}

impl<'a, B: IoBufMut> ManagedFuture<'a, B> {
  pub(super) fn new(driver: &'a MockDriver, key: SlotKey, raw: B::Raw) -> Self {
    Self {
      core: FutCore::new(driver, key),
      raw: Some(raw),
    }
  }
}

impl<B: IoBufMut> Unpin for ManagedFuture<'_, B> {}

impl<B: IoBufMut> Future for ManagedFuture<'_, B> {
  type Output = IoResult<B>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let res = match this.core.poll_done(cx) {
      Poll::Pending => return Poll::Pending,
      Poll::Ready(res) => res,
    };
    let raw = this.raw.take().expect(TXT_POLLED_TWICE);
    // SAFETY: `raw` came from one `IoBufMut::into_raw_mut` call and is restored
    // exactly once here.
    let mut buf = unsafe { B::from_raw(raw) };
    match res {
      Ok(OpDone::Len(len)) => {
        // SAFETY: the completion initialized `len` bytes inside the capacity and
        // `len` never exceeds it.
        unsafe { SetLen::set_len(&mut buf, len) };
        Poll::Ready(Ok(buf))
      }
      Ok(_) => Poll::Ready(Err(invalid_data())),
      Err(err) => Poll::Ready(Err(err)),
    }
  }
}

impl<B: IoBufMut> Drop for ManagedFuture<'_, B> {
  fn drop(&mut self) {
    if self.core.done {
      return;
    }
    if let Some(raw) = self.raw.take() {
      let stale = self
        .core
        .driver
        .inner
        .borrow_mut()
        .abandon(self.core.key, buf_mut_orphan::<B>(raw));
      drop(stale);
    }
  }
}

/// Wake every future that the completed step left ready.
pub(crate) fn wake_all(waker_li: Vec<Waker>) {
  for waker in waker_li {
    waker.wake();
  }
}

/// One signal await that drops the waker it registered when it is cancelled.
pub(super) struct SignalWait<'a> {
  driver: &'a MockDriver,
  sig: &'a MockSignal,
  /// Waker registered by the last poll, compared again on drop.
  waker: Option<Waker>,
}

impl<'a> SignalWait<'a> {
  pub(super) fn new(driver: &'a MockDriver, sig: &'a MockSignal) -> Self {
    Self {
      driver,
      sig,
      waker: None,
    }
  }
}

impl Future for SignalWait<'_> {
  type Output = IoResult<SignalKind>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let (poll, stale) = this.driver.poll_signal_next(this.sig, cx.waker());
    if poll.is_ready() {
      // A finished await leaves nothing for `drop` to clear.
      this.waker = None;
    } else if !this
      .waker
      .as_ref()
      .is_some_and(|own| own.will_wake(cx.waker()))
    {
      this.waker = Some(cx.waker().clone());
    }
    // Dropped outside the shared state borrow, like every other waker here.
    drop(stale);
    poll
  }
}

impl Drop for SignalWait<'_> {
  fn drop(&mut self) {
    let Some(own) = self.waker.take() else {
      return;
    };
    self.driver.clear_signal_waker(self.sig, &own);
  }
}
impl MockDriver {
  /// Creates a bufferless operation future carrying a transfer length.
  pub(super) fn future_bare(&self, data: OpData, len: usize) -> OpFuture<'_, ()> {
    let key = self.submit_op(data, ptr::null_mut(), len);
    OpFuture::new(self, key, ())
  }

  /// Creates a bufferless operation future.
  pub(crate) fn future_plain(&self, data: OpData) -> OpFuture<'_, ()> {
    self.future_bare(data, 0)
  }

  /// Creates a read future over `buf`.
  pub(crate) fn future_read<B: IoBufMut>(&self, data: OpData, buf: B) -> ReadFuture<'_, B> {
    let (raw, ptr, len) = buf.into_raw_mut();
    let key = self.submit_op(data, ptr, len);
    ReadFuture::new(self, key, raw)
  }

  /// Creates a write future over `buf`.
  pub(crate) fn future_write<B: IoBuf>(&self, data: OpData, buf: B) -> WriteFuture<'_, B> {
    let (raw, ptr, len) = buf.into_raw();
    let key = self.submit_op(data, ptr.cast_mut(), len);
    WriteFuture::new(self, key, raw)
  }

  /// Creates a datagram receive future over `buf` reporting the packet metadata.
  pub(super) fn future_recv_from<B: IoBufMut>(
    &self,
    data: OpData,
    buf: B,
  ) -> RecvFromFuture<'_, B> {
    let (raw, ptr, len) = buf.into_raw_mut();
    let key = self.submit_op(data, ptr, len);
    RecvFromFuture::new(self, key, raw)
  }

  /// Creates a scatter/gather read future over `buf` with custom [`OpData`].
  pub(crate) fn future_vec_read_with<B: IoVecBufMut>(
    &self,
    buf: B,
    mk: impl FnOnce(Vec<IoSliceMutRaw>) -> OpData,
  ) -> VecReadFuture<'_, B> {
    let mut slice_li = vec![IoSliceMutRaw::EMPTY; buf.vec_len()];
    let (raw, wrote) = buf.into_raw_mut_vec(&mut slice_li);
    slice_li.truncate(wrote);
    let cap = slice_li
      .iter()
      .fold(0usize, |acc, entry| acc.saturating_add(entry.len));
    let key = self.submit_op(mk(slice_li), ptr::null_mut(), cap);
    VecReadFuture::new(self, key, raw)
  }

  /// Creates a scatter/gather write future over `buf` with custom [`OpData`].
  pub(crate) fn future_vec_write_with<B: IoVecBuf>(
    &self,
    buf: B,
    mk: impl FnOnce(Vec<IoSliceRaw>) -> OpData,
  ) -> VecWriteFuture<'_, B> {
    let total = buf.total_len();
    let mut slice_li = vec![IoSliceRaw::EMPTY; buf.vec_len()];
    let (raw, wrote) = buf.into_raw_vec(&mut slice_li);
    slice_li.truncate(wrote);
    let key = self.submit_op(mk(slice_li), ptr::null_mut(), total);
    VecWriteFuture::new(self, key, raw)
  }

  /// Creates a scatter/gather datagram receive future returning `(len, peer_addr)`.
  pub(crate) fn future_vec_recv_from<B: IoVecBufMut>(
    &self,
    buf: B,
    mk: impl FnOnce(Vec<IoSliceMutRaw>) -> OpData,
  ) -> VecRecvFromFuture<'_, B> {
    let mut slice_li = vec![IoSliceMutRaw::EMPTY; buf.vec_len()];
    let (raw, wrote) = buf.into_raw_mut_vec(&mut slice_li);
    slice_li.truncate(wrote);
    let cap = slice_li
      .iter()
      .fold(0usize, |acc, entry| acc.saturating_add(entry.len));
    let key = self.submit_op(mk(slice_li), ptr::null_mut(), cap);
    VecRecvFromFuture::new(self, key, raw)
  }

  /// Creates a scatter/gather read future over `buf`.
  pub(super) fn future_vec_read<B: IoVecBufMut>(&self, ep_id: u64, buf: B) -> VecReadFuture<'_, B> {
    self.future_vec_read_with(buf, |slice_li| OpData::RecvVec { ep_id, slice_li })
  }

  /// Creates a scatter/gather write future over `buf`.
  pub(super) fn future_vec_write<B: IoVecBuf>(&self, ep_id: u64, buf: B) -> VecWriteFuture<'_, B> {
    self.future_vec_write_with(buf, |slice_li| OpData::SendVec { ep_id, slice_li })
  }

  /// Creates a batched datagram receive future over `batch`.
  pub(super) async fn future_batch_read<B: UdpBatchMut>(
    &self,
    ep_id: u64,
    batch: B,
  ) -> BufResult<usize, B> {
    let mut slice_li = vec![IoSliceMutRaw::EMPTY; batch.batch_len()];
    let (raw, wrote) = batch.into_raw_mut_batch(&mut slice_li);
    slice_li.truncate(wrote);
    // One empty slot would consume a datagram without delivering it, so the
    // whole batch is refused before the operation is queued.
    if let Err(err) = check_udp_batch_cap(slice_li.iter().map(|slot| slot.len)) {
      // SAFETY: `raw` came from the decomposition just above and is restored
      // exactly once here.
      let batch = unsafe { B::from_raw_mut_batch(raw) };
      return (Err(err), batch);
    }
    let key = self.submit_op(OpData::UdpRecvBatch { ep_id, slice_li }, ptr::null_mut(), 0);
    BatchReadFuture::new(self, key, raw).await
  }

  /// Creates a batched datagram send future over `batch`.
  pub(super) fn future_batch_write<B: UdpBatch>(
    &self,
    ep_id: u64,
    batch: B,
  ) -> BatchWriteFuture<'_, B> {
    let len = batch.batch_len();
    let mut slice_li = vec![IoSliceRaw::EMPTY; len];
    let mut addr_li = vec![net::dummy_addr(); len];
    let (raw, wrote) = batch.into_raw_batch(&mut slice_li, &mut addr_li);
    slice_li.truncate(wrote);
    addr_li.truncate(wrote);
    let key = self.submit_op(
      OpData::UdpSendBatch {
        ep_id,
        slice_li,
        addr_li,
      },
      ptr::null_mut(),
      0,
    );
    BatchWriteFuture::new(self, key, raw)
  }
}
