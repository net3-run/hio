//! Multi-handle Unix domain socket transfer simulation ([`UdsHandlePassDriver`]).

use std::future::Future;

use hio_trait::{BufResult, IoBuf, IoBufMut, UdsHandlePassDriver};

use crate::driver::{MockDriver, OpData};

impl UdsHandlePassDriver for MockDriver {
  type RawHandle = u64;

  fn uds_send_with_handle<'a, 'b, B: IoBuf>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
    handle_li: &'b [Self::RawHandle],
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, 'b, B> {
    self.future_write(
      OpData::UdsSendHandle {
        ep_id: sock.ep_id,
        handle_li: handle_li.to_vec(),
      },
      buf,
    )
  }

  fn uds_recv_with_handle<'a, 'b, B: IoBufMut>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
    out_handle_li: &'b mut Vec<Self::RawHandle>,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, 'b, B> {
    self.future_pass_recv(
      OpData::UdsRecvHandle { ep_id: sock.ep_id },
      buf,
      out_handle_li,
    )
  }
}
