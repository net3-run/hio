#![cfg(feature = "h3")]
//! Dual-stack HTTP/1.1, HTTP/2 and HTTP/3 server behaviour, RPC over HTTP/3,
//! `Alt-Svc` injection and the hot-restart generation switch.

use std::{
  cell::Cell,
  net::SocketAddr,
  rc::Rc,
  sync::Arc,
  time::{Duration, Instant},
};

use hio::{Runtime, rt::current_net_core, spawn_local};
use hio_api_core::{
  CallLi, Ctx, FrameTx, RpcHandler, RpcService, SetCookie, State, decode_frame_li,
};
use hio_buf::LocalBuf;
use hio_exec::{sleep, timeout, yield_now};
use hio_h3::{DATA, H3ClientConn, H3ConnCfg, HEADERS, RequestHead, code};
use hio_http_base::vocab::StatusCode;
use hio_quic::{ClientCfg, Endpoint, EndpointCfg, Error as QuicError, ServerCfg, crypto::provider};
use hio_quic_dcid::{CORE_SLOT_CNT, DcidRoute, GEN_CNT};
use hio_req::{AlpnPolicy, Client};
use hio_restart::{BpfProg, SimCtx};
use hio_signal::ShutdownFlag;
use hio_srv::{H3Cfg, MethodFilter, Response, Router, Server, Service, SrvCfg, StreamBody};
use hio_udp::UdpSock;
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};

/// Server name carried by the generated certificate.
const SERVER_NAME: &str = "localhost";

/// ALPN protocol of HTTP/3.
const ALPN: &[u8] = hio_h3::ALPN_H3;

/// Builds a self-signed client/server pair with the HTTP/3 ALPN.
#[expect(
  clippy::disallowed_types,
  reason = "rustls QUIC configuration is shared through Arc"
)]
fn tls_pair() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let cert_der = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut root = RootCertStore::empty();
  root.add(cert_der.clone()).expect("trust anchor");
  let mut client = ClientConfig::builder_with_provider(Arc::new(provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(root)
    .with_no_client_auth();
  client.alpn_protocols = vec![ALPN.to_vec()];
  let mut server = ServerConfig::builder_with_provider(Arc::new(provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  server.alpn_protocols = vec![ALPN.to_vec()];
  (Arc::new(client), Arc::new(server))
}

/// Request head helper for the HTTP/3 client.
fn h3_head(method: &str, path: &str) -> RequestHead {
  RequestHead {
    method: LocalBuf::copy_from_slice(method.as_bytes()),
    scheme: Some(LocalBuf::from_static(b"https")),
    authority: Some(LocalBuf::from_static(SERVER_NAME.as_bytes())),
    path: Some(LocalBuf::copy_from_slice(path.as_bytes())),
    field_li: Vec::new(),
    content_length: None,
  }
}

/// Appends one QUIC variable-length integer.
fn put_varint(out: &mut Vec<u8>, val: u64) {
  if val < 1 << 6 {
    out.push(val as u8);
  } else if val < 1 << 14 {
    out.extend_from_slice(&((val as u16) | 0x4000).to_be_bytes());
  } else if val < 1 << 30 {
    out.extend_from_slice(&((val as u32) | 0x8000_0000).to_be_bytes());
  } else {
    out.extend_from_slice(&(val | 0xc000_0000_0000_0000).to_be_bytes());
  }
}

/// Appends one QPACK prefixed integer.
fn put_qpack_int(out: &mut Vec<u8>, val: u64, prefix: u8, first: u8) {
  let mask = (1_u16 << prefix) - 1;
  if val < u64::from(mask) {
    out.push(first | val as u8);
    return;
  }
  out.push(first | mask as u8);
  let mut rest = val - u64::from(mask);
  while rest >= 128 {
    out.push((rest as u8 & 0x7f) | 0x80);
    rest >>= 7;
  }
  out.push(rest as u8);
}

/// Appends one frame.
fn put_frame(out: &mut Vec<u8>, ty: u64, payload: &[u8]) {
  put_varint(out, ty);
  put_varint(out, payload.len() as u64);
  out.extend_from_slice(payload);
}

/// Reads one QUIC variable-length integer, advancing `pos`.
fn read_varint(buf: &[u8], pos: &mut usize) -> u64 {
  let first = buf[*pos];
  let len = 1_usize << (first >> 6);
  let mut val = u64::from(first & 0x3f);
  for i in 1..len {
    val = (val << 8) | u64::from(buf[*pos + i]);
  }
  *pos += len;
  val
}

/// One literal name and value pair.
type FieldPair<'a> = (&'a [u8], &'a [u8]);

/// Builds a QPACK field section with literal names and no dynamic reference.
fn field_section(field_li: &[FieldPair<'_>]) -> Vec<u8> {
  let mut out = vec![0, 0];
  for (name, value) in field_li {
    put_qpack_int(&mut out, name.len() as u64, 3, 0x20);
    out.extend_from_slice(name);
    put_qpack_int(&mut out, value.len() as u64, 7, 0x00);
    out.extend_from_slice(value);
  }
  out
}

/// RPC dispatcher used by the HTTP/3 full-chain test.
struct Api {
  /// Set once a cancelled stream makes a send fail.
  stopped: Rc<Cell<bool>>,
}

impl RpcHandler for Api {
  fn writes_head(&self, func_id: u32) -> bool {
    func_id == 3
  }

  async fn call(&self, ctx: Rc<Ctx>, func_id: u32, call_id: u32, _arg: Vec<u8>, tx: FrameTx) {
    match func_id {
      1 => {
        // Different yields make the completion order differ from the request
        // order, which the client must still match by call id.
        for _ in 0..(call_id % 4) {
          yield_now().await;
        }
        let _ = tx.ok(&call_id).await;
      }
      2 => {
        let stream = tx.stream_tx::<u32>();
        for item in 0..3_u32 {
          if stream.send(&item).await.is_err() {
            return;
          }
        }
        let _ = tx.reply_stream::<()>(Ok(())).await;
      }
      3 => {
        SetCookie::new(Rc::clone(&ctx)).set_max("sid", "token");
        let _ = tx.ok(&"cookie").await;
      }
      4 => {
        let stream = tx.stream_tx::<u32>();
        for item in 0..10_000_u32 {
          if stream.send(&item).await.is_err() {
            self.stopped.set(true);
            return;
          }
          yield_now().await;
        }
        let _ = tx.reply_stream::<()>(Ok(())).await;
      }
      _ => {
        let _ = tx.send_status(State::MissFunc).await;
      }
    }
  }
}

/// Waits until `cond` holds or the loop budget expires.
async fn wait_until(cond: impl Fn() -> bool) {
  for _ in 0..200 {
    if cond() {
      return;
    }
    sleep(Duration::from_millis(5)).await;
  }
}

#[test]
fn dual_stack_serves_h1_h2_h3_with_alt_svc() {
  let runtime = Runtime::new().expect("runtime");
  runtime.block_on(async {
    let flag = ShutdownFlag::new();
    let stopped = Rc::new(Cell::new(false));
    let stopped_task = Rc::clone(&stopped);
    let server = Server::on(current_net_core(), "127.0.0.1:0")
      .expect("bind")
      .cfg(SrvCfg::new().with_drain_timeout(Duration::from_secs(5)))
      .with_shutdown_flag(flag.clone());
    let addr = server.local_addr().expect("local address");
    let port = addr.port();
    let server = server.with_alt_svc(port);
    let (client_tls, server_tls) = tls_pair();
    let h3 = H3Cfg::new(
      addr,
      ServerCfg {
        cfg: EndpointCfg::default().with_identity(DcidRoute::new(0, 0)),
        tls: server_tls,
      },
    );
    let server_task = spawn_local(async move {
      server
        .serve_h3(
          Router::new()
            .get("/echo", || async { Response::ok("hello") })
            .get("/upper", || async {
              Response::ok("upper")
                .header("X-Upper", "Yes")
                .header("alt-svc", "custom")
            })
            .get("/deferred", || async {
              let (tx, body) = StreamBody::channel(2);
              spawn_local(async move {
                tx.set_cookie("sid=token");
                if tx.write_head().await.is_err() {
                  return;
                }
                let _ = tx.send("chunk").await;
              })
              .detach();
              Response::stream_deferred(body)
            })
            .get("/long", || async {
              let (tx, body) = StreamBody::channel(2);
              spawn_local(async move {
                for _ in 0..4 {
                  if tx.send("chunk").await.is_err() {
                    return;
                  }
                  sleep(Duration::from_millis(10)).await;
                }
              })
              .detach();
              Response::stream(body)
            })
            .route(
              "/rpc",
              MethodFilter::Put,
              RpcService::new(Api {
                stopped: Rc::clone(&stopped_task),
              }),
            ),
          h3,
        )
        .await
        .expect("dual-stack server");
    });

    // HTTP/1.1 and HTTP/2 over TCP.
    let core = current_net_core();
    let h1 = Client::builder(Rc::clone(core.driver_rc()))
      .with_alpn(AlpnPolicy::Http1Only)
      .build()
      .expect("h1 client");
    let h1_resp = h1
      .get(format!("http://{addr}/echo"))
      .send()
      .await
      .expect("h1 response");
    assert_eq!(h1_resp.status().as_u16(), 200);
    assert_eq!(
      h1_resp.into_buf().await.expect("h1 body").as_slice(),
      b"hello"
    );
    #[cfg(feature = "h2")]
    {
      let h2 = Client::builder(Rc::clone(core.driver_rc()))
        .with_alpn(AlpnPolicy::H2PriorKnowledge)
        .build()
        .expect("h2 client");
      let h2_resp = h2
        .get(format!("http://{addr}/echo"))
        .send()
        .await
        .expect("h2 response");
      assert_eq!(h2_resp.status().as_u16(), 200);
      let h2_alt = h2_resp.header("alt-svc").expect("h2 alt-svc").to_owned();
      assert!(h2_alt.contains(&format!("h3=\":{port}\"")));
      assert_eq!(
        h2_resp.into_buf().await.expect("h2 body").as_slice(),
        b"hello"
      );
    }

    // HTTP/3 over UDP on the same port.
    let client = Rc::new(
      Endpoint::client(
        UdpSock::bind(current_net_core(), "127.0.0.1:0").expect("client socket"),
        ClientCfg {
          cfg: EndpointCfg::default(),
          tls: client_tls,
        },
      )
      .expect("client endpoint"),
    );
    let client_flag = ShutdownFlag::new();
    spawn_local({
      let client = Rc::clone(&client);
      let flag = client_flag.clone();
      async move {
        let _ = client.run(&flag).await;
      }
    })
    .detach();
    let conn = timeout(Duration::from_secs(10), client.connect(addr, SERVER_NAME))
      .await
      .expect("h3 handshake timeout")
      .expect("h3 handshake");
    let h3 = H3ClientConn::connect(conn, H3ConnCfg::default())
      .await
      .expect("h3 client");
    let resp = h3
      .request(h3_head("GET", "/echo"), b"")
      .await
      .expect("h3 response");
    assert_eq!(resp.status, 200);
    assert_eq!(resp.body, b"hello");
    assert!(
      resp
        .header_li
        .iter()
        .any(|field| field.name.as_slice() == b"alt-svc"
          && field.value.windows(4).any(|win| win == b"h3=\""))
    );

    // RPC batch, deferred Set-Cookie head and server streaming over HTTP/3.
    let batch = CallLi {
      id_li: vec![3, 1, 2],
      func_li: vec![1, 1, 1],
      arg_li: vec![Vec::new(), Vec::new(), Vec::new()],
    };
    let resp = h3
      .request(h3_head("PUT", "/rpc"), &icode::encode(&batch))
      .await
      .expect("rpc batch");
    let frame_li = decode_frame_li(&resp.body).expect("batch frames");
    assert_eq!(frame_li.len(), 3);
    assert!(frame_li.iter().all(|frame| frame.state == State::Ok));
    let mut id_li: Vec<u32> = frame_li.iter().map(|frame| frame.call_id).collect();
    id_li.sort_unstable();
    assert_eq!(id_li, vec![1, 2, 3]);

    let cookie = CallLi {
      id_li: vec![9],
      func_li: vec![3],
      arg_li: vec![Vec::new()],
    };
    let resp = h3
      .request(h3_head("PUT", "/rpc"), &icode::encode(&cookie))
      .await
      .expect("rpc cookie");
    assert!(
      resp.header_li.iter().any(
        |field| field.name.as_slice() == b"set-cookie" && field.value.starts_with(b"sid=token")
      )
    );

    let stream = CallLi {
      id_li: vec![10],
      func_li: vec![2],
      arg_li: vec![Vec::new()],
    };
    let resp = h3
      .request(h3_head("PUT", "/rpc"), &icode::encode(&stream))
      .await
      .expect("rpc stream");
    let frame_li = decode_frame_li(&resp.body).expect("stream frames");
    assert_eq!(frame_li.len(), 4);
    assert_eq!(frame_li[3].state, State::StreamEnd);

    // A cancelled HTTP/3 response makes the streaming producer stop.
    let cancelled = CallLi {
      id_li: vec![11],
      func_li: vec![4],
      arg_li: vec![Vec::new()],
    };
    let mut reader = h3
      .open_request(h3_head("PUT", "/rpc"), &icode::encode(&cancelled))
      .await
      .expect("cancelled request");
    let _ = reader.recv_head().await.expect("cancelled head");
    let _ = reader.next_chunk(4096).await.expect("first stream chunk");
    reader
      .cancel(code::H3_REQUEST_CANCELLED)
      .expect("cancel request");
    wait_until(|| stopped.get()).await;
    assert!(
      stopped.get(),
      "the RPC producer did not observe cancellation"
    );

    // A handler field is lower-cased and a handler-owned `alt-svc` is not
    // duplicated by the server-level advertisement.
    let resp = h3
      .request(h3_head("GET", "/upper"), b"")
      .await
      .expect("upper response");
    assert!(
      resp
        .header_li
        .iter()
        .any(|field| field.name.as_slice() == b"x-upper" && field.value.as_slice() == b"Yes")
    );
    let alt_li: Vec<&[u8]> = resp
      .header_li
      .iter()
      .filter(|field| field.name.as_slice() == b"alt-svc")
      .map(|field| field.value.as_slice())
      .collect();
    assert_eq!(alt_li, vec![b"custom".as_slice()]);

    // A deferred head is released for HEAD, so the status and cookie reach the
    // client while the body stays empty.
    let mut reader = h3
      .open_request(h3_head("HEAD", "/deferred"), b"")
      .await
      .expect("deferred head request");
    let (status, header_li) = reader.recv_head().await.expect("deferred head");
    assert_eq!(status, 200);
    assert!(
      header_li.iter().any(
        |field| field.name.as_slice() == b"set-cookie" && field.value.starts_with(b"sid=token")
      )
    );
    assert!(
      reader
        .read_all(1 << 20)
        .await
        .expect("head body")
        .is_empty()
    );

    client_flag.set();
    flag.set();
    let _ = timeout(Duration::from_secs(10), server_task).await;
  });
}

#[test]
fn restart_generation_routes_old_streams_and_sends_goaway() {
  let runtime = Runtime::new().expect("runtime");
  runtime.block_on(async {
    let flag = ShutdownFlag::new();
    let stopped = Rc::new(Cell::new(false));
    let server = Server::on(current_net_core(), "127.0.0.1:0")
      .expect("bind")
      .cfg(SrvCfg::new().with_drain_timeout(Duration::from_secs(5)))
      .with_shutdown_flag(flag.clone());
    let addr = server.local_addr().expect("local address");
    let (client_tls, server_tls) = tls_pair();
    let h3 = H3Cfg::new(
      addr,
      ServerCfg {
        cfg: EndpointCfg::default()
          .with_identity(DcidRoute::new(0, 0))
          .with_drain_ms(5_000),
        tls: server_tls,
      },
    );
    let server_task = spawn_local(async move {
      server
        .serve_h3(
          Router::new()
            .get("/echo", || async { Response::ok("hello") })
            .get("/upper", || async {
              Response::ok("upper")
                .header("X-Upper", "Yes")
                .header("alt-svc", "custom")
            })
            .get("/deferred", || async {
              let (tx, body) = StreamBody::channel(2);
              spawn_local(async move {
                tx.set_cookie("sid=token");
                if tx.write_head().await.is_err() {
                  return;
                }
                let _ = tx.send("chunk").await;
              })
              .detach();
              Response::stream_deferred(body)
            })
            .get("/long", || async {
              let (tx, body) = StreamBody::channel(2);
              spawn_local(async move {
                for _ in 0..4 {
                  if tx.send("chunk").await.is_err() {
                    return;
                  }
                  sleep(Duration::from_millis(10)).await;
                }
              })
              .detach();
              Response::stream(body)
            })
            .route(
              "/rpc",
              MethodFilter::Put,
              RpcService::new(Api {
                stopped: Rc::clone(&stopped),
              }),
            ),
          h3,
        )
        .await
        .expect("server");
    });
    let client = Endpoint::client(
      UdpSock::bind(current_net_core(), "127.0.0.1:0").expect("client socket"),
      ClientCfg {
        cfg: EndpointCfg::default(),
        tls: client_tls,
      },
    )
    .expect("client endpoint");
    let client = Rc::new(client);
    let client_flag = ShutdownFlag::new();
    spawn_local({
      let client = Rc::clone(&client);
      let flag = client_flag.clone();
      async move {
        let _ = client.run(&flag).await;
      }
    })
    .detach();
    let conn = timeout(Duration::from_secs(10), client.connect(addr, SERVER_NAME))
      .await
      .expect("handshake timeout")
      .expect("handshake");
    let h3 = H3ClientConn::connect(conn, H3ConnCfg::default())
      .await
      .expect("h3 client");
    let mut reader = h3
      .open_request(h3_head("GET", "/long"), b"")
      .await
      .expect("long request");
    let (status, _) = reader.recv_head().await.expect("long head");
    assert_eq!(status, 200);
    let first = reader
      .next_chunk(4096)
      .await
      .expect("first chunk")
      .expect("chunk present");
    assert_eq!(first, b"chunk");

    // The old generation drains: GOAWAY stops new streams while accepted bytes
    // keep flowing until the stream ends.
    flag.set();
    let body = reader.read_all(1 << 20).await.expect("remaining body");
    assert_eq!(body, b"chunkchunkchunk");
    wait_until(|| h3.goaway_id().is_some()).await;
    assert!(h3.goaway_id().is_some(), "client did not observe GOAWAY");
    let _ = timeout(Duration::from_secs(10), server_task).await;
    client_flag.set();

    // The kernel routing program sends short-header packets of the old
    // generation back to the old core and new long-header packets to the active
    // generation.
    assert_generation_routing();
  });
}

/// Checks the eBPF routing decision for one restart generation switch.
fn assert_generation_routing() {
  let dcid = DcidRoute::new(0, 3);
  let mut payload = vec![0_u8; 8];
  payload.extend_from_slice(&[0x40]);
  payload.extend_from_slice(&dcid.encode_prefix());
  let prog = BpfProg::reuseport_route(3, 4);
  let ctx = SimCtx {
    ip_protocol: 17,
    payload: &payload,
    hash: 3,
    active_gen: 1,
    core_cnt: 4,
  };
  assert_eq!(prog.simulate(&ctx), Some(3), "old short header must stay");

  let mut initial = vec![0_u8; 8];
  initial.extend_from_slice(&[0xc0]);
  initial.extend_from_slice(&dcid.encode_prefix());
  let ctx = SimCtx {
    ip_protocol: 17,
    payload: &initial,
    hash: 3,
    active_gen: 1,
    core_cnt: 4,
  };
  let chosen = prog.simulate(&ctx).expect("new initial routed");
  assert!(
    chosen >= u32::from(GEN_CNT - 1) * CORE_SLOT_CNT,
    "new Initial must reach the active generation"
  );
}

/// Starts a dual-stack server with `app` and `cfg`.
#[expect(
  clippy::disallowed_types,
  reason = "rustls QUIC configuration is shared through Arc"
)]
async fn start_app<C>(
  app: Router<(), C>,
  cfg: SrvCfg,
) -> (
  SocketAddr,
  ShutdownFlag,
  hio_exec::JoinHandle<()>,
  Arc<ClientConfig>,
)
where
  C: Service<()> + 'static,
{
  let flag = ShutdownFlag::new();
  let server = Server::on(current_net_core(), "127.0.0.1:0")
    .expect("bind")
    .cfg(cfg)
    .with_shutdown_flag(flag.clone());
  let addr = server.local_addr().expect("local address");
  let (client_tls, server_tls) = tls_pair();
  let h3 = H3Cfg::new(
    addr,
    ServerCfg {
      cfg: EndpointCfg::default().with_identity(DcidRoute::new(0, 0)),
      tls: server_tls,
    },
  );
  let task = spawn_local(async move {
    server.serve_h3(app, h3).await.expect("server");
  });
  (addr, flag, task, client_tls)
}

/// Starts a dual-stack server with `cfg` and one `GET /echo` route.
#[expect(
  clippy::disallowed_types,
  reason = "rustls QUIC configuration is shared through Arc"
)]
async fn start_echo(
  cfg: SrvCfg,
) -> (
  SocketAddr,
  ShutdownFlag,
  hio_exec::JoinHandle<()>,
  Arc<ClientConfig>,
) {
  start_app(
    Router::new().get("/echo", || async { Response::ok("hello") }),
    cfg,
  )
  .await
}

/// Dials the dual-stack server over HTTP/3.
#[expect(
  clippy::disallowed_types,
  reason = "rustls QUIC configuration is shared through Arc"
)]
async fn connect_h3(
  addr: SocketAddr,
  client_tls: Arc<ClientConfig>,
) -> (hio_h3::H3ClientConn, ShutdownFlag) {
  let client = Rc::new(
    Endpoint::client(
      UdpSock::bind(current_net_core(), "127.0.0.1:0").expect("client socket"),
      ClientCfg {
        cfg: EndpointCfg::default(),
        tls: client_tls,
      },
    )
    .expect("client endpoint"),
  );
  let flag = ShutdownFlag::new();
  spawn_local({
    let client = Rc::clone(&client);
    let flag = flag.clone();
    async move {
      let _ = client.run(&flag).await;
    }
  })
  .detach();
  let conn = timeout(Duration::from_secs(10), client.connect(addr, SERVER_NAME))
    .await
    .expect("handshake timeout")
    .expect("handshake");
  let h3 = H3ClientConn::connect(conn, H3ConnCfg::default())
    .await
    .expect("h3 client");
  (h3, flag)
}

#[test]
fn h3_malformed_authority_resets_the_stream() {
  let runtime = Runtime::new().expect("runtime");
  runtime.block_on(async {
    let called = Rc::new(Cell::new(false));
    let app = Router::new().get("/echo", {
      let called = Rc::clone(&called);
      move || {
        let called = Rc::clone(&called);
        async move {
          called.set(true);
          Response::ok("hello")
        }
      }
    });
    let (addr, flag, server_task, client_tls) = start_app(app, SrvCfg::new()).await;
    let (h3, client_flag) = connect_h3(addr, client_tls).await;

    let stream = h3.conn().open_bidi().await.expect("open bidi");
    let (send, recv) = stream.split();
    let mut out = Vec::new();
    put_frame(
      &mut out,
      HEADERS,
      &field_section(&[
        (b":method", b"GET"),
        (b":scheme", b"https"),
        (b":path", b"/echo"),
        (b":authority", b"a/b"),
      ]),
    );
    send.send(&out).await.expect("request frames");
    send.finish().expect("finish");

    let mut buf = [0_u8; 64];
    let reset = timeout(Duration::from_secs(5), recv.recv(&mut buf))
      .await
      .expect("reset timeout")
      .expect_err("a malformed :authority must be reset");
    assert!(
      matches!(reset, QuicError::StreamReset(reset_code) if reset_code == code::H3_MESSAGE_ERROR),
      "unexpected reset {reset:?}"
    );
    assert!(!called.get(), "the router must never see the request");

    client_flag.set();
    flag.set();
    let _ = timeout(Duration::from_secs(5), server_task).await;
  });
}

#[test]
fn h3_max_body_len_is_enforced() {
  let runtime = Runtime::new().expect("runtime");
  runtime.block_on(async {
    let (addr, flag, server_task, client_tls) =
      start_echo(SrvCfg::new().with_max_body_len(4)).await;
    let (h3, client_flag) = connect_h3(addr, client_tls).await;
    let result = timeout(
      Duration::from_secs(5),
      h3.request(h3_head("POST", "/echo"), &[7; 16]),
    )
    .await
    .expect("body-limit timeout");
    assert!(result.is_err(), "an oversized body must fail the request");

    client_flag.set();
    flag.set();
    let _ = timeout(Duration::from_secs(5), server_task).await;
  });
}

#[test]
fn h3_read_timeout_leaves_an_idle_connection_open() {
  let runtime = Runtime::new().expect("runtime");
  runtime.block_on(async {
    let (addr, flag, server_task, client_tls) =
      start_echo(SrvCfg::new().with_read_timeout(Some(Duration::from_millis(300)))).await;
    let (h3, client_flag) = connect_h3(addr, client_tls).await;
    // The handshake and both SETTINGS are done; no request stream is opened.
    // `read_timeout` must not turn into a connection idle timeout.
    sleep(Duration::from_millis(900)).await;
    assert!(
      h3.conn().close_reason().is_none(),
      "an established idle connection must outlive the read timeout"
    );

    client_flag.set();
    flag.set();
    let _ = timeout(Duration::from_secs(5), server_task).await;
  });
}

#[test]
fn h3_read_timeout_closes_a_stalled_request_head() {
  let runtime = Runtime::new().expect("runtime");
  runtime.block_on(async {
    let (addr, flag, server_task, client_tls) =
      start_echo(SrvCfg::new().with_read_timeout(Some(Duration::from_millis(50)))).await;
    let (h3, client_flag) = connect_h3(addr, client_tls).await;
    let stream = h3.conn().open_bidi().await.expect("open bidi");
    // One byte of the frame type opens the stream and then stalls.
    stream.send(&[1]).await.expect("partial frame");
    for _ in 0..200 {
      if h3.conn().close_reason().is_some() {
        break;
      }
      sleep(Duration::from_millis(10)).await;
    }
    assert!(
      h3.conn().close_reason().is_some(),
      "a stalled request head must hit the read timeout"
    );

    client_flag.set();
    flag.set();
    let _ = timeout(Duration::from_secs(5), server_task).await;
  });
}

#[test]
fn h3_settings_timeout_closes_a_silent_peer() {
  let runtime = Runtime::new().expect("runtime");
  runtime.block_on(async {
    let (addr, flag, server_task, client_tls) =
      start_echo(SrvCfg::new().with_read_timeout(Some(Duration::from_millis(50)))).await;
    // A raw QUIC client opens a request stream but never the HTTP/3 control
    // stream, so the server can only leave `wait_peer_ready` by timing out.
    let client = Rc::new(
      Endpoint::client(
        UdpSock::bind(current_net_core(), "127.0.0.1:0").expect("client socket"),
        ClientCfg {
          cfg: EndpointCfg::default(),
          tls: client_tls,
        },
      )
      .expect("client endpoint"),
    );
    let client_flag = ShutdownFlag::new();
    spawn_local({
      let client = Rc::clone(&client);
      let flag = client_flag.clone();
      async move {
        let _ = client.run(&flag).await;
      }
    })
    .detach();
    let conn = timeout(Duration::from_secs(10), client.connect(addr, SERVER_NAME))
      .await
      .expect("handshake timeout")
      .expect("handshake");

    let stream = conn.open_bidi().await.expect("open bidi");
    let (send, _recv) = stream.split();
    let mut out = Vec::new();
    put_frame(
      &mut out,
      HEADERS,
      &field_section(&[
        (b":method", b"GET"),
        (b":scheme", b"https"),
        (b":path", b"/echo"),
        (b":authority", SERVER_NAME.as_bytes()),
      ]),
    );
    send.send(&out).await.expect("request frames");
    send.finish().expect("finish");

    timeout(Duration::from_secs(5), async {
      while conn.close_reason().is_none() {
        sleep(Duration::from_millis(10)).await;
      }
    })
    .await
    .expect("the server must close a peer that never sends SETTINGS");

    client_flag.set();
    flag.set();
    let _ = timeout(Duration::from_secs(5), server_task).await;
  });
}

#[test]
fn head_timeout_bounds_a_dripped_request_head() {
  let runtime = Runtime::new().expect("runtime");
  runtime.block_on(async {
    let (addr, flag, server_task, client_tls) = start_echo(
      SrvCfg::new()
        .with_head_timeout(Duration::from_millis(100))
        .with_read_timeout(Some(Duration::from_secs(2))),
    )
    .await;
    let (h3, client_flag) = connect_h3(addr, client_tls).await;
    let stream = h3.conn().open_bidi().await.expect("open bidi");
    let (send, _recv) = stream.split();
    let mut request = Vec::new();
    put_frame(
      &mut request,
      HEADERS,
      &field_section(&[
        (b":method", b"GET"),
        (b":scheme", b"https"),
        (b":path", b"/echo"),
        (b":authority", SERVER_NAME.as_bytes()),
      ]),
    );
    // Every byte arrives well inside the two-second per-read timeout, so only
    // the 100 ms total budget can stop the peer from stretching the head.
    let start = Instant::now();
    for byte in &request {
      if send.send(&[*byte]).await.is_err() || h3.conn().close_reason().is_some() {
        break;
      }
      sleep(Duration::from_millis(30)).await;
    }
    timeout(Duration::from_secs(5), async {
      while h3.conn().close_reason().is_none() {
        sleep(Duration::from_millis(10)).await;
      }
    })
    .await
    .expect("the head budget must close a dripped request head");
    assert!(
      start.elapsed() < Duration::from_secs(1),
      "the budget must fire well before the per-read timeout: {:?}",
      start.elapsed()
    );

    client_flag.set();
    flag.set();
    let _ = timeout(Duration::from_secs(5), server_task).await;
  });
}

#[test]
fn head_timeout_bounds_a_qpack_blocked_head() {
  let runtime = Runtime::new().expect("runtime");
  runtime.block_on(async {
    let (addr, flag, server_task, client_tls) = start_echo(
      SrvCfg::new()
        .with_head_timeout(Duration::from_millis(100))
        .with_read_timeout(Some(Duration::from_secs(2))),
    )
    .await;
    let (h3, client_flag) = connect_h3(addr, client_tls).await;
    // Required Insert Count 2 without a matching encoder-stream insert keeps
    // the decoder blocked inside the head budget.
    let stream = h3.conn().open_bidi().await.expect("open bidi");
    let (send, _recv) = stream.split();
    let mut block = Vec::new();
    put_qpack_int(&mut block, 2, 8, 0x00);
    put_qpack_int(&mut block, 0, 7, 0x00);
    let mut request = Vec::new();
    put_frame(&mut request, HEADERS, &block);
    let start = Instant::now();
    send.send(&request).await.expect("blocked head");
    timeout(Duration::from_secs(5), async {
      while h3.conn().close_reason().is_none() {
        sleep(Duration::from_millis(10)).await;
      }
    })
    .await
    .expect("the head budget must close a QPACK-blocked head");
    assert!(
      start.elapsed() < Duration::from_secs(1),
      "the budget must fire well before the per-read timeout: {:?}",
      start.elapsed()
    );

    client_flag.set();
    flag.set();
    let _ = timeout(Duration::from_secs(5), server_task).await;
  });
}

#[test]
fn head_timeout_does_not_bound_a_dripped_request_body() {
  let runtime = Runtime::new().expect("runtime");
  runtime.block_on(async {
    let app = Router::new().post("/echo", |ctx: hio_srv::Ctx<()>| async move {
      Response::from_vec(StatusCode::OK, ctx.body().to_vec())
    });
    let (addr, flag, server_task, client_tls) = start_app(
      app,
      SrvCfg::new()
        .with_head_timeout(Duration::from_millis(60))
        .with_read_timeout(Some(Duration::from_secs(2))),
    )
    .await;
    let (h3, client_flag) = connect_h3(addr, client_tls).await;
    let stream = h3.conn().open_bidi().await.expect("open bidi");
    let (send, recv) = stream.split();
    let mut request = Vec::new();
    put_frame(
      &mut request,
      HEADERS,
      &field_section(&[
        (b":method", b"POST"),
        (b":scheme", b"https"),
        (b":path", b"/echo"),
        (b":authority", SERVER_NAME.as_bytes()),
        (b"content-length", b"5"),
      ]),
    );
    send.send(&request).await.expect("request head");
    let mut data = Vec::new();
    put_frame(&mut data, DATA, b"hello");
    // Seven body bytes at 20 ms each spend 140 ms, past the 60 ms head budget.
    for byte in &data {
      sleep(Duration::from_millis(20)).await;
      send.send(&[*byte]).await.expect("body byte");
    }
    send.finish().expect("finish");

    let mut resp = Vec::new();
    let mut buf = [0_u8; 256];
    timeout(Duration::from_secs(2), async {
      loop {
        let cnt = recv.recv(&mut buf).await.expect("response bytes");
        if cnt == 0 {
          break;
        }
        resp.extend_from_slice(&buf[..cnt]);
      }
    })
    .await
    .expect("the head budget must not bound a slow body");

    let mut pos = 0;
    assert_eq!(read_varint(&resp, &mut pos), HEADERS);
    pos += read_varint(&resp, &mut pos) as usize;
    assert_eq!(read_varint(&resp, &mut pos), DATA);
    let len = read_varint(&resp, &mut pos) as usize;
    assert_eq!(&resp[pos..pos + len], b"hello");
    assert!(h3.conn().close_reason().is_none());

    client_flag.set();
    flag.set();
    let _ = timeout(Duration::from_secs(5), server_task).await;
  });
}

#[test]
fn h3_drain_waits_for_both_quic_windows() {
  let runtime = Runtime::new().expect("runtime");
  runtime.block_on(async {
    let drain = Duration::from_millis(100);
    let (addr, flag, server_task, client_tls) =
      start_echo(SrvCfg::new().with_drain_timeout(drain)).await;
    let (h3, client_flag) = connect_h3(addr, client_tls).await;
    let resp = h3
      .request(h3_head("GET", "/echo"), b"")
      .await
      .expect("echo response");
    assert_eq!(resp.status, 200);

    let start = Instant::now();
    flag.set();
    let done = timeout(Duration::from_secs(5), server_task).await;
    assert!(done.is_ok(), "serve_h3 must finish its drain");
    let elapsed = start.elapsed();
    assert!(
      elapsed >= drain * 2,
      "the endpoint needs a close window after the drain window: {elapsed:?}"
    );
    assert!(
      elapsed < Duration::from_millis(700),
      "serve_h3 must not wait for the old one-window grace: {elapsed:?}"
    );
    for _ in 0..200 {
      if h3.conn().close_reason().is_some() {
        break;
      }
      sleep(Duration::from_millis(10)).await;
    }
    assert!(
      h3.conn().close_reason().is_some(),
      "the client must observe the QUIC close before serve_h3 returns"
    );
    client_flag.set();
  });
}

#[test]
fn informational_status_becomes_internal_error() {
  let runtime = Runtime::new().expect("runtime");
  runtime.block_on(async {
    let app = Router::new()
      .get("/early", || async {
        Response::new(StatusCode::from_u16(103))
      })
      .get("/ok", || async { Response::ok("ok") });
    let (addr, flag, server_task, client_tls) = start_app(app, SrvCfg::new()).await;
    let (h3, client_flag) = connect_h3(addr, client_tls).await;

    let early = h3
      .request(h3_head("GET", "/early"), b"")
      .await
      .expect("early response");
    assert_eq!(early.status, 500, "1xx must not reach the wire as final");
    assert!(early.body.is_empty());

    let ok = h3
      .request(h3_head("GET", "/ok"), b"")
      .await
      .expect("ok response");
    assert_eq!(ok.status, 200);
    assert_eq!(ok.body, b"ok");

    client_flag.set();
    flag.set();
    let _ = timeout(Duration::from_secs(5), server_task).await;
  });
}

/// Reads the process signal mask installed by `signal(SIG...)` handlers.
#[cfg(target_os = "linux")]
fn caught_signal_mask() -> u64 {
  use std::fs;
  let status = fs::read_to_string("/proc/self/status").expect("process status");
  let raw = status
    .lines()
    .find_map(|line| line.strip_prefix("SigCgt:"))
    .expect("SigCgt line")
    .trim();
  u64::from_str_radix(raw, 16).expect("hex signal mask")
}

#[test]
#[cfg(target_os = "linux")]
fn serve_h3_without_flag_does_not_arm_signals() {
  // nextest runs every case in its own process, so no sibling test has armed a
  // signal handler before this point.
  let runtime = Runtime::new().expect("runtime");
  runtime.block_on(async {
    let server = Server::on(current_net_core(), "127.0.0.1:0").expect("bind");
    let addr = server.local_addr().expect("local address");
    let (_, server_tls) = tls_pair();
    let h3 = H3Cfg::new(
      addr,
      ServerCfg {
        cfg: EndpointCfg::default().with_identity(DcidRoute::new(0, 0)),
        tls: server_tls,
      },
    );
    let task = spawn_local(async move {
      let _ = server
        .serve_h3(Router::new().get("/", || async { Response::ok("ok") }), h3)
        .await;
    });
    // Let `serve_h3` reach the TCP accept loop before inspecting the mask.
    sleep(Duration::from_millis(100)).await;
    let mask = caught_signal_mask();
    assert_eq!(mask & (1 << (1 - 1)), 0, "SIGINT must stay unhandled");
    assert_eq!(mask & (1 << (14 - 1)), 0, "SIGTERM must stay unhandled");
    task.abort();
  });
}
