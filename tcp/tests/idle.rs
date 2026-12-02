//! Idle batch watch, readiness and new socket tuning on the mock and Linux
//! backends.
//!
//! The mock tests drive every future between deterministic loop steps, so they
//! need no host socket and run unchanged under Miri. The Linux tests exercise
//! both real loops over one loopback pair.

use std::{
  future::Future,
  io::Write,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_exec::{Executor, spawn_local, yield_now};
use hio_mock::MockDriver;
use hio_net::{NetCore, SockOpt, Unbound};
use hio_tcp::{TcpStream, idle_set};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, ErrorKind, IdleEvent,
  NetDriver, SockCfg, SockKeepAlive, SockType, TcpDriver,
};

/// Listener backlog used by every mock listener.
const BACKLOG: i32 = 128;

/// Loop steps one mock future may spend before the test fails.
const STEP_MAX: usize = 8_000_000;

/// Connections of the smoke test; Miri keeps a short run.
#[cfg(not(miri))]
const CONN_CNT: usize = 1000;
#[cfg(miri)]
const CONN_CNT: usize = 32;

/// Wildcard loopback address of the mock fabric.
fn any_addr() -> SocketAddr {
  "127.0.0.1:0".parse().expect("wildcard address")
}

/// Drives one future to completion between mock loop steps.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  for _ in 0..STEP_MAX {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    let _ = driver.tick();
  }
  panic!("mock idle operation did not finish");
}

/// Opens one listener on the mock fabric.
fn open_listener(driver: &Rc<MockDriver>) -> (hio_mock::MockSock, SocketAddr) {
  let unbound = driver
    .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
    .expect("open listener handle");
  let listener = driver.sock_adopt(unbound).expect("adopt listener");
  driver
    .tcp_bind(&listener, any_addr())
    .expect("bind listener");
  driver.tcp_listen(&listener, BACKLOG).expect("listen");
  let addr = driver.tcp_local_addr(&listener).expect("listener address");
  (listener, addr)
}

/// Creates one connected client/server pair over the mock fabric.
fn open_pair(driver: &Rc<MockDriver>) -> (TcpStream<MockDriver>, TcpStream<MockDriver>) {
  let (listener, addr) = open_listener(driver);
  let core = NetCore::new(Rc::clone(driver));
  let client = block_on(driver, TcpStream::connect(core.clone(), addr)).expect("connect client");
  let (raw, _peer) =
    block_on(driver, driver.tcp_accept_unbound(&listener)).expect("accept connection");
  let server = TcpStream::from_unbound(core, Unbound::from_raw(raw)).expect("adopt server");
  (client, server)
}

#[test]
fn socket_options_carry_the_new_tuning_fields() {
  let opt = SockOpt::new().with_tcp_defer_accept(30);
  assert_eq!(opt.as_cfg().tcp_defer_accept, Some(30));
  assert_eq!(SockOpt::new().as_cfg().tcp_defer_accept, None);

  let keepalive = SockKeepAlive::default().with_probe_cnt(Some(4));
  assert_eq!(keepalive.probe_cnt, Some(4));
  assert_eq!(SockKeepAlive::default().probe_cnt, None);
}

#[test]
fn mock_idle_wait_wakes_under_the_executor() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let (mut client, server) = open_pair(&driver);
  let core = NetCore::new(Rc::clone(&driver));
  let mut set = idle_set(core).expect("idle set");
  let _idle = set
    .park(server, 31)
    .map_err(|(_, err)| err)
    .expect("park server");

  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (cnt, event) = exec.block_on(async move {
    let waiter = spawn_local(async move {
      let mut out = [IdleEvent {
        token: 0,
        hup: false,
      }; 4];
      let cnt = set.wait_ready(&mut out).await.expect("wait ready");
      (cnt, out[0])
    });
    // Let the waiter park before the peer writes, so the wake has to come from
    // the driver and not from the first poll finding queued bytes.
    yield_now().await;
    let (res, _back) = client.write(b"x".to_vec()).await;
    res.expect("client write");
    waiter.await.expect("waiter joins")
  });
  assert_eq!(cnt, 1);
  assert_eq!(event.token, 31);
  assert!(!event.hup);
}

#[test]
fn mock_readable_wakes_under_the_executor() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let (mut client, server) = open_pair(&driver);

  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let waiter = spawn_local(async move { server.readable().await });
    yield_now().await;
    let (res, _back) = client.write(b"x".to_vec()).await;
    res.expect("client write");
    waiter.await.expect("waiter joins").expect("readable");
  });
}

#[test]
fn mock_park_wait_unpark_echoes_payload() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let (mut client, server) = open_pair(&driver);
  let core = NetCore::new(Rc::clone(&driver));
  let mut set = idle_set(core).expect("idle set");

  let idle = set
    .park(server, 7)
    .map_err(|(_, e)| e)
    .expect("park server");
  let (res, back) = block_on(&driver, client.write(b"ping".to_vec()));
  assert_eq!(res.expect("client write"), 4);
  assert_eq!(back, b"ping");

  let mut out = [IdleEvent {
    token: 0,
    hup: false,
  }; 4];
  let cnt = block_on(&driver, set.wait_ready(&mut out)).expect("wait ready");
  assert_eq!(cnt, 1);
  assert_eq!(out[0].token, 7);
  assert!(!out[0].hup);

  let mut server = set.unpark(idle).expect("unpark server");
  let (res, buf) = block_on(&driver, server.read(vec![0u8; 8]));
  let read = res.expect("server read");
  assert_eq!(read, 4);
  assert_eq!(&buf[..read], b"ping");
}

#[test]
fn mock_peer_close_reports_a_hang_up() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let (client, server) = open_pair(&driver);
  let core = NetCore::new(Rc::clone(&driver));
  let mut set = idle_set(core).expect("idle set");

  let idle = set
    .park(server, 3)
    .map_err(|(_, e)| e)
    .expect("park server");
  drop(client);

  let mut out = [IdleEvent {
    token: 0,
    hup: false,
  }; 4];
  let cnt = block_on(&driver, set.wait_ready(&mut out)).expect("wait ready");
  assert_eq!(cnt, 1);
  assert_eq!(out[0].token, 3);
  assert!(out[0].hup, "a closed peer must report a hang-up");
  set.close(idle);
}

#[test]
fn mock_park_refuses_a_pending_managed_window() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let (mut client, mut server) = open_pair(&driver);
  let (res, _back) = block_on(&driver, client.write(b"abc".to_vec()));
  res.expect("client write");

  {
    let pending = block_on(&driver, server.fill_buf()).expect("fill window");
    assert!(!pending.is_empty(), "the window holds the queued bytes");
  }

  let core = NetCore::new(Rc::clone(&driver));
  let mut set = idle_set(core).expect("idle set");
  match set.park(server, 1) {
    Ok(_) => panic!("a buffered window must not be parked"),
    Err((stream, err)) => {
      assert_eq!(err.kind(), ErrorKind::WouldBlock);
      // The stream comes back with its buffered window intact.
      assert!(stream.has_buffered_read());
    }
  }
}

#[test]
fn mock_close_releases_the_parked_endpoint() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let (_client, server) = open_pair(&driver);
  let core = NetCore::new(Rc::clone(&driver));
  let mut set = idle_set(core).expect("idle set");

  let before = driver.live_ep_cnt();
  let idle = set
    .park(server, 5)
    .map_err(|(_, e)| e)
    .expect("park server");
  assert_eq!(driver.live_ep_cnt(), before, "parking keeps the endpoint");
  set.close(idle);
  assert_eq!(driver.live_ep_cnt(), before - 1, "closing releases it");
}

#[test]
fn mock_readable_waits_for_data_and_answers_after_a_write() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let (mut client, server) = open_pair(&driver);

  let mut readable = pin!(server.readable());
  let mut cx = Context::from_waker(Waker::noop());
  assert!(matches!(readable.as_mut().poll(&mut cx), Poll::Pending));

  let (res, _back) = block_on(&driver, client.write(b"x".to_vec()));
  res.expect("client write");
  assert!(block_on(&driver, readable).is_ok());
}

#[test]
fn mock_thousand_idle_connections_report_ready() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let mut set = idle_set(core).expect("idle set");
  let mut client_li = Vec::with_capacity(CONN_CNT);

  for idx in 0..CONN_CNT {
    let (mut client, server) = open_pair(&driver);
    let (res, _back) = block_on(&driver, client.write(vec![1u8]));
    res.expect("client write");
    let _idle = set
      .park(server, idx as u64)
      .map_err(|(_, e)| e)
      .expect("park server");
    client_li.push(client);
  }

  let mut out = vec![
    IdleEvent {
      token: 0,
      hup: false,
    };
    CONN_CNT
  ];
  let cnt = block_on(&driver, set.wait_ready(&mut out)).expect("wait ready");
  assert_eq!(cnt, CONN_CNT);

  drop(set);
  drop(client_li);
  assert_eq!(driver.live_ep_cnt(), 0, "every endpoint was released");
}

#[cfg(target_os = "linux")]
mod linux {
  use std::net::{Ipv6Addr, TcpListener as StdListener, TcpStream as StdStream};

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::IoDriver;

  use super::*;

  /// Loop steps one real-loop future may spend before the test fails.
  const LINUX_STEP_MAX: usize = 100_000;

  /// Drives one future while the real loop harvests readiness.
  fn block_on_linux<F: Future>(driver: &LinuxDriver, fut: F) -> F::Output {
    let mut fut = pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    for _ in 0..LINUX_STEP_MAX {
      if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
        return out;
      }
      let _ = driver.submit_wait(Some(Duration::from_millis(5)));
    }
    panic!("real-loop idle operation did not finish");
  }

  /// Parks, wakes, unparks and closes one connection on `backend`.
  fn round_trip(backend: LinuxBackend) {
    let Ok((driver, _wake)) = LinuxDriver::with_backend(&DriverCfg::new(), backend) else {
      // A host that refuses this loop simply skips its arm.
      return;
    };
    let core = NetCore::new(Rc::clone(&driver));

    let listener = StdListener::bind("127.0.0.1:0").expect("bind std listener");
    let addr = listener.local_addr().expect("listener address");
    let mut client = StdStream::connect(addr).expect("connect std client");
    let (server_std, _peer) = listener.accept().expect("accept std server");

    let server = TcpStream::from_std(core.clone(), server_std).expect("adopt server");
    server
      .set_tcp_user_timeout(Duration::from_secs(30))
      .expect("set TCP_USER_TIMEOUT");

    let mut set = idle_set(core).expect("idle set");
    client.write_all(b"x").expect("write payload");
    let idle = set
      .park(server, 9)
      .map_err(|(_, e)| e)
      .expect("park server");

    let mut out = [IdleEvent {
      token: 0,
      hup: false,
    }; 4];
    let cnt = block_on_linux(&driver, set.wait_ready(&mut out)).expect("wait ready");
    assert_eq!(cnt, 1);
    assert_eq!(out[0].token, 9);
    assert!(!out[0].hup);

    let mut server = set.unpark(idle).expect("unpark server");
    let (res, buf) = block_on_linux(&driver, server.read(vec![0u8; 8]));
    let read = res.expect("read payload");
    assert_eq!(read, 1);
    assert_eq!(&buf[..read], b"x");

    // A closed peer surfaces as a hang-up, so a caller can close instead of
    // issuing a read that would only confirm the end.
    let idle = set
      .park(server, 10)
      .map_err(|(_, e)| e)
      .expect("park server again");
    drop(client);
    let cnt = block_on_linux(&driver, set.wait_ready(&mut out)).expect("wait ready");
    assert_eq!(cnt, 1);
    assert_eq!(out[0].token, 10);
    assert!(out[0].hup, "a closed peer must report a hang-up");
    set.close(idle);
  }

  /// Parks and unparks one IPv6 loopback connection on `backend`.
  fn ipv6_round_trip(backend: LinuxBackend) {
    let Ok((driver, _wake)) = LinuxDriver::with_backend(&DriverCfg::new(), backend) else {
      return;
    };
    let Ok(listener) = StdListener::bind((Ipv6Addr::LOCALHOST, 0)) else {
      // A host without an IPv6 loopback skips this arm.
      return;
    };
    let core = NetCore::new(Rc::clone(&driver));
    let addr = listener.local_addr().expect("listener address");
    let mut client = StdStream::connect(addr).expect("connect std client");
    let (server_std, _peer) = listener.accept().expect("accept std server");

    let server = TcpStream::from_std(core.clone(), server_std).expect("adopt server");
    assert!(
      server.local_addr().expect("local address").is_ipv6(),
      "the adopted handle keeps its family"
    );
    let mut set = idle_set(core).expect("idle set");
    client.write_all(b"6").expect("write payload");
    let idle = set
      .park(server, 12)
      .map_err(|(_, err)| err)
      .expect("park server");

    let mut out = [IdleEvent {
      token: 0,
      hup: false,
    }; 4];
    let cnt = block_on_linux(&driver, set.wait_ready(&mut out)).expect("wait ready");
    assert_eq!(cnt, 1);
    assert_eq!(out[0].token, 12);

    let mut server = set.unpark(idle).expect("unpark server");
    assert!(
      server.local_addr().expect("local address").is_ipv6(),
      "unpark restores the stored family without a syscall"
    );
    let (res, buf) = block_on_linux(&driver, server.read(vec![0u8; 4]));
    let read = res.expect("read payload");
    assert_eq!(read, 1);
    assert_eq!(&buf[..read], b"6");
  }

  #[test]
  fn io_uring_idle_round_trip() {
    round_trip(LinuxBackend::IoUring);
  }

  #[test]
  fn ipv6_loopback_round_trip_on_io_uring() {
    ipv6_round_trip(LinuxBackend::IoUring);
  }

  #[test]
  fn ipv6_loopback_round_trip_on_epoll() {
    ipv6_round_trip(LinuxBackend::Epoll);
  }

  #[test]
  fn epoll_idle_round_trip() {
    round_trip(LinuxBackend::Epoll);
  }
}
