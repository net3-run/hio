[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio-nun TLS qatı. O, [rustls](https://docs.rs/rustls)-in buferlənməməmiş vəziyyət maşınını birbaşa idarə edir, istənilən `AsyncReadRent + AsyncWriteRent` axını üzərində işləyir və daha heç bir bağlantı üçün daimi 16 KB göndərmə/qəbul buferi saxlanmır.

Şifrəli məlumat bir bufer havuzu bloquna oxunandan sonra orada rustls-ə işlənmək üçün təhvil verilir, şifrədən çıxarılmış düz mətn isə birbaşa çağırıcının buferinə yazılır; blok tükənəndə dərhal havuza qaytarılır. Boşda gözləyən saxlama bağlantıları heç bir bufer bloqu tələb etmir, istifadəçi qatındakı vəziyyət maşını təxminən 1.2 KB təşkil edir.

Linux-da `ktls` xüsusiyyəti aşılandıqda, əl sıxma tamamlandıqda göndərmə/qəbul açarları dərhal kernelə ötürülür: qeyd mühafizəsi socket-ə köçürülür, istifadəçi qatındakı TLS yaddaş 0-ə düşür və `send_file` kimi sıfır-kopi göndəricilər birbaşa şifrələnmiş bağlantı üzərində işləyə bilir.

## Əsas xüsusiyyətlər

- Buferlənməməmiş vəziyyət maşını: bağlantı yalnız rustls-in vəziyyətini və açar cədvəlini saxlayır, arta bilən qeyd ikibuferi yoxdur.
- Boşda sıfır zəng: şifrəli pəncərə (`rx_buf`) və müvəqqəti düz mətn (`PlainBuf`) iki müstəqil, tələb olunduqda ayrı-ayrılıqda əldə olunan bloqdur; hər biri boşaldıqda və ya boşda olduqda dərhal `BufPool`-a qaytarılır, `live_block_cnt` 0-a düşür; şifrəli pəncərə 4 KB-dan başlayaraq tələbə uyğun artar.
- Qeyd səviyyəli axın oxuma/göndərmə: hər oxuma/göndərmə əməliyyatı bir qeydi işləyir, böyük buferlər avtomatik bölünür, kiçik buferin qalan düz mətni növbəti oxuma üçün müvəqqəti saxlanılır.
- Təmiz yarım bağlanma: istifadəçi qatı yolundakı `shutdown` əvvəlcə `close_notify` göndərir, sonra isə alt yazma istiqamətini bağlayır; qarşı tərəf bağladıqda oxuma 0 qaytarır, kəsilmədə isə `UnexpectedEof` xətası verilir.
- Kernelə ötürmə: `ktls` xüsusiyyəti altında kernelin `tls` modulu avtomatik aşkarlanır, əl sıxma tamamlandıqda və qalan məlumat olmadığı zaman kernelə keçid edilir; kernel dəstəkləməsə, istifadəçi qatında seysiz qalınır.
- Geçirimli sürücü: `TlsStream` `AsDriverSock`-u yönləndirir, `hio_fs::send_file` birbaşa TLS axınına yazıla bilər.
- ALPN danışıq: `alpn_protocol` əl sıxma zamanı seçilən tətbiq prokolunu qaytarır; `h2` və `http/1.1` bir bayt işarəsi kimi saxlanılır, kernelə ötürüldükdən sonra da oxuna bilər.
- İkiyönlü tam bölmə: `into_split_with` çağırıcının təmin etdiyi qapanan funksiyaya əsasən bağlantını oxuma və yazma yarılarına bölür, hər iki tərəf eyni TLS vəziyyətini paylaşır, hər istiqamət üçün tək yadrad qapısı istifadə olunur, oxuma və yazma eyni anda irəliləyə bilər.

## Kernelə ötürüldükdən sonra məna

Qeyd mühafizəsi kernelə ötürüldükdən sonra istifadəçi qatı heç bir TLS qeydini ayrışdırmır, bu üç fərqliyət yaradır:

- Ötürmə `TLS_GET_RECORD_TYPE` idarəetmə mesajını (`recvmsg` cmsg) dəstəkləməsə, əl sıxmadan sonrakı idarəetmə qeydləri (məs., TLS 1.3 `NewSessionTicket`, `close_notify`) kernel oxumasını düz mətn kimi qaytarmaq əvəzinə `EIO` ilə uğursuz olmağa səbəb olar. Ötürülmüş server üçün qarşı tərəf adi `recv`/`read` ilə oxuma edərsə, `send_tls13_tickets = 0` təyin edilməlidir.
- Kernel aktiv şəkildə `close_notify` göndərə bilmir, ötürülmüş `shutdown` yalnız TCP yarım bağlanmasını edir.
- KeyUpdate və sessiya bileti keş istifadəçi qatı vəziyyət maşını ilə birlikdə buraxılır, ötürüldükdən sonra qorunmur.

## Modul strukturu

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` və vəziyyət maşını sürücüsü.
- `src/ktls.rs`: axım açarlarının `KtlsKey`-ə saf Rust çevirməsi və Linux kernelinin `tls` yuxarı protokol aşkarlaması.
- `src/error.rs`: `TlsError` və onun `io::Error`-ə uyğunluğu.
- `examples/tls_echo.rs`: əl sıxma, əks vermə və bağlanmanın tam nümayişi.

## İstifadə

Müştəri `TlsConnector::connect` istifadə edir, server isə `TlsAcceptor::accept` istifadə edir. İkisi də istənilən `TlsIo` tətbiq edən axını qəbul edir və eyni `BufPool`-u paylaşa bilər.

Kernel ötürməsini aktivləşdirmək üçün əvvəlcə açar çıxarılmasını açaq, sonra Linux qurmasında `ktls` xüsusiyyətini aktivləşdirin:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls konfiqurasiyasında `alpn_protocols` təyin edildikdən sonra, əl sıxma bitdikdə danışıq nəticəsini soruşa bilərsiniz:

```rust
let proto = tls.alpn_protocol();
```

## Oxuma/yazma bölgüsü

Əl sıxma tamamlandıqda `TlsStream`-i iki yarına bölmək olar, oxuma və yazma hər biri öz istiqamətində irəliləs:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` yalnız bir `FnOnce(S) -> (R, W)` qəbul edir, beləliklə TLS qatı konkret socket tiplindən asılı deyil, istənilən ötürməni bölməkdə qorunan qapanan funksiya uyğundur.

İki yarın eyni TLS vəziyyətini və hər iki istiqamət üçün tək yadrad qapısını paylaşır: şifrəli oxuma yalnız oxuma qapısını işğal edir, qeyd göndəriş yalnız yazma qapısını işğal edir, bir tərəf şəbəkəni gözləyəndə digər tərəf hələ də göndərə bilər. Hər yarın `is_ktls_offloaded`, `user_tls_size` və `alpn_protocol` təqdim edir. Bölmədən sonra ALPN bir bayt keş ilə cavab verilir, `h2` və `http/1.1`-dən başqa protokollar yalnız bölmədən əvvəl `TlsStream` tərəfindən qeydə alınır.

Aşağıdakı tam işlək nümunə `examples/tls_echo.rs`-ə uyğundur:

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
