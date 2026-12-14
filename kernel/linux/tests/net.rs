#![cfg(all(target_os = "linux", feature = "net"))]
#![cfg(not(miri))]

//! Linux socket, fixed-descriptor table and managed-pool integration tests.

#![expect(
  clippy::disallowed_macros,
  reason = "the test binary reports skipped platform cases on stderr"
)]
#![expect(
  clippy::disallowed_methods,
  reason = "the test crosses a real thread boundary to exercise the cross-core wake and process path"
)]
use std::{
  ffi::c_void,
  fs,
  future::Future,
  io,
  mem::size_of,
  net::{TcpListener, TcpStream, UdpSocket},
  ops::Deref,
  os::fd::{AsRawFd, RawFd},
  pin::pin,
  rc::Rc,
  slice::from_raw_parts,
  sync::{Mutex, MutexGuard},
  task::{Context, Poll, Waker},
  thread,
  time::{Duration, Instant},
};

use hio_linux::{LinuxDriver, LinuxManagedBuf, LinuxPlatform, LinuxSock};
use hio_slab::SlotKey;
use hio_trait::{
  Domain, DriverCfg, IoBuf, IoBufMut, IoDriver, IoError, NetDriver, NetStdDriver, Platform, SetLen,
  SockCfg, SockType,
};
use libc::{
  IPPROTO_IPV6, IPPROTO_TCP, IPV6_V6ONLY, SO_REUSEADDR, SO_REUSEPORT, SO_SNDBUF, SOL_SOCKET,
};

/// The `io_uring` loop of a test driver.
fn uring<D: Deref<Target = hio_linux::LinuxDriver>>(driver: &D) -> &hio_uring::UringDriver {
  driver.as_uring().expect("the io_uring backend")
}

/// The `io_uring` socket behind a portable handle.
fn uring_sock(sock: &LinuxSock) -> &hio_uring::UringSock {
  match sock {
    LinuxSock::Uring(sock) => sock,
    #[cfg(feature = "poll")]
    LinuxSock::Poll(_) => panic!("the epoll backend has no ring poll"),
  }
}

/// Wall-clock bound of one asynchronous operation in a test.
const OP_TIMEOUT: Duration = Duration::from_secs(5);

/// Sleep slice used between completion polls.
const WAIT_SLICE: Duration = Duration::from_millis(20);

/// Serializes process-wide descriptor assertions across parallel tests.
#[expect(
  clippy::disallowed_types,
  reason = "process-wide descriptor counts must not race parallel tests"
)]
static NET_LOCK: Mutex<()> = Mutex::new(());

/// Acquires the descriptor lock, ignoring a poisoned writer.
fn net_lock() -> MutexGuard<'static, ()> {
  NET_LOCK.lock().unwrap_or_else(|err| err.into_inner())
}

/// Number of descriptors this process currently holds open.
fn open_fd_cnt() -> usize {
  fs::read_dir("/proc/self/fd")
    .expect("fd directory is unavailable")
    .count()
}

/// Creates one driver with `cfg`.
fn new_driver(cfg: DriverCfg) -> Rc<LinuxDriver> {
  LinuxPlatform::new_driver(&cfg)
    .expect("driver creation failed")
    .0
}

/// Drives `fut` to completion on `driver`, waiting between polls.
fn block_on<F: Future>(driver: &LinuxDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let waker = Waker::noop();
  let mut cx = Context::from_waker(waker);
  let deadline = Instant::now() + OP_TIMEOUT;
  loop {
    match fut.as_mut().poll(&mut cx) {
      Poll::Ready(out) => return out,
      Poll::Pending => {
        assert!(Instant::now() < deadline, "operation did not complete");
        driver.submit_wait(Some(WAIT_SLICE)).expect("wait failed");
      }
    }
  }
}

/// Waits for one submitted slot and returns its completion.
fn pump_one(driver: &LinuxDriver, key: SlotKey) -> (i32, u32) {
  let deadline = Instant::now() + OP_TIMEOUT;
  loop {
    if let Some(res) = uring(&driver).take_slot_res(key) {
      return res;
    }
    assert!(Instant::now() < deadline, "operation did not complete");
    driver.submit_wait(Some(WAIT_SLICE)).expect("wait failed");
  }
}

/// Reads one integer socket option.
fn get_opt_int(fd: RawFd, level: libc::c_int, opt: libc::c_int) -> libc::c_int {
  let mut val: libc::c_int = 0;
  let mut len = size_of::<libc::c_int>() as libc::socklen_t;
  // SAFETY: `val` and `len` are live locals, and the kernel writes one `c_int`
  // through the pointer without exceeding the storage size.
  let res = unsafe {
    libc::getsockopt(
      fd,
      level,
      opt,
      (&raw mut val).cast::<c_void>(),
      &raw mut len,
    )
  };
  assert_eq!(res, 0, "getsockopt {level}/{opt} failed");
  val
}

/// Reads one descriptor flag set.
fn fcntl_flag(fd: RawFd, cmd: libc::c_int) -> libc::c_int {
  // SAFETY: both commands used by this suite only read descriptor flags.
  unsafe { libc::fcntl(fd, cmd) }
}

/// Asserts that `fd` no longer names an open descriptor.
fn assert_fd_closed(fd: RawFd) {
  // SAFETY: `F_GETFD` only reads the descriptor flags.
  let res = unsafe { libc::fcntl(fd, libc::F_GETFD) };
  assert_eq!(res, -1, "descriptor {fd} is still open");
  assert_eq!(
    IoError::from(io::Error::last_os_error()).raw_os_error(),
    Some(libc::EBADF),
    "descriptor {fd} failed for the wrong reason"
  );
}

/// Fills one buffer with `payload`, advancing its visible length.
fn fill_buf(buf: &mut LinuxManagedBuf, payload: &[u8]) {
  // SAFETY: the loop initializes exactly `0..payload.len()`, which `set_len`
  // publishes.
  let uninit = unsafe { IoBufMut::as_uninit(buf) };
  for (dst, src) in uninit.iter_mut().zip(payload) {
    dst.write(*src);
  }
  // SAFETY: every byte below `payload.len()` was just initialized.
  unsafe { SetLen::set_len(buf, payload.len()) };
}

#[test]
fn sock_open_applies_cfg_and_cross_thread_adopt() {
  let _lock = net_lock();
  let driver = new_driver(DriverCfg::new());
  let cfg = SockCfg::new()
    .with_reuse_addr(true)
    .with_reuse_port(true)
    .with_nodelay(true)
    .with_snd_buf(Some(65_536))
    .with_rcv_buf(Some(65_536));
  let unbound = driver
    .sock_open(Domain::V4, SockType::Stream, &cfg)
    .expect("socket open failed");
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  let raw = unbound.as_raw_fd();
  assert_eq!(get_opt_int(raw, SOL_SOCKET, SO_REUSEADDR), 1);
  assert_eq!(get_opt_int(raw, SOL_SOCKET, SO_REUSEPORT), 1);
  assert_eq!(get_opt_int(raw, IPPROTO_TCP, libc::TCP_NODELAY), 1);
  assert!(
    get_opt_int(raw, SOL_SOCKET, SO_SNDBUF) >= 65_536,
    "send buffer was not applied"
  );
  assert!(
    get_opt_int(raw, SOL_SOCKET, libc::SO_RCVBUF) >= 65_536,
    "receive buffer was not applied"
  );
  assert_ne!(
    fcntl_flag(raw, libc::F_GETFL) & libc::O_NONBLOCK,
    0,
    "socket is blocking"
  );
  assert_ne!(
    fcntl_flag(raw, libc::F_GETFD) & libc::FD_CLOEXEC,
    0,
    "close-on-exec is not set"
  );

  // The configured handle moves by value to another thread and is adopted on a
  // loop that lives only there.
  let worker = thread::spawn(move || {
    let driver = new_driver(DriverCfg::new());
    let sock = driver
      .sock_adopt(unbound)
      .expect("cross-thread adopt failed");
    assert_eq!(sock.domain(), Domain::V4);
    block_on(&driver, driver.sock_close(sock)).expect("cross-thread close failed");
  });
  worker.join().expect("adopting thread panicked");

  // IPv6 may be absent in a sandbox, so the datagram case is skipped there.
  let v6_cfg = SockCfg::new().with_v6_only(Some(true));
  match driver.sock_open(Domain::V6, SockType::Dgram, &v6_cfg) {
    Ok(unbound) => {
      let raw = unbound.as_raw_fd();
      assert_eq!(get_opt_int(raw, IPPROTO_IPV6, IPV6_V6ONLY), 1);
      assert_eq!(unbound.sock_type(), SockType::Dgram);
      let sock = driver.sock_adopt(unbound).expect("v6 adopt failed");
      block_on(&driver, driver.sock_close(sock)).expect("v6 close failed");
    }
    Err(err) if err.raw_os_error() == Some(libc::EAFNOSUPPORT) => {
      eprintln!("skipping IPv6 case: {err}");
    }
    Err(err) => panic!("IPv6 socket open failed: {err}"),
  }
}

#[test]
fn fixed_fd_reuse_poll_and_overflow_fallback() {
  let _lock = net_lock();
  let driver = new_driver(DriverCfg::new().with_fixed_fd_cap(2));
  assert_eq!(uring(&driver).fixed_fd_cap(), 2);
  assert!(
    !uring(&driver).fixed_fd_active(),
    "table registered too early"
  );

  let mut sock_li = Vec::new();
  for _ in 0..3 {
    let unbound = driver
      .sock_open(Domain::V4, SockType::Dgram, &SockCfg::new())
      .expect("socket open failed");
    sock_li.push(driver.sock_adopt(unbound).expect("adopt failed"));
  }
  assert!(uring(&driver).fixed_fd_active(), "table was not registered");
  assert_eq!(sock_li[0].fixed_idx(), Some(0));
  assert_eq!(sock_li[1].fixed_idx(), Some(1));
  assert_eq!(
    sock_li[2].fixed_idx(),
    None,
    "overflow did not fall back to a raw descriptor"
  );
  assert_eq!(uring(&driver).fixed_fd_live_cnt(), 2);

  // Both the fixed-index entry and the raw-descriptor fallback must be writable.
  let mask = libc::POLLOUT as u32;
  let key_li = [
    uring(&driver)
      .submit_poll_sock(uring_sock(&sock_li[0]), mask)
      .expect("fixed poll failed"),
    uring(&driver)
      .submit_poll_sock(uring_sock(&sock_li[2]), mask)
      .expect("raw poll failed"),
  ];
  for key in key_li {
    let (res, _) = pump_one(&driver, key);
    assert_ne!(
      res & libc::POLLOUT as i32,
      0,
      "poll completion missed POLLOUT: {res}"
    );
  }

  let sock0 = sock_li.remove(0);
  block_on(&driver, driver.sock_close(sock0)).expect("close failed");
  assert_eq!(uring(&driver).fixed_fd_live_cnt(), 1);

  // The released index is handed to the next socket before the table grows.
  let unbound = driver
    .sock_open(Domain::V4, SockType::Dgram, &SockCfg::new())
    .expect("socket open failed");
  let sock3 = driver.sock_adopt(unbound).expect("adopt failed");
  assert_eq!(sock3.fixed_idx(), Some(0), "released index was not reused");

  for sock in sock_li {
    block_on(&driver, driver.sock_close(sock)).expect("close failed");
  }
  block_on(&driver, driver.sock_close(sock3)).expect("close failed");
  assert_eq!(uring(&driver).fixed_fd_live_cnt(), 0);

  // A zero capacity disables registration entirely and keeps raw descriptors.
  let driver = new_driver(DriverCfg::new().with_fixed_fd_cap(0));
  let unbound = driver
    .sock_open(Domain::V4, SockType::Dgram, &SockCfg::new())
    .expect("socket open failed");
  let sock = driver.sock_adopt(unbound).expect("adopt failed");
  assert!(
    !uring(&driver).fixed_fd_active(),
    "empty table became active"
  );
  assert_eq!(sock.fixed_idx(), None);
  let key = uring(&driver)
    .submit_poll_sock(uring_sock(&sock), mask)
    .expect("raw poll failed");
  let (res, _) = pump_one(&driver, key);
  assert_ne!(res & libc::POLLOUT as i32, 0);
  block_on(&driver, driver.sock_close(sock)).expect("close failed");
}

#[test]
fn sock_from_std_tcp_and_udp_adopt_nonblocking() {
  let _lock = net_lock();
  let driver = new_driver(DriverCfg::new().with_fixed_fd_cap(4));
  let listener = TcpListener::bind("127.0.0.1:0").expect("tcp bind failed");
  let addr = listener.local_addr().expect("local address failed");
  let _client = TcpStream::connect(addr).expect("connect failed");
  let (server, _peer) = listener.accept().expect("accept failed");
  assert_eq!(
    fcntl_flag(server.as_raw_fd(), libc::F_GETFL) & libc::O_NONBLOCK,
    0,
    "std stream was already non-blocking"
  );
  let sock = driver.sock_from_std_tcp(server).expect("tcp adopt failed");
  assert!(sock.fixed_idx().is_some(), "tcp socket missed fixed slot");
  assert_ne!(
    fcntl_flag(sock.raw_fd(), libc::F_GETFL) & libc::O_NONBLOCK,
    0,
    "tcp adopt kept the stream blocking"
  );
  let key = uring(&driver)
    .submit_poll_sock(uring_sock(&sock), libc::POLLOUT as u32)
    .expect("tcp poll failed");
  let (res, _) = pump_one(&driver, key);
  assert_ne!(res & libc::POLLOUT as i32, 0);
  let tcp_raw = sock.raw_fd();
  block_on(&driver, driver.sock_close(sock)).expect("tcp close failed");
  assert_fd_closed(tcp_raw);

  let udp = UdpSocket::bind("127.0.0.1:0").expect("udp bind failed");
  assert_eq!(
    fcntl_flag(udp.as_raw_fd(), libc::F_GETFL) & libc::O_NONBLOCK,
    0,
    "std datagram socket was already non-blocking"
  );
  let sock = driver.sock_from_std_udp(udp).expect("udp adopt failed");
  assert!(sock.fixed_idx().is_some(), "udp socket missed fixed slot");
  assert_ne!(
    fcntl_flag(sock.raw_fd(), libc::F_GETFL) & libc::O_NONBLOCK,
    0,
    "udp adopt kept the socket blocking"
  );
  let key = uring(&driver)
    .submit_poll_sock(uring_sock(&sock), libc::POLLOUT as u32)
    .expect("udp poll failed");
  let (res, _) = pump_one(&driver, key);
  assert_ne!(res & libc::POLLOUT as i32, 0);
  let udp_raw = sock.raw_fd();
  block_on(&driver, driver.sock_close(sock)).expect("udp close failed");
  assert_fd_closed(udp_raw);
}

#[test]
fn buf_pool_alloc_cap_and_reclaim_idle() {
  let _lock = net_lock();
  let driver = new_driver(DriverCfg::new());
  let pool = driver.buf_pool_new(4, 4096).expect("pool creation failed");
  assert_eq!(pool.buf_cap(), 4);
  assert_eq!(pool.buf_len(), 4096);

  let mut buf_li = Vec::new();
  for _ in 0..4 {
    buf_li.push(pool.alloc().expect("alloc failed"));
  }
  assert!(pool.alloc().is_err(), "over-capacity alloc succeeded");
  assert_eq!(pool.live_buf_cnt(), 4);
  assert!(pool.live_arena_cnt() >= 1, "no arena was mapped");

  let mut buf = buf_li.pop().expect("buffer missing");
  let payload: &[u8] = b"hio";
  fill_buf(&mut buf, payload);
  assert_eq!(&buf[..], payload);
  assert_eq!(<LinuxManagedBuf as AsRef<[u8]>>::as_ref(&buf), payload);
  assert_eq!(IoBuf::buf_len(&buf), payload.len());
  assert_eq!(IoBufMut::buf_cap(&buf), 4096);

  let (raw, ptr, len) = IoBuf::into_raw(buf);
  assert_eq!(len, payload.len());
  // SAFETY: the token keeps the block alive and `ptr` addresses its
  // initialized prefix.
  let seen = unsafe { from_raw_parts(ptr, len) };
  assert_eq!(seen, payload);
  // SAFETY: `raw` is the token from the decomposition just above.
  let buf = unsafe { <LinuxManagedBuf as IoBuf>::from_raw(raw) };
  assert_eq!(&buf[..], payload);

  let (raw, ptr, cap) = IoBufMut::into_raw_mut(buf);
  assert_eq!(cap, 4096);
  // SAFETY: the token keeps the block alive and `ptr` addresses its writable
  // base.
  unsafe { ptr.write(b'z') };
  // SAFETY: `raw` is the token from the decomposition just above.
  let buf = unsafe { <LinuxManagedBuf as IoBuf>::from_raw(raw) };
  assert_eq!(buf[0], b'z');
  drop(buf);

  drop(buf_li);
  assert_eq!(pool.live_buf_cnt(), 0);
  for _ in 0..16 {
    driver.reclaim_idle();
    if pool.live_arena_cnt() == 0 && pool.mapped_byte_cnt() == 0 {
      break;
    }
  }
  assert_eq!(pool.live_arena_cnt(), 0, "idle arena was not reclaimed");
  assert_eq!(pool.mapped_byte_cnt(), 0, "mapped bytes were not reclaimed");

  for (buf_cap, buf_len) in [(0u16, 4096u32), (4, 0)] {
    let err = driver
      .buf_pool_new(buf_cap, buf_len)
      .err()
      .expect("zero geometry was accepted");
    assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
  }

  // A length beyond the largest class is served from the heap.
  let big = driver
    .buf_pool_new(4, 100_000)
    .expect("big pool creation failed");
  let mut buf = big.alloc().expect("big alloc failed");
  assert_eq!(IoBufMut::buf_cap(&buf), 100_000);
  fill_buf(&mut buf, b"x");
  assert_eq!(&buf[..], &b"x"[..]);
  assert_eq!(big.live_buf_cnt(), 1);
  assert_eq!(big.live_arena_cnt(), 0, "heap buffer touched an arena");
  drop(buf);
  assert_eq!(big.live_buf_cnt(), 0);
}

#[test]
fn drop_sock_releases_slot_and_closes_fd() {
  let _lock = net_lock();
  let driver = new_driver(DriverCfg::new().with_fixed_fd_cap(1));
  let unbound = driver
    .sock_open(Domain::V4, SockType::Dgram, &SockCfg::new())
    .expect("socket open failed");
  let raw = unbound.as_raw_fd();
  let sock = driver.sock_adopt(unbound).expect("adopt failed");
  assert_eq!(sock.fixed_idx(), Some(0));
  assert_eq!(uring(&driver).fixed_fd_live_cnt(), 1);

  // Dropping the handle returns the slot and closes the descriptor even though
  // no close operation was submitted.
  drop(sock);
  assert_eq!(
    uring(&driver).fixed_fd_live_cnt(),
    0,
    "dropped socket kept its slot"
  );
  assert_fd_closed(raw);

  let unbound = driver
    .sock_open(Domain::V4, SockType::Dgram, &SockCfg::new())
    .expect("socket open failed");
  let raw = unbound.as_raw_fd();
  let sock = driver.sock_adopt(unbound).expect("adopt failed");
  assert_eq!(sock.fixed_idx(), Some(0), "released slot was not reused");
  drop(sock);
  assert_fd_closed(raw);
  assert_eq!(uring(&driver).fixed_fd_live_cnt(), 0);
}

#[test]
fn drop_driver_before_sock_closes_fd_without_panic() {
  let _lock = net_lock();
  let driver = new_driver(DriverCfg::new().with_fixed_fd_cap(1));
  let unbound = driver
    .sock_open(Domain::V4, SockType::Dgram, &SockCfg::new())
    .expect("socket open failed");
  let raw = unbound.as_raw_fd();
  let sock = driver.sock_adopt(unbound).expect("adopt failed");
  assert_eq!(uring(&driver).fixed_fd_live_cnt(), 1);

  // The handle outlives its loop: the weak back-reference must not resurrect
  // the torn-down table, and the owned descriptor still closes.
  drop(driver);
  drop(sock);
  assert_fd_closed(raw);
}

#[test]
fn sock_close_polled_once_then_dropped_closes_fd() {
  let _lock = net_lock();
  let driver = new_driver(DriverCfg::new().with_fixed_fd_cap(1));
  let unbound = driver
    .sock_open(Domain::V4, SockType::Dgram, &SockCfg::new())
    .expect("socket open failed");
  let raw = unbound.as_raw_fd();
  let sock = driver.sock_adopt(unbound).expect("adopt failed");

  let first = {
    let mut fut = pin!(driver.sock_close(sock));
    let waker = Waker::noop();
    let mut cx = Context::from_waker(waker);
    fut.as_mut().poll(&mut cx)
  };
  assert_eq!(
    uring(&driver).fixed_fd_live_cnt(),
    0,
    "close kept its fixed slot"
  );
  match first {
    Poll::Ready(res) => {
      // An inline completion already owns the descriptor.
      res.expect("inline close failed");
      assert_fd_closed(raw);
    }
    Poll::Pending => {
      // The dropped future leaves the close in flight instead of cancelling it,
      // so the kernel still finishes it after one more turn.
      let deadline = Instant::now() + OP_TIMEOUT;
      loop {
        driver.submit_wait(Some(WAIT_SLICE)).expect("wait failed");
        if fcntl_flag(raw, libc::F_GETFD) == -1 {
          break;
        }
        assert!(Instant::now() < deadline, "close never reached the kernel");
      }
      assert_fd_closed(raw);
      assert_eq!(driver.live_slot_cnt(), 0, "orphan close kept its slot");
    }
  }
}

#[test]
fn sock_open_rejects_out_of_range_buf_without_fd_leak() {
  let _lock = net_lock();
  let driver = new_driver(DriverCfg::new());
  let before = open_fd_cnt();
  for cfg in [
    SockCfg::new().with_snd_buf(Some(usize::MAX)),
    SockCfg::new().with_rcv_buf(Some(usize::MAX)),
  ] {
    let err = driver
      .sock_open(Domain::V4, SockType::Stream, &cfg)
      .err()
      .expect("out-of-range buffer size was accepted");
    assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
  }
  assert_eq!(
    open_fd_cnt(),
    before,
    "a rejected socket option leaked a descriptor"
  );
}

#[test]
fn heap_buf_raw_round_trip_and_token_drop() {
  let _lock = net_lock();
  let driver = new_driver(DriverCfg::new());
  let pool = driver
    .buf_pool_new(2, 100_000)
    .expect("big pool creation failed");
  let mut buf = pool.alloc().expect("big alloc failed");
  assert_eq!(IoBufMut::buf_cap(&buf), 100_000);
  assert_eq!(pool.live_arena_cnt(), 0, "heap buffer touched an arena");

  fill_buf(&mut buf, b"heap");
  let (raw, ptr, len) = IoBuf::into_raw(buf);
  assert_eq!(len, 4);
  assert_eq!(pool.live_buf_cnt(), 1, "raw token lost the rented count");
  // SAFETY: the token keeps the allocation alive and `ptr` addresses its
  // initialized prefix.
  assert_eq!(unsafe { from_raw_parts(ptr, len) }, b"heap");
  // SAFETY: `raw` is the token from the decomposition just above.
  let buf = unsafe { <LinuxManagedBuf as IoBuf>::from_raw(raw) };

  let (raw, ptr, cap) = IoBufMut::into_raw_mut(buf);
  assert_eq!(cap, 100_000);
  assert_eq!(pool.live_buf_cnt(), 1);
  // SAFETY: the token keeps the block alive and `ptr` addresses its writable
  // base.
  unsafe { ptr.write(b'z') };
  // SAFETY: `raw` is the token from the decomposition just above.
  let buf = unsafe { <LinuxManagedBuf as IoBuf>::from_raw(raw) };
  assert_eq!(buf[0], b'z');

  // An orphaned token alone still releases the rented slot.
  drop(buf);
  assert_eq!(pool.live_buf_cnt(), 0);
  let (raw, _ptr, _cap) = IoBufMut::into_raw_mut(pool.alloc().expect("big alloc failed"));
  assert_eq!(pool.live_buf_cnt(), 1);
  drop(raw);
  assert_eq!(pool.live_buf_cnt(), 0, "raw token kept the rented count");
}

#[test]
fn reclaim_idle_keeps_live_buf() {
  let _lock = net_lock();
  let driver = new_driver(DriverCfg::new());
  let pool = driver.buf_pool_new(2, 4096).expect("pool creation failed");
  let buf = pool.alloc().expect("alloc failed");
  assert_eq!(pool.live_buf_cnt(), 1);

  // The reclaim hook is reachable through the rented buffer's shared state, and
  // a live buffer must not make it panic.
  driver.reclaim_idle();
  assert_eq!(pool.live_buf_cnt(), 1);
  assert!(pool.live_arena_cnt() >= 1);

  drop(buf);
  assert_eq!(pool.live_buf_cnt(), 0);
  driver.reclaim_idle();
  drop(pool);
  driver.reclaim_idle();
}

#[test]
fn submit_poll_sock_rejects_foreign_driver() {
  let _lock = net_lock();
  let driver = new_driver(DriverCfg::new());
  let other = new_driver(DriverCfg::new());
  let unbound = driver
    .sock_open(Domain::V4, SockType::Dgram, &SockCfg::new())
    .expect("socket open failed");
  let raw = unbound.as_raw_fd();
  let sock = driver.sock_adopt(unbound).expect("adopt failed");

  let err = uring(&other)
    .submit_poll_sock(uring_sock(&sock), libc::POLLIN as u32)
    .expect_err("a foreign driver accepted the socket");
  assert_eq!(err.kind(), io::ErrorKind::InvalidInput);

  block_on(&driver, driver.sock_close(sock)).expect("close failed");
  assert_fd_closed(raw);
}
