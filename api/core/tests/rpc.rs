//! End-to-end batch RPC behaviour over a real HTTP/1.1 server.

use core::{
  cell::{Cell, RefCell},
  future::pending,
  str::from_utf8,
  time::Duration,
};
use std::rc::Rc;

use hio_api_core::{
  CallLi, Ctx, Ext, Extract, FrameTx, Result, RpcCfg, RpcHandler, RpcService, SetCookie, SetHeader,
  State, decode_frame_li,
};
use hio_exec::{Executor, spawn_local, yield_now};
use hio_http_base::vocab::StatusCode;
use hio_mock::MockDriver;
use hio_signal::ShutdownFlag;
use hio_srv::{Router, Server, SrvCfg};
use hio_test_http::{connect, listen, request, rpc::encode_batch};
use hio_trait::{DriverCfg, SignalKind};

/// Scheduler turns a slow call yields before it answers.
const SLOW_TURN_CNT: usize = 64;

/// Builds one `PUT` request with `x-user: alice`.
fn put_req(path: &str, body: &[u8]) -> Vec<u8> {
  put_req_as(path, body, Some("alice"))
}

/// Builds one `PUT` request without a user field.
fn put_req_anon(path: &str, body: &[u8]) -> Vec<u8> {
  put_req_as(path, body, None)
}

/// Builds one `PUT` request for `user`, if given.
fn put_req_as(path: &str, body: &[u8], user: Option<&str>) -> Vec<u8> {
  match user {
    Some(user) => request("PUT", path, "x", &[("X-User", user)], body),
    None => request("PUT", path, "x", &[], body),
  }
}

/// Business error decoded from an `Err` frame.
#[derive(Debug, PartialEq, Eq, icode::Encode, icode::Decode)]
enum BizErr {
  /// Wrong password.
  BadPassword,
  /// Account locked.
  Locked,
}

/// Extractor used by the deduplication test.
struct AuthUser {
  /// User name from the request head.
  name: String,
}

thread_local! {
  /// Number of times `AuthUser::from_ctx` ran on this thread.
  static EXTRACT_CNT: Cell<u32> = const { Cell::new(0) };
  /// Addresses of the `Rc` shared by every call of the last batch.
  static EXTRACT_PTR: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

impl Extract for AuthUser {
  async fn from_ctx(ctx: &Ctx) -> hio_api_core::Result<Self> {
    EXTRACT_CNT.with(|cnt| cnt.set(cnt.get() + 1));
    // Let the sibling calls reach the same slot before this one finishes.
    for _ in 0..8 {
      yield_now().await;
    }
    let Some(name) = ctx.header("x-user") else {
      return Err(State::NeedSignin.into());
    };
    Ok(Self {
      name: name.to_owned(),
    })
  }
}

/// Test dispatcher of every function id used below.
struct Api {
  /// Calls running right now.
  active: Rc<Cell<usize>>,
  /// Highest number of calls that ran at the same time.
  max_active: Rc<Cell<usize>>,
  /// Whether an endless stream observed the closed connection.
  stream_closed: Rc<Cell<bool>>,
  /// Frames the regression stream already handed to the writer.
  stream_sent: Rc<Cell<usize>>,
}

impl Default for Api {
  fn default() -> Self {
    Self {
      active: Rc::new(Cell::new(0)),
      max_active: Rc::new(Cell::new(0)),
      stream_closed: Rc::new(Cell::new(false)),
      stream_sent: Rc::new(Cell::new(0)),
    }
  }
}

impl Api {
  /// Records one running call.
  fn enter(&self) {
    let now = self.active.get() + 1;
    self.active.set(now);
    if now > self.max_active.get() {
      self.max_active.set(now);
    }
  }

  /// Records one finished call.
  fn leave(&self) {
    self.active.set(self.active.get() - 1);
  }
}

/// Business call that returns through `?`.
fn biz_flow(fail: bool) -> Result<(), BizErr> {
  if fail {
    Err(BizErr::BadPassword)?;
  }
  Ok(())
}

/// Status call built through `From<State>`.
fn status_flow() -> Result<(), ()> {
  Err(State::NeedSignin.into())
}

/// Status call carrying an encoded challenge.
fn captcha_flow(challenge: &u64) -> Result<(), ()> {
  Err(State::Captcha.with(challenge))
}

/// Business call that forwards an extractor failure through `?`.
async fn profile_flow(ctx: &Ctx, locked: bool) -> Result<String, BizErr> {
  let user = ctx.extract::<AuthUser>().await?;
  if locked {
    return Err(BizErr::Locked.into());
  }
  Ok(user.name.clone())
}

impl RpcHandler for Api {
  fn writes_head(&self, func_id: u32) -> bool {
    matches!(func_id, 12 | 18 | 19 | 24)
  }

  async fn call(&self, ctx: Rc<Ctx>, func_id: u32, _call_id: u32, _arg: Vec<u8>, tx: FrameTx) {
    match func_id {
      1 => {
        self.enter();
        for _ in 0..SLOW_TURN_CNT {
          yield_now().await;
        }
        self.leave();
        let _ = tx.ok(&"slow").await;
      }
      2 => {
        self.enter();
        yield_now().await;
        self.leave();
        let _ = tx.ok(&"fast").await;
      }
      10 => {
        let _ = tx.reply(biz_flow(true)).await;
      }
      11 => {
        let _ = tx.reply(status_flow()).await;
      }
      12 => {
        SetCookie::new(Rc::clone(&ctx)).set_max("sid", "token");
        // Wait until the sibling stream stops advancing, which means the
        // writer stalled and the channel is full. The head must still leave.
        let mut last = 0;
        let mut idle = 0;
        while idle < 32 {
          let now = self.stream_sent.get();
          if now == last {
            idle += 1;
          } else {
            last = now;
            idle = 0;
          }
          yield_now().await;
        }
        let _ = tx.ok(&"head").await;
      }
      13 => {
        let stream = tx.stream_tx::<String>();
        for item in ["a", "b", "c"] {
          if stream.send(&item.to_owned()).await.is_err() {
            return;
          }
        }
        let _ = tx.reply_stream::<()>(Ok(())).await;
      }
      14 => {
        let stream = tx.stream_tx::<Vec<u8>>();
        let payload = vec![b'z'; 4096];
        for _ in 0..200_000 {
          if stream.send(&payload).await.is_err() {
            self.stream_closed.set(true);
            return;
          }
        }
      }
      15 => match ctx.extract::<AuthUser>().await {
        Ok(user) => {
          EXTRACT_PTR.with(|ptr_li| ptr_li.borrow_mut().push(Rc::as_ptr(&user) as usize));
          let user = Ext(user);
          let _ = tx.ok(&user.name).await;
        }
        Err(err) => {
          let _ = tx.send_state(err.0, err.1).await;
        }
      },
      16 => {
        let _ = tx.reply(captcha_flow(&42)).await;
      }
      17 => {
        let stream = tx.stream_tx::<Vec<u8>>();
        let payload = vec![b's'; 4096];
        for _ in 0..400 {
          if stream.send(&payload).await.is_err() {
            return;
          }
          self.stream_sent.set(self.stream_sent.get() + 1);
        }
        let _ = tx.reply_stream::<()>(Ok(())).await;
      }
      18 => {
        // Drop the only sender while the head is still deferred, then never
        // finish: the barrier must release through `Drop`, not completion.
        SetCookie::new(Rc::clone(&ctx)).set_max("sid", "early");
        drop(tx);
        pending::<()>().await;
      }
      19 => {
        SetHeader::new(Rc::clone(&ctx)).set("x-demo", "1");
        SetHeader::new(Rc::clone(&ctx)).status(StatusCode::CREATED);
        let _ = tx.ok(&"created").await;
      }
      24 => {
        SetHeader::new(Rc::clone(&ctx)).status(StatusCode::NO_CONTENT);
        let _ = tx.ok(&()).await;
      }
      20 => {
        let _ = tx.reply(profile_flow(&ctx, false).await).await;
      }
      21 => {
        let _ = tx.reply(profile_flow(&ctx, true).await).await;
      }
      22 => {
        // Cancel the extraction owner; its guard must fail the shared slot.
        let owner_ctx = Rc::clone(&ctx);
        let owner = spawn_local(async move {
          let _ = owner_ctx.extract::<AuthUser>().await;
        });
        // `from_ctx` increments the counter before its first yield, so this
        // proves the owner registered the slot.
        while EXTRACT_CNT.with(|cnt| cnt.get()) == 0 {
          yield_now().await;
        }
        owner.abort();
        match ctx.extract::<AuthUser>().await {
          Ok(user) => {
            let _ = tx.ok(&user.name).await;
          }
          Err(err) => {
            let _ = tx.send_state(err.0, err.1).await;
          }
        }
      }
      23 => {
        // Cancel a waiter; the owner must still fill the slot.
        let owner_ctx = Rc::clone(&ctx);
        let owner = spawn_local(async move {
          let _ = owner_ctx.extract::<AuthUser>().await;
        });
        while EXTRACT_CNT.with(|cnt| cnt.get()) == 0 {
          yield_now().await;
        }
        let waiter_ctx = Rc::clone(&ctx);
        let waiter = spawn_local(async move {
          let _ = waiter_ctx.extract::<AuthUser>().await;
        });
        for _ in 0..2 {
          yield_now().await;
        }
        waiter.abort();
        let _ = owner.await;
        match ctx.extract::<AuthUser>().await {
          Ok(user) => {
            let _ = tx.ok(&user.name).await;
          }
          Err(err) => {
            let _ = tx.send_state(err.0, err.1).await;
          }
        }
      }
      _ => {
        let _ = tx.send_status(State::MissFunc).await;
      }
    }
  }
}

#[test]
fn concurrent_call_complete_out_of_order() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let api = Api::default();
    let max_active = Rc::clone(&api.max_active);
    let app = Router::new().put("/rpc", RpcService::new(api));
    let srv = Server::with_listener(listener)
      .cfg(SrvCfg::new().with_drain_timeout(Duration::from_millis(50)))
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    client.send(&put_req("/rpc", &encode_batch(&[1, 2]))).await;
    let resp = client.recv_response().await;
    assert_eq!(resp.status, 200);
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li.len(), 2);
    assert_eq!(frame_li[0].call_id, 2, "fast call finished first");
    assert_eq!(frame_li[1].call_id, 1);
    assert_eq!(max_active.get(), 2, "both calls started concurrently");
    for frame in &frame_li {
      assert_eq!(frame.state, State::Ok);
    }
    assert_eq!(
      icode::decode::<String>(frame_li[0].payload).expect("fast payload"),
      "fast"
    );
    assert_eq!(
      icode::decode::<String>(frame_li[1].payload).expect("slow payload"),
      "slow"
    );

    drop(client);
    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn write_head_barrier_releases_cookie_once() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let app = Router::new().put("/rpc", RpcService::new(Api::default()));
    let srv = Server::with_listener(listener)
      .cfg(SrvCfg::new().with_drain_timeout(Duration::from_millis(50)))
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    // One fast call without a head write and two slow calls that set cookies.
    // The fast frame must wait for the last head writer, and both cookies must
    // reach the wire exactly once.
    client
      .send(&put_req("/rpc", &encode_batch(&[2, 12, 12])))
      .await;
    let resp = client.recv_response().await;
    assert_eq!(resp.status, 200);
    let cookie_li = resp
      .field_li
      .iter()
      .filter(|(name, _)| name.eq_ignore_ascii_case("set-cookie"))
      .collect::<Vec<_>>();
    assert_eq!(cookie_li.len(), 2, "both late cookies reached the head");
    for (_, cookie) in cookie_li {
      assert!(cookie.contains("sid=token"), "cookie value: {cookie}");
    }
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li.len(), 3);
    assert_eq!(frame_li[0].call_id, 1, "buffered fast frame comes first");
    assert_eq!(
      icode::decode::<String>(frame_li[0].payload).expect("fast payload"),
      "fast"
    );
    for frame in &frame_li[1..] {
      assert_eq!(frame.state, State::Ok);
      assert_eq!(
        icode::decode::<String>(frame.payload).expect("head payload"),
        "head"
      );
    }

    drop(client);
    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn stream_cannot_deadlock_the_head_barrier() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let app = Router::new().put("/rpc", RpcService::new(Api::default()));
    let srv = Server::with_listener(listener)
      .cfg(SrvCfg::new().with_drain_timeout(Duration::from_millis(50)))
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    // The streaming call fills the deferred buffer before the slow head writer
    // answers; the head must still be released without waiting for channel
    // room, or the whole connection would deadlock.
    client
      .send(&put_req("/rpc", &encode_batch(&[17, 12])))
      .await;
    let resp = client.recv_response().await;
    assert_eq!(resp.status, 200);
    assert!(
      resp
        .header("set-cookie")
        .is_some_and(|cookie| cookie.contains("sid=token")),
      "head writer released its cookie"
    );
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    let item_cnt = frame_li
      .iter()
      .filter(|frame| frame.call_id == 1 && frame.state == State::StreamItem)
      .count();
    assert_eq!(item_cnt, 400);
    assert!(
      frame_li
        .iter()
        .any(|frame| frame.call_id == 1 && frame.state == State::StreamEnd)
    );
    assert!(
      frame_li
        .iter()
        .any(|frame| frame.call_id == 2 && frame.state == State::Ok)
    );

    drop(client);
    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn stream_item_end_with_stream_end() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let app = Router::new().put("/rpc", RpcService::new(Api::default()));
    let srv = Server::with_listener(listener)
      .cfg(SrvCfg::new().with_drain_timeout(Duration::from_millis(50)))
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    client.send(&put_req("/rpc", &encode_batch(&[13]))).await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li.len(), 4);
    for (frame, want) in frame_li[..3].iter().zip(["a", "b", "c"]) {
      assert_eq!(frame.state, State::StreamItem);
      assert_eq!(icode::decode::<String>(frame.payload).expect("item"), want);
    }
    assert_eq!(frame_li[3].state, State::StreamEnd);
    assert!(frame_li[3].payload.is_empty());

    drop(client);
    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn client_disconnect_stops_the_stream() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let api = Api::default();
    let stream_closed = Rc::clone(&api.stream_closed);
    let app = Router::new().put("/rpc", RpcService::new(api));
    let srv = Server::with_listener(listener)
      .cfg(SrvCfg::new().with_drain_timeout(Duration::from_millis(50)))
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    client.send(&put_req("/rpc", &encode_batch(&[14]))).await;
    let _ = client.recv_head().await;
    drop(client);

    for _ in 0..200_000 {
      if stream_closed.get() {
        break;
      }
      yield_now().await;
    }
    assert!(stream_closed.get(), "producer saw the closed connection");

    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn extractor_runs_once_per_batch() {
  EXTRACT_CNT.with(|cnt| cnt.set(0));
  EXTRACT_PTR.with(|ptr_li| ptr_li.borrow_mut().clear());
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let app = Router::new().put("/rpc", RpcService::new(Api::default()));
    let srv = Server::with_listener(listener)
      .cfg(SrvCfg::new().with_drain_timeout(Duration::from_millis(50)))
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    client
      .send(&put_req("/rpc", &encode_batch(&[15, 15, 15])))
      .await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li.len(), 3);
    for frame in &frame_li {
      assert_eq!(frame.state, State::Ok);
      assert_eq!(
        icode::decode::<String>(frame.payload).expect("user"),
        "alice"
      );
    }
    assert_eq!(
      EXTRACT_CNT.with(|cnt| cnt.get()),
      1,
      "from_ctx ran once for the batch"
    );
    let ptr_li = EXTRACT_PTR.with(|ptr_li| ptr_li.borrow().clone());
    assert_eq!(ptr_li.len(), 3);
    assert!(
      ptr_li.windows(2).all(|pair| pair[0] == pair[1]),
      "every call reused the same extracted value"
    );

    drop(client);
    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn business_and_protocol_err_roundtrip() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let app = Router::new().put("/rpc", RpcService::new(Api::default()).with_batch_limit(2));
    let srv = Server::with_listener(listener)
      .cfg(SrvCfg::new().with_drain_timeout(Duration::from_millis(50)))
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;

    // Business error travels as an `Err` frame with the typed payload.
    client.send(&put_req("/rpc", &encode_batch(&[10]))).await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li.len(), 1);
    assert_eq!(frame_li[0].state, State::Err);
    assert_eq!(
      icode::decode::<BizErr>(frame_li[0].payload).expect("biz error"),
      BizErr::BadPassword
    );

    // Status errors carry no payload; captcha carries its challenge.
    client.send(&put_req("/rpc", &encode_batch(&[11]))).await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li[0].state, State::NeedSignin);
    assert!(frame_li[0].payload.is_empty());

    client.send(&put_req("/rpc", &encode_batch(&[16]))).await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li[0].state, State::Captcha);
    assert_eq!(
      icode::decode::<u64>(frame_li[0].payload).expect("challenge"),
      42
    );

    // Unknown function id.
    client.send(&put_req("/rpc", &encode_batch(&[999]))).await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li[0].state, State::MissFunc);

    // Malformed request body.
    client.send(&put_req("/rpc", &[0xff, 0xff, 0xff])).await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li[0].state, State::ArgsInvalid);

    // Too many calls for the configured limit.
    client
      .send(&put_req("/rpc", &encode_batch(&[2, 2, 2])))
      .await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li[0].state, State::BatchLimit);

    drop(client);
    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn batch_limit_is_enforced() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let cfg = RpcCfg {
      batch_limit: 4,
      max_arg_len: 4,
      max_body_len: 4,
    };
    let app = Router::new().put("/rpc", RpcService::new(Api::default()).with_cfg(cfg));
    let srv = Server::with_listener(listener)
      .cfg(SrvCfg::new().with_drain_timeout(Duration::from_millis(50)))
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;

    // One argument above `max_arg_len`.
    let body = icode::encode(&CallLi {
      id_li: vec![1],
      func_li: vec![2],
      arg_li: vec![vec![0; 5]],
    });
    client.send(&put_req("/rpc", &body)).await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li[0].state, State::BatchLimit);

    // Every argument fits, but their total passes `max_body_len`.
    let body = icode::encode(&CallLi {
      id_li: vec![1, 2],
      func_li: vec![2, 2],
      arg_li: vec![vec![0; 3], vec![0; 3]],
    });
    client.send(&put_req("/rpc", &body)).await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li[0].state, State::BatchLimit);

    // The three parallel lists disagree in length.
    let body = icode::encode(&CallLi {
      id_li: vec![1],
      func_li: vec![2, 2],
      arg_li: vec![Vec::new()],
    });
    client.send(&put_req("/rpc", &body)).await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li[0].state, State::ArgsInvalid);

    // An empty batch is invalid as well.
    let body = icode::encode(&CallLi {
      id_li: Vec::new(),
      func_li: Vec::new(),
      arg_li: Vec::new(),
    });
    client.send(&put_req("/rpc", &body)).await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li[0].state, State::ArgsInvalid);

    // Two calls sharing one id would make the response ambiguous.
    let body = icode::encode(&CallLi {
      id_li: vec![7, 7],
      func_li: vec![2, 2],
      arg_li: vec![Vec::new(), Vec::new()],
    });
    client.send(&put_req("/rpc", &body)).await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li[0].state, State::ArgsInvalid);

    // Call id zero is reserved for a batch-level protocol error, so it never
    // names a call: the whole batch is rejected and answered on frame zero.
    let body = icode::encode(&CallLi {
      id_li: vec![0],
      func_li: vec![2],
      arg_li: vec![Vec::new()],
    });
    client.send(&put_req("/rpc", &body)).await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li.len(), 1, "no per-call frame");
    assert_eq!(frame_li[0].call_id, 0);
    assert_eq!(frame_li[0].state, State::ArgsInvalid);

    drop(client);
    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn extractor_error_is_reused_per_batch() {
  EXTRACT_CNT.with(|cnt| cnt.set(0));
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let app = Router::new().put("/rpc", RpcService::new(Api::default()));
    let srv = Server::with_listener(listener)
      .cfg(SrvCfg::new().with_drain_timeout(Duration::from_millis(50)))
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    client
      .send(&put_req_anon("/rpc", &encode_batch(&[15, 15, 15])))
      .await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li.len(), 3);
    for frame in &frame_li {
      assert_eq!(frame.state, State::NeedSignin);
    }
    assert_eq!(
      EXTRACT_CNT.with(|cnt| cnt.get()),
      1,
      "a failed extraction is shared instead of retried"
    );

    drop(client);
    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn extractor_failure_flows_through_question_mark() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let app = Router::new().put("/rpc", RpcService::new(Api::default()));
    let srv = Server::with_listener(listener)
      .cfg(SrvCfg::new().with_drain_timeout(Duration::from_millis(50)))
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;

    // A `Result<R, BizErr>` business function forwards the extractor status.
    client
      .send(&put_req_anon("/rpc", &encode_batch(&[20])))
      .await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li[0].state, State::NeedSignin);

    client.send(&put_req("/rpc", &encode_batch(&[20]))).await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li[0].state, State::Ok);
    assert_eq!(
      icode::decode::<String>(frame_li[0].payload).expect("user"),
      "alice"
    );

    // A business error still travels as an `Err` frame.
    client.send(&put_req("/rpc", &encode_batch(&[21]))).await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li[0].state, State::Err);
    assert_eq!(
      icode::decode::<BizErr>(frame_li[0].payload).expect("biz error"),
      BizErr::Locked
    );

    drop(client);
    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn cancelled_extractor_owner_fails_the_slot() {
  EXTRACT_CNT.with(|cnt| cnt.set(0));
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let app = Router::new().put("/rpc", RpcService::new(Api::default()));
    let srv = Server::with_listener(listener)
      .cfg(SrvCfg::new().with_drain_timeout(Duration::from_millis(50)))
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    client.send(&put_req("/rpc", &encode_batch(&[22]))).await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li[0].state, State::Internal);
    assert_eq!(
      EXTRACT_CNT.with(|cnt| cnt.get()),
      1,
      "the waiter reused the owner's failed slot"
    );

    drop(client);
    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn cancelled_extractor_waiter_does_not_break_the_slot() {
  EXTRACT_CNT.with(|cnt| cnt.set(0));
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let app = Router::new().put("/rpc", RpcService::new(Api::default()));
    let srv = Server::with_listener(listener)
      .cfg(SrvCfg::new().with_drain_timeout(Duration::from_millis(50)))
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    client.send(&put_req("/rpc", &encode_batch(&[23]))).await;
    let resp = client.recv_response().await;
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li[0].state, State::Ok);
    assert_eq!(
      icode::decode::<String>(frame_li[0].payload).expect("user"),
      "alice"
    );
    assert_eq!(
      EXTRACT_CNT.with(|cnt| cnt.get()),
      1,
      "the cancelled waiter did not start a second extraction"
    );

    drop(client);
    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn set_header_and_status_reach_the_wire() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let app = Router::new().put("/rpc", RpcService::new(Api::default()));
    let srv = Server::with_listener(listener)
      .cfg(SrvCfg::new().with_drain_timeout(Duration::from_millis(50)))
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    client.send(&put_req("/rpc", &encode_batch(&[19]))).await;
    let resp = client.recv_response().await;
    assert_eq!(resp.status, 201);
    assert_eq!(resp.header("x-demo"), Some("1"));
    let frame_li = decode_frame_li(&resp.body).expect("frames");
    assert_eq!(frame_li[0].state, State::Ok);
    assert_eq!(
      icode::decode::<String>(frame_li[0].payload).expect("body"),
      "created"
    );

    drop(client);
    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn bodyless_status_keeps_the_connection_aligned() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let app = Router::new().put("/rpc", RpcService::new(Api::default()));
    let srv = Server::with_listener(listener)
      .cfg(SrvCfg::new().with_drain_timeout(Duration::from_millis(50)))
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    client.send(&put_req("/rpc", &encode_batch(&[24]))).await;
    let resp = client.recv_response().await;
    assert_eq!(resp.status, 204);
    assert!(resp.body.is_empty(), "204 carries no body");

    // A bodyless status must not swallow the next response on this connection.
    client.send(&put_req("/rpc", &encode_batch(&[2]))).await;
    let resp = client.recv_response().await;
    assert_eq!(resp.status, 200);
    assert_eq!(
      icode::decode::<String>(decode_frame_li(&resp.body).expect("frames")[0].payload)
        .expect("body"),
      "fast"
    );

    drop(client);
    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}

#[test]
fn dropped_write_head_task_releases_the_barrier() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let (listener, addr) = listen(&driver);
    let flag = ShutdownFlag::new();
    let app = Router::new().put("/rpc", RpcService::new(Api::default()));
    let srv = Server::with_listener(listener)
      .cfg(SrvCfg::new().with_drain_timeout(Duration::from_millis(50)))
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let mut client = connect(&driver, addr).await;
    // The head writer drops its sender and then never finishes. The response
    // head must still leave, which only `Drop` can do here.
    client.send(&put_req("/rpc", &encode_batch(&[18]))).await;
    let head = client.recv_head().await;
    let head = from_utf8(head).expect("head is UTF-8");
    assert!(
      head.lines().any(
        |line| line.to_ascii_lowercase().starts_with("set-cookie:") && line.contains("sid=early")
      ),
      "head reached the wire: {head}"
    );

    drop(client);
    driver.inject_signal(SignalKind::Terminate);
    // The cancelled call task keeps no sender once the executor drops it.
    drop(task);
  });
}
