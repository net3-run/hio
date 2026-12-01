[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio TLS qatlami. U [rustls](https://docs.rs/rustls) buferiz holat mashinasini to'g'ridan-to'gr hayotga keltiradi, istalgan `AsyncReadRent + AsyncWriteRent` oqimi ustida ishlaydi, endi har bir ulanish uchun 16 KB yuborish-olish buferi doimiy joylab qo'yilmaydi.

Shifrlangan ma'lumot bir bufer havuzi blokiga o'qilgandan keyin joyida rustls'ga qayta ishlash uchun topshiriladi, shifrsizlashtirilgan matn to'g'ridan-to'g'ri chaqiruvchi buferiga yoziladi; blok bir marta ishlatilgach darhol havuzga qaytariladi. Bo'sh holda saqlanib turuvchi ulanishlar hech qanday bufer blokini egallamaydi, foydalanuvchi fazosidagi holat mashinasi taxminan 1.2 KB.

Linux'da `ktls` xususiyotini yoqilgach, qo'l-quyboshish yakunlangandagina yuborish-olish kalitlari yadroga topshiriladi: yozuv himoyasi soketga ko'chiriladi, foydalanuvchi fazosidagi TLS xotirasi 0'ga tushadi, `send_file` kabi noldan nusxalash yuborish vositalari to'g'ridan-to'g'ri shifrlangan ulanishga ta'sir qiladi.

## Asosiy xususiyatlar

- Buferiz holat mashinasi: ulanish faqat rustls holatini va kalitlar jadvalini saqlaydi, o'stirish mumkin bo'lgan yozuv ikki tomonlama buferi yo'q.
- Bo'sh holda nol bandlik: shifrlangan ma'lumot oynasi (`rx_buf`) va vaqtincha matn (`PlainBuf`) — ikkita mustaqil, zaruratga qarab ajratiladigan bloklar, har biri bo'shatilganda yoki bo'sh holatga tushganda darhol `BufPool`ga qaytariladi, `live_block_cnt` 0'ga qaytadi; shifrlangan ma'lumot oynasi 4 KB'dan boshlab zaruratga qarab o'sadi.
- Yozuv darajasidagi oqimli o'qish-yozish: har bir o'qish-yozish bitta yozuvni qayta ishlaydi, katta buferlar avtomatik bo'linadi, kichik buferlardagi qolgan matn keyingi o'qishga vaqtincha saqlanadi.
- Toza yarim yopish: foydalanuvchi fazo yo'lidagi `shutdown` avval `close_notify` yuboradi, so'ngra pastki qavatdagi yozish yo'nalishini yopadi; muqobil tomon yopilganda o'qish 0 qaytaradi, kesilishda esa `UnexpectedEof` xatoli chiqadi.
- Yadroga uzatish: `ktls` xususiyoti ostida yadro `tls` moduli avtomatik aniqlanadi, qo'l-quyboshish yakunlangan va qolgan ma'lumot bo'lmasa yadroga o'tiladi; yadro qo'llab-quvvatlamasa uzluksiz foydalanuvchi fazosida qoladi.
- O'tkazish haydovchisi: `TlsStream` `AsDriverSock`'ni uzatadi, `hio_fs::send_file` to'g'ridan-to'g'ri TLS oqimiga yozish mumkin.
- ALPN muzokarasi: `alpn_protocol` qo'l-quyboshishda tanlangan ilova protokolini qaytaradi; `h2` va `http/1.1` bir baytlik belgida saqlanadi, yadroga uzatilgandan keyin ham o'qish mumkin.
- To'liq ikki tomonlama ajratish: `into_split_with` chaqiruvchi taqdim etgan funksiya orqali ulanishni o'qish va yozish yarmiga bo'ladi, ikkala tomon bir xil TLS holatini ulashadi, har bir yo'nalish uchun bitta yadro qulfi mavjud, o'qish va yozish bir vaqtda davom etishi mumkin.

## Yadroga uzatilgandan keyingi semantikasi

Yozuv himoyasi yadroga topshirilgandan so'ng, foydalanuvchi fazosida hech qanday TLS yozuvi tahlil qilinmaydi, bundan uch xil farq kelib chiqadi:

- Agar transport `TLS_GET_RECORD_TYPE` boshqaruv xabarini (`recvmsg` cmsg) qo'llab-quvvatlamasa, qo'l-quyboshishdagi boshqaruv yozuvlari (masalan, TLS 1.3 `NewSessionTicket`, `close_notify`) yadro o'qishini `EIO` bilan xatoga olib keladi, matn sifatida qaytarilmaydi. Yadroga uzatilgandan keyingi serverda muqobil tomon oddiy `recv`/`read` bilan o'qishda `send_tls13_tickets = 0` bo'lishi kerak.
- Yadro faol ravishda `close_notify` yubora olmaydi, yadroga uzatilgandan keyingi `shutdown` faqat TCP yarim yopishni bajaradi.
- KeyUpdate va sessiya tikit keshi foydalanuvchi fazosidagi holat mashinasi bilan birga chiqariladi, yadroga uzatilgandan keyin boshqarilmaydi.

## Modul tuzilishi

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` va holat mashinasi haydovchisi.
- `src/ktls.rs`: oqim kalitlarini `KtlsKey`'ga toza Rust orqali aylantirish, shuningdek Linux yadrosi `tls` yuqori qatlamli protokol aniqlash.
- `src/error.rs`: `TlsError` va `io::Error`'ga moslash.
- `examples/tls_echo.rs`: qo'l-quyboshish, qaytarib ko'rsatish va yopishning to'liq namoyishi.

## Ishlatish

Mijoz `TlsConnector::connect`'dan foydalanadi, server esa `TlsAcceptor::accept`'dan. Ikkalasi ham `TlsIo`'ni amalga oshirgan ixtiyoriy oqimlarni qabul qiladi va bir xil `BufPool`'ni ulashishlari mumkin.

Yadroga uzatishni yoqish uchun avval kalit chiqarishni yoqing, so'ng Linux qurilmasida `ktls` xususiyotini faollashtiring:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls sozlamalarida `alpn_protocols`'ni o'rnating, qo'l-quyboshish yakunlangach muzokara natijasini so'rash mumkin:

```rust
let proto = tls.alpn_protocol();
```

## O'qish va yozishni ajratish

Qo'l-quyboshish yakunlangandan keyin `TlsStream`'ni ikki yarmiga ajratish mumkin, o'qish va yozish bir-biridan mustaqil ravishda davom etsin:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` faqat bitta `FnOnce(S) -> (R, W)` qabul qiladi, shuning uchun TLS qatlami aniq soket tipiga bog'liq emas, transportni ajrata oladigan istalgan funksiya mos.

Ikki yarim TLS holatini va ikkala yo'nalishdagi yadro qulfini ulashadi: shifrlangan ma'lumot o'qish faqat o'qish qulfini egallaydi, yozuv yuborish faqat yozish qulfini egallaydi, bir tomon tarmoqni kutayotganda ikkinchi tomon hali yuborishda. Har bir yarim `is_ktls_offloaded`, `user_tls_size` va `alpn_protocol`'ni taqdim etadi. Ajratilgandan keyingi ALPN bir baytli kesh orqali javob beradi, `h2` va `http/1.1` tashqarisidagi protokollar faqat ajratishdan oldin `TlsStream` tomonidan xabar beriladi.

Quyidagi to'liq ishlaydigan namuna `examples/tls_echo.rs`'ga mos:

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
