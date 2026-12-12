[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio'nun TLS katmanı. [rustls](https://docs.rs/rustls)'un tamponsuz durum makinesini doğrudan sürer; herhangi bir `AsyncReadRent + AsyncWriteRent` akışının üzerinde çalışır ve bağlantı başına 16 KB'lık sabit alım/verim tamponu barındırmaz.

Şifreli veri bir tampon havuzu bloğuna okunduktan sonra yerinde rustls'e iletilir; şifresi çözülmüş düz metin doğrudan çağıranın tamponuna yazılır. Blok kullanıldığında anında havuza iade edilir. Boşta bekleyen canlı bağlantılar hiçbir tampon bloğu işgal etmez; kullanıcı modu durum makinesi yaklaşık 1,2 KB'dir.

Linux'ta `ktls` özelliği etkinleştirildiğinde, el sıkışma tamamlanır tamamlanmaz alım/verim anahtarları çekirdeğe devredilir: kayıt koruması sokete taşınır, kullanıcı modu TLS belleği 0'a düşer ve `send_file` gibi sıfır kopyalayıcı göndericiler doğrudan şifrelenmiş bağlantı üzerinde çalışabilir.

## Temel Özellikler

- Tamponsuz durum makinesi: Bağlantı yalnızca rustls durumunu ve anahtar tablosunu saklar; genişleyebilen bir kayıt çift tamponu yoktur.
- Boşta sıfır işgal: Şifreli veri penceresi (`rx_buf`) ve geçici düz metin (`PlainBuf`), iki bağımsız, ihtiyaca göre ayrılan bloktur; her biri boşaldığında veya boşta kaldığında anında `BufPool`'a iade edilir, `live_block_cnt` 0'a döner; şifreli veri penceresi 4 KB'dan başlayarak ihtiyaca göre büyür.
- Kayıt düzeyinde akışkan okuma/yazma: Tek bir okuma/yazma işlemi tek bir kaydı işler; büyük tamponlar otomatik olarak bölünür, küçük tamponlarda kalan düz metin bir sonraki okumaya kadar geçici olarak saklanır.
- Temiz yarı kapatma: Kullanıcı modu yolundaki `shutdown`, önce `close_notify` gönderir ardından alt düzey yazma yönünü kapatır; karşı taraf kapatınca okuma 0 döner, kesinti durumunda `UnexpectedEof` hatası verilir.
- Çekirdek yükleme: `ktls` özelliği altında çekirdek `tls` modülü otomatik olarak tespit edilir; el sıkışma tamamlandığında ve arta kalan veri olmadığında çekirdeğe geçilir; çekirdek desteklemiyorsa kullanıcı modunda sorunsuz kalınır.
- Şeffaf sürücü iletimi: `TlsStream`, `AsDriverSock`'u yönlendirir; `hio_fs::send_file` doğrudan TLS akışına yazabilir.
- ALPN müzakeresi: `alpn_protocol`, el sıkışmada seçilen uygulama protokolünü döndürür; `h2` ve `http/1.1` tek baytlık bir işarete kaydedilir, çekirdek yükleme sonrasında bile okunabilir.
- Tam çift yönlü ayrıştırma: `into_split_with`, çağıranın sağladığı kapanış fonksiyonuna göre bağlantıyı okuma/yazma ikiye böler; her iki taraf aynı TLS durumunu paylaşır, her yön için tek çekirdek kilidi vardır, okuma ve yazma eşzamanlı ilerleyebilir.

## Çekirdek Yükleme Sonrası Semantiği

Kayıt koruması çekirdeğe devredildikten sonra kullanıcı modu artık hiçbir TLS kaydını ayrıştırmaz; bu durum üç farklılık yaratır:

- Eğer taşıma katmanı `TLS_GET_RECORD_TYPE` denetim mesajını (`recvmsg` cmsg) desteklemiyorsa, el sıkışma sonrası denetim kayıtları (ör. TLS 1.3 `NewSessionTicket`, `close_notify`), düz metin olarak dönmek yerine çekirdek okumasını `EIO` ile başarısız kılar. Yükleme sonrası sunucu tarafında karşı düz `recv`/`read` ile okuyorsa `send_tls13_tickets = 0` ayarlanmalıdır.
- Çekirdek aktif olarak `close_notify` gönderemez; yükleme sonrası `shutdown` yalnızca TCP yarı kapatması yapar.
- KeyUpdate ve oturum bileti önbelleği, kullanıcı modu durum makinesiyle birlikte serbest bırakılır; yükleme sonrası bakımı sürdürülmez.

## Modül Yapısı

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ve durum makinesi sürücüsü.
- `src/ktls.rs`: Trafik anahtarlarından `KtlsKey`'e saf Rust dönüşümü ve Linux çekirdeği `tls` üst düzey protokolü algılama.
- `src/error.rs`: `TlsError` ve `io::Error`'a eşleme.
- `examples/tls_echo.rs`: El sıkışma, yankılama ve kapatmanın tam bir demosu.

## Kullanım

İstemci `TlsConnector::connect`, sunucu `TlsAcceptor::accept` kullanır. Her ikisi de `TlsIo` implemente eden herhangi bir akışı kabul eder ve aynı `BufPool`'u paylaşabilir.

Çekirdek yükleme etkinleştirmek için önce anahtar çıkarımı açılmalı, ardından Linux derlemesinde `ktls` özelliği etkinleştirilmelidir:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls yapılandırmasında `alpn_protocols` ayarlandıktan sonra, el sıkışma bitince müzakere sonucu sorgulanabilir:

```rust
let proto = tls.alpn_protocol();
```

## Okuma/Yazma Ayrıştırma

El sıkışma tamamlandıktan sonra `TlsStream` ikiye bölünebilir; okuma ve yazma ayrı ayrı ilerleyebilir:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` yalnızca bir `FnOnce(S) -> (R, W)` kabul eder; bu nedenle TLS katmanı belirli soket türlerine bağımlı değildir, taşımayı ayrıştırabilen herhangi bir kapanış fonksiyonu kullanılabilir.

Her iki yarım, TLS durumunu ve her yön için tek çekirdek kilitlerini paylaşır: şifreli veri okuma yalnızca okuma kilidini işgal eder, kayıt gönderme yalnızca yazma kilidini işgal eder; bir uç ağ beklerken diğer uç hâlâ gönderebilir. Her yarı `is_ktls_offloaded`, `user_tls_size` ve `alpn_protocol` sunar. Ayrıştırma sonrası ALPN, tek baytlık bir önbellekle yanıtlanır; `h2` ve `http/1.1` dışındaki protokoller yalnızca ayrıştırmadan önce `TlsStream` tarafından raporlanır.

Aşağıdaki tam çalıştırılabilir örnek, `examples/tls_echo.rs` dosyasına karşılık gelir:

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
