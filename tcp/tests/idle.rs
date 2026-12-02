//! Idle batch watch, readiness and new socket tuning on the mock, Linux,
//! macOS and Windows backends.
//!
//! The mock tests drive every future between deterministic loop steps, so they
//! need no host socket and run unchanged under Miri. The platform tests
//! exercise real kernel loops over loopback pairs.

use std::{
  future::Future,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_exec::{Executor, spawn_local, yield_now};
use hio_mock::MockDriver;
use hio_net::{NetCore, SockOpt, Unbound};
use hio_tcp::{TcpStream, idle_set};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, ErrorKind, IdleEvent,
  IoError, NetDriver, SockCfg, SockKeepAlive, SockType, TcpDriver,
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

#[test]
fn mock_duplicate_tokens_unpark_the_exact_connection() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let (mut client_one, server_one) = open_pair(&driver);
  let (mut client_two, server_two) = open_pair(&driver);
  let core = NetCore::new(Rc::clone(&driver));
  let mut set = idle_set(core).expect("idle set");

  let idle_one = set
    .park(server_one, 42)
    .map_err(|(_, err)| err)
    .expect("park one");
  let idle_two = set
    .park(server_two, 42)
    .map_err(|(_, err)| err)
    .expect("park two");

  let (res, _back) = block_on(&driver, client_one.write(b"a".to_vec()));
  res.expect("write one");

  let mut out = [IdleEvent {
    token: 0,
    hup: false,
  }; 4];
  let cnt = block_on(&driver, set.wait_ready(&mut out)).expect("wait one");
  assert_eq!(cnt, 1);
  assert_eq!(out[0].token, 42);

  let mut server_one = set.unpark(idle_one).expect("unpark one");
  let (res, buf) = block_on(&driver, server_one.read(vec![0u8; 4]));
  assert_eq!(res.expect("read one"), 1);
  assert_eq!(buf[0], b'a');

  let (res, _back) = block_on(&driver, client_two.write(b"b".to_vec()));
  res.expect("write two");
  let cnt = block_on(&driver, set.wait_ready(&mut out)).expect("wait two");
  assert_eq!(cnt, 1);
  assert_eq!(out[0].token, 42);

  let mut server_two = set.unpark(idle_two).expect("unpark two");
  let (res, buf) = block_on(&driver, server_two.read(vec![0u8; 4]));
  assert_eq!(res.expect("read two"), 1);
  assert_eq!(buf[0], b'b');
}

#[test]
fn mock_empty_output_slice_yields_zero_and_close_wakes_executor() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let (client, server) = open_pair(&driver);
  let core = NetCore::new(Rc::clone(&driver));
  let mut set = idle_set(core).expect("idle set");
  let idle = set
    .park(server, 88)
    .map_err(|(_, err)| err)
    .expect("park server");

  assert_eq!(
    block_on(&driver, set.wait_ready(&mut [])).expect("empty out yields zero"),
    0
  );

  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let event = exec.block_on(async move {
    let waiter = spawn_local(async move {
      let mut out = [IdleEvent {
        token: 0,
        hup: false,
      }; 2];
      let cnt = set.wait_ready(&mut out).await.expect("wait ready");
      assert_eq!(cnt, 1);
      set.close(idle);
      out[0]
    });
    yield_now().await;
    drop(client);
    waiter.await.expect("waiter joins")
  });
  assert_eq!(event.token, 88);
  assert!(event.hup);
}

#[test]
fn mock_rejects_unconnected_park_and_avoids_one_slot_starvation() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let mut set = idle_set(core.clone()).expect("idle set");

  let unbound = driver
    .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
    .expect("open unconnected");
  let stray = TcpStream::from_unbound(core, Unbound::from_raw(unbound)).expect("adopt");
  let err = set
    .park(stray, 99)
    .err()
    .expect("unconnected stream cannot park")
    .1;
  assert_eq!(err.kind(), IoError::closed().kind());

  let (mut c1, s1) = open_pair(&driver);
  let (mut c2, s2) = open_pair(&driver);
  let _i1 = set.park(s1, 11).map_err(|(_, e)| e).expect("park one");
  let _i2 = set.park(s2, 12).map_err(|(_, e)| e).expect("park two");

  let (r1, _) = block_on(&driver, c1.write(b"1".to_vec()));
  r1.expect("write one");
  let (r2, _) = block_on(&driver, c2.write(b"2".to_vec()));
  r2.expect("write two");

  let mut one = [IdleEvent {
    token: 0,
    hup: false,
  }; 1];
  assert_eq!(
    block_on(&driver, set.wait_ready(&mut one)).expect("first single wait"),
    1
  );
  let first = one[0].token;
  assert_eq!(
    block_on(&driver, set.wait_ready(&mut one)).expect("second single wait"),
    1
  );
  let second = one[0].token;
  assert_ne!(first, second);
  assert!([first, second].contains(&11) && [first, second].contains(&12));
}

#[cfg(all(
  not(miri),
  any(target_os = "linux", target_os = "macos", target_os = "windows")
))]
mod real_loop {
  use std::{
    io::Write,
    net::{Ipv6Addr, TcpListener as StdListener, TcpStream as StdStream},
    time::Duration,
  };

  use hio_trait::{AsDriverSock, IdlePollDriver, IoDriver, NetExtDriver, NetStdDriver};

  use super::*;

  /// Loop steps one real-loop future may spend before the test fails.
  const REAL_STEP_MAX: usize = 2_000;

  /// Drives one future while a real kernel loop harvests readiness or IOCP events.
  fn block_on_real<D: IoDriver, F: Future>(driver: &D, fut: F) -> F::Output {
    let mut fut = pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    for _ in 0..REAL_STEP_MAX {
      if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
        return out;
      }
      let _ = driver.submit_wait(Some(Duration::from_millis(5)));
    }
    panic!("real-loop idle operation did not finish");
  }

  /// Opens one connected loopback pair and wraps the server side in `TcpStream`.
  fn open_std_pair<D: TcpDriver + NetStdDriver>(core: &NetCore<D>) -> (StdStream, TcpStream<D>) {
    let listener = StdListener::bind("127.0.0.1:0").expect("bind std listener");
    let addr = listener.local_addr().expect("listener address");
    let client = StdStream::connect(addr).expect("connect std client");
    let (server_std, _peer) = listener.accept().expect("accept std server");
    let server = TcpStream::from_std(core.clone(), server_std).expect("adopt server");
    (client, server)
  }

  /// Exercises park, selective wake, unpark, read, peer close and `readable` on `driver`.
  fn verify_driver_idle<D>(driver: &Rc<D>)
  where
    D: IoDriver + TcpDriver + NetStdDriver + NetExtDriver + IdlePollDriver + 'static,
  {
    let core = NetCore::new(Rc::clone(driver));
    let (mut client, server) = open_std_pair(&core);
    let mut set = idle_set(core.clone()).expect("idle set");
    assert_eq!(
      block_on_real(driver.as_ref(), set.wait_ready(&mut [])).expect("empty out"),
      0
    );

    client.write_all(b"x").expect("write payload");
    let idle = set
      .park(server, 9)
      .map_err(|(_, err)| err)
      .expect("park server");

    let mut out = [IdleEvent {
      token: 0,
      hup: false,
    }; 4];
    let cnt = block_on_real(driver.as_ref(), set.wait_ready(&mut out)).expect("wait ready");
    assert_eq!(cnt, 1);
    assert_eq!(out[0].token, 9);
    assert!(!out[0].hup);

    let mut server = set.unpark(idle).expect("unpark server");
    let (res, buf) = block_on_real(driver.as_ref(), server.read(vec![0u8; 8]));
    let read = res.expect("read payload");
    assert_eq!(read, 1);
    assert_eq!(&buf[..read], b"x");

    let idle = set
      .park(server, 10)
      .map_err(|(_, err)| err)
      .expect("park server again");
    drop(client);
    let cnt = block_on_real(driver.as_ref(), set.wait_ready(&mut out)).expect("wait hup");
    assert_eq!(cnt, 1);
    assert_eq!(out[0].token, 10);
    assert!(out[0].hup, "a closed peer must report a hang-up");
    set.close(idle);

    // Multi-connection selective wake: two parked sockets, only the second becomes ready.
    let (client_one, server_one) = open_std_pair(&core);
    let (mut client_two, server_two) = open_std_pair(&core);
    let idle_one = set
      .park(server_one, 101)
      .map_err(|(_, err)| err)
      .expect("park first");
    let idle_two = set
      .park(server_two, 102)
      .map_err(|(_, err)| err)
      .expect("park second");
    client_two.write_all(b"y").expect("write second");
    let cnt = block_on_real(driver.as_ref(), set.wait_ready(&mut out)).expect("wait second");
    assert_eq!(cnt, 1);
    assert_eq!(out[0].token, 102);
    assert!(!out[0].hup);

    let mut server_two = set.unpark(idle_two).expect("unpark second");
    let (res, buf) = block_on_real(driver.as_ref(), server_two.read(vec![0u8; 4]));
    assert_eq!(res.expect("read second"), 1);
    assert_eq!(buf[0], b'y');

    drop(client_one);
    let cnt = block_on_real(driver.as_ref(), set.wait_ready(&mut out)).expect("wait first hup");
    assert_eq!(cnt, 1);
    assert_eq!(out[0].token, 101);
    assert!(out[0].hup);
    set.close(idle_one);

    // `readable()` waits until data arrives without consuming bytes.
    let (mut client_r, mut server_r) = open_std_pair(&core);
    {
      let mut readable = pin!(server_r.readable());
      let mut cx = Context::from_waker(Waker::noop());
      assert!(matches!(readable.as_mut().poll(&mut cx), Poll::Pending));
      client_r.write_all(b"z").expect("write readable");
      block_on_real(driver.as_ref(), readable).expect("readable completes");
    }
    let (res, buf) = block_on_real(driver.as_ref(), server_r.read(vec![0u8; 4]));
    assert_eq!(res.expect("read after readable"), 1);
    assert_eq!(buf[0], b'z');

    // `probe_cnt` keep-alive tuning works or reports Unsupported on older kernels.
    let keepalive = SockKeepAlive {
      enabled: true,
      idle_sec: 15,
      interval_sec: 3,
      probe_cnt: Some(4),
    };
    if driver
      .set_keepalive(server_r.driver_sock(), keepalive)
      .is_ok()
    {
      let got = driver
        .sock_keepalive(server_r.driver_sock())
        .expect("read keepalive");
      assert!(got.enabled);
      if let Some(cnt) = got.probe_cnt {
        assert_eq!(cnt, 4);
      }
    }
  }

  /// Parks and unparks one IPv6 loopback connection on `driver`.
  fn verify_ipv6_round_trip<D>(driver: &Rc<D>)
  where
    D: IoDriver + TcpDriver + NetStdDriver + IdlePollDriver + 'static,
  {
    let Ok(listener) = StdListener::bind((Ipv6Addr::LOCALHOST, 0)) else {
      return;
    };
    let core = NetCore::new(Rc::clone(driver));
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
    let cnt = block_on_real(driver.as_ref(), set.wait_ready(&mut out)).expect("wait ready");
    assert_eq!(cnt, 1);
    assert_eq!(out[0].token, 12);

    let mut server = set.unpark(idle).expect("unpark server");
    assert!(
      server.local_addr().expect("local address").is_ipv6(),
      "unpark restores the stored family without a syscall"
    );
    let (res, buf) = block_on_real(driver.as_ref(), server.read(vec![0u8; 4]));
    let read = res.expect("read payload");
    assert_eq!(read, 1);
    assert_eq!(&buf[..read], b"6");
  }

  #[cfg(target_os = "linux")]
  mod linux {
    use hio_linux::{LinuxBackend, LinuxDriver};
    use hio_tcp::TcpListener;

    use super::*;

    fn run_backend(backend: LinuxBackend) {
      let Ok((driver, _wake)) = LinuxDriver::with_backend(&DriverCfg::new(), backend) else {
        return;
      };
      verify_driver_idle(&driver);
      verify_ipv6_round_trip(&driver);

      let core = NetCore::new(Rc::clone(&driver));
      let opt = SockOpt::new().with_tcp_defer_accept(5);
      let listener = TcpListener::bind_with_opt(core.clone(), "127.0.0.1:0", &opt, BACKLOG)
        .expect("defer_accept bind");
      let addr = listener.local_addr().expect("listener addr");
      let mut client = StdStream::connect(addr).expect("connect defer_accept");
      client.write_all(b"u").expect("write initial payload");
      let (server, _peer) = block_on_real(driver.as_ref(), listener.accept()).expect("accept");
      server
        .set_tcp_user_timeout(Duration::from_secs(30))
        .expect("set TCP_USER_TIMEOUT");
      block_on_real(driver.as_ref(), server.readable()).expect("readable");
    }

    #[test]
    fn io_uring_idle_suite() {
      run_backend(LinuxBackend::IoUring);
    }

    #[test]
    fn epoll_idle_suite() {
      run_backend(LinuxBackend::Epoll);
    }
  }

  #[cfg(target_os = "macos")]
  mod macos {
    use hio_mac::MacDriver;

    use super::*;

    #[test]
    fn mac_idle_suite() {
      let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("mac driver");
      verify_driver_idle(&driver);
      verify_ipv6_round_trip(&driver);

      // Parking must not leak staged changes on the main kqueue.
      let core = NetCore::new(Rc::clone(&driver));
      let (_client, server) = open_std_pair(&core);
      let mut set = idle_set(core).expect("idle set");
      let idle = set
        .park(server, 55)
        .map_err(|(_, err)| err)
        .expect("park server");
      let _ = driver.submit_wait(Some(Duration::from_millis(1)));
      assert_eq!(driver.pending_change_cnt(), 0);
      set.close(idle);
    }
  }

  #[cfg(target_os = "windows")]
  mod windows {
    use hio_win::{WinDriver, teardown_leak_cnt};

    use super::*;

    #[test]
    fn win_idle_suite() {
      let leak_cnt_before = teardown_leak_cnt();
      {
        let (driver, _wake) = WinDriver::new(&DriverCfg::new()).expect("win driver");
        verify_driver_idle(&driver);
        verify_ipv6_round_trip(&driver);

        // Cancel pending zero-byte WSARecv via unpark and via set drop before ready.
        let core = NetCore::new(Rc::clone(&driver));
        let (mut client1, server1) = open_std_pair(&core);
        let (_client2, server2) = open_std_pair(&core);
        let mut set = idle_set(core.clone()).expect("idle set");
        let idle1 = set
          .park(server1, 201)
          .map_err(|(_, err)| err)
          .expect("park one");
        let _idle2 = set
          .park(server2, 202)
          .map_err(|(_, err)| err)
          .expect("park two");

        let mut server1 = set.unpark(idle1).expect("unpark before ready");
        client1.write_all(b"k").expect("write after unpark");
        let (res, buf) = block_on_real(driver.as_ref(), server1.read(vec![0u8; 4]));
        assert_eq!(res.expect("read after unpark"), 1);
        assert_eq!(buf[0], b'k');

        drop(set);

        // Also drop driver while another idle set still holds an armed socket.
        let (_client3, server3) = open_std_pair(&core);
        let mut set3 = idle_set(core).expect("idle set 3");
        let _idle3 = set3
          .park(server3, 203)
          .map_err(|(_, err)| err)
          .expect("park three");
        drop(driver);
        drop(set3);
      }
      assert_eq!(teardown_leak_cnt(), leak_cnt_before);
    }
  }
}
