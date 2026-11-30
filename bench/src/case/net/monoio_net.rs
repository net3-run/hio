//! `monoio` implementation of the network scenes.
//!
//! monoio hands buffers to the ring, so every operation receives its buffer back
//! beside the completion. The scenes allocate one buffer of the scene size per
//! role and reuse it across iterations, matching the `hio` seats that recycle
//! the returned buffer instead of paying an allocation per I/O.

#[cfg(unix)]
use std::fs::remove_file;
use std::hint::black_box;

#[cfg(unix)]
use monoio::net::{ListenerOpts, UnixListener, UnixStream};
use monoio::{
  io::{AsyncReadRent, AsyncReadRentExt, AsyncWriteRentExt},
  net::{TcpListener, TcpStream, udp::UdpSocket},
};

#[cfg(unix)]
use super::uds_path;
use super::{CHUNK, LOOPBACK, MSG, TOTAL};
use crate::{
  Registry,
  base::{Drive, SyncCase, Work},
  lib_meta::META_MONOIO,
  rt::linux_rt::MonoioRt,
};

/// Sequential request round trip over one echo connection.
struct Echo64(MonoioRt);

impl SyncCase for Echo64 {
  const NAME: &'static str = "monoio";
  fn run(&mut self, iter: u64) -> u64 {
    self.0.drive(async move {
      let listener = TcpListener::bind(LOOPBACK).unwrap();
      let peer = listener.local_addr().unwrap();
      let server = monoio::spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        sock.set_nodelay(true).unwrap();
        // The buffer is allocated once and handed back by every completion, so
        // the loop measures the transport instead of the allocator. A plain
        // `read` may return short on loopback and permanently shrink the
        // recycled buffer, so the echo fills the whole capacity, matching the
        // `compio` seat's `read_exact`.
        let mut buf = vec![0_u8; MSG];
        for _ in 0..iter {
          let (res, back) = sock.read_exact(buf).await;
          res.unwrap();
          let (res, back) = sock.write_all(back).await;
          res.unwrap();
          buf = back;
        }
      });
      let mut sock = TcpStream::connect(peer).await.unwrap();
      sock.set_nodelay(true).unwrap();
      let mut buf = vec![0x11_u8; MSG];
      for _ in 0..iter {
        let (res, back) = sock.write_all(buf).await;
        res.unwrap();
        let (res, back) = sock.read_exact(back).await;
        res.unwrap();
        buf = back;
      }
      server.await;
      iter
    })
  }
}

/// Bulk one-way stream through one drained connection.
struct Pipe64k(MonoioRt);

impl SyncCase for Pipe64k {
  const NAME: &'static str = "monoio";
  fn run(&mut self, _iter: u64) -> u64 {
    self.0.drive(async move {
      let listener = TcpListener::bind(LOOPBACK).unwrap();
      let peer = listener.local_addr().unwrap();
      let server = monoio::spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        sock.set_nodelay(true).unwrap();
        let mut buf = vec![0_u8; CHUNK];
        let mut left = TOTAL;
        while left > 0 {
          let (res, back) = sock.read(buf).await;
          let got = res.unwrap();
          assert!(got > 0, "unexpected EOF in monoio pipe");
          black_box(&back[..got]);
          left -= got as u64;
          buf = back;
        }
      });
      let mut sock = TcpStream::connect(peer).await.unwrap();
      sock.set_nodelay(true).unwrap();
      let mut buf = vec![0x22_u8; CHUNK];
      let mut moved = 0_u64;
      while moved < TOTAL {
        let (res, back) = sock.write_all(buf).await;
        moved += res.unwrap() as u64;
        buf = back;
      }
      server.await;
      TOTAL
    })
  }
}

/// Connect, one exchange and close, the churn scene.
struct ConnRate(MonoioRt);

impl SyncCase for ConnRate {
  const NAME: &'static str = "monoio";
  fn run(&mut self, iter: u64) -> u64 {
    self.0.drive(async move {
      let listener = TcpListener::bind(LOOPBACK).unwrap();
      let peer = listener.local_addr().unwrap();
      let server = monoio::spawn(async move {
        // One payload buffer serves every accepted connection.
        let mut buf = vec![0_u8; 1];
        for _ in 0..iter {
          let (mut sock, _) = listener.accept().await.unwrap();
          sock.set_nodelay(true).unwrap();
          let (res, back) = sock.read_exact(buf).await;
          res.unwrap();
          let (res, back) = sock.write_all(back).await;
          res.unwrap();
          buf = back;
        }
      });
      let mut buf = vec![7_u8; 1];
      for _ in 0..iter {
        let mut sock = TcpStream::connect(peer).await.unwrap();
        sock.set_nodelay(true).unwrap();
        let (res, back) = sock.write_all(buf).await;
        res.unwrap();
        let (res, back) = sock.read_exact(back).await;
        res.unwrap();
        buf = back;
      }
      server.await;
      iter
    })
  }
}

/// UDP request round trip between two bound sockets.
struct UdpPing(MonoioRt);

impl SyncCase for UdpPing {
  const NAME: &'static str = "monoio";
  fn run(&mut self, iter: u64) -> u64 {
    self.0.drive(async move {
      let probe = UdpSocket::bind(LOOPBACK).unwrap();
      let echo = UdpSocket::bind(LOOPBACK).unwrap();
      let echo_addr = echo.local_addr().unwrap();
      let server = monoio::spawn(async move {
        let mut buf = vec![0_u8; MSG];
        for _ in 0..iter {
          let (res, back) = echo.recv_from(buf).await;
          let (got, from) = res.unwrap();
          let _ = got;
          let (res, back) = echo.send_to(back, from).await;
          res.unwrap();
          buf = back;
        }
      });
      let mut buf = vec![0x33_u8; MSG];
      for _ in 0..iter {
        let (res, back) = probe.send_to(buf, echo_addr).await;
        res.unwrap();
        let (res, back) = probe.recv_from(back).await;
        let (got, _) = res.unwrap();
        assert_eq!(got, MSG, "monoio udp length");
        buf = back;
      }
      black_box(&buf);
      server.await;
      iter
    })
  }
}

/// Unix domain bulk stream through one drained connection.
#[cfg(unix)]
struct Uds64k(MonoioRt);

#[cfg(unix)]
impl SyncCase for Uds64k {
  const NAME: &'static str = "monoio";
  fn run(&mut self, _iter: u64) -> u64 {
    self.0.drive(async move {
      let path = uds_path("monoio");
      let _ = remove_file(&path);
      let listener = UnixListener::bind_with_config(
        &path,
        &ListenerOpts::new().reuse_port(false).reuse_addr(false),
      )
      .unwrap();
      let server_path = path.clone();
      let server = monoio::spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        let mut buf = vec![0_u8; CHUNK];
        let mut left = TOTAL;
        while left > 0 {
          let (res, back) = sock.read(buf).await;
          let got = res.unwrap();
          assert!(got > 0, "unexpected EOF in monoio uds pipe");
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
        let (res, back) = sock.write_all(buf).await;
        res.unwrap();
        buf = back;
        moved += CHUNK as u64;
      }
      server.await;
      TOTAL
    })
  }
}

/// Registers the `monoio` network scenes.
pub fn reg(reg: &mut Registry) {
  reg.sync(
    "net/tcp_echo_64b",
    Work::Op,
    vec![("msg_b", MSG as u64)],
    || Echo64(MonoioRt::new()),
  );
  reg.sync_once(
    "net/tcp_pipe_64k",
    Work::Byte,
    vec![("chunk_b", CHUNK as u64), ("total_b", TOTAL)],
    || Pipe64k(MonoioRt::new()),
  );
  reg.sync("net/tcp_conn_rate", Work::Op, Vec::new(), || {
    ConnRate(MonoioRt::new())
  });
  reg.sync(
    "net/udp_pingpong",
    Work::Op,
    vec![("msg_b", MSG as u64)],
    || UdpPing(MonoioRt::new()),
  );
  #[cfg(unix)]
  reg.sync_once(
    "net/uds_echo_64k",
    Work::Byte,
    vec![("chunk_b", CHUNK as u64), ("total_b", TOTAL)],
    || Uds64k(MonoioRt::new()),
  );
  reg.set_meta(META_MONOIO);
  for scene in [
    "net/tcp_echo_multi_64",
    "net/tcp_proxy_4k",
    "net/udp_batch_64",
  ] {
    reg.skip(
      scene,
      "monoio",
      Work::Op,
      Vec::new(),
      "scene not implemented for monoio",
    );
  }
  reg.skip(
    "net/tcp_echo_mesh",
    "monoio",
    Work::Op,
    Vec::new(),
    "multi-core mesh row is implemented for hio only",
  );
}
