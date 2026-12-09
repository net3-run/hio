//! Server-side TLS handshake and request over the deterministic mock transport.

#![cfg(feature = "tls")]

use core::str::from_utf8;
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{net::SocketAddr, rc::Rc};

use hio_api_srv::{Response, Router, Server, SrvCfg};
use hio_buf::{LocalBufMut, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_signal::ShutdownFlag;
use hio_tcp::{TcpListener, TcpStream};
use hio_tls::{TlsAcceptor, TlsConnector, TlsStream};
use hio_trait::{AsyncReadRent, DriverCfg, SignalKind};
use rcgen::{CertifiedKey, generate_simple_self_signed};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};

/// Server name carried by the self-signed certificate.
const SERVER_NAME: &str = "localhost";

/// Wildcard loopback address of the mock fabric.
fn any_addr() -> SocketAddr {
  "127.0.0.1:0".parse().expect("loopback address")
}

/// Builds a client/server configuration pair over a fresh self-signed cert.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let CertifiedKey { cert, signing_key } =
    generate_simple_self_signed(vec![SERVER_NAME.to_string()]).expect("self-signed certificate");
  let cert_der: CertificateDer<'static> = cert.der().clone();
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(signing_key.serialize_der()));
  let mut root = RootCertStore::empty();
  root.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder()
    .with_root_certificates(root)
    .with_no_client_auth();
  let server = ServerConfig::builder()
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

/// Reads until the response head and its declared body are complete.
async fn read_response<S: AsyncReadRent>(io: &mut S) -> Vec<u8> {
  let mut buf = Vec::new();
  loop {
    if let Some(head_end) = buf.windows(4).position(|window| window == b"\r\n\r\n") {
      let head = from_utf8(&buf[..head_end + 4]).expect("head is UTF-8");
      let len = head
        .split("\r\n")
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .map(|(_, val)| val.trim().parse::<usize>().expect("numeric length"))
        .unwrap_or(0);
      if buf.len() >= head_end + 4 + len {
        return buf;
      }
    }
    let chunk = LocalBufMut::with_cap(8192);
    let (res, back) = io.read(chunk).await;
    let cnt = res.expect("tls read");
    assert!(cnt > 0, "connection closed before the response completed");
    buf.extend_from_slice(&back.as_slice()[..cnt]);
  }
}

#[test]
fn tls_handshake_serves_request() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair();
  let addr = any_addr();
  exec.block_on(async move {
    let core = NetCore::new(Rc::clone(&driver));
    let listener = TcpListener::bind(core.clone(), addr).expect("bind");
    let local = listener.local_addr().expect("local address");
    let flag = ShutdownFlag::new();
    let acceptor = TlsAcceptor::new(server_cfg);
    let app = Router::new().get("/tls", || async { Response::ok("secure") });
    let srv = Server::with_listener(listener)
      .cfg(SrvCfg::new())
      .with_tls(acceptor)
      .with_shutdown_flag(flag);
    let task = spawn_local(async move { srv.serve(app).await });

    let tcp = TcpStream::connect(core, local)
      .await
      .expect("client connect");
    let connector = TlsConnector::new(client_cfg);
    let mut tls: TlsStream<TcpStream<MockDriver>> = connector
      .connect(SERVER_NAME, tcp)
      .await
      .expect("client handshake");
    let (res, _) = tls
      .write_all(b"GET /tls HTTP/1.1\r\nHost: x\r\n\r\n".to_vec())
      .await;
    res.expect("tls write");
    let raw = read_response(&mut tls).await;
    let text = from_utf8(&raw).expect("response is UTF-8");
    assert!(text.starts_with("HTTP/1.1 200 OK"), "{text}");
    assert!(text.ends_with("secure"), "{text}");

    driver.inject_signal(SignalKind::Terminate);
    task.await.expect("server task").expect("serve");
  });
}
