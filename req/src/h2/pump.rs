//! Reader and writer tasks that drive one connection.

use core::mem;
use std::rc::Rc;

use hio_buf::WriteRentExt;
use hio_trait::{AsyncReadRent, AsyncWriteRent, ErrorKind};

use super::{
  CODE_FRAME_SIZE, CODE_INTERNAL, CODE_NO_ERROR, TXT_FRAME_SIZE, TXT_LINK_EOF, TXT_TRANSPORT,
  WRITE_BATCH_BYTES, WRITE_BATCH_CNT,
  frame::{FrameReader, read_frame},
  state::{Fail, Shared},
};

/// Reader task that turns frames into per-stream wakeups.
pub(super) async fn read_pump<R: AsyncReadRent + 'static>(mut rx: R, shared: Rc<Shared>) {
  let mut fr = FrameReader::new();
  loop {
    if shared.state.borrow().closed {
      return;
    }
    match read_frame(&mut rx, &mut fr).await {
      Ok(Some(frame)) => {
        shared.rx_seq.set(shared.rx_seq.get().wrapping_add(1));
        if !shared.handle_frame(frame) {
          return;
        }
      }
      Ok(None) => {
        shared.fail_link(Fail {
          code: CODE_NO_ERROR,
          detail: TXT_LINK_EOF,
        });
        return;
      }
      Err(err) => {
        let fail = if err.kind() == ErrorKind::InvalidData {
          Fail {
            code: CODE_FRAME_SIZE,
            detail: TXT_FRAME_SIZE,
          }
        } else {
          Fail {
            code: CODE_INTERNAL,
            detail: TXT_TRANSPORT,
          }
        };
        shared.fail_link(fail);
        return;
      }
    }
  }
}

/// Writer task that drains the outbound queue in order.
///
/// Every frame already queued is coalesced into one vectored write, so a request
/// head and its first body frame leave in a single submission instead of two.
pub(super) async fn write_pump<W: AsyncWriteRent + 'static>(mut tx: W, shared: Rc<Shared>) {
  let mut seen = shared.write_gate.ver();
  let mut batch = Vec::new();
  loop {
    {
      let mut st = shared.state.borrow_mut();
      batch.clear();
      let mut total = 0usize;
      while batch.len() < WRITE_BATCH_CNT && total < WRITE_BATCH_BYTES {
        let Some(buf) = st.out.pop_front() else {
          break;
        };
        total += buf.len();
        batch.push(buf);
      }
    }
    if !batch.is_empty() {
      let (res, accepted_cnt, back) = tx.write_vec_all(mem::take(&mut batch)).await;
      batch = back;
      match res {
        Ok(()) => {}
        // A transport without vectored writes accepts the batch one frame at a
        // time. Only a failed call that moved no byte may be replayed: once a
        // byte left for the sink, resending the front of the batch would put a
        // duplicate frame on the wire, so the link is failed instead.
        Err(err) if err.kind() == ErrorKind::Unsupported && accepted_cnt == 0 => {
          for buf in batch.drain(..) {
            let (res, _) = tx.write_all(buf).await;
            if res.is_err() {
              shared.fail_link(Fail {
                code: CODE_INTERNAL,
                detail: TXT_TRANSPORT,
              });
              return;
            }
          }
        }
        Err(_) => {
          shared.fail_link(Fail {
            code: CODE_INTERNAL,
            detail: TXT_TRANSPORT,
          });
          return;
        }
      }
      continue;
    }
    if shared.state.borrow().closed {
      let _ = tx.flush().await;
      let _ = tx.shutdown().await;
      return;
    }
    shared.write_gate.wait(seen).await;
    seen = shared.write_gate.ver();
  }
}
