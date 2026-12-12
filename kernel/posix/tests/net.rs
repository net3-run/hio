#![cfg(all(unix, feature = "net"))]

//! Address decoder tests of the shared socket buffer.

use std::{
  io,
  mem::size_of,
  net::SocketAddr,
  os::fd::{AsRawFd, FromRawFd, OwnedFd},
  time::Duration,
};

use hio_posix::{
  net::SockAddrBuf,
  net_ext::{set_linger, sock_linger},
};
use libc::{sockaddr_in, sockaddr_in6, socklen_t};

/// Decodes `addr` while claiming the kernel wrote only `len` bytes.
fn with_len(addr: SocketAddr, len: socklen_t) -> io::Result<SocketAddr> {
  let mut buf = SockAddrBuf::from_addr(addr);
  buf.set_len(len);
  buf.to_addr().map_err(Into::into)
}

#[test]
fn from_addr_round_trips_every_variant() {
  for addr in [
    "127.0.0.1:8080"
      .parse::<SocketAddr>()
      .expect("bad v4 address"),
    "[::1]:8080".parse::<SocketAddr>().expect("bad v6 address"),
    "[fe80::1%4]:53"
      .parse::<SocketAddr>()
      .expect("bad scoped v6 address"),
  ] {
    let buf = SockAddrBuf::from_addr(addr);
    assert_eq!(buf.to_addr().expect("decoding failed"), addr);
  }
}

#[test]
fn addr_len_rejects_truncated_address() {
  let v4: SocketAddr = "127.0.0.1:80".parse().expect("bad v4 address");
  assert_eq!(
    with_len(v4, 0)
      .expect_err("zero length was accepted")
      .kind(),
    io::ErrorKind::InvalidData
  );
  assert_eq!(
    with_len(v4, size_of::<sockaddr_in>() as socklen_t - 1)
      .expect_err("truncated v4 length was accepted")
      .kind(),
    io::ErrorKind::InvalidData
  );
  let v6: SocketAddr = "[::1]:80".parse().expect("bad v6 address");
  assert_eq!(
    with_len(v6, size_of::<sockaddr_in6>() as socklen_t - 1)
      .expect_err("truncated v6 length was accepted")
      .kind(),
    io::ErrorKind::InvalidData
  );
}

#[test]
fn uninit_reports_an_unsupported_family() {
  let buf = SockAddrBuf::uninit();
  assert_eq!(
    buf
      .to_addr()
      .expect_err("an untouched buffer has no address")
      .kind(),
    io::ErrorKind::Unsupported
  );
}

#[test]
fn linger_round_trips_through_the_kernel() {
  // SAFETY: `socket` only reads its argument list and returns a fresh stream
  // descriptor or -1.
  let raw = unsafe { libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0) };
  assert!(raw >= 0, "socket: {}", io::Error::last_os_error());
  // SAFETY: `raw` is a fresh descriptor this test owns, closed when it drops.
  let fd = unsafe { OwnedFd::from_raw_fd(raw) };
  let raw = fd.as_raw_fd();
  let dur = Duration::from_secs(5);
  set_linger(raw, Some(dur)).expect("setting a linger timeout failed");
  assert_eq!(
    sock_linger(raw).expect("reading a linger timeout failed"),
    Some(dur)
  );
  // A positive sub-second duration rounds up to one second instead of turning
  // into an abortive close.
  set_linger(raw, Some(Duration::from_millis(500))).expect("setting a sub-second linger failed");
  assert_eq!(
    sock_linger(raw).expect("reading a sub-second linger failed"),
    Some(Duration::from_secs(1))
  );
  // Only a zero duration maps to `l_linger = 0`.
  set_linger(raw, Some(Duration::ZERO)).expect("setting a zero linger failed");
  assert_eq!(
    sock_linger(raw).expect("reading a zero linger failed"),
    Some(Duration::ZERO)
  );
  set_linger(raw, None).expect("clearing the linger timeout failed");
  assert_eq!(
    sock_linger(raw).expect("reading a cleared linger timeout failed"),
    None
  );
}
