//! `hio` (`hio_tcp` / `hio_udp` / `hio_uds`) implementation of the network scenes.
//!
//! Every scene whose ends wake each other per message drives both of them on the
//! case runtime, matching the async peers it is compared with: the
//! single-connection echo, the L4 proxy, the two bulk pipes, the UDP ping-pong,
//! the 64-datagram UDP batch and the connection churn each pair a send with the
//! wake of the peer, so a second thread would time the cross-core handoff
//! instead of the transport. Two scenes keep a server thread: the 64-connection
//! echo, whose client has dozens of operations in flight per wake so one wake
//! serves a whole round, and the managed/classic UDP pair, which shares one echo
//! server. `EchoMulti64` is therefore two threads against the 64 threads of
//! the `std` row; it measures the single-core async model, not an equal-resource
//! comparison, which is why this file and the bench README state the counts
//! beside the scene.
//! Accepted connections stay alive across timed batches, which is what turns the
//! numbers into steady-state transport costs instead of per-batch setup costs; a
//! server that accepts only once may drop its listener after the first batch.

#[cfg(unix)]
use std::{fs::remove_file, path::PathBuf};
use std::{
  hint::black_box,
  mem::take,
  net::SocketAddr,
  ptr::copy_nonoverlapping,
  rc::Rc,
  slice::from_raw_parts,
  sync::mpsc::{Receiver, Sender, channel, sync_channel},
  thread::{self, JoinHandle, available_parallelism},
};

use hio::{PlatDriver, ProfilePreset, Runtime};
use hio_buf::{ReadRentExt, WriteRentExt};
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpStream};
use hio_trait::{AsyncReadRent, IoBuf};
use hio_udp::{BATCH_CAP, UdpRecvBatch, UdpSendBatch, UdpSock};
#[cfg(unix)]
use hio_uds::{UnixListener, UnixStream};

#[cfg(unix)]
use super::uds_path;
use super::{BATCH_PKT, CHUNK, LOOPBACK, MSG, MULTI_CONN, PROXY_CHUNK, TOTAL};
use crate::{
  ProfileMeta, Registry, RowMeta,
  base::{SyncCase, Work},
  case::server::join_timeout,
  rt::{hio_reactor, hio_rt::HioRt},
};

/// Meta tag of one `hio_net` row with the threads the scene actually runs.
///
/// Most scenes drive both ends on the case runtime, while the multi-connection
/// echo, the managed/classic UDP pair and the mesh add server threads.
fn hio_meta(thread: u64) -> RowMeta {
  RowMeta::new("hio_net 0.1", "bench", thread, hio_reactor(), false)
}

/// Scene shared by the default, preset and NAPI echo rows.
const SCENE_ECHO: &str = "net/tcp_echo_64b";
/// Scene of the 64-connection echo.
const SCENE_MULTI: &str = "net/tcp_echo_multi_64";
/// Scene of the 4 KiB L4 proxy.
const SCENE_PROXY: &str = "net/tcp_proxy_4k";
/// Scene of the 64-datagram UDP batch.
const SCENE_UDP_BATCH: &str = "net/udp_batch_64";

/// One server thread and the channels that drive its batches.
struct Srv {
  /// Address clients connect to.
  addr: SocketAddr,
  /// Sends the iteration count of the next batch; `None` stops the thread.
  req: Sender<Option<u64>>,
  /// Receives one notification per finished batch.
  done: Receiver<()>,
  /// Server thread, stopped and joined when the case drops.
  join: Option<JoinHandle<()>>,
}

impl Srv {
  /// Drives one batch on the server thread.
  fn dispatch(&self, iter: u64) {
    self.req.send(Some(iter)).expect("net server alive");
  }

  /// Waits for the batch the server just served.
  fn wait(&self) {
    self.done.recv().expect("net server batch");
  }
}

impl Drop for Srv {
  fn drop(&mut self) {
    let _ = self.req.send(None);
    if let Some(join) = self.join.take() {
      // The stop request ends an idle server, so the bounded join lets it close
      // its listener before the next row starts timing. A panicking client
      // leaves the server parked inside the current batch (a read, a receive or
      // an accept); the timeout then detaches it instead of deadlocking the
      // harness.
      join_timeout(join);
    }
  }
}

/// Binds a loopback listener on `rt` and reports its address.
///
/// `tag` names the scene in the panic messages, so a bind failure points at the
/// row that broke instead of a generic network seat.
fn bind_tcp(rt: &HioRt, tag: &'static str) -> (TcpListener<PlatDriver>, SocketAddr) {
  let driver = Rc::clone(rt.driver());
  rt.drive(async move {
    let listener = TcpListener::bind(NetCore::new(driver), LOOPBACK).expect(tag);
    let addr = listener.local_addr().expect(tag);
    (listener, addr)
  })
}

/// Sequential request round trip over one echo connection.
struct Echo64 {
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
  fn new() -> Self {
    Self::with_rt(HioRt::new())
  }

  /// Builds the case around an explicit client runtime.
  fn with_rt(rt: HioRt) -> Self {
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
    struct $ty(Echo64);

    impl $ty {
      /// Builds the preset row.
      fn new() -> Self {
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
struct Echo64Napi(Echo64);

impl Echo64Napi {
  /// Builds a case whose client runtime has NAPI enabled.
  fn new(rt: HioRt) -> Self {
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

/// Bulk one-way stream through one drained connection.
///
/// Both endpoints share the case runtime, matching the async peers of this
/// scene: a bulk transfer wakes the peer once per socket-buffer refill, so a
/// dedicated server thread would time the cross-core handoff. The two
/// connections persist across batches; the listener only covers the first
/// accept.
struct Pipe64k {
  /// Runtime owning the listener, the client and the server task.
  rt: HioRt,
  /// Listener bound for the first batch, closed once the peer connects.
  listener: Option<TcpListener<PlatDriver>>,
  /// Client connection reused across batches.
  sock: Option<TcpStream<PlatDriver>>,
  /// Server connection reused across batches.
  srv_sock: Option<TcpStream<PlatDriver>>,
  /// Address the client connects to.
  addr: SocketAddr,
}

impl Pipe64k {
  /// Builds the case and binds its listener.
  fn new() -> Self {
    let rt = HioRt::new();
    let (listener, addr) = bind_tcp(&rt, "bind pipe server");
    Self {
      rt,
      listener: Some(listener),
      sock: None,
      srv_sock: None,
      addr,
    }
  }
}

impl Drop for Pipe64k {
  fn drop(&mut self) {
    // The harness owns the case outside `run`, so this never re-enters a runtime
    // that is already driving.
    let sock = self.sock.take();
    let srv_sock = self.srv_sock.take();
    let listener = self.listener.take();
    self.rt.drive(async move {
      if let Some(sock) = srv_sock {
        let _ = sock.close().await;
      }
      if let Some(sock) = sock {
        let _ = sock.close().await;
      }
      if let Some(listener) = listener {
        let _ = listener.close().await;
      }
    });
  }
}

impl SyncCase for Pipe64k {
  const NAME: &'static str = "hio";
  fn profile_meta(&self) -> Option<ProfileMeta> {
    Some(self.rt.profile_meta())
  }
  fn run(&mut self, _iter: u64) -> u64 {
    let sock = self.sock.take();
    let srv_sock = self.srv_sock.take();
    let listener = self.listener.take();
    let addr = self.addr;
    let driver = Rc::clone(self.rt.driver());
    let (sock, srv_sock, moved) = self.rt.drive(async move {
      // Accept on the first batch from the server task, so the client below can
      // connect while this task is parked in `accept`.
      let server = hio::spawn_local(async move {
        let mut srv_sock = match srv_sock {
          Some(sock) => sock,
          None => {
            let listener = listener.expect("pipe listener");
            let (sock, _) = listener.accept().await.expect("accept pipe");
            sock.set_nodelay(true).expect("pipe nodelay");
            let _ = listener.close().await;
            sock
          }
        };
        let mut buf = vec![0_u8; CHUNK];
        let mut left = TOTAL;
        while left > 0 {
          let (res, back) = AsyncReadRent::read(&mut srv_sock, buf).await;
          let got = res.expect("pipe server read");
          assert!(got > 0, "unexpected EOF in pipe");
          buf = back;
          black_box(&buf[..got]);
          left -= got as u64;
        }
        srv_sock
      });
      let mut sock = match sock {
        Some(sock) => sock,
        None => {
          let sock = TcpStream::connect(NetCore::new(driver), addr)
            .await
            .expect("connect pipe");
          sock.set_nodelay(true).expect("pipe client nodelay");
          sock
        }
      };
      let mut buf = vec![0x22_u8; CHUNK];
      let mut moved = 0_u64;
      for _ in 0..TOTAL / CHUNK as u64 {
        let (res, back) = sock.write_all(buf).await;
        res.expect("pipe client write_all");
        buf = back;
        moved += CHUNK as u64;
      }
      let srv_sock = server.await.expect("pipe server task");
      (sock, srv_sock, moved)
    });
    self.sock = Some(sock);
    self.srv_sock = Some(srv_sock);
    moved
  }
}

/// Spawns the server thread shared by every server-backed scene.
///
/// `setup` runs once on the runtime thread and reports the bound address plus
/// the state each batch mutates; `batch` serves one dispatched batch and
/// `close` releases the state when the stop request arrives.
fn start_srv<St, Setup, Batch, Close>(
  tag: &'static str,
  setup: Setup,
  batch: Batch,
  close: Close,
) -> Srv
where
  Setup: FnOnce(&Runtime) -> (SocketAddr, St) + Send + 'static,
  Batch: Fn(&Runtime, &mut St, u64) + Send + 'static,
  Close: FnOnce(&Runtime, St) + Send + 'static,
{
  let (req_tx, req_rx) = channel::<Option<u64>>();
  let (done_tx, done_rx) = channel::<()>();
  let (addr_tx, addr_rx) = sync_channel::<SocketAddr>(1);
  let join = thread::spawn(move || {
    let rt = Runtime::new().expect(tag);
    let (addr, mut state) = setup(&rt);
    let _ = addr_tx.send(addr);
    while let Ok(Some(iter)) = req_rx.recv() {
      batch(&rt, &mut state, iter);
      let _ = done_tx.send(());
    }
    close(&rt, state);
  });
  Srv {
    addr: addr_rx.recv().expect(tag),
    req: req_tx,
    done: done_rx,
    join: Some(join),
  }
}

/// Connect, one exchange and close, the churn scene.
///
/// Both ends share the case runtime. Every iteration pairs one `connect` with
/// one `accept`, so the two futures wake each other; on separate threads each
/// pair would pay two cross-core handoffs, which is most of the gap this scene
/// used to show against the single-runtime peers (issue 203). The listener is
/// kept across batches and only dropped with the case.
struct ConnRate {
  /// Runtime that drives both ends.
  rt: HioRt,
  /// Listener the batches accept on.
  listener: Option<TcpListener<PlatDriver>>,
  /// Address the client connects to.
  addr: SocketAddr,
}

impl ConnRate {
  /// Builds the case and binds its listener.
  fn new() -> Self {
    let rt = HioRt::new();
    let (listener, addr) = bind_tcp(&rt, "bind conn server");
    Self {
      rt,
      listener: Some(listener),
      addr,
    }
  }
}

impl SyncCase for ConnRate {
  const NAME: &'static str = "hio";
  fn profile_meta(&self) -> Option<ProfileMeta> {
    Some(self.rt.profile_meta())
  }
  fn run(&mut self, iter: u64) -> u64 {
    let listener = self.listener.take();
    let addr = self.addr;
    let driver = Rc::clone(self.rt.driver());
    let listener = self.rt.drive(async move {
      let core = NetCore::new(driver);
      let listener = listener.expect("conn listener");
      // The accept and the connect of one iteration are the two halves of the
      // same handshake, so both loops run from one join and never leave this
      // core. Dropping a stream closes its descriptor on the spot, which keeps
      // the close in the timed path exactly like the peers.
      let srv = async {
        let mut buf = vec![0_u8; 1];
        for _ in 0..iter {
          let (mut sock, _) = listener.accept().await.expect("accept conn");
          sock.set_nodelay(true).expect("conn nodelay");
          let (res, back) = sock.read_exact(buf).await;
          res.expect("server conn read");
          let (res, back) = sock.write_all(back).await;
          res.expect("server conn write");
          buf = back;
          drop(sock);
        }
        listener
      };
      let cli = async {
        let mut buf = vec![7_u8; 1];
        for _ in 0..iter {
          let mut sock = TcpStream::connect(core.clone(), addr)
            .await
            .expect("connect conn");
          sock.set_nodelay(true).expect("conn client nodelay");
          let (res, back) = sock.write_all(buf).await;
          res.expect("client conn write");
          let (res, back) = sock.read_exact(back).await;
          res.expect("client conn read");
          buf = back;
          drop(sock);
        }
      };
      hio::join(srv, cli).await.0
    });
    self.listener = Some(listener);
    iter
  }
}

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
struct EchoMulti64 {
  /// Client runtime.
  rt: HioRt,
  /// Server thread.
  srv: Srv,
  /// Client connections, opened once and kept across batches.
  sock_li: Vec<TcpStream<PlatDriver>>,
}

impl EchoMulti64 {
  /// Builds the case with an empty connection table.
  fn new() -> Self {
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

/// L4 stream proxy moving 4 KiB frames between client and backend.
struct TcpProxy4k {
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
  fn new() -> Self {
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

/// Starts the datagram echo server thread.
fn start_udp() -> Srv {
  start_srv(
    "hio udp server",
    |rt| {
      rt.block_on(async {
        let echo =
          UdpSock::bind(NetCore::new(Rc::clone(rt.driver())), LOOPBACK).expect("bind udp server");
        let addr = echo.local_addr().expect("udp server addr");
        (addr, echo)
      })
    },
    |rt, echo, iter| {
      rt.block_on(async {
        let mut buf = vec![0_u8; MSG];
        for _ in 0..iter {
          let (res, mut back) = echo.recv_from(buf).await;
          let (got, from) = res.expect("udp server recv_from");
          back.truncate(got);
          let (res, mut back) = echo.send_to(back, from).await;
          res.expect("udp server send_to");
          back.resize(MSG, 0);
          buf = back;
        }
      });
    },
    |rt, echo| {
      rt.block_on(async move {
        let _ = echo.close().await;
      });
    },
  )
}

/// UDP request round trip between two bound sockets.
struct UdpPing {
  /// Runtime that drives both ends.
  rt: HioRt,
  /// Client socket reused across batches.
  probe: Option<UdpSock<PlatDriver>>,
  /// Echo socket reused across batches.
  echo: Option<UdpSock<PlatDriver>>,
  /// Address the probe sends to.
  addr: SocketAddr,
}

impl UdpPing {
  /// Binds both sockets on the case runtime.
  fn new() -> Self {
    let rt = HioRt::new();
    let driver = Rc::clone(rt.driver());
    let (echo, probe, addr) = rt.drive(async move {
      let core = NetCore::new(driver);
      let echo = UdpSock::bind(core.clone(), LOOPBACK).expect("bind udp server");
      let addr = echo.local_addr().expect("udp server addr");
      let probe = UdpSock::bind(core, LOOPBACK).expect("bind probe");
      (echo, probe, addr)
    });
    Self {
      rt,
      probe: Some(probe),
      echo: Some(echo),
      addr,
    }
  }
}

impl SyncCase for UdpPing {
  const NAME: &'static str = "hio";
  fn profile_meta(&self) -> Option<ProfileMeta> {
    Some(self.rt.profile_meta())
  }
  fn run(&mut self, iter: u64) -> u64 {
    let echo = self.echo.take().expect("udp echo");
    let probe = self.probe.take().expect("udp probe");
    let addr = self.addr;
    let (echo, probe) = self.rt.drive(async move {
      let server = hio::spawn_local(async move {
        let mut buf = vec![0_u8; MSG];
        for _ in 0..iter {
          let (res, mut back) = echo.recv_from(buf).await;
          let (got, from) = res.expect("udp server recv_from");
          back.truncate(got);
          let (res, mut back) = echo.send_to(back, from).await;
          res.expect("udp server send_to");
          back.resize(MSG, 0);
          buf = back;
        }
        echo
      });
      let mut buf = vec![0x33_u8; MSG];
      for _ in 0..iter {
        let (res, back) = probe.send_to(buf, addr).await;
        res.expect("probe send_to");
        let (res, back) = probe.recv_from(back).await;
        let (got, _) = res.expect("probe recv_from");
        assert_eq!(got, MSG, "udp ping length");
        buf = back;
      }
      let echo = server.await.expect("udp server task");
      (echo, probe)
    });
    self.echo = Some(echo);
    self.probe = Some(probe);
    iter
  }
}

/// Scene of the managed receive comparison: pooled blocks against a caller buffer.
const SCENE_UDP_MANAGED: &str = "net/udp_managed_64";

/// Datagrams of one managed-receive round.
///
/// The value stays below the driver pool depth: at the depth the kernel ends
/// its multishot request with `-ENOBUFS` and drops the datagram that found no
/// block, so a comparison at that size would measure a loss path instead of the
/// steady receive path (issue 198).
const MANAGED_BATCH: usize = 32;

/// Reuses the client probe of the previous batch, binding it on first use.
fn udp_probe(
  sock: Option<UdpSock<PlatDriver>>,
  core: NetCore<PlatDriver>,
  tag: &'static str,
) -> UdpSock<PlatDriver> {
  sock.unwrap_or_else(|| UdpSock::bind(core, LOOPBACK).expect(tag))
}

/// Receives one managed burst into pooled blocks.
async fn recv_managed_burst(probe: &UdpSock<PlatDriver>, _buf: &mut Vec<u8>) {
  for _ in 0..MANAGED_BATCH {
    // The pooled block returns to the pool when it drops, so the burst
    // reuses one block instead of allocating per datagram.
    match probe.recv_managed().await {
      Ok((meta, block)) => {
        assert_eq!(meta.len, MSG, "managed udp length");
        drop(block);
      }
      Err(err) => panic!("managed probe recv_managed: {err:?}"),
    }
  }
}

/// Receives one classic burst into the caller buffer.
async fn recv_classic_burst(probe: &UdpSock<PlatDriver>, buf: &mut Vec<u8>) {
  for _ in 0..MANAGED_BATCH {
    let (res, back) = probe.recv_from(take(buf)).await;
    let (got, _) = res.expect("classic probe recv_from");
    assert_eq!(got, MSG, "classic udp length");
    *buf = back;
  }
}

/// Emits one UDP burst case sharing the echo server, send loop and burst size.
macro_rules! udp_burst_case {
  ($(#[$attr:meta])* $ty:ident, $name:literal, $tag:literal, $send_msg:literal, $recv:path) => {
    $(#[$attr])*
    struct $ty {
      /// Client runtime.
      rt: HioRt,
      /// Server thread.
      srv: Srv,
      /// Client socket reused across batches.
      probe: Option<UdpSock<PlatDriver>>,
    }

    impl $ty {
      /// Builds the case and its server thread.
      fn new() -> Self {
        Self {
          rt: HioRt::new(),
          srv: start_udp(),
          probe: None,
        }
      }
    }

    impl SyncCase for $ty {
      const NAME: &'static str = $name;
      fn profile_meta(&self) -> Option<ProfileMeta> {
        Some(self.rt.profile_meta())
      }
      fn run(&mut self, iter: u64) -> u64 {
        // The echo server replies once per datagram of every burst.
        self.srv.dispatch(iter * MANAGED_BATCH as u64);
        let probe = self.probe.take();
        let addr = self.srv.addr;
        let driver = Rc::clone(self.rt.driver());
        let probe = self.rt.drive(async move {
          let probe = udp_probe(probe, NetCore::new(driver), $tag);
          let mut buf = vec![0x44_u8; MSG];
          for _ in 0..iter {
            for _ in 0..MANAGED_BATCH {
              let (res, back) = probe.send_to(buf, addr).await;
              res.expect($send_msg);
              buf = back;
            }
            $recv(&probe, &mut buf).await;
          }
          probe
        });
        self.srv.wait();
        self.probe = Some(probe);
        // One iteration is one burst of `MANAGED_BATCH` datagrams.
        iter * MANAGED_BATCH as u64
      }
    }
  };
}

udp_burst_case!(
  /// Managed receive into pooled blocks over repeated bursts.
  ///
  /// The receive side is what the row measures: on the `io_uring` backend the
  /// managed form is served by the socket's multishot `recvmsg` entry, so one
  /// armed submission keeps delivering while the burst drains, while the
  /// classic row submits one receive per datagram. Both rows share one echo
  /// server, one datagram size and the same burst, so the difference is the
  /// receive cost.
  UdpManaged,
  "hio-managed",
  "bind managed probe",
  "managed probe send_to",
  recv_managed_burst
);

udp_burst_case!(
  /// Classic receive into a caller buffer over repeated bursts.
  UdpClassic,
  "hio-classic",
  "bind classic probe",
  "classic probe send_to",
  recv_classic_burst
);

/// Bytes one echoed batch stages before it is handed to `send_batch`.
const BATCH_BYTE: usize = BATCH_PKT * MSG;

// One batch must fit the receive and send tables the batch API exposes, and a
// receive that would publish past the last slot is a protocol violation rather
// than a truncation.
const _: () = assert!(BATCH_PKT <= BATCH_CAP);

/// Payload every client datagram carries, shared by the whole burst.
///
/// The payload is `'static`, so a round queues slices of it instead of owning
/// one heap buffer per datagram and the send batch allocates nothing.
static BATCH_PAYLOAD: [u8; MSG] = [0x55_u8; MSG];

/// Empty receive polls tolerated before a lockstep handoff declares a lost
/// datagram instead of spinning forever.
const SPIN_LIMIT: usize = 1 << 12;

/// Sixty-four-datagram batches exchanged between two bound sockets.
///
/// Both sockets live on the case runtime, so the scene measures one thread
/// against the two threads of the `std` row. One round is one `sendmmsg` plus
/// one `recvmmsg` per side; a dedicated server thread only added a cross-thread
/// handoff per round (issue 206). A side that finds nothing to receive yields to
/// the peer instead of parking on the driver, because the peer runs on this same
/// thread and the protocol is lockstep: a round therefore never enters the ring.
/// The two sockets, both receive batches, both send batches and the echo staging
/// block persist across batches, so a steady round performs no heap allocation:
/// the client queues shared static payloads and the echo copies what it received
/// into the staging block instead of allocating one `Vec` per datagram.
struct UdpBatch64 {
  /// Runtime that drives both ends.
  rt: HioRt,
  /// Echo socket reused across batches.
  echo: Option<UdpSock<PlatDriver>>,
  /// Client socket reused across batches.
  probe: Option<UdpSock<PlatDriver>>,
  /// Address the probe sends to.
  addr: SocketAddr,
  /// Staging block the echo copies datagrams into before sending them back.
  stage: Option<&'static mut [u8]>,
  /// Receive slots of the echo side, allocated once.
  recv_echo: Option<UdpRecvBatch<Box<[u8; MSG]>>>,
  /// Receive slots of the probe side, allocated once.
  recv_probe: Option<UdpRecvBatch<Box<[u8; MSG]>>>,
  /// Send queue of the echo side, allocated once.
  send_echo: Option<UdpSendBatch<&'static [u8]>>,
  /// Send queue of the probe side, allocated once.
  send_probe: Option<UdpSendBatch<&'static [u8]>>,
}

impl UdpBatch64 {
  /// Binds both sockets on the case runtime.
  fn new() -> Self {
    let rt = HioRt::new();
    let driver = Rc::clone(rt.driver());
    let (echo, probe, addr) = rt.drive(async move {
      let core = NetCore::new(driver);
      let echo = UdpSock::bind(core.clone(), LOOPBACK).expect("bind udp batch server");
      let addr = echo.local_addr().expect("udp batch server addr");
      let probe = UdpSock::bind(core, LOOPBACK).expect("bind udp batch probe");
      (echo, probe, addr)
    });
    Self {
      rt,
      echo: Some(echo),
      probe: Some(probe),
      addr,
      stage: Some(Box::leak(vec![0_u8; BATCH_BYTE].into_boxed_slice())),
      recv_echo: Some(UdpRecvBatch::with_buf_li(batch_slot_li())),
      recv_probe: Some(UdpRecvBatch::with_buf_li(batch_slot_li())),
      send_echo: Some(UdpSendBatch::with_capacity(BATCH_PKT)),
      send_probe: Some(UdpSendBatch::with_capacity(BATCH_PKT)),
    }
  }
}

/// Builds one receive table of fixed-size boxes.
///
/// A boxed array decomposes into a thin pointer token, so the batch rebuilds its
/// slots in place instead of moving one owner token per slot through a second
/// heap table.
#[expect(
  clippy::vec_box,
  reason = "a fixed-size boxed array is the fixed-capacity slot type, and its raw token stays a thin pointer"
)]
fn batch_slot_li() -> Vec<Box<[u8; MSG]>> {
  (0..BATCH_PKT).map(|_| Box::new([0_u8; MSG])).collect()
}

impl SyncCase for UdpBatch64 {
  const NAME: &'static str = "hio";
  fn profile_meta(&self) -> Option<ProfileMeta> {
    Some(self.rt.profile_meta())
  }
  fn run(&mut self, iter: u64) -> u64 {
    let echo = self.echo.take().expect("udp batch echo");
    let probe = self.probe.take().expect("udp batch probe");
    let stage = self.stage.take().expect("udp batch stage");
    let recv_echo = self.recv_echo.take().expect("udp batch echo slots");
    let recv_probe = self.recv_probe.take().expect("udp batch probe slots");
    let send_echo = self.send_echo.take().expect("udp batch echo queue");
    let send_probe = self.send_probe.take().expect("udp batch probe queue");
    let addr = self.addr;
    let (echo, probe, stage, recv_echo, recv_probe, send_echo, send_probe) =
      self.rt.drive(async move {
        let srv = async move {
          let mut recv = recv_echo;
          let mut send = send_echo;
          let base = stage.as_mut_ptr();
          for _ in 0..iter {
            let mut got = 0_usize;
            let mut idle = 0_usize;
            while got < BATCH_PKT {
              match echo.try_recv_batch(&mut recv) {
                Some(Ok(cnt)) => {
                  assert!(cnt > 0, "udp batch server received nothing");
                  assert!(got + cnt <= BATCH_PKT, "udp batch server overran the round");
                  idle = 0;
                  for idx in 0..cnt {
                    let (pkt, meta) = recv.pkt(idx).expect("udp batch slot");
                    let off = (got + idx) * MSG;
                    // SAFETY: `got + idx < BATCH_PKT` bounds the staging cell, and
                    // the receive batch owns a distinct allocation from the
                    // staging block, so the copy never overlaps.
                    unsafe { copy_nonoverlapping(pkt.as_ptr(), base.add(off), pkt.len()) };
                    // SAFETY: the cell is initialized by the copy above, stays in
                    // the leaked staging block for the process lifetime, and is
                    // not written again until the batch that borrows it is
                    // dropped.
                    let echoed = unsafe { from_raw_parts(base.add(off).cast_const(), pkt.len()) };
                    send.push(echoed, meta.addr).expect("udp batch push");
                  }
                  got += cnt;
                }
                Some(Err(err)) => panic!("udp batch server recv: {err:?}"),
                // The peer runs on this thread; one yield lets it queue the burst
                // instead of parking this side on the driver.
                None => {
                  idle += 1;
                  assert!(idle < SPIN_LIMIT, "udp batch server made no progress");
                  hio::yield_now().await;
                }
              }
            }
            let mut left = BATCH_PKT;
            while left > 0 {
              let (res, batch) = echo.send_batch(send).await;
              send = batch;
              let sent = res.expect("udp batch server send");
              assert!(sent > 0, "udp batch server send made no progress");
              // The kernel accepted the prefix; dropping it keeps only the tail
              // queued, so a partial send is retried instead of panicking.
              send.drain_front(sent);
              left -= sent;
            }
          }
          (echo, stage, recv, send)
        };
        let cli = async move {
          let mut recv = recv_probe;
          let mut send = send_probe;
          for _ in 0..iter {
            for _ in 0..BATCH_PKT {
              send.push(&BATCH_PAYLOAD[..], addr).expect("udp batch push");
            }
            let mut left = BATCH_PKT;
            while left > 0 {
              let (res, batch) = probe.send_batch(send).await;
              send = batch;
              let sent = res.expect("udp batch probe send");
              assert!(sent > 0, "udp batch probe send made no progress");
              send.drain_front(sent);
              left -= sent;
            }
            let mut got = 0_usize;
            let mut byte = 0_usize;
            let mut idle = 0_usize;
            while got < BATCH_PKT {
              match probe.try_recv_batch(&mut recv) {
                Some(Ok(cnt)) => {
                  assert!(cnt > 0, "udp batch probe received nothing");
                  assert!(got + cnt <= BATCH_PKT, "udp batch probe overran the round");
                  idle = 0;
                  for idx in 0..cnt {
                    let (pkt, _) = recv.pkt(idx).expect("udp batch slot");
                    byte += pkt.len();
                  }
                  got += cnt;
                }
                Some(Err(err)) => panic!("udp batch probe recv: {err:?}"),
                // Yield to the echo task instead of parking on the driver; both
                // ends share this runtime, so the reply is queued by the time the
                // task is polled again.
                None => {
                  idle += 1;
                  assert!(idle < SPIN_LIMIT, "udp batch probe made no progress");
                  hio::yield_now().await;
                }
              }
            }
            assert_eq!(byte, BATCH_PKT * MSG, "udp batch payload");
          }
          (probe, recv, send)
        };
        let ((echo, stage, recv_echo, send_echo), (probe, recv_probe, send_probe)) =
          hio::join(srv, cli).await;
        (
          echo, probe, stage, recv_echo, recv_probe, send_echo, send_probe,
        )
      });
    self.echo = Some(echo);
    self.probe = Some(probe);
    self.stage = Some(stage);
    self.recv_echo = Some(recv_echo);
    self.recv_probe = Some(recv_probe);
    self.send_echo = Some(send_echo);
    self.send_probe = Some(send_probe);
    iter * BATCH_PKT as u64
  }
}

/// Unix domain bulk stream through one drained connection.
///
/// Both endpoints share the case runtime. A bulk transfer wakes the peer once
/// per socket-buffer refill, so a dedicated server thread would time the
/// cross-core handoff instead of the transport; the async peer harnesses that
/// report this scene drive both ends on one thread as well. The two connections
/// persist across batches; the listener only covers the first accept.
#[cfg(unix)]
struct Uds64k {
  /// Runtime owning the listener, the client and the server task.
  rt: HioRt,
  /// Listener bound for the first batch, closed once the peer connects.
  listener: Option<UnixListener<PlatDriver>>,
  /// Client connection reused across batches.
  sock: Option<UnixStream<PlatDriver>>,
  /// Server connection reused across batches.
  srv_sock: Option<UnixStream<PlatDriver>>,
  /// Socket path removed when the case drops.
  path: PathBuf,
}

#[cfg(unix)]
impl Uds64k {
  /// Builds the case and binds its listener.
  fn new() -> Self {
    let rt = HioRt::new();
    let path = uds_path("hio");
    let _ = remove_file(&path);
    let driver = Rc::clone(rt.driver());
    let bind_path = path.clone();
    let listener = rt.drive(async move {
      UnixListener::bind(NetCore::new(driver), &bind_path).expect("bind uds server")
    });
    Self {
      rt,
      listener: Some(listener),
      sock: None,
      srv_sock: None,
      path,
    }
  }
}

#[cfg(unix)]
impl Drop for Uds64k {
  fn drop(&mut self) {
    // The harness owns the case outside `run`, so this never re-enters a runtime
    // that is already driving.
    let sock = self.sock.take();
    let srv_sock = self.srv_sock.take();
    let listener = self.listener.take();
    self.rt.drive(async move {
      if let Some(sock) = srv_sock {
        let _ = sock.close().await;
      }
      if let Some(sock) = sock {
        let _ = sock.close().await;
      }
      if let Some(listener) = listener {
        let _ = listener.close().await;
      }
    });
    let _ = remove_file(&self.path);
  }
}

#[cfg(unix)]
impl SyncCase for Uds64k {
  const NAME: &'static str = "hio";
  fn profile_meta(&self) -> Option<ProfileMeta> {
    Some(self.rt.profile_meta())
  }
  fn run(&mut self, _iter: u64) -> u64 {
    let sock = self.sock.take();
    let srv_sock = self.srv_sock.take();
    let listener = self.listener.take();
    let path = &self.path;
    let driver = Rc::clone(self.rt.driver());
    let (sock, srv_sock, moved) = self.rt.drive(async move {
      // Accept on the first batch from the server task, so the client below
      // can connect while this task is parked in `accept`.
      let server = hio::spawn_local(async move {
        let mut srv_sock = match srv_sock {
          Some(sock) => sock,
          None => {
            let listener = listener.expect("uds listener");
            let sock = listener.accept().await.expect("uds accept");
            let _ = listener.close().await;
            sock
          }
        };
        let mut buf = vec![0_u8; CHUNK];
        let mut left = TOTAL;
        while left > 0 {
          let (res, back) = AsyncReadRent::read(&mut srv_sock, buf).await;
          let got = res.expect("uds server read");
          assert!(got > 0, "unexpected EOF in uds pipe");
          buf = back;
          black_box(&buf[..got]);
          left -= got as u64;
        }
        srv_sock
      });
      let mut sock = match sock {
        Some(sock) => sock,
        None => UnixStream::connect(NetCore::new(driver), path)
          .await
          .expect("uds connect"),
      };
      let mut buf = vec![0x44_u8; CHUNK];
      let mut moved = 0_u64;
      for _ in 0..TOTAL / CHUNK as u64 {
        let (res, back) = sock.write_all(buf).await;
        res.expect("uds write_all");
        buf = back;
        moved += CHUNK as u64;
      }
      let srv_sock = server.await.expect("uds server task");
      (sock, srv_sock, moved)
    });
    self.sock = Some(sock);
    self.srv_sock = Some(srv_sock);
    moved
  }
}

/// Upper bound of the mesh worker pairs.
const MESH_CORE_MAX: usize = 4;
/// Scene of the multi-core echo mesh.
const SCENE_MESH: &str = "net/tcp_echo_mesh";

/// One runtime thread per side of every mesh pair.
struct EchoMesh {
  /// Number of client/server pairs.
  core_cnt: usize,
}

impl EchoMesh {
  /// Builds the scene over the detected core count.
  fn new() -> Self {
    Self {
      core_cnt: Self::pair_cnt(),
    }
  }

  /// Client/server pairs this host runs, capped by [`MESH_CORE_MAX`].
  fn pair_cnt() -> usize {
    available_parallelism()
      .map_or(1, usize::from)
      .min(MESH_CORE_MAX)
  }
}

impl SyncCase for EchoMesh {
  const NAME: &'static str = "hio";
  fn profile_meta(&self) -> Option<ProfileMeta> {
    None
  }
  fn run(&mut self, iter: u64) -> u64 {
    let mut rx_li = Vec::with_capacity(self.core_cnt);
    let mut srv_li = Vec::with_capacity(self.core_cnt);
    for _ in 0..self.core_cnt {
      let (addr_tx, addr_rx) = sync_channel::<SocketAddr>(1);
      rx_li.push(addr_rx);
      srv_li.push(thread::spawn(move || {
        let rt = Runtime::new().expect("mesh server runtime");
        let driver = Rc::clone(rt.driver());
        rt.block_on(async move {
          let listener =
            TcpListener::bind(NetCore::new(driver), LOOPBACK).expect("bind mesh server");
          let _ = addr_tx.send(listener.local_addr().expect("mesh server addr"));
          let (mut sock, _) = listener.accept().await.expect("mesh accept");
          sock.set_nodelay(true).expect("mesh server nodelay");
          let mut buf = vec![0_u8; MSG];
          for _ in 0..iter {
            let (res, back) = sock.read_exact(buf).await;
            res.expect("mesh server read");
            let (res, back) = sock.write_all(back).await;
            res.expect("mesh server write");
            buf = back;
          }
          let _ = sock.close().await;
          let _ = listener.close().await;
        });
      }));
    }
    let mut cli_li = Vec::with_capacity(self.core_cnt);
    for addr_rx in rx_li {
      let addr = addr_rx.recv().expect("mesh server port");
      cli_li.push(thread::spawn(move || {
        let rt = Runtime::new().expect("mesh client runtime");
        let driver = Rc::clone(rt.driver());
        rt.block_on(async move {
          let core = NetCore::new(driver);
          let mut sock = TcpStream::connect(core, addr).await.expect("mesh connect");
          sock.set_nodelay(true).expect("mesh client nodelay");
          let mut buf = vec![0x61_u8; MSG];
          for _ in 0..iter {
            let (res, back) = sock.write_all(buf).await;
            res.expect("mesh client write");
            let (res, back) = sock.read_exact(back).await;
            res.expect("mesh client read");
            buf = back;
          }
          black_box(buf.as_init());
          let _ = sock.close().await;
        });
      }));
    }
    for handle in cli_li {
      handle.join().expect("mesh client thread");
    }
    for handle in srv_li {
      handle.join().expect("mesh server thread");
    }
    iter * self.core_cnt as u64
  }
}

/// Registers the `hio` network scenes.
pub fn reg(reg: &mut Registry) {
  // Both ends of every single-runtime scene share one thread.
  reg.set_meta(hio_meta(1));
  let msg_unit = || vec![("msg_b", MSG as u64)];
  reg.sync(SCENE_ECHO, Work::Op, msg_unit(), Echo64::new);
  // Explicit presets and NAPI are comparison rows of the same scene. Their
  // implementation tags keep them out of the default average, while the row
  // meta records the effective profile the preset settled on.
  reg.sync(SCENE_ECHO, Work::Op, msg_unit(), Echo64Latency::new);
  reg.sync(SCENE_ECHO, Work::Op, msg_unit(), Echo64Throughput::new);
  reg.sync(SCENE_ECHO, Work::Op, msg_unit(), Echo64LowMemory::new);
  // The NAPI probe builds a runtime, so only run it when the registry is
  // measuring this host; otherwise record the row with the stamped reason.
  if reg.is_available() {
    match HioRt::with_napi() {
      Ok(rt) => {
        reg.sync(SCENE_ECHO, Work::Op, msg_unit(), move || {
          Echo64Napi::new(rt)
        });
      }
      Err(reason) => {
        reg.skip(SCENE_ECHO, Echo64Napi::NAME, Work::Op, msg_unit(), reason);
      }
    }
  } else {
    let reason = reg.skip_reason();
    reg.skip(SCENE_ECHO, Echo64Napi::NAME, Work::Op, msg_unit(), reason);
  }
  reg.sync_once(
    "net/tcp_pipe_64k",
    Work::Byte,
    vec![("chunk_b", CHUNK as u64), ("total_b", TOTAL)],
    Pipe64k::new,
  );
  reg.sync("net/tcp_conn_rate", Work::Op, Vec::new(), ConnRate::new);
  reg.sync("net/udp_pingpong", Work::Op, msg_unit(), UdpPing::new);
  // Managed pooled receive against the classic caller-buffer receive on one
  // echo server: the pair isolates the receive-path cost, and on `io_uring`
  // the managed form is the activated multishot entry. Both clients run on the
  // case thread while the shared echo server owns a second thread.
  reg.set_meta(hio_meta(2));
  let managed_unit = || vec![("msg_b", MSG as u64), ("batch", MANAGED_BATCH as u64)];
  reg.sync(
    SCENE_UDP_MANAGED,
    Work::Msg,
    managed_unit(),
    UdpManaged::new,
  );
  reg.sync(
    SCENE_UDP_MANAGED,
    Work::Msg,
    managed_unit(),
    UdpClassic::new,
  );
  // The 64-connection echo keeps its client on the case thread and its server
  // on one dedicated runtime thread.
  reg.set_meta(hio_meta(2));
  reg.sync(
    SCENE_MULTI,
    Work::Op,
    vec![("msg_b", MSG as u64), ("conn", MULTI_CONN as u64)],
    EchoMulti64::new,
  );
  // The proxy drives all three ends on the case runtime.
  reg.set_meta(hio_meta(1));
  reg.sync(
    SCENE_PROXY,
    Work::Op,
    vec![("msg_b", PROXY_CHUNK as u64)],
    TcpProxy4k::new,
  );
  // Every mesh pair starts one client thread and one server thread.
  reg.set_meta(hio_meta(2 * EchoMesh::pair_cnt() as u64));
  reg.sync(
    SCENE_MESH,
    Work::Op,
    vec![("msg_b", MSG as u64), ("pair", MESH_CORE_MAX as u64)],
    EchoMesh::new,
  );
  reg.set_meta(hio_meta(1));
  reg.sync(
    SCENE_UDP_BATCH,
    Work::Msg,
    vec![("msg_b", MSG as u64), ("batch", BATCH_PKT as u64)],
    UdpBatch64::new,
  );
  #[cfg(unix)]
  reg.sync_once(
    "net/uds_echo_64k",
    Work::Byte,
    vec![("chunk_b", CHUNK as u64), ("total_b", TOTAL)],
    Uds64k::new,
  );
}
