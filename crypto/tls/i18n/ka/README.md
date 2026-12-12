[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio-ის TLS ფენა. ის პირდაპირ ამართავს [rustls](https://docs.rs/rustls)-ის ბუფერის გარეშე მდგომარეობის ავტომატს, მუშაობს ნებისმიერ `AsyncReadRent + AsyncWriteRent` ნაკალზე და აღარ ინარჩუნებს 16 KB გაგზავნა-მიღების ბუფერს თითო კავშირისთვის მუდმივად.

დაცული ტექსტი, რომელიც ბუფერის ბაზრის ერთ ბლოკში კითხვდება, ადგილზე rustls-ს გადაეცემა დამუშავებისთვის; დისკრიფტდა ღია ტექსტი პირდაპირ ჩაიწერება მწოდანის ბუფერში; ბლოკი, როგორც კი გამოიყენება, მყისიერად ბაზარში ბრუნდება. აზრზე გათავისუფლებული (keep-alive) კავშირები არავითარ ბუფერის ბლოკს არ იკავებს; მომხმარებლის რეჟიმის მდგომარეობის ავტომატი დაახლ. 1.2 KB-ია.

Linux-ზე `ktls` ფიჩერის ჩართვის შემდეგ, როგორც კი handshake დასრულდება, გაგზავნა-მიღების გასაღებები ბირთვს გადაეცემა: რეკორდის დაცვა სოკეტში გადაიტვირთება, მომხმარებლის რეჟიმის TLS მემაორი 0-ზე ეცლება, `send_file` და სხვა ნულოვანი გადმოწერის გაგზავნელები პირდაპირ შეკრუპტული კავშირისთვის გამოიყენება.

## მთავარი მახასიათობები

- ბუფერის გარეშე მდგომარეობის ავტომატი: კავშირი ინარჩუნებს მხოლოდ rustls-ის მდგომარეობას და გასაღებთა სქემას, ზრდილ რეკორდისორის ბუფერის გარეშე.
- აზრზე ნულოვანი დაკავება: დაცული ტექსტის სარდალი (`rx_buf`) და დროებითი ღია ტექსტი (`PlainBuf`) არიან ორი დამოუკიდებელი, საჭიროების მიხედვით გამოყოფილი ბლოკი; თითოეული, როგორც კი გამოიცლება ან აზრზე იქნება, მყისიერად `BufPool`-ში ბრუნდება, `live_block_cnt` 0-ზებრუნდება; დაცული ტექსტის სარდალი 4 KB-დან საჭიროების მიხედვით იზრდება.
- რეკორდის დონის ნაკლები წაკითხვა-წერა: ერთი წაკითხვა/წერა ერთ რეკორდს დამუშავებს, დიდი ბუფერები ავტომატურად იკვეთება, მცირე ბუფერის ნაშთი ღია ტექსტი შემდეგ წაკითხვამდე დროებით ინახება.
- სუფთა ნახევრად დახურვა: მომხმარებლის რეჟიმის გზის `shutdown` ჯერ `close_notify`-ს გააგზავნის, შემდეგ ძირითადი წერის მიმართულებას დახურავს; მორწმუნებლის დახურვის შემდეგ წაკითხვა 0-ს დააბრუნებს, გაკვეთილობა კი `UnexpectedEof`-ს შეატყობინებს.
- ბირთვში გადატვირთვა: `ktls` ფიჩერის ქვეშ ავტომატურად აფიქსირებს ბირთვის `tls` მოდულს, handshake-ის დასრულებისა და სუფთა მონაცემების არარსებობისას ბირთვში გადართავს; თუ ბირთვი მხარს არ უჭერს, სუსრულოვანად მომხმარებლის რეჟიმში რჩება.
- გამტარი მართვა: `TlsStream` `AsDriverSock`-ს აგზავნის, `hio_fs::send_file` პირდაპირ TLS ნაკალზე შეიძლება ჩაწერა.
- ALPN მოლაპარაკება: `alpn_protocol` handshake-ისას არჩეულ აპლიკაციის პროტოკოლს დააბრუნებს; `h2` და `http/1.1` ერთი ბაითიანი მარკერში ინახება, ბირთვში გადატვირთვის შემდეგაც კითხვადია.
- სრულადუფქტი გაყოფა: `into_split_with` მწოდანის მიერ მიწოდებული ჩაკლოვის მიხედვით კავშირს წაკითხვისა და წერის ნახევრებად ყოფს, ორივე მხარე ერთსა და იმავე TLS მდგომარეობას იგონებს, თითო მიმართულება ერთი ერთი ბირთვის ღიას, წაკითხვაც და წერაც ერთდროოდ პროგრესირებს.

## მნიშვნელობები ბირთვში გადატვირთვის შემდეგ

რეკორდის დაცვის ბირთვს გადაცემის შემდეგ, მომხმარებლის რეჟიმი აღარ ანალიზებს არავითარ TLS რეკორდს, რაც სამ მნიშვნელოვან განსხვავებას ქმნის:

- თუ ტრანსპორტი `TLS_GET_RECORD_TYPE` კონტროლის შეტყობინებას (`recvmsg` cmsg) არ იმარხავს, handshake-ის შემდეგ კონტროლის რეკორდები (მაგ. TLS 1.3 `NewSessionTicket`, `close_notify`) ბირთვში წაკითხვის `EIO`-ით ვერმსყვესას გამოიწვევს, ღია ტექსტად დაბრუნების ნაცვლად. გადატვირთული სერვერისთვის, თუ მორწმუნებელი ჩვეულებრივ `recv`/`read` იკითხვებს, `send_tls13_tickets = 0` უნდა დაიყოს.
- ბირთვი `close_notify`-ს აქტიურად ვერ გააგზავნის, გადატვირთული `shutdown` მხოლოდ TCP-ს ნახევრად დახურვას აკეთებს.
- KeyUpdate და სესიის ბილეთების ბუფერი მომხმარებლის რეჟიმის მდგომარეობის ავტომატთან ერთად ითხოვება, გადატვირთვის შემდეგ აღარ ინარჩუნება.

## მოდულის სტრუქტურა

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` და მდგომარეობის ავტომატის მართვა.
- `src/ktls.rs`: საკომუნიკაციო გასაღებების `KtlsKey`-ში რუტული Rust გარდაქმნა და Linux ბირთვის `tls` მაღალქსტრუქტურული პროტოკოლის გამოჩენა.
- `src/error.rs`: `TlsError` და `io::Error`-ის მათება.
- `examples/tls_echo.rs`: სრული დემონსტრაცია handshake, echo და დახურვის.

## გამოყენება

კლიენტი `TlsConnector::connect`-ს იყენებს, სერვერი `TlsAcceptor::accept`-ს. ორივე ნებისმიერ ნაკალს იღებს, რომელიც `TlsIo`-ს ახორციელებს, და შეუძლიათ ერთსა და იმავე `BufPool`-ი იყოს.

ბირთვში გადატვირთვის ჩასართობისთვის, ჯერ გასაღებთა ამოღება უნდა გაიხსნას, შემდეგ Linux შექმნაში `ktls` ფიჩერი ჩართოთ:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls კონფიგურაციაში `alpn_protocols` დაყენების შემდეგ, handshake-ის დასრულებით მოლაპარაკების შედეგი შეგიძლიათ გამოიკითხოთ:

```rust
let proto = tls.alpn_protocol();
```

## წაკითხვა-წერის გაყოფა

handshake დასრულების შემდეგ `TlsStream` ორ ნახევარად შეიძლება გაიყოს, რომ წაკითხვაც და წერაც დამოუკიდებლად პროგრესირებდნენ:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` მხოლოდ ერთ `FnOnce(S) -> (R, W)`-ს იღებს, ამიტომ TLS ფენა კონკრეტულ სოკეტის ტიპზე არ არის დამოკიდებული, ნებისმიერი ჩაკლო, რომელიც ტრანსპორტს ყოფს, მიღებულია.

ორივე ნახევარი TLS მდგომარეობასა და ორივე მიმართულების ერთი ბირთვის ღიას იგონებს: დაცული ტექსტის წაკითხვა მხოლოდ წაკითხვის ღია იკავებს, რეკორდის გაგზავნა მხოლოდ წერის ღია, ერთი ნაბიჯი ქსელის მოლოდინში იქნება, მეორე მაინც გაგზავნის მქონელია. თითო ნახევარი უზრუნველყოფს `is_ktls_offloaded`, `user_tls_size` და `alpn_protocol`. გაყოფის შემდეგ ALPN ერთი ბაითიანი ბუფერით პასუხობს, `h2`, `http/1.1`-ის გარდა პროტოკოლები მხოლოდ გაყოფამდე `TlsStream` აცხადებს.

ქვემოთ მოცემული სრულად გამოსავალი მაგალითი `examples/tls_echo.rs`-ს შეესაბამება:

```rust
//! Echoes one payload through a TLS listener and a TLS client.
//!
//! The program runs on the deterministic in-memory backend: the certificate is
//! generated in-process, both handshakes are polled by the single-core
//! executor, and the printed payload length is identical on every platform.

#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{error::Error, io, net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncReadRent, AsyncWriteRent, DriverCfg};
use rcgen::{CertifiedKey, generate_simple_self_signed};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};

/// Server name the self-signed certificate carries.
const SERVER_NAME: &str = "localhost";

/// Bytes the client sends and expects back.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Builds the client and server configurations of one self-signed certificate.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let CertifiedKey { cert, signing_key } =
    generate_simple_self_signed(vec![SERVER_NAME.to_string()]).expect("self-signed certificate");
  let cert_der: CertificateDer<'static> = cert.der().clone();
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(signing_key.serialize_der()));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder()
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder()
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), Box<dyn Error>> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let connector = TlsConnector::new(client_cfg);
  let acceptor = TlsAcceptor::new(server_cfg);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    // The server accepts one connection, reads one payload and echoes it back.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // The client closes first; the echo stays readable until then.
      let (res, _end) = tls.read(vec![0u8; 1]).await;
      res?;
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, io::Error>(PAYLOAD_LEN)
    });

    let bound = TcpSock::new_v4(core).set_nodelay(true);
    let stream = bound.connect(addr).await?;
    let mut tls = connector.connect(SERVER_NAME, stream).await?;
    let (res, _sent) = tls.write_all(vec![b'e'; PAYLOAD_LEN]).await;
    res?;
    let (res, echo) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
    res?;
    assert!(
      echo.iter().all(|&byte| byte == b'e'),
      "the echo changed the payload"
    );
    assert!(!tls.is_ktls_offloaded(), "the mock has no kernel offload");
    println!("echoed {} bytes", echo.len());

    // The close notification of the client ends the server read, and the
    // server answers with its own before the transport is closed.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), io::Error>(())
  })?;
  Ok(())
}
```
