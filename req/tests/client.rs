//! End-to-end behaviour of the request client over the deterministic mock.
//!
//! Every server runs in-process on the mock driver: one accept loop per
//! listener and one task per connection. The tests cover HTTP/1.1 methods,
//! chunked streaming, keep-alive reuse, redirects, zero-copy file upload,
//! h2c prior knowledge, JSON, the middleware pipeline and the thread-local
//! default client.

use std::{
  cell::Cell,
  future::pending,
  io::ErrorKind,
  net::{IpAddr, Ipv4Addr, SocketAddr},
  rc::Rc,
  str::from_utf8,
  time::Duration,
};

#[cfg(feature = "tls")]
use hio_buf::{BufPool, SizeClass};
use hio_buf::{LocalBuf, LocalBufMut, ReadRentExt, WriteRentExt};
use hio_dns::{DnsCfg, DnsError, Resolver};
use hio_exec::{Executor, spawn_local};
use hio_fs::{File, OpenOpt, create_dir_all};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_req::{
  AlpnPolicy, Client, ClientBuilder, HpackDecoder, HpackEncoder, Method, PREFACE, ReqError,
  Request, Response, StatusCode, clear_default_client, delete, get, install_default_client,
  mid::{Middleware, Next, RetryCfg, bearer_auth_mid, header_mid, pipe, retry_mid, timeout_mid},
  post, put, request,
};
use hio_tcp::TcpListener;
use hio_trait::{AsyncReadRent, AsyncWriteRent, Clock, DriverCfg, IoError, IoResult};
use ihash::{HashMap, HashMapExt};
#[cfg(feature = "json")]
use serde::{Deserialize, Serialize};

/// Largest slice one server read offers.
const READ_CHUNK: usize = 4096;

/// Buffer classes consulted by the leak checks.
#[cfg(feature = "tls")]
const CLASS_LI: [SizeClass; 5] = [
  SizeClass::K1,
  SizeClass::K2,
  SizeClass::K4,
  SizeClass::K16,
  SizeClass::K64,
];

/// Sums the live blocks of every buffer class.
#[cfg(feature = "tls")]
fn live_block_cnt(pool: &BufPool) -> usize {
  CLASS_LI
    .iter()
    .map(|class| pool.live_block_cnt(*class))
    .sum()
}

/// Payload length of the file upload test.
#[cfg(miri)]
const FILE_LEN: usize = 1024;
/// Payload length of the file upload test.
#[cfg(not(miri))]
const FILE_LEN: usize = 96 * 1024;

/// Request count of the concurrent HTTP/2 test.
#[cfg(miri)]
const H2_STREAM_CNT: usize = 4;
/// Request count of the concurrent HTTP/2 test.
#[cfg(not(miri))]
const H2_STREAM_CNT: usize = 24;

/// Builds one client over the mock driver and the mock clock.
fn build_client(driver: &Rc<MockDriver>) -> Rc<Client<MockDriver, MockDriver>> {
  let client = ClientBuilder::new(Rc::clone(driver))
    .with_clock(Rc::clone(driver))
    .with_max_redirect(5)
    .build()
    .expect("client");
  Rc::new(client)
}

/// Builds one client with an explicit resolver for `localhost`.
fn build_localhost_client(
  driver: &Rc<MockDriver>,
  core: &NetCore<MockDriver>,
) -> Rc<Client<MockDriver, MockDriver>> {
  let mut map = HashMap::new();
  map.insert(
    "localhost".to_owned(),
    vec![IpAddr::V4(Ipv4Addr::LOCALHOST)],
  );
  let resolver = Resolver::new(core.clone(), DnsCfg::new().with_host_map(map));
  Rc::new(
    ClientBuilder::new(Rc::clone(driver))
      .with_clock(Rc::clone(driver))
      .with_resolver(resolver)
      .with_max_redirect(5)
      .build()
      .expect("client"),
  )
}

/// Returns the offset just past the first occurrence of `needle`.
fn find_slice(raw: &[u8], needle: &[u8]) -> Option<usize> {
  raw.windows(needle.len()).position(|win| win == needle)
}

/// Reads more bytes into `buf`, returning `false` on a clean end of input.
async fn fill<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> bool {
  let chunk = LocalBufMut::with_cap(READ_CHUNK);
  let (res, chunk) = stream.read(chunk).await;
  match res {
    Ok(0) => false,
    Ok(cnt) => {
      buf.extend_from_slice(&chunk.as_slice()[..cnt]);
      true
    }
    Err(_) => false,
  }
}

/// Reads one request head and returns its length.
async fn read_head<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> IoResult<usize> {
  loop {
    if let Some(pos) = find_slice(buf, b"\r\n\r\n") {
      return Ok(pos + 4);
    }
    if !fill(stream, buf).await {
      return Err(IoError::from(ErrorKind::UnexpectedEof));
    }
  }
}

/// Parses the `content-length` field of one head.
fn content_len(head: &[u8]) -> usize {
  for line in head.split(|&byte| byte == b'\n') {
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    let Some(colon) = line.iter().position(|&byte| byte == b':') else {
      continue;
    };
    if line[..colon].eq_ignore_ascii_case(b"content-length")
      && let Ok(text) = from_utf8(&line[colon + 1..])
    {
      return text.trim().parse().unwrap_or(0);
    }
  }
  0
}

/// Builds one HTTP/1.1 response.
fn response(status: &str, body: &[u8]) -> Vec<u8> {
  let mut out = format!(
    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nContent-Type: text/plain\r\nX-Test: yes\r\n\r\n",
    body.len()
  )
  .into_bytes();
  out.extend_from_slice(body);
  out
}

/// Test router shared by every HTTP/1.1 server.
fn route(head: &[u8], body: &[u8]) -> Vec<u8> {
  let text = from_utf8(head).unwrap_or_default();
  let line = text.lines().next().unwrap_or_default();
  let mut part = line.split(' ');
  let method = part.next().unwrap_or_default();
  let path = part.next().unwrap_or("/");
  match (method, path) {
    ("GET", "/redir") => {
      b"HTTP/1.1 302 Found\r\nLocation: /final\r\nContent-Length: 0\r\n\r\n".to_vec()
    }
    ("GET", "/final") => response("200 OK", b"final"),
    ("GET", "/chunked") => {
      b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n"
        .to_vec()
    }
    ("HEAD", _) => b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n".to_vec(),
    ("GET", "/mirror") => response("200 OK", head),
    ("GET", _) => response("200 OK", b"ok"),
    _ => response("200 OK", body),
  }
}

/// Serves HTTP/1.1 keep-alive requests until the peer closes.
async fn serve_h1<S: AsyncReadRent + AsyncWriteRent>(mut stream: S) {
  let mut buf = Vec::new();
  loop {
    let Ok(head_end) = read_head(&mut stream, &mut buf).await else {
      return;
    };
    let head = buf[..head_end].to_vec();
    let len = content_len(&head);
    while buf.len() < head_end + len {
      if !fill(&mut stream, &mut buf).await {
        return;
      }
    }
    let body = buf[head_end..head_end + len].to_vec();
    buf.drain(..head_end + len);
    let out = route(&head, &body);
    if stream
      .write_all(LocalBuf::copy_from_slice(&out))
      .await
      .0
      .is_err()
    {
      return;
    }
    let _ = stream.flush().await;
  }
}

/// Accept loop of one HTTP/1.1 listener.
async fn accept_h1(listener: TcpListener<MockDriver>) {
  loop {
    let Ok((stream, _peer)) = listener.accept().await else {
      return;
    };
    drop(spawn_local(serve_h1(stream)));
  }
}

/// Binds a listener and spawns its accept loop.
async fn listen_h1(core: &NetCore<MockDriver>) -> SocketAddr {
  let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind");
  let addr = listener.local_addr().expect("listener address");
  drop(spawn_local(accept_h1(listener)));
  addr
}

// ---------------------------------------------------------------------------
// HTTP/1.1
// ---------------------------------------------------------------------------

#[test]
fn h1_method_header_and_chunked_body() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let addr = listen_h1(&core).await;
    let client = build_client(&driver);
    let base = format!("http://127.0.0.1:{}/", addr.port());

    let resp = client.get(format!("{base}ok")).send().await.expect("get");
    assert_eq!(resp.status(), StatusCode(200));
    assert_eq!(resp.header("x-test"), Some("yes"));
    assert!(
      resp
        .header_li()
        .iter()
        .any(|field| field.name.eq_ignore_ascii_case("content-type"))
    );
    assert_eq!(resp.into_buf().await.expect("get body").as_slice(), b"ok");

    let resp = client
      .post(format!("{base}echo"))
      .body_buf(b"hello".as_slice())
      .send()
      .await
      .expect("post");
    assert_eq!(
      resp.into_buf().await.expect("post body").as_slice(),
      b"hello"
    );

    let resp = client
      .put(format!("{base}echo"))
      .body_local(LocalBuf::copy_from_slice(b"put-data"))
      .send()
      .await
      .expect("put");
    assert_eq!(
      resp.into_buf().await.expect("put body").as_slice(),
      b"put-data"
    );

    let resp = client
      .delete(format!("{base}gone"))
      .send()
      .await
      .expect("delete");
    assert_eq!(resp.status(), StatusCode(200));
    let _ = resp.into_buf().await.expect("delete body");

    let resp = client
      .head(format!("{base}head"))
      .send()
      .await
      .expect("head");
    assert_eq!(resp.status(), StatusCode(200));
    assert_eq!(resp.header("content-length"), Some("5"));
    assert!(resp.into_buf().await.expect("head body").is_empty());

    let mut resp = client
      .get(format!("{base}chunked"))
      .send()
      .await
      .expect("chunked");
    let first = resp.chunk_managed().await.expect("chunk one");
    assert_eq!(first.expect("chunk one data").as_slice(), b"hello");
    let second = resp.chunk_managed().await.expect("chunk two");
    assert_eq!(second.expect("chunk two data").as_slice(), b" world");
    assert!(resp.chunk_managed().await.expect("chunk end").is_none());
    // The lease returns to the pool when the response value itself is dropped.
    drop(resp);

    // The keep-alive server left at least one idle connection in the pool.
    assert!(client.idle_conn_cnt() >= 1);
    assert_eq!(client.buf_live_block_cnt(), 0);
  });
}

#[test]
fn h1_request_close_is_not_returned_to_the_pool() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let addr = listen_h1(&core).await;
    let client = build_client(&driver);
    let base = format!("http://127.0.0.1:{}/", addr.port());

    let resp = client
      .get(format!("{base}ok"))
      .header("connection", "close")
      .send()
      .await
      .expect("close request");
    assert_eq!(resp.status(), StatusCode(200));
    assert_eq!(resp.into_buf().await.expect("body").as_slice(), b"ok");
    // The server closes after this message, so parking the lease would hand a
    // dead socket to the next request.
    assert_eq!(client.idle_conn_cnt(), 0);

    // An ordinary request still reuses the pool.
    let resp = client.get(format!("{base}ok")).send().await.expect("get");
    assert_eq!(resp.into_buf().await.expect("body").as_slice(), b"ok");
    assert!(client.idle_conn_cnt() >= 1);
  });
}

#[test]
fn h1_follows_redirect_and_honours_the_hop_limit() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let addr = listen_h1(&core).await;
    let client = build_client(&driver);
    let url = format!("http://127.0.0.1:{}/redir", addr.port());
    let resp = client.get(url.clone()).send().await.expect("redirect");
    assert_eq!(resp.status(), StatusCode(200));
    assert_eq!(
      resp.into_buf().await.expect("redirect body").as_slice(),
      b"final"
    );

    let strict = ClientBuilder::new(Rc::clone(&driver))
      .with_clock(Rc::clone(&driver))
      .with_max_redirect(0)
      .build()
      .expect("strict client");
    let resp = strict.get(url).send().await.expect("unfollowed redirect");
    assert_eq!(resp.status(), StatusCode(302));
    assert!(resp.header("location").is_some());
    let _ = resp.into_buf().await.expect("redirect body");
  });
}

#[test]
fn h1_file_body_uses_the_zero_copy_path() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let addr = listen_h1(&core).await;
    let client = build_client(&driver);
    let path = "/w/upload.bin";
    create_dir_all(&*driver, "/w")
      .await
      .expect("create mock root");
    let payload: Vec<u8> = (0..FILE_LEN).map(|idx| (idx % 251) as u8).collect();
    let file = OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .open(path)
      .await
      .expect("open upload file");
    let (res, _) = file
      .write_all_at(LocalBuf::copy_from_slice(&payload), 0)
      .await;
    res.expect("write upload file");
    let file = File::open(Rc::clone(&driver), path)
      .await
      .expect("reopen upload file");

    let url = format!("http://127.0.0.1:{}/echo", addr.port());
    let resp = client
      .post(url)
      .body_file(file, 0, FILE_LEN as u64)
      .send()
      .await
      .expect("file upload");
    let body = resp.into_buf().await.expect("file echo");
    assert_eq!(body.as_slice(), payload.as_slice());
    assert_eq!(client.buf_live_block_cnt(), 0);
  });
}

// ---------------------------------------------------------------------------
// JSON
// ---------------------------------------------------------------------------

#[cfg(feature = "json")]
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Payload {
  /// Payload identifier.
  id: u64,
  /// Payload label.
  label: String,
}

#[cfg(feature = "json")]
#[test]
fn json_round_trips_through_sonic_rs() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let addr = listen_h1(&core).await;
    let client = build_client(&driver);
    let url = format!("http://127.0.0.1:{}/echo", addr.port());
    let want = Payload {
      id: 7,
      label: "七".to_owned(),
    };
    let resp = client
      .post(url)
      .json_body(&want)
      .expect("encode json")
      .send()
      .await
      .expect("json request");
    let got: Payload = resp.json().await.expect("decode json");
    assert_eq!(got, want);
  });
}

// ---------------------------------------------------------------------------
// HTTP/2 prior knowledge
// ---------------------------------------------------------------------------

/// Frame type constants used by the test peer.
const FRAME_DATA: u8 = 0x0;
const FRAME_HEADER: u8 = 0x1;
const FRAME_SETTING: u8 = 0x4;
const FRAME_PING: u8 = 0x6;
const FRAME_CONTINUATION: u8 = 0x9;
const FLAG_END_STREAM: u8 = 0x1;
const FLAG_ACK: u8 = 0x1;
const FLAG_END_HEADER: u8 = 0x4;

/// Reads exactly `len` bytes from one stream.
async fn read_raw<S: AsyncReadRent>(stream: &mut S, len: usize) -> Vec<u8> {
  let buf = LocalBufMut::with_cap(len);
  let (res, buf) = stream.read_exact(buf).await;
  res.expect("peer read");
  buf.as_slice()[..len].to_vec()
}

/// Writes one buffer in full.
async fn write_raw<S: AsyncWriteRent>(stream: &mut S, data: &[u8]) {
  let (res, _) = stream.write_all(LocalBuf::copy_from_slice(data)).await;
  res.expect("peer write");
}

/// Reads one HTTP/2 frame.
async fn read_frame<S: AsyncReadRent>(stream: &mut S) -> (u8, u8, u32, Vec<u8>) {
  let head = read_raw(stream, 9).await;
  let len = (usize::from(head[0]) << 16) | (usize::from(head[1]) << 8) | usize::from(head[2]);
  let kind = head[3];
  let flag = head[4];
  let id = u32::from_be_bytes([head[5], head[6], head[7], head[8]]) & 0x7fff_ffff;
  let payload = read_raw(stream, len).await;
  (kind, flag, id, payload)
}

/// Sends one HTTP/2 frame.
async fn write_frame<S: AsyncWriteRent>(
  stream: &mut S,
  kind: u8,
  flag: u8,
  id: u32,
  payload: &[u8],
) {
  let mut dst = LocalBufMut::with_cap(9 + payload.len());
  let len = payload.len();
  dst.put_u8((len >> 16) as u8);
  dst.put_u8((len >> 8) as u8);
  dst.put_u8(len as u8);
  dst.put_u8(kind);
  dst.put_u8(flag);
  dst.put_slice(&(id & 0x7fff_ffff).to_be_bytes());
  dst.put_slice(payload);
  write_raw(stream, dst.as_slice()).await;
}

/// Minimal HTTP/2 server: answers every request head with a small body.
async fn serve_h2<S: AsyncReadRent + AsyncWriteRent>(mut stream: S) {
  let got = read_raw(&mut stream, PREFACE.len()).await;
  assert_eq!(got.as_slice(), PREFACE);
  let mut decoder = HpackDecoder::new();
  let mut encoder = HpackEncoder::new();
  loop {
    let Ok((kind, flag, id, payload)) = read_ok(&mut stream).await else {
      return;
    };
    match kind {
      FRAME_SETTING => {
        if flag & FLAG_ACK == 0 {
          write_frame(&mut stream, FRAME_SETTING, FLAG_ACK, 0, &[]).await;
        }
      }
      FRAME_PING => {
        if flag & FLAG_ACK == 0 {
          write_frame(&mut stream, FRAME_PING, FLAG_ACK, 0, &payload).await;
        }
      }
      FRAME_HEADER => {
        let mut block = payload;
        let mut end_head = flag & FLAG_END_HEADER != 0;
        while !end_head {
          let (next_kind, next_flag, next_id, next) = read_frame(&mut stream).await;
          assert_eq!(next_kind, FRAME_CONTINUATION);
          assert_eq!(next_id, id);
          block.extend_from_slice(&next);
          end_head = next_flag & FLAG_END_HEADER != 0;
        }
        let field_li = decoder
          .decode(&block, 1 << 20)
          .expect("decode request head");
        let path = field_li
          .iter()
          .find(|field| field.name.as_slice() == b":path")
          .map_or("/", |field| from_utf8(field.val.as_slice()).unwrap_or("/"));
        // `/te` echoes the `te` field so a test can see what reached the wire.
        let body = if path == "/te" {
          let te = field_li
            .iter()
            .find(|field| field.name.as_slice() == b"te")
            .map_or("none".to_owned(), |field| {
              from_utf8(field.val.as_slice()).unwrap_or("bad").to_owned()
            });
          let conn = field_li
            .iter()
            .any(|field| field.name.as_slice() == b"connection");
          format!("te={te};connection={conn}")
        } else {
          format!("h2:{path}")
        };
        let mut resp = LocalBufMut::new();
        encoder.encode_header(&mut resp, ":status", "200");
        encoder.encode_header(&mut resp, "content-type", "text/plain");
        let flag = if body.is_empty() {
          FLAG_END_HEADER | FLAG_END_STREAM
        } else {
          FLAG_END_HEADER
        };
        write_frame(&mut stream, FRAME_HEADER, flag, id, resp.as_slice()).await;
        if !body.is_empty() {
          write_frame(
            &mut stream,
            FRAME_DATA,
            FLAG_END_STREAM,
            id,
            body.as_bytes(),
          )
          .await;
        }
      }
      _ => {}
    }
  }
}

/// Reads one frame, reporting a clean end of input as an error.
async fn read_ok<S: AsyncReadRent>(stream: &mut S) -> IoResult<(u8, u8, u32, Vec<u8>)> {
  let head = LocalBufMut::with_cap(9);
  let (res, head) = stream.read_exact(head).await;
  res?;
  let raw = head.as_slice();
  let len = (usize::from(raw[0]) << 16) | (usize::from(raw[1]) << 8) | usize::from(raw[2]);
  let kind = raw[3];
  let flag = raw[4];
  let id = u32::from_be_bytes([raw[5], raw[6], raw[7], raw[8]]) & 0x7fff_ffff;
  let payload = read_raw(stream, len).await;
  Ok((kind, flag, id, payload))
}

/// Accept loop of the HTTP/2 test peer.
async fn accept_h2(listener: TcpListener<MockDriver>) {
  loop {
    let Ok((stream, _peer)) = listener.accept().await else {
      return;
    };
    drop(spawn_local(serve_h2(stream)));
  }
}

#[test]
fn h2_prior_knowledge_multiplexes_concurrent_request() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind h2");
    let addr = listener.local_addr().expect("h2 address");
    drop(spawn_local(accept_h2(listener)));
    let client = Rc::new(
      ClientBuilder::new(Rc::clone(&driver))
        .with_clock(Rc::clone(&driver))
        .with_alpn(AlpnPolicy::H2PriorKnowledge)
        .build()
        .expect("h2 client"),
    );
    let base = format!("http://127.0.0.1:{}/", addr.port());
    let warm = client
      .get(format!("{base}warm"))
      .send()
      .await
      .expect("warm h2 request")
      .into_buf()
      .await
      .expect("warm body");
    assert_eq!(warm.as_slice(), b"h2:/warm");
    assert_eq!(client.h2_conn_cnt(), 1);

    let mut join_li = Vec::with_capacity(H2_STREAM_CNT);
    for idx in 0..H2_STREAM_CNT {
      let task_client = Rc::clone(&client);
      let url = format!("{base}s{idx}");
      join_li.push(spawn_local(async move {
        let body = task_client.get(url).send().await?.into_buf().await?;
        Ok::<LocalBuf, ReqError>(body)
      }));
    }
    for (idx, join) in join_li.into_iter().enumerate() {
      let body = join.await.expect("request task").expect("request");
      assert_eq!(body.as_slice(), format!("h2:/s{idx}").as_bytes());
    }
    assert_eq!(client.h2_conn_cnt(), 1);
    // The live connection keeps one read window leased while it waits for the
    // next frame header, so the pool holds at most that single block.
    assert!(client.buf_live_block_cnt() <= 1);
  });
}

/// Frame type of a flow-control update, used by the routing peer.
const FRAME_WINDOW_UPDATE: u8 = 0x8;

/// Largest frame the routing peer sends, matching the client default.
const PEER_FRAME_SIZE: usize = 16_384;

/// Upload length of the HTTP/2 file test, below the initial stream window so an
/// echo fits on the way back without peer-side flow control.
#[cfg(miri)]
const H2_UPLOAD_LEN: usize = 8 * 1024;
/// Upload length of the HTTP/2 file test.
#[cfg(not(miri))]
const H2_UPLOAD_LEN: usize = 32 * 1024;

/// Writes one HTTP/2 response head and body.
async fn h2_respond<S: AsyncWriteRent>(
  stream: &mut S,
  encoder: &mut HpackEncoder,
  id: u32,
  path: &str,
  body: &[u8],
  frag: &Cell<bool>,
) {
  // A fragment-only `Location` would send the client back to the same target,
  // so the second visit answers instead of redirecting again.
  let (status, location) = match path.split('?').next().unwrap_or(path) {
    "/redir" => ("302", Some("/final")),
    "/loop" => ("302", Some("/loop")),
    "/frag" if !frag.replace(true) => ("302", Some("#frag")),
    _ => ("200", None),
  };
  let mut head = LocalBufMut::new();
  encoder.encode_header(&mut head, ":status", status);
  if let Some(location) = location {
    encoder.encode_header(&mut head, "location", location);
  }
  encoder.encode_header(&mut head, "content-type", "text/plain");
  let body: Vec<u8> = if status == "200" {
    match path.split('?').next().unwrap_or(path) {
      "/frag" => format!("GET {path}").into_bytes(),
      _ => body.to_vec(),
    }
  } else {
    Vec::new()
  };
  let flag = if body.is_empty() {
    FLAG_END_HEADER | FLAG_END_STREAM
  } else {
    FLAG_END_HEADER
  };
  write_frame(stream, FRAME_HEADER, flag, id, head.as_slice()).await;
  let mut off = 0usize;
  while off < body.len() {
    let take = PEER_FRAME_SIZE.min(body.len() - off);
    let last = off + take == body.len();
    let flag = if last { FLAG_END_STREAM } else { 0 };
    write_frame(stream, FRAME_DATA, flag, id, &body[off..off + take]).await;
    off += take;
  }
}

/// HTTP/2 peer that routes redirects and echoes a request body.
///
/// Connection and stream credit is returned as data arrives, so an upload that
/// crosses the initial window keeps flowing.
async fn serve_h2_route<S: AsyncReadRent + AsyncWriteRent>(mut stream: S, frag: Rc<Cell<bool>>) {
  let got = read_raw(&mut stream, PREFACE.len()).await;
  assert_eq!(got.as_slice(), PREFACE);
  let mut decoder = HpackDecoder::new();
  let mut encoder = HpackEncoder::new();
  let (kind, flag, ..) = read_ok(&mut stream).await.expect("client settings");
  assert_eq!(kind, FRAME_SETTING);
  assert_eq!(flag & FLAG_ACK, 0);
  write_frame(&mut stream, FRAME_SETTING, 0, 0, &[]).await;
  write_frame(&mut stream, FRAME_SETTING, FLAG_ACK, 0, &[]).await;
  let mut pending: HashMap<u32, (String, Vec<u8>)> = HashMap::new();
  loop {
    let Ok((kind, flag, id, payload)) = read_ok(&mut stream).await else {
      return;
    };
    match kind {
      FRAME_SETTING => {
        if flag & FLAG_ACK == 0 {
          write_frame(&mut stream, FRAME_SETTING, FLAG_ACK, 0, &[]).await;
        }
      }
      FRAME_PING => {
        if flag & FLAG_ACK == 0 {
          write_frame(&mut stream, FRAME_PING, FLAG_ACK, 0, &payload).await;
        }
      }
      FRAME_HEADER => {
        let mut block = payload;
        let mut end_head = flag & FLAG_END_HEADER != 0;
        while !end_head {
          let (next_kind, next_flag, next_id, next) =
            read_ok(&mut stream).await.expect("continuation");
          assert_eq!(next_kind, FRAME_CONTINUATION);
          assert_eq!(next_id, id);
          block.extend_from_slice(&next);
          end_head = next_flag & FLAG_END_HEADER != 0;
        }
        let field_li = decoder
          .decode(&block, 1 << 20)
          .expect("decode request head");
        let path = field_li
          .iter()
          .find(|field| field.name.as_slice() == b":path")
          .map_or("/", |field| from_utf8(field.val.as_slice()).unwrap_or("/"))
          .to_owned();
        if flag & FLAG_END_STREAM != 0 {
          h2_respond(&mut stream, &mut encoder, id, &path, &[], &frag).await;
        } else {
          pending.insert(id, (path, Vec::new()));
        }
      }
      FRAME_DATA => {
        let end = flag & FLAG_END_STREAM != 0;
        let len = payload.len();
        if let Some((_, body)) = pending.get_mut(&id) {
          body.extend_from_slice(&payload);
        }
        if len > 0 {
          write_frame(
            &mut stream,
            FRAME_WINDOW_UPDATE,
            0,
            0,
            &(len as u32).to_be_bytes(),
          )
          .await;
          write_frame(
            &mut stream,
            FRAME_WINDOW_UPDATE,
            0,
            id,
            &(len as u32).to_be_bytes(),
          )
          .await;
        }
        if end {
          let (path, body) = pending.remove(&id).unwrap_or_default();
          h2_respond(&mut stream, &mut encoder, id, &path, &body, &frag).await;
        }
      }
      _ => {}
    }
  }
}

/// Accept loop of the routing HTTP/2 peer.
async fn accept_h2_route(listener: TcpListener<MockDriver>, frag: Rc<Cell<bool>>) {
  loop {
    let Ok((stream, _peer)) = listener.accept().await else {
      return;
    };
    drop(spawn_local(serve_h2_route(stream, Rc::clone(&frag))));
  }
}

/// Builds a prior-knowledge HTTP/2 client over the mock driver.
fn build_h2_client(driver: &Rc<MockDriver>) -> Rc<Client<MockDriver, MockDriver>> {
  Rc::new(
    ClientBuilder::new(Rc::clone(driver))
      .with_clock(Rc::clone(driver))
      .with_alpn(AlpnPolicy::H2PriorKnowledge)
      .with_max_redirect(5)
      .build()
      .expect("h2 client"),
  )
}

#[test]
fn h2_forwards_te_trailers_and_drops_connection_fields() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind h2");
    let addr = listener.local_addr().expect("h2 address");
    drop(spawn_local(accept_h2(listener)));
    let client = build_h2_client(&driver);
    let base = format!("http://127.0.0.1:{}/", addr.port());

    // `te: trailers` is the one transfer coding HTTP/2 forwards.
    let body = client
      .get(format!("{base}te"))
      .header("te", "trailers")
      .header("connection", "close")
      .send()
      .await
      .expect("te request")
      .into_buf()
      .await
      .expect("te body");
    assert_eq!(body.as_slice(), b"te=trailers;connection=false");

    // Any other `te` value is connection-specific and never reaches the wire.
    let body = client
      .get(format!("{base}te"))
      .header("te", "gzip")
      .send()
      .await
      .expect("te gzip request")
      .into_buf()
      .await
      .expect("te gzip body");
    assert_eq!(body.as_slice(), b"te=none;connection=false");
  });
}

#[test]
fn h2_prior_knowledge_uploads_a_file_and_follows_redirect() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind h2");
    let addr = listener.local_addr().expect("h2 address");
    let frag = Rc::new(Cell::new(false));
    drop(spawn_local(accept_h2_route(listener, Rc::clone(&frag))));
    let client = build_h2_client(&driver);
    let base = format!("http://127.0.0.1:{}/", addr.port());

    // A file body is streamed in chunks and echoed back by the peer.
    create_dir_all(&*driver, "/w")
      .await
      .expect("create mock root");
    let path = "/w/h2-upload.bin";
    let payload: Vec<u8> = (0..H2_UPLOAD_LEN).map(|idx| (idx % 251) as u8).collect();
    let file = OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .open(path)
      .await
      .expect("open upload file");
    let (res, _) = file
      .write_all_at(LocalBuf::copy_from_slice(&payload), 0)
      .await;
    res.expect("write upload file");
    let file = File::open(Rc::clone(&driver), path)
      .await
      .expect("reopen upload file");
    let resp = client
      .post(format!("{base}echo"))
      .body_file(file, 0, H2_UPLOAD_LEN as u64)
      .send()
      .await
      .expect("h2 file upload");
    assert_eq!(resp.status(), StatusCode(200));
    let body = resp.into_buf().await.expect("h2 echo");
    assert_eq!(body.as_slice(), payload.as_slice());

    // A path redirect is followed on the same multiplexed connection.
    let resp = client
      .get(format!("{base}redir"))
      .send()
      .await
      .expect("h2 redirect");
    assert_eq!(resp.status(), StatusCode(200));
    let _ = resp.into_buf().await.expect("redirect body");

    // A fragment-only `Location` keeps the current path and query.
    let resp = client
      .get(format!("{base}frag?x=1"))
      .send()
      .await
      .expect("fragment redirect");
    assert_eq!(resp.status(), StatusCode(200));
    let body = resp.into_buf().await.expect("fragment body");
    assert_eq!(body.as_slice(), b"GET /frag?x=1");

    // A chain longer than the configured limit reports the dedicated error.
    let strict = ClientBuilder::new(Rc::clone(&driver))
      .with_clock(Rc::clone(&driver))
      .with_alpn(AlpnPolicy::H2PriorKnowledge)
      .with_max_redirect(2)
      .build()
      .expect("strict h2 client");
    let err = strict
      .get(format!("{base}loop"))
      .send()
      .await
      .expect_err("redirect loop must stop");
    assert!(matches!(err, ReqError::TooManyRedirect), "{err:?}");
    assert!(client.buf_live_block_cnt() <= 1);
  });
}

/// Server that truncates the response of every connection it accepts.
async fn serve_truncate<S: AsyncReadRent + AsyncWriteRent>(mut stream: S, cnt: Rc<Cell<usize>>) {
  cnt.set(cnt.get() + 1);
  let mut buf = Vec::new();
  let Ok(head_end) = read_head(&mut stream, &mut buf).await else {
    return;
  };
  let head = buf[..head_end].to_vec();
  let len = content_len(&head);
  while buf.len() < head_end + len {
    if !fill(&mut stream, &mut buf).await {
      return;
    }
  }
  let _ = stream
    .write_all(LocalBuf::from_static(b"HTTP/1.1 200 OK\r\nContent-Len"))
    .await;
}

#[test]
fn retry_mid_does_not_replay_a_file_body() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let addr = listener.local_addr().expect("truncating address");
    let cnt = Rc::new(Cell::new(0usize));
    let accept_cnt = Rc::clone(&cnt);
    let _server = spawn_local(async move {
      loop {
        let Ok((stream, _peer)) = listener.accept().await else {
          return;
        };
        drop(spawn_local(serve_truncate(stream, Rc::clone(&accept_cnt))));
      }
    });
    let client = build_client(&driver);
    create_dir_all(&*driver, "/w")
      .await
      .expect("create mock root");
    let path = "/w/put.bin";
    let payload: Vec<u8> = (0..1024).map(|idx| (idx % 251) as u8).collect();
    let file = OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .open(path)
      .await
      .expect("open file");
    let (res, _) = file
      .write_all_at(LocalBuf::copy_from_slice(&payload), 0)
      .await;
    res.expect("write file");
    let file = File::open(Rc::clone(&driver), path).await.expect("reopen");
    let err = client
      .put(format!("http://127.0.0.1:{}/upload", addr.port()))
      .body_file(file, 0, payload.len() as u64)
      .send_with(retry_mid(
        RetryCfg::new().with_delay(Duration::from_millis(1)),
      ))
      .await
      .expect_err("a file body cannot be replayed");
    assert!(
      matches!(err, ReqError::UnexpectedEof),
      "unexpected error: {err:?}"
    );
    assert_eq!(cnt.get(), 1, "the request must not be retried");
  });
}

// ---------------------------------------------------------------------------
// Middleware
// ---------------------------------------------------------------------------

/// Server that truncates the first response and answers the second one.
async fn flaky_server(listener: TcpListener<MockDriver>) {
  let Ok((mut first, _peer)) = listener.accept().await else {
    return;
  };
  let mut buf = Vec::new();
  let _ = read_head(&mut first, &mut buf).await;
  let _ = first
    .write_all(LocalBuf::from_static(b"HTTP/1.1 200 OK\r\nContent-Len"))
    .await;
  drop(first);

  let Ok((mut second, _peer)) = listener.accept().await else {
    return;
  };
  let mut buf = Vec::new();
  if read_head(&mut second, &mut buf).await.is_ok() {
    let out = response("200 OK", b"recovered");
    let _ = second.write_all(LocalBuf::copy_from_slice(&out)).await;
    let _ = second.flush().await;
  }
}

#[test]
fn retry_middleware_recovers_from_a_truncated_response() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let addr = listener.local_addr().expect("flaky address");
    drop(spawn_local(flaky_server(listener)));
    let client = build_client(&driver);
    let cfg = RetryCfg::new()
      .with_max_retry(2)
      .with_delay(Duration::from_millis(1));
    let resp = client
      .get(format!("http://127.0.0.1:{}/flaky", addr.port()))
      .send_with(retry_mid(cfg))
      .await
      .expect("retried request");
    assert_eq!(
      resp.into_buf().await.expect("retried body").as_slice(),
      b"recovered"
    );
    // The failed connection was discarded and the healthy one is idle.
    assert_eq!(client.idle_conn_cnt(), 1);
    assert_eq!(client.buf_live_block_cnt(), 0);
  });
}

/// Server that accepts a request and never answers.
async fn stalled_server(listener: TcpListener<MockDriver>) {
  let Ok((mut stream, _peer)) = listener.accept().await else {
    return;
  };
  let mut buf = Vec::new();
  let _ = read_head(&mut stream, &mut buf).await;
  pending::<()>().await;
}

#[test]
fn timeout_middleware_cancels_a_stalled_exchange() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let addr = listener.local_addr().expect("stalled address");
    // Keep the join handle: a task parked on a pure future has no I/O owner,
    // so the handle is what keeps it alive until the test ends.
    let _server = spawn_local(stalled_server(listener));
    let client = build_client(&driver);
    let err = client
      .get(format!("http://127.0.0.1:{}/stall", addr.port()))
      .send_with(timeout_mid(Duration::from_millis(10)))
      .await
      .expect_err("timeout");
    match err {
      ReqError::Timeout => {}
      other => panic!("expected a timeout, got {other:?}"),
    }
  });
}

#[test]
fn header_mid_injects_missing_field() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let addr = listen_h1(&core).await;
    let client = build_client(&driver);
    let url = format!("http://127.0.0.1:{}/mirror", addr.port());
    let resp = client
      .get(url.clone())
      .send_with(header_mid("x-extra", "v1"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("mirror body");
    let text = from_utf8(body.as_slice()).expect("mirror text");
    assert!(text.to_ascii_lowercase().contains("x-extra: v1"));

    let resp = client
      .get(url)
      .send_with(bearer_auth_mid("token"))
      .await
      .expect("bearer middleware");
    let body = resp.into_buf().await.expect("bearer body");
    let text = from_utf8(body.as_slice()).expect("bearer text");
    assert!(
      text
        .to_ascii_lowercase()
        .contains("authorization: bearer token")
    );
  });
}

#[test]
fn pipe_composes_raw_async_fn_mid() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let addr = listen_h1(&core).await;
    let client = build_client(&driver);
    let url = format!("http://127.0.0.1:{}/ok", addr.port());
    let req_client = Rc::clone(&client);
    let service =
      async move |req: Request<MockDriver>| -> Result<Response<MockDriver, MockDriver>, ReqError> {
        client.execute(req).await
      };
    let stack = pipe(service, async |req, next: Next<_>| {
      let out = next.run(req).await?;
      let tag = out.header("x-test").map(str::to_owned);
      assert_eq!(tag.as_deref(), Some("yes"));
      Ok(out)
    });
    let req = req_client.get(url).into_request().expect("build request");
    let resp = stack(req).await.expect("piped request");
    assert_eq!(resp.into_buf().await.expect("piped body").as_slice(), b"ok");
  });
}

// ---------------------------------------------------------------------------
// Thread-local default client
// ---------------------------------------------------------------------------

#[test]
fn default_client_serves_free_fn() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let addr = listen_h1(&core).await;
    let client = build_client(&driver);
    install_default_client((*client).clone());
    let base = format!("http://127.0.0.1:{}/", addr.port());

    let body = get(format!("{base}ok"))
      .send()
      .await
      .expect("default get")
      .into_buf()
      .expect("default get body");
    assert_eq!(body.as_slice(), b"ok");

    let body = post(format!("{base}echo"))
      .body_buf(b"default-post".as_slice())
      .send()
      .await
      .expect("default post")
      .into_buf()
      .expect("default post body");
    assert_eq!(body.as_slice(), b"default-post");

    let body = put(format!("{base}echo"))
      .body_buf(b"default-put".as_slice())
      .send()
      .await
      .expect("default put")
      .into_buf()
      .expect("default put body");
    assert_eq!(body.as_slice(), b"default-put");

    let status = delete(format!("{base}gone"))
      .send()
      .await
      .expect("default delete")
      .status();
    assert_eq!(status, StatusCode(200));

    let resp = request(Method::Patch, format!("{base}echo"))
      .header("x-patch", "1")
      .body_buf(b"patched".as_slice())
      .send()
      .await
      .expect("default patch");
    assert_eq!(
      resp.into_buf().expect("default patch body").as_slice(),
      b"patched"
    );

    clear_default_client();
    let err = get(format!("{base}ok"))
      .send()
      .await
      .expect_err("no default client");
    assert!(matches!(err, ReqError::NoDefaultClient));
  });
}

#[test]
fn custom_resolver_resolves_localhost() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let addr = listen_h1(&core).await;
    let client = build_localhost_client(&driver, &core);
    let resp = client
      .get(format!("http://localhost:{}/ok", addr.port()))
      .send()
      .await
      .expect("resolved request");
    assert_eq!(
      resp.into_buf().await.expect("resolved body").as_slice(),
      b"ok"
    );
  });
}

#[test]
fn dns_timeout_surfaces_dns_error() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let cfg = DnsCfg::new()
      .with_nameserver_li(vec![SocketAddr::from(([127, 0, 0, 1], 5353))])
      .with_timeout(Duration::from_millis(5))
      .with_attempt_cnt(1);
    let resolver = Resolver::new(core, cfg);
    let client = ClientBuilder::new(Rc::clone(&driver))
      .with_clock(Rc::clone(&driver))
      .with_resolver(resolver)
      .build()
      .expect("client");
    let err = client
      .get("http://missing.example/")
      .send()
      .await
      .expect_err("dns timeout");
    assert!(matches!(err, ReqError::Dns(DnsError::Timeout)), "{err:?}");

    let cnt = Rc::new(Cell::new(0usize));
    let cnt_ref = Rc::clone(&cnt);
    let svc = async |req: Request<MockDriver>| {
      cnt_ref.set(cnt_ref.get() + 1);
      client.execute(req).await
    };
    let stack = Middleware::new(svc).with_mid(retry_mid(RetryCfg::new().with_max_retry(2)));
    let req = client
      .get("http://missing.example/")
      .into_request()
      .expect("request");
    let err = stack.run(req).await.expect_err("retried dns timeout");
    assert!(matches!(err, ReqError::Dns(DnsError::Timeout)), "{err:?}");
    assert_eq!(cnt.get(), 3, "initial attempt + 2 retries");
  });
}

// ---------------------------------------------------------------------------
// TLS and ALPN
// ---------------------------------------------------------------------------

#[cfg(all(feature = "tls", not(miri)))]
mod tls_case {
  #[expect(
    clippy::disallowed_types,
    reason = "rustls requires Arc for shared TLS config"
  )]
  use std::sync::Arc;
  use std::{
    cell::RefCell,
    future::pending,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    rc::Rc,
    time::Duration,
  };

  use hio_buf::{LocalBuf, LocalBufMut, ReadRentExt};
  use hio_dns::{DnsCfg, Resolver};
  use hio_exec::{Executor, spawn_local, timeout};
  use hio_fs::{File, OpenOpt, create_dir_all};
  use hio_mock::MockDriver;
  use hio_net::NetCore;
  use hio_req::{Client, ClientBuilder, PREFACE, ReqError};
  use hio_tcp::{TcpListener, TcpStream};
  use hio_tls::{SecretExtract, TlsAcceptor, TlsConnector};
  use hio_trait::DriverCfg;
  use ihash::{HashMap, HashMapExt};
  use rcgen::{CertifiedKey, generate_simple_self_signed};
  use rustls::{
    ClientConfig, RootCertStore, ServerConfig,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
  };

  use super::{FILE_LEN, H2_STREAM_CNT, live_block_cnt, serve_h1, serve_h2};

  /// Builds one trusting client configuration and one server configuration.
  #[expect(
    clippy::disallowed_types,
    reason = "rustls requires Arc for shared TLS config"
  )]
  fn cfg_pair(server_alpn: &[&[u8]]) -> (ClientConfig, Arc<ServerConfig>) {
    let CertifiedKey { cert, signing_key } =
      generate_simple_self_signed(vec!["localhost".to_owned()]).expect("self-signed certificate");
    let cert_der: CertificateDer<'static> = cert.der().clone();
    let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(signing_key.serialize_der()));
    let mut root_li = RootCertStore::empty();
    root_li.add(cert_der.clone()).expect("trust anchor");
    let mut client = ClientConfig::builder()
      .with_root_certificates(root_li)
      .with_no_client_auth();
    client.enable_secret_extraction();
    let mut server = ServerConfig::builder()
      .with_no_client_auth()
      .with_single_cert(vec![cert_der], key)
      .expect("server configuration");
    server.send_tls13_tickets = 0;
    server.alpn_protocols = server_alpn.iter().map(|proto| proto.to_vec()).collect();
    client.alpn_protocols = server_alpn.iter().map(|proto| proto.to_vec()).collect();
    (client, Arc::new(server))
  }

  /// Builds a client that resolves `localhost` and trusts the test anchor.
  fn tls_client(
    driver: &Rc<MockDriver>,
    core: &NetCore<MockDriver>,
    cfg: ClientConfig,
  ) -> Rc<Client<MockDriver, MockDriver>> {
    let mut map = HashMap::new();
    map.insert(
      "localhost".to_owned(),
      vec![IpAddr::V4(Ipv4Addr::LOCALHOST)],
    );
    let resolver = Resolver::new(core.clone(), DnsCfg::new().with_host_map(map));
    Rc::new(
      ClientBuilder::new(Rc::clone(driver))
        .with_clock(Rc::clone(driver))
        .with_resolver(resolver)
        .with_tls_cfg(cfg)
        .build()
        .expect("TLS client"),
    )
  }

  /// Binds a mock listener.
  fn listen(core: &NetCore<MockDriver>) -> (TcpListener<MockDriver>, SocketAddr) {
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let addr = listener.local_addr().expect("listener address");
    (listener, addr)
  }

  /// Accepts TLS connections and serves HTTP/1.1 on each.
  async fn accept_tls_h1(listener: TcpListener<MockDriver>, acceptor: TlsAcceptor) {
    loop {
      let Ok((tcp, _peer)) = listener.accept().await else {
        return;
      };
      let Ok(tls) = acceptor.accept(tcp).await else {
        continue;
      };
      drop(spawn_local(serve_h1(tls)));
    }
  }

  /// Accepts TLS connections and serves HTTP/2 on each.
  async fn accept_tls_h2(listener: TcpListener<MockDriver>, acceptor: TlsAcceptor) {
    loop {
      let Ok((tcp, _peer)) = listener.accept().await else {
        return;
      };
      let Ok(tls) = acceptor.accept(tcp).await else {
        continue;
      };
      drop(spawn_local(serve_h2(tls)));
    }
  }

  #[test]
  fn h2_over_tls_multiplexes_after_the_alpn_split() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let core = NetCore::new(Rc::clone(&driver));
    let exec = Executor::with_driver_clock(Rc::clone(&driver));
    exec.block_on(async {
      let (client_cfg, server_cfg) = cfg_pair(&[b"h2"]);
      let (listener, addr) = listen(&core);
      let _server = spawn_local(accept_tls_h2(listener, TlsAcceptor::new(server_cfg)));
      let client = tls_client(&driver, &core, client_cfg);
      let base = format!("https://localhost:{}/", addr.port());

      // The first exchange negotiates `h2`, splits the TLS stream into owned
      // halves and parks them in one multiplexed connection.
      let body = client
        .get(format!("{base}warm"))
        .send()
        .await
        .expect("warm h2 request")
        .into_buf()
        .await
        .expect("warm h2 body");
      assert_eq!(body.as_slice(), b"h2:/warm");
      assert_eq!(client.h2_conn_cnt(), 1);

      let mut join_li = Vec::with_capacity(H2_STREAM_CNT);
      for idx in 0..H2_STREAM_CNT {
        let task_client = Rc::clone(&client);
        let url = format!("{base}s{idx}");
        join_li.push(spawn_local(async move {
          let body = task_client.get(url).send().await?.into_buf().await?;
          Ok::<LocalBuf, ReqError>(body)
        }));
      }
      for (idx, join) in join_li.into_iter().enumerate() {
        let body = join.await.expect("request task").expect("request");
        assert_eq!(body.as_slice(), format!("h2:/s{idx}").as_bytes());
      }
      assert_eq!(client.h2_conn_cnt(), 1);

      // Every block the client pooled is returned once the connection and its
      // read task are gone.
      let pool = client.buf_pool();
      drop(client);
      // The reader is aborted and the writer drains the queued `GOAWAY` before
      // shutting the TLS record layer down, so give the executor a bounded
      // number of turns to release both halves.
      let mut turn = 0;
      while live_block_cnt(&pool) != 0 && turn < 64 {
        let noop = spawn_local(async {});
        noop.await.expect("noop task");
        turn += 1;
      }
      assert_eq!(live_block_cnt(&pool), 0, "no pooled block survives");
    });
  }

  #[test]
  fn auto_selects_h2_when_the_server_offers_it() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let core = NetCore::new(Rc::clone(&driver));
    let exec = Executor::with_driver_clock(Rc::clone(&driver));
    exec.block_on(async {
      let (client_cfg, server_cfg) = cfg_pair(&[b"h2", b"http/1.1"]);
      let (listener, addr) = listen(&core);
      let acceptor = TlsAcceptor::new(server_cfg);
      let seen = Rc::new(RefCell::new(Vec::new()));
      let seen_srv = Rc::clone(&seen);
      let handle = spawn_local(async move {
        let Ok((tcp, _peer)) = listener.accept().await else {
          return;
        };
        let mut tls = acceptor.accept(tcp).await.expect("server handshake");
        let (res, buf) = tls.read_exact(LocalBufMut::with_cap(PREFACE.len())).await;
        res.expect("preface read");
        *seen_srv.borrow_mut() = buf.as_slice().to_vec();
      });

      let client = tls_client(&driver, &core, client_cfg);
      // The peer closes right after the preface, so the exchange ends in an
      // error; the protocol choice is what the test observes.
      let _ = client
        .get(format!("https://localhost:{}/", addr.port()))
        .send()
        .await;
      handle.await.expect("sniff task");
      assert_eq!(seen.borrow().as_slice(), PREFACE);
    });
  }

  #[test]
  fn auto_falls_back_to_http1_when_only_http1_is_offered() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let core = NetCore::new(Rc::clone(&driver));
    let exec = Executor::with_driver_clock(Rc::clone(&driver));
    exec.block_on(async {
      let (client_cfg, server_cfg) = cfg_pair(&[b"http/1.1"]);
      let (listener, addr) = listen(&core);
      let _server = spawn_local(accept_tls_h1(listener, TlsAcceptor::new(server_cfg)));
      let client = tls_client(&driver, &core, client_cfg);
      let resp = client
        .get(format!("https://localhost:{}/ok", addr.port()))
        .send()
        .await
        .expect("TLS fallback request");
      assert_eq!(resp.into_buf().await.expect("TLS body").as_slice(), b"ok");
      assert_eq!(client.idle_conn_cnt(), 1);
    });
  }

  #[test]
  fn file_body_falls_back_to_encrypted_copy() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let core = NetCore::new(Rc::clone(&driver));
    let exec = Executor::with_driver_clock(Rc::clone(&driver));
    exec.block_on(async {
      let (client_cfg, server_cfg) = cfg_pair(&[b"http/1.1"]);
      let (listener, addr) = listen(&core);
      let _server = spawn_local(accept_tls_h1(listener, TlsAcceptor::new(server_cfg)));
      let client = tls_client(&driver, &core, client_cfg);
      create_dir_all(&*driver, "/w").await.expect("mock root");
      let path = "/w/tls-upload.bin";
      let payload: Vec<u8> = (0..FILE_LEN).map(|idx| (idx % 253) as u8).collect();
      let file = OpenOpt::new(Rc::clone(&driver))
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
        .await
        .expect("open file");
      let (res, _) = file
        .write_all_at(LocalBuf::copy_from_slice(&payload), 0)
        .await;
      res.expect("write file");
      let file = File::open(Rc::clone(&driver), path).await.expect("reopen");
      let resp = client
        .post(format!("https://localhost:{}/echo", addr.port()))
        .body_file(file, 0, FILE_LEN as u64)
        .send()
        .await
        .expect("TLS file upload");
      assert_eq!(
        resp.into_buf().await.expect("TLS echo").as_slice(),
        payload.as_slice()
      );
    });
  }

  #[test]
  #[expect(
    clippy::disallowed_types,
    reason = "rustls requires Arc for shared TLS config"
  )]
  fn tls_handshake_is_cancelled_by_a_short_timeout() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let core = NetCore::new(Rc::clone(&driver));
    let exec = Executor::with_driver_clock(Rc::clone(&driver));
    exec.block_on(async {
      let (client_cfg, _server_cfg) = cfg_pair(&[b"http/1.1"]);
      let (listener, addr) = listen(&core);
      // Accept the TCP connection and stall before the TLS handshake so the
      // client handshake future is cancelled by the deadline.
      let _stall = spawn_local(async move {
        let Ok((tcp, _peer)) = listener.accept().await else {
          return;
        };
        let _ = tcp;
        pending::<()>().await;
      });
      let connector = TlsConnector::new(Arc::new(client_cfg));
      let tcp = TcpStream::connect(core.clone(), ("127.0.0.1", addr.port()))
        .await
        .expect("connect");
      let out = timeout(
        Duration::from_millis(5),
        connector.connect("localhost", tcp),
      )
      .await;
      assert!(out.is_err(), "the handshake must be cancelled");
    });
  }

  #[test]
  #[expect(
    clippy::disallowed_types,
    reason = "rustls requires Arc for shared TLS config"
  )]
  fn default_tls_accepts_extra_root_cert_and_rejects_untrusted() {
    let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
    let core = NetCore::new(Rc::clone(&driver));
    let exec = Executor::with_driver_clock(Rc::clone(&driver));
    exec.block_on(async {
      let CertifiedKey { cert, signing_key } =
        generate_simple_self_signed(vec!["localhost".to_owned()]).expect("self-signed cert");
      let cert_der: CertificateDer<'static> = cert.der().clone();
      let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(signing_key.serialize_der()));
      let mut server_cfg = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(vec![cert_der.clone()], key)
        .expect("server config");
      server_cfg.send_tls13_tickets = 0;
      server_cfg.alpn_protocols = vec![b"http/1.1".to_vec()];

      let (listener, addr) = listen(&core);
      let _server = spawn_local(accept_tls_h1(
        listener,
        TlsAcceptor::new(Arc::new(server_cfg)),
      ));

      let mut map = HashMap::new();
      map.insert(
        "localhost".to_owned(),
        vec![IpAddr::V4(Ipv4Addr::LOCALHOST)],
      );
      let dns_cfg = DnsCfg::new().with_host_map(map);

      // Default TLS config (webpki-roots) builds without `with_tls_cfg` and rejects untrusted self-signed certs
      let untrusted = ClientBuilder::new(Rc::clone(&driver))
        .with_clock(Rc::clone(&driver))
        .with_resolver(Resolver::new(core.clone(), dns_cfg.clone()))
        .build()
        .expect("default TLS client");
      let err = untrusted
        .get(format!("https://localhost:{}/ok", addr.port()))
        .send()
        .await
        .expect_err("untrusted cert must fail");
      assert!(matches!(err, ReqError::Tls(_)), "{err:?}");

      // `with_root_cert` appends an extra trust anchor on top of the built-in Mozilla roots
      let trusted = ClientBuilder::new(Rc::clone(&driver))
        .with_clock(Rc::clone(&driver))
        .with_resolver(Resolver::new(core, dns_cfg))
        .with_root_cert(cert_der.to_vec())
        .build()
        .expect("client with extra root");
      let resp = trusted
        .get(format!("https://localhost:{}/ok", addr.port()))
        .send()
        .await
        .expect("trusted TLS request");
      assert_eq!(resp.into_buf().await.expect("TLS body").as_slice(), b"ok");
    });
  }
}

/// Serves one redirect and mirrors every later request on the same listener.
async fn serve_redirect_conn<S: AsyncReadRent + AsyncWriteRent>(
  mut stream: S,
  location: String,
  first: Rc<Cell<bool>>,
) {
  let mut buf = Vec::new();
  loop {
    let Ok(head_end) = read_head(&mut stream, &mut buf).await else {
      return;
    };
    let head = buf[..head_end].to_vec();
    let len = content_len(&head);
    while buf.len() < head_end + len {
      if !fill(&mut stream, &mut buf).await {
        return;
      }
    }
    buf.drain(..head_end + len);
    let out = if first.replace(false) {
      format!("HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\n\r\n")
        .into_bytes()
    } else {
      response("200 OK", &head)
    };
    if stream
      .write_all(LocalBuf::copy_from_slice(&out))
      .await
      .0
      .is_err()
    {
      return;
    }
    let _ = stream.flush().await;
  }
}

/// Accept loop of one redirecting listener.
async fn accept_redirect(listener: TcpListener<MockDriver>, location: String) {
  let first = Rc::new(Cell::new(true));
  loop {
    let Ok((stream, _peer)) = listener.accept().await else {
      return;
    };
    drop(spawn_local(serve_redirect_conn(
      stream,
      location.clone(),
      Rc::clone(&first),
    )));
  }
}

#[test]
fn cross_origin_redirect_drops_credential() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let target_addr = listen_h1(&core).await;
    let source = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind source");
    let source_addr = source.local_addr().expect("source address");
    let location = format!("http://127.0.0.1:{}/mirror", target_addr.port());
    let _server = spawn_local(accept_redirect(source, location));

    let client = build_client(&driver);
    let resp = client
      .get(format!("http://127.0.0.1:{}/go", source_addr.port()))
      .header("authorization", "Bearer secret")
      .header("x-keep", "1")
      .send()
      .await
      .expect("cross-origin redirect");
    let body = resp.into_buf().await.expect("mirror body");
    let text = from_utf8(body.as_slice())
      .expect("mirror text")
      .to_ascii_lowercase();
    assert!(!text.contains("authorization: bearer secret"));
    assert!(text.contains("x-keep: 1"));
    assert!(text.contains(&format!("host: 127.0.0.1:{}", target_addr.port())));
  });
}

#[test]
fn query_only_redirect_keeps_the_current_path() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let addr = listener.local_addr().expect("address");
    let _server = spawn_local(accept_redirect(listener, "?page=2".to_owned()));
    let client = build_client(&driver);
    let resp = client
      .get(format!("http://127.0.0.1:{}/go", addr.port()))
      .send()
      .await
      .expect("query redirect");
    let body = resp.into_buf().await.expect("mirror body");
    let text = from_utf8(body.as_slice()).expect("mirror text");
    assert!(text.starts_with("GET /go?page=2 HTTP/1.1"), "{text}");
  });
}

#[test]
fn redirect_of_a_post_drops_the_body_and_its_field() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async {
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let addr = listener.local_addr().expect("address");
    let _server = spawn_local(accept_redirect(listener, "/final".to_owned()));
    let client = build_client(&driver);
    let resp = client
      .post(format!("http://127.0.0.1:{}/go", addr.port()))
      .header("content-type", "text/plain; charset=utf-8")
      .header("content-encoding", "identity")
      .body_buf(b"payload".as_slice())
      .send()
      .await
      .expect("post redirect");
    assert_eq!(resp.status(), StatusCode(200));
    let body = resp.into_buf().await.expect("mirror body");
    let text = from_utf8(body.as_slice())
      .expect("mirror text")
      .to_ascii_lowercase();
    // The redirected request is a bodyless `GET`, so no field may describe the
    // body the client dropped.
    assert!(text.starts_with("get /final http/1.1"), "{text}");
    assert!(!text.contains("content-type"), "{text}");
    assert!(!text.contains("content-encoding"), "{text}");
    assert!(!text.contains("content-length"), "{text}");
  });
}

/// Clock with a fixed origin, used to prove the builder accepts a caller type.
struct FixedClock;

impl Clock for FixedClock {
  fn now_ns(&self) -> u64 {
    0
  }
}

#[test]
fn with_clock_accepts_a_custom_clock() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let clock = Rc::new(FixedClock);
  let client = ClientBuilder::new(Rc::clone(&driver))
    .with_clock(Rc::clone(&clock))
    .build()
    .expect("client builds with a custom clock");

  // The core keeps the caller clock alive beside the local handle.
  assert_eq!(Rc::strong_count(&clock), 2);
  drop(client);
  assert_eq!(Rc::strong_count(&clock), 1);
}
