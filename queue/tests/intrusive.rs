//! Concurrent Tree Borrows provenance tests for `IntrusiveMpsc`.

#![expect(
  clippy::disallowed_methods,
  reason = "the test drives real producer, consumer and parker threads across cores"
)]
use core::ptr::NonNull;
use std::{sync::Arc, thread};

use hio_queue::{IntrusiveMpsc, MpscNode, PopRes};

#[repr(C)]
struct TestMsg {
  node: MpscNode,
  val: usize,
}

#[test]
fn intrusive_mpsc_concurrent_push_and_drain_batch() {
  let prod_cnt = if cfg!(miri) { 4usize } else { 8usize };
  let per_prod = if cfg!(miri) { 25usize } else { 1_000usize };

  let q = Arc::new(IntrusiveMpsc::new());
  // SAFETY: no concurrent consumer calls yet.
  assert_eq!(unsafe { q.try_pop() }, PopRes::Empty);

  let mut handle_li = Vec::with_capacity(prod_cnt);
  for p in 0..prod_cnt {
    let qp = Arc::clone(&q);
    handle_li.push(thread::spawn(move || {
      let mut sum = 0usize;
      for i in 0..per_prod {
        let val = p * 100_000 + i + 1;
        sum += val;
        let boxed = Box::into_raw(Box::new(TestMsg {
          node: MpscNode::new(),
          val,
        }));
        // SAFETY: `node` is field 0 (`#[repr(C)]`) of heap-pinned `boxed`.
        let node = unsafe { NonNull::new_unchecked(boxed.cast::<MpscNode>()) };
        // SAFETY: `node` stays valid until popped and freed by consumer.
        unsafe { qp.push(node) };
      }
      sum
    }));
  }

  let total = prod_cnt * per_prod;
  let mut rx_cnt = 0usize;
  let mut rx_sum = 0usize;
  while rx_cnt < total {
    // SAFETY: single consumer owns all pop/drain operations on `q`.
    let batch = unsafe {
      q.drain_batch(total - rx_cnt, |node| {
        // SAFETY: `MpscNode` is field 0 of `#[repr(C)] TestMsg` allocated by `Box::into_raw`.
        let msg = Box::from_raw(node.as_ptr().cast::<TestMsg>());
        rx_sum += msg.val;
        rx_cnt += 1;
      })
    };
    if batch == 0 {
      thread::yield_now();
    }
  }

  let expect_sum: usize = handle_li
    .into_iter()
    .map(|h| h.join().expect("join intrusive prod"))
    .sum();
  assert_eq!(rx_sum, expect_sum);

  // Confirm clean empty state once all producers joined.
  // SAFETY: queue drained completely and producers joined.
  assert_eq!(unsafe { q.try_pop() }, PopRes::Empty);
}
