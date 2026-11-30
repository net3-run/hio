//! Batched and coalesced datagram send guards.
//!
//! The tests pin the shapes a caller can observe without waiting: a queue
//! without destinations and a coalesced table wider than one syscall are
//! rejected with `InvalidInput` instead of silently dropping packets, and a
//! well-formed batch still reaches a real loopback peer.

#![cfg(all(unix, feature = "udp"))]

use std::{
  cell::RefCell,
  net::{SocketAddr, UdpSocket},
  os::fd::{OwnedFd, RawFd},
  rc::{Rc, Weak},
  time::Duration,
};

use hio_reactor::{
  ReactorHost, ReactorInner, Sock, SockReady, WR_READY,
  net::{sock_adopt, sock_open, sock_target},
  udp::{
    MsghdrX, UdpBatchHost, recv_msg_loop, send_msg_loop, try_send_batch, try_send_gso, udp_bind,
    udp_local_addr,
  },
};
use hio_slab::ReadyKey;
use hio_trait::{Domain, ErrorKind, IoResult, ReclaimHook, SockCfg, SockType};
use libc::{MSG_DONTWAIT, c_int};

/// Loop state of the stand-in host: the shared readiness table, nothing else.
struct MockInner {
  reactor: ReactorInner,
}

/// Minimal [`ReactorHost`] that registers handles in a bare [`ReactorInner`],
/// so the datagram guards run against real descriptors on every Unix host.
struct MockHost {
  inner: Rc<RefCell<MockInner>>,
}

impl ReactorHost for MockHost {
  type Inner = MockInner;

  fn inner_rc(&self) -> &Rc<RefCell<MockInner>> {
    &self.inner
  }

  fn register_sock(inner: &mut MockInner, _fd: RawFd, ready: &Rc<SockReady>) -> IoResult<ReadyKey> {
    Ok(inner.reactor.ready.register(Rc::downgrade(ready)))
  }

  fn unregister_sock(inner: &mut MockInner, key: ReadyKey, _fd: Option<RawFd>, _registered: bool) {
    inner.reactor.ready.unregister(key);
  }

  fn defer_unregister(_owner: &Weak<RefCell<MockInner>>, _key: ReadyKey, _fd: OwnedFd) {
    // The test never drops a handle while its loop cell is borrowed, so the
    // deferred release has nothing to keep alive past the handle itself.
  }

  fn set_write_interest(
    _inner: &mut MockInner,
    _key: ReadyKey,
    _fd: RawFd,
    _on: bool,
  ) -> IoResult<()> {
    // A fresh datagram socket accepts writes immediately, so the mock never
    // needs a kernel interest change.
    Ok(())
  }

  fn defer_write_interest(_owner: &Weak<RefCell<MockInner>>, _key: ReadyKey, _on: bool) {}

  fn add_reclaim(_inner: &mut MockInner, _hook: Weak<dyn ReclaimHook>) {}

  const WRITE_MASK: u8 = WR_READY;
  const CLEAR_READ: u8 = 0;
  const CLEAR_READ_KERNEL: u8 = 0;
  const CLEAR_WRITE: u8 = 0;
  #[cfg(target_os = "linux")]
  const SEND_FLAG: c_int = MSG_DONTWAIT | libc::MSG_NOSIGNAL;
  #[cfg(not(target_os = "linux"))]
  const SEND_FLAG: c_int = MSG_DONTWAIT;
  const RECV_FLAG: c_int = MSG_DONTWAIT;
}

impl UdpBatchHost for MockHost {
  fn recv_batch(fd: RawFd, hdr_li: &mut [MsghdrX]) -> Option<IoResult<usize>> {
    recv_msg_loop(fd, hdr_li)
  }

  fn send_batch(fd: RawFd, hdr_li: &[MsghdrX]) -> Option<IoResult<usize>> {
    send_msg_loop::<MockHost>(fd, hdr_li)
  }
}

/// Builds the mock loop.
fn new_host() -> MockHost {
  MockHost {
    inner: Rc::new(RefCell::new(MockInner {
      reactor: ReactorInner::new(),
    })),
  }
}

/// Adopts one datagram socket of the mock loop, bound to an ephemeral port.
fn adopt_bound(host: &MockHost) -> (Sock<MockHost>, SocketAddr) {
  let unbound =
    sock_open(Domain::V4, SockType::Dgram, &SockCfg::new()).expect("the test needs a socket");
  let sock = sock_adopt(host, unbound).expect("the mock accepts every handle");
  udp_bind(
    host,
    &sock,
    "127.0.0.1:0".parse().expect("loopback address"),
  )
  .expect("an ephemeral bind");
  let bound = udp_local_addr(host, &sock).expect("the bound address");
  (sock, bound)
}

/// Payload of the test datagrams; each packet carries its sequence number.
fn payload(seq: u8) -> [u8; 8] {
  let mut buf = [0u8; 8];
  buf[0] = seq;
  buf
}

/// A coalesced send wider than one syscall is rejected, not truncated.
#[test]
fn a_gso_table_over_the_batch_cap_is_rejected() {
  let driver = new_host();
  let (sock, _addr) = adopt_bound(&driver);
  let seg = payload(1);
  let seg_li: [&[u8]; 65] = [&seg; 65];
  let dest: SocketAddr = "127.0.0.1:9".parse().expect("discard address");
  let res = try_send_gso(&driver, &sock, &seg_li, dest, 8);
  let Some(Err(err)) = res else {
    panic!("a table over the batch cap must fail before any syscall");
  };
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  // The cap itself stays legal.
  let seg_li: [&[u8]; 64] = [&seg; 64];
  let _ = try_send_gso(&driver, &sock, &seg_li, dest, 8);
}

/// Queued packets without any destination are rejected with `InvalidInput`.
#[test]
fn a_batch_without_destinations_is_rejected() {
  let driver = new_host();
  let (sock, _addr) = adopt_bound(&driver);
  let pkt = payload(2);
  let pkt_li = [&pkt[..]];
  let res = try_send_batch(&driver, &sock, &pkt_li, &[]);
  let Some(Err(err)) = res else {
    panic!("a destination-less batch must fail before any syscall");
  };
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
}

/// An empty queue stays a plain zero-send.
#[test]
fn an_empty_batch_reports_zero() {
  let driver = new_host();
  let (sock, _addr) = adopt_bound(&driver);
  assert_eq!(try_send_batch(&driver, &sock, &[], &[]), Some(Ok(0)));
}

/// A well-formed batch still delivers every datagram to a real loopback peer.
#[test]
fn a_well_formed_batch_reaches_the_peer() {
  let driver = new_host();
  let (sender, sender_addr) = adopt_bound(&driver);
  let receiver = UdpSocket::bind("127.0.0.1:0").expect("peer socket");
  receiver
    .set_read_timeout(Some(Duration::from_secs(5)))
    .expect("peer timeout");
  let peer = receiver.local_addr().expect("peer address");

  let one = payload(3);
  let two = payload(4);
  let pkt_li = [&one[..], &two[..]];
  let res = try_send_batch(&driver, &sender, &pkt_li, &[peer, peer]);
  assert_eq!(res, Some(Ok(2)), "both datagrams leave without waiting");

  let mut buf = [0u8; 8];
  for seq in [3u8, 4u8] {
    let (len, from) = receiver.recv_from(&mut buf).expect("the datagram arrives");
    assert_eq!(len, 8);
    assert_eq!(buf[0], seq, "datagrams arrive in order");
    assert_eq!(from, sender_addr, "the source matches the sender socket");
  }
  // The loop still resolves the handle after the batch.
  assert!(
    sock_target(&driver, &sender).is_ok(),
    "the handle stays adopted"
  );
}
