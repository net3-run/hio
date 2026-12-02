//! Orthogonal `spsc`/`mpsc`/`mpmc` topology constructors and Rust 2024 unified trait dispatch tests.

use core::{
  future::Future,
  pin::pin,
  task::{Context, Poll, Waker},
};

use hio_chan::{AsyncRxOp, AsyncTxOp, BlockRx, BlockTx, mpmc, mpsc, spsc};

fn block_on_ready<F: Future>(fut: F) -> F::Output {
  let w = Waker::noop();
  let mut cx = Context::from_waker(w);
  let mut p = pin!(fut);
  match p.as_mut().poll(&mut cx) {
    Poll::Ready(v) => v,
    Poll::Pending => panic!("expected immediate readiness"),
  }
}

fn send_recv_block_generic<S: BlockTx<u32>, R: BlockRx<u32>>(tx: &S, rx: &R, v: u32) {
  tx.send(v).expect("generic send");
  assert_eq!(rx.recv().expect("generic recv"), v);
}

fn send_recv_async_generic<S: AsyncTxOp<u32>, R: AsyncRxOp<u32>>(tx: &S, rx: &R, v: u32) {
  block_on_ready(tx.send(v)).expect("generic async send");
  assert_eq!(block_on_ready(rx.recv()).expect("generic async recv"), v);
}

#[test]
fn topology_constructors_and_unified_traits() {
  let (stx, srx) = spsc::bounded_block(4);
  send_recv_block_generic(&stx, &srx, 1);

  let (stx1, srx1) = spsc::one_block();
  send_recv_block_generic(&stx1, &srx1, 2);

  let (stxu, srxu) = spsc::unbounded_block();
  send_recv_block_generic(&stxu, &srxu, 3);

  let (asx, asr) = spsc::bounded_async(4);
  send_recv_async_generic(&asx, &asr, 4);

  let (asx1, asr1) = spsc::one_async();
  send_recv_async_generic(&asx1, &asr1, 5);

  let (asxu, asru) = spsc::unbounded_async();
  send_recv_async_generic(&asxu, &asru, 6);

  let (mtx, mrx) = mpsc::bounded_block(4);
  send_recv_block_generic(&mtx, &mrx, 7);

  let (mtx1, mrx1) = mpsc::one_block();
  send_recv_block_generic(&mtx1, &mrx1, 8);

  let (mtxu, mrxu) = mpsc::unbounded_block();
  send_recv_block_generic(&mtxu, &mrxu, 9);

  let (amx, amr) = mpsc::bounded_async(4);
  send_recv_async_generic(&amx, &amr, 10);

  let (mmtx, mmrx) = mpmc::bounded_block(4);
  send_recv_block_generic(&mmtx, &mmrx, 11);

  let (mmtx1, mmrx1) = mpmc::one_block();
  send_recv_block_generic(&mmtx1, &mmrx1, 12);

  let (mmtxu, mmrxu) = mpmc::unbounded_block();
  send_recv_block_generic(&mmtxu, &mmrxu, 13);

  let (ammx, ammr) = mpmc::bounded_async(4);
  send_recv_async_generic(&ammx, &ammr, 14);

  // Generic `new::<Flavor, Tx, Rx>()` builders.
  type OnePair = (hio_chan::Tx<spsc::One<u32>>, hio_chan::Rx<spsc::One<u32>>);
  let (g_tx, g_rx): OnePair = spsc::new();
  send_recv_block_generic(&g_tx, &g_rx, 15);
}
