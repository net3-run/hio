//! `compio` implementation of the network scenes.
//!
//! compio hands buffers to the kernel, so every operation receives its buffer
//! back beside the completion. The scenes allocate one buffer of the scene size
//! per role and reuse it across iterations, matching the `hio` seats that recycle
//! the returned buffer instead of paying an allocation per I/O.

#[cfg(unix)]
use std::fs::remove_file;
use std::hint::black_box;

#[cfg(unix)]
use compio::net::{UnixListener, UnixStream};
use compio::{
  BufResult,
  io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
  net::{TcpListener, TcpStream, UdpSocket},
};

#[cfg(unix)]
use super::uds_path;
use super::{CHUNK, LOOPBACK, MSG, TOTAL};
use crate::{
  Registry,
  base::{Drive, SyncCase, Work},
  rt::compio_rt::{CompioRt, compio_spawn},
};

/// Sequential request round trip over one echo connection.
struct Echo64(CompioRt);

impl SyncCase for Echo64 {
  const NAME: &'static str = "compio";
  fn run(&mut self, iter: u64) -> u64 {
    self.0.drive(async move {
      let listener = TcpListener::bind(LOOPBACK).await.unwrap();
      let peer = listener.local_addr().unwrap();
      let server = compio_spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        sock.set_nodelay(true).unwrap();
        // Allocate once, then recycle the buffer `compio` hands back with every
        // completion so the loop measures the transport, not the allocator.
        let mut buf = vec![0_u8; MSG];
        for _ in 0..iter {
          let BufResult(res, back) = sock.read_exact(buf).await;
          res.unwrap();
          let BufResult(res, back) = sock.write_all(back).await;
          res.unwrap();
          buf = back;
        }
      });
      let mut sock = TcpStream::connect(peer).await.unwrap();
      sock.set_nodelay(true).unwrap();
      let mut buf = vec![0x11_u8; MSG];
      for _ in 0..iter {
        let BufResult(res, back) = sock.write_all(buf).await;
        res.unwrap();
        let BufResult(res, back) = sock.read_exact(back).await;
        res.unwrap();
        buf = back;
      }
      server.await.unwrap();
      iter
    })
  }
}

/// Bulk one-way stream through one drained connection.
struct Pipe64k(CompioRt);

impl SyncCase for Pipe64k {
  const NAME: &'static str = "compio";
  fn run(&mut self, _iter: u64) -> u64 {
    self.0.drive(async move {
      let listener = TcpListener::bind(LOOPBACK).await.unwrap();
      let peer = listener.local_addr().unwrap();
      let server = compio_spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        sock.set_nodelay(true).unwrap();
        let mut buf = vec![0_u8; CHUNK];
        let mut left = TOTAL;
        while left > 0 {
          let BufResult(res, back) = sock.read(buf).await;
          let got = res.unwrap();
          assert!(got > 0, "unexpected EOF in compio pipe");
          black_box(back.as_slice());
          left -= got as u64;
          buf = back;
        }
      });
      let mut sock = TcpStream::connect(peer).await.unwrap();
      sock.set_nodelay(true).unwrap();
      let mut buf = vec![0x22_u8; CHUNK];
      let mut moved = 0_u64;
      while moved < TOTAL {
        let BufResult(res, back) = sock.write_all(buf).await;
        res.unwrap();
        moved += CHUNK as u64;
        buf = back;
      }
      server.await.unwrap();
      TOTAL
    })
  }
}

/// Connect, one exchange and close, the churn scene.
struct ConnRate(CompioRt);

impl SyncCase for ConnRate {
  const NAME: &'static str = "compio";
  fn run(&mut self, iter: u64) -> u64 {
    self.0.drive(async move {
      let listener = TcpListener::bind(LOOPBACK).await.unwrap();
      let peer = listener.local_addr().unwrap();
      let server = compio_spawn(async move {
        // One payload buffer serves every accepted connection.
        let mut buf = vec![0_u8; 1];
        for _ in 0..iter {
          let (mut sock, _) = listener.accept().await.unwrap();
          sock.set_nodelay(true).unwrap();
          let BufResult(res, back) = sock.read_exact(buf).await;
          res.unwrap();
          let BufResult(res, back) = sock.write_all(back).await;
          res.unwrap();
          buf = back;
        }
      });
      let mut buf = vec![7_u8; 1];
      for _ in 0..iter {
        let mut sock = TcpStream::connect(peer).await.unwrap();
        sock.set_nodelay(true).unwrap();
        let BufResult(res, back) = sock.write_all(buf).await;
        res.unwrap();
        let BufResult(res, back) = sock.read_exact(back).await;
        res.unwrap();
        buf = back;
      }
      server.await.unwrap();
      iter
    })
  }
}

/// UDP request round trip between two bound sockets.
struct UdpPing(CompioRt);

impl SyncCase for UdpPing {
  const NAME: &'static str = "compio";
  fn run(&mut self, iter: u64) -> u64 {
    self.0.drive(async move {
      let probe = UdpSocket::bind(LOOPBACK).await.unwrap();
      let echo = UdpSocket::bind(LOOPBACK).await.unwrap();
      let echo_addr = echo.local_addr().unwrap();
      let server = compio_spawn(async move {
        let mut buf = vec![0_u8; MSG];
        for _ in 0..iter {
          let BufResult(res, back) = echo.recv_from(buf).await;
          let (got, from) = res.unwrap();
          let BufResult(res, back) = echo.send_to(back, from).await;
          res.unwrap();
          let _ = got;
          buf = back;
        }
      });
      let mut buf = vec![0x33_u8; MSG];
      for _ in 0..iter {
        let BufResult(res, back) = probe.send_to(buf, echo_addr).await;
        res.unwrap();
        let BufResult(res, back) = probe.recv_from(back).await;
        black_box(res.unwrap());
        buf = back;
      }
      server.await.unwrap();
      iter
    })
  }
}

/// Unix domain bulk stream through one drained connection.
#[cfg(unix)]
struct Uds64k(CompioRt);

#[cfg(unix)]
impl SyncCase for Uds64k {
  const NAME: &'static str = "compio";
  fn run(&mut self, _iter: u64) -> u64 {
    self.0.drive(async move {
      let path = uds_path("compio");
      let _ = remove_file(&path);
      let listener = UnixListener::bind(&path).await.unwrap();
      let server_path = path.clone();
      let server = compio_spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        let mut buf = vec![0_u8; CHUNK];
        let mut left = TOTAL;
        while left > 0 {
          let BufResult(res, back) = sock.read(buf).await;
          let got = res.unwrap();
          assert!(got > 0, "unexpected EOF in compio uds pipe");
          buf = back;
          black_box(&buf[..got]);
          left -= got as u64;
        }
        let _ = remove_file(&server_path);
      });
      let mut sock = UnixStream::connect(&path).await.unwrap();
      let mut buf = vec![0x44_u8; CHUNK];
      let mut moved = 0_u64;
      while moved < TOTAL {
        let BufResult(res, back) = sock.write_all(buf).await;
        res.unwrap();
        buf = back;
        moved += CHUNK as u64;
      }
      server.await.unwrap();
      TOTAL
    })
  }
}

/// Registers the `compio` network scenes.
pub fn reg(reg: &mut Registry) {
  reg.sync(
    "net/tcp_echo_64b",
    Work::Op,
    vec![("msg_b", MSG as u64)],
    || Echo64(CompioRt::new()),
  );
  reg.sync_once(
    "net/tcp_pipe_64k",
    Work::Byte,
    vec![("chunk_b", CHUNK as u64), ("total_b", TOTAL)],
    || Pipe64k(CompioRt::new()),
  );
  reg.sync("net/tcp_conn_rate", Work::Op, Vec::new(), || {
    ConnRate(CompioRt::new())
  });
  reg.sync(
    "net/udp_pingpong",
    Work::Op,
    vec![("msg_b", MSG as u64)],
    || UdpPing(CompioRt::new()),
  );
  #[cfg(unix)]
  reg.sync_once(
    "net/uds_echo_64k",
    Work::Byte,
    vec![("chunk_b", CHUNK as u64), ("total_b", TOTAL)],
    || Uds64k(CompioRt::new()),
  );
  for scene in [
    "net/tcp_echo_multi_64",
    "net/tcp_proxy_4k",
    "net/udp_batch_64",
  ] {
    reg.skip(
      scene,
      "compio",
      Work::Op,
      Vec::new(),
      "scene not implemented for compio",
    );
  }
  reg.skip(
    "net/tcp_echo_mesh",
    "compio",
    Work::Op,
    Vec::new(),
    "multi-core mesh row is implemented for hio only",
  );
}
