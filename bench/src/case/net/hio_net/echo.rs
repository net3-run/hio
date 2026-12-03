//! Echo scene with its tuning presets and NAPI row.

use super::*;

/// Sequential request round trip over one echo connection.
pub(super) struct Echo64 {
  /// Runtime that drives both ends.
  rt: HioRt,
  /// Listener the first batch accepts on, then dropped.
  listener: Option<TcpListener<PlatDriver>>,
  /// Client connection reused across batches.
  sock: Option<TcpStream<PlatDriver>>,
  /// Server connection reused across batches.
  srv_sock: Option<TcpStream<PlatDriver>>,
  /// Address the client connects to.
  addr: SocketAddr,
}

impl Echo64 {
  /// Builds the case and binds its listener.
  pub(super) fn new() -> Self {
    Self::with_rt(HioRt::new())
  }

  /// Builds the case around an explicit client runtime.
  pub(super) fn with_rt(rt: HioRt) -> Self {
    let (listener, addr) = bind_tcp(&rt, "bind echo server");
    Self {
      rt,
      listener: Some(listener),
      sock: None,
      srv_sock: None,
      addr,
    }
  }
}

impl SyncCase for Echo64 {
  const NAME: &'static str = "hio";
  fn run(&mut self, iter: u64) -> u64 {
    let driver = Rc::clone(self.rt.driver());
    let listener = self.listener.take();
    let sock = self.sock.take();
    let srv_sock = self.srv_sock.take();
    let addr = self.addr;
    let (sock, srv_sock, cbuf, sbuf) = self.rt.drive(async move {
      let core = NetCore::new(driver);
      let mut sock = match sock {
        Some(sock) => sock,
        None => {
          let sock = TcpStream::connect(core, addr).await.expect("connect");
          sock.set_nodelay(true).expect("client nodelay");
          sock
        }
      };
      let mut srv_sock = match srv_sock {
        Some(sock) => sock,
        None => {
          let listener = listener.expect("echo listener");
          let (sock, _) = listener.accept().await.expect("accept echo");
          sock.set_nodelay(true).expect("echo nodelay");
          sock
        }
      };
      let mut cbuf = vec![0x11_u8; MSG];
      let mut sbuf = vec![0_u8; MSG];
      // Both ends are polled from one join, so a round trip never leaves this
      // core and the row measures the transport instead of a cross-core wake.
      let srv = async move {
        for _ in 0..iter {
          let (res, back) = srv_sock.read_exact(sbuf).await;
          res.expect("server read_exact");
          let (res, back) = srv_sock.write_all(back).await;
          res.expect("server write_all");
          sbuf = back;
        }
        (srv_sock, sbuf)
      };
      let cli = async move {
        for _ in 0..iter {
          let (res, back) = sock.write_all(cbuf).await;
          res.expect("client write_all");
          let (res, back) = sock.read_exact(back).await;
          res.expect("client read_exact");
          cbuf = back;
        }
        (sock, cbuf)
      };
      let ((srv_sock, sbuf), (sock, cbuf)) = hio::join(srv, cli).await;
      (sock, srv_sock, cbuf, sbuf)
    });
    black_box(cbuf.as_init());
    black_box(sbuf.as_init());
    self.sock = Some(sock);
    self.srv_sock = Some(srv_sock);
    iter
  }
  fn profile_meta(&self) -> Option<ProfileMeta> {
    Some(self.rt.profile_meta())
  }
}

macro_rules! echo_case {
  ($ty:ident, $name:literal, $preset:expr) => {
    /// Echo scene measured with one explicit tuning preset.
    pub(super) struct $ty(Echo64);

    impl $ty {
      /// Builds the preset row.
      pub(super) fn new() -> Self {
        Self(Echo64::with_rt(HioRt::with_preset($preset)))
      }
    }

    impl SyncCase for $ty {
      const NAME: &'static str = $name;
      fn run(&mut self, iter: u64) -> u64 {
        self.0.run(iter)
      }
      fn profile_meta(&self) -> Option<ProfileMeta> {
        self.0.profile_meta()
      }
    }
  };
}

echo_case!(Echo64Latency, "hio-latency", ProfilePreset::Latency);
echo_case!(
  Echo64Throughput,
  "hio-throughput",
  ProfilePreset::Throughput
);
echo_case!(Echo64LowMemory, "hio-lowmem", ProfilePreset::LowMemory);

/// Echo scene measured with NAPI busy polling explicitly enabled.
pub(super) struct Echo64Napi(Echo64);

impl Echo64Napi {
  /// Builds a case whose client runtime has NAPI enabled.
  pub(super) fn new(rt: HioRt) -> Self {
    Self(Echo64::with_rt(rt))
  }
}

impl SyncCase for Echo64Napi {
  const NAME: &'static str = "hio-napi";
  fn run(&mut self, iter: u64) -> u64 {
    self.0.run(iter)
  }
  fn profile_meta(&self) -> Option<ProfileMeta> {
    Some(self.0.rt.profile_meta())
  }
}
