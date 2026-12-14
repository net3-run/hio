//! Writer task shared by the client and the server.

use core::mem;
use std::rc::Rc;

use hio_buf::{LocalBuf, WriteRentExt};
use hio_trait::{AsyncWriteRent, AsyncWriteRentVec, ErrorKind, IoResult};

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
  fn fill_batch(&self, batch: &mut Vec<LocalBuf>) -> usize {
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

/// Replays a batch one frame at a time for transports without scatter/gather.
async fn write_one_by_one<W: AsyncWriteRent>(
  tx: &mut W,
  chunk_li: &mut Vec<LocalBuf>,
) -> IoResult<()> {
  for chunk in chunk_li.drain(..) {
    let (res, _back) = tx.write_all(chunk).await;
    res?;
  }
  Ok(())
}

/// Writer task that drains the outbound queue in order.
///
/// Every frame already queued is coalesced into one vectored write, so a
/// request head and its first body frame leave in a single submission instead
/// of two. When a transport rejects scatter/gather with
/// [`ErrorKind::Unsupported`] before accepting any byte, the task switches to
/// sequential single-frame writes for the remainder of the connection.
pub async fn write_pump<W: AsyncWriteRentVec, E, C: Writer<E>>(mut tx: W, conn: Rc<C>) {
  let mut batch = Vec::new();
  let mut vec_ok = true;
  loop {
    // Capture the gate generation before reading the queue so any push racing
    // with an empty drain is observed by `wait(seen)`.
    let seen = conn.write_gate().ver();
    conn.fill_batch(&mut batch);
    if !batch.is_empty() {
      if vec_ok {
        let (res, accepted, mut back) = tx.write_vec_all(mem::take(&mut batch)).await;
        if let Err(err) = res {
          if err.kind() == ErrorKind::Unsupported && accepted == 0 {
            vec_ok = false;
            if write_one_by_one(&mut tx, &mut back).await.is_err() {
              conn.fail_write();
              return;
            }
            batch = back;
            continue;
          }
          conn.fail_write();
          return;
        }
        back.clear();
        batch = back;
      } else if write_one_by_one(&mut tx, &mut batch).await.is_err() {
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
  }
}
