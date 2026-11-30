//! Runtime end-to-end channel comparison against `crossfire-rs` (issue 097).
//!
//! Four groups compare the `hio` runtime specialisation with the `tokio` +
//! `crossfire` pairing, keeping `hio` + `crossfire` as the control that splits the
//! runtime gain from the channel gain:
//!
//! 1. cross-core asynchronous handoff over bounded, unbounded, oneshot, select
//!    and multiplex channels;
//! 2. a blocking producer feeding a pinned event loop and the reverse, with wake
//!    tail latency and the `null::CloseHandle` shutdown wake as the control;
//! 3. same-core asynchronous handoff plus the `try_send_batch`/`try_recv_batch`
//!    peak and the single-core `hio::sync` primitives;
//! 4. resident memory of ten thousand idle MPMC channels and the resident share
//!    reclaimed after a million-message unbounded flood.
//!
//! Every measurement becomes one record of the JSON document printed on stdout.
//! The two idle-channel resident rows each run in a fresh subprocess, so the
//! allocator free lists of the first measurement cannot shrink the second one.

#![expect(
  clippy::disallowed_macros,
  reason = "the benchmark harness prints its report to stdout"
)]
#![expect(
  clippy::disallowed_methods,
  reason = "the benchmark spawns real producer/consumer threads, a std job channel and a control subprocess to measure cross-core handoff"
)]
#[cfg(target_os = "linux")]
use std::fs;
use std::{
  env,
  future::{Future, poll_fn},
  hint::{black_box, spin_loop},
  mem,
  pin::pin,
  process::Command,
  rc::Rc,
  string::String,
  sync::{
    Barrier,
    atomic::{AtomicBool, Ordering},
    mpsc,
  },
  task::Poll,
  thread,
  time::{Duration, Instant},
  vec::Vec,
};

use chan::{
  Select, SelectMode, mpmc,
  mpmc::{
    Null, Seg, bounded_async, bounded_async_block, bounded_block_async, null_async,
    unbounded_async, unbounded_block,
  },
  mpsc::{Ring as ChanRing, bounded_block as chan_bounded_block},
  oneshot::channel,
};
use crossfire::{
  MAsyncRx as CfMAsyncRx, MAsyncTx as CfMAsyncTx, MTx as CfMTx, Rx as CfRx, mpmc as cf_mpmc,
  mpsc as cf_mpsc, oneshot as cf_oneshot,
  select::{
    Multiplex as CfMultiplex, Mux as CfMuxFlavor, Select as CfSelect, SelectMode as CfMode,
  },
};
use hio::{
  Runtime, RuntimeBuilder, chan, spawn_local,
  sync::{Mutex as SyncMutex, Notify, Semaphore},
};
use hio_exec::CoreContext;
use tokio::{
  runtime::Builder as TokioBuilder,
  task::{LocalSet, spawn_local as tokio_spawn_local},
};

/// Messages one cross-core scene moves by default.
const ITEM_DEFAULT: u64 = 200_000;
/// Capacity of the bounded scenes.
const BOUND: usize = 100;
/// Capacity of the bounded-1 scene.
const BOUND_ONE: usize = 1;
/// Channels of the select and multiplex scenes.
const CH_CNT: usize = 4;
/// Channels of the idle-resident scene.
const IDLE_CHAN: usize = 10_000;
/// Capacity of one idle channel.
const IDLE_CAP: usize = 32;
/// Messages of the unbounded flood.
const FLOOD: u64 = 1_000_000;
/// Batch size of the batch peak scene.
const BATCH: usize = 512;
/// Batches one batch-peak measurement sends.
const BATCH_CNT: u64 = 1024;
/// CPU of the producer core in the pinned two-thread scenes.
const CPU_A: u16 = 0;
/// CPU of the consumer core in the pinned two-thread scenes.
const CPU_B: u16 = 1;
/// Argument that makes the binary run one resident measurement and exit.
const RESIDENT_ARG: &str = "--resident-target=";

/// Asynchronous channel flavour used by one comparison arm.
trait Chan {
  /// Sender half.
  type Tx;
  /// Receiver half.
  type Rx;

  /// Builds one endpoint pair at `cap`.
  fn pair(cap: usize) -> (Self::Tx, Self::Rx);
  /// Enqueues one item, waiting for capacity when needed.
  fn send(tx: &Self::Tx, val: u64) -> impl Future<Output = ()> + Send;
  /// Dequeues one item, waiting until it arrives.
  fn recv(rx: &Self::Rx) -> impl Future<Output = u64> + Send;
}

/// One-shot flavour used by the request/response scene.
trait OneShot {
  /// Sender half.
  type Tx;
  /// Receiver half.
  type Rx;

  /// Builds one pair.
  fn pair() -> (Self::Tx, Self::Rx);
  /// Publishes one value.
  fn send(tx: Self::Tx, val: u64);
  /// Waits for the value.
  async fn recv(rx: Self::Rx) -> u64;
}

/// Blocking select flavour over a fixed set of receivers.
trait SelectLib {
  /// Sender half.
  type Tx: Send + 'static;
  /// Receiver half.
  type Rx;

  /// Builds one endpoint pair at `cap`.
  fn pair(cap: usize) -> (Self::Tx, Self::Rx);
  /// Enqueues one item from a producer thread.
  fn send(tx: &Self::Tx, val: u64);
  /// Drains `total` items through the selector.
  fn drain(rx_li: &[Self::Rx], total: u64) -> u64;
}

/// Blocking multiplex flavour over a fixed channel count.
trait MuxLib {
  /// Sender half.
  type Tx: Send + 'static;
  /// Multiplexer owning every receiver.
  type Mux;

  /// Builds the multiplexer and one sender per channel.
  fn build(ch_cnt: usize, cap: usize) -> (Vec<Self::Tx>, Self::Mux);
  /// Enqueues one item from a producer thread.
  fn send(tx: &Self::Tx, val: u64);
  /// Drains `total` items through the multiplexer.
  fn drain(mux: &mut Self::Mux, total: u64) -> u64;
}

/// Sends one item through the bounded `hio` channel.
async fn hio_bounded_send(tx: &chan::MAsyncTx<mpmc::Ring<u64>>, val: u64) {
  tx.send(val).await.expect("hio bounded send");
}

/// Receives one item from the bounded `hio` channel.
async fn hio_bounded_recv(rx: &chan::MAsyncRx<mpmc::Ring<u64>>) -> u64 {
  rx.recv().await.expect("hio bounded recv")
}

/// Sends one item through the unbounded `hio` channel.
async fn hio_unbounded_send(tx: &chan::MAsyncTx<Seg<u64>>, val: u64) {
  tx.send(val).await.expect("hio unbounded send");
}

/// Receives one item from the unbounded `hio` channel.
async fn hio_unbounded_recv(rx: &chan::MAsyncRx<Seg<u64>>) -> u64 {
  rx.recv().await.expect("hio unbounded recv")
}

/// Sends one item through the bounded `crossfire` channel.
async fn cf_bounded_send(tx: &CfMAsyncTx<cf_mpmc::Array<u64>>, val: u64) {
  tx.send(val).await.expect("crossfire bounded send");
}

/// Receives one item from the bounded `crossfire` channel.
async fn cf_bounded_recv(rx: &CfMAsyncRx<cf_mpmc::Array<u64>>) -> u64 {
  rx.recv().await.expect("crossfire bounded recv")
}

/// Sends one item through the unbounded `crossfire` channel.
async fn cf_unbounded_send(tx: &CfMAsyncTx<cf_mpmc::List<u64>>, val: u64) {
  tx.send(val).await.expect("crossfire unbounded send");
}

/// Receives one item from the unbounded `crossfire` channel.
async fn cf_unbounded_recv(rx: &CfMAsyncRx<cf_mpmc::List<u64>>) -> u64 {
  rx.recv().await.expect("crossfire unbounded recv")
}

/// `hio::chan` bounded MPMC async flavour.
struct HioBounded;

impl Chan for HioBounded {
  type Tx = chan::MAsyncTx<mpmc::Ring<u64>>;
  type Rx = chan::MAsyncRx<mpmc::Ring<u64>>;

  fn pair(cap: usize) -> (Self::Tx, Self::Rx) {
    bounded_async(cap)
  }

  fn send(tx: &Self::Tx, val: u64) -> impl Future<Output = ()> + Send {
    hio_bounded_send(tx, val)
  }

  fn recv(rx: &Self::Rx) -> impl Future<Output = u64> + Send {
    hio_bounded_recv(rx)
  }
}

/// `hio::chan` unbounded MPMC async flavour.
struct HioUnbounded;

impl Chan for HioUnbounded {
  type Tx = chan::MAsyncTx<Seg<u64>>;
  type Rx = chan::MAsyncRx<Seg<u64>>;

  fn pair(_cap: usize) -> (Self::Tx, Self::Rx) {
    unbounded_async()
  }

  fn send(tx: &Self::Tx, val: u64) -> impl Future<Output = ()> + Send {
    hio_unbounded_send(tx, val)
  }

  fn recv(rx: &Self::Rx) -> impl Future<Output = u64> + Send {
    hio_unbounded_recv(rx)
  }
}

/// `crossfire` bounded MPMC async flavour.
struct CfBounded;

impl Chan for CfBounded {
  type Tx = CfMAsyncTx<cf_mpmc::Array<u64>>;
  type Rx = CfMAsyncRx<cf_mpmc::Array<u64>>;

  fn pair(cap: usize) -> (Self::Tx, Self::Rx) {
    cf_mpmc::bounded_async(cap)
  }

  fn send(tx: &Self::Tx, val: u64) -> impl Future<Output = ()> + Send {
    cf_bounded_send(tx, val)
  }

  fn recv(rx: &Self::Rx) -> impl Future<Output = u64> + Send {
    cf_bounded_recv(rx)
  }
}

/// `crossfire` unbounded MPMC async flavour.
struct CfUnbounded;

impl Chan for CfUnbounded {
  type Tx = CfMAsyncTx<cf_mpmc::List<u64>>;
  type Rx = CfMAsyncRx<cf_mpmc::List<u64>>;

  fn pair(_cap: usize) -> (Self::Tx, Self::Rx) {
    cf_mpmc::build::<cf_mpmc::List<u64>, Self::Tx, Self::Rx>(cf_mpmc::List::new())
  }

  fn send(tx: &Self::Tx, val: u64) -> impl Future<Output = ()> + Send {
    cf_unbounded_send(tx, val)
  }

  fn recv(rx: &Self::Rx) -> impl Future<Output = u64> + Send {
    cf_unbounded_recv(rx)
  }
}

/// `hio::chan` one-shot flavour.
struct HioOne;

impl OneShot for HioOne {
  type Tx = chan::OneshotTx<u64>;
  type Rx = chan::OneshotRx<u64>;

  fn pair() -> (Self::Tx, Self::Rx) {
    channel()
  }

  fn send(tx: Self::Tx, val: u64) {
    tx.send(val).expect("hio oneshot send");
  }

  async fn recv(rx: Self::Rx) -> u64 {
    rx.await.expect("hio oneshot recv")
  }
}

/// `crossfire` one-shot flavour.
struct CfOne;

impl OneShot for CfOne {
  type Tx = cf_oneshot::TxOneshot<u64>;
  type Rx = cf_oneshot::RxOneshot<u64>;

  fn pair() -> (Self::Tx, Self::Rx) {
    cf_oneshot::oneshot()
  }

  fn send(tx: Self::Tx, val: u64) {
    tx.send(val);
  }

  async fn recv(rx: Self::Rx) -> u64 {
    rx.await.expect("crossfire oneshot recv")
  }
}

/// `hio::chan` blocking MPSC select flavour.
struct HioSelect;

impl SelectLib for HioSelect {
  type Tx = chan::MTx<ChanRing<u64>>;
  type Rx = chan::Rx<ChanRing<u64>>;

  fn pair(cap: usize) -> (Self::Tx, Self::Rx) {
    chan_bounded_block(cap)
  }

  fn send(tx: &Self::Tx, val: u64) {
    tx.send(val).expect("hio select send");
  }

  fn drain(rx_li: &[Self::Rx], total: u64) -> u64 {
    let mut sel = Select::new(SelectMode::Rr);
    for rx in rx_li {
      sel.add(rx);
    }
    let mut sum = 0_u64;
    let mut got = 0_u64;
    while got < total {
      // The selector only closes once every producer left, and the loop stops
      // at the message total first, so a lost-message bug would surface here.
      let tok = sel.select().expect("hio select");
      let slot = tok.slot_idx();
      sum = sum.wrapping_add(tok.recv(&rx_li[slot]));
      got += 1;
    }
    sum
  }
}

/// `crossfire` blocking MPSC select flavour.
struct CfSelectLib;

impl SelectLib for CfSelectLib {
  type Tx = CfMTx<cf_mpsc::Array<u64>>;
  type Rx = CfRx<cf_mpsc::Array<u64>>;

  fn pair(cap: usize) -> (Self::Tx, Self::Rx) {
    cf_mpsc::bounded_blocking(cap)
  }

  fn send(tx: &Self::Tx, val: u64) {
    tx.send(val).expect("crossfire select send");
  }

  fn drain(rx_li: &[Self::Rx], total: u64) -> u64 {
    let mut sel = CfSelect::new_with(CfMode::RR);
    for rx in rx_li {
      sel.add(rx);
    }
    let mut sum = 0_u64;
    let mut got = 0_u64;
    while got < total {
      let Ok(res) = sel.select() else {
        break;
      };
      for rx in rx_li {
        if res == *rx {
          if let Ok(val) = rx.read_select(res) {
            sum = sum.wrapping_add(val);
            got += 1;
          }
          break;
        }
      }
    }
    sum
  }
}

/// `hio::chan` blocking MPSC multiplex flavour.
struct HioMux;

impl MuxLib for HioMux {
  type Tx = chan::MTx<ChanRing<u64>>;
  type Mux = chan::Multiplex<ChanRing<u64>>;

  fn build(ch_cnt: usize, cap: usize) -> (Vec<Self::Tx>, Self::Mux) {
    let mut mux = Self::Mux::new();
    let mut tx_li = Vec::with_capacity(ch_cnt);
    for _ in 0..ch_cnt {
      tx_li.push(mux.bounded_tx(cap));
    }
    (tx_li, mux)
  }

  fn send(tx: &Self::Tx, val: u64) {
    tx.send(val).expect("hio mux send");
  }

  fn drain(mux: &mut Self::Mux, total: u64) -> u64 {
    let mut sum = 0_u64;
    let mut got = 0_u64;
    while got < total {
      let Ok(val) = mux.recv() else {
        break;
      };
      sum = sum.wrapping_add(val);
      got += 1;
    }
    sum
  }
}

/// `crossfire` blocking MPSC multiplex flavour.
struct CfMux;

impl MuxLib for CfMux {
  type Tx = CfMTx<CfMuxFlavor<cf_mpsc::Array<u64>>>;
  type Mux = CfMultiplex<cf_mpsc::Array<u64>>;

  fn build(ch_cnt: usize, cap: usize) -> (Vec<Self::Tx>, Self::Mux) {
    let mut mux = Self::Mux::new();
    let mut tx_li = Vec::with_capacity(ch_cnt);
    for _ in 0..ch_cnt {
      tx_li.push(mux.bounded_tx(cap));
    }
    (tx_li, mux)
  }

  fn send(tx: &Self::Tx, val: u64) {
    tx.send(val).expect("crossfire mux send");
  }

  fn drain(mux: &mut Self::Mux, total: u64) -> u64 {
    let mut sum = 0_u64;
    let mut got = 0_u64;
    while got < total {
      let Ok(val) = mux.recv() else {
        break;
      };
      sum = sum.wrapping_add(val);
      got += 1;
    }
    sum
  }
}

/// Builds one pinned single-core runtime on the current thread.
fn hio_pinned(cpu: u16) -> Runtime {
  RuntimeBuilder::new()
    .pin_cpu(cpu)
    .build()
    .or_else(|_| Runtime::new())
    .expect("hio runtime")
}

/// Runs one cross-core scene on two pinned `hio` runtimes.
///
/// Both runtimes are built on their pinned threads before the clock starts, and
/// a barrier releases the threads only once both are ready, so runtime creation
/// and thread spawn stay outside the measured span exactly as they do in
/// [`cross_core_tokio`].
fn cross_core_hio<C: Chan>(cap: usize, item_cnt: u64) -> (Duration, u64)
where
  C::Tx: Send + 'static,
  C::Rx: Send + 'static,
{
  let (tx, rx) = C::pair(cap);
  let gate = Barrier::new(3);
  thread::scope(|scope| {
    let prod_gate = &gate;
    let prod = scope.spawn(move || {
      let rt = hio_pinned(CPU_A);
      prod_gate.wait();
      rt.block_on(async move {
        for idx in 0..item_cnt {
          C::send(&tx, idx).await;
        }
      });
    });
    let cons_gate = &gate;
    let cons = scope.spawn(move || {
      let rt = hio_pinned(CPU_B);
      cons_gate.wait();
      rt.block_on(async move {
        let mut sum = 0_u64;
        for _ in 0..item_cnt {
          sum = sum.wrapping_add(C::recv(&rx).await);
        }
        sum
      })
    });
    gate.wait();
    let start = Instant::now();
    prod.join().expect("hio producer");
    let sum = cons.join().expect("hio consumer");
    (start.elapsed(), sum)
  })
}

/// Runs one cross-core scene on the multi-threaded `tokio` runtime.
fn cross_core_tokio<C: Chan>(cap: usize, item_cnt: u64) -> (Duration, u64)
where
  C::Tx: Send + Sync + 'static,
  C::Rx: Send + Sync + 'static,
{
  let (tx, rx) = C::pair(cap);
  let rt = TokioBuilder::new_multi_thread()
    .worker_threads(2)
    .build()
    .expect("tokio runtime");
  let start = Instant::now();
  let sum = rt.block_on(async move {
    let prod = tokio::spawn(async move {
      for idx in 0..item_cnt {
        C::send(&tx, idx).await;
      }
    });
    let mut sum = 0_u64;
    for _ in 0..item_cnt {
      sum = sum.wrapping_add(C::recv(&rx).await);
    }
    prod.await.expect("tokio producer");
    sum
  });
  (start.elapsed(), sum)
}

/// Runs one same-core scene on a single-thread `hio` runtime.
fn same_core_hio<C: Chan>(cap: usize, item_cnt: u64) -> (Duration, u64)
where
  C::Tx: 'static,
  C::Rx: 'static,
{
  let rt = Runtime::new().expect("hio runtime");
  let start = Instant::now();
  let sum = rt.block_on(async move {
    let (tx, rx) = C::pair(cap);
    let prod = spawn_local(async move {
      for idx in 0..item_cnt {
        C::send(&tx, idx).await;
      }
    });
    let mut sum = 0_u64;
    for _ in 0..item_cnt {
      sum = sum.wrapping_add(C::recv(&rx).await);
    }
    prod.await.expect("hio producer");
    sum
  });
  (start.elapsed(), sum)
}

/// Runs one same-core scene on a current-thread `tokio` runtime.
///
/// `spawn_local` inside a `LocalSet` replaces the `tokio::join!` macro, so the
/// dependency needs only the `rt` feature.
fn same_core_tokio<C: Chan>(cap: usize, item_cnt: u64) -> (Duration, u64)
where
  C::Tx: 'static,
  C::Rx: 'static,
{
  let rt = TokioBuilder::new_current_thread()
    .build()
    .expect("tokio current-thread runtime");
  let start = Instant::now();
  let sum = rt.block_on(async move {
    let local = LocalSet::new();
    local
      .run_until(async move {
        let (tx, rx) = C::pair(cap);
        let prod = tokio_spawn_local(async move {
          for idx in 0..item_cnt {
            C::send(&tx, idx).await;
          }
        });
        let mut sum = 0_u64;
        for _ in 0..item_cnt {
          sum = sum.wrapping_add(C::recv(&rx).await);
        }
        prod.await.expect("tokio producer");
        sum
      })
      .await
  });
  (start.elapsed(), sum)
}

/// Runs the sequential one-shot scene on a single-core `hio` runtime.
fn oneshot_hio<O: OneShot>(item_cnt: u64) -> (Duration, u64)
where
  O::Tx: 'static,
  O::Rx: 'static,
{
  let rt = Runtime::new().expect("hio runtime");
  let start = Instant::now();
  let sum = rt.block_on(async move {
    let mut sum = 0_u64;
    for _ in 0..item_cnt {
      let (tx, rx) = O::pair();
      O::send(tx, 1);
      sum = sum.wrapping_add(O::recv(rx).await);
    }
    sum
  });
  (start.elapsed(), sum)
}

/// Runs the sequential one-shot scene on a current-thread `tokio` runtime.
fn oneshot_tokio<O: OneShot>(item_cnt: u64) -> (Duration, u64)
where
  O::Tx: 'static,
  O::Rx: 'static,
{
  let rt = TokioBuilder::new_current_thread()
    .build()
    .expect("tokio current-thread runtime");
  let start = Instant::now();
  let sum = rt.block_on(async move {
    let mut sum = 0_u64;
    for _ in 0..item_cnt {
      let (tx, rx) = O::pair();
      O::send(tx, 1);
      sum = sum.wrapping_add(O::recv(rx).await);
    }
    sum
  });
  (start.elapsed(), sum)
}

/// Runs one select scene with blocking producers and one draining thread.
fn select_case<L: SelectLib + 'static>(item_cnt: u64) -> (Duration, u64) {
  let share = (item_cnt / CH_CNT as u64).max(1);
  let total = share * CH_CNT as u64;
  let mut tx_li = Vec::with_capacity(CH_CNT);
  let mut rx_li = Vec::with_capacity(CH_CNT);
  for _ in 0..CH_CNT {
    let (tx, rx) = L::pair(BOUND);
    tx_li.push(tx);
    rx_li.push(rx);
  }
  let start = Instant::now();
  let handle_li = tx_li
    .into_iter()
    .enumerate()
    .map(|(worker, tx)| {
      thread::spawn(move || {
        for seq in 0..share {
          L::send(&tx, (worker as u64) << 32 | seq);
        }
      })
    })
    .collect::<Vec<_>>();
  let sum = L::drain(&rx_li, total);
  for handle in handle_li {
    handle.join().expect("select producer");
  }
  (start.elapsed(), sum)
}

/// Runs one multiplex scene with blocking producers and one draining thread.
fn mux_case<M: MuxLib + 'static>(item_cnt: u64) -> (Duration, u64) {
  let share = (item_cnt / CH_CNT as u64).max(1);
  let total = share * CH_CNT as u64;
  let (tx_li, mut mux) = M::build(CH_CNT, BOUND);
  let start = Instant::now();
  let handle_li = tx_li
    .into_iter()
    .enumerate()
    .map(|(worker, tx)| {
      thread::spawn(move || {
        for seq in 0..share {
          M::send(&tx, (worker as u64) << 32 | seq);
        }
      })
    })
    .collect::<Vec<_>>();
  let sum = M::drain(&mut mux, total);
  for handle in handle_li {
    handle.join().expect("mux producer");
  }
  (start.elapsed(), sum)
}

/// Current monotonic reading in nanoseconds since `start`.
fn now_ns(start: Instant) -> u64 {
  u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX)
}

/// Runs one blocking-producer-to-async-consumer latency scene on a `hio` loop.
fn mixed_block_to_async_hio(item_cnt: u64) -> (Duration, u64, Vec<u64>) {
  let (tx, rx) = bounded_block_async::<u64>(BOUND);
  let rt = Runtime::new().expect("hio runtime");
  let start = Instant::now();
  let prod = thread::spawn(move || {
    for _ in 0..item_cnt {
      let stamp = now_ns(start);
      tx.send(stamp).expect("latency send");
    }
  });
  let mut lat_ns = Vec::with_capacity(usize::try_from(item_cnt).unwrap_or(0));
  rt.block_on(async {
    for _ in 0..item_cnt {
      let stamp = rx.recv().await.expect("latency recv");
      lat_ns.push(now_ns(start).saturating_sub(stamp));
    }
  });
  prod.join().expect("latency producer");
  let elapsed = start.elapsed();
  let sum = lat_ns.iter().fold(0_u64, |acc, val| acc.wrapping_add(*val));
  (elapsed, sum, lat_ns)
}

/// Runs the blocking-to-async control on a real current-thread `tokio` runtime.
fn mixed_block_to_async_tokio(item_cnt: u64) -> (Duration, u64, Vec<u64>) {
  let (tx, rx) = cf_mpmc::bounded_blocking_async::<u64>(BOUND);
  let rt = TokioBuilder::new_current_thread()
    .build()
    .expect("tokio current-thread runtime");
  let start = Instant::now();
  let prod = thread::spawn(move || {
    for _ in 0..item_cnt {
      let stamp = now_ns(start);
      tx.send(stamp).expect("latency send");
    }
  });
  let mut lat_ns = Vec::with_capacity(usize::try_from(item_cnt).unwrap_or(0));
  rt.block_on(async {
    for _ in 0..item_cnt {
      let stamp = rx.recv().await.expect("latency recv");
      lat_ns.push(now_ns(start).saturating_sub(stamp));
    }
  });
  prod.join().expect("latency producer");
  let elapsed = start.elapsed();
  let sum = lat_ns.iter().fold(0_u64, |acc, val| acc.wrapping_add(*val));
  (elapsed, sum, lat_ns)
}

/// Runs one async-producer-to-blocking-consumer latency scene on a `hio` loop.
fn mixed_async_to_block_hio(item_cnt: u64) -> (Duration, u64, Vec<u64>) {
  let (tx, rx) = bounded_async_block::<u64>(BOUND);
  let rt = Runtime::new().expect("hio runtime");
  let start = Instant::now();
  let cons = thread::spawn(move || {
    let mut lat_ns = Vec::with_capacity(usize::try_from(item_cnt).unwrap_or(0));
    for _ in 0..item_cnt {
      let stamp = rx.recv().expect("latency recv");
      lat_ns.push(now_ns(start).saturating_sub(stamp));
    }
    lat_ns
  });
  rt.block_on(async {
    for _ in 0..item_cnt {
      let stamp = now_ns(start);
      tx.send(stamp).await.expect("latency send");
    }
  });
  let lat_ns = cons.join().expect("latency consumer");
  let elapsed = start.elapsed();
  let sum = lat_ns.iter().fold(0_u64, |acc, val| acc.wrapping_add(*val));
  (elapsed, sum, lat_ns)
}

/// Runs the async-to-blocking control on a real current-thread `tokio` runtime.
fn mixed_async_to_block_tokio(item_cnt: u64) -> (Duration, u64, Vec<u64>) {
  let (tx, rx) = cf_mpmc::bounded_async_blocking::<u64>(BOUND);
  let rt = TokioBuilder::new_current_thread()
    .build()
    .expect("tokio current-thread runtime");
  let start = Instant::now();
  let cons = thread::spawn(move || {
    let mut lat_ns = Vec::with_capacity(usize::try_from(item_cnt).unwrap_or(0));
    for _ in 0..item_cnt {
      let stamp = rx.recv().expect("latency recv");
      lat_ns.push(now_ns(start).saturating_sub(stamp));
    }
    lat_ns
  });
  rt.block_on(async {
    for _ in 0..item_cnt {
      let stamp = now_ns(start);
      tx.send(stamp).await.expect("latency send");
    }
  });
  let lat_ns = cons.join().expect("latency consumer");
  let elapsed = start.elapsed();
  let sum = lat_ns.iter().fold(0_u64, |acc, val| acc.wrapping_add(*val));
  (elapsed, sum, lat_ns)
}

/// Measures the `null::CloseHandle` shutdown wake latency.
///
/// The worker thread is spawned before the loop and already blocked on its job
/// channel, so the measured window contains only the start signal and the
/// close wake, never a `std::thread::spawn`.
#[expect(
  clippy::disallowed_types,
  reason = "the shutdown start signal crosses a thread boundary outside the measured window"
)]
fn null_wake(wake_cnt: u64) -> (Duration, u64, Vec<u64>) {
  let rt = Runtime::new().expect("hio runtime");
  let start = Instant::now();
  let mut lat_ns = Vec::with_capacity(usize::try_from(wake_cnt).unwrap_or(0));
  let go = AtomicBool::new(false);
  thread::scope(|scope| {
    let (job_tx, job_rx) = mpsc::channel::<(chan::CloseHandle<Null>, &AtomicBool)>();
    let worker = scope.spawn(move || {
      while let Ok((handle, go)) = job_rx.recv() {
        // Spin on the start flag: the worker is already running, so no thread
        // creation cost lands in the latency window.
        while !go.load(Ordering::Acquire) {
          spin_loop();
        }
        handle.close();
      }
    });
    rt.block_on(async {
      for _ in 0..wake_cnt {
        let (handle, rx) = null_async();
        job_tx.send((handle, &go)).expect("null job");
        let mut recv_fut = pin!(rx.recv());
        // Register the local waker before the signal, so the close is observed
        // as a remote wake instead of a ready future.
        let _parked = poll_fn(|cx| Poll::Ready(recv_fut.as_mut().poll(cx))).await;
        let fired = Instant::now();
        go.store(true, Ordering::Release);
        let _ = recv_fut.as_mut().await;
        lat_ns.push(u64::try_from(fired.elapsed().as_nanos()).unwrap_or(u64::MAX));
        go.store(false, Ordering::Release);
      }
    });
    drop(job_tx);
    worker.join().expect("close worker");
  });
  let elapsed = start.elapsed();
  let sum = lat_ns.iter().fold(0_u64, |acc, val| acc.wrapping_add(*val));
  (elapsed, sum, lat_ns)
}

/// Measures the `hio::chan` batch peak into and out of one bounded channel.
fn batch_peak(batch_cnt: u64) -> (Duration, u64) {
  let (tx, rx) = bounded_async::<u64>(BATCH);
  let mut out = Vec::with_capacity(BATCH);
  let start = Instant::now();
  let mut total = 0_u64;
  for _ in 0..batch_cnt {
    let sent = tx.try_send_batch(0..u64::try_from(BATCH).unwrap_or(1));
    let got = rx.try_recv_batch(&mut out, BATCH);
    black_box(&out);
    out.clear();
    total += u64::try_from(sent + got).unwrap_or(0);
  }
  (start.elapsed(), total)
}

/// Measures the `crossfire` one-by-one blocking baseline of the batch peak.
fn batch_baseline(batch_cnt: u64) -> (Duration, u64) {
  let (tx, rx) = cf_mpmc::bounded_blocking::<u64>(BATCH);
  let start = Instant::now();
  let mut total = 0_u64;
  for _ in 0..batch_cnt {
    for idx in 0..u64::try_from(BATCH).unwrap_or(1) {
      tx.send(idx).expect("baseline send");
    }
    for _ in 0..BATCH {
      black_box(rx.recv().expect("baseline recv"));
      // One enqueue and one dequeue per message, like the batch record.
      total += 2;
    }
  }
  (start.elapsed(), total)
}

/// Measures the uncontended `hio::sync::Mutex` fast path.
fn sync_mutex_peak(op_cnt: u64) -> (Duration, u64) {
  let mutex = SyncMutex::new(0_u64);
  let start = Instant::now();
  for _ in 0..op_cnt {
    if let Ok(guard) = mutex.try_lock() {
      black_box(*guard);
      drop(guard);
    }
  }
  (start.elapsed(), op_cnt)
}

/// Measures the uncontended `hio::sync::Semaphore` fast path.
fn sync_semaphore_peak(op_cnt: u64) -> (Duration, u64) {
  let sem = Semaphore::new(1);
  let start = Instant::now();
  for _ in 0..op_cnt {
    if let Ok(permit) = sem.try_acquire(1) {
      black_box(permit.cnt());
      drop(permit);
    }
  }
  (start.elapsed(), op_cnt)
}

/// Measures the same-core `hio::sync::Notify` wake path.
fn sync_notify_wake(wake_cnt: u64) -> (Duration, u64) {
  let ctx = CoreContext::new();
  let notify = Rc::new(Notify::new());
  let _guard = ctx.enter();
  let waiter = {
    let notify = Rc::clone(&notify);
    ctx.spawn(async move {
      loop {
        notify.notified().await;
      }
    })
  };
  // Park the waiter before the measured loop.
  black_box(ctx.drive_budget(1).polled);
  let start = Instant::now();
  for _ in 0..wake_cnt {
    notify.notify_one();
    black_box(ctx.drive_budget(1).polled);
  }
  drop(waiter);
  (start.elapsed(), wake_cnt)
}

/// Resident set size of this process in bytes.
#[cfg(target_os = "linux")]
fn rss_byte() -> Option<u64> {
  let text = fs::read_to_string("/proc/self/smaps_rollup").ok()?;
  for line in text.lines() {
    if let Some(rest) = line.strip_prefix("Rss:") {
      let kb = rest.split_whitespace().next()?.parse::<u64>().ok()?;
      return Some(kb * 1024);
    }
  }
  None
}

/// Resident set size of this process in bytes.
#[cfg(not(target_os = "linux"))]
fn rss_byte() -> Option<u64> {
  None
}

/// Per-channel resident bytes of `IDLE_CHAN` idle bounded MPMC pairs.
fn idle_chan_resident<H, F: Fn() -> H>(build: F) -> Option<u64> {
  let before = rss_byte()?;
  let mut held = Vec::with_capacity(IDLE_CHAN);
  for _ in 0..IDLE_CHAN {
    held.push(build());
  }
  let after = rss_byte()?;
  black_box(&held);
  drop(held);
  Some(after.saturating_sub(before) / IDLE_CHAN as u64)
}

/// Per-channel resident bytes of the `hio` idle MPMC channel.
fn idle_chan_hio() -> Option<u64> {
  idle_chan_resident(|| {
    let pair = mpmc::bounded_block::<u64>(IDLE_CAP);
    let endpoint = mem::size_of_val(&pair.0) + mem::size_of_val(&pair.1);
    black_box(endpoint);
    pair
  })
}

/// Per-channel resident bytes of the `crossfire` idle MPMC channel.
fn idle_chan_cf() -> Option<u64> {
  idle_chan_resident(|| {
    let pair = cf_mpmc::bounded_blocking::<u64>(IDLE_CAP);
    let endpoint = mem::size_of_val(&pair.0) + mem::size_of_val(&pair.1);
    black_box(endpoint);
    pair
  })
}

/// Runs one idle-channel measurement in a fresh process and parses its value.
///
/// A fresh address space keeps the allocator free lists of the other arm from
/// shrinking this arm's resident delta.
fn resident_child(target: &str) -> Option<u64> {
  let exe = env::current_exe().ok()?;
  let out = Command::new(exe)
    .arg(format!("{RESIDENT_ARG}{target}"))
    .output()
    .ok()?;
  if !out.status.success() {
    return None;
  }
  let text = String::from_utf8_lossy(&out.stdout);
  let head = "\"measured\":";
  let at = text.find(head)? + head.len();
  let rest = &text[at..];
  let end = rest
    .find(|ch: char| !ch.is_ascii_digit())
    .unwrap_or(rest.len());
  rest[..end].parse::<u64>().ok()
}

/// Pushes one million messages into an unbounded channel, then drops it.
fn flood_reclaim() -> Option<u64> {
  let before = rss_byte()?;
  let (tx, rx) = unbounded_block::<u64>();
  for idx in 0..FLOOD {
    tx.send(idx).expect("flood send");
  }
  let peak = rss_byte()?;
  drop(tx);
  drop(rx);
  thread::sleep(Duration::from_secs(1));
  let after = rss_byte()?;
  let span = peak.saturating_sub(before);
  Some(
    peak
      .saturating_sub(after)
      .saturating_mul(100)
      .checked_div(span)
      .unwrap_or(100),
  )
}

/// Percentile of a sorted latency vector.
fn percentile(sorted: &[u64], numer: usize, denom: usize) -> u64 {
  if sorted.is_empty() {
    return 0;
  }
  let idx = sorted.len().saturating_sub(1) * numer / denom;
  sorted[idx]
}

/// Descriptor passed into [`record`] so row formatting keeps a compact signature.
struct BenchRow<'a> {
  group: &'a str,
  scene: &'a str,
  imp: &'a str,
  item_cnt: u64,
  elapsed: Duration,
  checksum: u64,
  latency: Option<&'a mut [u64]>,
}

/// Formats one throughput or latency record as a JSON object.
fn record(row: BenchRow<'_>) -> String {
  let elapsed_ns = u64::try_from(row.elapsed.as_nanos()).unwrap_or(u64::MAX);
  let throughput = row
    .item_cnt
    .saturating_mul(1_000_000_000)
    .checked_div(elapsed_ns)
    .unwrap_or(0);
  let mut out = format!(
    "{{\"group\":\"{}\",\"scene\":\"{}\",\"impl\":\"{}\",\"items\":{},\"elapsed_ns\":{elapsed_ns},\"throughput\":{throughput},\"checksum\":{}",
    row.group, row.scene, row.imp, row.item_cnt, row.checksum
  );
  if let Some(lat) = row.latency {
    lat.sort_unstable();
    out.push_str(&format!(
      ",\"p50_ns\":{},\"p99_ns\":{},\"p999_ns\":{}",
      percentile(lat, 50, 100),
      percentile(lat, 99, 100),
      percentile(lat, 999, 1000)
    ));
  }
  out.push('}');
  out
}

/// Formats one resident-memory record as a JSON object.
fn record_mem(
  group: &str,
  scene: &str,
  imp: &str,
  item_cnt: u64,
  value: u64,
  note: &str,
) -> String {
  format!(
    "{{\"group\":\"{group}\",\"scene\":\"{scene}\",\"impl\":\"{imp}\",\"items\":{item_cnt},\"measured\":{value},\"note\":\"{note}\"}}"
  )
}

/// Runs one resident arm in this fresh process and prints its record.
fn resident_main(target: &str) {
  let (value, imp) = match target {
    "hio" => (idle_chan_hio(), "hio+chan"),
    _ => (idle_chan_cf(), "crossfire"),
  };
  if let Some(value) = value {
    println!(
      "{}",
      record_mem(
        "resident",
        "idle_mpmc_10k",
        imp,
        IDLE_CHAN as u64,
        value,
        "bytes per channel, fresh process",
      )
    );
  }
}

fn main() {
  let mut item_cnt = ITEM_DEFAULT;
  let mut resident_target = None;
  for arg in env::args().skip(1) {
    if let Some(value) = arg.strip_prefix("--items=")
      && let Ok(parsed) = value.parse::<u64>()
    {
      item_cnt = parsed.max(1);
    }
    if let Some(value) = arg.strip_prefix(RESIDENT_ARG) {
      resident_target = Some(String::from(value));
    }
  }
  if let Some(target) = resident_target {
    resident_main(&target);
    return;
  }

  let mut row_li = Vec::new();

  // Group 1: cross-core asynchronous handoff.
  let (elapsed, sum) = cross_core_hio::<HioBounded>(BOUND_ONE, item_cnt);
  row_li.push(record(BenchRow {
    group: "cross_core",
    scene: "bounded_1",
    imp: "hio+chan",
    item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));
  let (elapsed, sum) = cross_core_tokio::<CfBounded>(BOUND_ONE, item_cnt);
  row_li.push(record(BenchRow {
    group: "cross_core",
    scene: "bounded_1",
    imp: "tokio+crossfire",
    item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));
  let (elapsed, sum) = cross_core_hio::<CfBounded>(BOUND_ONE, item_cnt);
  row_li.push(record(BenchRow {
    group: "cross_core",
    scene: "bounded_1",
    imp: "hio+crossfire",
    item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));

  let (elapsed, sum) = cross_core_hio::<HioBounded>(BOUND, item_cnt);
  row_li.push(record(BenchRow {
    group: "cross_core",
    scene: "bounded_100",
    imp: "hio+chan",
    item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));
  let (elapsed, sum) = cross_core_tokio::<CfBounded>(BOUND, item_cnt);
  row_li.push(record(BenchRow {
    group: "cross_core",
    scene: "bounded_100",
    imp: "tokio+crossfire",
    item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));
  let (elapsed, sum) = cross_core_hio::<CfBounded>(BOUND, item_cnt);
  row_li.push(record(BenchRow {
    group: "cross_core",
    scene: "bounded_100",
    imp: "hio+crossfire",
    item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));

  let (elapsed, sum) = cross_core_hio::<HioUnbounded>(0, item_cnt);
  row_li.push(record(BenchRow {
    group: "cross_core",
    scene: "unbounded",
    imp: "hio+chan",
    item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));
  let (elapsed, sum) = cross_core_tokio::<CfUnbounded>(0, item_cnt);
  row_li.push(record(BenchRow {
    group: "cross_core",
    scene: "unbounded",
    imp: "tokio+crossfire",
    item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));
  let (elapsed, sum) = cross_core_hio::<CfUnbounded>(0, item_cnt);
  row_li.push(record(BenchRow {
    group: "cross_core",
    scene: "unbounded",
    imp: "hio+crossfire",
    item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));

  let one_item_cnt = (item_cnt / 16).max(1);
  let (elapsed, sum) = oneshot_hio::<HioOne>(one_item_cnt);
  row_li.push(record(BenchRow {
    group: "cross_core",
    scene: "oneshot",
    imp: "hio+chan",
    item_cnt: one_item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));
  let (elapsed, sum) = oneshot_tokio::<CfOne>(one_item_cnt);
  row_li.push(record(BenchRow {
    group: "cross_core",
    scene: "oneshot",
    imp: "tokio+crossfire",
    item_cnt: one_item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));
  let (elapsed, sum) = oneshot_hio::<CfOne>(one_item_cnt);
  row_li.push(record(BenchRow {
    group: "cross_core",
    scene: "oneshot",
    imp: "hio+crossfire",
    item_cnt: one_item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));

  let (elapsed, sum) = select_case::<HioSelect>(item_cnt);
  row_li.push(record(BenchRow {
    group: "cross_core",
    scene: "select",
    imp: "hio+chan",
    item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));
  let (elapsed, sum) = select_case::<CfSelectLib>(item_cnt);
  row_li.push(record(BenchRow {
    group: "cross_core",
    scene: "select",
    imp: "thread+crossfire",
    item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));

  let (elapsed, sum) = mux_case::<HioMux>(item_cnt);
  row_li.push(record(BenchRow {
    group: "cross_core",
    scene: "multiplex",
    imp: "hio+chan",
    item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));
  let (elapsed, sum) = mux_case::<CfMux>(item_cnt);
  row_li.push(record(BenchRow {
    group: "cross_core",
    scene: "multiplex",
    imp: "thread+crossfire",
    item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));

  // Group 2: both blocking/async directions plus the shutdown wake.
  let lat_item_cnt = (item_cnt / 4).max(1);
  let (elapsed, sum, mut lat) = mixed_block_to_async_hio(lat_item_cnt);
  row_li.push(record(BenchRow {
    group: "mixed",
    scene: "block_to_async",
    imp: "hio+chan",
    item_cnt: lat_item_cnt,
    elapsed,
    checksum: sum,
    latency: Some(&mut lat),
  }));
  let (elapsed, sum, mut lat) = mixed_block_to_async_tokio(lat_item_cnt);
  row_li.push(record(BenchRow {
    group: "mixed",
    scene: "block_to_async",
    imp: "tokio+crossfire",
    item_cnt: lat_item_cnt,
    elapsed,
    checksum: sum,
    latency: Some(&mut lat),
  }));
  let (elapsed, sum, mut lat) = mixed_async_to_block_hio(lat_item_cnt);
  row_li.push(record(BenchRow {
    group: "mixed",
    scene: "async_to_block",
    imp: "hio+chan",
    item_cnt: lat_item_cnt,
    elapsed,
    checksum: sum,
    latency: Some(&mut lat),
  }));
  let (elapsed, sum, mut lat) = mixed_async_to_block_tokio(lat_item_cnt);
  row_li.push(record(BenchRow {
    group: "mixed",
    scene: "async_to_block",
    imp: "tokio+crossfire",
    item_cnt: lat_item_cnt,
    elapsed,
    checksum: sum,
    latency: Some(&mut lat),
  }));
  let wake_item_cnt = (lat_item_cnt / 16).max(1);
  let (elapsed, sum, mut lat) = null_wake(wake_item_cnt);
  row_li.push(record(BenchRow {
    group: "mixed",
    scene: "null_close_wake",
    imp: "hio+chan",
    item_cnt: wake_item_cnt,
    elapsed,
    checksum: sum,
    latency: Some(&mut lat),
  }));

  // Group 3: same-core handoff, the batch peak and the hio::sync primitives.
  let (elapsed, sum) = same_core_hio::<HioBounded>(BOUND, item_cnt);
  row_li.push(record(BenchRow {
    group: "same_core",
    scene: "bounded_100",
    imp: "hio+chan",
    item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));
  let (elapsed, sum) = same_core_tokio::<CfBounded>(BOUND, item_cnt);
  row_li.push(record(BenchRow {
    group: "same_core",
    scene: "bounded_100",
    imp: "tokio+crossfire",
    item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));
  let batch_item_cnt = BATCH_CNT * u64::try_from(BATCH).unwrap_or(1);
  let (elapsed, sum) = batch_peak(BATCH_CNT);
  row_li.push(record(BenchRow {
    group: "same_core",
    scene: "batch_send_recv",
    imp: "hio+chan",
    item_cnt: batch_item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));
  let (elapsed, sum) = batch_baseline(BATCH_CNT);
  row_li.push(record(BenchRow {
    group: "same_core",
    scene: "batch_send_recv",
    imp: "thread+crossfire",
    item_cnt: batch_item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));
  let (elapsed, sum) = sync_mutex_peak(item_cnt);
  row_li.push(record(BenchRow {
    group: "same_core",
    scene: "sync_mutex",
    imp: "hio+sync",
    item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));
  let (elapsed, sum) = sync_semaphore_peak(item_cnt);
  row_li.push(record(BenchRow {
    group: "same_core",
    scene: "sync_semaphore",
    imp: "hio+sync",
    item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));
  let (elapsed, sum) = sync_notify_wake(item_cnt);
  row_li.push(record(BenchRow {
    group: "same_core",
    scene: "sync_notify",
    imp: "hio+sync",
    item_cnt,
    elapsed,
    checksum: sum,
    latency: None,
  }));

  // Group 4: resident memory and reclaim, each arm in its own process.
  for (target, imp) in [("hio", "hio+chan"), ("cf", "crossfire")] {
    if let Some(value) = resident_child(target) {
      row_li.push(record_mem(
        "resident",
        "idle_mpmc_10k",
        imp,
        IDLE_CHAN as u64,
        value,
        "bytes per channel, fresh process",
      ));
    }
  }
  if let Some(reclaim) = flood_reclaim() {
    row_li.push(record_mem(
      "resident",
      "flood_reclaim",
      "hio+chan",
      FLOOD,
      reclaim,
      "reclaim percent after one second",
    ));
  }

  println!("{{\"ok\":true,\"results\":[{}]}}", row_li.join(","));
}
