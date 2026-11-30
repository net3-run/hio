//! L4 stream proxy scene.

use super::*;

/// L4 stream proxy moving 4 KiB frames between client and backend.
pub(super) struct TcpProxy4k {
  /// Runtime that drives all three ends.
  rt: HioRt,
  /// Listener the proxy accepts on when the first batch opens its client.
  proxy_listener: Option<TcpListener<PlatDriver>>,
  /// Listener the backend accepts on when the first batch opens its upstream.
  backend_listener: Option<TcpListener<PlatDriver>>,
  /// Client connection reused across batches.
  sock: Option<TcpStream<PlatDriver>>,
  /// Proxy side of the client connection.
  proxy_sock: Option<TcpStream<PlatDriver>>,
  /// Proxy side of the upstream connection.
  proxy_up: Option<TcpStream<PlatDriver>>,
  /// Backend side of the upstream connection.
  backend_sock: Option<TcpStream<PlatDriver>>,
  /// Address the client connects to.
  addr: SocketAddr,
  /// Address the proxy forwards to.
  backend_addr: SocketAddr,
}

impl TcpProxy4k {
  /// Binds both listeners on the case runtime.
  pub(super) fn new() -> Self {
    let rt = HioRt::new();
    let driver = Rc::clone(rt.driver());
    let (proxy_listener, backend_listener, addr, backend_addr) = rt.drive(async move {
      let core = NetCore::new(driver);
      let backend_listener = TcpListener::bind(core.clone(), LOOPBACK).expect("bind backend");
      let backend_addr = backend_listener.local_addr().expect("backend addr");
      let proxy_listener = TcpListener::bind(core, LOOPBACK).expect("bind proxy");
      let addr = proxy_listener.local_addr().expect("proxy addr");
      (proxy_listener, backend_listener, addr, backend_addr)
    });
    Self {
      rt,
      proxy_listener: Some(proxy_listener),
      backend_listener: Some(backend_listener),
      sock: None,
      proxy_sock: None,
      proxy_up: None,
      backend_sock: None,
      addr,
      backend_addr,
    }
  }
}

impl SyncCase for TcpProxy4k {
  const NAME: &'static str = "hio";
  fn profile_meta(&self) -> Option<ProfileMeta> {
    Some(self.rt.profile_meta())
  }
  fn run(&mut self, iter: u64) -> u64 {
    let driver = Rc::clone(self.rt.driver());
    let addr = self.addr;
    let backend_addr = self.backend_addr;
    let proxy_listener = self.proxy_listener.take();
    let backend_listener = self.backend_listener.take();
    let mut sock = self.sock.take();
    let mut proxy_sock = self.proxy_sock.take();
    let mut proxy_up = self.proxy_up.take();
    let mut backend_sock = self.backend_sock.take();
    let (sock, proxy_sock, proxy_up, backend_sock, proxy_listener, backend_listener) =
      self.rt.drive(async move {
        let core = NetCore::new(driver);
        // The first batch opens all three connections; later batches reuse
        // them, so the timed body only forwards payload.
        if sock.is_none() {
          let client = TcpStream::connect(core.clone(), addr)
            .await
            .expect("connect proxy");
          client.set_nodelay(true).expect("proxy client nodelay");
          let (proxy_end, _) = proxy_listener
            .as_ref()
            .expect("proxy listener")
            .accept()
            .await
            .expect("accept proxy client");
          proxy_end.set_nodelay(true).expect("proxy client nodelay");
          let upstream = TcpStream::connect(core, backend_addr)
            .await
            .expect("proxy backend connect");
          upstream.set_nodelay(true).expect("proxy backend nodelay");
          let (backend_end, _) = backend_listener
            .as_ref()
            .expect("backend listener")
            .accept()
            .await
            .expect("accept backend");
          backend_end.set_nodelay(true).expect("backend nodelay");
          sock = Some(client);
          proxy_sock = Some(proxy_end);
          proxy_up = Some(upstream);
          backend_sock = Some(backend_end);
        }
        let mut sock = sock.expect("proxy client");
        let mut proxy_sock = proxy_sock.expect("proxy client end");
        let mut proxy_up = proxy_up.expect("proxy upstream");
        let mut backend_sock = backend_sock.expect("proxy backend end");
        let backend = hio::spawn_local(async move {
          let mut buf = vec![0_u8; PROXY_CHUNK];
          for _ in 0..iter {
            let (res, back) = backend_sock.read_exact(buf).await;
            res.expect("backend read");
            let (res, back) = backend_sock.write_all(back).await;
            res.expect("backend write");
            buf = back;
          }
          backend_sock
        });
        let proxy = hio::spawn_local(async move {
          let mut up = vec![0_u8; PROXY_CHUNK];
          let mut down = vec![0_u8; PROXY_CHUNK];
          for _ in 0..iter {
            let (res, back) = proxy_sock.read_exact(up).await;
            res.expect("proxy client read");
            up = back;
            let (res, back) = proxy_up.write_all(up).await;
            res.expect("proxy backend write");
            up = back;
            let (res, back) = proxy_up.read_exact(down).await;
            res.expect("proxy backend read");
            down = back;
            let (res, back) = proxy_sock.write_all(down).await;
            res.expect("proxy client write");
            down = back;
          }
          (proxy_sock, proxy_up)
        });
        let mut buf = vec![0x41_u8; PROXY_CHUNK];
        for _ in 0..iter {
          let (res, back) = sock.write_all(buf).await;
          res.expect("proxy client write");
          let (res, back) = sock.read_exact(back).await;
          res.expect("proxy client read");
          buf = back;
          assert_eq!(buf[0], 0x41, "proxy payload");
        }
        let (proxy_sock, proxy_up) = proxy.await.expect("proxy task");
        let backend_sock = backend.await.expect("backend task");
        (
          sock,
          proxy_sock,
          proxy_up,
          backend_sock,
          proxy_listener,
          backend_listener,
        )
      });
    self.sock = Some(sock);
    self.proxy_sock = Some(proxy_sock);
    self.proxy_up = Some(proxy_up);
    self.backend_sock = Some(backend_sock);
    self.proxy_listener = proxy_listener;
    self.backend_listener = backend_listener;
    iter
  }
}
