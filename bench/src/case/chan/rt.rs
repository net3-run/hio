//! `rt` channel matrix: the `hio_chan` async endpoints on `hio_exec` against
//! the tokio current-thread runtime and the async channel libraries.
//!
//! One adapter trait describes a channel flavour and each scenario body is
//! written once, so producer and consumer topology, message count, capacity
//! and checksum are identical across implementations. The six scenes keep
//! their own row ids; the blocking matrix in `block.rs` is untouched.

#[cfg(feature = "bench-tokio")]
use std::future::poll_fn;
#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
use std::pin::pin;
#[cfg(any(feature = "bench-chan", feature = "bench-hiochan"))]
use std::rc::Rc;
use std::{cell::RefCell, hint::black_box, marker::PhantomData};
#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
use std::{pin::Pin, task::Poll};

#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
use crossfire::{
  AsyncRx as CfAsyncRx, AsyncTx as CfAsyncTx, MAsyncTx as CfMAsyncTx, mpsc as cf_mpsc_rt,
  spsc as cf_spsc_rt,
};
#[cfg(feature = "bench-hiochan")]
use hio_chan::{
  AsyncRx as HioAsyncRx, AsyncTx as HioAsyncTx, LocalRx, LocalTx, MAsyncRx as HioMAsyncRx,
  MAsyncTx as HioMAsyncTx, Multiplex as HioMultiplex, Select, SelectMode, TrySendErr, TypedSelect,
  mpmc as hio_mpmc, mpsc as hio_mpsc, oneshot as hio_oneshot, spsc as hio_spsc,
};
#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
use kanal::{
  AsyncReceiver as KanalRx, AsyncSender as KanalTx, bounded_async as kanal_bounded_async,
};
#[cfg(feature = "bench-tokio")]
use tokio::select;
#[cfg(feature = "bench-tokio")]
use tokio::sync::mpsc::{Receiver as TokioRx, Sender as TokioTx, channel as tokio_channel};
#[cfg(feature = "bench-tokio")]
use tokio::sync::oneshot as tokio_oneshot;

use super::block::{stamp, stamped_sum};
#[cfg(feature = "bench-hiochan")]
use crate::lib_meta::META_HIO_CHAN;
#[cfg(feature = "bench-tokio")]
use crate::lib_meta::META_TOKIO_CHAN;
#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
use crate::lib_meta::{META_ASYNC_CHANNEL_RT, META_CROSSFIRE_CHAN, META_KANAL_RT};
#[cfg(feature = "bench-hiochan")]
use crate::rt::hio_rt::HioCore;
#[cfg(feature = "bench-tokio")]
use crate::rt::tokio_rt::TokioCt;
use crate::{
  Registry, RowMeta,
  base::{Drive, SyncCase, Work},
};

/// Capacity of every async channel in the matrix.
const BOUND: usize = 100;
/// Capacity of the park-dense rows: one slot, so every message parks a side.
const PARK_BOUND: usize = 1;
/// Channels a select or multiplex scene fans in.
const CH_CNT: usize = 4;
/// Scene ids of the `rt` matrix.
const SCENE_SPSC: &str = "chan/rt_spsc_b100";
const SCENE_MPSC: &str = "chan/rt_mpsc4_b100";
// Park-dense rows: capacity 1 makes the producer wait for space and the
// consumer wait for an item on every message, so both edges pay their park
// protocol instead of amortising it over a hundred queued items.
//
// `ASYNC_SC_MAX_BOUND` already picks the symmetric SC protocol at this bound,
// so the control rows force the *asymmetric* pair instead: a forced-SC twin
// here would run the identical protocol on both rows and price nothing.
const SCENE_SPSC_PARK: &str = "chan/rt_spsc_park";
const SCENE_MPSC_PARK: &str = "chan/rt_mpsc4_park";
const SCENE_SPSC_PARK_ASYM: &str = "chan/rt_spsc_park_asym";
const SCENE_MPSC_PARK_ASYM: &str = "chan/rt_mpsc4_park_asym";
// Throughput twins of the `_sc` rows: capacity 100 with both ends forced onto
// the symmetric SC protocol. They bound the other side of the capacity rule, so
// a bound raised past the crossover shows up as a throughput loss here.
const SCENE_SPSC_SC: &str = "chan/rt_spsc_b100_sc";
const SCENE_MPSC_SC: &str = "chan/rt_mpsc4_b100_sc";
const SCENE_MPMC: &str = "chan/rt_mpmc4_b100";
const SCENE_SELECT: &str = "chan/rt_select4_rr";
const SCENE_SELECT_TYPED: &str = "chan/rt_select4_typed_rr";
const SCENE_SPSC_LOCAL: &str = "chan/rt_spsc_local_b100";
const SCENE_MPSC_LOCAL: &str = "chan/rt_mpsc4_local_b100";
const SCENE_MULTIPLEX: &str = "chan/rt_multiplex4";
const SCENE_ONESHOT: &str = "chan/rt_oneshot";

/// Machine readable row parameters shared by every `rt` scene.
fn unit_li(bound: u64, producer: u64, consumer: u64) -> Vec<(&'static str, u64)> {
  vec![
    ("bound", bound),
    ("producer", producer),
    ("consumer", consumer),
  ]
}

/// Async channel flavour shared by every `rt` scene.
/// Sender and receiver pair returned by [`RtLib::pair`].
type RtPair<L, T> = (<L as RtLib>::Tx<T>, <L as RtLib>::Rx<T>);

pub(crate) trait RtLib {
  /// Implementation name stamped into the result row.
  const NAME: &'static str;
  /// Async producer half.
  type Tx<T: Send + 'static>;
  /// Async consumer half.
  type Rx<T: Send + 'static>;

  /// Builds one pair of this flavour at capacity `cap`.
  fn pair<T: Send + Unpin + 'static>(cap: usize) -> RtPair<Self, T>;
  /// Enqueues one item, waiting for capacity when the bound is reached.
  async fn send<T: Send + Unpin + 'static>(tx: &Self::Tx<T>, item: T);
  /// Dequeues one item, returning `None` once every sender is gone.
  async fn recv<T: Send + Unpin + 'static>(rx: &Self::Rx<T>) -> Option<T>;
}

/// Flavour whose producer half clones across producer tasks.
pub(crate) trait RtLibMp: RtLib {
  /// Clones the producer half for one more producer task.
  fn tx_clone<T: Send + Unpin + 'static>(tx: &Self::Tx<T>) -> Self::Tx<T>;
}

/// Flavour whose consumer half clones across consumer tasks.
#[cfg(any(feature = "bench-chan", feature = "bench-hiochan"))]
pub(crate) trait RtLibMc: RtLib {
  /// Clones the consumer half for one more consumer task.
  fn rx_clone<T: Send + Unpin + 'static>(rx: &Self::Rx<T>) -> Self::Rx<T>;
}

/// Emits the shared async `send`/`recv` bodies of one flavour.
macro_rules! rt_ops {
  () => {
    #[inline]
    async fn send<T: Send + Unpin + 'static>(tx: &Self::Tx<T>, item: T) {
      tx.send(item).await.unwrap();
    }
    #[inline]
    async fn recv<T: Send + Unpin + 'static>(rx: &Self::Rx<T>) -> Option<T> {
      rx.recv().await.ok()
    }
  };
}

/// Emits the shared async bodies of a flavour whose futures need pinning.
macro_rules! rt_pin_ops {
  () => {
    #[inline]
    async fn send<T: Send + Unpin + 'static>(tx: &Self::Tx<T>, item: T) {
      pin!(tx.send(item)).await.unwrap();
    }
    #[inline]
    async fn recv<T: Send + Unpin + 'static>(rx: &Self::Rx<T>) -> Option<T> {
      pin!(rx.recv()).await.ok()
    }
  };
}

/// Emits the shared producer-clone body of one flavour.
macro_rules! rt_tx_clone {
  () => {
    #[inline]
    fn tx_clone<T: Send + Unpin + 'static>(tx: &Self::Tx<T>) -> Self::Tx<T> {
      tx.clone()
    }
  };
}

/// Emits the shared consumer-clone body of one flavour.
#[cfg(any(feature = "bench-chan", feature = "bench-hiochan"))]
macro_rules! rt_rx_clone {
  () => {
    #[inline]
    fn rx_clone<T: Send + Unpin + 'static>(rx: &Self::Rx<T>) -> Self::Rx<T> {
      rx.clone()
    }
  };
}

/// `hio_chan` spsc async ring.
#[cfg(feature = "bench-hiochan")]
pub(crate) struct HioSpsc;

#[cfg(feature = "bench-hiochan")]
impl RtLib for HioSpsc {
  const NAME: &'static str = "hio-chan";
  type Tx<T: Send + 'static> = HioAsyncTx<hio_spsc::Ring<T>>;
  type Rx<T: Send + 'static> = HioAsyncRx<hio_spsc::Ring<T>>;
  fn pair<T: Send + Unpin + 'static>(cap: usize) -> (Self::Tx<T>, Self::Rx<T>) {
    hio_spsc::bounded_async(cap)
  }
  rt_ops!();
}

/// `hio_chan` spsc async ring forced onto the symmetric SC protocol.
///
/// `bounded_async` picks the asymmetric pair where the platform can publish a
/// wait check without a hardware fence; `build_sc(_, true, true)` keeps both
/// ends on a per-message `mfence`. Only the park-dense `_sc` rows use it.
#[cfg(feature = "bench-hiochan")]
pub(crate) struct HioSpscSc;

#[cfg(feature = "bench-hiochan")]
impl RtLib for HioSpscSc {
  const NAME: &'static str = "hio-chan-sc";
  type Tx<T: Send + 'static> = HioAsyncTx<hio_spsc::Ring<T>>;
  type Rx<T: Send + 'static> = HioAsyncRx<hio_spsc::Ring<T>>;
  fn pair<T: Send + Unpin + 'static>(cap: usize) -> (Self::Tx<T>, Self::Rx<T>) {
    hio_spsc::build_sc(hio_chan::FlavorNew::new(cap), true, true)
  }
  rt_ops!();
}

/// `hio_chan` mpsc async ring.
#[cfg(feature = "bench-hiochan")]
pub(crate) struct HioMpsc;

#[cfg(feature = "bench-hiochan")]
impl RtLib for HioMpsc {
  const NAME: &'static str = "hio-chan";
  type Tx<T: Send + 'static> = HioMAsyncTx<hio_mpsc::Ring<T>>;
  type Rx<T: Send + 'static> = HioAsyncRx<hio_mpsc::Ring<T>>;
  fn pair<T: Send + Unpin + 'static>(cap: usize) -> (Self::Tx<T>, Self::Rx<T>) {
    hio_mpsc::bounded_async(cap)
  }
  rt_ops!();
}

/// `hio_chan` spsc async ring forced onto the asymmetric wake pair.
///
/// The capacity rule picks this pair only above `ASYNC_SC_MAX_BOUND`, so the
/// park-dense rows need an explicit override to price it at capacity 1.
#[cfg(feature = "bench-hiochan")]
pub(crate) struct HioSpscAsym;

#[cfg(feature = "bench-hiochan")]
impl RtLib for HioSpscAsym {
  const NAME: &'static str = "hio-chan-asym";
  type Tx<T: Send + 'static> = HioAsyncTx<hio_spsc::Ring<T>>;
  type Rx<T: Send + 'static> = HioAsyncRx<hio_spsc::Ring<T>>;
  fn pair<T: Send + Unpin + 'static>(cap: usize) -> (Self::Tx<T>, Self::Rx<T>) {
    hio_spsc::build_sc(hio_chan::FlavorNew::new(cap), false, false)
  }
  rt_ops!();
}

/// `hio_chan` mpsc async ring forced onto the symmetric SC protocol.
#[cfg(feature = "bench-hiochan")]
pub(crate) struct HioMpscSc;

#[cfg(feature = "bench-hiochan")]
impl RtLib for HioMpscSc {
  const NAME: &'static str = "hio-chan-sc";
  type Tx<T: Send + 'static> = HioMAsyncTx<hio_mpsc::Ring<T>>;
  type Rx<T: Send + 'static> = HioAsyncRx<hio_mpsc::Ring<T>>;
  fn pair<T: Send + Unpin + 'static>(cap: usize) -> (Self::Tx<T>, Self::Rx<T>) {
    hio_mpsc::build_sc(hio_chan::FlavorNew::new(cap), true, true)
  }
  rt_ops!();
}

/// `hio_chan` mpsc async ring forced onto the asymmetric wake pair.
#[cfg(feature = "bench-hiochan")]
pub(crate) struct HioMpscAsym;

#[cfg(feature = "bench-hiochan")]
impl RtLib for HioMpscAsym {
  const NAME: &'static str = "hio-chan-asym";
  type Tx<T: Send + 'static> = HioMAsyncTx<hio_mpsc::Ring<T>>;
  type Rx<T: Send + 'static> = HioAsyncRx<hio_mpsc::Ring<T>>;
  fn pair<T: Send + Unpin + 'static>(cap: usize) -> (Self::Tx<T>, Self::Rx<T>) {
    hio_mpsc::build_sc(hio_chan::FlavorNew::new(cap), false, false)
  }
  rt_ops!();
}

#[cfg(feature = "bench-hiochan")]
impl RtLibMp for HioMpscAsym {
  rt_tx_clone!();
}

#[cfg(feature = "bench-hiochan")]
impl RtLibMp for HioMpscSc {
  rt_tx_clone!();
}

#[cfg(feature = "bench-hiochan")]
impl RtLibMp for HioMpsc {
  rt_tx_clone!();
}

/// `hio_chan` spsc async ring with same-thread (`!Send`) endpoints.
///
/// The payload, bound and topology match [`HioSpsc`]; only the endpoint flavour
/// differs, so the local rows show what skipping the cross-core wake fence buys
/// on the single-core `hio_exec` driver (`spawn_local`, never a worker pool).
#[cfg(feature = "bench-hiochan")]
pub(crate) struct HioSpscLocal;

#[cfg(feature = "bench-hiochan")]
impl RtLib for HioSpscLocal {
  const NAME: &'static str = "hio-chan";
  type Tx<T: Send + 'static> = LocalTx<hio_spsc::Ring<T>>;
  type Rx<T: Send + 'static> = LocalRx<hio_spsc::Ring<T>>;
  fn pair<T: Send + Unpin + 'static>(cap: usize) -> (Self::Tx<T>, Self::Rx<T>) {
    hio_spsc::bounded_local_async(cap)
  }
  rt_ops!();
}

/// `hio_chan` mpsc async ring with same-thread (`!Send`) endpoints.
#[cfg(feature = "bench-hiochan")]
pub(crate) struct HioMpscLocal;

#[cfg(feature = "bench-hiochan")]
impl RtLib for HioMpscLocal {
  const NAME: &'static str = "hio-chan";
  type Tx<T: Send + 'static> = LocalTx<hio_mpsc::Ring<T>>;
  type Rx<T: Send + 'static> = LocalRx<hio_mpsc::Ring<T>>;
  fn pair<T: Send + Unpin + 'static>(cap: usize) -> (Self::Tx<T>, Self::Rx<T>) {
    hio_mpsc::bounded_local_async(cap)
  }
  rt_ops!();
}

#[cfg(feature = "bench-hiochan")]
impl RtLibMp for HioMpscLocal {
  rt_tx_clone!();
}

/// `hio_chan` mpmc async ring.
#[cfg(feature = "bench-hiochan")]
pub(crate) struct HioMpmc;

#[cfg(feature = "bench-hiochan")]
impl RtLib for HioMpmc {
  const NAME: &'static str = "hio-chan";
  type Tx<T: Send + 'static> = HioMAsyncTx<hio_mpmc::Ring<T>>;
  type Rx<T: Send + 'static> = HioMAsyncRx<hio_mpmc::Ring<T>>;
  fn pair<T: Send + Unpin + 'static>(cap: usize) -> (Self::Tx<T>, Self::Rx<T>) {
    hio_mpmc::bounded_async(cap)
  }
  rt_ops!();
}

#[cfg(feature = "bench-hiochan")]
impl RtLibMp for HioMpmc {
  rt_tx_clone!();
}

#[cfg(feature = "bench-hiochan")]
impl RtLibMc for HioMpmc {
  rt_rx_clone!();
}

/// `tokio::sync::mpsc` on the current-thread runtime.
#[cfg(feature = "bench-tokio")]
pub(crate) struct TokioChan;

#[cfg(feature = "bench-tokio")]
impl RtLib for TokioChan {
  const NAME: &'static str = "tokio";
  type Tx<T: Send + 'static> = TokioTx<T>;
  // The receiver half mutates on every dequeue; the cell keeps the shared
  // `&Rx` adapter signature without adding a lock to the single-thread scenes.
  type Rx<T: Send + 'static> = RefCell<TokioRx<T>>;
  fn pair<T: Send + Unpin + 'static>(cap: usize) -> (Self::Tx<T>, Self::Rx<T>) {
    let (tx, rx) = tokio_channel(cap);
    (tx, RefCell::new(rx))
  }
  #[inline]
  async fn send<T: Send + Unpin + 'static>(tx: &Self::Tx<T>, item: T) {
    tx.send(item).await.unwrap();
  }
  #[inline]
  async fn recv<T: Send + Unpin + 'static>(rx: &Self::Rx<T>) -> Option<T> {
    // Polling inside `poll_fn` borrows the receiver only while the poll runs,
    // so no `RefCell` borrow is held across the await point.
    poll_fn(|cx| rx.borrow_mut().poll_recv(cx)).await
  }
}

#[cfg(feature = "bench-tokio")]
impl RtLibMp for TokioChan {
  rt_tx_clone!();
}

/// `async-channel` bounded flavour.
#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
pub(crate) struct AsyncChannelChan;

#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
impl RtLib for AsyncChannelChan {
  const NAME: &'static str = "async-channel";
  type Tx<T: Send + 'static> = async_channel::Sender<T>;
  type Rx<T: Send + 'static> = async_channel::Receiver<T>;
  fn pair<T: Send + Unpin + 'static>(cap: usize) -> (Self::Tx<T>, Self::Rx<T>) {
    async_channel::bounded(cap)
  }
  rt_ops!();
}

#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
impl RtLibMp for AsyncChannelChan {
  rt_tx_clone!();
}

#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
impl RtLibMc for AsyncChannelChan {
  rt_rx_clone!();
}

/// `crossfire` bounded async spsc flavour.
#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
pub(crate) struct CfSpscChan;

#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
impl RtLib for CfSpscChan {
  const NAME: &'static str = "crossfire";
  type Tx<T: Send + 'static> = CfAsyncTx<cf_spsc_rt::Array<T>>;
  type Rx<T: Send + 'static> = CfAsyncRx<cf_spsc_rt::Array<T>>;
  fn pair<T: Send + Unpin + 'static>(cap: usize) -> (Self::Tx<T>, Self::Rx<T>) {
    cf_spsc_rt::bounded_async(cap)
  }
  rt_pin_ops!();
}

/// `crossfire` bounded async mpsc flavour.
#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
pub(crate) struct CfMpscChan;

#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
impl RtLib for CfMpscChan {
  const NAME: &'static str = "crossfire";
  type Tx<T: Send + 'static> = CfMAsyncTx<cf_mpsc_rt::Array<T>>;
  type Rx<T: Send + 'static> = CfAsyncRx<cf_mpsc_rt::Array<T>>;
  fn pair<T: Send + Unpin + 'static>(cap: usize) -> (Self::Tx<T>, Self::Rx<T>) {
    cf_mpsc_rt::bounded_async(cap)
  }
  rt_pin_ops!();
}

#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
impl RtLibMp for CfMpscChan {
  #[inline]
  fn tx_clone<T: Send + Unpin + 'static>(tx: &Self::Tx<T>) -> Self::Tx<T> {
    (*tx).clone()
  }
}

/// `flume` bounded async flavour.
#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
pub(crate) struct FlumeChan;

#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
impl RtLib for FlumeChan {
  const NAME: &'static str = "flume";
  type Tx<T: Send + 'static> = flume::Sender<T>;
  type Rx<T: Send + 'static> = flume::Receiver<T>;
  fn pair<T: Send + Unpin + 'static>(cap: usize) -> (Self::Tx<T>, Self::Rx<T>) {
    flume::bounded(cap)
  }
  #[inline]
  async fn send<T: Send + Unpin + 'static>(tx: &Self::Tx<T>, item: T) {
    tx.send_async(item).await.unwrap();
  }
  #[inline]
  async fn recv<T: Send + Unpin + 'static>(rx: &Self::Rx<T>) -> Option<T> {
    rx.recv_async().await.ok()
  }
}

#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
impl RtLibMp for FlumeChan {
  rt_tx_clone!();
}

/// `kanal` bounded async flavour.
#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
pub(crate) struct KanalChan;

#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
impl RtLib for KanalChan {
  const NAME: &'static str = "kanal";
  type Tx<T: Send + 'static> = KanalTx<T>;
  type Rx<T: Send + 'static> = KanalRx<T>;
  fn pair<T: Send + Unpin + 'static>(cap: usize) -> (Self::Tx<T>, Self::Rx<T>) {
    kanal_bounded_async(cap)
  }
  rt_pin_ops!();
}

#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
impl RtLibMp for KanalChan {
  rt_tx_clone!();
}

#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
impl RtLibMc for KanalChan {
  rt_rx_clone!();
}

/// Single producer, single consumer exchange of `iter` items.
///
/// `CAP` is the channel capacity: the throughput rows use [`BOUND`], the
/// park-dense rows [`PARK_BOUND`], which forces a wait on every message.
pub(crate) struct SpscCase<D: Drive, L: RtLib, const CAP: usize = BOUND> {
  /// Runtime adapter the scenario runs on.
  rt: D,
  /// Flavour marker.
  _marker: PhantomData<L>,
}

impl<D: Drive, L: RtLib, const CAP: usize> SpscCase<D, L, CAP> {
  /// Builds one spsc case on `rt`.
  pub(crate) fn new(rt: D) -> Self {
    Self {
      rt,
      _marker: PhantomData,
    }
  }
}

impl<D: Drive, L: RtLib + 'static, const CAP: usize> SyncCase for SpscCase<D, L, CAP>
where
  L::Tx<u64>: 'static,
  L::Rx<u64>: 'static,
{
  const NAME: &'static str = L::NAME;
  fn run(&mut self, iter: u64) -> u64 {
    self.rt.drive(async move {
      let (tx, rx) = L::pair::<u64>(CAP);
      let producer = D::spawn(async move {
        for i in 0..iter {
          L::send(&tx, i).await;
        }
      });
      let mut sum = 0_u64;
      for _ in 0..iter {
        sum = sum.wrapping_add(L::recv(&rx).await.expect("rt spsc closed"));
      }
      producer.await;
      assert_eq!(sum, stamped_sum(1, iter), "rt spsc checksum drift");
      black_box(sum);
      iter
    })
  }
}

/// `PROD` producers, one consumer over cloneable producer halves.
///
/// `CAP` is the channel capacity: see [`SpscCase`].
struct MpscCase<D: Drive, L: RtLibMp, const PROD: usize, const CAP: usize = BOUND> {
  /// Runtime adapter the scenario runs on.
  rt: D,
  /// Flavour marker.
  _marker: PhantomData<L>,
}

impl<D: Drive, L: RtLibMp + 'static, const PROD: usize, const CAP: usize> SyncCase
  for MpscCase<D, L, PROD, CAP>
where
  L::Tx<u64>: 'static,
  L::Rx<u64>: 'static,
{
  const NAME: &'static str = L::NAME;
  fn run(&mut self, iter: u64) -> u64 {
    self.rt.drive(async move {
      let (tx, rx) = L::pair::<u64>(CAP);
      let share = (iter / PROD as u64).max(1);
      let total = share * PROD as u64;
      let mut handle_li = Vec::with_capacity(PROD);
      for worker in 0..PROD {
        let tx = L::tx_clone(&tx);
        handle_li.push(D::spawn(async move {
          for i in 0..share {
            L::send(&tx, stamp(worker, i)).await;
          }
        }));
      }
      drop(tx);
      let mut sum = 0_u64;
      for _ in 0..total {
        sum = sum.wrapping_add(L::recv(&rx).await.expect("rt mpsc closed"));
      }
      for handle in handle_li {
        handle.await;
      }
      assert_eq!(sum, stamped_sum(PROD, share), "rt mpsc checksum drift");
      black_box(sum);
      total
    })
  }
}

/// `PROD` producers and `CONS` consumers over cloneable halves.
#[cfg(any(feature = "bench-chan", feature = "bench-hiochan"))]
struct MpmcCase<D: Drive, L: RtLibMp + RtLibMc, const PROD: usize, const CONS: usize> {
  /// Runtime adapter the scenario runs on.
  rt: D,
  /// Flavour marker.
  _marker: PhantomData<L>,
}

#[cfg(any(feature = "bench-chan", feature = "bench-hiochan"))]
impl<D: Drive, L: RtLibMp + RtLibMc + 'static, const PROD: usize, const CONS: usize> SyncCase
  for MpmcCase<D, L, PROD, CONS>
where
  L::Tx<u64>: 'static,
  L::Rx<u64>: 'static,
{
  const NAME: &'static str = L::NAME;
  fn run(&mut self, iter: u64) -> u64 {
    self.rt.drive(async move {
      let (tx, rx) = L::pair::<u64>(BOUND);
      let share = (iter / PROD as u64).max(1);
      let total = share * PROD as u64;
      let mut prod_li = Vec::with_capacity(PROD);
      for worker in 0..PROD {
        let tx = L::tx_clone(&tx);
        prod_li.push(D::spawn(async move {
          for i in 0..share {
            L::send(&tx, stamp(worker, i)).await;
          }
        }));
      }
      // Every consumer records its partial sum; the tasks run on one core, so
      // the shared cell needs no lock.
      let sum_li = Rc::new(RefCell::new(vec![0_u64; CONS]));
      let mut cons_li = Vec::with_capacity(CONS);
      for idx in 0..CONS {
        let rx = L::rx_clone(&rx);
        let sum_li = Rc::clone(&sum_li);
        cons_li.push(D::spawn(async move {
          let mut local = 0_u64;
          while let Some(v) = L::recv(&rx).await {
            local = local.wrapping_add(v);
          }
          sum_li.borrow_mut()[idx] = local;
        }));
      }
      // Dropping the last producer half lets every consumer terminate.
      drop(tx);
      drop(rx);
      for handle in prod_li {
        handle.await;
      }
      for handle in cons_li {
        handle.await;
      }
      let checksum = sum_li
        .borrow()
        .iter()
        .fold(0_u64, |a, v| a.wrapping_add(*v));
      assert_eq!(checksum, stamped_sum(PROD, share), "rt mpmc checksum drift");
      black_box(checksum);
      total
    })
  }
}

/// Four independent channels drained by one parked, fair select.
///
/// The four receive futures stay alive across selections: only the future of
/// the channel that completed is dropped and recreated. That keeps the others
/// registered with their channel waiters, so no message can be consumed and
/// discarded by a cancelled future, and the task parks on all four wakers
/// instead of spinning on non-blocking polls.
/// Boxed receive future of one fan-in channel.
#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
type RecvFut<'a> = Pin<Box<dyn Future<Output = Option<u64>> + 'a>>;

#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
struct FanInCase<D: Drive, L: RtLib> {
  /// Runtime adapter the scenario runs on.
  rt: D,
  /// Flavour marker.
  _marker: PhantomData<L>,
}

#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
impl<D: Drive, L: RtLib + 'static> SyncCase for FanInCase<D, L>
where
  L::Tx<u64>: 'static,
  L::Rx<u64>: 'static,
{
  const NAME: &'static str = L::NAME;
  fn run(&mut self, iter: u64) -> u64 {
    self.rt.drive(async move {
      let mut tx_li = Vec::with_capacity(CH_CNT);
      let mut rx_li = Vec::with_capacity(CH_CNT);
      for _ in 0..CH_CNT {
        let (tx, rx) = L::pair::<u64>(BOUND);
        tx_li.push(tx);
        rx_li.push(rx);
      }
      let share = (iter / CH_CNT as u64).max(1);
      let total = share * CH_CNT as u64;
      let mut handle_li = Vec::with_capacity(CH_CNT);
      for (worker, tx) in tx_li.into_iter().enumerate() {
        handle_li.push(D::spawn(async move {
          for i in 0..share {
            L::send(&tx, stamp(worker, i)).await;
          }
        }));
      }
      let mut sum = 0_u64;
      let mut got = 0_u64;
      let mut slot = 0_usize;
      let mut done_li = [false; CH_CNT];
      let mut fut_li: Vec<Option<RecvFut<'_>>> = rx_li
        .iter()
        .map(|rx| Some(Box::pin(L::recv(rx)) as RecvFut<'_>))
        .collect();
      while got < total {
        let next = poll_fn(|cx| {
          for off in 0..CH_CNT {
            let idx = (slot + off) % CH_CNT;
            if done_li[idx] {
              continue;
            }
            if let Some(fut) = fut_li[idx].as_mut()
              && let Poll::Ready(val) = fut.as_mut().poll(cx)
            {
              return Poll::Ready(Some((idx, val)));
            }
          }
          Poll::Pending
        })
        .await;
        let Some((idx, val)) = next else { break };
        fut_li[idx] = None;
        match val {
          Some(v) => {
            sum = sum.wrapping_add(v);
            got += 1;
            fut_li[idx] = Some(Box::pin(L::recv(&rx_li[idx])));
          }
          // A channel closes only after its producer finished; later rounds
          // leave its slot out instead of treating the close as a lost item.
          None => done_li[idx] = true,
        }
        slot = (idx + 1) % CH_CNT;
      }
      for handle in handle_li {
        handle.await;
      }
      assert_eq!(got, total, "rt fan-in lost messages");
      assert_eq!(sum, stamped_sum(CH_CNT, share), "rt fan-in checksum drift");
      black_box(sum);
      total
    })
  }
}

/// One fresh capacity-1 channel per round, mirroring a oneshot handoff.
#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
struct OneshotCase<D: Drive, L: RtLib> {
  /// Runtime adapter the scenario runs on.
  rt: D,
  /// Flavour marker.
  _marker: PhantomData<L>,
}

#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
impl<D: Drive, L: RtLib + 'static> SyncCase for OneshotCase<D, L>
where
  L::Tx<u64>: 'static,
  L::Rx<u64>: 'static,
{
  const NAME: &'static str = L::NAME;
  fn run(&mut self, iter: u64) -> u64 {
    self.rt.drive(async move {
      let mut sum = 0_u64;
      for i in 0..iter {
        let (tx, rx) = L::pair::<u64>(1);
        let send = D::spawn(async move {
          L::send(&tx, i).await;
        });
        sum = sum.wrapping_add(L::recv(&rx).await.expect("rt oneshot closed"));
        send.await;
      }
      assert_eq!(sum, stamped_sum(1, iter), "rt oneshot checksum drift");
      black_box(sum);
      iter
    })
  }
}

/// Round-robin `tokio::select!` over four receivers.
///
/// The branch order rotates with the start slot, so a channel that is always
/// ready cannot starve the others. Tokio's `recv` is cancel safe, so the
/// dropped losing branches never consume a message.
#[cfg(feature = "bench-tokio")]
macro_rules! select_rr {
  ($slot:expr, $rx0:ident, $rx1:ident, $rx2:ident, $rx3:ident) => {
    match $slot {
      0 => select! {
        biased;
        Some(v) = $rx0.recv() => Some(v),
        Some(v) = $rx1.recv() => Some(v),
        Some(v) = $rx2.recv() => Some(v),
        Some(v) = $rx3.recv() => Some(v),
        else => None,
      },
      1 => select! {
        biased;
        Some(v) = $rx1.recv() => Some(v),
        Some(v) = $rx2.recv() => Some(v),
        Some(v) = $rx3.recv() => Some(v),
        Some(v) = $rx0.recv() => Some(v),
        else => None,
      },
      2 => select! {
        biased;
        Some(v) = $rx2.recv() => Some(v),
        Some(v) = $rx3.recv() => Some(v),
        Some(v) = $rx0.recv() => Some(v),
        Some(v) = $rx1.recv() => Some(v),
        else => None,
      },
      _ => select! {
        biased;
        Some(v) = $rx3.recv() => Some(v),
        Some(v) = $rx0.recv() => Some(v),
        Some(v) = $rx1.recv() => Some(v),
        Some(v) = $rx2.recv() => Some(v),
        else => None,
      },
    }
  };
}

/// Four independent `tokio::sync::mpsc` channels merged by `select!`.
#[cfg(feature = "bench-tokio")]
struct TokioFanInCase(TokioCt);

#[cfg(feature = "bench-tokio")]
impl SyncCase for TokioFanInCase {
  const NAME: &'static str = "tokio";
  fn run(&mut self, iter: u64) -> u64 {
    self.0.drive(async move {
      let (tx0, mut rx0) = tokio_channel::<u64>(BOUND);
      let (tx1, mut rx1) = tokio_channel::<u64>(BOUND);
      let (tx2, mut rx2) = tokio_channel::<u64>(BOUND);
      let (tx3, mut rx3) = tokio_channel::<u64>(BOUND);
      let tx_li = [tx0, tx1, tx2, tx3];
      let share = (iter / CH_CNT as u64).max(1);
      let total = share * CH_CNT as u64;
      let mut handle_li = Vec::with_capacity(CH_CNT);
      for (worker, tx) in tx_li.into_iter().enumerate() {
        handle_li.push(TokioCt::spawn(async move {
          for i in 0..share {
            tx.send(stamp(worker, i)).await.unwrap();
          }
        }));
      }
      let mut sum = 0_u64;
      let mut got = 0_u64;
      let mut slot = 0_usize;
      while got < total {
        let Some(v) = select_rr!(slot, rx0, rx1, rx2, rx3) else {
          break;
        };
        sum = sum.wrapping_add(v);
        got += 1;
        slot = (slot + 1) % CH_CNT;
      }
      for handle in handle_li {
        handle.await;
      }
      assert_eq!(got, total, "rt fan-in lost messages");
      assert_eq!(sum, stamped_sum(CH_CNT, share), "rt fan-in checksum drift");
      black_box(sum);
      total
    })
  }
}

/// `tokio::sync::oneshot` round trip on the current-thread runtime.
#[cfg(feature = "bench-tokio")]
struct TokioOneshotCase(TokioCt);

#[cfg(feature = "bench-tokio")]
impl SyncCase for TokioOneshotCase {
  const NAME: &'static str = "tokio";
  fn run(&mut self, iter: u64) -> u64 {
    self.0.drive(async move {
      let mut sum = 0_u64;
      for i in 0..iter {
        let (tx, rx) = tokio_oneshot::channel::<u64>();
        let send = TokioCt::spawn(async move {
          tx.send(i).unwrap();
        });
        sum = sum.wrapping_add(rx.await.unwrap());
        send.await;
      }
      assert_eq!(sum, stamped_sum(1, iter), "rt oneshot checksum drift");
      black_box(sum);
      iter
    })
  }
}

/// Emits one round-robin selector case over four async mpsc rings.
macro_rules! sel_case {
  ($(#[$attr:meta])* $ty:ident, $mk:expr, $closed:literal, $drift:literal) => {
    $(#[$attr])*
    #[cfg(feature = "bench-hiochan")]
    struct $ty(HioCore);

    #[cfg(feature = "bench-hiochan")]
    impl SyncCase for $ty {
      const NAME: &'static str = "hio-chan";
      fn run(&mut self, iter: u64) -> u64 {
        self.0.drive(async move {
          let mut tx_li = Vec::with_capacity(CH_CNT);
          let mut rx_li = Vec::with_capacity(CH_CNT);
          for _ in 0..CH_CNT {
            let (tx, rx) = hio_mpsc::bounded_async::<u64>(BOUND);
            tx_li.push(tx);
            rx_li.push(rx);
          }
          let mut sel = $mk;
          for (idx, rx) in rx_li.iter().enumerate() {
            assert_eq!(sel.add(rx), idx, "rt select slot order");
          }
          let share = (iter / CH_CNT as u64).max(1);
          let total = share * CH_CNT as u64;
          let mut handle_li = Vec::with_capacity(CH_CNT);
          for (worker, tx) in tx_li.into_iter().enumerate() {
            handle_li.push(HioCore::spawn(async move {
              for i in 0..share {
                tx.send(stamp(worker, i)).await.unwrap();
              }
            }));
          }
          let mut sum = 0_u64;
          for _ in 0..total {
            let tok = sel.select_async().await.expect($closed);
            let slot = tok.slot_idx();
            sum = sum.wrapping_add(tok.recv(&rx_li[slot]));
          }
          for handle in handle_li {
            handle.await;
          }
          assert_eq!(sum, stamped_sum(CH_CNT, share), $drift);
          black_box(sum);
          total
        })
      }
    }
  };
}

sel_case!(
  /// `hio_chan` heterogeneous round-robin selector over four async mpsc rings.
  ///
  /// This is the [`Select`] baseline: it stores one operation-table pointer per
  /// slot, so every probe crosses an indirect call. [`HioTypedSelectCase`] runs
  /// the identical topology on the monomorphic [`TypedSelect`] so the report
  /// shows the cost the table removes.
  HioSelectCase,
  Select::new(SelectMode::Rr),
  "rt select closed",
  "rt select checksum drift"
);

sel_case!(
  /// `hio_chan` monomorphic round-robin selector over four async mpsc rings.
  ///
  /// Same load protocol, capacity and fairness as `chan/rt_select4_rr`; only the
  /// selector type differs. The scene has no rival library row, so the report
  /// lists it in the detail tables but leaves it out of the speedup summary,
  /// which only pairs a hio row with a rival row.
  HioTypedSelectCase,
  TypedSelect::new(),
  "rt typed select closed",
  "rt typed select checksum drift"
);

/// `hio_chan` weighted multiplex with four asynchronous producer rings.
#[cfg(feature = "bench-hiochan")]
struct HioMultiplexCase(HioCore);

#[cfg(feature = "bench-hiochan")]
impl SyncCase for HioMultiplexCase {
  const NAME: &'static str = "hio-chan";
  fn run(&mut self, iter: u64) -> u64 {
    self.0.drive(async move {
      let mut mux = HioMultiplex::<hio_mpsc::Ring<u64>>::new();
      let mut tx_li = Vec::with_capacity(CH_CNT);
      for _ in 0..CH_CNT {
        tx_li.push(mux.bounded_tx(BOUND));
      }
      let share = (iter / CH_CNT as u64).max(1);
      let total = share * CH_CNT as u64;
      let mut handle_li = Vec::with_capacity(CH_CNT);
      for (worker, tx) in tx_li.into_iter().enumerate() {
        handle_li.push(HioCore::spawn(async move {
          for i in 0..share {
            let mut item = stamp(worker, i);
            // The multiplex producer half is the blocking endpoint; a full
            // ring yields instead of parking the single-threaded executor.
            loop {
              match tx.try_send(item) {
                Ok(()) => break,
                Err(TrySendErr::Full(back)) => {
                  item = back;
                  hio_exec::yield_now().await;
                }
                Err(TrySendErr::Closed(_)) => return,
              }
            }
          }
        }));
      }
      let mut sum = 0_u64;
      for _ in 0..total {
        sum = sum.wrapping_add(mux.recv_async().await.expect("rt multiplex closed"));
      }
      for handle in handle_li {
        handle.await;
      }
      assert_eq!(
        sum,
        stamped_sum(CH_CNT, share),
        "rt multiplex checksum drift"
      );
      black_box(sum);
      total
    })
  }
}

/// `hio_chan` oneshot round trip on the `hio_exec` scheduler.
#[cfg(feature = "bench-hiochan")]
struct HioOneshotCase(HioCore);

#[cfg(feature = "bench-hiochan")]
impl SyncCase for HioOneshotCase {
  const NAME: &'static str = "hio-chan";
  fn run(&mut self, iter: u64) -> u64 {
    self.0.drive(async move {
      let mut sum = 0_u64;
      for i in 0..iter {
        let (tx, rx) = hio_oneshot::channel();
        let send = HioCore::spawn(async move {
          tx.send(i).unwrap();
        });
        sum = sum.wrapping_add(rx.await.unwrap());
        send.await;
      }
      assert_eq!(sum, stamped_sum(1, iter), "rt oneshot checksum drift");
      black_box(sum);
      iter
    })
  }
}

/// Registers the spsc and mpsc scenes of one flavour on one runtime.
#[cfg(feature = "bench-tokio")]
fn reg_pair<D, L>(reg: &mut Registry, mk: &impl Fn() -> D, meta: RowMeta)
where
  D: Drive + 'static,
  L: RtLib + RtLibMp + 'static,
  L::Tx<u64>: 'static,
  L::Rx<u64>: 'static,
{
  reg.set_meta(meta);
  reg.sync(SCENE_SPSC, Work::Msg, unit_li(BOUND as u64, 1, 1), || {
    SpscCase::<D, L> {
      rt: mk(),
      _marker: PhantomData,
    }
  });
  reg.sync(
    SCENE_MPSC,
    Work::Msg,
    unit_li(BOUND as u64, CH_CNT as u64, 1),
    || MpscCase::<D, L, CH_CNT> {
      rt: mk(),
      _marker: PhantomData,
    },
  );
}

/// Registers the park-dense spsc and mpsc scenes of one flavour.
///
/// Both run at [`PARK_BOUND`], so a full or empty ring parks the waiting edge
/// on every message. Rival libraries with a bounded async pair therefore sit
/// on the same rows as the hio asymmetric endpoints.
#[cfg(feature = "bench-tokio")]
fn reg_park<D, L>(reg: &mut Registry, mk: &impl Fn() -> D, meta: RowMeta)
where
  D: Drive + 'static,
  L: RtLib + RtLibMp + 'static,
  L::Tx<u64>: 'static,
  L::Rx<u64>: 'static,
{
  reg.set_meta(meta);
  reg.sync(
    SCENE_SPSC_PARK,
    Work::Msg,
    unit_li(PARK_BOUND as u64, 1, 1),
    || SpscCase::<D, L, PARK_BOUND> {
      rt: mk(),
      _marker: PhantomData,
    },
  );
  reg.sync(
    SCENE_MPSC_PARK,
    Work::Msg,
    unit_li(PARK_BOUND as u64, CH_CNT as u64, 1),
    || MpscCase::<D, L, CH_CNT, PARK_BOUND> {
      rt: mk(),
      _marker: PhantomData,
    },
  );
}

/// Registers the full six-scene matrix of a flavour with polled fan-in.
#[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
fn reg_full<D, L>(reg: &mut Registry, mk: &impl Fn() -> D, meta: RowMeta)
where
  D: Drive + 'static,
  L: RtLib + RtLibMp + RtLibMc + 'static,
  L::Tx<u64>: 'static,
  L::Rx<u64>: 'static,
{
  reg_pair::<D, L>(reg, mk, meta);
  reg.sync(
    SCENE_MPMC,
    Work::Msg,
    unit_li(BOUND as u64, CH_CNT as u64, CH_CNT as u64),
    || MpmcCase::<D, L, CH_CNT, CH_CNT> {
      rt: mk(),
      _marker: PhantomData,
    },
  );
  reg.sync(
    SCENE_SELECT,
    Work::Msg,
    unit_li(BOUND as u64, CH_CNT as u64, 1),
    || FanInCase::<D, L> {
      rt: mk(),
      _marker: PhantomData,
    },
  );
  reg.sync(
    SCENE_MULTIPLEX,
    Work::Msg,
    unit_li(BOUND as u64, CH_CNT as u64, 1),
    || FanInCase::<D, L> {
      rt: mk(),
      _marker: PhantomData,
    },
  );
  reg.sync(
    SCENE_ONESHOT,
    Work::Msg,
    unit_li(1, 1, 1),
    || OneshotCase::<D, L> {
      rt: mk(),
      _marker: PhantomData,
    },
  );
}

/// Registers the `rt` matrix: `hio` on its own scheduler plus every competitor
/// the enabled features provide.
pub(crate) fn reg(reg: &mut Registry) {
  #[cfg(feature = "bench-hiochan")]
  {
    reg.set_meta(META_HIO_CHAN);
    reg.sync(SCENE_SPSC, Work::Msg, unit_li(BOUND as u64, 1, 1), || {
      SpscCase::<HioCore, HioSpsc> {
        rt: HioCore::new(),
        _marker: PhantomData,
      }
    });
    reg.sync(
      SCENE_MPSC,
      Work::Msg,
      unit_li(BOUND as u64, CH_CNT as u64, 1),
      || MpscCase::<HioCore, HioMpsc, CH_CNT> {
        rt: HioCore::new(),
        _marker: PhantomData,
      },
    );
    // Throughput twins at capacity 100 forced onto the symmetric SC protocol.
    // The plain rows let `async_sc_bounded` pick the asymmetric protocol, so a
    // pair of `b100` / `b100_sc` rows prices the protocol choice at both ends
    // of the capacity rule.
    reg.sync(
      SCENE_SPSC_SC,
      Work::Msg,
      unit_li(BOUND as u64, 1, 1),
      || SpscCase::<HioCore, HioSpscSc> {
        rt: HioCore::new(),
        _marker: PhantomData,
      },
    );
    reg.sync(
      SCENE_MPSC_SC,
      Work::Msg,
      unit_li(BOUND as u64, CH_CNT as u64, 1),
      || MpscCase::<HioCore, HioMpscSc, CH_CNT> {
        rt: HioCore::new(),
        _marker: PhantomData,
      },
    );
    // Park-dense rows at capacity 1, where every message parks the waiting
    // edge. `bounded_async` already selects the symmetric SC protocol at this
    // bound, so the `_asym` twins force the asymmetric wake pair via
    // `build_sc(_, false, false)` and the report compares the two directly.
    reg.sync(
      SCENE_SPSC_PARK,
      Work::Msg,
      unit_li(PARK_BOUND as u64, 1, 1),
      || SpscCase::<HioCore, HioSpsc, PARK_BOUND> {
        rt: HioCore::new(),
        _marker: PhantomData,
      },
    );
    reg.sync(
      SCENE_MPSC_PARK,
      Work::Msg,
      unit_li(PARK_BOUND as u64, CH_CNT as u64, 1),
      || MpscCase::<HioCore, HioMpsc, CH_CNT, PARK_BOUND> {
        rt: HioCore::new(),
        _marker: PhantomData,
      },
    );
    reg.sync(
      SCENE_SPSC_PARK_ASYM,
      Work::Msg,
      unit_li(PARK_BOUND as u64, 1, 1),
      || SpscCase::<HioCore, HioSpscAsym, PARK_BOUND> {
        rt: HioCore::new(),
        _marker: PhantomData,
      },
    );
    reg.sync(
      SCENE_MPSC_PARK_ASYM,
      Work::Msg,
      unit_li(PARK_BOUND as u64, CH_CNT as u64, 1),
      || MpscCase::<HioCore, HioMpscAsym, CH_CNT, PARK_BOUND> {
        rt: HioCore::new(),
        _marker: PhantomData,
      },
    );
    reg.sync(
      SCENE_MPMC,
      Work::Msg,
      unit_li(BOUND as u64, CH_CNT as u64, CH_CNT as u64),
      || MpmcCase::<HioCore, HioMpmc, CH_CNT, CH_CNT> {
        rt: HioCore::new(),
        _marker: PhantomData,
      },
    );
    reg.sync(
      SCENE_SELECT,
      Work::Msg,
      unit_li(BOUND as u64, CH_CNT as u64, 1),
      || HioSelectCase(HioCore::new()),
    );
    // Same load protocol as `SCENE_SELECT`, only the selector type differs.
    // No rival library offers a monomorphic selector, so the row has no
    // competitor to compare against and the report leaves it out of the
    // speedup summary instead of inventing a peer.
    reg.sync(
      SCENE_SELECT_TYPED,
      Work::Msg,
      unit_li(BOUND as u64, CH_CNT as u64, 1),
      || HioTypedSelectCase(HioCore::new()),
    );
    // Local endpoints are `!Send`, so these rows only exist on the hio driver,
    // which spawns on the same thread. Their protocol is identical to the
    // default scenes, which makes each pair a same-load comparison; neither
    // has a rival row, so both stay out of the speedup summary as well.
    reg.sync(
      SCENE_SPSC_LOCAL,
      Work::Msg,
      unit_li(BOUND as u64, 1, 1),
      || SpscCase::<HioCore, HioSpscLocal> {
        rt: HioCore::new(),
        _marker: PhantomData,
      },
    );
    reg.sync(
      SCENE_MPSC_LOCAL,
      Work::Msg,
      unit_li(BOUND as u64, CH_CNT as u64, 1),
      || MpscCase::<HioCore, HioMpscLocal, CH_CNT> {
        rt: HioCore::new(),
        _marker: PhantomData,
      },
    );
    reg.sync(
      SCENE_MULTIPLEX,
      Work::Msg,
      unit_li(BOUND as u64, CH_CNT as u64, 1),
      || HioMultiplexCase(HioCore::new()),
    );
    reg.sync(SCENE_ONESHOT, Work::Msg, unit_li(1, 1, 1), || {
      HioOneshotCase(HioCore::new())
    });
  }
  #[cfg(feature = "bench-tokio")]
  {
    reg_pair::<TokioCt, TokioChan>(reg, &TokioCt::real, META_TOKIO_CHAN);
    // `tokio::sync::mpsc` supports capacity 1, so it also covers the
    // park-dense rows on the same bounded pair adapter.
    reg_park::<TokioCt, TokioChan>(reg, &TokioCt::real, META_TOKIO_CHAN);
    // The tokio mpsc has no multiplex primitive either, so both fan-in scenes
    // merge four independent channels with one fair `select!`.
    reg.sync(
      SCENE_SELECT,
      Work::Msg,
      unit_li(BOUND as u64, CH_CNT as u64, 1),
      || TokioFanInCase(TokioCt::real()),
    );
    reg.sync(
      SCENE_MULTIPLEX,
      Work::Msg,
      unit_li(BOUND as u64, CH_CNT as u64, 1),
      || TokioFanInCase(TokioCt::real()),
    );
    reg.sync(SCENE_ONESHOT, Work::Msg, unit_li(1, 1, 1), || {
      TokioOneshotCase(TokioCt::real())
    });
    // The tokio mpsc receiver is unique, so the multi-consumer scene has no
    // faithful tokio implementation and is reported as not applicable.
    reg.set_meta(META_TOKIO_CHAN);
    reg.skip(
      SCENE_MPMC,
      "tokio",
      Work::Msg,
      unit_li(BOUND as u64, CH_CNT as u64, CH_CNT as u64),
      "tokio mpsc receiver is not cloneable",
    );
  }
  #[cfg(all(feature = "bench-chan", feature = "bench-tokio"))]
  {
    // Neither library has a native 4-way async select, multiplex or oneshot,
    // so the meta feature records the fair polled emulation.
    reg_full::<TokioCt, AsyncChannelChan>(reg, &TokioCt::real, META_ASYNC_CHANNEL_RT);
    reg_park::<TokioCt, AsyncChannelChan>(reg, &TokioCt::real, META_ASYNC_CHANNEL_RT);
    reg_full::<TokioCt, KanalChan>(reg, &TokioCt::real, META_KANAL_RT);
    reg_park::<TokioCt, KanalChan>(reg, &TokioCt::real, META_KANAL_RT);
    // `crossfire` has a native spsc and mpsc async endpoint but no multi
    // consumer or select combinator in this matrix, so only the two pair
    // scenes are registered.
    reg.set_meta(META_CROSSFIRE_CHAN);
    reg.sync(SCENE_SPSC, Work::Msg, unit_li(BOUND as u64, 1, 1), || {
      SpscCase::<TokioCt, CfSpscChan> {
        rt: TokioCt::real(),
        _marker: PhantomData,
      }
    });
    reg.sync(
      SCENE_MPSC,
      Work::Msg,
      unit_li(BOUND as u64, CH_CNT as u64, 1),
      || MpscCase::<TokioCt, CfMpscChan, CH_CNT> {
        rt: TokioCt::real(),
        _marker: PhantomData,
      },
    );
    // `crossfire` has separate spsc / mpsc flavours, so the two park rows
    // reuse them directly instead of the shared `reg_park` helper.
    reg.sync(
      SCENE_SPSC_PARK,
      Work::Msg,
      unit_li(PARK_BOUND as u64, 1, 1),
      || SpscCase::<TokioCt, CfSpscChan, PARK_BOUND> {
        rt: TokioCt::real(),
        _marker: PhantomData,
      },
    );
    reg.sync(
      SCENE_MPSC_PARK,
      Work::Msg,
      unit_li(PARK_BOUND as u64, CH_CNT as u64, 1),
      || MpscCase::<TokioCt, CfMpscChan, CH_CNT, PARK_BOUND> {
        rt: TokioCt::real(),
        _marker: PhantomData,
      },
    );
  }
  reg.set_meta(RowMeta::default());
}
