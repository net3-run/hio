[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

Lapisan TLS hio. Ia memacu terus mesin keadaan tanpa penimban [rustls](https://docs.rs/rustls), berjalan di atas mana-mana aliran `AsyncReadRent + AsyncWriteRent`, dan tidak lagi mengekalkan penimban hantar-terima 16 KB untuk setiap sambungan.

Mesej terenkripsi dibaca ke dalam blok kolam penimban kemudian dihantar ke rustls untuk diproses di tempat; teks biasa yang dinyahenkripsi ditulis terus ke penimban pemanggil; blok yang kehabisan kapasiti terus dikembalikan ke kolam. Sambungan kekangan langsung yang menganggung tidak menggunakan sebarang blok penimban, mesin keadaan ruang pengguna kira-kira 1.2 KB.

Pada Linux, apabila ciri `ktls` didayakan, kunci hantar-terima diserahkan ke teras sebaik sahaja pertukaran kunci selesai: perlindungan rekod dipindahkan ke soket, memori TLS ruang pengguna menurun kepada 0, penghantar salinan-nol seperti `send_file` boleh bertindak terus ke atas sambungan yang telah terenkripsi.

## Ciri-ciri teras

- Mesin keadaan tanpa penimban: sambungan hanya mengekalkan keadaan dan jadual kunci rustls, tiada penimban dwi-aras rekod yang boleh dikembangkan.
- Penggunaan sifar apabila menganggung: tetingkap terenkripsi (`rx_buf`) dan teks biasa sementara (`PlainBuf`) ialah dua blok permohonan berdasarkan permintaan yang berbeza, masing-masing dikembalikan terus ke `BufPool` apabila kosong atau menganggung, `live_block_cnt` kembali ke 0; tetingkap terenkripsi berkembang dari 4 KB berdasarkan permintaan.
- Baca-tulis strim pada aras rekod: satu operasi baca/tulis memproses satu rekod, penimban besar dipecah secara automatik, sisa teks biasa penimban kecil disimpan sementara ke bacaan seterusnya.
- Tutup separa yang kemas: `shutdown` laluan ruang pengguna menghantar `close_notify` terlebih dahulu sebelum menutup arah tulis lapisan asas; selepas pihak lawan menutup, bacaan mengembalikan 0, pemotongan pula melaporkan `UnexpectedEof`.
- Pelepasan ke teras: di bawah ciri `ktls`, modul `tls` teras dikesan secara automatik, bertukar ke teras apabila pertukaran kunci selesai dan tiada data sisa; jika teras tidak menyokong, kekal di ruang pengguna secara lancar.
- Pemandu telus: `TlsStream` menghantar semula `AsDriverSock`, `hio_fs::send_file` boleh menulis terus ke atas aliran TLS.
- Rundingan ALPN: `alpn_protocol` mengembalikan protokol aplikasi yang dipilih semasa pertukaran kunci; `h2` dan `http/1.1` disimpan sebagai penanda satu bait, masih boleh dibaca selepas pelepasan ke teras.
- Pemisahan dwiaras penuh: `into_split_with` membahagikan sambungan kepada dua bahagian baca dan tulis mengikut fungsi penutup yang dibekalkan oleh pemanggil, kedua-dua bahagian berkongsi satu keadaan TLS yang sama, satu kunci seteras untuk setiap arah, baca dan tulis boleh bergerak serentak.

## Semantik selepas pelepasan ke teras

Selepas perlindungan rekod diserahkan ke teras, ruang pengguna tidak lagi menganalisa sebarang rekod TLS, menghasilkan tiga perbezaan:

- Jika penghantaran tidak menyokong mesej kawalan `TLS_GET_RECORD_TYPE` (cmsg `recvmsg`), rekod kawalan selepas pertukaran kunci (seperti `NewSessionTicket` TLS 1.3, `close_notify`) akan menyebabkan bacaan teras gagal dengan `EIO`, bukan dikembalikan sebagai teks biasa. Pelayan yang dilepaskan, jika pihak lawan membaca menggunakan `recv`/`read` biasa, mesti menetapkan `send_tls13_tickets = 0`.
- Teras tidak boleh menghantar `close_notify` secara proaktif, `shutdown` selepas pelepasan hanya melakukan tutup separa TCP.
- Kemas kini kunci dan kalendar tiket sesi dibebaskan bersama mesin keadaan ruang pengguna, tidak lagi dipelihara selepas pelepasan.

## Struktur modul

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` dan pemandu mesin keadaan.
- `src/ktls.rs`: penukaran Rust tulen daripada kunci aliran kepada `KtlsKey`, serta pengesanan protokol lapisan atas teras Linux `tls`.
- `src/error.rs`: `TlsError` dan pemetaan kepada `io::Error`.
- `examples/tls_echo.rs`: demonstrasi lengkap pertukaran kunci, gema dan penutupan.

## Penggunaan

Peklien menggunakan `TlsConnector::connect`, pelayan menggunakan `TlsAcceptor::accept`. Kedua-dua menerima mana-mana aliran yang melaksanakan `TlsIo`, dan boleh berkongsi `BufPool` yang sama.

Untuk mendayakan pelepasan ke teras, dayakan dahulu pengekstrakan kunci, kemudian dayakan ciri `ktls` dalam binaan Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Setelah menetapkan `alpn_protocols` dalam konfigurasi rustls, hasil rundingan boleh disemak sebaik pertukaran kunci berakhir:

```rust
let proto = tls.alpn_protocol();
```

## Pemisahan baca-tulis

Selepas pertukaran kunci selesai, `TlsStream` boleh dipecah kepada dua bahagian, membolehkan baca dan tulis bergerak secara berasingan:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` hanya menerima satu `FnOnce(S) -> (R, W)`, maka lapisan TLS tidak bergantung kepada jenis soket tertentu, mana-mana fungsi penutup yang mampu membahagikan penghantaran boleh digunakan.

Kedua-dua bahagian berkongsi keadaan TLS dan kunci seteras untuk dua arah: bacaan terenkripsi hanya menduduki kunci baca, penghantaran rekod hanya menduduki kunci tulis, apabila satu hujung menanti rangkaian, hujung yang lain masih boleh menghantar. Setiap bahagian menyediakan `is_ktls_offloaded`, `user_tls_size` dan `alpn_protocol`. ALPN selepas pemisahan dijawab oleh kalendar satu bait, protokol selain `h2` dan `http/1.1` hanya dilaporkan oleh `TlsStream` sebelum pemisahan.

Contoh lengkap boleh laksana di bawah sepadan dengan `examples/tls_echo.rs`:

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
