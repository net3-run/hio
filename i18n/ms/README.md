# hio

Masa jalan tak segerak rentas platform dengan satu utas bagi setiap teras dan penggunaan memori rendah, direka khusus untuk enjin storan serta penghantaran rangkaian berbilang laluan.

Setiap teras pelaksanaan menjalankan gelung peristiwa dan kolam memori peribadi secara bebas, menghapuskan operasi atom dan pertikaian kunci pada laluan panas, serta mengembalikan memori fizikal yang terbiar kepada sistem pengendalian secara automatik selepas puncak gelombang keserempakan tinggi reda.

## Penilaian Prestasi

Kompilan natif pada 11 mesin sebenar, diperbandingkan dengan `tokio`, `smol`, `compio`, `monoio` serta pelbagai pustaka saluran, barisan, dan penimbal byte pada mesin yang sama, merangkumi Linux (x86_64, aarch64), macOS dan Windows, dengan jumlah 103 senario yang boleh diperbandingkan. Nispet pecutan purata geometri semua senario ialah ×1.4 (nilai melebihi 1 bermakna hio lebih laju):

| Platform | Bilangan hos | Purata geometri nisbah pecutan |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Asas segerak (×6.6), resolusi nama domain (×4.4), pemasa (×3.8), isyarat (×3) dan terbitan tugas (×2.6) mendahului; saluran, rangkaian dan klien permintaan telah menyamai penanda aras (×1), hanya jadual slot (×0.7) masih ketinggalan. Item penambahbaikan direkodkan dalam [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Ringkasan mengikut kategori, perbandingan senario demi senario dan butiran mengikut mesin boleh didapati dalam [Laporan Penilaian](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md).

## Ciri Teras

- Penjaduan teras tunggal: kepala tugasan kiraan bias 56 bait, cincin sedia tetap 2 KB digandingkan dengan senarai pincang invasi, roda masa berstrata petikan bit 4 KB, memori sentiasa ada teras tunggal kurang 64 KB, dan laluan panas sifar arahan atom.
- Pengambilan semula halaman fizikal yang elastik: jadual slot bitmap dua lapisan untuk halaman mikro 4 KB dan `PagedGenSlab` tanpa predikat digabungkan dengan had generasi monotonik untuk mengelakkan padanan palsu; kolam penimbal penjajaran halaman lima peringkat mengembalikan memori fizikal secara automatik mengikut paras air gelongsor. Apabila digabungkan dengan modul `idle` dalam `hio_tcp`, setiap daripada 20,000 sambungan TCP lengang pada Linux hanya menggunakan 15 bait memori timbunan (jumlah 311.2 KiB; lihat [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) dan [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) untuk butiran).
- Pemacu platform penuh asli: Linux menggunakan `io_uring` secara lalai dalam teras moden (5.1+) dan mengekalkan offload teras, automatik turun ke `epoll` pada teras lama atau kontena terhad, boleh ditentukan melalui `RuntimeBuilder::backend` / `Backend` atau `HIO_LINUX_BACKEND`, dan backend sebenar boleh dipersoalkan melalui `Runtime::backend()`; macOS disesuaikan dengan tahap perkhimatan teras besar/kecil dan petuanan bait peristiwa; Windows mengintegrasikan pengekalan hayat sifar-bait dan gelung I/O tanpa benang. Setiap platform dibungkus secara berasingan dengan penterjemahan terasing.
- Penalaan adaptif platform: semasa pembinaan, mengesan mod kuasa rendah, kuota CPU cgroup dan nod NUMA setempat, secara automatik bertukar kepada menunggu interupsi, mengelakkan benang pengurnaian teras dan mengagihkan gelung kuar pada nod setempat; benang penyekatan diturunkan mengikut platform (tahap perkhimatan latar belakang macOS, EcoQoS Windows, Linux dihadkan kepada set teras kecekapan tenaga), boleh dicacah menggunakan `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Pemotongan keupayaan secara ortogon: asas rangkaian, penghantaran beraliran, datagram, soket domain tempatan, baca/tulis fail, penyelesaian nama domain, penghantaran tersulit dan permintaan hiperteks dipisahkan antara satu sama lain; ciri didayakan mengikut keperluan, sifar overhed kompilasi bagi modul yang tidak didayakan.
- Peminjaman pemilikan tulen: keseluruhan tindanan berdasarkan model sifar salinan bagi peminjaman pemilikan dan tetingkap terurus; aliran tersulit menggunakan penyulitan dan penyahsulitan di tempat tanpa penimbalan berganda serta menyokong penyahmuatan kernel, manakala enjin permintaan menggunakan kunci tapak sebaris dan imbasan vektor selebar kata.

## Struktur Pakej Berlapis

Ruang kerja disusun mengikut lapisan berdasarkan arah kebergantungan: kontrak, tapak asas, asas POSIX, bahagian belakang, penjadualan, domain dan protokol, aplikasi, serta muka depan; terdapat juga kit penilaian rentas masa jalanan. Setiap lapisan hanya bergantung pada lapisan di bawahnya, dan ahlinya boleh dikeluarkan secara bebas.

1. Lapisan kontrak: `hio_trait` (protokol penguraian penimbal, topologi perkakasan, pembangkitan merentas teras dan ciri pemacu ortogonal).
2. Lapisan asas: `hio_slab` (senarai tercampur dan jadual slot mikro-halaman), `hio_buf` (penguraian penuding mentah, penimbal hirisan bukan-atomik, kolam memori lima gred dan penggabung aliran am), `hio_queue` (gelung memori kongsi bebas kunci merentas proses, jadual slot kunci jujukan dan penyegerakan menunggu alamat).
3. Lapisan asas POSIX: `hio_posix` (pembungkus POSIX yang dikongsi oleh backend Linux dan macOS), `hio_linux_sys` (primitif sistem yang dikongsi oleh dua gelung peristiwa Linux), `hio_fsblock` (enjin fail yang menyekat, menjana penerusan pemacu fail menggunakan `fs_driver_impl!`), `hio_reactor` (enjin kesediaan yang dikongsi oleh dua gelung peristiwa POSIX, menjana penerusan pemacu soket menggunakan `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` dan `uds_driver_impl!`).
4. Lapisan backend: `hio_uring` (menyambung terus ke ring `io_uring` tanpa sebarang pembungkus, dengan penunggu multi-shot berkongsi mesin keadaan `multishot`), `hio_linux` (penyesuaian automatik antara `io_uring` dan `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backend ujian kekacauan deterministik sepenuhnya dalam memori `hio_mock` dan backend bare metal `hio_bare`. Pemacu soket dan fail bagi `hio_epoll` serta `hio_mac` dijana oleh makro lapisan asas; hanya gelung peristiwa, handle awam dan panggilan sistem platform dikekalkan.
5. Lapisan penjadualan: `hio_exec` (gelung peristiwa teras-tunggal dan kolam penyekat permulaan lambat), `hio_sync` (primif penyegerakan dalam-dalam stak sifar alokasi timbunan), `hio_mesh` (jejaring saluran merentas teras alokasi lambat mengikut keperluan), `hio_chan` (saluran penyekat dan asinkron bebas kunci).
6. Domain dan lapisan protokol: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls`, dan `hio_req`, serta `hio_http_base` yang dikongsi bersama antara klien dan pelayan (tatabahasa medan, Huffman, dan integer berawalan yang dikongsi oleh HTTP/1.1, HTTP/2, dan HTTP/3), `hio_h2` (HPACK, pengekodan dan penguraian bingkai RFC 9113, serta gerbang penyiaran generasi teras tunggal), dan `hio_http1` (pengimbasan bait kawalan SIMD, jadual token RFC 9110, pemisahan baris medan, tetingkap pramaca, dan penguraian chunked).
7. Lapisan aplikasi: `hio_srv` (pelayan HTTP/1.1, HTTP/2 dan HTTP/3), `hio_srv_mw` (middleware HTTP umum: IP klien dipercayai, CORS, had saiz badan permintaan dan masa permintaan), `hio_restart` (penyerahan pendengaran tanpa gangguan dan pemisahan eBPF), `hio_quic` (penghantaran QUIC), `hio_quic_dcid` (susun atur ID sambungan sasaran QUIC, dikongsi antara timbunan mod pengguna dan penghalaan semula eBPF), `hio_h3` (HTTP/3 dan QPACK), `hio_api_core` (teras RPC icode teras tunggal), `hio_api_cookie` (middleware dan pengekstrak Cookie peranti), `hio_api_captcha` (pengekstrak kelayakan cubaan semula kod pengesahan), `hio_api_gen` (imbasan API tanpa makro dan penjanaan kod), `hio_cert` (cache sijil dinamik teras tunggal) dan `hio_cert_trait` (kontrak pemuatan sijil).
8. Lapisan muka depan: `hio_macro` (makro prosedur tanpa kebergantungan yang menggunakan pustaka standard semata-mata) dan muka depan pemasangan statik peringkat atasan `hio` (nama pakej dan nama pustaka kedua-duanya `hio`; penalaan dalaman dan simbol pendawaian ditutup dengan `#[doc(hidden)]`).
9. Suite evaluasi: `hio_bench` (benchmark prestasi rentang runtime) dan `hio_bench_mem` (bukti memori sambungan kosong dalam proses terasing).

## Penggunaan dan Antara Muka

Pembahagian tugas dan evolusi seni bina, sila rujuk [issue](https://atomgit.com/net3/hio/tree/main/issue). Nama pakej MenMianBao ialah `hio`, dan nama perpustakaan ialah `hio`.

Muka depan mengaktifkan `macro`, `epoll` dan `uring` secara lalai; contoh teras tunggal di bawah memerlukan ciri `req` diaktifkan (secara tersirat membawa masuk `tcp`, `dns`, `tls`, `fs`), manakala contoh berbilang teras memerlukan ciri `tcp` diaktifkan.

Fasad turut mendedahkan `hio::slab` jadual slot am、`hio::http` tatabahasa dan pengekodan/penguraian format wayar、`hio::mock` belakang uji deterministik；implementasi protokol dan ujian boleh digunakan semula secara langsung tanpa perlu menyambung terus ke pakej lapisan bawah。

Contoh pelaksanaan teras tunggal yang paling ringkas:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Cipta klien dan hantar permintaan HTTPS, baca keseluruhan badan respons
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Antara muka mudah

Fasad `hio::tcp` menambah fungsi senang berasaskan teras semasa, elak perlu cipta `NetCore` secara manual:

```rust
#[hio::main]
async fn main() -> std::io::Result<()> {
    let listener = hio::tcp::listen("127.0.0.1:8080")?;
    let stream = hio::tcp::connect_host("example.com", 443).await?;
    // ...
    drop((listener, stream));
    Ok(())
}
```

- `listen` / `listen_reused`: ikat alamat pendengaran pada teras masa larian semasa, yang terakhir mengaktifkan penggunaan semula alamat.
- `connect`: sambung alamat numerik.
- `connect_host` (memerlukan ciri `dns`): sambungan terus kepada literal IP; nama domain diselesaikan secara berselang-seli untuk A/AAAA dan perlumbaan berjarak masa dijalankan untuk setiap alamat, manakala alamat yang rosak atau mati hanya kehilangan sebahagian kecil daripada satu RTT.
- `hio::current_resolver` / `hio::try_current_resolver`: memperoleh penyelesai dalam bebenang untuk teras semasa.

Antara muka mudah untuk penimbal dan sisi fail:

- `hio::buf::ReadRentExt::append(buf)`: baca terus ke kapasiti baki `Vec` dan kembangkan panjang, kembali `Ok(0)` apabila kapasiti baki sifar, tanpa alokasi tengah.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: tulisan bertukar kepada penerima dikongsi, belakang menghantar mengikut penyetempatan tersurat, berbilang tulisan selang tidak bersilang boleh berjalan serentak.

Contoh pendengaran simetri berbilang teras (sifar overhed baris gilir silang teras):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Ikat dan guna semula alamat pendengar
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Terima tetingkap yang diuruskan, kemudian tulis semula seperti asal (`write` menyesuaikan salinan sifar secara automatik mengikut saiz muatan)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
