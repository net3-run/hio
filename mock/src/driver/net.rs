//! Socket and address-family plumbing of the mock driver.

use std::{
  future::Future,
  io,
  net::{TcpStream, UdpSocket},
  rc::Rc,
};

use hio_trait::{Domain, IoResult, NetDriver, NetStdDriver, SockCfg, SockType};

use super::*;
use crate::{
  error::err,
  net::{self, MockBufPool, MockManagedBuf, MockSock, MockUnboundSock},
};

impl NetDriver for MockDriver {
  type UnboundSock = MockUnboundSock;
  type Sock = MockSock;
  type BufPool = MockBufPool;
  type ManagedBuf = MockManagedBuf;

  fn sock_open(&self, domain: Domain, ty: SockType, cfg: &SockCfg) -> IoResult<Self::UnboundSock> {
    let inner = self.inner.borrow();
    Ok(MockUnboundSock::local(
      inner.driver_id,
      domain,
      ty,
      *cfg,
      inner.unadopted.clone(),
    ))
  }

  fn sock_adopt(&self, mut unbound: Self::UnboundSock) -> IoResult<Self::Sock> {
    let owner_tid = self.inner.borrow().owner_thread.id();
    if unbound.driver_id != self.driver_id() || unbound.owner_tid != owner_tid {
      return Err(err(io::ErrorKind::Unsupported, net::TXT_FOREIGN_UNBOUND));
    }
    unbound.adopted = true;
    let ep_id = match unbound.ep_id {
      Some(ep_id) => ep_id,
      None => self
        .inner
        .borrow_mut()
        .net
        .open_ep(unbound.domain, unbound.ty, unbound.cfg),
    };
    Ok(MockSock::new(ep_id, Rc::clone(&self.inner)))
  }

  fn buf_pool_new(&self, buf_cap: u16, buf_len: u32) -> IoResult<Self::BufPool> {
    MockBufPool::new(buf_cap, buf_len)
  }

  #[inline]
  fn buf_acquire(&self, pool: &MockBufPool) -> IoResult<MockManagedBuf> {
    // The default `udp_recv_managed_from` reaches the pool through this method,
    // so it must share the injected exhaustion fault of the managed paths.
    self.alloc_managed(pool)
  }

  fn sock_close<'a>(&'a self, sock: Self::Sock) -> impl Future<Output = IoResult<()>> + use<'a> {
    // The handle drop that follows this call finds the endpoint already gone.
    self.inner.borrow_mut().close_ep(sock.ep_id);
    async move { Ok(()) }
  }

  fn sock_drop(&self, sock: Self::Sock) {
    // Release the endpoint table entry on the calling thread; a tight close
    // loop must not depend on a running executor to reclaim it.
    self.inner.borrow_mut().close_ep(sock.ep_id);
  }
}

impl NetStdDriver for MockDriver {
  fn sock_from_std_tcp(&self, _sock: TcpStream) -> IoResult<Self::Sock> {
    Err(err(
      io::ErrorKind::Unsupported,
      "std TCP adoption is unsupported in the mock backend",
    ))
  }

  fn sock_from_std_udp(&self, _sock: UdpSocket) -> IoResult<Self::Sock> {
    Err(err(
      io::ErrorKind::Unsupported,
      "std UDP adoption is unsupported in the mock backend",
    ))
  }
}
