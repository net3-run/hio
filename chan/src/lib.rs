//! Hybrid blocking and async lock-free channels for `hio`.
//!
//! Features zero-heap-allocation stack-pinned wait nodes (`MultiWait` / `SingleWait`),
//! static monomorphized flavors (`spsc`, `mpsc`, `mpmc`), single-RMW Futex `oneshot`,
//! close-broadcast `null`, packed Futex `WaitGroup`, and O(1) bitmap `Select` / `Multiplex`.

#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::undocumented_unsafe_blocks)]
#![deny(clippy::disallowed_types)]
#![expect(
  clippy::type_complexity,
  reason = "the channel constructors return the documented sender/receiver pair"
)]

use core::{future::Future, time::Duration};

mod async_rx;
mod async_tx;
mod bit_lock;
mod block_rx;
mod block_tx;
pub mod error;
mod flavor;
mod local;
pub mod mpmc;
pub mod mpsc;
pub mod mux;
pub mod null;
pub mod oneshot;
#[cfg(feature = "rt")]
mod rt;
pub mod sel_state;
pub mod select;
pub mod shared;
pub mod spsc;
pub mod stream;
mod typed;
#[cfg(feature = "rt")]
pub mod ui_wake;
pub mod wait;
mod wait_multi;
pub mod wg;

pub use async_rx::{AsyncRx, MAsyncRx, RecvFut, WeakAsyncRx};
pub use async_tx::{AsyncTx, MAsyncTx, SendFut, WeakAsyncTx};
pub use block_rx::{MRx, MRxIter, Rx, RxIter, WeakRx};
pub use block_tx::{MTx, Tx, WeakTx};
pub use error::{
  RecvErr, RecvTimeoutErr, SendErr, SendTimeoutErr, SinkErr, TryRecvErr, TrySendErr,
};
pub use flavor::{Flavor, FlavorMc, FlavorMp, FlavorNew, FlavorSelect, FlavorWrap, Multi, Single};
pub use local::{LocalRecvFut, LocalRx, LocalSendFut, LocalTx};
pub use mux::{DEFAULT_WEIGHT, Multiplex, Mux};
pub use null::{CloseHandle, NullQueue};
pub use oneshot::{OneshotPool, OneshotRx, OneshotTx};
#[cfg(feature = "rt")]
pub use rt::TrimSpare;
pub use select::{Select, SelectMode, SelectRx, SelectToken};
pub use stream::{AsyncSink, AsyncStream};
pub use typed::{TypedSelect, TypedToken};
#[cfg(feature = "rt")]
pub use ui_wake::{ChanUiGate, UI_ARMED, UI_IDLE, UI_SIGNALED};
pub use wg::{InlineWaitGroup, WaitGroup, WaitGuard};

/// Unified blocking sender abstraction enabling generic throughput benchmarks and helpers.
pub trait BlockTx<T: Send> {
  /// Non-blocking enqueue returning `Err(TrySendErr::Full | Closed)` without parking.
  fn try_send(&self, item: T) -> Result<(), TrySendErr<T>>;
  /// Blocking enqueue returning `Err(SendErr)` only once all receivers close.
  fn send(&self, item: T) -> Result<(), SendErr<T>>;
  /// Deadline-bounded blocking enqueue recovering `T` cleanly on timeout.
  fn send_timeout(&self, item: T, dur: Duration) -> Result<(), SendTimeoutErr<T>>;
}

/// Unified blocking receiver abstraction enabling generic throughput benchmarks and helpers.
pub trait BlockRx<T: Send> {
  /// Non-blocking dequeue returning `Err(TryRecvErr::Empty | Closed)`.
  fn try_recv(&self) -> Result<T, TryRecvErr>;
  /// Blocking dequeue returning `Err(RecvErr)` once all senders drop and queue drains.
  fn recv(&self) -> Result<T, RecvErr>;
  /// Deadline-bounded blocking dequeue.
  fn recv_timeout(&self, dur: Duration) -> Result<T, RecvTimeoutErr>;
}

/// Unified zero-box async sender trait using Rust 2024 native RPITIT futures.
pub trait AsyncTxOp<T: Send> {
  /// Non-blocking enqueue attempt.
  fn try_send(&self, item: T) -> Result<(), TrySendErr<T>>;
  /// Zero-heap-allocation async enqueue future.
  fn send(&self, item: T) -> impl Future<Output = Result<(), SendErr<T>>> + use<'_, Self, T>;
}

/// Unified zero-box async receiver trait using Rust 2024 native RPITIT futures.
pub trait AsyncRxOp<T: Send> {
  /// Non-blocking dequeue attempt.
  fn try_recv(&self) -> Result<T, TryRecvErr>;
  /// Zero-heap-allocation async dequeue future.
  fn recv(&self) -> impl Future<Output = Result<T, RecvErr>> + use<'_, Self, T>;
}

impl<F: Flavor> BlockTx<F::Item> for Tx<F> {
  #[inline]
  fn try_send(&self, item: F::Item) -> Result<(), TrySendErr<F::Item>> {
    Tx::try_send(self, item)
  }

  #[inline]
  fn send(&self, item: F::Item) -> Result<(), SendErr<F::Item>> {
    Tx::send(self, item)
  }

  #[inline]
  fn send_timeout(&self, item: F::Item, dur: Duration) -> Result<(), SendTimeoutErr<F::Item>> {
    Tx::send_timeout(self, item, dur)
  }
}

impl<F: FlavorMp> BlockTx<F::Item> for MTx<F> {
  #[inline]
  fn try_send(&self, item: F::Item) -> Result<(), TrySendErr<F::Item>> {
    MTx::try_send(self, item)
  }

  #[inline]
  fn send(&self, item: F::Item) -> Result<(), SendErr<F::Item>> {
    MTx::send(self, item)
  }

  #[inline]
  fn send_timeout(&self, item: F::Item, dur: Duration) -> Result<(), SendTimeoutErr<F::Item>> {
    MTx::send_timeout(self, item, dur)
  }
}

impl<F: Flavor> BlockRx<F::Item> for Rx<F> {
  #[inline]
  fn try_recv(&self) -> Result<F::Item, TryRecvErr> {
    Rx::try_recv(self)
  }

  #[inline]
  fn recv(&self) -> Result<F::Item, RecvErr> {
    Rx::recv(self)
  }

  #[inline]
  fn recv_timeout(&self, dur: Duration) -> Result<F::Item, RecvTimeoutErr> {
    Rx::recv_timeout(self, dur)
  }
}

impl<F: FlavorMc> BlockRx<F::Item> for MRx<F> {
  #[inline]
  fn try_recv(&self) -> Result<F::Item, TryRecvErr> {
    MRx::try_recv(self)
  }

  #[inline]
  fn recv(&self) -> Result<F::Item, RecvErr> {
    MRx::recv(self)
  }

  #[inline]
  fn recv_timeout(&self, dur: Duration) -> Result<F::Item, RecvTimeoutErr> {
    MRx::recv_timeout(self, dur)
  }
}

impl<F: Flavor> AsyncTxOp<F::Item> for AsyncTx<F> {
  #[inline]
  fn try_send(&self, item: F::Item) -> Result<(), TrySendErr<F::Item>> {
    AsyncTx::try_send(self, item)
  }

  #[inline]
  fn send(&self, item: F::Item) -> impl Future<Output = Result<(), SendErr<F::Item>>> + use<'_, F> {
    AsyncTx::send(self, item)
  }
}

impl<F: FlavorMp> AsyncTxOp<F::Item> for MAsyncTx<F> {
  #[inline]
  fn try_send(&self, item: F::Item) -> Result<(), TrySendErr<F::Item>> {
    MAsyncTx::try_send(self, item)
  }

  #[inline]
  fn send(&self, item: F::Item) -> impl Future<Output = Result<(), SendErr<F::Item>>> + use<'_, F> {
    MAsyncTx::send(self, item)
  }
}

impl<F: Flavor> AsyncRxOp<F::Item> for AsyncRx<F> {
  #[inline]
  fn try_recv(&self) -> Result<F::Item, TryRecvErr> {
    AsyncRx::try_recv(self)
  }

  #[inline]
  fn recv(&self) -> impl Future<Output = Result<F::Item, RecvErr>> + use<'_, F> {
    AsyncRx::recv(self)
  }
}

impl<F: FlavorMc> AsyncRxOp<F::Item> for MAsyncRx<F> {
  #[inline]
  fn try_recv(&self) -> Result<F::Item, TryRecvErr> {
    MAsyncRx::try_recv(self)
  }

  #[inline]
  fn recv(&self) -> impl Future<Output = Result<F::Item, RecvErr>> + use<'_, F> {
    MAsyncRx::recv(self)
  }
}
