//! End-to-end HTTP/1.1 behaviour over the deterministic mock transport.

use core::{
  cell::{Cell, RefCell},
  mem,
  str::from_utf8,
  time::Duration,
};
use std::{net::SocketAddr, rc::Rc};

use hio_api_srv::{
  AttrValue, Ctx, Layer, MethodFilter, Response, Router, Server, Service, SrvCfg, StatusCode,
  StreamBody,
};
use hio_buf::{LocalBufMut, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_signal::ShutdownFlag;
use hio_tcp::{TcpListener, TcpStream};
use hio_trait::{AsyncReadRent, AsyncWriteRent, DriverCfg, SignalKind};

/// Wildcard loopback address of the mock fabric.
fn any_addr() -> SocketAddr {
  "127.0.0.1:0".parse().expect("loopback address")
}

/// One response parsed from the wire.
#[derive(Debug)]
struct Resp {
  /// Numeric status.
  status: u16,
  /// Header fields in wire order.
  header_li: Vec<(String, String)>,
  /// Decoded body.
  body: Vec<u8>,
}

impl Resp {
  /// First value of a header, compared case-insensitively.
  fn header(&self, name: &str) -> Option<&str> {
    self
      .header_li
      .iter()
      .find(|(key, _)| key.eq_ignore_ascii_case(name))
      .map(|(_, val)| val.as_str())
  }
}

/// Client connection with a persistent read buffer.
struct ClientConn<S> {
  /// Transport.
  io: S,
  /// Bytes received but not consumed.
  buf: Vec<u8>,
  /// Whether the peer closed.
  eof: bool,
}

impl<S: AsyncReadRent + AsyncWriteRent> ClientConn<S> {
  /// Wraps a connected transport.
  fn new(io: S) -> Self {
    Self {
      io,
      buf: Vec::new(),
      eof: false,
    }
  }

  /// Writes every byte of `data`.
  async fn send(&mut self, data: &[u8]) {
    let (res, _) = self.io.write_all(data.to_vec()).await;
    res.expect("client write");
  }

  /// Reads once into the buffer; returns `false` on end of input.
  async fn fill(&mut self) -> bool {
    let chunk = LocalBufMut::with_cap(8192);
    let (res, back) = self.io.read(chunk).await;
    match res {
      Ok(0) => {
        self.eof = true;
        false
      }
      Ok(cnt) => {
        self.buf.extend_from_slice(&back.as_slice()[..cnt]);
        true
      }
      Err(err) => panic!("client read: {err}"),
    }
  }

  /// Ensures at least `need` unconsumed bytes are buffered.
  async fn ensure(&mut self, need: usize) {
    while self.buf.len() < need {
      if !self.fill().await {
        break;
      }
    }
  }

  /// Offset of `needle` inside the buffer.
  fn find(&self, needle: &[u8]) -> Option<usize> {
    self
      .buf
      .windows(needle.len())
      .position(|window| window == needle)
  }

  /// Removes the first `cnt` bytes.
  fn consume(&mut self, cnt: usize) {
    self.buf.drain(..cnt);
  }

  /// Parses one response.
  async fn recv_response(&mut self) -> Resp {
    let head_end = loop {
      if let Some(end) = self.find(b"\r\n\r\n") {
        break end + 4;
      }
      assert!(
        self.fill().await,
        "connection closed inside a response head"
      );
    };
    let head = from_utf8(&self.buf[..head_end]).expect("response head is UTF-8");
    let mut line_li = head.split("\r\n");
    let status_line = line_li.next().expect("status line");
    let status = status_line
      .split(' ')
      .nth(1)
      .expect("status code")
      .parse::<u16>()
      .expect("numeric status");
    let mut header_li = Vec::new();
    for line in line_li {
      if line.is_empty() {
        continue;
      }
      let (name, val) = line.split_once(':').expect("header field");
      header_li.push((name.to_owned(), val.trim().to_owned()));
    }
    self.consume(head_end);
    let chunked = header_li.iter().any(|(name, val)| {
      name.eq_ignore_ascii_case("transfer-encoding") && val.eq_ignore_ascii_case("chunked")
    });
    let out = Resp {
      status,
      header_li,
      body: Vec::new(),
    };
    if chunked {
      let body = self.recv_chunked().await;
      return Resp { body, ..out };
    }
    let Some(len) = out
      .header("content-length")
      .map(|val| val.parse::<usize>().expect("numeric content length"))
    else {
      return Resp {
        body: self.recv_to_eof().await,
        ..out
      };
    };
    self.ensure(len).await;
    let body = self.buf[..len].to_vec();
    self.consume(len);
    Resp { body, ..out }
  }

  /// Decodes a chunked body.
  async fn recv_chunked(&mut self) -> Vec<u8> {
    let mut body = Vec::new();
    loop {
      let line_end = loop {
        if let Some(end) = self.find(b"\r\n") {
          break end;
        }
        assert!(self.fill().await, "connection closed inside a chunk size");
      };
      let size_text = from_utf8(&self.buf[..line_end]).expect("chunk size is ASCII");
      let size = usize::from_str_radix(size_text.trim(), 16).expect("hex chunk size");
      self.consume(line_end + 2);
      if size == 0 {
        self.ensure(2).await;
        assert_eq!(&self.buf[..2], b"\r\n", "terminating chunk");
        self.consume(2);
        return body;
      }
      self.ensure(size + 2).await;
      body.extend_from_slice(&self.buf[..size]);
      assert_eq!(&self.buf[size..size + 2], b"\r\n", "chunk terminator");
      self.consume(size + 2);
    }
  }

  /// Reads every remaining byte.
  async fn recv_to_eof(&mut self) -> Vec<u8> {
    while self.fill().await {}
    mem::take(&mut self.buf)
  }
}

/// Connects a mock client to `addr`.
async fn connect(driver: &Rc<MockDriver>, addr: SocketAddr) -> ClientConn<TcpStream<MockDriver>> {
  let stream = TcpStream::connect(NetCore::new(Rc::clone(driver)), addr)
    .await
    .expect("client connect");
  ClientConn::new(stream)
}

/// Binds a listener and returns it with its concrete address.
fn listen(driver: &Rc<MockDriver>) -> (TcpListener<MockDriver>, SocketAddr) {
  let listener = TcpListener::bind(NetCore::new(Rc::clone(driver)), any_addr()).expect("bind");
  let addr = listener.local_addr().expect("local address");
  (listener, addr)
}

#[test]
fn keep_alive_reuses_connection() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let app = Router::new()
      .get("/a", || async { Response::ok("one") })
      .get("/b", || async { Response::ok("two") });
    let srv = Server::with_listener(listener)
      .cfg(SrvCfg::new().with_drain_timeout(Duration::from_millis(100)))
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    client.send(b"GET /a HTTP/1.1\r\nHost: x\r\n\r\n").await;
    let first = client.recv_response().await;
    assert_eq!(first.status, 200);
    assert_eq!(first.body, b"one");
    assert_eq!(first.header("connection"), Some("keep-alive"));

    client.send(b"GET /b HTTP/1.1\r\nHost: x\r\n\r\n").await;
    let second = client.recv_response().await;
    assert_eq!(second.status, 200);
    assert_eq!(second.body, b"two");

    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn chunked_request_and_streaming_response() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let app = Router::new()
      .post("/echo", |ctx: Ctx<()>| async move {
        Response::bytes(StatusCode::OK, ctx.body().to_vec())
      })
      .get("/stream", || async move {
        let (tx, body) = StreamBody::channel(8);
        spawn_local(async move {
          for part in [b"a".as_slice(), b"bc", b"def"] {
            if tx.send(part.to_vec()).await.is_err() {
              return;
            }
          }
        })
        .detach();
        Response::stream(body)
      });
    let srv = Server::with_listener(listener).with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    client
      .send(
        b"POST /echo HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n\
          3\r\nabc\r\n2\r\nde\r\n0\r\n\r\n",
      )
      .await;
    let echoed = client.recv_response().await;
    assert_eq!(echoed.status, 200);
    assert_eq!(echoed.body, b"abcde");

    client
      .send(b"GET /stream HTTP/1.1\r\nHost: x\r\n\r\n")
      .await;
    let streamed = client.recv_response().await;
    assert_eq!(streamed.status, 200);
    assert_eq!(streamed.header("transfer-encoding"), Some("chunked"));
    assert_eq!(streamed.body, b"abcdef");

    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn deferred_head_waits_for_release() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let app = Router::new().get("/barrier", || async move {
      let (tx, body) = StreamBody::channel(8);
      spawn_local(async move {
        if tx.send(b"1".to_vec()).await.is_err() {
          return;
        }
        if tx.write_head().await.is_err() {
          return;
        }
        let _ = tx.send(b"2".to_vec()).await;
      })
      .detach();
      Response::stream_deferred(body)
    });
    let srv = Server::with_listener(listener).with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    client
      .send(b"GET /barrier HTTP/1.1\r\nHost: x\r\n\r\n")
      .await;
    let resp = client.recv_response().await;
    assert_eq!(resp.status, 200);
    assert_eq!(resp.body, b"12");

    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn client_disconnect_closes_chunk_tx() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let closed = Rc::new(Cell::new(false));
    let closed_for_app = Rc::clone(&closed);
    let app = Router::new().get("/drop", move || {
      let closed = Rc::clone(&closed_for_app);
      async move {
        let (tx, body) = StreamBody::channel(4);
        spawn_local(async move {
          for _ in 0..4096 {
            if tx.send(vec![b'z'; 4096]).await.is_err() {
              closed.set(true);
              return;
            }
          }
        })
        .detach();
        Response::stream(body)
      }
    });
    let srv = Server::with_listener(listener).with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    client.send(b"GET /drop HTTP/1.1\r\nHost: x\r\n\r\n").await;
    let _ = client.fill().await;
    drop(client);

    for _ in 0..20_000 {
      if closed.get() {
        break;
      }
      hio_exec::yield_now().await;
    }
    assert!(closed.get(), "producer saw the closed stream");

    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn large_body_is_rejected() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let app = Router::new().post("/big", |ctx: Ctx<()>| async move {
      Response::bytes(StatusCode::OK, ctx.body().to_vec())
    });
    let cfg = SrvCfg::new().with_max_body_len(4);
    let srv = Server::with_listener(listener)
      .cfg(cfg)
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    client
      .send(b"POST /big HTTP/1.1\r\nHost: x\r\nContent-Length: 5\r\n\r\nabcde")
      .await;
    let resp = client.recv_response().await;
    assert_eq!(resp.status, 413);

    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn smuggling_shape_is_rejected() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let app = Router::new().get("/ok", || async { Response::ok("ok") });
    let cfg = SrvCfg::new().with_max_head_len(256).with_max_header_cnt(4);
    let srv = Server::with_listener(listener)
      .cfg(cfg)
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let bad_li: [&[u8]; 10] = [
      b"POST /ok HTTP/1.1\r\nHost: x\r\nContent-Length: 3\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
      b"POST /ok HTTP/1.1\r\nHost: x\r\nContent-Length: 3\r\nContent-Length: 4\r\n\r\nabcd",
      b"GET /ok HTTP/1.1\r\nHost: x\r\n folded\r\n\r\n",
      b"GET /ok HTTP/1.1\nHost: x\r\n\r\n",
      b"GET /ok HTTP/1.1\r\nHost: x\r\nBad Name: x\r\n\r\n",
      b"GET /ok HTTP/1.1\r\nHost: x\r\nA: 1\r\nB: 2\r\nC: 3\r\nD: 4\r\nE: 5\r\n\r\n",
      b"GET /ok HTTP/1.1\r\nHost: x\r\nHost: y\r\n\r\n",
      b"GET /ok HTTP/1.1\r\nHost: \r\n\r\n",
      b"POST /ok HTTP/1.0\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
      b"GET /ok HTTP/1.1\r\nHost: x\r\nX-Pad: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\r\n\r\n",
    ];
    for bad in bad_li {
      let mut client = connect(&driver, addr).await;
      client.send(bad).await;
      let resp = client.recv_response().await;
      assert!(
        matches!(resp.status, 400 | 431),
        "unexpected status {} for {:?}",
        resp.status,
        from_utf8(bad)
      );
    }

    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

/// Layer that records entry and exit order.
struct TraceLayer {
  /// Shared event log.
  log: Rc<RefCell<Vec<&'static str>>>,
  /// Event pushed before the inner service.
  enter: &'static str,
  /// Event pushed after the inner service.
  leave: &'static str,
}

impl<C> Layer<C> for TraceLayer {
  type Service = TraceService<C>;

  fn wrap(&self, inner: C) -> Self::Service {
    TraceService {
      inner,
      log: Rc::clone(&self.log),
      enter: self.enter,
      leave: self.leave,
    }
  }
}

/// Service produced by [`TraceLayer`].
struct TraceService<C> {
  /// Inner service.
  inner: C,
  /// Shared event log.
  log: Rc<RefCell<Vec<&'static str>>>,
  /// Entry event.
  enter: &'static str,
  /// Exit event.
  leave: &'static str,
}

impl<S, C: Service<S>> Service<S> for TraceService<C> {
  async fn call(&self, ctx: Ctx<S>) -> Response {
    self.log.borrow_mut().push(self.enter);
    let mut ctx = ctx;
    ctx.set_attr("trace", AttrValue::Text(self.enter.to_owned()));
    let resp = self.inner.call(ctx).await;
    self.log.borrow_mut().push(self.leave);
    resp
  }
}

#[test]
fn routing_layer_and_param() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let log = Rc::new(RefCell::new(Vec::new()));
    let handler_log = Rc::clone(&log);
    let app = Router::new()
      .get("/x", move || {
        let log = Rc::clone(&handler_log);
        async move {
          log.borrow_mut().push("handler");
          Response::ok("x")
        }
      })
      .get("/u/:id", |ctx: Ctx<()>| async move {
        Response::text(StatusCode::OK, ctx.param("id").unwrap_or("missing"))
      })
      .get("/attr", |ctx: Ctx<()>| async move {
        let val = match ctx.attr("trace") {
          Some(AttrValue::Text(text)) => text.clone(),
          _ => String::new(),
        };
        Response::text(StatusCode::OK, val)
      })
      .get("/headers", || async {
        Response::new(StatusCode::OK)
          .header("x-a", "one")
          .header("x-a", "two")
          .set_cookie("a=1")
          .set_cookie("b=2")
          .body("ok")
      })
      .nest(
        "/api",
        Router::new().get("/q", || async { Response::ok("nested") }),
      )
      .merge(Router::new().get("/m", || async { Response::ok("merged") }))
      .layer(TraceLayer {
        log: Rc::clone(&log),
        enter: "inner-in",
        leave: "inner-out",
      })
      .layer(TraceLayer {
        log: Rc::clone(&log),
        enter: "outer-in",
        leave: "outer-out",
      });
    let srv = Server::with_listener(listener).with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    client.send(b"GET /x HTTP/1.1\r\nHost: x\r\n\r\n").await;
    let resp = client.recv_response().await;
    assert_eq!(resp.status, 200);
    assert_eq!(resp.body, b"x");
    assert_eq!(
      *log.borrow(),
      vec!["outer-in", "inner-in", "handler", "inner-out", "outer-out"]
    );

    client.send(b"GET /u/42 HTTP/1.1\r\nHost: x\r\n\r\n").await;
    assert_eq!(client.recv_response().await.body, b"42");

    client.send(b"GET /api/q HTTP/1.1\r\nHost: x\r\n\r\n").await;
    assert_eq!(client.recv_response().await.body, b"nested");

    client.send(b"GET /m HTTP/1.1\r\nHost: x\r\n\r\n").await;
    assert_eq!(client.recv_response().await.body, b"merged");

    client
      .send(b"GET /missing HTTP/1.1\r\nHost: x\r\n\r\n")
      .await;
    assert_eq!(client.recv_response().await.status, 404);

    client
      .send(b"POST /x HTTP/1.1\r\nHost: x\r\nContent-Length: 0\r\n\r\n")
      .await;
    assert_eq!(client.recv_response().await.status, 404);

    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn shutdown_drains_in_flight_request() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let entered = Rc::new(Cell::new(false));
    let entered_for_app = Rc::clone(&entered);
    let app = Router::new().get("/slow", move || {
      let entered = Rc::clone(&entered_for_app);
      async move {
        entered.set(true);
        hio_exec::sleep(Duration::from_millis(30)).await;
        Response::ok("done")
      }
    });
    let srv = Server::with_listener(listener)
      .cfg(SrvCfg::new().with_drain_timeout(Duration::from_millis(500)))
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    client.send(b"GET /slow HTTP/1.1\r\nHost: x\r\n\r\n").await;
    while !entered.get() {
      hio_exec::yield_now().await;
    }
    driver.inject_signal(SignalKind::Terminate);
    let resp = client.recv_response().await;
    assert_eq!(resp.status, 200);
    assert_eq!(resp.body, b"done");
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn method_filter_any_routes_unknown_method() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let app = Router::new().route("/any", MethodFilter::Any, |ctx: Ctx<()>| async move {
      Response::text(StatusCode::OK, ctx.method_str())
    });
    let srv = Server::with_listener(listener).with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    client.send(b"BREW /any HTTP/1.1\r\nHost: x\r\n\r\n").await;
    let resp = client.recv_response().await;
    assert_eq!(resp.status, 200);
    assert_eq!(resp.body, b"BREW");

    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}
