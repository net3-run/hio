//! Runtime-neutral network scene bodies.
//!
//! Every scene is written once over [`NetRt`], which names the runtime types,
//! the readiness/IO entry points and the spawn hook of one adapter. A runtime
//! module then only implements that trait, so the echo, drain, churn, ping,
//! UDP batch, multi-connection and proxy topologies cannot drift between the
//! libraries under comparison.
//!
//! Buffers move by value and come back beside the completion. That is the
//! completion-based calling convention of `compio` and `monoio`; the readiness
//! adapters take the same shape by handing the same `Vec` back, so the loop
//! recycles one buffer per role on every runtime instead of paying an
//! allocation per operation.

use core::fmt;
#[cfg(unix)]
use std::path::Path;
use std::{
  future::Future,
  hint::black_box,
  net::SocketAddr,
  pin::Pin,
  task::{Context, Poll},
};

use super::{BATCH_PKT, CHUNK, MSG, MULTI_CONN, PROXY_CHUNK, TOTAL};

/// Result a runtime's join future yields for a spawned scene task.
pub(crate) trait JoinOut {
  /// Panics when the spawned task failed, so a broken scene fails its row
  /// instead of leaving the peer waiting for a message that never arrives.
  fn join_ok(self);
}

impl<E: fmt::Debug> JoinOut for Result<(), E> {
  fn join_ok(self) {
    self.expect("scene task failed");
  }
}

/// Completion future that unwraps a runtime join result into `()`.
///
/// `tokio` and `compio` report a task panic or cancellation through their join
/// handle; the scene bodies await server tasks, so the failure must surface on
/// the driving thread where the harness records the row as skipped.
pub(crate) struct JoinUnwrap<F>(pub F);

impl<F: Future + Unpin> Future for JoinUnwrap<F>
where
  F::Output: JoinOut,
{
  type Output = ();

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
    Pin::new(&mut self.get_mut().0)
      .poll(cx)
      .map(JoinOut::join_ok)
  }
}

/// One runtime adapter over which every network scene is written.
///
/// The runtime handle is an associated type rather than a `&self`, so a scene
/// body stays a plain `'static` future that the adapter can drive itself.
pub(crate) trait NetRt: Sized + 'static {
  /// Implementation name stamped into the result row.
  const NAME: &'static str;
  /// Runtime handle the case owns between timed batches.
  type Rt: 'static;
  /// Listener of the TCP scenes.
  type TcpListener: 'static;
  /// Connected stream of the TCP scenes.
  type TcpStream: 'static;
  /// Datagram socket of the UDP scenes.
  type Udp: 'static;
  /// Completion handle of one spawned task.
  type Join: Future<Output = ()> + 'static;

  /// Builds one runtime handle.
  fn rt() -> Self::Rt;

  /// Drives one scene body to completion on `rt`.
  fn drive<F: Future<Output = u64> + 'static>(rt: &mut Self::Rt, fut: F) -> u64;

  /// Spawns one background task and returns a completion future.
  fn spawn(fut: impl Future<Output = ()> + 'static) -> Self::Join;

  /// Binds a loopback TCP listener.
  async fn bind_tcp() -> Self::TcpListener;

  /// Local address of a bound listener.
  fn tcp_addr(listener: &Self::TcpListener) -> SocketAddr;

  /// Accepts one connection.
  async fn accept_tcp(listener: &Self::TcpListener) -> Self::TcpStream;

  /// Connects to `addr`.
  async fn connect_tcp(addr: SocketAddr) -> Self::TcpStream;

  /// Enables or disables `TCP_NODELAY`.
  fn nodelay(stream: &Self::TcpStream, on: bool);

  /// Receives up to the buffer capacity.
  async fn read(stream: &mut Self::TcpStream, buf: Vec<u8>) -> (usize, Vec<u8>);

  /// Receives exactly the buffer capacity.
  async fn read_exact(stream: &mut Self::TcpStream, buf: Vec<u8>) -> (usize, Vec<u8>);

  /// Sends the whole buffer.
  async fn write_all(stream: &mut Self::TcpStream, buf: Vec<u8>) -> (usize, Vec<u8>);

  /// Binds a loopback UDP socket.
  async fn bind_udp() -> Self::Udp;

  /// Local address of a bound datagram socket.
  fn udp_addr(sock: &Self::Udp) -> SocketAddr;

  /// Sends `buf[..len]` to `to`, returning the recycled buffer.
  ///
  /// The readiness adapters send exactly `len` bytes. The completion adapters
  /// send the buffer's own contents, because their `IoBuf` only accepts owned
  /// buffers; every scene passes `len == buf.len()`, which their adapters
  /// assert.
  async fn udp_send(sock: &Self::Udp, buf: Vec<u8>, len: usize, to: SocketAddr)
  -> (usize, Vec<u8>);

  /// Receives one datagram, returning its length, sender and recycled buffer.
  async fn udp_recv(sock: &Self::Udp, buf: Vec<u8>) -> (usize, SocketAddr, Vec<u8>);
}

/// Unix domain extension of [`NetRt`], implemented only on unix hosts.
#[cfg(unix)]
pub(crate) trait NetUds: NetRt {
  /// Listener of the unix domain scenes.
  type UnixListener: 'static;
  /// Connected local stream.
  type UnixStream: 'static;

  /// Binds a listener at `path`.
  async fn bind_uds(path: &Path) -> Self::UnixListener;

  /// Accepts one local connection.
  async fn accept_uds(listener: &Self::UnixListener) -> Self::UnixStream;

  /// Connects to `path`.
  async fn connect_uds(path: &Path) -> Self::UnixStream;

  /// Receives up to the buffer capacity.
  async fn uds_read(stream: &mut Self::UnixStream, buf: Vec<u8>) -> (usize, Vec<u8>);

  /// Sends the whole buffer.
  async fn uds_write_all(stream: &mut Self::UnixStream, buf: Vec<u8>) -> (usize, Vec<u8>);

  /// Removes a bound socket file.
  fn unlink_uds(path: &Path);
}

/// Sequential request round trip over one echo connection.
pub(crate) async fn echo64<L: NetRt>(iter: u64) -> u64 {
  let listener = L::bind_tcp().await;
  let peer = L::tcp_addr(&listener);
  let server = L::spawn(async move {
    let mut sock = L::accept_tcp(&listener).await;
    L::nodelay(&sock, true);
    let mut buf = vec![0_u8; MSG];
    for _ in 0..iter {
      (_, buf) = L::read_exact(&mut sock, buf).await;
      (_, buf) = L::write_all(&mut sock, buf).await;
    }
  });
  let mut sock = L::connect_tcp(peer).await;
  L::nodelay(&sock, true);
  let mut buf = vec![0x11_u8; MSG];
  for _ in 0..iter {
    (_, buf) = L::write_all(&mut sock, buf).await;
    (_, buf) = L::read_exact(&mut sock, buf).await;
  }
  black_box(&buf);
  server.await;
  iter
}

/// Bulk one-way stream through one drained connection.
pub(crate) async fn pipe64k<L: NetRt>(_iter: u64) -> u64 {
  let listener = L::bind_tcp().await;
  let peer = L::tcp_addr(&listener);
  let server = L::spawn(async move {
    let mut sock = L::accept_tcp(&listener).await;
    L::nodelay(&sock, true);
    let mut buf = vec![0_u8; CHUNK];
    let mut left = TOTAL;
    while left > 0 {
      let (got, back) = L::read(&mut sock, buf).await;
      assert!(got > 0, "unexpected EOF in {} pipe", L::NAME);
      black_box(&back[..got]);
      left -= got as u64;
      buf = back;
    }
  });
  let mut sock = L::connect_tcp(peer).await;
  L::nodelay(&sock, true);
  let mut buf = vec![0x22_u8; CHUNK];
  for _ in 0..TOTAL / CHUNK as u64 {
    (_, buf) = L::write_all(&mut sock, buf).await;
  }
  server.await;
  TOTAL
}

/// Connect, one exchange and close, the churn scene.
pub(crate) async fn conn_rate<L: NetRt>(iter: u64) -> u64 {
  let listener = L::bind_tcp().await;
  let peer = L::tcp_addr(&listener);
  let server = L::spawn(async move {
    // One payload buffer serves every accepted connection.
    let mut buf = vec![0_u8; 1];
    for _ in 0..iter {
      let mut sock = L::accept_tcp(&listener).await;
      L::nodelay(&sock, true);
      (_, buf) = L::read_exact(&mut sock, buf).await;
      (_, buf) = L::write_all(&mut sock, buf).await;
    }
  });
  let mut buf = vec![7_u8; 1];
  for _ in 0..iter {
    let mut sock = L::connect_tcp(peer).await;
    L::nodelay(&sock, true);
    (_, buf) = L::write_all(&mut sock, buf).await;
    (_, buf) = L::read_exact(&mut sock, buf).await;
  }
  server.await;
  iter
}

/// UDP request round trip between two bound sockets.
pub(crate) async fn udp_ping<L: NetRt>(iter: u64) -> u64 {
  let probe = L::bind_udp().await;
  let echo = L::bind_udp().await;
  let echo_addr = L::udp_addr(&echo);
  let server = L::spawn(async move {
    let mut buf = vec![0_u8; MSG];
    for _ in 0..iter {
      let (got, from, back) = L::udp_recv(&echo, buf).await;
      (_, buf) = L::udp_send(&echo, back, got, from).await;
    }
  });
  let mut buf = vec![0x33_u8; MSG];
  for _ in 0..iter {
    (_, buf) = L::udp_send(&probe, buf, MSG, echo_addr).await;
    (_, _, buf) = L::udp_recv(&probe, buf).await;
  }
  black_box(&buf);
  server.await;
  iter
}

/// Unix domain bulk stream through one drained connection.
#[cfg(unix)]
pub(crate) async fn uds64k<L: NetUds>(_iter: u64) -> u64 {
  let path = super::uds_path(L::NAME);
  L::unlink_uds(&path);
  let listener = L::bind_uds(&path).await;
  let server = L::spawn(async move {
    let mut sock = L::accept_uds(&listener).await;
    let mut buf = vec![0_u8; CHUNK];
    let mut left = TOTAL;
    while left > 0 {
      let (got, back) = L::uds_read(&mut sock, buf).await;
      assert!(got > 0, "unexpected EOF in {} uds pipe", L::NAME);
      black_box(&back[..got]);
      left -= got as u64;
      buf = back;
    }
  });
  let mut sock = L::connect_uds(&path).await;
  let mut buf = vec![0x44_u8; CHUNK];
  for _ in 0..TOTAL / CHUNK as u64 {
    (_, buf) = L::uds_write_all(&mut sock, buf).await;
  }
  server.await;
  L::unlink_uds(&path);
  TOTAL
}

/// Sixty-four concurrent echo connections, one round trip each per iteration.
pub(crate) async fn echo_multi64<L: NetRt>(iter: u64) -> u64 {
  let listener = L::bind_tcp().await;
  let peer = L::tcp_addr(&listener);
  let server = L::spawn(async move {
    let mut handle_li = Vec::with_capacity(MULTI_CONN);
    for _ in 0..MULTI_CONN {
      let mut sock = L::accept_tcp(&listener).await;
      L::nodelay(&sock, true);
      handle_li.push(L::spawn(async move {
        let mut buf = vec![0_u8; MSG];
        for _ in 0..iter {
          (_, buf) = L::read_exact(&mut sock, buf).await;
          (_, buf) = L::write_all(&mut sock, buf).await;
        }
      }));
    }
    for handle in handle_li {
      handle.await;
    }
  });
  let mut handle_li = Vec::with_capacity(MULTI_CONN);
  for _ in 0..MULTI_CONN {
    handle_li.push(L::spawn(async move {
      let mut sock = L::connect_tcp(peer).await;
      L::nodelay(&sock, true);
      let mut buf = vec![0x31_u8; MSG];
      for _ in 0..iter {
        (_, buf) = L::write_all(&mut sock, buf).await;
        (_, buf) = L::read_exact(&mut sock, buf).await;
      }
      black_box(&buf);
    }));
  }
  for handle in handle_li {
    handle.await;
  }
  server.await;
  iter * MULTI_CONN as u64
}

/// L4 stream proxy moving 4 KiB frames between client and backend.
pub(crate) async fn tcp_proxy4k<L: NetRt>(iter: u64) -> u64 {
  let backend_listener = L::bind_tcp().await;
  let backend_addr = L::tcp_addr(&backend_listener);
  let proxy_listener = L::bind_tcp().await;
  let proxy_addr = L::tcp_addr(&proxy_listener);
  let backend = L::spawn(async move {
    let mut sock = L::accept_tcp(&backend_listener).await;
    L::nodelay(&sock, true);
    let mut buf = vec![0_u8; PROXY_CHUNK];
    for _ in 0..iter {
      (_, buf) = L::read_exact(&mut sock, buf).await;
      (_, buf) = L::write_all(&mut sock, buf).await;
    }
  });
  let proxy = L::spawn(async move {
    let mut client = L::accept_tcp(&proxy_listener).await;
    L::nodelay(&client, true);
    let mut upstream = L::connect_tcp(backend_addr).await;
    L::nodelay(&upstream, true);
    let mut buf = vec![0_u8; PROXY_CHUNK];
    for _ in 0..iter {
      (_, buf) = L::read_exact(&mut client, buf).await;
      (_, buf) = L::write_all(&mut upstream, buf).await;
      (_, buf) = L::read_exact(&mut upstream, buf).await;
      (_, buf) = L::write_all(&mut client, buf).await;
    }
  });
  let mut sock = L::connect_tcp(proxy_addr).await;
  L::nodelay(&sock, true);
  let mut buf = vec![0x41_u8; PROXY_CHUNK];
  let mut back = vec![0_u8; PROXY_CHUNK];
  for _ in 0..iter {
    (_, buf) = L::write_all(&mut sock, buf).await;
    (_, back) = L::read_exact(&mut sock, back).await;
    assert_eq!(back[0], 0x41, "{} proxy payload", L::NAME);
  }
  proxy.await;
  backend.await;
  iter
}

/// Sixty-four-datagram UDP batches echoed back to the sender.
pub(crate) async fn udp_batch64<L: NetRt>(iter: u64) -> u64 {
  let probe = L::bind_udp().await;
  let echo = L::bind_udp().await;
  let echo_addr = L::udp_addr(&echo);
  let server = L::spawn(async move {
    let mut buf = vec![0_u8; MSG];
    for _ in 0..iter {
      for _ in 0..BATCH_PKT {
        let (got, from, back) = L::udp_recv(&echo, buf).await;
        (_, buf) = L::udp_send(&echo, back, got, from).await;
      }
    }
  });
  let mut buf = vec![0x55_u8; MSG];
  let mut back = vec![0_u8; MSG];
  for _ in 0..iter {
    for _ in 0..BATCH_PKT {
      (_, buf) = L::udp_send(&probe, buf, MSG, echo_addr).await;
    }
    let mut got = 0_usize;
    while got < BATCH_PKT {
      let (cnt, _, rest) = L::udp_recv(&probe, back).await;
      assert_eq!(cnt, MSG, "{} udp batch payload", L::NAME);
      back = rest;
      got += 1;
    }
  }
  black_box(&back);
  black_box(&buf);
  server.await;
  iter * BATCH_PKT as u64
}

/// Emits the case types of one runtime adapter.
///
/// Each scene body is instantiated only through this macro, so a runtime that
/// does not register a scene never pays for its monomorphization, while the
/// body still exists once in this module.
///
/// The expansion names `SyncCase`, `NetRt`, and the `scene` module at the call
/// site. A per-scene attribute such as `#[cfg(unix)]` propagates to the case
/// struct, its constructor, and its `SyncCase` impl alike.
macro_rules! net_case {
  ($rt:ty, $($(#[$meta:meta])* $scene:ident => $case:ident),* $(,)?) => {
    $(
      $(#[$meta])*
      struct $case(<$rt as NetRt>::Rt);

      $(#[$meta])*
      impl $case {
        /// Builds the case with one runtime handle.
        fn new() -> Self {
          Self(<$rt as NetRt>::rt())
        }
      }

      $(#[$meta])*
      impl SyncCase for $case {
        const NAME: &'static str = <$rt as NetRt>::NAME;

        fn run(&mut self, iter: u64) -> u64 {
          <$rt as NetRt>::drive(&mut self.0, scene::$scene::<$rt>(iter))
        }
      }
    )*
  };
}

pub(crate) use net_case;
