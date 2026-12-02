//! 64-connection echo scene.

use super::*;

/// Server state of the 64-connection echo.
fn start_multi() -> Srv {
  start_srv(
    "hio multi server",
    |rt| {
      rt.block_on(async {
        let listener = TcpListener::bind(NetCore::new(Rc::clone(rt.driver())), LOOPBACK)
          .expect("bind multi server");
        let addr = listener.local_addr().expect("multi server addr");
        (addr, (listener, Vec::with_capacity(MULTI_CONN)))
      })
    },
    |rt, (listener, sock_li), iter| {
      rt.block_on(async {
        while sock_li.len() < MULTI_CONN {
          let (sock, _) = listener.accept().await.expect("accept multi");
          sock.set_nodelay(true).expect("multi nodelay");
          sock_li.push(sock);
        }
        let mut handle_li = Vec::with_capacity(MULTI_CONN);
        for sock in sock_li.drain(..) {
          handle_li.push(hio::spawn_local(async move {
            let mut sock = sock;
            let mut buf = vec![0_u8; MSG];
            for _ in 0..iter {
              let (res, back) = sock.read_exact(buf).await;
              res.expect("multi server read");
              let (res, back) = sock.write_all(back).await;
              res.expect("multi server write");
              buf = back;
            }
            sock
          }));
        }
        let mut out_li = Vec::with_capacity(MULTI_CONN);
        for handle in handle_li {
          out_li.push(handle.await.expect("multi server task"));
        }
        *sock_li = out_li;
      });
    },
    |rt, (listener, sock_li)| {
      rt.block_on(async move {
        for sock in sock_li {
          let _ = sock.close().await;
        }
        let _ = listener.close().await;
      });
    },
  )
}

/// Sixty-four concurrent echo connections, one round trip each per iteration.
///
/// The row runs two threads (one client runtime, one server runtime) while the
/// `std` row runs 64, one per connection; the scene measures the single-core
/// async model against that thread-per-connection baseline. Moving the server
/// onto the client runtime was measured as equal within noise, so the
/// cheaper-to-read two-thread model stays.
pub(super) struct EchoMulti64 {
  /// Client runtime.
  rt: HioRt,
  /// Server thread.
  srv: Srv,
  /// Client connections, opened once and kept across batches.
  sock_li: Vec<TcpStream<PlatDriver>>,
}

impl EchoMulti64 {
  /// Builds the case with an empty connection table.
  pub(super) fn new() -> Self {
    Self {
      rt: HioRt::new(),
      srv: start_multi(),
      sock_li: Vec::new(),
    }
  }
}

impl SyncCase for EchoMulti64 {
  const NAME: &'static str = "hio";
  fn profile_meta(&self) -> Option<ProfileMeta> {
    Some(self.rt.profile_meta())
  }
  fn run(&mut self, iter: u64) -> u64 {
    self.srv.dispatch(iter);
    let addr = self.srv.addr;
    let mut sock_li = take(&mut self.sock_li);
    let driver = Rc::clone(self.rt.driver());
    sock_li = self.rt.drive(async move {
      let core = NetCore::new(driver);
      while sock_li.len() < MULTI_CONN {
        let sock = TcpStream::connect(core.clone(), addr)
          .await
          .expect("multi connect");
        sock.set_nodelay(true).expect("multi client nodelay");
        sock_li.push(sock);
      }
      let mut handle_li = Vec::with_capacity(MULTI_CONN);
      for sock in sock_li.drain(..) {
        handle_li.push(hio::spawn_local(async move {
          let mut sock = sock;
          let mut buf = vec![0x31_u8; MSG];
          for _ in 0..iter {
            let (res, back) = sock.write_all(buf).await;
            res.expect("multi client write");
            let (res, back) = sock.read_exact(back).await;
            res.expect("multi client read");
            buf = back;
          }
          sock
        }));
      }
      let mut out_li = Vec::with_capacity(MULTI_CONN);
      for handle in handle_li {
        out_li.push(handle.await.expect("multi client task"));
      }
      out_li
    });
    self.srv.wait();
    self.sock_li = sock_li;
    iter * MULTI_CONN as u64
  }
}
