//! Blocking `std::net` baseline of the network scenes.

#[cfg(unix)]
use std::fs::remove_file;
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
use std::{
  hint::black_box,
  io::{Read, Write},
  net::{TcpListener, TcpStream, UdpSocket},
  thread,
};

#[cfg(unix)]
use super::uds_path;
use super::{BATCH_PKT, CHUNK, LOOPBACK, MSG, MULTI_CONN, PROXY_CHUNK, TOTAL};
use crate::{
  Registry,
  base::{SyncCase, Work},
};

/// Listener cell shared by the TCP scenes: `run` takes the socket and the
/// next call rebinds, so the timed batch never pays the bind.
struct ListenCell(Option<TcpListener>);

impl ListenCell {
  /// Binds one loopback listener.
  fn new() -> Self {
    Self(Some(TcpListener::bind(LOOPBACK).unwrap()))
  }

  /// Returns the cached listener or binds a fresh one.
  fn take(&mut self) -> TcpListener {
    self
      .0
      .take()
      .unwrap_or_else(|| TcpListener::bind(LOOPBACK).unwrap())
  }
}

/// Sequential request round trip over one echo connection.
struct Echo64(ListenCell);

impl SyncCase for Echo64 {
  const NAME: &'static str = "std";
  fn run(&mut self, iter: u64) -> u64 {
    let listener = self.0.take();
    let peer = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
      let (mut sock, _) = listener.accept().unwrap();
      sock.set_nodelay(true).unwrap();
      let mut buf = [0_u8; MSG];
      for _ in 0..iter {
        sock.read_exact(&mut buf).unwrap();
        sock.write_all(&buf).unwrap();
      }
    });
    let mut sock = TcpStream::connect(peer).unwrap();
    sock.set_nodelay(true).unwrap();
    let buf = [0x11_u8; MSG];
    let mut back = [0_u8; MSG];
    for _ in 0..iter {
      sock.write_all(&buf).unwrap();
      sock.read_exact(&mut back).unwrap();
    }
    black_box(back);
    server.join().unwrap();
    iter
  }
}

/// Bulk one-way stream through one drained connection.
struct Pipe64k(ListenCell);

impl SyncCase for Pipe64k {
  const NAME: &'static str = "std";
  fn run(&mut self, _iter: u64) -> u64 {
    let listener = self.0.take();
    let peer = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
      let (mut sock, _) = listener.accept().unwrap();
      sock.set_nodelay(true).unwrap();
      let mut buf = vec![0_u8; CHUNK];
      let mut left = TOTAL;
      while left > 0 {
        let got = sock.read(&mut buf).unwrap();
        assert!(got > 0, "unexpected EOF in std pipe");
        black_box(&buf[..got]);
        left -= got as u64;
      }
    });
    let mut sock = TcpStream::connect(peer).unwrap();
    sock.set_nodelay(true).unwrap();
    let buf = vec![0x22_u8; CHUNK];
    for _ in 0..TOTAL / CHUNK as u64 {
      sock.write_all(&buf).unwrap();
    }
    server.join().unwrap();
    TOTAL
  }
}

/// Connect, one exchange and close, the churn scene.
struct ConnRate(ListenCell);

impl SyncCase for ConnRate {
  const NAME: &'static str = "std";
  fn run(&mut self, iter: u64) -> u64 {
    let listener = self.0.take();
    let peer = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
      for _ in 0..iter {
        let (mut sock, _) = listener.accept().unwrap();
        sock.set_nodelay(true).unwrap();
        let mut buf = [0_u8; 1];
        sock.read_exact(&mut buf).unwrap();
        sock.write_all(&buf).unwrap();
      }
    });
    let mut buf = [7_u8; 1];
    for _ in 0..iter {
      let mut sock = TcpStream::connect(peer).unwrap();
      sock.set_nodelay(true).unwrap();
      sock.write_all(&buf).unwrap();
      sock.read_exact(&mut buf).unwrap();
    }
    server.join().unwrap();
    iter
  }
}

/// UDP request round trip between two bound sockets.
struct UdpPing(Option<UdpSocket>);

impl SyncCase for UdpPing {
  const NAME: &'static str = "std";
  fn run(&mut self, iter: u64) -> u64 {
    let probe = self
      .0
      .take()
      .unwrap_or_else(|| UdpSocket::bind(LOOPBACK).unwrap());
    let echo = UdpSocket::bind(LOOPBACK).unwrap();
    let echo_addr = echo.local_addr().unwrap();
    let server = thread::spawn(move || {
      let mut buf = [0_u8; MSG];
      for _ in 0..iter {
        let (got, from) = echo.recv_from(&mut buf).unwrap();
        echo.send_to(&buf[..got], from).unwrap();
      }
    });
    let buf = [0x33_u8; MSG];
    let mut back = [0_u8; MSG];
    for _ in 0..iter {
      probe.send_to(&buf, echo_addr).unwrap();
      probe.recv_from(&mut back).unwrap();
    }
    black_box(back);
    server.join().unwrap();
    self.0 = Some(probe);
    iter
  }
}

/// Binds the unix scene listener on a fresh socket file.
#[cfg(unix)]
fn bind_uds() -> UnixListener {
  let path = uds_path("std");
  let _ = remove_file(&path);
  UnixListener::bind(path).unwrap()
}

/// Unix domain bulk stream through one drained connection.
#[cfg(unix)]
struct Uds64k(Option<UnixListener>);

#[cfg(unix)]
impl Drop for Uds64k {
  fn drop(&mut self) {
    // A closed listener leaves its socket file on disk; the hio, tokio and
    // smol rows unlink theirs, so the baseline removes its own on the way out.
    let _ = remove_file(uds_path("std"));
  }
}

#[cfg(unix)]
impl SyncCase for Uds64k {
  const NAME: &'static str = "std";
  fn run(&mut self, _iter: u64) -> u64 {
    let listener = self.0.take().unwrap_or_else(bind_uds);
    let path = listener
      .local_addr()
      .unwrap()
      .as_pathname()
      .unwrap()
      .to_path_buf();
    let server = thread::spawn(move || {
      let (mut sock, _) = listener.accept().unwrap();
      let mut buf = vec![0_u8; CHUNK];
      let mut left = TOTAL;
      while left > 0 {
        let got = sock.read(&mut buf).unwrap();
        assert!(got > 0, "unexpected EOF in std uds pipe");
        black_box(&buf[..got]);
        left -= got as u64;
      }
    });
    let mut sock = UnixStream::connect(path).unwrap();
    let buf = vec![0x44_u8; CHUNK];
    for _ in 0..TOTAL / CHUNK as u64 {
      sock.write_all(&buf).unwrap();
    }
    server.join().unwrap();
    TOTAL
  }
}

/// Sixty-four concurrent echo connections, one round trip each per iteration.
struct EchoMulti64(ListenCell);

impl SyncCase for EchoMulti64 {
  const NAME: &'static str = "std";
  fn run(&mut self, iter: u64) -> u64 {
    let listener = self.0.take();
    let peer = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
      let mut handle_li = Vec::with_capacity(MULTI_CONN);
      for _ in 0..MULTI_CONN {
        let (mut sock, _) = listener.accept().unwrap();
        sock.set_nodelay(true).unwrap();
        handle_li.push(thread::spawn(move || {
          let mut buf = [0_u8; MSG];
          for _ in 0..iter {
            sock.read_exact(&mut buf).unwrap();
            sock.write_all(&buf).unwrap();
          }
        }));
      }
      for handle in handle_li {
        handle.join().unwrap();
      }
    });
    let mut handle_li = Vec::with_capacity(MULTI_CONN);
    for _ in 0..MULTI_CONN {
      handle_li.push(thread::spawn(move || {
        let mut sock = TcpStream::connect(peer).unwrap();
        sock.set_nodelay(true).unwrap();
        let buf = [0x31_u8; MSG];
        let mut back = [0_u8; MSG];
        for _ in 0..iter {
          sock.write_all(&buf).unwrap();
          sock.read_exact(&mut back).unwrap();
        }
        black_box(back);
      }));
    }
    for handle in handle_li {
      handle.join().unwrap();
    }
    server.join().unwrap();
    iter * MULTI_CONN as u64
  }
}

/// L4 stream proxy moving 4 KiB frames between client and backend.
struct TcpProxy4k {
  /// Listener of the backend echo server.
  backend: TcpListener,
  /// Listener of the proxy itself.
  proxy: TcpListener,
}

impl TcpProxy4k {
  /// Binds both loopback listeners once.
  fn new() -> Self {
    Self {
      backend: TcpListener::bind(LOOPBACK).unwrap(),
      proxy: TcpListener::bind(LOOPBACK).unwrap(),
    }
  }
}

impl SyncCase for TcpProxy4k {
  const NAME: &'static str = "std";
  fn run(&mut self, iter: u64) -> u64 {
    let backend_listener = self.backend.try_clone().unwrap();
    let backend_addr = backend_listener.local_addr().unwrap();
    let backend = thread::spawn(move || {
      let (mut sock, _) = backend_listener.accept().unwrap();
      sock.set_nodelay(true).unwrap();
      let mut buf = vec![0_u8; PROXY_CHUNK];
      for _ in 0..iter {
        sock.read_exact(&mut buf).unwrap();
        sock.write_all(&buf).unwrap();
      }
    });
    let proxy_listener = self.proxy.try_clone().unwrap();
    let proxy_addr = proxy_listener.local_addr().unwrap();
    let proxy = thread::spawn(move || {
      let (mut client, _) = proxy_listener.accept().unwrap();
      client.set_nodelay(true).unwrap();
      let mut upstream = TcpStream::connect(backend_addr).unwrap();
      upstream.set_nodelay(true).unwrap();
      let mut buf = vec![0_u8; PROXY_CHUNK];
      for _ in 0..iter {
        client.read_exact(&mut buf).unwrap();
        upstream.write_all(&buf).unwrap();
        upstream.read_exact(&mut buf).unwrap();
        client.write_all(&buf).unwrap();
      }
    });
    let mut sock = TcpStream::connect(proxy_addr).unwrap();
    sock.set_nodelay(true).unwrap();
    let buf = vec![0x41_u8; PROXY_CHUNK];
    let mut back = vec![0_u8; PROXY_CHUNK];
    for _ in 0..iter {
      sock.write_all(&buf).unwrap();
      sock.read_exact(&mut back).unwrap();
      assert_eq!(back[0], 0x41, "proxy payload");
    }
    proxy.join().unwrap();
    backend.join().unwrap();
    iter
  }
}

/// Sixty-four-datagram UDP batches echoed back to the sender.
struct UdpBatch64(Option<UdpSocket>);

impl SyncCase for UdpBatch64 {
  const NAME: &'static str = "std";
  fn run(&mut self, iter: u64) -> u64 {
    let probe = self
      .0
      .take()
      .unwrap_or_else(|| UdpSocket::bind(LOOPBACK).unwrap());
    let echo = UdpSocket::bind(LOOPBACK).unwrap();
    let echo_addr = echo.local_addr().unwrap();
    let server = thread::spawn(move || {
      let mut buf = [0_u8; MSG];
      for _ in 0..iter {
        for _ in 0..BATCH_PKT {
          let (got, from) = echo.recv_from(&mut buf).unwrap();
          echo.send_to(&buf[..got], from).unwrap();
        }
      }
    });
    let buf = [0x55_u8; MSG];
    let mut back = [0_u8; MSG];
    for _ in 0..iter {
      for _ in 0..BATCH_PKT {
        probe.send_to(&buf, echo_addr).unwrap();
      }
      let mut got = 0_usize;
      while got < BATCH_PKT {
        let (cnt, _) = probe.recv_from(&mut back).unwrap();
        assert_eq!(cnt, MSG, "udp batch payload");
        got += 1;
      }
    }
    server.join().unwrap();
    self.0 = Some(probe);
    iter * BATCH_PKT as u64
  }
}

/// Registers the `std::net` scenes.
pub fn reg(reg: &mut Registry) {
  reg.sync(
    "net/tcp_echo_64b",
    Work::Op,
    vec![("msg_b", MSG as u64)],
    || Echo64(ListenCell::new()),
  );
  reg.sync_once(
    "net/tcp_pipe_64k",
    Work::Byte,
    vec![("chunk_b", CHUNK as u64), ("total_b", TOTAL)],
    || Pipe64k(ListenCell::new()),
  );
  reg.sync("net/tcp_conn_rate", Work::Op, Vec::new(), || {
    ConnRate(ListenCell::new())
  });
  reg.sync(
    "net/udp_pingpong",
    Work::Op,
    vec![("msg_b", MSG as u64)],
    || UdpPing(Some(UdpSocket::bind(LOOPBACK).unwrap())),
  );
  reg.sync(
    "net/tcp_echo_multi_64",
    Work::Op,
    vec![("msg_b", MSG as u64), ("conn", MULTI_CONN as u64)],
    || EchoMulti64(ListenCell::new()),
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
    || UdpBatch64(Some(UdpSocket::bind(LOOPBACK).unwrap())),
  );
  #[cfg(unix)]
  reg.sync_once(
    "net/uds_echo_64k",
    Work::Byte,
    vec![("chunk_b", CHUNK as u64), ("total_b", TOTAL)],
    || Uds64k(None),
  );
  reg.skip(
    "net/tcp_echo_mesh",
    "std",
    Work::Op,
    Vec::new(),
    "multi-core mesh row is implemented for hio only",
  );
}
