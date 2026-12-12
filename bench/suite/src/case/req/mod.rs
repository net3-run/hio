//! HTTP keep-alive scenes pitting `hio::req` against `reqwest` and `hyper`.
//!
//! One persistent loopback server answers every request with a fixed body on a
//! reused HTTP/1.1 connection, so the rows measure request framing, pooling and
//! the per-request client cost rather than connection setup. The server thread
//! starts once per case and stays outside every timed batch; the async
//! `reqwest` and `hyper` clients share the same plain and TLS transports.

use std::{
  hint::black_box,
  io::{self, Read, Write},
  net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
  },
  thread::{self, JoinHandle},
  time::Duration,
};

#[cfg(feature = "bench-hyper")]
use bytes::Bytes;
use hio::req::{AlpnPolicy, Client as HioClient};
#[cfg(feature = "bench-hyper")]
use http_body_util::{BodyExt, Empty};
#[cfg(feature = "bench-hyper")]
use hyper::{
  Request,
  client::conn::http1 as hyper_http1,
  header::HOST as HOST_HEADER,
  rt::{Read as HyperRead, Write as HyperWrite},
};
#[cfg(feature = "bench-hyper")]
use hyper_util::rt::TokioIo;
use reqwest::Client as RivalClient;
#[cfg(feature = "bench-hyper")]
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ServerConfig, ServerConnection, StreamOwned};
#[cfg(feature = "bench-hyper")]
use tokio::net::TcpStream as TokioTcpStream;
use tokio::{
  runtime::{Builder as TokioBuilder, Runtime as TokioRuntime},
  task::{LocalSet, spawn_local},
};
#[cfg(feature = "bench-hyper")]
use tokio_rustls::TlsConnector;

use super::cert::{self, CertOpt};
#[cfg(feature = "bench-hyper")]
use crate::lib_meta::{META_HYPER_CT, META_HYPER_MT};
use crate::{
  ProfileMeta, Registry, RowMeta,
  base::{SyncCase, Work},
  lib_meta::{META_REQWEST, hio_req_meta},
  rt::hio_rt::HioRt,
};

/// Request target every scene asks for.
const PATH: &str = "/probe";
/// Body of the small-response scenes.
const BODY: &[u8] = b"ok";
/// Body of the large-response scene.
const BODY_LARGE_BYTE: usize = 64 * 1024;
/// Status every measured request must answer with.
const STATUS_OK: u16 = 200;
/// Header terminator searched for by the server state machine.
const HEAD_END: &[u8; 4] = b"\r\n\r\n";
/// Loopback address every listener binds to.
const HOST: Ipv4Addr = Ipv4Addr::LOCALHOST;
/// Per-socket read and write deadline, so a broken peer never parks a handler.
const IO_TIMEOUT: Duration = Duration::from_secs(5);
/// ALPN protocol both peers negotiate.
const ALPN: &[u8] = b"http/1.1";
/// Connections driven concurrently by the concurrent scene.
const CONCURRENT: u64 = 16;
/// Idle poll of the accept loop while waiting for a stop request.
const STOP_POLL: Duration = Duration::from_millis(1);

/// Transport a scene runs on.
#[derive(Clone, Copy)]
enum Wire {
  /// Plain HTTP/1.1.
  Http,
  /// TLS wrapped HTTP/1.1.
  Https,
}

impl Wire {
  /// URL scheme of this transport.
  const fn scheme(self) -> &'static str {
    match self {
      Self::Http => "http",
      Self::Https => "https",
    }
  }
}

/// Client and server side of the self-signed TLS pair shared by an HTTPS scene.
struct TlsPair {
  /// Configuration handed to both clients.
  client: ClientConfig,
  /// Configuration the server handlers terminate with.
  server: Arc<ServerConfig>,
}

/// Persistent loopback server of one scene.
///
/// The listener and its accept thread start once per case and stay outside the
/// timed region. Every accepted connection is served by its own detached
/// handler thread, so concurrent clients never queue behind one another.
struct Server {
  /// Base URL of the scene, ending after the port.
  base: String,
  /// TLS material of an HTTPS scene.
  tls: Option<TlsPair>,
  /// Address the stop wake-up connects to.
  addr: SocketAddr,
  /// Set by [`Drop`] to stop the accept loop and its handlers.
  stop: Arc<AtomicBool>,
  /// Accept thread, joined when the case drops.
  join: Option<JoinHandle<()>>,
}

impl Server {
  /// Binds one loopback listener, starts its accept thread and prepares TLS.
  fn new(wire: Wire, body_byte: usize) -> Self {
    let listener = TcpListener::bind((HOST, 0)).expect("bind request scene listener");
    let addr = listener.local_addr().expect("request scene addr");
    let tls = matches!(wire, Wire::Https).then(tls_pair);
    let stop = Arc::new(AtomicBool::new(false));
    let response = Arc::new(response_of(body_byte));
    let handler_tls = tls.as_ref().map(|tls| Arc::clone(&tls.server));
    let handler_stop = Arc::clone(&stop);
    let join = thread::spawn(move || {
      listener
        .set_nonblocking(true)
        .expect("request listener nonblocking");
      while !handler_stop.load(Ordering::Relaxed) {
        match listener.accept() {
          Ok((sock, _)) => {
            // macOS and the other BSDs let an accepted socket inherit the
            // listener's `O_NONBLOCK`, while Linux does not. The handler pump
            // relies on a blocking read bounded by `SO_RCVTIMEO`, so the
            // inherited flag has to be cleared on every platform.
            sock
              .set_nonblocking(false)
              .expect("request handler blocking");
            let response = Arc::clone(&response);
            let tls = handler_tls.clone();
            let stop = Arc::clone(&handler_stop);
            thread::spawn(move || serve(sock, tls, response, stop));
          }
          Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
            thread::sleep(STOP_POLL);
          }
          Err(_) => break,
        }
      }
    });
    Self {
      base: format!("{}://{HOST}:{}", wire.scheme(), addr.port()),
      tls,
      addr,
      stop,
      join: Some(join),
    }
  }
}

impl Drop for Server {
  fn drop(&mut self) {
    self.stop.store(true, Ordering::Relaxed);
    let _ = TcpStream::connect(self.addr);
    if let Some(join) = self.join.take() {
      let _ = join.join();
    }
  }
}

/// Builds one complete response with a fixed-length body.
fn response_of(body_byte: usize) -> Vec<u8> {
  let mut out =
    format!("HTTP/1.1 200 OK\r\nContent-Length: {body_byte}\r\nContent-Type: text/plain\r\n\r\n")
      .into_bytes();
  out.resize(out.len() + body_byte, b'o');
  out
}

/// Builds one self-signed certificate pair trusted by both clients.
fn tls_pair() -> TlsPair {
  // The fixture certificate carries the loopback IP SAN, so the URL passes
  // hostname verification without a host table.
  let pair = cert::build(CertOpt {
    alpn: Some(ALPN),
    tls13_only: false,
    resume: false,
  });
  TlsPair {
    client: pair.client,
    server: pair.server,
  }
}

/// Serves one accepted connection until the peer closes or the case stops.
fn serve(
  mut sock: TcpStream,
  tls: Option<Arc<ServerConfig>>,
  response: Arc<Vec<u8>>,
  stop: Arc<AtomicBool>,
) {
  let _ = sock.set_nodelay(true);
  let _ = sock.set_read_timeout(Some(IO_TIMEOUT));
  let _ = sock.set_write_timeout(Some(IO_TIMEOUT));
  match tls {
    Some(cfg) => {
      let Ok(conn) = ServerConnection::new(cfg) else {
        return;
      };
      let mut stream = StreamOwned::new(conn, sock);
      pump(&mut stream, &response, &stop);
      stream.conn.send_close_notify();
      let _ = stream.flush();
    }
    None => pump(&mut sock, &response, &stop),
  }
}

/// Reads requests and writes one response each until the peer closes.
fn pump<S: Read + Write>(sock: &mut S, response: &[u8], stop: &AtomicBool) {
  let mut buf = Vec::with_capacity(256);
  let mut scratch = [0_u8; 512];
  while !stop.load(Ordering::Relaxed) {
    let end = loop {
      if let Some(end) = head_end(&buf) {
        break end;
      }
      match sock.read(&mut scratch) {
        Ok(0) => return,
        Ok(cnt) => buf.extend_from_slice(&scratch[..cnt]),
        Err(err)
          if matches!(
            err.kind(),
            io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
          ) =>
        {
          if err.kind() == io::ErrorKind::Interrupted {
            continue;
          }
          return;
        }
        Err(_) => return,
      }
    };
    buf.drain(..end);
    if sock.write_all(response).is_err() || sock.flush().is_err() {
      return;
    }
  }
}

/// Position just past the header terminator, or `None` while it is incomplete.
fn head_end(buf: &[u8]) -> Option<usize> {
  buf
    .windows(HEAD_END.len())
    .position(|win| win == HEAD_END)
    .map(|pos| pos + HEAD_END.len())
}

/// `hio::req` driver over one scene transport.
struct HioCase {
  /// Persistent request server.
  srv: Server,
  /// Real OS driver runtime the client runs on.
  rt: HioRt,
  /// Client rebuilt before every timed batch so no connection outlives its
  /// server handlers.
  client: Option<HioClient>,
  /// Requests fired concurrently by one batch.
  concurrent: u64,
  /// Body length every request must receive.
  body_byte: usize,
  /// Whether the row reports bytes rather than request count.
  byte_work: bool,
}

impl HioCase {
  /// Creates one case and its runtime.
  fn new(wire: Wire, body_byte: usize, concurrent: u64, byte_work: bool) -> Self {
    Self {
      srv: Server::new(wire, body_byte),
      rt: HioRt::new(),
      client: None,
      concurrent,
      body_byte,
      byte_work,
    }
  }

  /// Builds the request client of the scene transport.
  fn build(&self) -> HioClient {
    let mut builder = HioClient::builder(Rc::clone(self.rt.driver()));
    if let Some(tls) = &self.srv.tls {
      builder = builder
        .with_tls_cfg(tls.client.clone())
        .with_alpn(AlpnPolicy::Http1Only);
    }
    builder.build().expect("hio request client")
  }
}

impl SyncCase for HioCase {
  const NAME: &'static str = "hio-req";

  fn prep(&mut self) {
    self.client = Some(self.build());
  }

  fn profile_meta(&self) -> Option<ProfileMeta> {
    Some(self.rt.profile_meta())
  }

  fn run(&mut self, iter: u64) -> u64 {
    let client = self.client.as_ref().expect("client built by prep").clone();
    let url = format!("{}{PATH}", self.srv.base);
    let concurrent = self.concurrent;
    let body_byte = self.body_byte;
    let byte_work = self.byte_work;
    let rt = &self.rt;
    rt.drive(async move {
      let share = (iter / concurrent).max(1);
      let total = share * concurrent;
      if concurrent == 1 {
        let got = hio_batch(client, &url, total, body_byte).await;
        black_box(got);
        return if byte_work {
          total * body_byte as u64
        } else {
          total
        };
      }
      // The tasks outlive this scope, so they share one refcounted target
      // instead of taking an owned copy each.
      let url = Rc::<str>::from(url);
      let mut handle_li = Vec::with_capacity(concurrent as usize);
      for _ in 0..concurrent {
        let client = client.clone();
        let url = Rc::clone(&url);
        handle_li.push(hio::spawn_local(async move {
          hio_batch(client, &url, share, body_byte).await
        }));
      }
      let mut got = 0_usize;
      for handle in handle_li {
        got += handle.await.expect("hio concurrent request task");
      }
      black_box(got);
      if byte_work {
        total * body_byte as u64
      } else {
        total
      }
    })
  }
}

/// Sends `iter` keep-alive requests and returns the received body bytes.
///
/// The target is lent to the client as a `&str`, which it stores as
/// `Cow::Borrowed`, so the per-request loop copies no URL text. Only the
/// request head and buffer handling allocate inside the timed loop.
async fn hio_batch(client: HioClient, url: &str, iter: u64, body_byte: usize) -> usize {
  let mut got = 0_usize;
  for _ in 0..iter {
    let resp = client.get(url).send().await.expect("hio request send");
    assert_eq!(resp.status().as_u16(), STATUS_OK, "hio request status");
    let body = resp.into_buf().await.expect("hio request body");
    got += body.as_slice().len();
  }
  assert_eq!(got, iter as usize * body_byte, "hio request body");
  got
}

/// Asynchronous `reqwest` driver over one scene transport.
struct RivalCase {
  /// Persistent request server.
  srv: Server,
  /// Tokio runtime the async client needs.
  rt: TokioRuntime,
  /// Local task set of the client runtime.
  local: LocalSet,
  /// Client rebuilt before every timed batch.
  client: Option<RivalClient>,
  /// Requests fired concurrently by one batch.
  concurrent: u64,
  /// Body length every request must receive.
  body_byte: usize,
  /// Whether the row reports bytes rather than request count.
  byte_work: bool,
}

impl RivalCase {
  /// Creates one case with an unbuilt client, filled by the first `prep`.
  fn new(wire: Wire, body_byte: usize, concurrent: u64, byte_work: bool) -> Self {
    let mut builder = TokioBuilder::new_current_thread();
    builder.enable_all();
    Self {
      srv: Server::new(wire, body_byte),
      rt: builder.build().expect("reqwest runtime"),
      local: LocalSet::new(),
      client: None,
      concurrent,
      body_byte,
      byte_work,
    }
  }

  /// Builds the async client of the scene transport.
  fn build(&self) -> RivalClient {
    let mut builder = RivalClient::builder()
      .timeout(IO_TIMEOUT)
      .pool_max_idle_per_host(1);
    if let Some(tls) = &self.srv.tls {
      builder = builder.tls_backend_preconfigured(tls.client.clone());
    }
    builder.build().expect("reqwest client")
  }
}

impl SyncCase for RivalCase {
  const NAME: &'static str = "reqwest";

  fn prep(&mut self) {
    self.client = Some(self.build());
  }

  fn run(&mut self, iter: u64) -> u64 {
    let client = self.client.as_ref().expect("client built by prep").clone();
    let url = format!("{}{PATH}", self.srv.base);
    let concurrent = self.concurrent;
    let body_byte = self.body_byte;
    let byte_work = self.byte_work;
    self.local.block_on(&self.rt, async move {
      let share = (iter / concurrent).max(1);
      let total = share * concurrent;
      if concurrent == 1 {
        let got = rival_batch(client, &url, total, body_byte).await;
        black_box(got);
        return if byte_work {
          total * body_byte as u64
        } else {
          total
        };
      }
      // Same shared target as the `hio` arm, so both arms pay the same task
      // setup and only their per-request handling differs.
      let url = Rc::<str>::from(url);
      let mut handle_li = Vec::with_capacity(concurrent as usize);
      for _ in 0..concurrent {
        let client = client.clone();
        let url = Rc::clone(&url);
        handle_li.push(spawn_local(async move {
          rival_batch(client, &url, share, body_byte).await
        }));
      }
      let mut got = 0_usize;
      for handle in handle_li {
        got += handle.await.expect("reqwest concurrent task");
      }
      black_box(got);
      if byte_work {
        total * body_byte as u64
      } else {
        total
      }
    })
  }
}

/// Sends `iter` keep-alive requests through the async `reqwest` client.
///
/// `IntoUrl for &str` parses the text into an owned `Url` on every request, so
/// this arm allocates once per iteration for the target while the `hio` arm
/// only borrows it. That parse is part of the client's real per-request work
/// and is left in the timed window; it is not a benchmark artefact.
async fn rival_batch(client: RivalClient, url: &str, iter: u64, body_byte: usize) -> usize {
  let mut got = 0_usize;
  for _ in 0..iter {
    let resp = client.get(url).send().await.expect("reqwest request send");
    assert_eq!(resp.status().as_u16(), STATUS_OK, "reqwest request status");
    got += resp.bytes().await.expect("reqwest request body").len();
  }
  assert_eq!(got, iter as usize * body_byte, "reqwest request body");
  got
}

/// Sends `iter` keep-alive requests over one hyper HTTP/1.1 connection.
#[cfg(feature = "bench-hyper")]
async fn hyper_batch<I>(io: I, authority: String, iter: u64, body_byte: usize) -> usize
where
  I: HyperRead + HyperWrite + Send + Unpin + 'static,
{
  let (mut sender, conn) = hyper_http1::handshake(io).await.expect("hyper handshake");
  // The task carries the connection error out instead of discarding it, so a
  // broken keep-alive path fails the case and not only the body checksum.
  let conn_task = tokio::spawn(conn);
  // A worker thread may not have polled the spawned connection. A request sent
  // before the first poll is rejected as "not ready".
  sender.ready().await.expect("hyper connection ready");
  let mut got = 0_usize;
  for _ in 0..iter {
    // Readiness is per request: the connection future publishes it again only
    // after it has drained the previous response.
    sender.ready().await.expect("hyper connection ready");
    let req = Request::builder()
      .method("GET")
      .uri(PATH)
      .header(HOST_HEADER, authority.as_str())
      .body(Empty::<Bytes>::new())
      .expect("hyper request");
    let resp = sender.send_request(req).await.expect("hyper request send");
    assert_eq!(resp.status().as_u16(), STATUS_OK, "hyper response status");
    let body = resp
      .into_body()
      .collect()
      .await
      .expect("hyper response body")
      .to_bytes();
    got += body.len();
  }
  drop(sender);
  conn_task
    .await
    .expect("hyper connection task")
    .expect("hyper connection");
  assert_eq!(got, iter as usize * body_byte, "hyper request body");
  got
}

/// `hyper` 1.x low level client on a tokio runtime of `MT` worker width.
///
/// The runtime is built once per case; current-thread and four-worker variants
/// keep the same protocol path so only the scheduler differs.
#[cfg(feature = "bench-hyper")]
struct HyperCase<const MT: bool> {
  /// Persistent request server.
  srv: Server,
  /// Tokio runtime the client and its connection tasks run on.
  rt: TokioRuntime,
  /// Requests fired concurrently by one batch.
  concurrent: u64,
  /// Body length every request must receive.
  body_byte: usize,
  /// Whether the row reports bytes rather than request count.
  byte_work: bool,
}

#[cfg(feature = "bench-hyper")]
impl<const MT: bool> HyperCase<MT> {
  /// Creates one case and the runtime of the requested worker width.
  fn new(wire: Wire, body_byte: usize, concurrent: u64, byte_work: bool) -> Self {
    let mut builder = if MT {
      let mut builder = TokioBuilder::new_multi_thread();
      builder.worker_threads(4);
      builder
    } else {
      TokioBuilder::new_current_thread()
    };
    builder.enable_all();
    Self {
      srv: Server::new(wire, body_byte),
      rt: builder.build().expect("hyper tokio runtime"),
      concurrent,
      body_byte,
      byte_work,
    }
  }

  /// Runs one timed batch of `iter` keep-alive requests.
  fn batch(&self, iter: u64) -> u64 {
    let tls = self.srv.tls.as_ref().map(|tls| tls.client.clone());
    let authority = self
      .srv
      .base
      .split_once("://")
      .map_or(self.srv.base.as_str(), |(_, rest)| rest)
      .to_owned();
    let server_name = ServerName::try_from(HOST.to_string()).expect("hyper server name");
    let concurrent = self.concurrent;
    let body_byte = self.body_byte;
    let byte_work = self.byte_work;
    self.rt.block_on(async move {
      let share = (iter / concurrent).max(1);
      let total = share * concurrent;
      let mut handle_li = Vec::with_capacity(concurrent as usize);
      for _ in 0..concurrent {
        let tls = tls.clone();
        let authority = authority.clone();
        let server_name = server_name.clone();
        handle_li.push(tokio::spawn(async move {
          let tcp = TokioTcpStream::connect(&authority)
            .await
            .expect("hyper tcp connect");
          let _ = tcp.set_nodelay(true);
          match tls {
            Some(cfg) => {
              let stream = TlsConnector::from(Arc::new(cfg))
                .connect(server_name, tcp)
                .await
                .expect("hyper tls handshake");
              hyper_batch(TokioIo::new(stream), authority, share, body_byte).await
            }
            None => hyper_batch(TokioIo::new(tcp), authority, share, body_byte).await,
          }
        }));
      }
      let mut got = 0_usize;
      for handle in handle_li {
        got += handle.await.expect("hyper concurrent task");
      }
      black_box(got);
      if byte_work {
        total * body_byte as u64
      } else {
        total
      }
    })
  }
}

#[cfg(feature = "bench-hyper")]
impl SyncCase for HyperCase<false> {
  const NAME: &'static str = "hyper-ct";

  fn run(&mut self, iter: u64) -> u64 {
    self.batch(iter)
  }
}

#[cfg(feature = "bench-hyper")]
impl SyncCase for HyperCase<true> {
  const NAME: &'static str = "hyper-mt";

  fn run(&mut self, iter: u64) -> u64 {
    self.batch(iter)
  }
}

/// Registers the request scenes over plain HTTP and TLS.
pub fn reg(reg: &mut Registry) {
  // The `hio` rows select `io_uring` or `epoll` inside the runtime, so they
  // stay available on any Linux kernel; the async `reqwest` baseline and the
  // hyper client never need the ring either.
  reg.set_available(true);
  let small = || vec![("body_b", BODY.len() as u64), ("keep_alive", 1)];
  let large = || vec![("body_b", BODY_LARGE_BYTE as u64), ("keep_alive", 1)];
  let conc = || {
    vec![
      ("body_b", BODY.len() as u64),
      ("keep_alive", 1),
      ("conn", CONCURRENT),
    ]
  };
  reg.set_meta(hio_req_meta());
  reg.sync("req/http_keepalive", Work::Op, small(), || {
    HioCase::new(Wire::Http, BODY.len(), 1, false)
  });
  reg.sync("req/https_keepalive", Work::Op, small(), || {
    HioCase::new(Wire::Https, BODY.len(), 1, false)
  });
  reg.sync("req/http_concurrent_16", Work::Op, conc(), || {
    HioCase::new(Wire::Http, BODY.len(), CONCURRENT, false)
  });
  reg.sync("req/http_body_64k", Work::Byte, large(), || {
    HioCase::new(Wire::Http, BODY_LARGE_BYTE, 1, true)
  });
  reg.set_meta(META_REQWEST);
  reg.sync("req/http_keepalive", Work::Op, small(), || {
    RivalCase::new(Wire::Http, BODY.len(), 1, false)
  });
  reg.sync("req/https_keepalive", Work::Op, small(), || {
    RivalCase::new(Wire::Https, BODY.len(), 1, false)
  });
  reg.sync("req/http_concurrent_16", Work::Op, conc(), || {
    RivalCase::new(Wire::Http, BODY.len(), CONCURRENT, false)
  });
  reg.sync("req/http_body_64k", Work::Byte, large(), || {
    RivalCase::new(Wire::Http, BODY_LARGE_BYTE, 1, true)
  });
  // The low level protocol stack is a separate comparison row per tokio
  // runtime width; neither merges with the high level `reqwest` client.
  #[cfg(feature = "bench-hyper")]
  {
    reg.set_meta(META_HYPER_CT);
    reg.sync("req/http_keepalive", Work::Op, small(), || {
      HyperCase::<false>::new(Wire::Http, BODY.len(), 1, false)
    });
    reg.sync("req/https_keepalive", Work::Op, small(), || {
      HyperCase::<false>::new(Wire::Https, BODY.len(), 1, false)
    });
    reg.sync("req/http_concurrent_16", Work::Op, conc(), || {
      HyperCase::<false>::new(Wire::Http, BODY.len(), CONCURRENT, false)
    });
    reg.sync("req/http_body_64k", Work::Byte, large(), || {
      HyperCase::<false>::new(Wire::Http, BODY_LARGE_BYTE, 1, true)
    });
    reg.set_meta(META_HYPER_MT);
    reg.sync("req/http_keepalive", Work::Op, small(), || {
      HyperCase::<true>::new(Wire::Http, BODY.len(), 1, false)
    });
    reg.sync("req/https_keepalive", Work::Op, small(), || {
      HyperCase::<true>::new(Wire::Https, BODY.len(), 1, false)
    });
    reg.sync("req/http_concurrent_16", Work::Op, conc(), || {
      HyperCase::<true>::new(Wire::Http, BODY.len(), CONCURRENT, false)
    });
    reg.sync("req/http_body_64k", Work::Byte, large(), || {
      HyperCase::<true>::new(Wire::Http, BODY_LARGE_BYTE, 1, true)
    });
  }
  reg.set_meta(RowMeta::default());
}
