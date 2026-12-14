# hio_srv

Server HTTP hio, secara default menyediakan HTTP/1.1, dan dapat mengaktifkan HTTP/2 serta HTTP/3 melalui fitur.

Header permintaan dianalisis in-place di dalam jendela baca, perutean dan middleware digabungkan menjadi tipe generik pada saat kompilasi; respons mendukung penyangga sekali proses maupun pengiriman streaming. Setiap koneksi tetap berada di core yang menerimanya, dan tidak ada `Arc`, kunci, objek `dyn`, atau future yang dibungkus dalam jalur permintaan.

## Fitur utama

- Analisis header permintaan tanpa salinan: nama field dan nilainya berupa rentang byte dalam jendela baca, tanpa disalin menjadi `String`; pemindaian SIMD, tabel token RFC 9110, dan dekode chunked berasal dari `hio_http1`, berbagi kernel keamanan yang sama dengan klien.
- Pencegahan request smuggling yang ketat: menolak koeksistensi `Content-Length` dan `Transfer-Encoding`, panjang yang berulang, obs-fold, karakter kontrol, serta membatasi ukuran dan jumlah field header permintaan.
- Mendukung body permintaan kosong, `Content-Length`, serta `Transfer-Encoding: chunked`, yang semuanya didekode secara seragam menjadi `LocalBuf`.
- `H1Conn` dapat membaca body permintaan ke dalam satu `LocalBuf` atau menghasilkan per blok; jalur `Router` mengumpulkan body permintaan secara lengkap sebelum pendistribusian, sehingga fungsi penanganan selalu menerima konten yang utuh.
- Respons mendukung penyangga sekali proses maupun pengiriman streaming per blok; handle pengiriman streaming berupa `ChunkTx`.
- `StreamBody::deferred` dan `ChunkTx::write_head` mendukung penundaan pengiriman header respons; `ChunkTx::release_head` yang sinkron digunakan oleh penjaga `Drop`, dan keduanya dapat mengimplementasikan penghalang penulisan header di lapisan atas.
- Saat penulisan ke koneksi gagal, saluran segera ditutup, pengiriman `ChunkTx` langsung menghasilkan error sehingga coroutine bisnis dapat segera dibatalkan.
- `Router` generik mendukung `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, dan `layer`.
- Fitur `tls` opsional, menyelesaikan handshake server berdasarkan `hio_tls`.
- Fitur `h2` opsional, menyediakan server HTTP/2: HPACK, multiplexing stream, kontrol aliran, parsing `PRIORITY`, `PING`, `RST_STREAM`, dan `GOAWAY`.
- Fitur `h3` opsional, menyediakan server HTTP/3 berdasarkan `hio_quic`: frame RFC 9114, QPACK RFC 9204, pendengaran dual-stack TCP dan UDP pada port yang sama, serta penemuan `Alt-Svc`. Saat fitur ini dinonaktifkan, tidak ada kode HTTP/3 atau QUIC yang dikompilasi.
- Koneksi TLS didistribusikan berdasarkan ALPN; koneksi teks biasa terlebih dahulu mendeteksi preface koneksi h2c, sedangkan permintaan HTTP/1.1 dapat langsung diserahkan ke parser HTTP/1.1 tanpa menunggu preface.
- Respons streaming HTTP/2 tetap menggunakan `ChunkTx` dan penghalang header tertunda, dengan backpressure kontrol lalu lintas; saat pihak lawan mereset stream, sisi bisnis segera dihentikan.
- Penutupan elegan dilakukan melalui latching Ctrl+C/SIGTERM yang disediakan oleh `hio_signal::ShutdownFlag` dan `watch_ctrl_c`, sambil menunggu koneksi yang sedang berjalan selesai dalam jendela drain.

## Penggunaan

Contoh berikut sesuai dengan `examples/hello.rs`.

```rust
use hio::{Runtime, rt::current_net_core, signal::ShutdownFlag};
use hio_srv::{Response, Router, Server};

fn main() -> hio::IoResult<()> {
  let rt = Runtime::new()?;
  rt.block_on(async {
    let app = Router::new()
      .get("/", || async { Response::ok("hello") })
      .get("/health", || async { Response::ok("ok") });
    Server::on(current_net_core(), "127.0.0.1:8080")?
      .with_shutdown_flag(ShutdownFlag::new())
      .serve(app)
      .await
  })
}
```

Crate ini hanya menyediakan `Server::on` dan `Server::with_listener` yang digerakkan oleh penerimaan eksplisit. `bind` dan `with_ctrl_c` yang secara implisit mengambil runtime saat ini disediakan oleh facade [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), untuk menghindari dependensi terbalik paket protokol terhadap facade.

## Antarmuka

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; parameter endpoint QUIC dan tabel QPACK untuk `serve_h3`, batas koneksi dan timeout semuanya diambil dari `SrvCfg`.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` dan `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; sebelum header tertunda dikirim, `header`, `set_cookie`, dan `set_status` masih dapat dipanggil.
- `Layer` dan `Service`: kontrak middleware, membungkus layanan dalam berdasarkan nilai.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: batas atas header dan badan permintaan, koneksi persisten, timeout baca per satu kali, anggaran total header, jendela drain, dan `with_max_stream_limit`; `with_head_timeout` mengatur anggaran total `head_timeout`, yang masing-masing membatasi jabat tangan TLS, deteksi HTTP/2 teks biasa, preface setelah jabat tangan, serta dari byte header pertama hingga header permintaan lengkap; satu header permintaan HTTP/3 juga tunduk pada anggaran yang sama; penantian idle keep-alive pada koneksi yang sudah terbentuk tetap hanya dibatasi oleh `read_timeout`.
## Tata letak file

- `src/server.rs`: pengikatan, pendengaran, penutupan elegan, dan distribusi protokol `Server`.
- `src/router.rs`, `src/layer.rs`: perutean generik, pencocokan metode, dan lapisan middleware.
- `src/ctx.rs`, `src/body.rs`, `src/http.rs`: tipe publik seperti konteks permintaan, badan permintaan, dan versi HTTP.
- `src/response.rs`, `src/write.rs`: respons terbuffer, `StreamBody`, `ChunkTx`, dan penghalang penulisan header.
- `src/h1/`: koneksi dan tampilan header HTTP/1.1; tata bahasa pembingkaian, pemotongan bidang, dan dekode chunked berasal dari `hio_http1`, sedangkan `scan.rs` hanya mempertahankan spesialisasi sisi server.
- `src/h2/`: koneksi dan tabel aliran HTTP/2; `conn/` dibagi berdasarkan penugasan, frame, siklus hidup, pompa, dan status.
- `src/h3/`: tampilan header dan koroutine penulisan HTTP/3.

## TLS

Setelah fitur `tls` diaktifkan, teruskan `hio_tls::TlsAcceptor` ke `Server::with_tls`. Jika tidak diaktifkan, tidak ada dependensi TLS yang disertakan.

## HTTP/2

Aktifkan fitur `h2`. Konstruksi default tetap hanya menyertakan HTTP/1.1; jika tidak diaktifkan, tidak ada dependensi tambahan.

Koneksi TLS didistribusikan berdasarkan ALPN: jika `h2` dinegosiasikan, masuk ke koneksi HTTP/2; jika `http/1.1` dinegosiasikan atau tidak ada protokol yang dinegosiasikan, masuk ke HTTP/1.1; protokol lain langsung ditutup. Sisi server menggunakan konstanta bawaan untuk mendeklarasikan daftar protokol yang didukung:

```rust
// Konfigurasi sisi server rustls mencantumkan protokol ALPN yang didukung oleh layanan ini.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Koneksi teks biasa akan mendeteksi awalan koneksi HTTP/2, membandingkan byte demi byte, dan berhenti pada ketidakcocokan pertama. Oleh karena itu, permintaan HTTP/1.1 yang pendek tidak perlu menunggu byte berikutnya sebelum diserahkan ke parser HTTP/1.1; byte yang dibaca selama deteksi akan diputar ulang apa adanya ke parser tersebut.

Saat fungsi penanganan membaca `Version::Http2` dalam permintaan HTTP/2, ia tetap menggunakan set `Ctx`, `Router`, `Response`, `StreamBody`, dan `ChunkTx` yang sama. Respons terbuffer dikodekan menjadi satu frame `HEADERS` dan frame `DATA` yang dibatasi oleh kontrol aliran; respons streaming mematuhi penghalang penundaan header sebelum mengirim header, kemudian membagi setiap blok data sesuai ukuran frame pihak lawan serta jendela pengiriman di tingkat koneksi dan aliran. Saat pihak lawan mengirimkan `RST_STREAM`, aliran tersebut segera dihentikan, dan `ChunkTx::send` berikutnya dari sisi bisnis akan mengembalikan `StreamClosed`. `SrvCfg::with_max_stream_limit` mengatur batas atas aliran konkuren yang diumumkan ke luar.

Saat shutdown, koneksi mengirimkan `GOAWAY` yang membawa nomor aliran penolakan pertama, menolak aliran baru, dan menunggu aliran yang sudah diterima selesai; setelah tabel aliran dikosongkan atau jendela pengosongan habis, koneksi ditutup.

## HTTP/3

Aktifkan fitur `h3` untuk terhubung ke transport QUIC dan tumpukan protokol HTTP/3; jika tidak diaktifkan, tidak ada kode HTTP/3 atau QUIC yang disertakan dalam konstruksi.

`Server::serve_h3` mengikat soket UDP pada alamat yang sama dengan pendengar TCP, sekaligus menggerakkan kedua transmisi. Koneksi HTTP/1.1 dan HTTP/2 lewat TCP, koneksi QUIC lewat UDP, dan dikonversi menjadi aliran permintaan HTTP/3. Kedua transmisi berbagi `Router` yang sama, satu saklar shutdown, serta satu set `Ctx`, `Response`, `StreamBody`, dan `ChunkTx`: fungsi handler membaca `Version::Http3`, perilaku lainnya identik sepenuhnya dengan HTTP/1.1 dan HTTP/2. Header respons tertunda dan badan respons streaming tetap memakai barrier penulisan header dan semantik pembatalan yang sama.

Saat salah satu loop berakhir, `serve_h3` menghentikan transmisi lainnya dan mengembalikan error yang menyebabkan berakhirnya. Shutdown normal dan pengurasan QUIC selesai mengembalikan `Ok`.

Konfigurasi TLS QUIC harus mencantumkan `hio_h3::ALPN_H3`. Setelah klien mengetahui endpoint melalui `Alt-Svc`, klien menghubungkan ke port yang sama via UDP.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` dan `Response::with_alt_svc` akan menambahkan `Alt-Svc: h3=":PORT"; ma=86400` pada respons HTTP/1.1, HTTP/2, dan HTTP/3. Jika respons sudah membawa field `alt-svc`, nilai aslinya dipertahankan; jika port bernilai 0, diabaikan. Jika QUIC di-terminate oleh proxy reverse, cukup masukkan port proxy itu sendiri.

Saat klien mengirim `STOP_SENDING` pada aliran respons, koresoutine penulisan HTTP/3 segera dibangunkan. Koresoutine penulisan membuang penerima badan respons, dan panggilan `ChunkTx::send` berikutnya di sisi bisnis langsung mengembalikan `StreamClosed`, sehingga generator RPC streaming tidak perlu menunggu permintaan yang tidak akan pernah selesai.

Selama hot restart, endpoint QUIC membawa nomor generasi dan core dalam DCID yang diterbitkan server. Program eBPF `SK_REUSEPORT` mengembalikan paket short header dari generasi lama ke soket yang memegang kuncinya, sedangkan paket Initial baru mengikuti generasi saat ini. Setelah saklar shutdown dipicu, endpoint lama mengirim `GOAWAY` dengan nomor aliran penolakan pertama, menolak permintaan baru, terus melayani semua aliran yang sudah diterima, dan keluar setelah endpoint terkuras.
