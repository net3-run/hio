[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio-ի TLS հարթակը։ Այն ուղղակիորեն կառավարում է [rustls](https://docs.rs/rustls) անբուֆերային վիճակների մեքենան, գործում է ցանկացած `AsyncReadRent + AsyncWriteRent` հոսքի վրա և այլև չի պահպանում 16 KB ներգրավված/արտաներգրավված բուֆեր յուրաքանչյուր կապի համար։

Դարձվածագիրը ներգրավվում է բուֆերային պոուլի բլոկ, հետո այն անմիջապես հանձնվում է rustls-ին մշակման համար, և վերծանված բաց տեքստը անմիջապես գրվում է կոչողի բուֆերին. Բլոկն առաջին իսկ առիթով ամբողջությամբ վերադարձվում է պոուլ. Վարքագծային պահպանման կապերը չեն գրանցում որևէ բուֆերային բլոկ, իսկ օգտատերի դիմացկուն վիճակների մեքենան կազմում է մոտ 1.2 KB։

Linux-ում `ktls` հատկությունը ակտիվացնելուց հետո դրական ու դարձվածագրային բանալիները հանձնվում են միջուկին հանդիպման ամբողջացնելուց հետո։ Գրառման պաշտպանությունը տեղափոխվում է շունչի մեջ, օգտատերի դիմացկուն TLS հիշողությունը նվազում է 0-ի, և `send_file` պարագայի զուգացված վերահաղորդիչները կարող են ուղղակիորեն գործել մշակված կապերի վրա։

## Հիմնական բնութագրեր

- Անբուֆերային վիճակների մեքենա։ Կապը պահպանում է միայն rustls-ի վիճակն ու բանալիների տեղեկատուրը, գրառման աճման ենթակա երկուական բուֆեր չունի։
- Վարքագծային զուտ զբաղվածություն։ Դարձվածագրային պատուհանը (`rx_buf`) և ժամանակավոր բաց տեքստը (`PlainBuf`) երկու առանձին բլոկներ են, որոնք ձեռք են բերվում պահանջի համաձայն։ Դրանք անմիջապես վերադարձվում են `BufPool`, երբ դատարկվում են կամ անգործ են դառնում, իսկ `live_block_cnt` վերադառնում է 0-ի. Դարձվածագրային պատուհանը աճում է պահանջի համաձայն՝ սկսած 4 KB-ից։
- Գրառման մակարդակով հոսքային ընթերցում/գրում։ Մեկ գրառումը մշակվում է մեկ ընթերցման/գրման ժամանակ։ Մեծ բուֆերները ավտոմատ կերպով բաժանվում են, իսկ մանր բուֆերների մնացող բաց տեքստը ժամանակավոր պահպանվում է հաջորդ ընթերցման համար։
- Մաքուր կիսականգնում։ Օգտատիրոջ դիմացկուն ուղու `shutdown` առաջ է ուղարկում `close_notify`, այնուհետև անջատում ներքևի գրման ուղղությունը. Պատասխանատուի կողմից անջատելուց հետո ընթերցումը վերադարձնում է 0, իսկ կրճատման դեպքում հայտարարում է `UnexpectedEof`։
- Միջուկային ապաբեռնում։ `ktls` հատկության դեպքում ավտոմատ կերպով գտնվում է միջուկի `tls` մոդուլը, և հանդիպումն ամբողջանալիս ու մնացող տվյալների բացակայության դեպքում անցում է կատարվում միջուկ, իսկ միջուկի անաջատելիության դեպքում անթարթուր կերպով մնում է օգտատիրոջ դիմացկուն։
- Անցանց վարորդ։ `TlsStream` վերահաղորդում է `AsDriverSock`-ը, ինչի շնորհիվ `hio_fs::send_file` կարող է ուղղակիորեն գրվել TLS հոսքի վրա։
- ALPN փոխանակում։ `alpn_protocol` վերադարձնում է հանդիպման ժամանակ ընտրված հավելվածի նախագիծը. `h2` և `http/1.1` պահպանվում են մեկ բայթի նշանի մեջ և կարելի է ընթերցել նույնիսկ միջուկային ապաբեռնելուց հետո։
- Ամբողջական զուգահեռ բաժանում։ `into_split_with` կապը բաժանում է ընթերցման և գրման երկու մասի՝ օգտագործելով կոչողի կողմից տրամադրված փակագիծը, երկու կողմերն էլ ընդհանրապես են TLS վիճակը, ամեն ուղղության համար գործում է մեկ միջուկային դարպաս, ինչի շնորհիվ ընթերցումն ու գրումը կարող են զարգանալ միաժամանակ։

## Միջուկային ապաբեռնելուց հետո սեմանտիկան

Երբ գրառման պաշտպանությունը հանձնվում է միջուկին, օգտատիրոջ դիմացկունը այլև չի վերծանում TLS գրառումներ, ինչի արդյունքում առաջանում են երեք տարբերություն.

- Եթե տեղափոխումը չի պահանջում `TLS_GET_RECORD_TYPE` կառավարման հաղորդագրությունը (`recvmsg` cmsg), հանդիպման հետևյալ գրառումները (օրինակ՝ TLS 1.3-ի `NewSessionTicket`, `close_notify`) առաջացնում են միջուկի ընթերցման ձախողում `EIO` արդյունքով, այլ ոչ թե վերադարձնում են բաց տեքստի տեսքով։ Ապաբեռնված սերվերի դեպքում, եթե պատասխանատուն ընթերցում է կատարում պարզ `recv`/`read` միջոցով, պետք է կարգավորել `send_tls13_tickets = 0`։
- Միջուկը չի կարողանում ակտիվ կերպով ուղարկել `close_notify`։ Ապաբեռնված `shutdown` իրականացնում է միայն TCP կիսականգնում։
- KeyUpdate-ը և փոխանակման թույլտվությունների թղթակիցը միաժամանակ ազատվում են օգտատիրոջ դիմացկուն վիճակների մեքենայի հետ և ապաբեռնելուց հետո չեն պահպանվում։

## Մոդուլի կառուցվածք

- `src/stream.rs`. `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` և վիճակների մեքենայի վարորդը։
- `src/ktls.rs`. Հոսքի բանալիի մի մաքուր Rust վերափոխում `KtlsKey` և Linux միջուկի `tls` վերին մակարդակի նախագծի որոշում։
- `src/error.rs`. `TlsError` և դրա `io::Error` համար կառուցվածքը։
- `examples/tls_echo.rs`. Հանդիպման, հայելային արձագանքի և անջատման ամբողջական ցուցադրություն։

## Կիրառում

Կլիենտն օգտագործում է `TlsConnector::connect`, իսկ սերվերը՝ `TlsAcceptor::accept`։ Երկուսն էլ վերցնում են ցանկացած `TlsIo` իրականացնող հոսք և կարող են ընդհանրապես օգտագործել նույն `BufPool`-ը։

Միջուկային ապաբեռնումն ակտիվացնելու համար առաջ պետք է անջատել բանալիների հանվածքը, այնուհետև ակտիվացնել `ktls` հատկությունը Linux կառուցման ժամանակ.

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

`alpn_protocols` կարգավորելուց հետո rustls կարգավորման մեջ, հանդիպումն ամբողջանալիս կարելի է ստուգել փոխանակման արդյունքը.

```rust
let proto = tls.alpn_protocol();
```

## Ընթերցման և գրման բաժանում

Հանդիպումն ամբողջանալիս `TlsStream`-ը կարելի է բաժանել երկու մասի, որպեսզի ընթերցումն ու գրումը զարգանան առանձին.

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` վերցնում է միայն մեկ `FnOnce(S) -> (R, W)` փակագիծ, հետևաբար TLS հարթակը չի կախված կոնկրետ շունչի տեսակից, և կարող է օգտագործել ցանկացած փակագիծ, որը կարողանում է տեղափոխումը բաժանել։

Երկու մասերն էլ ընդհանրապես են TLS վիճակը և երկու ուղղությունների միջուկային դարպասները. Դարձվածագրի ընթերցումը զբաղեցնում է միայն ընթերցման դարպասը, իսկ գրառման ուղարկումը՝ գրման դարպասը. Մի ծայրի պահանջարկը ցանցի հետ հերթականության մեջ գտնվելիս մյուսն այլև կարող է ուղարկել։ Ամեն մասն առաջարկում է `is_ktls_offloaded`, `user_tls_size` և `alpn_protocol`։ Բաժանելուց հետո ALPN-ին պատասխանում է մեկ բայթի թողարկումը, իսկ `h2` և `http/1.1`-ից դեպի այլ նախագծեր պատասխանվում են միայն բաժանելուց առաջ `TlsStream`-ի կողմից։

Ահա ամբողջական և գործող նմուշը, որը համապատասխանում է `examples/tls_echo.rs`-ին.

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
