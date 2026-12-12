//! Writer task shared by the client and the server.

use core::mem;
use std::rc::Rc;

use hio_buf::WriteRentExt;
use hio_trait::AsyncWriteRentVec;

use crate::mux::send::Env;

/// Frames coalesced into one vectored write.
const WRITE_BATCH_CNT: usize = 64;
/// Payload bytes coalesced into one vectored write.
const WRITE_BATCH_BYTES: usize = 64 * 1024;

/// Endpoint view of one connection the writer task drives.
pub trait Writer<E>: Env<E> {
  /// Whether the writer must flush the queue, shut the transport down and
  /// stop.
  fn stop(&self) -> bool;

  /// Marks the connection failed after a write error.
  fn fail_write(&self);

  /// Moves queued frames into `batch` and returns their payload byte count.
  fn fill_batch(&self, batch: &mut Vec<hio_buf::LocalBuf>) -> usize {
    let mut st = self.state().borrow_mut();
    let mut total = 0usize;
    while batch.len() < WRITE_BATCH_CNT && total < WRITE_BATCH_BYTES {
      let Some(buf) = st.out.pop() else {
        break;
      };
      total += buf.len();
      batch.push(buf);
    }
    total
  }
}

/// Writer task that drains the outbound queue in order.
///
/// Every frame already queued is coalesced into one vectored write, so a
/// request head and its first body frame leave in a single submission instead
/// of two.
pub async fn write_pump<W: AsyncWriteRentVec, E, C: Writer<E>>(mut tx: W, conn: Rc<C>) {
  let mut seen = conn.write_gate().ver();
  let mut batch = Vec::new();
  loop {
    batch.clear();
    conn.fill_batch(&mut batch);
    if !batch.is_empty() {
      let (res, _, back) = tx.write_vec_all(mem::take(&mut batch)).await;
      batch = back;
      if res.is_err() {
        conn.fail_write();
        return;
      }
      continue;
    }
    if conn.stop() {
      let _ = tx.flush().await;
      let _ = tx.shutdown().await;
      return;
    }
    conn.write_gate().wait(seen).await;
    seen = conn.write_gate().ver();
  }
}
