//! Multi-handle Unix domain socket transfer simulation ([`UdsHandlePassDriver`]).

use std::future::Future;

use hio_trait::{BufResult, IoBuf, IoBufMut, UdsHandlePassDriver};

use crate::driver::{MockDriver, OpData, PassRecvFuture};

impl UdsHandlePassDriver for MockDriver {
  type RawHandle = u64;

  fn uds_send_with_handle<'a, B: IoBuf>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
    handle_li: &'a [Self::RawHandle],
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.future_write(
      OpData::UdsSendHandle {
        ep_id: sock.ep_id,
        handle_li: handle_li.to_vec(),
      },
      buf,
    )
  }

  fn uds_recv_with_handle<'a, B: IoBufMut>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
    out_handle_li: &'a mut Vec<Self::RawHandle>,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let (raw, ptr, len) = buf.into_raw_mut();
    let key = self.submit_op(OpData::UdsRecvHandle { ep_id: sock.ep_id }, ptr, len);
    PassRecvFuture::new(self, key, raw, out_handle_li)
  }
}
