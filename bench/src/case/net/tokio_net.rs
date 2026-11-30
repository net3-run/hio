//! `tokio` current-thread implementation of the network scenes.

use std::{hint::black_box, net};

#[cfg(unix)]
use tokio::fs::remove_file;
#[cfg(unix)]
use tokio::net::{UnixListener, UnixStream};
use tokio::{
  io::{AsyncReadExt, AsyncWriteExt},
  net::{TcpListener, TcpStream, UdpSocket},
  task::spawn_local,
};

use super::{BATCH_PKT, CHUNK, LOOPBACK, MSG, MULTI_CONN, PROXY_CHUNK, TOTAL};
use crate::{
  Registry,
  base::{Drive, SyncCase, Work},
  rt::tokio_rt::TokioCt,
};

/// Sequential request round trip over one echo connection.
struct Echo64(TokioCt);

impl SyncCase for Echo64 {
  const NAME: &'static str = "tokio";
  fn run(&mut self, iter: u64) -> u64 {
    self.0.drive(async move {
      let listener = TcpListener::bind(LOOPBACK).await.unwrap();
      let peer = listener.local_addr().unwrap();
      let server = spawn_local(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        sock.set_nodelay(true).unwrap();
        let mut buf = vec![0_u8; MSG];
        for _ in 0..iter {
          sock.read_exact(&mut buf).await.unwrap();
          sock.write_all(&buf).await.unwrap();
        }
      });
      let mut sock = TcpStream::connect(peer).await.unwrap();
      sock.set_nodelay(true).unwrap();
      let buf = vec![0x11_u8; MSG];
      let mut back = vec![0_u8; MSG];
      for _ in 0..iter {
        sock.write_all(&buf).await.unwrap();
        sock.read_exact(&mut back).await.unwrap();
      }
      black_box(&back);
      server.await.unwrap();
      iter
    })
  }
}

/// Bulk one-way stream through one drained connection.
struct Pipe64k(TokioCt);

impl SyncCase for Pipe64k {
  const NAME: &'static str = "tokio";
  fn run(&mut self, _iter: u64) -> u64 {
    self.0.drive(async move {
      let listener = TcpListener::bind(LOOPBACK).await.unwrap();
      let peer = listener.local_addr().unwrap();
      let server = spawn_local(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        let mut buf = vec![0_u8; CHUNK];
        let mut left = TOTAL;
        while left > 0 {
          let got = sock.read(&mut buf).await.unwrap();
          assert!(got > 0, "unexpected EOF in tokio pipe");
          black_box(&buf[..got]);
          left -= got as u64;
        }
      });
      let mut sock = TcpStream::connect(peer).await.unwrap();
      sock.set_nodelay(true).unwrap();
      let buf = vec![0x22_u8; CHUNK];
      for _ in 0..TOTAL / CHUNK as u64 {
        sock.write_all(&buf).await.unwrap();
      }
      server.await.unwrap();
      TOTAL
    })
  }
}

/// Connect, one exchange and close, the churn scene.
struct ConnRate(TokioCt);

impl SyncCase for ConnRate {
  const NAME: &'static str = "tokio";
  fn run(&mut self, iter: u64) -> u64 {
    self.0.drive(async move {
      let listener = TcpListener::bind(LOOPBACK).await.unwrap();
      let peer = listener.local_addr().unwrap();
      let server = spawn_local(async move {
        for _ in 0..iter {
          let (mut sock, _) = listener.accept().await.unwrap();
          sock.set_nodelay(true).unwrap();
          let mut buf = [0_u8; 1];
          sock.read_exact(&mut buf).await.unwrap();
          sock.write_all(&buf).await.unwrap();
        }
      });
      let mut buf = [7_u8; 1];
      for _ in 0..iter {
        let mut sock = TcpStream::connect(peer).await.unwrap();
        sock.set_nodelay(true).unwrap();
        sock.write_all(&buf).await.unwrap();
        sock.read_exact(&mut buf).await.unwrap();
      }
      server.await.unwrap();
      iter
    })
  }
}

/// UDP request round trip between two bound sockets.
struct UdpPing(TokioCt);

impl SyncCase for UdpPing {
  const NAME: &'static str = "tokio";
  fn run(&mut self, iter: u64) -> u64 {
    self.0.drive(async move {
      let probe = UdpSocket::bind(LOOPBACK).await.unwrap();
      let echo = UdpSocket::bind(LOOPBACK).await.unwrap();
      let echo_addr = echo.local_addr().unwrap();
      let server = spawn_local(async move {
        let mut buf = vec![0_u8; MSG];
        for _ in 0..iter {
          let (got, from) = echo.recv_from(&mut buf).await.unwrap();
          echo.send_to(&buf[..got], from).await.unwrap();
        }
      });
      let buf = vec![0x33_u8; MSG];
      let mut back = vec![0_u8; MSG];
      for _ in 0..iter {
        probe.send_to(&buf, echo_addr).await.unwrap();
        probe.recv_from(&mut back).await.unwrap();
      }
      black_box(&back);
      server.await.unwrap();
      iter
    })
  }
}

/// Unix domain bulk echo over one connection.
#[cfg(unix)]
struct Uds64k(TokioCt);

#[cfg(unix)]
impl SyncCase for Uds64k {
  const NAME: &'static str = "tokio";
  fn run(&mut self, _iter: u64) -> u64 {
    self.0.drive(async move {
      let path = super::uds_path("tokio");
      let _ = remove_file(&path).await;
      let listener = UnixListener::bind(&path).unwrap();
      let server = spawn_local(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        let mut buf = vec![0_u8; CHUNK];
        let mut left = TOTAL;
        while left > 0 {
          let got = sock.read(&mut buf).await.unwrap();
          assert!(got > 0, "unexpected EOF in tokio pipe");
          black_box(&buf[..got]);
          left -= got as u64;
        }
      });
      let mut sock = UnixStream::connect(&path).await.unwrap();
      let buf = vec![0x44_u8; CHUNK];
      for _ in 0..TOTAL / CHUNK as u64 {
        sock.write_all(&buf).await.unwrap();
      }
      server.await.unwrap();
      let _ = remove_file(&path).await;
      TOTAL
    })
  }
}

/// Sixty-four concurrent echo connections, one round trip each per iteration.
struct EchoMulti64(TokioCt);

impl SyncCase for EchoMulti64 {
  const NAME: &'static str = "tokio";
  fn run(&mut self, iter: u64) -> u64 {
    self.0.drive(async move {
      let listener = TcpListener::bind(LOOPBACK).await.unwrap();
      let peer = listener.local_addr().unwrap();
      let server = spawn_local(async move {
        let mut handle_li = Vec::with_capacity(MULTI_CONN);
        for _ in 0..MULTI_CONN {
          let (mut sock, _) = listener.accept().await.unwrap();
          sock.set_nodelay(true).unwrap();
          handle_li.push(spawn_local(async move {
            let mut buf = [0_u8; MSG];
            for _ in 0..iter {
              sock.read_exact(&mut buf).await.unwrap();
              sock.write_all(&buf).await.unwrap();
            }
          }));
        }
        for handle in handle_li {
          handle.await.unwrap();
        }
      });
      let mut handle_li = Vec::with_capacity(MULTI_CONN);
      for _ in 0..MULTI_CONN {
        handle_li.push(spawn_local(async move {
          let mut sock = TcpStream::connect(peer).await.unwrap();
          sock.set_nodelay(true).unwrap();
          let buf = [0x31_u8; MSG];
          let mut back = [0_u8; MSG];
          for _ in 0..iter {
            sock.write_all(&buf).await.unwrap();
            sock.read_exact(&mut back).await.unwrap();
          }
          black_box(back);
        }));
      }
      for handle in handle_li {
        handle.await.unwrap();
      }
      server.await.unwrap();
      iter * MULTI_CONN as u64
    })
  }
}

/// L4 stream proxy moving 4 KiB frames between client and backend.
///
/// The row is skipped on Windows (issue 197), so the types are gated with it.
#[cfg(not(windows))]
struct TcpProxy4k {
  backend: net::TcpListener,
  proxy: net::TcpListener,
  rt: TokioCt,
}

#[cfg(not(windows))]
impl TcpProxy4k {
  fn new() -> Self {
    let backend = net::TcpListener::bind(LOOPBACK).unwrap();
    backend.set_nonblocking(true).unwrap();
    let proxy = net::TcpListener::bind(LOOPBACK).unwrap();
    proxy.set_nonblocking(true).unwrap();
    Self {
      backend,
      proxy,
      rt: TokioCt::real(),
    }
  }
}

#[cfg(not(windows))]
impl SyncCase for TcpProxy4k {
  const NAME: &'static str = "tokio";
  fn run(&mut self, iter: u64) -> u64 {
    let backend_std = self.backend.try_clone().unwrap();
    let proxy_std = self.proxy.try_clone().unwrap();
    self.rt.drive(async move {
      let backend_listener = TcpListener::from_std(backend_std).unwrap();
      let backend_addr = backend_listener.local_addr().unwrap();
      let proxy_listener = TcpListener::from_std(proxy_std).unwrap();
      let proxy_addr = proxy_listener.local_addr().unwrap();
      let backend = spawn_local(async move {
        let (mut sock, _) = backend_listener.accept().await.unwrap();
        sock.set_nodelay(true).unwrap();
        let mut buf = vec![0_u8; PROXY_CHUNK];
        for _ in 0..iter {
          sock.read_exact(&mut buf).await.unwrap();
          sock.write_all(&buf).await.unwrap();
        }
      });
      let proxy = spawn_local(async move {
        let (mut client, _) = proxy_listener.accept().await.unwrap();
        client.set_nodelay(true).unwrap();
        let mut upstream = TcpStream::connect(backend_addr).await.unwrap();
        upstream.set_nodelay(true).unwrap();
        let mut buf = vec![0_u8; PROXY_CHUNK];
        for _ in 0..iter {
          client.read_exact(&mut buf).await.unwrap();
          upstream.write_all(&buf).await.unwrap();
          upstream.read_exact(&mut buf).await.unwrap();
          client.write_all(&buf).await.unwrap();
        }
      });
      let mut sock = TcpStream::connect(proxy_addr).await.unwrap();
      sock.set_nodelay(true).unwrap();
      let buf = vec![0x41_u8; PROXY_CHUNK];
      let mut back = vec![0_u8; PROXY_CHUNK];
      for _ in 0..iter {
        sock.write_all(&buf).await.unwrap();
        sock.read_exact(&mut back).await.unwrap();
        assert_eq!(back[0], 0x41, "proxy payload");
      }
      proxy.await.unwrap();
      backend.await.unwrap();
      iter
    })
  }
}

/// Sixty-four-datagram UDP batches echoed back to the sender.
struct UdpBatch64(TokioCt);

impl SyncCase for UdpBatch64 {
  const NAME: &'static str = "tokio";
  fn run(&mut self, iter: u64) -> u64 {
    self.0.drive(async move {
      let probe = UdpSocket::bind(LOOPBACK).await.unwrap();
      let echo = UdpSocket::bind(LOOPBACK).await.unwrap();
      let echo_addr = echo.local_addr().unwrap();
      let server = spawn_local(async move {
        let mut buf = [0_u8; MSG];
        for _ in 0..iter {
          for _ in 0..BATCH_PKT {
            let (got, from) = echo.recv_from(&mut buf).await.unwrap();
            echo.send_to(&buf[..got], from).await.unwrap();
          }
        }
      });
      let buf = [0x55_u8; MSG];
      let mut back = [0_u8; MSG];
      for _ in 0..iter {
        for _ in 0..BATCH_PKT {
          probe.send_to(&buf, echo_addr).await.unwrap();
        }
        let mut got = 0_usize;
        while got < BATCH_PKT {
          let (cnt, _) = probe.recv_from(&mut back).await.unwrap();
          assert_eq!(cnt, MSG, "udp batch payload");
          got += 1;
        }
      }
      server.await.unwrap();
      iter * BATCH_PKT as u64
    })
  }
}

/// Registers the `tokio` network scenes.
pub fn reg(reg: &mut Registry) {
  reg.sync(
    "net/tcp_echo_64b",
    Work::Op,
    vec![("msg_b", MSG as u64)],
    || Echo64(TokioCt::real()),
  );
  reg.sync_once(
    "net/tcp_pipe_64k",
    Work::Byte,
    vec![("chunk_b", CHUNK as u64), ("total_b", TOTAL)],
    || Pipe64k(TokioCt::real()),
  );
  reg.sync("net/tcp_conn_rate", Work::Op, Vec::new(), || {
    ConnRate(TokioCt::real())
  });
  reg.sync(
    "net/udp_pingpong",
    Work::Op,
    vec![("msg_b", MSG as u64)],
    || UdpPing(TokioCt::real()),
  );
  reg.sync(
    "net/tcp_echo_multi_64",
    Work::Op,
    vec![("msg_b", MSG as u64), ("conn", MULTI_CONN as u64)],
    || EchoMulti64(TokioCt::real()),
  );
  // The std-listener to tokio-listener conversion deadlocks on Windows: the
  // row hangs after its first iteration and stalls the whole matrix (issue
  // 197). The row is recorded as unavailable there so parity stays stable.
  #[cfg(not(windows))]
  reg.sync(
    "net/tcp_proxy_4k",
    Work::Op,
    vec![("msg_b", PROXY_CHUNK as u64)],
    TcpProxy4k::new,
  );
  #[cfg(windows)]
  reg.skip(
    "net/tcp_proxy_4k",
    "tokio",
    Work::Op,
    vec![("msg_b", PROXY_CHUNK as u64)],
    "tokio proxy scene hangs on Windows (issue 197)",
  );
  reg.sync(
    "net/udp_batch_64",
    Work::Msg,
    vec![("msg_b", MSG as u64), ("batch", BATCH_PKT as u64)],
    || UdpBatch64(TokioCt::real()),
  );
  #[cfg(unix)]
  reg.sync_once(
    "net/uds_echo_64k",
    Work::Byte,
    vec![("chunk_b", CHUNK as u64), ("total_b", TOTAL)],
    || Uds64k(TokioCt::real()),
  );
  reg.skip(
    "net/tcp_echo_mesh",
    "tokio",
    Work::Op,
    Vec::new(),
    "multi-core mesh row is implemented for hio only",
  );
}
