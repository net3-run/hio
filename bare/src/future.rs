//! Operation futures driven by the completion rings.
//!
//! Each future owns its slot lifecycle. A future dropped while the descriptor is
//! still in a driver queue releases the slot at once; one dropped after the board
//! took the descriptor leaves an orphan slot that keeps every buffer the device
//! may still touch alive until the completion arrives.
//!
//! One [`BareFuture`] serves every operation shape. A [`BareKind`] supplies the
//! three things that differ: how the entry is submitted, how a completion turns
//! into the future's value, and what a cancelled slot keeps alive. Transfer
//! kinds dismantle their buffer with [`IoBufMut::into_raw_mut`] or
//! [`IoBuf::into_raw`] before the address reaches the descriptor. The owner
//! token is kept in a guard, so no reference over the device's memory is ever
//! formed after submission and a cancellation transfers the guard intact.

#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
use alloc::boxed::Box;
#[cfg(feature = "fs")]
use core::marker::PhantomData;
use core::{
  any::Any,
  future::Future,
  marker::PhantomPinned,
  mem::replace,
  pin::Pin,
  task::{Context, Poll},
};

#[cfg(feature = "fs")]
use hio_slab::BufRawGuard;
#[cfg(feature = "fs")]
use hio_trait::{IoBuf, IoBufMut, SetLen};
use hio_trait::{IoError, IoResult};

#[cfg(feature = "fs")]
use crate::error::device_err;
use crate::{
  driver::{BareDriver, BareQueue, BareReq},
  error::BareError,
};

/// Completion that turns one kernel result into a decoded value.
pub(crate) struct DecodeKind<T> {
  /// Decoder of the completion result and flag words.
  decode: fn(i32, u32) -> IoResult<T>,
  /// Heap owner the descriptor points at, kept until the completion lands.
  payload: Option<Box<dyn Any>>,
}

/// Completion that copies a fixed-size result out of the slot buffer.
#[cfg(feature = "fs")]
pub(crate) struct OutKind<T: Copy> {
  /// Heap owner the descriptor points at, kept until the completion lands.
  payload: Option<Box<dyn Any>>,
  /// Result type read from the slot buffer.
  _out: PhantomData<T>,
}

/// Progress of a transfer buffer.
///
/// `Done` makes a second poll after `Poll::Ready` harmless instead of observing
/// a token that already left the future.
#[cfg(feature = "fs")]
enum BareBufState<B: IoBuf> {
  /// Buffer still owned intact, before submission.
  Init(B),
  /// Buffer dismantled; the guard owns the allocation the device may touch.
  Raw(BufRawGuard<B>),
  /// Buffer returned to the caller.
  Done,
}

/// Transfer that reads into a caller buffer.
#[cfg(feature = "fs")]
pub(crate) struct ReadKind<B: IoBufMut> {
  /// Descriptor of the pending read.
  req: BareReq,
  /// Progress of the buffer.
  state: BareBufState<B>,
}

/// Transfer that writes a caller buffer.
#[cfg(feature = "fs")]
pub(crate) struct WriteKind<B: IoBuf> {
  /// Descriptor of the pending write.
  req: BareReq,
  /// Progress of the buffer.
  state: BareBufState<B>,
}

/// Operation-specific half of one completion future.
///
/// Every method runs on a future that is pinned and alive, so a kind may move
/// its own state out exactly once and restore a buffer it still owns. `None`
/// means the kind held no state for that path; the future then stays pending,
/// which only a double poll after completion can reach.
pub(crate) trait BareKind {
  /// Value the future resolves to.
  type Output;

  /// Hands a deferred operation to the driver on the first poll.
  ///
  /// Only a transfer kind submits on its first poll; an eager kind already
  /// stored a key or a failure in its constructor.
  #[cfg(feature = "fs")]
  fn start(&mut self, _driver: &BareDriver) -> Option<Result<u64, Self::Output>> {
    None
  }

  /// Output reported when an eager kind is polled before it was submitted.
  ///
  /// A constructor always stores a key or a failure, so this arm is defensive;
  /// it still carries the board-level unsupported error instead of panicking.
  #[inline]
  fn unsupported(&mut self) -> Option<Self::Output> {
    None
  }

  /// Turns one landed completion into the future's value.
  fn finish(&mut self, driver: &BareDriver, key: u64, res: i32, flag: u32) -> Option<Self::Output>;

  /// Turns a submission failure into the future's value.
  fn fail(&mut self, err: IoError) -> Option<Self::Output>;

  /// Turns a slot the driver no longer knows into the future's value.
  fn stale(&mut self, key: u64) -> Option<Self::Output>;

  /// Payload handed to the orphan slot when the future is dropped in flight.
  fn cancel_payload(&mut self) -> Option<Box<dyn Any>>;
}

impl<T> BareKind for DecodeKind<T> {
  type Output = IoResult<T>;

  #[inline]
  fn finish(
    &mut self,
    _driver: &BareDriver,
    _key: u64,
    res: i32,
    flag: u32,
  ) -> Option<IoResult<T>> {
    // The completion proves the board no longer reads the payload.
    self.payload = None;
    Some((self.decode)(res, flag))
  }

  #[inline]
  fn fail(&mut self, err: IoError) -> Option<IoResult<T>> {
    self.payload = None;
    Some(Err(err))
  }

  #[inline]
  fn stale(&mut self, key: u64) -> Option<IoResult<T>> {
    self.payload = None;
    Some(Err(BareError::StaleKey(key).into()))
  }

  #[inline]
  fn cancel_payload(&mut self) -> Option<Box<dyn Any>> {
    self.payload.take()
  }

  #[inline]
  fn unsupported(&mut self) -> Option<IoResult<T>> {
    self.payload = None;
    Some(Err(BareError::Unsupported.into()))
  }
}

#[cfg(feature = "fs")]
impl<T: Copy> BareKind for OutKind<T> {
  type Output = IoResult<T>;

  #[inline]
  fn finish(&mut self, driver: &BareDriver, key: u64, res: i32, _flag: u32) -> Option<IoResult<T>> {
    let out = if res < 0 {
      Err(device_err(res))
    } else {
      driver
        .read_out::<T>(key)
        .ok_or_else(|| BareError::StaleKey(key).into())
    };
    self.payload = None;
    Some(out)
  }

  #[inline]
  fn fail(&mut self, err: IoError) -> Option<IoResult<T>> {
    self.payload = None;
    Some(Err(err))
  }

  #[inline]
  fn stale(&mut self, key: u64) -> Option<IoResult<T>> {
    self.payload = None;
    Some(Err(BareError::StaleKey(key).into()))
  }

  #[inline]
  fn cancel_payload(&mut self) -> Option<Box<dyn Any>> {
    self.payload.take()
  }

  #[inline]
  fn unsupported(&mut self) -> Option<IoResult<T>> {
    self.payload = None;
    Some(Err(BareError::Unsupported.into()))
  }
}

#[cfg(feature = "fs")]
impl<B: IoBufMut> BareKind for ReadKind<B> {
  type Output = (IoResult<usize>, B);

  fn start(&mut self, driver: &BareDriver) -> Option<Result<u64, Self::Output>> {
    let BareBufState::Init(buf) = replace(&mut self.state, BareBufState::Done) else {
      // A second poll after completion must not touch taken state.
      return None;
    };
    let (raw, head, cap) = buf.into_raw_mut();
    // SAFETY: `raw` is the token of the split call above and is un-restored.
    let guard = unsafe { BufRawGuard::<B>::new(raw) };
    let Ok(len) = u32::try_from(cap) else {
      // SAFETY: `guard` owns the token from the split call above and this is its
      // only restore.
      let buf = unsafe { guard.into_buf() };
      return Some(Err((Err(IoError::from(BareError::FieldOverflow)), buf)));
    };
    self.req.addr = head as u64;
    self.req.len = len;
    self.state = BareBufState::Raw(guard);
    match driver.submit(BareQueue::Blk, self.req) {
      Ok(key) => Some(Ok(key)),
      Err(err) => {
        let BareBufState::Raw(guard) = replace(&mut self.state, BareBufState::Done) else {
          return None;
        };
        // SAFETY: the token was never restored, and the driver rejected the
        // descriptor so the device never saw the buffer.
        let buf = unsafe { guard.into_buf() };
        Some(Err((Err(err), buf)))
      }
    }
  }

  fn finish(
    &mut self,
    _driver: &BareDriver,
    _key: u64,
    res: i32,
    _flag: u32,
  ) -> Option<Self::Output> {
    let BareBufState::Raw(guard) = replace(&mut self.state, BareBufState::Done) else {
      return None;
    };
    // SAFETY: the completion proves the device finished with the token, and the
    // guard owns its only un-restored copy.
    let mut buf = unsafe { guard.into_buf() };
    if res < 0 {
      return Some((Err(device_err(res)), buf));
    }
    let len = (res as usize).min(buf.buf_cap());
    // SAFETY: the device wrote `res` bytes into the offered capacity before
    // posting the completion, and `len` is clamped to that capacity, so every
    // byte below it is initialized.
    unsafe { SetLen::set_len(&mut buf, len) };
    Some((Ok(len), buf))
  }

  #[inline]
  fn fail(&mut self, _err: IoError) -> Option<Self::Output> {
    // A deferred read has no constructor failure to report.
    None
  }

  fn stale(&mut self, key: u64) -> Option<Self::Output> {
    let BareBufState::Raw(guard) = replace(&mut self.state, BareBufState::Done) else {
      return None;
    };
    // SAFETY: the guard owns the only un-restored token of this buffer.
    let buf = unsafe { guard.into_buf() };
    Some((Err(BareError::StaleKey(key).into()), buf))
  }

  fn cancel_payload(&mut self) -> Option<Box<dyn Any>> {
    let BareBufState::Raw(guard) = replace(&mut self.state, BareBufState::Done) else {
      return None;
    };
    // The owner token is boxed only when the slot becomes an orphan; a
    // cancellation while the descriptor is still queued leaves it unboxed.
    Some(Box::new(guard))
  }
}

#[cfg(feature = "fs")]
impl<B: IoBuf> BareKind for WriteKind<B> {
  type Output = (IoResult<usize>, B);

  fn start(&mut self, driver: &BareDriver) -> Option<Result<u64, Self::Output>> {
    let BareBufState::Init(buf) = replace(&mut self.state, BareBufState::Done) else {
      return None;
    };
    let (raw, head, len) = buf.into_raw();
    // SAFETY: `raw` is the token of the split call above and is un-restored.
    let guard = unsafe { BufRawGuard::<B>::new(raw) };
    let Ok(len) = u32::try_from(len) else {
      // SAFETY: `guard` owns the token from the split call above and this is its
      // only restore.
      let buf = unsafe { guard.into_buf() };
      return Some(Err((Err(IoError::from(BareError::FieldOverflow)), buf)));
    };
    self.req.addr = head as u64;
    self.req.len = len;
    self.state = BareBufState::Raw(guard);
    match driver.submit(BareQueue::Blk, self.req) {
      Ok(key) => Some(Ok(key)),
      Err(err) => {
        let BareBufState::Raw(guard) = replace(&mut self.state, BareBufState::Done) else {
          return None;
        };
        // SAFETY: the token was never restored, and the driver rejected the
        // descriptor so the device never saw the buffer.
        let buf = unsafe { guard.into_buf() };
        Some(Err((Err(err), buf)))
      }
    }
  }

  fn finish(
    &mut self,
    _driver: &BareDriver,
    _key: u64,
    res: i32,
    _flag: u32,
  ) -> Option<Self::Output> {
    let BareBufState::Raw(guard) = replace(&mut self.state, BareBufState::Done) else {
      return None;
    };
    // SAFETY: the completion proves the device finished with the token, and the
    // guard owns its only un-restored copy.
    let buf = unsafe { guard.into_buf() };
    let out = if res < 0 {
      Err(device_err(res))
    } else {
      Ok(res as usize)
    };
    Some((out, buf))
  }

  #[inline]
  fn fail(&mut self, _err: IoError) -> Option<Self::Output> {
    // A deferred write has no constructor failure to report.
    None
  }

  fn stale(&mut self, key: u64) -> Option<Self::Output> {
    let BareBufState::Raw(guard) = replace(&mut self.state, BareBufState::Done) else {
      return None;
    };
    // SAFETY: the guard owns the only un-restored token of this buffer.
    let buf = unsafe { guard.into_buf() };
    Some((Err(BareError::StaleKey(key).into()), buf))
  }

  fn cancel_payload(&mut self) -> Option<Box<dyn Any>> {
    let BareBufState::Raw(guard) = replace(&mut self.state, BareBufState::Done) else {
      return None;
    };
    // The owner token is boxed only when the slot becomes an orphan; a
    // cancellation while the descriptor is still queued leaves it unboxed.
    Some(Box::new(guard))
  }
}

/// Progress of one completion future.
enum BareSlot {
  /// Deferred kind whose submission has not happened yet.
  #[cfg(feature = "fs")]
  Init,
  /// Entry handed to the ring; the slot will carry the completion.
  Submitted(u64),
  /// Submission failed before the entry reached the ring.
  Failed(IoError),
  /// Resolved.
  Done,
}

/// Future backed by one driver slot.
///
/// The pinned projection is what lets a transfer kind register the address of
/// its caller buffer: the buffer is dismantled only after the future is pinned,
/// and every later poll touches the owner token instead of the allocation.
pub(crate) struct BareFuture<'a, K: BareKind> {
  /// Driver the operation is submitted to.
  driver: &'a BareDriver,
  /// Current progress.
  slot: BareSlot,
  /// Operation-specific submission, completion and cancellation behavior.
  kind: K,
  /// Keeps the future from being moved after a buffer address is registered.
  _pin: PhantomPinned,
}

impl<'a, K: BareKind> BareFuture<'a, K> {
  /// Builds a future whose operation already reached the driver.
  #[inline]
  fn eager(driver: &'a BareDriver, queue: BareQueue, req: BareReq, kind: K) -> Self {
    let slot = match driver.submit(queue, req) {
      Ok(key) => BareSlot::Submitted(key),
      Err(err) => BareSlot::Failed(err),
    };
    Self {
      driver,
      slot,
      kind,
      _pin: PhantomPinned,
    }
  }

  /// Builds a future whose operation submits on its first poll.
  #[cfg(feature = "fs")]
  #[inline]
  fn deferred(driver: &'a BareDriver, kind: K) -> Self {
    Self {
      driver,
      slot: BareSlot::Init,
      kind,
      _pin: PhantomPinned,
    }
  }
}

/// Future that turns one completion into a decoded value.
pub(crate) type BareDecodeFuture<'a, T> = BareFuture<'a, DecodeKind<T>>;

impl<'a, T> BareFuture<'a, DecodeKind<T>> {
  /// Submits one decoded operation and keeps `payload` alive while it runs.
  pub(crate) fn new(
    driver: &'a BareDriver,
    queue: BareQueue,
    req: BareReq,
    decode: fn(i32, u32) -> IoResult<T>,
    payload: Option<Box<dyn Any>>,
  ) -> Self {
    Self::eager(driver, queue, req, DecodeKind { decode, payload })
  }
}

/// Future that copies a fixed-size result out of the slot buffer.
#[cfg(feature = "fs")]
pub(crate) type BareOutFuture<'a, T> = BareFuture<'a, OutKind<T>>;

#[cfg(feature = "fs")]
impl<'a, T: Copy> BareFuture<'a, OutKind<T>> {
  /// Submits one fixed-size output operation and keeps `payload` alive.
  pub(crate) fn new(
    driver: &'a BareDriver,
    queue: BareQueue,
    req: BareReq,
    payload: Option<Box<dyn Any>>,
  ) -> Self {
    Self::eager(
      driver,
      queue,
      req,
      OutKind {
        payload,
        _out: PhantomData,
      },
    )
  }
}

/// Future that reads into a caller buffer.
#[cfg(feature = "fs")]
pub(crate) type BareReadFuture<'a, B> = BareFuture<'a, ReadKind<B>>;

#[cfg(feature = "fs")]
impl<'a, B: IoBufMut> BareFuture<'a, ReadKind<B>> {
  /// Builds a read that submits on its first poll.
  pub(crate) fn new(driver: &'a BareDriver, req: BareReq, buf: B) -> Self {
    Self::deferred(
      driver,
      ReadKind {
        req,
        state: BareBufState::Init(buf),
      },
    )
  }
}

/// Future that writes a caller buffer.
#[cfg(feature = "fs")]
pub(crate) type BareWriteFuture<'a, B> = BareFuture<'a, WriteKind<B>>;

#[cfg(feature = "fs")]
impl<'a, B: IoBuf> BareFuture<'a, WriteKind<B>> {
  /// Builds a write that submits on its first poll.
  pub(crate) fn new(driver: &'a BareDriver, req: BareReq, buf: B) -> Self {
    Self::deferred(
      driver,
      WriteKind {
        req,
        state: BareBufState::Init(buf),
      },
    )
  }
}

impl<K: BareKind> Future for BareFuture<'_, K> {
  type Output = K::Output;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    // SAFETY: a transfer kind dismantles its buffer only before the address
    // reaches the descriptor, and every later poll touches the owner token
    // instead of the allocation, so no pinned field is ever moved after
    // submission.
    let this = unsafe { self.get_unchecked_mut() };
    let key = match replace(&mut this.slot, BareSlot::Done) {
      BareSlot::Failed(err) => {
        return match this.kind.fail(err) {
          Some(out) => Poll::Ready(out),
          None => Poll::Pending,
        };
      }
      #[cfg(feature = "fs")]
      BareSlot::Init => match this.kind.start(this.driver) {
        Some(Ok(key)) => {
          this.slot = BareSlot::Submitted(key);
          key
        }
        Some(Err(out)) => return Poll::Ready(out),
        // Only an eager kind leaves the slot unstarted, and its constructor
        // already stored a key or a failure, so this arm never runs.
        None => return this.kind.unsupported().map_or(Poll::Pending, Poll::Ready),
      },
      BareSlot::Submitted(key) => {
        this.slot = BareSlot::Submitted(key);
        key
      }
      // A second poll after completion must not touch taken state; an eager
      // kind reports the board-level unsupported error as it did before.
      BareSlot::Done => return this.kind.unsupported().map_or(Poll::Pending, Poll::Ready),
    };
    match this.driver.poll_slot(key, cx.waker()) {
      Poll::Pending => Poll::Pending,
      Poll::Ready(Some((res, flag))) => {
        // A fixed-size output reads the result buffer the slot still owns, so
        // the kind finishes before the slot is released.
        let out = this.kind.finish(this.driver, key, res, flag);
        this.driver.release_slot(key);
        this.slot = BareSlot::Done;
        match out {
          Some(out) => Poll::Ready(out),
          None => Poll::Pending,
        }
      }
      Poll::Ready(None) => {
        this.slot = BareSlot::Done;
        match this.kind.stale(key) {
          Some(out) => Poll::Ready(out),
          None => Poll::Pending,
        }
      }
    }
  }
}

impl<K: BareKind> Drop for BareFuture<'_, K> {
  fn drop(&mut self) {
    let BareSlot::Submitted(key) = replace(&mut self.slot, BareSlot::Done) else {
      return;
    };
    let payload = self.kind.cancel_payload();
    self.driver.cancel_slot(key, move || payload);
  }
}
