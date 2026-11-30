//! Unix-domain socket operations of the mock driver.

use std::{future::Future, rc::Rc};

use hio_trait::{
  BufResult, Domain, IoBuf, IoBufMut, IoResult, PathView, Shutdown, SockCfg, SockType, UdsDriver,
};

use super::*;

impl UdsDriver for MockDriver {
  fn uds_bind(&self, path: PathView<'_>) -> IoResult<Self::Sock> {
    let ep_id = self.inner.borrow_mut().net.uds_bind(path)?;
    Ok(MockSock::new(ep_id, Rc::clone(&self.inner)))
  }

  fn uds_listen(&self, sock: &Self::Sock, backlog: i32) -> IoResult<()> {
    self.inner.borrow_mut().net.listen(sock.ep_id, backlog)
  }

  fn uds_accept_unbound<'a>(
    &'a self,
    listener: &'a Self::Sock,
  ) -> impl Future<Output = IoResult<Self::UnboundSock>> + use<'a> {
    let fut = self.future_plain(OpData::Accept {
      ep_id: listener.ep_id,
    });
    async move {
      let (ep_id, _) = fut.await?.into_accept()?;
      let inner = self.inner.borrow();
      let (domain, ty, cfg) = inner.net.ep_spec(ep_id)?;
      Ok(MockUnboundSock::accepted(
        inner.driver_id,
        ep_id,
        domain,
        ty,
        cfg,
        inner.unadopted.clone(),
      ))
    }
  }

  async fn uds_connect<'a, 'b>(&'a self, path: PathView<'b>) -> IoResult<Self::Sock> {
    // Releases the temporary endpoint unless the connect was disarmed.
    struct EpCloseGuard<'a> {
      driver: &'a MockDriver,
      ep_id: Option<u64>,
    }

    impl Drop for EpCloseGuard<'_> {
      fn drop(&mut self) {
        if let Some(ep_id) = self.ep_id.take() {
          self.driver.inner.borrow_mut().net.close_ep(ep_id);
        }
      }
    }

    // The endpoint is opened inside the future body right before the guard
    // takes it, so a drop before the first poll cannot leak an entry in the
    // endpoint table.
    let ep_id = self
      .inner
      .borrow_mut()
      .net
      .open_ep(Domain::V4, SockType::Stream, SockCfg::new());
    let mut guard = EpCloseGuard {
      driver: self,
      ep_id: Some(ep_id),
    };
    let fut = self.future_plain(OpData::ConnectUds {
      ep_id,
      path: path.to_path_buf(),
    });
    let outcome = match fut.await {
      Ok(done) => done.into_unit(),
      Err(err) => Err(err),
    };
    match outcome {
      Ok(()) => {
        guard.ep_id = None;
        Ok(MockSock::new(ep_id, Rc::clone(&self.inner)))
      }
      Err(err) => Err(err),
    }
  }

  fn uds_recv<'a, B: IoBufMut>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.future_read(OpData::Recv { ep_id: sock.ep_id }, buf)
  }

  fn uds_send<'a, B: IoBuf>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.future_write(OpData::Send { ep_id: sock.ep_id }, buf)
  }

  fn uds_shutdown<'a>(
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
}
