//! Behaviour of `TcpSock` and `TcpListener`.
//!
//! The deterministic mock backend proves the builder transitions, the refusal
//! paths, the accept loops and the mesh hand-off. Native loopback tests then
//! prove that reuse binding and a bind-before-connect flow work against the real
//! kernel of each supported platform. No test names an atomic, a lock or a
//! standard hash map, so the suite also runs unchanged under Miri.

#[cfg(feature = "mesh")]
use std::sync::mpsc::{Sender, channel};
use std::{
  cell::Cell,
  fmt,
  future::Future,
  io,
  net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_buf::ReadRentExt;
use hio_exec::{CoreContext, Executor, spawn_local, timeout};
#[cfg(feature = "mesh")]
use hio_mesh::{OwnedConnGuard, SelectPolicy, SockDispatcher, WakeMatrix};
use hio_mock::MockDriver;
#[cfg(feature = "mesh")]
use hio_net::Unbound;
use hio_net::{NetCore, SockOpt};
use hio_tcp::{TcpError, TcpListener, TcpSock, TcpStream};
use hio_trait::{Domain, DriverCfg, IoError};
#[cfg(feature = "mesh")]
use hio_trait::{IoResult, RemoteWake};

/// Backlog requested by the tests that bypass the convenience constructors.
const BACKLOG: i32 = 64;

/// Drives `fut` to completion by polling it between deterministic loop steps.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    let _ = driver.tick();
  }
}

/// Unwraps the error of a result whose success value need not implement `Debug`.
fn err_or_panic<T, E: fmt::Debug>(res: Result<T, E>, msg: &str) -> E {
  let Err(err) = res else {
    panic!("{msg}");
  };
  err
}

/// Creates an in-memory driver and the network core that borrows it.
fn setup() -> (Rc<MockDriver>, NetCore<MockDriver>) {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  (driver, core)
}

#[test]
fn sock_builder_binds_listens_and_accepts() {
  let (driver, core) = setup();
  let bound = TcpSock::new_v4(core.clone())
    .set_reuse_addr(true)
    .set_reuse_port(true)
    .set_nodelay(true)
    .set_buf_size(Some(4096), Some(8192))
    .set_v6_only(None)
    .bind((Ipv4Addr::LOCALHOST, 0))
    .expect("bind listener");
  let addr = bound.local_addr().expect("bound address");
  assert_eq!(addr.ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
  assert_ne!(addr.port(), 0);

  let listener = bound.listen(BACKLOG).expect("listen");
  let client = block_on(
    &driver,
    TcpSock::new_v4(core.clone())
      .set_nodelay(true)
      .connect(addr),
  )
  .expect("connect client");
  let (server, peer) = block_on(&driver, listener.accept()).expect("accept");
  assert_ne!(peer.port(), 0);
  drop((client, server));
}

#[test]
fn sock_refuses_invalid_transition() {
  let (driver, core) = setup();

  let unbound = TcpSock::new_v4(core.clone());
  assert!(
    matches!(
      err_or_panic(unbound.local_addr(), "unbound address"),
      TcpError::NotBound
    ),
    "an unbound socket reports the missing bind"
  );
  assert!(matches!(
    err_or_panic(
      TcpSock::new_v4(core.clone()).listen(BACKLOG),
      "unbound listen"
    ),
    TcpError::NotBound
  ));

  let bound = TcpSock::new_v4(core.clone())
    .bind((Ipv4Addr::LOCALHOST, 0))
    .expect("bind");
  assert!(matches!(
    err_or_panic(bound.bind((Ipv4Addr::LOCALHOST, 0)), "rebind"),
    TcpError::AlreadyBound
  ));

  assert!(matches!(
    err_or_panic(
      TcpSock::new_v4(core.clone()).bind((Ipv6Addr::LOCALHOST, 0)),
      "v4 socket with v6 address"
    ),
    TcpError::DomainMismatch
  ));
  assert!(matches!(
    err_or_panic(
      TcpSock::new_v6(core.clone()).bind((Ipv4Addr::LOCALHOST, 0)),
      "v6 socket with v4 address"
    ),
    TcpError::DomainMismatch
  ));

  let mismatch = err_or_panic(
    block_on(
      &driver,
      TcpSock::new_v4(core.clone()).connect((Ipv6Addr::LOCALHOST, 1)),
    ),
    "connect family mismatch",
  );
  assert!(matches!(mismatch, TcpError::NoAddr));

  let (res, payload) = block_on(
    &driver,
    TcpSock::new_v4(core).connect_with((Ipv6Addr::LOCALHOST, 1), b"ping".to_vec()),
  );
  assert_eq!(
    err_or_panic(res, "connect_with family mismatch").kind(),
    io::ErrorKind::InvalidInput
  );
  assert_eq!(payload, b"ping");
}

#[test]
fn sock_rejected_rebind_releases_the_existing_handle() {
  let (_driver, core) = setup();
  let bound = TcpSock::new_v4(core.clone())
    .bind((Ipv4Addr::LOCALHOST, 0))
    .expect("first bind");
  let addr = bound.local_addr().expect("first address");

  // The linear value is consumed by the rejected call, which closes the first
  // handle before returning the error.
  let err = err_or_panic(bound.bind(addr), "second bind");
  assert!(matches!(err, TcpError::AlreadyBound));

  // The released endpoint no longer holds the port, so a new builder can take it.
  let reborn = TcpSock::new_v4(core)
    .bind(addr)
    .expect("the port was released with the value");
  assert_eq!(reborn.local_addr().expect("reborn address"), addr);
}

#[test]
fn sock_bound_connect_keeps_local_address() {
  let (driver, core) = setup();
  let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("listener");
  let addr = listener.local_addr().expect("listener address");

  let bound = TcpSock::new_v4(core.clone())
    .set_reuse_addr(true)
    .set_reuse_port(true)
    .bind((Ipv4Addr::LOCALHOST, 0))
    .expect("bind client");
  let local = bound.local_addr().expect("client address");
  let client = block_on(&driver, bound.connect(addr)).expect("connect bound client");
  let (server, peer) = block_on(&driver, listener.accept()).expect("accept");
  assert_eq!(peer, local);
  drop((client, server));
}

#[test]
fn sock_connect_with_carries_first_payload() {
  let (driver, core) = setup();
  let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("listener");
  let addr = listener.local_addr().expect("listener address");

  let (res, payload) = block_on(
    &driver,
    TcpSock::new_v4(core.clone()).connect_with(addr, b"ping".to_vec()),
  );
  let (client, sent) = res.expect("connect_with");
  assert_eq!(sent, b"ping".len());
  assert_eq!(payload, b"ping");

  let (server, _peer) = block_on(&driver, listener.accept()).expect("accept");
  drop((client, server));
}

#[test]
fn sock_bound_connect_with_carries_init_payload() {
  let (driver, core) = setup();
  let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("listener");
  let addr = listener.local_addr().expect("listener address");
  let bound = TcpSock::new_v4(core.clone())
    .bind((Ipv4Addr::LOCALHOST, 0))
    .expect("bind client");

  let init = b"hello".to_vec();
  let (res, back) = block_on(&driver, bound.connect_with(addr, init.clone()));
  let (client, sent) = res.expect("bound connect_with");
  assert_eq!(sent, init.len());
  assert_eq!(back, init);

  let (mut server, _peer) = block_on(&driver, listener.accept()).expect("accept");
  let (res, got) = block_on(&driver, server.read_exact(vec![0u8; init.len()]));
  res.expect("server read");
  assert_eq!(got, init);
  drop((client, server));
}

#[test]
fn sock_bound_drop_releases_handle_at_once() {
  let (_driver, core) = setup();
  let bound = TcpSock::new_v4(core.clone())
    .bind((Ipv4Addr::LOCALHOST, 0))
    .expect("bind");
  let addr = bound.local_addr().expect("bound address");
  // The drop releases the endpoint on this thread instead of queueing a close
  // task on the core.
  let ctx = CoreContext::new();
  {
    let _guard = ctx.enter();
    drop(bound);
    assert!(
      !ctx.has_active(),
      "a synchronous drop must not schedule work on the core"
    );
  }

  // The released handle no longer holds the mock address, so the same port can
  // be bound again without address reuse.
  let listener = TcpListener::bind(core, addr).expect("rebind after drop");
  assert_eq!(listener.local_addr().expect("listener address"), addr);
  drop(listener);
}

#[test]
fn listener_reuse_pair_shares_one_address() {
  let (driver, core) = setup();
  let first = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("first");
  let addr = first.local_addr().expect("first address");
  let second = TcpListener::bind_reused(core.clone(), addr).expect("second");
  assert_eq!(first.domain(), Domain::V4);
  assert_eq!(second.domain(), Domain::V4);
  assert_eq!(second.local_addr().expect("second address"), addr);
  block_on(&driver, first.close()).expect("close first");
  block_on(&driver, second.close()).expect("close second");
}

#[test]
fn listener_serve_keeps_accepting_after_a_handler_error() {
  let (driver, core) = setup();
  let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("listener");
  let addr = listener.local_addr().expect("listener address");
  let first = block_on(&driver, TcpSock::new_v4(core.clone()).connect(addr)).expect("first client");
  let second =
    block_on(&driver, TcpSock::new_v4(core.clone()).connect(addr)).expect("second client");

  let seen = Cell::new(0u32);
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let outcome = timeout(
      Duration::from_millis(50),
      listener.serve(|_stream: TcpStream<MockDriver>, _peer: SocketAddr| {
        seen.set(seen.get() + 1);
        async { Err::<(), IoError>(io::Error::other("handler failed").into()) }
      }),
    )
    .await;
    // Every handler failed, yet the loop is still parked on the next accept.
    assert!(outcome.is_err(), "a handler failure must not end the loop");
  });
  assert_eq!(seen.get(), 2);
  drop((first, second));
}

#[test]
fn listener_serve_with_reports_handler_errors() {
  let (driver, core) = setup();
  let opt = SockOpt::new().with_reuse_addr(true);
  let listener = TcpListener::bind_with_opt(core.clone(), (Ipv4Addr::LOCALHOST, 0), &opt, BACKLOG)
    .expect("listener");
  assert!(Rc::ptr_eq(listener.net_core().driver_rc(), &driver));
  let addr = listener.local_addr().expect("listener address");
  let first = block_on(&driver, TcpSock::new_v4(core.clone()).connect(addr)).expect("first client");
  let second =
    block_on(&driver, TcpSock::new_v4(core.clone()).connect(addr)).expect("second client");

  let seen = Cell::new(0u32);
  let err_cnt = Cell::new(0u32);
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let outcome = timeout(
      Duration::from_millis(50),
      listener.serve_with(
        |_stream: TcpStream<MockDriver>, _peer: SocketAddr| {
          let cnt = seen.get() + 1;
          seen.set(cnt);
          async move {
            if cnt == 2 {
              Err::<(), IoError>(io::Error::other("second exchange failed").into())
            } else {
              Ok(())
            }
          }
        },
        |_err| err_cnt.set(err_cnt.get() + 1),
      ),
    )
    .await;
    assert!(
      outcome.is_err(),
      "the loop must stay parked after a handler error"
    );
  });
  assert_eq!(seen.get(), 2);
  assert_eq!(err_cnt.get(), 1);
  drop((first, second));
}

#[test]
fn listener_serve_concurrent_spawns_one_task_per_connection() {
  let (driver, core) = setup();
  let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("listener");
  let addr = listener.local_addr().expect("listener address");
  let seen = Rc::new(Cell::new(0u32));
  let hook = Rc::clone(&seen);
  let handler = move |_stream: TcpStream<MockDriver>, _peer: SocketAddr| {
    let hook = Rc::clone(&hook);
    async move {
      hook.set(hook.get() + 1);
      Err::<(), IoError>(io::Error::other("stop").into())
    }
  };
  let client_core = core.clone();
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let client = spawn_local(async move {
      TcpSock::new_v4(client_core)
        .connect(addr)
        .await
        .map(|_stream| ())
    });
    let outcome = timeout(
      Duration::from_millis(50),
      listener.serve_concurrent(handler),
    )
    .await;
    assert!(outcome.is_err(), "the accept loop should stay parked");
    drop(client);
  });
  assert_eq!(seen.get(), 1);
}

/// Wake handle that counts nothing but satisfies the mesh contract.
#[cfg(feature = "mesh")]
#[derive(Clone)]
struct TestWake {
  /// Sink of the best-effort notifications; the receiver is dropped at once.
  tx: Sender<()>,
}

#[cfg(feature = "mesh")]
impl TestWake {
  /// Creates a handle with a detached receiver.
  #[expect(
    clippy::disallowed_methods,
    reason = "the test wake handle only needs a detached standard channel"
  )]
  fn new() -> Self {
    let (tx, _rx) = channel();
    Self { tx }
  }
}

#[cfg(feature = "mesh")]
impl RemoteWake for TestWake {
  fn wake(&self) -> IoResult<()> {
    // The notification is advisory: a detached receiver is not an error.
    let _ = self.tx.send(());
    Ok(())
  }
}

#[cfg(feature = "mesh")]
fn dispatcher(policy: SelectPolicy) -> SockDispatcher<Unbound<MockDriver>, TestWake> {
  let wake = WakeMatrix::new(vec![TestWake::new(), TestWake::new()]).expect("wake matrix");
  SockDispatcher::new(2, 8, wake, policy).expect("dispatcher")
}

#[cfg(feature = "mesh")]
#[test]
fn listener_dispatches_accepted_socket_across_core() {
  let (driver, core0) = setup();
  let core1 = NetCore::new(Rc::clone(&driver));
  let listener = TcpListener::bind(core0.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("listener");
  let addr = listener.local_addr().expect("listener address");
  let client =
    block_on(&driver, TcpSock::new_v4(core0.clone()).connect(addr)).expect("connect client");

  let (mut port_li, _load, _wake) = dispatcher(SelectPolicy::RoundRobin).split();
  let (unbound, peer) = block_on(&driver, listener.accept_unbound()).expect("accept");
  port_li[0].dispatch_to(1, unbound, peer).expect("dispatch");
  let adopted = port_li[1]
    .try_recv_from(0)
    .expect("receive envelope")
    .expect("queued envelope");
  let (sock, _peer, guard) = adopted.into_inner_with_guard();
  let stream = TcpStream::from_unbound(core1, sock).expect("adopt on worker core");
  drop(guard);
  drop((client, stream));
}

#[cfg(feature = "mesh")]
#[test]
fn listener_serve_dispatch_moves_the_first_connection() {
  let (driver, core0) = setup();
  let core1 = NetCore::new(Rc::clone(&driver));
  let listener = TcpListener::bind(core0.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("listener");
  let addr = listener.local_addr().expect("listener address");
  let client =
    block_on(&driver, TcpSock::new_v4(core0.clone()).connect(addr)).expect("connect client");

  let (mut port_li, load, _wake) = dispatcher(SelectPolicy::LeastLoaded).split();
  // Bias the placement away from the acceptor so the worker core is chosen.
  let hold = OwnedConnGuard::acquire(&load, 0).expect("bias core 0");
  let mut acceptor = port_li.remove(0);
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let outcome = timeout(
      Duration::from_millis(20),
      listener.serve_dispatch(&mut acceptor),
    )
    .await;
    assert!(outcome.is_err(), "the accept loop should stay parked");
  });
  drop(hold);

  let adopted = port_li[0]
    .try_recv_from(0)
    .expect("receive envelope")
    .expect("queued envelope");
  let (sock, _peer, guard) = adopted.into_inner_with_guard();
  assert_eq!(guard.core(), 1);
  let stream = TcpStream::from_unbound(core1, sock).expect("adopt on worker core");
  drop(guard);
  drop((client, stream));
}

/// Real-kernel checks; the mock cannot model reuse binding.
#[cfg(all(
  not(miri),
  any(target_os = "macos", target_os = "linux", target_os = "windows")
))]
mod os_loopback {
  use std::{net::Ipv4Addr, rc::Rc};

  use hio_exec::Executor;
  use hio_net::NetCore;
  use hio_tcp::{TcpListener, TcpSock};
  use hio_trait::{Domain, DriverCfg, IoError};

  #[cfg(target_os = "macos")]
  fn driver() -> Rc<hio_mac::MacDriver> {
    hio_mac::MacDriver::new(&DriverCfg::new())
      .expect("macOS driver")
      .0
  }

  #[cfg(target_os = "linux")]
  fn driver() -> Rc<hio_linux::LinuxDriver> {
    hio_linux::LinuxDriver::new(&DriverCfg::new())
      .expect("Linux driver")
      .0
  }

  #[cfg(target_os = "windows")]
  fn driver() -> Rc<hio_win::WinDriver> {
    hio_win::WinDriver::new(&DriverCfg::new())
      .expect("Windows driver")
      .0
  }

  #[test]
  fn reuse_bound_listener_pair_shares_one_address() {
    let driver = driver();
    let core = NetCore::new(Rc::clone(&driver));
    let first =
      TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("first listener");
    let addr = first.local_addr().expect("first address");
    let second = TcpListener::bind_reused(core.clone(), addr).expect("second listener");
    assert_eq!(first.domain(), Domain::V4);
    assert_eq!(second.domain(), Domain::V4);
    assert_eq!(second.local_addr().expect("second address"), addr);

    let exec = Executor::new(Rc::clone(&driver));
    exec.block_on(first.close()).expect("close first listener");
    exec
      .block_on(second.close())
      .expect("close second listener");
  }

  #[test]
  fn reuse_bound_socket_connects_to_a_listener() {
    let driver = driver();
    let core = NetCore::new(Rc::clone(&driver));
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("listener");
    let addr = listener.local_addr().expect("listener address");
    let exec = Executor::new(Rc::clone(&driver));
    let client_core = core.clone();
    let (client, server, peer) = exec
      .block_on(async move {
        let sock = TcpSock::new_v4(client_core)
          .set_reuse_addr(true)
          .set_reuse_port(true)
          .set_nodelay(true)
          .bind((Ipv4Addr::LOCALHOST, 0))?;
        let client = sock.connect(addr).await?;
        let (server, peer) = listener.accept().await?;
        Ok::<_, IoError>((client, server, peer))
      })
      .expect("connect and accept");
    assert!(peer.ip().is_loopback());
    assert_ne!(peer.port(), 0);
    drop((client, server));
  }
}
