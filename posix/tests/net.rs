#![cfg(all(unix, feature = "net"))]

//! Address decoder tests of the shared socket buffer.

use std::{io, mem::size_of, net::SocketAddr};

use hio_posix::net::SockAddrBuf;
use libc::{sockaddr_in, sockaddr_in6, socklen_t};

/// Decodes `addr` while claiming the kernel wrote only `len` bytes.
fn with_len(addr: SocketAddr, len: socklen_t) -> io::Result<SocketAddr> {
  let mut buf = SockAddrBuf::from_addr(addr);
  buf.set_len(len);
  buf.to_addr().map_err(Into::into)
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
