//! Codec, configuration, cache and transport behaviour of `hio_dns`.
//!
//! Every network test runs on the deterministic in-memory backend: a task plays
//! the name server, the resolver sends real datagrams through the mock fabric,
//! and the executor advances the simulated clock. Nothing here opens a host
//! socket, so the suite also runs under Miri.

use core::{
  pin::pin,
  task::{Context, Poll, Waker},
};
use std::{
  cell::Cell,
  io,
  net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut};
use hio_dns::{
  AddrList, DnsCache, DnsCfg, DnsError, EDNS_OPT_LEN, MAX_PKT_LEN, QType, QueryKey, Resolver,
  decode_reply, encode_query, parse_host_file, parse_resolv_conf,
};
use hio_exec::{Executor, JoinHandle, sleep, spawn_local, yield_now};
use hio_mock::{MockDriver, MockSock};
use hio_net::{NetCore, SockOpt};
use hio_trait::{Domain, DriverCfg, SockType, UdpDriver};
#[cfg(feature = "tcp")]
use hio_trait::{IoError, IoResult, NetDriver, TcpDriver};

/// Executor type of the deterministic backend.
type MockExec = Executor<MockDriver, Rc<MockDriver>>;

/// Builds an answer list from a literal array.
#[inline]
fn addr_list(addr_li: &[IpAddr]) -> AddrList {
  addr_li.iter().copied().collect()
}

/// Address of the first answer returned by every test server.
const TEST_ADDR: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 10);
/// TTL of every test answer.
const TEST_TTL: u32 = 60;
/// Addresses resolved at the same time in the coalescing test.
const CALLER_CNT: usize = 1000;
/// One simulated millisecond in nanoseconds.
const NS_PER_MS: u64 = 1_000_000;

/// Builds a reply flag word with no error and an optional truncation flag.
fn reply_flag(truncated: bool, rcode: u8) -> u16 {
  let base = 0x8000 | 0x0100 | 0x0080 | u16::from(rcode & 0x0F);
  if truncated { base | 0x0200 } else { base }
}

/// Creates a mock driver, an executor on its clock and the core over it.
fn setup() -> (Rc<MockDriver>, MockExec, NetCore<MockDriver>) {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let core = NetCore::new(Rc::clone(&driver));
  (driver, exec, core)
}

/// Opens and adopts one unbound socket of `ty`.
fn open_sock(core: &NetCore<MockDriver>, ty: SockType) -> MockSock {
  let unbound = core
    .open_unbound(Domain::V4, ty, &SockOpt::new())
    .expect("open unbound socket");
  unbound.adopt(core.driver()).expect("adopt socket")
}

/// Binds one datagram socket to `addr`.
fn bind_udp(core: &NetCore<MockDriver>, addr: SocketAddr) -> (MockSock, SocketAddr) {
  let sock = open_sock(core, SockType::Dgram);
  core.driver().udp_bind(&sock, addr).expect("bind datagram");
  let local = core.driver().udp_local_addr(&sock).expect("local address");
  (sock, local)
}

/// Binds and listens on one stream socket at `addr`.
#[cfg(feature = "tcp")]
fn bind_tcp(core: &NetCore<MockDriver>, addr: SocketAddr) -> (MockSock, SocketAddr) {
  let sock = open_sock(core, SockType::Stream);
  core.driver().tcp_bind(&sock, addr).expect("bind stream");
  core.driver().tcp_listen(&sock, 16).expect("listen");
  let local = core.driver().tcp_local_addr(&sock).expect("listener");
  (sock, local)
}

/// Builds a reply that echoes the question of `query`.
fn reply_pkt(query: &[u8], ip: IpAddr, ttl: u32, truncated: bool, rcode: u8) -> Vec<u8> {
  // The trailing EDNS0 OPT of a query is not echoed into a reply.
  let question = &query[..query.len() - EDNS_OPT_LEN];
  let mut out = question.to_vec();
  let flag = reply_flag(truncated, rcode);
  out[2..4].copy_from_slice(&flag.to_be_bytes());
  out[6..8].copy_from_slice(&0u16.to_be_bytes());
  out[8..12].fill(0);
  if truncated || rcode != 0 {
    return out;
  }
  let qtype_off = question.len() - 4;
  let qtype = u16::from_be_bytes([question[qtype_off], question[qtype_off + 1]]);
  out[6..8].copy_from_slice(&1u16.to_be_bytes());
  out.extend_from_slice(&[0xC0, 0x0C]);
  out.extend_from_slice(&qtype.to_be_bytes());
  out.extend_from_slice(&1u16.to_be_bytes());
  out.extend_from_slice(&ttl.to_be_bytes());
  match ip {
    IpAddr::V4(v4) => {
      out.extend_from_slice(&4u16.to_be_bytes());
      out.extend_from_slice(&v4.octets());
    }
    IpAddr::V6(v6) => {
      out.extend_from_slice(&16u16.to_be_bytes());
      out.extend_from_slice(&v6.octets());
    }
  }
  out
}

/// Builds a reply holding one answer body and no question.
fn answer_pkt(id: u16, body: &[u8]) -> Vec<u8> {
  let mut pkt = Vec::with_capacity(12 + body.len());
  pkt.extend_from_slice(&id.to_be_bytes());
  pkt.extend_from_slice(&reply_flag(false, 0).to_be_bytes());
  pkt.extend_from_slice(&0u16.to_be_bytes());
  pkt.extend_from_slice(&1u16.to_be_bytes());
  pkt.extend_from_slice(&0u16.to_be_bytes());
  pkt.extend_from_slice(&0u16.to_be_bytes());
  pkt.extend_from_slice(body);
  pkt
}

/// Yields until `cond` holds, failing instead of hanging if it never does.
///
/// The mock fabric is deterministic but cooperative, so a test that waits for
/// another task to make progress yields rather than sleeping a guessed delay.
async fn yield_until(cond: impl Fn() -> bool, what: &str) {
  /// Yield turns a lost race may take; the loop only needs one per task hop.
  const YIELD_MAX: usize = 10_000;
  for _ in 0..YIELD_MAX {
    if cond() {
      return;
    }
    yield_now().await;
  }
  panic!("the test timed out waiting for {what}");
}

/// Spawns a datagram name server that increments `cnt` per question.
fn spawn_udp_server<F>(
  exec: &MockExec,
  driver: Rc<MockDriver>,
  sock: MockSock,
  cnt: Rc<Cell<usize>>,
  answer: F,
) -> JoinHandle<()>
where
  F: Fn(&[u8]) -> Option<Vec<u8>> + 'static,
{
  exec.spawn(async move {
    loop {
      let (res, buf) = driver
        .udp_recv_from(&sock, LocalBufMut::with_cap(MAX_PKT_LEN))
        .await;
      let Ok((n, src)) = res else {
        continue;
      };
      cnt.set(cnt.get() + 1);
      if let Some(pkt) = answer(&buf.as_slice()[..n]) {
        let _ = driver
          .udp_send_to(&sock, LocalBuf::copy_from_slice(&pkt), src)
          .await;
      }
    }
  })
}

/// Reads exactly `dst.len()` bytes from a mock stream.
#[cfg(feature = "tcp")]
async fn tcp_read_exact(driver: &MockDriver, sock: &MockSock, dst: &mut [u8]) -> IoResult<()> {
  let mut off = 0usize;
  while off < dst.len() {
    let buf = LocalBufMut::with_cap(dst.len() - off);
    let (res, buf) = driver.tcp_recv(sock, buf).await;
    let n = res?;
    if n == 0 {
      return Err(IoError::from(io::Error::from(io::ErrorKind::UnexpectedEof)));
    }
    dst[off..off + n].copy_from_slice(&buf.as_slice()[..n]);
    off += n;
  }
  Ok(())
}

/// Writes every byte of `data` to a mock stream.
#[cfg(feature = "tcp")]
async fn tcp_write_all(driver: &MockDriver, sock: &MockSock, data: &[u8]) -> IoResult<()> {
  let mut off = 0usize;
  while off < data.len() {
    let (res, _buf) = driver
      .tcp_send(sock, LocalBuf::copy_from_slice(&data[off..]))
      .await;
    let n = res?;
    if n == 0 {
      return Err(IoError::from(io::Error::from(io::ErrorKind::WriteZero)));
    }
    off += n;
  }
  Ok(())
}

/// Builds a resolver pointed at `nameserver`.
fn resolver_at(
  core: &NetCore<MockDriver>,
  driver: &Rc<MockDriver>,
  nameserver: SocketAddr,
  cache_entry: usize,
) -> Resolver<MockDriver, MockDriver> {
  let cfg = DnsCfg::new()
    .with_nameserver_li(vec![nameserver])
    .with_timeout(Duration::from_secs(5))
    .with_attempt_cnt(1);
  Resolver::with_cache(
    core.clone(),
    cfg,
    DnsCache::with_clock(cache_entry, Rc::clone(driver)),
  )
}

#[test]
fn encode_writes_one_question() {
  let mut pkt = [0u8; MAX_PKT_LEN];
  let len = encode_query(&mut pkt, 0x1234, "example.com", QType::A).expect("encode");
  assert_eq!(len, 12 + 13 + 4 + EDNS_OPT_LEN);
  assert_eq!(&pkt[..2], &0x1234u16.to_be_bytes());
  assert_eq!(pkt[4..6], 1u16.to_be_bytes());
  assert_eq!(pkt[12], 7);
  assert_eq!(&pkt[13..20], b"example");
  assert_eq!(pkt[20], 3);
  assert_eq!(&pkt[21..24], b"com");
  assert_eq!(pkt[24], 0);
  assert_eq!(pkt[25..27], 1u16.to_be_bytes());
  assert_eq!(pkt[27..29], 1u16.to_be_bytes());
  // One additional record: the EDNS0 OPT pseudo-RR advertising 1232 bytes.
  assert_eq!(pkt[10..12], 1u16.to_be_bytes());
  assert_eq!(pkt[29], 0);
  assert_eq!(pkt[30..32], 41u16.to_be_bytes());
  assert_eq!(pkt[32..34], 1232u16.to_be_bytes());
}

#[test]
fn encode_rejects_bad_name() {
  let mut pkt = [0u8; MAX_PKT_LEN];
  assert!(matches!(
    encode_query(&mut pkt, 1, "", QType::A),
    Err(DnsError::InvalidName)
  ));
  let long_label = "a".repeat(64);
  assert!(matches!(
    encode_query(&mut pkt, 1, &long_label, QType::A),
    Err(DnsError::InvalidName)
  ));
  assert!(matches!(
    encode_query(&mut pkt, 1, "a..b", QType::A),
    Err(DnsError::InvalidName)
  ));
}

#[test]
fn decode_extracts_address_and_ttl() {
  let mut query = [0u8; MAX_PKT_LEN];
  let len = encode_query(&mut query, 7, "example.com", QType::A).expect("encode");
  let pkt = reply_pkt(&query[..len], IpAddr::V4(TEST_ADDR), TEST_TTL, false, 0);
  let reply = decode_reply(&pkt, 7, QType::A).expect("decode");
  assert!(!reply.truncated);
  assert_eq!(reply.min_ttl, TEST_TTL);
  assert_eq!(reply.addr_li, addr_list(&[IpAddr::V4(TEST_ADDR)]));
}

#[test]
fn decode_rejects_cyclic_pointer() {
  let body = [
    0xC0, 0x0C, 0x00, 0x01, 0x00, 0x01, 0, 0, 0, 0, 0x00, 0x04, 1, 2, 3, 4,
  ];
  let pkt = answer_pkt(0x2222, &body);
  assert!(matches!(
    decode_reply(&pkt, 0x2222, QType::A),
    Err(DnsError::PointerLoop)
  ));
}

#[test]
fn decode_rejects_forward_and_out_of_bounds_pointer() {
  let forward = [
    0xC0, 0x0E, 0x00, 0x01, 0x00, 0x01, 0, 0, 0, 0, 0x00, 0x04, 1, 2, 3, 4,
  ];
  let pkt = answer_pkt(0x3333, &forward);
  assert!(matches!(
    decode_reply(&pkt, 0x3333, QType::A),
    Err(DnsError::PointerLoop)
  ));
  let outside = [
    0xC0, 0xFF, 0x00, 0x01, 0x00, 0x01, 0, 0, 0, 0, 0x00, 0x04, 1, 2, 3, 4,
  ];
  let pkt = answer_pkt(0x3334, &outside);
  assert!(matches!(
    decode_reply(&pkt, 0x3334, QType::A),
    Err(DnsError::MalformedPkt)
  ));
}

#[test]
fn decode_rejects_malformed_body() {
  let short = answer_pkt(0x4444, &[0x00, 0x00, 0x01]);
  assert!(matches!(
    decode_reply(&short, 0x4444, QType::A),
    Err(DnsError::MalformedPkt)
  ));
  let overrun = [
    0x00, 0x00, 0x01, 0x00, 0x01, 0, 0, 0, 0, 0x00, 0x0A, 1, 2, 3, 4,
  ];
  let pkt = answer_pkt(0x4445, &overrun);
  assert!(matches!(
    decode_reply(&pkt, 0x4445, QType::A),
    Err(DnsError::MalformedPkt)
  ));
}

#[test]
fn decode_rejects_reserved_label_and_overrun() {
  let reserved = answer_pkt(
    0x5555,
    &[
      0x40, 0x00, 0x01, 0x00, 0x01, 0, 0, 0, 0, 0x00, 0x04, 1, 2, 3, 4,
    ],
  );
  assert!(matches!(
    decode_reply(&reserved, 0x5555, QType::A),
    Err(DnsError::MalformedPkt)
  ));
  let overrun = answer_pkt(0x5556, &[0x3F, 0, 0]);
  assert!(matches!(
    decode_reply(&overrun, 0x5556, QType::A),
    Err(DnsError::MalformedPkt)
  ));
}

#[test]
fn decode_rejects_question_type_mismatch() {
  let mut query = [0u8; MAX_PKT_LEN];
  let len = encode_query(&mut query, 0x6666, "example.com", QType::A).expect("encode");
  let mut pkt = reply_pkt(&query[..len], IpAddr::V4(TEST_ADDR), TEST_TTL, false, 0);
  let qtype_off = len - 4 - EDNS_OPT_LEN;
  pkt[qtype_off..qtype_off + 2].copy_from_slice(&QType::Aaaa.code().to_be_bytes());
  assert!(matches!(
    decode_reply(&pkt, 0x6666, QType::A),
    Err(DnsError::MalformedPkt)
  ));
}

#[test]
fn decode_maps_truncation_and_rcode() {
  let mut query = [0u8; MAX_PKT_LEN];
  let len = encode_query(&mut query, 9, "example.com", QType::A).expect("encode");
  let truncated = reply_pkt(&query[..len], IpAddr::V4(TEST_ADDR), 0, true, 0);
  let reply = decode_reply(&truncated, 9, QType::A).expect("decode");
  assert!(reply.truncated);
  assert!(reply.addr_li.is_empty());
  let nx = reply_pkt(&query[..len], IpAddr::V4(TEST_ADDR), 0, false, 3);
  assert!(matches!(
    decode_reply(&nx, 9, QType::A),
    Err(DnsError::NxDomain)
  ));
  let fail = reply_pkt(&query[..len], IpAddr::V4(TEST_ADDR), 0, false, 2);
  assert!(matches!(
    decode_reply(&fail, 9, QType::A),
    Err(DnsError::ServerFail)
  ));
}

#[test]
fn resolv_conf_parsing() {
  let text = "\
# primary
nameserver 1.1.1.1
nameserver 8.8.8.8 # fallback
nameserver ::1
nameserver not-an-address
options ndots:2
; secondary
nameserver 9.9.9.9
";
  let addr_li = parse_resolv_conf(text);
  assert_eq!(
    addr_li,
    vec![
      SocketAddr::from(([1, 1, 1, 1], 53)),
      SocketAddr::from(([8, 8, 8, 8], 53)),
      SocketAddr::from((Ipv6Addr::LOCALHOST, 53)),
      SocketAddr::from(([9, 9, 9, 9], 53)),
    ]
  );
}

#[test]
fn host_file_parsing() {
  let text = "\
# loopback
127.0.0.1 localhost LocalHost
::1 localhost
192.0.2.10 Example.COM www.example.com
not-an-ip ignored
";
  let map = parse_host_file(text);
  let localhost = map.get("localhost").expect("localhost entry");
  assert_eq!(
    localhost,
    &addr_list(&[
      IpAddr::V4(Ipv4Addr::LOCALHOST),
      IpAddr::V6(Ipv6Addr::LOCALHOST)
    ])
  );
  let example = map.get("example.com").expect("example entry");
  assert_eq!(example, &addr_list(&[IpAddr::V4(TEST_ADDR)]));
  assert_eq!(
    map.get("www.example.com").expect("alias entry"),
    &addr_list(&[IpAddr::V4(TEST_ADDR)])
  );
  assert!(!map.contains_key("ignored"));
}

#[test]
fn local_answer_skips_network() {
  let (driver, exec, core) = setup();
  let (sock, nameserver) = bind_udp(&core, SocketAddr::from(([127, 0, 0, 1], 0)));
  let cnt = Rc::new(Cell::new(0));
  let cnt_server = Rc::clone(&cnt);
  let _server = spawn_udp_server(&exec, Rc::clone(&driver), sock, cnt_server, |query| {
    Some(reply_pkt(query, IpAddr::V4(TEST_ADDR), TEST_TTL, false, 0))
  });
  let mut cfg = DnsCfg::new()
    .with_nameserver_li(vec![nameserver])
    .with_timeout(Duration::from_secs(5))
    .with_attempt_cnt(1);
  let mut host_map = parse_host_file("127.0.0.9 cached.example\n");
  host_map
    .entry("example.com".to_string())
    .or_default()
    .push(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 5)));
  cfg.host_map = host_map;
  let resolver = Resolver::with_cache(
    core.clone(),
    cfg,
    DnsCache::with_clock(8, Rc::clone(&driver)),
  );
  let local = exec.block_on(async {
    let from_host = resolver.resolve("cached.example", QType::A).await?;
    let from_table = resolver.resolve("example.com", QType::A).await?;
    let literal = resolver.resolve("198.51.100.7", QType::A).await?;
    Ok::<_, DnsError>((from_host, from_table, literal))
  });
  let (from_host, from_table, literal) = local.expect("local lookup");
  assert_eq!(
    from_host,
    addr_list(&[IpAddr::V4(Ipv4Addr::new(127, 0, 0, 9))])
  );
  assert_eq!(
    from_table,
    addr_list(&[IpAddr::V4(Ipv4Addr::new(203, 0, 113, 5))])
  );
  assert_eq!(
    literal,
    addr_list(&[IpAddr::V4(Ipv4Addr::new(198, 51, 100, 7))])
  );
  assert_eq!(cnt.get(), 0);
}

#[test]
fn singleflight_1000_lookup() {
  let (driver, exec, core) = setup();
  let (sock, nameserver) = bind_udp(&core, SocketAddr::from(([127, 0, 0, 1], 0)));
  let cnt = Rc::new(Cell::new(0));
  let cnt_server = Rc::clone(&cnt);
  let server_driver = Rc::clone(&driver);
  let _server = exec.spawn(async move {
    loop {
      let (res, buf) = server_driver
        .udp_recv_from(&sock, LocalBufMut::with_cap(MAX_PKT_LEN))
        .await;
      let Ok((n, src)) = res else {
        continue;
      };
      cnt_server.set(cnt_server.get() + 1);
      // Keep the leader waiting while every caller joins the in-flight slot.
      sleep(Duration::from_millis(50)).await;
      let pkt = reply_pkt(
        &buf.as_slice()[..n],
        IpAddr::V4(TEST_ADDR),
        TEST_TTL,
        false,
        0,
      );
      let _ = server_driver
        .udp_send_to(&sock, LocalBuf::copy_from_slice(&pkt), src)
        .await;
    }
  });
  let resolver = resolver_at(&core, &driver, nameserver, 16);
  exec.block_on(async {
    let mut handle_li = Vec::with_capacity(CALLER_CNT);
    for _ in 0..CALLER_CNT {
      let resolver = resolver.clone();
      handle_li.push(hio_exec::spawn_local(async move {
        resolver.resolve("example.com", QType::A).await
      }));
    }
    for handle in handle_li {
      let addr_li = handle.await.expect("task").expect("lookup");
      assert_eq!(addr_li, addr_list(&[IpAddr::V4(TEST_ADDR)]));
    }
  });
  assert_eq!(cnt.get(), 1);
}

#[test]
fn reclaim_hook_evicts_expired_entry() {
  let (driver, exec, _core) = setup();
  let _guard = exec.enter();
  let cache = DnsCache::with_clock(8, Rc::clone(&driver));
  let key = QueryKey::new("example.com", QType::A).expect("key");
  cache.insert(key.clone(), addr_list(&[IpAddr::V4(TEST_ADDR)]), 1);
  assert_eq!(cache.len(), 1);
  assert!(cache.get(&key).is_some());
  driver.advance_clock(Duration::from_secs(2));
  let stat = exec.ctx().advance_time(driver.now_ns());
  assert!(stat.reclaimed >= 1);
  assert_eq!(cache.len(), 0);
  assert!(cache.get(&key).is_none());
}

#[test]
fn reclaim_hook_holds_no_strong_cache() {
  let (driver, exec, _core) = setup();
  let _guard = exec.enter();
  let cache = DnsCache::with_clock(8, Rc::clone(&driver));
  // The executor stores a strong hook, so the hook itself must hold the cache
  // weakly or the last user handle would never drop.
  assert_eq!(Rc::strong_count(&cache), 1);
  cache.enable_reclaim();
  assert_eq!(Rc::strong_count(&cache), 1);
}

#[test]
fn cache_evicts_least_recently_used() {
  let (driver, _exec, _core) = setup();
  let cache = DnsCache::with_clock(2, Rc::clone(&driver));
  let key_a = QueryKey::new("a.example", QType::A).expect("key");
  let key_b = QueryKey::new("b.example", QType::A).expect("key");
  let key_c = QueryKey::new("c.example", QType::A).expect("key");
  cache.insert(key_a.clone(), addr_list(&[IpAddr::V4(TEST_ADDR)]), 60);
  cache.insert(key_b.clone(), addr_list(&[IpAddr::V4(TEST_ADDR)]), 60);
  assert!(cache.get(&key_a).is_some());
  cache.insert(key_c, addr_list(&[IpAddr::V4(TEST_ADDR)]), 60);
  assert_eq!(cache.len(), 2);
  assert!(cache.get(&key_a).is_some());
  assert!(cache.get(&key_b).is_none());
}

#[test]
fn mixed_case_and_trailing_dot_hit_local_source() {
  let (driver, exec, core) = setup();
  let (sock, nameserver) = bind_udp(&core, SocketAddr::from(([127, 0, 0, 1], 0)));
  let cnt = Rc::new(Cell::new(0));
  let _server = spawn_udp_server(&exec, Rc::clone(&driver), sock, Rc::clone(&cnt), |query| {
    Some(reply_pkt(query, IpAddr::V4(TEST_ADDR), TEST_TTL, false, 0))
  });
  let cfg = DnsCfg::new()
    .with_nameserver_li(vec![nameserver])
    .with_host_map(parse_host_file(
      "203.0.113.5 Local.Example\n203.0.113.6 3com.example\n203.0.113.7 [::1]\n",
    ))
    .with_timeout(Duration::from_secs(5))
    .with_attempt_cnt(1);
  let resolver = Resolver::with_cache(
    core.clone(),
    cfg,
    DnsCache::with_clock(8, Rc::clone(&driver)),
  );
  resolver.cache().insert(
    QueryKey::new("Cached.Example.", QType::A).expect("key"),
    addr_list(&[IpAddr::V4(TEST_ADDR)]),
    TEST_TTL,
  );
  let (local, digit, bracket, cached) = exec
    .block_on(async {
      let local = resolver.resolve("LOCAL.EXAMPLE.", QType::A).await?;
      // A digit-leading name is not an IP literal and must still reach the table.
      let digit = resolver.resolve("3com.example", QType::A).await?;
      // Brackets are not an IP literal either, so the table answers after a
      // failed parse, exactly as before the fast-path guard.
      let bracket = resolver.resolve("[::1]", QType::A).await?;
      let cached = resolver.resolve("CACHED.EXAMPLE.", QType::A).await?;
      Ok::<_, DnsError>((local, digit, bracket, cached))
    })
    .expect("local lookups");
  assert_eq!(
    local,
    addr_list(&[IpAddr::V4(Ipv4Addr::new(203, 0, 113, 5))])
  );
  assert_eq!(
    digit,
    addr_list(&[IpAddr::V4(Ipv4Addr::new(203, 0, 113, 6))])
  );
  assert_eq!(
    bracket,
    addr_list(&[IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7))])
  );
  assert_eq!(cached, addr_list(&[IpAddr::V4(TEST_ADDR)]));
  assert_eq!(cnt.get(), 0);
}

#[test]
fn cache_keeps_a_and_aaaa_slot_apart() {
  let (driver, _exec, _core) = setup();
  let cache = DnsCache::with_clock(8, Rc::clone(&driver));
  let key_a = QueryKey::new("dual.example", QType::A).expect("key");
  let key_aaaa = QueryKey::new("dual.example", QType::Aaaa).expect("key");
  let v4 = IpAddr::V4(TEST_ADDR);
  let v6 = IpAddr::V6(Ipv6Addr::LOCALHOST);
  cache.insert(key_a.clone(), addr_list(&[v4]), TEST_TTL);
  cache.insert(key_aaaa.clone(), addr_list(&[v6]), TEST_TTL);
  assert_eq!(cache.len(), 2);
  assert_eq!(cache.get(&key_a), Some(addr_list(&[v4])));
  assert_eq!(cache.get(&key_aaaa), Some(addr_list(&[v6])));
  let missing = QueryKey::new("other.example", QType::A).expect("key");
  assert!(cache.get(&missing).is_none());
}

#[test]
fn cache_expires_a_and_aaaa_slot_independently() {
  let (driver, _exec, _core) = setup();
  let cache = DnsCache::with_clock(8, Rc::clone(&driver));
  let key_a = QueryKey::new("ttl.example", QType::A).expect("key");
  let key_aaaa = QueryKey::new("ttl.example", QType::Aaaa).expect("key");
  let v6 = IpAddr::V6(Ipv6Addr::LOCALHOST);
  cache.insert(key_a.clone(), addr_list(&[IpAddr::V4(TEST_ADDR)]), 1);
  cache.insert(key_aaaa.clone(), addr_list(&[v6]), TEST_TTL);
  driver.advance_clock(Duration::from_secs(2));
  assert!(cache.get(&key_a).is_none());
  assert_eq!(cache.get(&key_aaaa), Some(addr_list(&[v6])));
  assert_eq!(cache.len(), 1);
}

#[test]
fn evict_expired_drop_only_the_stale_slot() {
  let (driver, _exec, _core) = setup();
  let cache = DnsCache::with_clock(8, Rc::clone(&driver));
  let key_a = QueryKey::new("reclaim.example", QType::A).expect("key");
  let key_aaaa = QueryKey::new("reclaim.example", QType::Aaaa).expect("key");
  let v6 = IpAddr::V6(Ipv6Addr::LOCALHOST);
  cache.insert(key_a.clone(), addr_list(&[IpAddr::V4(TEST_ADDR)]), 1);
  cache.insert(key_aaaa.clone(), addr_list(&[v6]), TEST_TTL);
  driver.advance_clock(Duration::from_secs(2));
  assert_eq!(cache.evict_expired(), 1);
  assert_eq!(cache.len(), 1);
  assert!(cache.get(&key_a).is_none());
  assert_eq!(cache.get(&key_aaaa), Some(addr_list(&[v6])));
}

#[test]
fn cache_evict_one_slot_and_keep_the_other() {
  let (driver, _exec, _core) = setup();
  let cache = DnsCache::with_clock(2, Rc::clone(&driver));
  let key_a = QueryKey::new("lru.example", QType::A).expect("key");
  let key_aaaa = QueryKey::new("lru.example", QType::Aaaa).expect("key");
  let key_other = QueryKey::new("other.example", QType::A).expect("key");
  let v4 = IpAddr::V4(TEST_ADDR);
  let v6 = IpAddr::V6(Ipv6Addr::LOCALHOST);
  cache.insert(key_a.clone(), addr_list(&[v4]), TEST_TTL);
  cache.insert(key_aaaa.clone(), addr_list(&[v6]), TEST_TTL);
  // Refreshing AAAA leaves A as the least recently used slot.
  assert_eq!(cache.get(&key_aaaa), Some(addr_list(&[v6])));
  cache.insert(key_other, addr_list(&[v4]), TEST_TTL);
  assert_eq!(cache.len(), 2);
  assert!(cache.get(&key_a).is_none());
  assert_eq!(cache.get(&key_aaaa), Some(addr_list(&[v6])));
}

#[test]
fn cache_drop_host_key_after_last_slot_left() {
  let (driver, _exec, _core) = setup();
  let cache = DnsCache::with_clock(2, Rc::clone(&driver));
  let key_a = QueryKey::new("gone.example", QType::A).expect("key");
  let key_aaaa = QueryKey::new("gone.example", QType::Aaaa).expect("key");
  let v4 = IpAddr::V4(TEST_ADDR);
  let v6 = IpAddr::V6(Ipv6Addr::LOCALHOST);
  cache.insert(key_a.clone(), addr_list(&[v4]), 1);
  cache.insert(key_aaaa.clone(), addr_list(&[v6]), 1);
  driver.advance_clock(Duration::from_secs(2));
  assert!(cache.get(&key_a).is_none());
  assert!(cache.get(&key_aaaa).is_none());
  assert_eq!(cache.len(), 0);
  assert!(cache.is_empty());
  // The host entry must be reusable after both record types left.
  cache.insert(key_a.clone(), addr_list(&[v4]), TEST_TTL);
  cache.insert(key_aaaa.clone(), addr_list(&[v6]), TEST_TTL);
  assert_eq!(cache.len(), 2);
  assert_eq!(cache.get(&key_a), Some(addr_list(&[v4])));
  assert_eq!(cache.get(&key_aaaa), Some(addr_list(&[v6])));
}

#[test]
fn ip_literal_answer_without_network() {
  let (driver, exec, core) = setup();
  let (sock, nameserver) = bind_udp(&core, SocketAddr::from(([127, 0, 0, 1], 0)));
  let cnt = Rc::new(Cell::new(0));
  let _server = spawn_udp_server(&exec, Rc::clone(&driver), sock, Rc::clone(&cnt), |query| {
    Some(reply_pkt(query, IpAddr::V4(TEST_ADDR), TEST_TTL, false, 0))
  });
  let resolver = resolver_at(&core, &driver, nameserver, 8);
  let (v4, loop_v6, link_v6, doc_v6, mismatch) = exec
    .block_on(async {
      let v4 = resolver.resolve("127.0.0.1", QType::A).await?;
      let loop_v6 = resolver.resolve("::1", QType::Aaaa).await?;
      let link_v6 = resolver.resolve("fe80::1", QType::Aaaa).await?;
      let doc_v6 = resolver.resolve("2001:db8::1", QType::Aaaa).await?;
      let mismatch = resolver.resolve("::1", QType::A).await;
      Ok::<_, DnsError>((v4, loop_v6, link_v6, doc_v6, mismatch))
    })
    .expect("literal lookups");
  assert_eq!(v4, addr_list(&[IpAddr::V4(Ipv4Addr::LOCALHOST)]));
  assert_eq!(loop_v6, addr_list(&[IpAddr::V6(Ipv6Addr::LOCALHOST)]));
  assert_eq!(
    link_v6,
    addr_list(&["fe80::1".parse::<IpAddr>().expect("link literal")])
  );
  assert_eq!(
    doc_v6,
    addr_list(&["2001:db8::1".parse::<IpAddr>().expect("doc literal")])
  );
  assert!(matches!(mismatch, Err(DnsError::NoRecord)));
  assert_eq!(cnt.get(), 0);
}

#[cfg(feature = "tcp")]
fn assert_tcp_fallback<F>(udp_answer: F)
where
  F: Fn(&[u8]) -> Vec<u8> + 'static,
{
  let (driver, exec, core) = setup();
  let (udp_sock, nameserver) = bind_udp(&core, SocketAddr::from(([127, 0, 0, 1], 0)));
  let (listener, _tcp_addr) = bind_tcp(&core, nameserver);
  let udp_cnt = Rc::new(Cell::new(0));
  let tcp_cnt = Rc::new(Cell::new(0));
  let udp_cnt_server = Rc::clone(&udp_cnt);
  let _udp_server = spawn_udp_server(
    &exec,
    Rc::clone(&driver),
    udp_sock,
    udp_cnt_server,
    move |query| Some(udp_answer(query)),
  );
  let tcp_cnt_server = Rc::clone(&tcp_cnt);
  let tcp_driver = Rc::clone(&driver);
  let _tcp_server = exec.spawn(async move {
    loop {
      let (unbound, _peer) = match tcp_driver.tcp_accept_unbound(&listener).await {
        Ok(pair) => pair,
        Err(_) => continue,
      };
      let conn = match tcp_driver.sock_adopt(unbound) {
        Ok(conn) => conn,
        Err(_) => continue,
      };
      let mut size = [0u8; 2];
      if tcp_read_exact(&tcp_driver, &conn, &mut size).await.is_err() {
        continue;
      }
      let mut query = vec![0u8; usize::from(u16::from_be_bytes(size))];
      if tcp_read_exact(&tcp_driver, &conn, &mut query)
        .await
        .is_err()
      {
        continue;
      }
      tcp_cnt_server.set(tcp_cnt_server.get() + 1);
      let reply = reply_pkt(&query, IpAddr::V4(TEST_ADDR), TEST_TTL, false, 0);
      let mut frame = Vec::with_capacity(reply.len() + 2);
      frame.extend_from_slice(&(reply.len() as u16).to_be_bytes());
      frame.extend_from_slice(&reply);
      // Split the length prefix so the client must loop over partial reads.
      let _ = tcp_write_all(&tcp_driver, &conn, &frame[..1]).await;
      sleep(Duration::from_millis(1)).await;
      let _ = tcp_write_all(&tcp_driver, &conn, &frame[1..]).await;
    }
  });
  let resolver = resolver_at(&core, &driver, nameserver, 8);
  let addr_li = exec
    .block_on(async { resolver.resolve_auto("example.com", QType::A).await })
    .expect("fallback lookup");
  assert_eq!(addr_li, addr_list(&[IpAddr::V4(TEST_ADDR)]));
  assert_eq!(udp_cnt.get(), 1);
  assert_eq!(tcp_cnt.get(), 1);
  let cached = exec
    .block_on(async { resolver.resolve_auto("example.com", QType::A).await })
    .expect("cached lookup");
  assert_eq!(cached, addr_li);
  assert_eq!(udp_cnt.get(), 1);
  assert_eq!(tcp_cnt.get(), 1);
}

#[cfg(feature = "tcp")]
#[test]
fn truncated_udp_falls_back_to_tcp() {
  assert_tcp_fallback(|query| reply_pkt(query, IpAddr::V4(TEST_ADDR), 0, true, 0));
}

#[cfg(feature = "tcp")]
#[test]
fn malformed_udp_falls_back_to_tcp() {
  // A datagram the kernel trimmed inside its answer record carries no `TC`
  // bit, so only the failed parse identifies it as a truncated reply.
  assert_tcp_fallback(|query| {
    let full = reply_pkt(query, IpAddr::V4(TEST_ADDR), TEST_TTL, false, 0);
    full[..full.len() - 6].to_vec()
  });
}

#[test]
fn cancelled_leader_leaves_follower_to_query() {
  let (driver, exec, core) = setup();
  let (sock, nameserver) = bind_udp(&core, SocketAddr::from(([127, 0, 0, 1], 0)));
  let question_cnt = Rc::new(Cell::new(0));
  let seen = Rc::new(Cell::new(0));
  let seen_srv = Rc::clone(&seen);
  let _server = spawn_udp_server(
    &exec,
    Rc::clone(&driver),
    sock,
    Rc::clone(&question_cnt),
    move |query| {
      let nth = seen_srv.get();
      seen_srv.set(nth + 1);
      // The first question belongs to the leader cancelled below and is left
      // unanswered; the follower's retried question is answered.
      (nth > 0).then(|| reply_pkt(query, IpAddr::V4(TEST_ADDR), TEST_TTL, false, 0))
    },
  );
  let resolver = resolver_at(&core, &driver, nameserver, 8);
  let out = exec.block_on(async {
    let leader = {
      let resolver = resolver.clone();
      spawn_local(async move { resolver.resolve("example.com", QType::A).await })
    };
    // The leader owns the in-flight slot only once its first question reached
    // the server, so wait for that receipt instead of guessing a delay.
    yield_until(
      || question_cnt.get() > 0,
      "the leader's first question to reach the server",
    )
    .await;
    let follower_started = Rc::new(Cell::new(false));
    let follower = {
      let resolver = resolver.clone();
      let started = Rc::clone(&follower_started);
      spawn_local(async move {
        // Set on the follower's first poll: the lookup below then joins the
        // leader's in-flight slot and parks before this task yields again.
        started.set(true);
        resolver.resolve("example.com", QType::A).await
      })
    };
    yield_until(
      || follower_started.get(),
      "the follower to join the in-flight lookup",
    )
    .await;
    // Cancelling the leader is not a name-server failure: the follower joins the
    // key again, becomes the leader and receives the real answer.
    leader.abort();
    follower.await.expect("join follower")
  });
  assert_eq!(
    out.expect("retried lookup"),
    addr_list(&[IpAddr::V4(TEST_ADDR)])
  );
  // One question from the cancelled leader and one from the follower's retry.
  assert_eq!(question_cnt.get(), 2);
}

#[test]
fn query_udp_ignores_stray_reply_and_fails_over() {
  let (driver, exec, core) = setup();
  let (rogue, _rogue_addr) = bind_udp(&core, SocketAddr::from(([127, 0, 0, 1], 0)));
  let (first, first_ns) = bind_udp(&core, SocketAddr::from(([127, 0, 0, 1], 0)));
  let (second, second_ns) = bind_udp(&core, SocketAddr::from(([127, 0, 0, 1], 0)));
  let first_driver = Rc::clone(&driver);
  let _first = exec.spawn(async move {
    loop {
      let (res, buf) = first_driver
        .udp_recv_from(&first, LocalBufMut::with_cap(MAX_PKT_LEN))
        .await;
      let Ok((n, src)) = res else {
        continue;
      };
      let reply = reply_pkt(
        &buf.as_slice()[..n],
        IpAddr::V4(TEST_ADDR),
        TEST_TTL,
        false,
        0,
      );
      // Same transaction id sent from another socket: the source must be checked.
      let _ = first_driver
        .udp_send_to(&rogue, LocalBuf::copy_from_slice(&reply), src)
        .await;
      // Right socket, wrong transaction id: the id must be checked.
      let mut wrong_id = reply;
      wrong_id[0] ^= 0xFF;
      let _ = first_driver
        .udp_send_to(&first, LocalBuf::copy_from_slice(&wrong_id), src)
        .await;
    }
  });
  let cnt = Rc::new(Cell::new(0));
  let cnt_server = Rc::clone(&cnt);
  let _second = spawn_udp_server(&exec, Rc::clone(&driver), second, cnt_server, |query| {
    Some(reply_pkt(query, IpAddr::V4(TEST_ADDR), TEST_TTL, false, 0))
  });
  let cfg = DnsCfg::new()
    .with_nameserver_li(vec![first_ns, second_ns])
    .with_timeout(Duration::from_millis(50))
    .with_attempt_cnt(1);
  let resolver = Resolver::with_cache(
    core.clone(),
    cfg,
    DnsCache::with_clock(8, Rc::clone(&driver)),
  );
  let start = driver.now_ns();
  let addr_li = exec
    .block_on(async { resolver.resolve("example.com", QType::A).await })
    .expect("failover lookup");
  let elapsed = driver.now_ns().saturating_sub(start);
  assert_eq!(addr_li, addr_list(&[IpAddr::V4(TEST_ADDR)]));
  assert!(
    elapsed >= 50 * NS_PER_MS,
    "the first name server must time out, got {elapsed} ns"
  );
  assert_eq!(cnt.get(), 1);
}

#[test]
fn decode_extracts_aaaa_record() {
  let mut query = [0u8; MAX_PKT_LEN];
  let len = encode_query(&mut query, 0x8888, "example.com", QType::Aaaa).expect("encode");
  let pkt = reply_pkt(
    &query[..len],
    IpAddr::V6(Ipv6Addr::LOCALHOST),
    TEST_TTL,
    false,
    0,
  );
  let reply = decode_reply(&pkt, 0x8888, QType::Aaaa).expect("decode");
  assert!(!reply.truncated);
  assert_eq!(reply.addr_li, addr_list(&[IpAddr::V6(Ipv6Addr::LOCALHOST)]));
  assert_eq!(reply.min_ttl, TEST_TTL);
}

#[test]
fn decode_min_ttl_skips_opt_record() {
  let mut query = [0u8; MAX_PKT_LEN];
  let len = encode_query(&mut query, 0x9999, "example.com", QType::A).expect("encode");
  // Reuse the encoded header and question, then declare three answers.
  let mut pkt = query[..len].to_vec();
  pkt[2..4].copy_from_slice(&reply_flag(false, 0).to_be_bytes());
  pkt[6..8].copy_from_slice(&3u16.to_be_bytes());
  for (ttl, octet) in [(100u32, 1u8), (30u32, 2u8)] {
    pkt.extend_from_slice(&[0xC0, 0x0C]);
    pkt.extend_from_slice(&QType::A.code().to_be_bytes());
    pkt.extend_from_slice(&1u16.to_be_bytes());
    pkt.extend_from_slice(&ttl.to_be_bytes());
    pkt.extend_from_slice(&4u16.to_be_bytes());
    pkt.extend_from_slice(&[192, 0, 2, octet]);
  }
  // EDNS0 pseudo-record: its one-second TTL must not reach `min_ttl`.
  pkt.extend_from_slice(&[0xC0, 0x0C]);
  pkt.extend_from_slice(&41u16.to_be_bytes());
  pkt.extend_from_slice(&4096u16.to_be_bytes());
  pkt.extend_from_slice(&1u32.to_be_bytes());
  pkt.extend_from_slice(&0u16.to_be_bytes());
  let reply = decode_reply(&pkt, 0x9999, QType::A).expect("decode");
  assert_eq!(reply.min_ttl, 30);
  assert_eq!(
    reply.addr_li,
    addr_list(&[
      IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1)),
      IpAddr::V4(Ipv4Addr::new(192, 0, 2, 2)),
    ])
  );
}

#[test]
fn decode_rejects_long_pointer_chain() {
  let mut pkt = Vec::new();
  pkt.extend_from_slice(&0xAAAAu16.to_be_bytes());
  pkt.extend_from_slice(&reply_flag(false, 0).to_be_bytes());
  pkt.extend_from_slice(&0u16.to_be_bytes());
  pkt.extend_from_slice(&2u16.to_be_bytes());
  pkt.extend_from_slice(&0u16.to_be_bytes());
  pkt.extend_from_slice(&0u16.to_be_bytes());
  // First answer: root name and an OPT body that only advances the cursor.
  pkt.push(0);
  pkt.extend_from_slice(&41u16.to_be_bytes());
  pkt.extend_from_slice(&4096u16.to_be_bytes());
  pkt.extend_from_slice(&0u32.to_be_bytes());
  pkt.extend_from_slice(&60u16.to_be_bytes());
  let filler_start = pkt.len();
  pkt.extend_from_slice(&[0u8; 60]);
  // The second answer name is a pointer to the pair just before it, and every
  // following pair does the same, so each hop moves strictly backwards and the
  // hop budget runs out before the chain reaches the root.
  let start = pkt.len();
  pkt.extend_from_slice(&[0, 0]);
  let mut off = start;
  while off >= filler_start + 2 {
    pkt[off] = 0xC0;
    pkt[off + 1] = u8::try_from(off - 2).expect("link offset");
    off -= 2;
  }
  assert!(matches!(
    decode_reply(&pkt, 0xAAAA, QType::A),
    Err(DnsError::PointerLoop)
  ));
}

#[test]
fn multi_dot_name_rejected() {
  let mut pkt = [0u8; MAX_PKT_LEN];
  assert!(matches!(
    encode_query(&mut pkt, 1, "example.com..", QType::A),
    Err(DnsError::InvalidName)
  ));
  assert!(matches!(
    QueryKey::new("example.com..", QType::A),
    Err(DnsError::InvalidName)
  ));
  assert!(encode_query(&mut pkt, 1, "example.com.", QType::A).is_ok());
  assert!(QueryKey::new("example.com.", QType::A).is_ok());
}

#[test]
fn host_map_single_entry_hit_and_other_family_falls_through() {
  let (driver, exec, core) = setup();
  let (sock, nameserver) = bind_udp(&core, SocketAddr::from(([127, 0, 0, 1], 0)));
  let cnt = Rc::new(Cell::new(0));
  let _server = spawn_udp_server(&exec, Rc::clone(&driver), sock, Rc::clone(&cnt), |query| {
    Some(reply_pkt(
      query,
      IpAddr::V6(Ipv6Addr::LOCALHOST),
      TEST_TTL,
      false,
      0,
    ))
  });
  let cfg = DnsCfg::new()
    .with_nameserver_li(vec![nameserver])
    .with_host_map(parse_host_file("203.0.113.5 v4.example\n"))
    .with_timeout(Duration::from_secs(5))
    .with_attempt_cnt(1);
  let resolver = Resolver::with_cache(
    core.clone(),
    cfg,
    DnsCache::with_clock(8, Rc::clone(&driver)),
  );
  let (hit, other) = exec
    .block_on(async {
      let hit = resolver.resolve("v4.example", QType::A).await?;
      assert_eq!(cnt.get(), 0, "a table hit must not reach the network");
      let other = resolver.resolve("v4.example", QType::Aaaa).await?;
      Ok::<_, DnsError>((hit, other))
    })
    .expect("host table lookups");
  assert_eq!(hit, addr_list(&[IpAddr::V4(Ipv4Addr::new(203, 0, 113, 5))]));
  // A table entry of the other family must not answer `AAAA` with its IPv4
  // address; the network answer has to win instead.
  assert_eq!(other, addr_list(&[IpAddr::V6(Ipv6Addr::LOCALHOST)]));
  assert_eq!(cnt.get(), 1);
}

#[cfg(feature = "tcp")]
#[test]
fn resolve_auto_host_map_hit_skips_network() {
  let (driver, exec, core) = setup();
  let (sock, nameserver) = bind_udp(&core, SocketAddr::from(([127, 0, 0, 1], 0)));
  let cnt = Rc::new(Cell::new(0));
  let _server = spawn_udp_server(&exec, Rc::clone(&driver), sock, Rc::clone(&cnt), |query| {
    Some(reply_pkt(
      query,
      IpAddr::V6(Ipv6Addr::LOCALHOST),
      TEST_TTL,
      false,
      0,
    ))
  });
  let cfg = DnsCfg::new()
    .with_nameserver_li(vec![nameserver])
    .with_host_map(parse_host_file("203.0.113.5 v4.example\n"))
    .with_timeout(Duration::from_secs(5))
    .with_attempt_cnt(1);
  let resolver = Resolver::with_cache(
    core.clone(),
    cfg,
    DnsCache::with_clock(8, Rc::clone(&driver)),
  );
  let (hit, other) = exec
    .block_on(async {
      let hit = resolver.resolve_auto("v4.example", QType::A).await?;
      assert_eq!(cnt.get(), 0, "a table hit must not reach the network");
      let other = resolver.resolve_auto("v4.example", QType::Aaaa).await?;
      Ok::<_, DnsError>((hit, other))
    })
    .expect("resolve_auto lookups");
  assert_eq!(hit, addr_list(&[IpAddr::V4(Ipv4Addr::new(203, 0, 113, 5))]));
  assert_eq!(other, addr_list(&[IpAddr::V6(Ipv6Addr::LOCALHOST)]));
  assert_eq!(cnt.get(), 1);
}

#[test]
fn host_map_literal_key_disables_fast_path() {
  let (driver, exec, core) = setup();
  let mut cfg = DnsCfg::new();
  cfg.host_map.insert(
    "198.51.100.7".to_string(),
    addr_list(&[IpAddr::V4(Ipv4Addr::new(203, 0, 113, 9))]),
  );
  let resolver = Resolver::with_cache(
    core.clone(),
    cfg,
    DnsCache::with_clock(8, Rc::clone(&driver)),
  );
  let (v4, v6) = exec
    .block_on(async {
      let v4 = resolver.resolve("198.51.100.7", QType::A).await?;
      let v6 = resolver.resolve("198.51.100.7", QType::Aaaa).await;
      Ok::<_, DnsError>((v4, v6))
    })
    .expect("literal lookups");
  // The literal takes precedence over the table, whose key disables the fast
  // path in the first place.
  assert_eq!(v4, addr_list(&[IpAddr::V4(Ipv4Addr::new(198, 51, 100, 7))]));
  assert!(matches!(v6, Err(DnsError::NoRecord)));
}

#[test]
fn host_map_unnormalized_key_disables_fast_path() {
  let (driver, exec, core) = setup();
  let mut cfg = DnsCfg::new();
  cfg.host_map.insert(
    "Bad.Key.".to_string(),
    addr_list(&[IpAddr::V4(Ipv4Addr::new(203, 0, 113, 8))]),
  );
  // Normalized twin of the same name: the normalizing path folds the query onto
  // this entry, while an exact probe would answer the unnormalized key.
  cfg.host_map.insert(
    "bad.key".to_string(),
    addr_list(&[IpAddr::V4(Ipv4Addr::new(203, 0, 113, 9))]),
  );
  cfg.host_map.insert(
    "good.example".to_string(),
    addr_list(&[IpAddr::V4(Ipv4Addr::new(203, 0, 113, 10))]),
  );
  let resolver = Resolver::with_cache(
    core.clone(),
    cfg,
    DnsCache::with_clock(8, Rc::clone(&driver)),
  );
  exec
    .block_on(async {
      let folded = resolver.resolve("Bad.Key.", QType::A).await?;
      assert_eq!(
        folded,
        addr_list(&[IpAddr::V4(Ipv4Addr::new(203, 0, 113, 9))])
      );
      let hit = resolver.resolve("good.example", QType::A).await?;
      assert_eq!(
        hit,
        addr_list(&[IpAddr::V4(Ipv4Addr::new(203, 0, 113, 10))])
      );
      assert!(matches!(
        resolver.resolve("", QType::A).await,
        Err(DnsError::InvalidName)
      ));
      assert!(matches!(
        resolver.resolve("a..b", QType::A).await,
        Err(DnsError::InvalidName)
      ));
      Ok::<_, DnsError>(())
    })
    .expect("table lookups");
}

#[test]
#[should_panic(expected = "a resolve future is not polled after it completed")]
fn ready_one_future_panics_when_polled_twice() {
  let (driver, _exec, core) = setup();
  let cfg = DnsCfg::new().with_host_map(parse_host_file("127.0.0.9 late.example\n"));
  let resolver = Resolver::with_cache(
    core.clone(),
    cfg,
    DnsCache::with_clock(8, Rc::clone(&driver)),
  );
  let mut fut = pin!(resolver.resolve("late.example", QType::A));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(matches!(fut.as_mut().poll(&mut cx), Poll::Ready(Ok(_))));
  let _ = fut.as_mut().poll(&mut cx);
}

#[test]
fn dns_error_preserves_message_in_std_io() {
  let err = io::Error::from(DnsError::Timeout);
  assert_eq!(err.kind(), io::ErrorKind::TimedOut);
  assert!(err.to_string().contains("DNS query timed out"), "{err}");
}
