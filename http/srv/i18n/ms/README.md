# hio_srv

hio menyediakan pelayan HTTP yang secara lalai menawarkan HTTP/1.1, dan boleh mengaktifkan HTTP/2 serta HTTP/3 melalui ciri-ciri yang tersedia.

Kepala permintaan dihurai secara setempat dalam tetingkap bacaan; penghalaan dan perisian tengah digabungkan semasa masa kompilasi menjadi jenis generik; respons menyokong penimunan sekali gus dan penolakan penstriman. Setiap sambungan kekal pada teras yang menerimanya, dan laluan permintaan tidak mengandungi `Arc`, kunci, objek `dyn`, atau future yang dibungkus.

## Ciri-ciri utama

- Penghuraian kepala permintaan tanpa salinan: nama medan dan nilainya merupakan julat bait dalam tetingkap bacaan, tanpa disalin menjadi `String`; imbasan SIMD, jadual token RFC 9110, dan penyahkodan chunked diperoleh daripada `hio_http1`, berkongsi teras keselamatan yang sama dengan klien.
- Pencegahan penyeludupan permintaan yang ketat: menolak gabungan `Content-Length` dan `Transfer-Encoding`, panjang berulang, obs-fold, serta aksara kawalan; turut mengehadkan saiz dan bilangan medan kepala permintaan.
- Mendukung badan permintaan kosong, `Content-Length`, serta badan `Transfer-Encoding: chunked`, dan menyahkod kesemuanya secara seragam kepada `LocalBuf`.
- `H1Conn` boleh membaca badan permintaan ke dalam satu `LocalBuf`, atau menghasilkannya secara berketul; laluan `Router` akan mengumpulkan badan permintaan yang lengkap sebelum pengagihan, dan fungsi pemprosesan sentiasa menerima kandungan yang lengkap.
- Respons menyokong penimunan sekali gus dan penolakan penstriman berketul; pemegang penghantaran penstriman ialah `ChunkTx`.
- `StreamBody::deferred` dan `ChunkTx::write_head` menyokong penangguhan penghantaran kepala respons; `ChunkTx::release_head` yang segerak digunakan oleh pengawal `Drop`, dan kedua-duanya boleh melaksanakan penghadang penulisan kepala pada lapisan atas.
- Apabila penulisan pada sambungan gagal, saluran ditutup serta-merta; penghantaran `ChunkTx` kemudiannya melaporkan ralat, dan korotin perniagaan boleh dibatalkan dengan segera.
- `Router` generik menyokong `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, dan `layer`.
- Ciri `tls` adalah pilihan; ia menggunakan `hio_tls` untuk melengkapkan jabat tangan pelayan.
- Ciri `h2` adalah pilihan; ia menyediakan pelayan HTTP/2: HPACK, penstriman berganda, kawalan aliran, penghuraian `PRIORITY`, `PING`, `RST_STREAM`, dan `GOAWAY`.
- Ciri `h3` adalah pilihan; ia menyediakan pelayan HTTP/3 berasaskan `hio_quic`: bingkai RFC 9114, QPACK RFC 9204, pendengaran dwi-lapisan TCP dan UDP pada port yang sama, serta penemuan `Alt-Svc`. Apabila ciri ini dimatikan, tiada kod HTTP/3 atau QUIC akan dikompil.
- Sambungan TLS diagihkan mengikut ALPN; sambungan teks biasa terlebih dahulu mengesan prakata sambungan h2c, manakala permintaan HTTP/1.1 boleh diserahkan kepada penghurai HTTP/1.1 tanpa perlu menunggu prakata.
- Respons penstriman HTTP/2 terus menggunakan `ChunkTx` dan penghadang kepala tertangguh, dengan tekanan balik kawalan aliran; apabila pihak lawan menetapkan semula aliran, bahagian perniagaan dihentikan serta-merta.
- Melalui kunci Ctrl+C/SIGTERM yang disediakan oleh `hio_signal::ShutdownFlag` dan `watch_ctrl_c`, sistem ditutup dengan teratur sambil menunggu sambungan yang sedang berjalan tamat dalam tetingkap penyingkiran.

## Penggunaan

Contoh berikut sepadan dengan `examples/hello.rs`.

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

Kotak ini hanya menyediakan `Server::on` dan `Server::with_listener` yang dipacu oleh penerimaan eksplisit. `bind` dan `with_ctrl_c` yang secara implisit mengambil masa jalan semasa disediakan oleh antara muka [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), bagi mengelakkan pakej protokol bergantung secara terbalik pada antara muka tersebut.

## Antara muka

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; titik akhir QUIC dan jadual QPACK bagi `serve_h3` diambil daripada `SrvCfg`, manakala had sambungan dan masa tamat tempoh juga diambil secara seragam daripada `SrvCfg`.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` dan `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; sebelum menghantar kepala secara tertangguh, `header`, `set_cookie`, dan `set_status` masih boleh dipanggil.
- `Layer` dan `Service`: kontrak perisian tengah yang membungkus perisian lapisan dalam mengikut nilai.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: had kepala dan badan permintaan, sambungan jangka panjang, masa tamat tempoh bacaan tunggal, bajet keseluruhan kepala, tetingkap penyingkiran, dan `with_max_stream_limit`; `with_head_timeout` menetapkan bajet keseluruhan `head_timeout`, yang masing-masing mengawal jabat tangan TLS, pengesanan HTTP/2 teks biasa, prakata selepas jabat tangan, serta dari bait kepala pertama hingga kepala permintaan lengkap; satu kepala permintaan HTTP/3 juga tertakluk pada bajet yang sama; masa menunggu lengang keep-alive pada sambungan yang telah diwujudkan masih hanya dikawal oleh `read_timeout`.
## Susun atur fail

- `src/server.rs`: pengikatan `Server`, pendengaran, penutupan teratur, dan pengagihan protokol.
- `src/router.rs`, `src/layer.rs`: penghalaan generik, padanan kaedah, dan lapisan perisian tengah.
- `src/ctx.rs`, `src/body.rs`, `src/http.rs`: jenis umum seperti konteks permintaan, badan permintaan, dan versi HTTP.
- `src/response.rs`, `src/write.rs`: penimbalan respons, `StreamBody`, `ChunkTx`, dan penghadang penulisan pengepala.
- `src/h1/`: sambungan dan paparan kepala HTTP/1.1; tatabahasa pembingkaian, pemotongan medan, dan penyahkodan chunked diperoleh daripada `hio_http1`, manakala `scan.rs` hanya mengekalkan pengkhususan bahagian pelayan.
- `src/h2/`: sambungan dan jadual aliran HTTP/2; `conn/` dipecahkan kepada agihan, bingkai, kitaran hayat, pam, dan keadaan.
- `src/h3/`: paparan kepala dan korut penulisan HTTP/3.

## TLS

Apabila ciri `tls` diaktifkan, hantar `hio_tls::TlsAcceptor` kepada `Server::with_tls`. Jika tidak diaktifkan, kebergantungan TLS tidak disertakan.

## HTTP/2

aktifkan ciri `h2`. Binaan lalai masih hanya mengandungi HTTP/1.1; jika tidak diaktifkan, tiada kebergantungan tambahan ditambah.

Sambungan TLS diagihkan mengikut ALPN: jika `h2` dirunding, sambungan HTTP/2 dimulakan; jika `http/1.1` dirunding atau tiada protokol dirunding, sambungan HTTP/1.1 dimulakan; protokol lain ditutup serta-merta. Pelayan menggunakan pemalar terbina dalam untuk mengisytiharkan senarai protokol yang disokong:

```rust
// Konfigurasi pelayan rustls menyenaraikan protokol ALPN yang disokong oleh perkhidmatan ini.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Sambungan teks biasa akan mengesan prakata sambungan HTTP/2, membandingkan bait demi bait dan berhenti pada ketidakpadanan pertama. Oleh itu, permintaan HTTP/1.1 yang pendek tidak perlu menunggu bait seterusnya sebelum diserahkan kepada penghurai HTTP/1.1; bait yang dibaca semasa pengesanan akan dimainkan semula seadanya kepada penghurai tersebut.

Apabila fungsi pemprosesan membaca `Version::Http2` dalam permintaan HTTP/2, ia terus menggunakan set `Ctx`, `Router`, `Response`, `StreamBody`, dan `ChunkTx` yang sama. Respons yang ditimbal disandikan sebagai satu bingkai `HEADERS` dan bingkai `DATA` yang tertakluk pada kawalan aliran; respons penstriman mematuhi penghadang pengepala tertangguh sebelum menghantar pengepala, kemudian membahagikan setiap blok data mengikut saiz bingkai pihak jauh serta tetingkap penghantaran pada peringkat sambungan dan aliran. Apabila pihak jauh menghantar `RST_STREAM`, aliran tersebut dihentikan serta-merta, dan panggilan `ChunkTx::send` seterusnya dari bahagian perniagaan mengembalikan `StreamClosed`. `SrvCfg::with_max_stream_limit` menetapkan had atas aliran serentak yang dihebahkan kepada luaran.

Semasa penutupan, sambungan menghantar `GOAWAY` yang mengandungi nombor aliran penolakan pertama untuk menolak aliran baharu, sambil menunggu aliran yang telah diterima selesai. Sambungan ditutup selepas jadual aliran dikosongkan atau tetingkap penangguhan tamat tempoh.

## HTTP/3

Apabila ciri `h3` diaktifkan, penghantaran QUIC dan timbunan protokol HTTP/3 dapat disertakan; jika tidak diaktifkan, binaan tidak mengandungi sebarang kod HTTP/3 atau QUIC.

`Server::serve_h3` mengikat soket UDP pada alamat yang sama dengan pendengar TCP, dan memacu kedua-dua jenis penghantaran secara serentak. Sambungan HTTP/1.1 dan HTTP/2 menggunakan TCP, manakala sambungan QUIC menggunakan UDP dan ditukar kepada aliran permintaan HTTP/3. Kedua-dua jenis penghantaran berkongsi `Router` yang sama, suis penutupan yang sama, serta set `Ctx`, `Response`, `StreamBody`, dan `ChunkTx` yang sama: apabila fungsi pemprosesan membaca `Version::Http3`, tingkah laku selebihnya adalah sama sepenuhnya dengan HTTP/1.1 dan HTTP/2. Pengepala respons tertangguh dan badan respons penstriman masih menggunakan penghadang penulisan pengepala serta semantik pembatalan yang sama.

Apabila mana-mana gelung berakhir, `serve_h3` akan menghentikan penghantaran lain dan mengembalikan ralat yang menyebabkan penamatan tersebut. Penutupan normal dan penyelesaian pengosongan QUIC mengembalikan `Ok`.

Konfigurasi TLS untuk QUIC mesti menyenaraikan `hio_h3::ALPN_H3`. Selepas klien mengetahui titik akhir melalui `Alt-Svc`, ia menggunakan UDP untuk menyambung ke port yang sama.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` dan `Response::with_alt_svc` akan menambah `Alt-Svc: h3=":PORT"; ma=86400` kepada respons HTTP/1.1, HTTP/2, dan HTTP/3. Jika respons sudah mempunyai medan `alt-svc`, nilai asalnya dikekalkan; jika port ialah 0, medan tersebut diabaikan. Jika QUIC ditamatkan oleh proksi terbalik, hantar sahaja port proksi itu sendiri.

Apabila klien menghantar `STOP_SENDING` kepada aliran respons, korut penulisan HTTP/3 segera dikejutkan. Korut penulisan akan membuang penerima badan respons, dan panggilan `ChunkTx::send` seterusnya dari bahagian perniagaan akan segera mengembalikan `StreamClosed`, supaya penjana RPC penstriman tidak perlu menunggu permintaan yang tidak akan pernah selesai.

Semasa but semula panas, titik akhir QUIC membawa generasi dan nombor teras dalam DCID yang dikeluarkan oleh pelayan. Program eBPF `SK_REUSEPORT` menghantar semula paket berkepala pendek dari generasi lama kepada soket yang memegang kuncinya, manakala paket Initial baharu mengikut generasi semasa. Selepas suis penutupan dicetuskan, titik akhir lama menghantar `GOAWAY` dengan nombor aliran penolakan pertama untuk menolak permintaan baharu, terus melayani semua aliran yang telah diterima, dan keluar selepas titik akhir selesai mengosongkan semua aliran.
