[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

Lapisan TLS hio. Mendorong langsung state machine tanpa buffer [rustls](https://docs.rs/rustls), berjalan di atas stream apa pun `AsyncReadRent + AsyncWriteRent`, tidak lagi mempertahankan buffer kirim-terima 16 KB tetap untuk setiap koneksi.

Setelah ciphertext dibaca ke dalam blok pool buffer, langsung diserahkan ke rustls di tempat untuk diproses; plaintext hasil dekripsi ditulis langsung ke buffer pemanggil; begitu blok terpakai habis, segera dikembalikan ke pool. Koneksi keep-alive idle tidak memakai blok buffer apa pun, state machine user-space sekitar 1.2 KB.

Setelah fitur `ktls` diaktifkan di Linux, begitu handshake selesai, kunci kirim-terima langsung diserahkan ke kernel: proteksi record dipindah ke socket, memori TLS user-space turun menjadi 0, pengirim zero-copy seperti `send_file` dapat langsung bekerja pada koneksi yang sudah terenkripsi.

## Fitur Inti

- State machine tanpa buffer: koneksi hanya mempertahankan state dan tabel kunci rustls, tidak ada dual buffer record yang dapat berkembang.
- Nol okupansi saat idle: jendela ciphertext (`rx_buf`) dan plaintext sementara (`PlainBuf`) adalah dua blok independen yang dialokasikan sesuai kebutuhan, masing-masing langsung dikembalikan ke `BufPool` saat kosong atau idle, `live_block_cnt` kembali ke 0; jendela ciphertext tumbuh dari 4 KB sesuai kebutuhan.
- Baca-tulis streaming level record: satu operasi baca-tulis menangani satu record, buffer besar dipotong otomatis, sisa plaintext dari buffer kecil disimpan sementara hingga pembacaan berikutnya.
- Half-close yang bersih: `shutdown` pada jalur user-space terlebih dahulu mengirim `close_notify` lalu menutup arah tulis bawah; setelah peer menutup, baca mengembalikan 0, pemotongan melaporkan `UnexpectedEof`.
- Offload kernel: di bawah fitur `ktls`, mendeteksi otomatis modul kernel `tls`, beralih ke kernel saat handshake selesai dan tidak ada data sisa; jika kernel tidak mendukung, tetap di user-space secara mulus.
- Driver pass-through: `TlsStream` meneruskan `AsDriverSock`, `hio_fs::send_file` dapat menulis langsung ke stream TLS.
- Negosiasi ALPN: `alpn_protocol` mengembalikan protokol aplikasi yang dipilih saat handshake; `h2` dan `http/1.1` disimpan dalam penanda satu byte, tetap dapat dibaca setelah offload kernel.
- Pemisahan full-duplex: `into_split_with` membagi koneksi menjadi dua belahan baca dan tulis sesuai closure yang disediakan pemanggil, kedua sisi berbagi state TLS yang sama, satu mutex single-core per arah, baca dan tulis dapat maju bersamaan.

## Semantik Setelah Offload Kernel

Setelah proteksi record diserahkan ke kernel, user-space tidak lagi mengurai record TLS apa pun, sehingga muncul tiga perbedaan:

- Jika transport tidak mendukung pesan kontrol `TLS_GET_RECORD_TYPE` (cmsg `recvmsg`), record kontrol setelah handshake (seperti TLS 1.3 `NewSessionTicket`, `close_notify`) akan menyebabkan pembacaan kernel gagal dengan `EIO`, bukan dikembalikan sebagai plaintext. Server yang di-offload, jika peer membaca dengan `recv`/`read` biasa, harus mengatur `send_tls13_tickets = 0`.
- Kernel tidak dapat mengirim `close_notify` secara aktif, `shutdown` setelah offload hanya melakukan half-close TCP.
- KeyUpdate dan cache tiket sesi dilepaskan bersama state machine user-space, tidak lagi dipelihara setelah offload.

## Struktur Modul

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract`, dan penggerak state machine.
- `src/ktls.rs`: konversi kunci traffic ke `KtlsKey` dalam Rust murni, serta deteksi protokol lapisan atas `tls` kernel Linux.
- `src/error.rs`: `TlsError` dan pemetaannya ke `io::Error`.
- `examples/tls_echo.rs`: demo lengkap handshake, echo, dan penutupan.

## Penggunaan

Klien menggunakan `TlsConnector::connect`, server menggunakan `TlsAcceptor::accept`. Keduanya menerima stream apa pun yang mengimplementasikan `TlsIo`, dan dapat berbagi `BufPool` yang sama.

Untuk mengaktifkan offload kernel, pertama aktifkan ekstraksi kunci, lalu aktifkan fitur `ktls` dalam build Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Setelah mengatur `alpn_protocols` dalam konfigurasi rustls, hasil negosiasi dapat dipertanyakan setelah handshake selesai:

```rust
let proto = tls.alpn_protocol();
```

## Pemisahan Baca-Tulis

Setelah handshake selesai, `TlsStream` dapat dipecah menjadi dua belahan agar baca dan tulis masing-masing maju:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` hanya menerima satu `FnOnce(S) -> (R, W)`, sehingga lapisan TLS tidak bergantung pada tipe socket spesifik, closure apa pun yang dapat memecah transport dapat digunakan.

Kedua belahan berbagi state TLS dan mutex single-core untuk dua arah: membaca ciphertext hanya mengunci mutex baca, mengirim record hanya mengunci mutex tulis, saat satu ujung menunggu jaringan, ujung lain tetap dapat mengirim. Setiap belahan menyediakan `is_ktls_offloaded`, `user_tls_size`, dan `alpn_protocol`. ALPN setelah pemisahan dijawab oleh cache satu byte; protokol di luar `h2` dan `http/1.1` hanya dilaporkan oleh `TlsStream` sebelum pemisahan.

Berikut contoh lengkap yang dapat dijalankan sesuai `examples/tls_echo.rs`:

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
