//! Blocking `std::net` adapter of the runtime-neutral network scenes.
//!
//! The scenes are written as async bodies so they are shared with the async
//! adapters. Here every awaited operation runs its blocking syscall inline and
//! is ready on the first poll, the server role lives on an OS thread, and a
//! minimal thread-parking executor drives the root body.

#[cfg(unix)]
use std::{
  fs::remove_file,
  os::unix::net::{UnixListener, UnixStream},
  path::Path,
};
use std::{
  future::Future,
  io::{Read, Write},
  net::{SocketAddr, TcpListener, TcpStream, UdpSocket},
  pin::{Pin, pin},
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
  },
  task::{Context, Poll, Wake, Waker},
  thread::{self, JoinHandle, Thread},
};

#[cfg(unix)]
use super::scene::NetUds;
use super::{
  BATCH_PKT, CHUNK, LOOPBACK, MSG, MULTI_CONN, PROXY_CHUNK, TOTAL,
  scene::{self, NetRt, net_case},
};
use crate::{
  Registry,
  base::{SyncCase, Work},
};

/// Blocking `std::net` baseline.
struct StdNet;

impl NetRt for StdNet {
  const NAME: &'static str = "std";
  type Rt = ();
  type TcpListener = TcpListener;
  type TcpStream = TcpStream;
  type Udp = UdpSocket;
  type Join = ThreadJoin;

  fn rt() {}

  fn drive<F: Future<Output = u64> + 'static>(_rt: &mut (), fut: F) -> u64 {
    block_on(fut)
  }

  fn spawn(fut: impl Future<Output = ()> + 'static) -> Self::Join {
    let fut = SendFut(fut);
    ThreadJoin(Some(thread::spawn(move || block_on(fut.into_inner()))))
  }

  async fn bind_tcp() -> TcpListener {
    TcpListener::bind(LOOPBACK).unwrap()
  }

  fn tcp_addr(listener: &TcpListener) -> SocketAddr {
    listener.local_addr().unwrap()
  }

  async fn accept_tcp(listener: &TcpListener) -> TcpStream {
    listener.accept().unwrap().0
  }

  async fn connect_tcp(addr: SocketAddr) -> TcpStream {
    TcpStream::connect(addr).unwrap()
  }

  fn nodelay(stream: &TcpStream, on: bool) {
    stream.set_nodelay(on).unwrap();
  }

  async fn read(stream: &mut TcpStream, mut buf: Vec<u8>) -> (usize, Vec<u8>) {
    let got = stream.read(&mut buf).unwrap();
    (got, buf)
  }

  async fn read_exact(stream: &mut TcpStream, mut buf: Vec<u8>) -> (usize, Vec<u8>) {
    stream.read_exact(&mut buf).unwrap();
    (buf.len(), buf)
  }

  async fn write_all(stream: &mut TcpStream, buf: Vec<u8>) -> (usize, Vec<u8>) {
    stream.write_all(&buf).unwrap();
    (buf.len(), buf)
  }

  async fn bind_udp() -> UdpSocket {
    UdpSocket::bind(LOOPBACK).unwrap()
  }

  fn udp_addr(sock: &UdpSocket) -> SocketAddr {
    sock.local_addr().unwrap()
  }

  async fn udp_send(
    sock: &UdpSocket,
    buf: Vec<u8>,
    len: usize,
    to: SocketAddr,
  ) -> (usize, Vec<u8>) {
    sock.send_to(&buf[..len], to).unwrap();
    (len, buf)
  }

  async fn udp_recv(sock: &UdpSocket, mut buf: Vec<u8>) -> (usize, SocketAddr, Vec<u8>) {
    let (got, from) = sock.recv_from(&mut buf).unwrap();
    (got, from, buf)
  }
}

#[cfg(unix)]
impl NetUds for StdNet {
  type UnixListener = UnixListener;
  type UnixStream = UnixStream;

  async fn bind_uds(path: &Path) -> UnixListener {
    UnixListener::bind(path).unwrap()
  }

  async fn accept_uds(listener: &UnixListener) -> UnixStream {
    listener.accept().unwrap().0
  }

  async fn connect_uds(path: &Path) -> UnixStream {
    UnixStream::connect(path).unwrap()
  }

  async fn uds_read(stream: &mut UnixStream, mut buf: Vec<u8>) -> (usize, Vec<u8>) {
    let got = stream.read(&mut buf).unwrap();
    (got, buf)
  }

  async fn uds_write_all(stream: &mut UnixStream, buf: Vec<u8>) -> (usize, Vec<u8>) {
    stream.write_all(&buf).unwrap();
    (buf.len(), buf)
  }

  fn unlink_uds(path: &Path) {
    let _ = remove_file(path);
  }
}

/// Scene future that may cross to a scene thread.
///
/// `NetRt::spawn` cannot demand `Send`, because the completion-based adapters
/// spawn `!Send` futures on their local runtimes. This adapter is only
/// instantiated for [`StdNet`], and every `spawn` call comes from the scene
/// bodies, whose futures capture only [`StdNet`]'s `std::net` and
/// `std::os::unix::net` sockets plus owned buffers, so the moved future is
/// `Send` even though the trait signature cannot say so.
struct SendFut<F>(F);

impl<F> SendFut<F> {
  /// Returns the wrapped future, so the scene thread receives the wrapper
  /// rather than a field projection of it.
  fn into_inner(self) -> F {
    self.0
  }
}

// SAFETY: `NetRt::spawn` is called only by the scene bodies in `scene.rs`, and
// this adapter is only instantiated as `StdNet`. Every future reaching here
// therefore captures `std::net`/`std::os::unix::net` sockets and owned buffers,
// all `Send`. No other future may be routed through `StdNet::spawn`.
unsafe impl<F> Send for SendFut<F> {}

/// Completion handle of one scene thread.
struct ThreadJoin(Option<JoinHandle<()>>);

impl Future for ThreadJoin {
  type Output = ();

  fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<()> {
    if let Some(handle) = self.0.take() {
      handle.join().unwrap();
    }
    Poll::Ready(())
  }
}

/// Wakes the thread parked in [`block_on`].
struct Unpark {
  /// Thread to unpark.
  thread: Thread,
  /// Set by a wake that races the park call.
  woken: AtomicBool,
}

impl Wake for Unpark {
  fn wake(self: Arc<Self>) {
    self.woken.store(true, Ordering::Release);
    self.thread.unpark();
  }
}

/// Drives one blocking scene body to completion on the calling thread.
fn block_on<F: Future>(fut: F) -> F::Output {
  let state = Arc::new(Unpark {
    thread: thread::current(),
    woken: AtomicBool::new(false),
  });
  let waker = Waker::from(Arc::clone(&state));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    state.woken.store(false, Ordering::Release);
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    if !state.woken.swap(false, Ordering::AcqRel) {
      thread::park();
    }
  }
}

net_case!(
  StdNet,
  echo64 => Echo64,
  pipe64k => Pipe64k,
  conn_rate => ConnRate,
  udp_ping => UdpPing,
  echo_multi64 => EchoMulti64,
  tcp_proxy4k => TcpProxy4k,
  udp_batch64 => UdpBatch64,
  #[cfg(unix)]
  uds64k => Uds64k,
);

/// Registers the `std::net` scenes.
pub fn reg(reg: &mut Registry) {
  reg.sync(
    "net/tcp_echo_64b",
    Work::Op,
    vec![("msg_b", MSG as u64)],
    Echo64::new,
  );
  reg.sync_once(
    "net/tcp_pipe_64k",
    Work::Byte,
    vec![("chunk_b", CHUNK as u64), ("total_b", TOTAL)],
    Pipe64k::new,
  );
  reg.sync("net/tcp_conn_rate", Work::Op, Vec::new(), ConnRate::new);
  reg.sync(
    "net/udp_pingpong",
    Work::Op,
    vec![("msg_b", MSG as u64)],
    UdpPing::new,
  );
  reg.sync(
    "net/tcp_echo_multi_64",
    Work::Op,
    vec![("msg_b", MSG as u64), ("conn", MULTI_CONN as u64)],
    EchoMulti64::new,
  );
  reg.sync(
    "net/tcp_proxy_4k",
    Work::Op,
    vec![("msg_b", PROXY_CHUNK as u64)],
    TcpProxy4k::new,
  );
  reg.sync(
    "net/udp_batch_64",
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
  reg.skip(
    "net/tcp_echo_mesh",
    "std",
    Work::Op,
    Vec::new(),
    "multi-core mesh row is implemented for hio only",
  );
}
