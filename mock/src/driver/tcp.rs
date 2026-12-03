//! TCP operations of the mock driver.

use std::{
  future::{Future, poll_fn},
  net::SocketAddr,
  task::Poll,
};

use hio_trait::{
  BufResult, IoBuf, IoBufMut, IoError, IoResult, IoVecBuf, IoVecBufMut, Shutdown, TcpDriver,
  text::TXT_FOREIGN_SOCK,
};

use super::*;

impl TcpDriver for MockDriver {
  fn tcp_bind(&self, sock: &Self::Sock, addr: SocketAddr) -> IoResult<()> {
    self.inner.borrow_mut().net.bind_tcp(sock.ep_id, addr)
  }

  fn tcp_listen(&self, sock: &Self::Sock, backlog: i32) -> IoResult<()> {
    self.inner.borrow_mut().net.listen(sock.ep_id, backlog)
  }

  fn tcp_local_addr(&self, sock: &Self::Sock) -> IoResult<SocketAddr> {
    self.inner.borrow().net.local_addr(sock.ep_id)
  }

  fn tcp_peer_addr(&self, sock: &Self::Sock) -> IoResult<SocketAddr> {
    self.inner.borrow().net.peer_addr(sock.ep_id)
  }

  fn tcp_set_nodelay(&self, sock: &Self::Sock, nodelay: bool) -> IoResult<()> {
    self.inner.borrow_mut().net.set_nodelay(sock.ep_id, nodelay)
  }

  fn tcp_accept_unbound<'a>(
    &'a self,
    listener: &'a Self::Sock,
  ) -> impl Future<Output = IoResult<(Self::UnboundSock, SocketAddr)>> + use<'a> {
    let fut = self.future_plain(OpData::Accept {
      ep_id: listener.ep_id,
    });
    async move {
      let (ep_id, addr) = fut.await?.into_accept()?;
      let inner = self.inner.borrow();
      let (domain, ty, cfg) = inner.net.ep_spec(ep_id)?;
      let unbound = MockUnboundSock::accepted(
        inner.driver_id,
        ep_id,
        domain,
        ty,
        cfg,
        inner.unadopted.clone(),
      );
      Ok((unbound, addr))
    }
  }

  fn tcp_connect<'a>(
    &'a self,
    sock: &'a Self::Sock,
    addr: SocketAddr,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    let fut = self.future_plain(OpData::ConnectTcp {
      ep_id: sock.ep_id,
      addr,
    });
    async move { fut.await?.into_unit() }
  }

  fn tcp_connect_with<'a, B: IoBuf>(
    &'a self,
    sock: &'a Self::Sock,
    addr: SocketAddr,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let connect = self.future_plain(OpData::ConnectTcp {
      ep_id: sock.ep_id,
      addr,
    });
    let ep_id = sock.ep_id;
    async move {
      let outcome = match connect.await {
        Ok(done) => done.into_unit(),
        Err(err) => Err(err),
      };
      if let Err(err) = outcome {
        return (Err(err), buf);
      }
      self.future_write(OpData::Send { ep_id }, buf).await
    }
  }

  fn tcp_recv<'a, B: IoBufMut>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.future_read(OpData::Recv { ep_id: sock.ep_id }, buf)
  }

  async fn tcp_recv_managed(
    &self,
    sock: &Self::Sock,
    pool: &Self::BufPool,
  ) -> IoResult<Self::ManagedBuf> {
    // Roll the exhaustion fault lazily inside the async block: a future
    // dropped before its first poll must not advance the RNG or bump the
    // fault counters, matching the vector faults in `fs_ext`.
    let buf = self.alloc_managed(pool)?;
    self
      .future_managed(OpData::Recv { ep_id: sock.ep_id }, buf)
      .await
  }

  fn tcp_recv_vec<'a, B: IoVecBufMut>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.future_vec_read(sock.ep_id, buf)
  }

  fn tcp_send<'a, B: IoBuf>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.future_write(OpData::Send { ep_id: sock.ep_id }, buf)
  }

  fn tcp_send_zc<'a, B: IoBuf>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.future_write(OpData::SendZc { ep_id: sock.ep_id }, buf)
  }

  fn tcp_send_vec<'a, B: IoVecBuf>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.future_vec_write(sock.ep_id, buf)
  }

  fn tcp_shutdown<'a>(
    &'a self,
    sock: &'a Self::Sock,
    how: Shutdown,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    let fut = self.future_plain(OpData::Shutdown {
      ep_id: sock.ep_id,
      how,
    });
    async move { fut.await?.into_unit() }
  }

  fn tcp_readable<'a>(
    &'a self,
    sock: &'a Self::Sock,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    let foreign = !sock.belongs_to(&self.inner);
    let ep_id = sock.ep_id;
    async move {
      if foreign {
        return Err(IoError::invalid_input(TXT_FOREIGN_SOCK));
      }
      poll_fn(|cx| {
        let mut inner = self.inner.borrow_mut();
        if inner.net.idle_state(ep_id).is_none() {
          return Poll::Ready(Err(IoError::closed()));
        }
        if inner.net.read_ready(ep_id) {
          Poll::Ready(Ok(()))
        } else {
          inner.park_read_waker(cx.waker());
          Poll::Pending
        }
      })
      .await
    }
  }
}
