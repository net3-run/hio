# hio

Runtime asinkron per-core single-thread ber-memori rendah lintas platform, dirancang khusus untuk mesin penyimpanan dan transmisi jaringan multi-jalur.

Tiap core eksekusi menjalankan event loop dan pool memori privat secara independen, menghilangkan operasi atomik dan kontesi lock di jalur panas, serta secara otomatis mengembalikan memori fisik idle ke sistem operasi setelah lonjakan konkurensi tinggi mereda.

## Ciri Utama

- Penjadwalan single-core: header tugas penghitung bias 56 byte, ring siap tetap 2 KB dipasangkan dengan linked list overflow invasif, time wheel hierarkis berbasis bitmap 4 KB, memori resident single-core di bawah 64 KB, nol instruksi atomik di jalur panas.
- Reklaimasi elastis halaman fisik: tabel slot bitmap dua lapis mikro-halaman 4 KB dengan batas bawah generasi monoton untuk mencegah kecocakan palsu, pool buffer selaras halaman lima tier yang secara otomatis mengembalikan memori fisik berdasarkan watermark geser, dan memori user-space untuk 100.000 koneksi idle di bawah 13 MB.
- Driver native lintas platform: Linux pada kernel modern (5.1+) menggunakan `io_uring` secara default dan tetap menyediakan offloading kernel, serta otomatis melakukan fallback ke `epoll` pada kernel lama atau container dengan akses terbatas. Backend dapat ditentukan melalui `RuntimeBuilder::backend` / `Backend` atau `HIO_LINUX_BACKEND`, dan backend aktual dapat dikueri melalui `Runtime::backend()`; macOS menyesuaikan kelas layanan untuk core performa dan efisiensi serta petunjuk jumlah byte pada peristiwa; Windows menggabungkan probe keepalive nol byte dengan ring I/O tanpa thread. Setiap platform dikemas secara terpisah untuk mengisolasi kompilasi.
- Penyetelan adaptif terhadap platform: saat build, sistem mendeteksi kondisi daya rendah, kuota CPU cgroup, dan node lokal NUMA, lalu otomatis beralih ke penantian berbasis interupsi, menghindari thread polling kernel, dan mengalokasikan ring queue di node lokal; thread pemblokiran diturunkan kelasnya sesuai platform (kelas layanan latar belakang di macOS, EcoQoS di Windows, dan pembatasan ke himpunan core efisiensi di Linux), serta dapat ditimpa menggunakan `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, dan `HIO_NO_NUMA_LOCAL`.
- Pemotongan kemampuan ortogonal: fondasi jaringan, transmisi streaming, datagram, socket domain lokal, baca/tulis file, resolusi nama domain, transmisi terenkripsi, dan permintaan hiperteks terdekopel satu sama lain; aktifkan fitur sesuai kebutuhan, modul yang tidak diaktifkan memiliki nol overhead kompilasi.
- Penyewaan kepemilikan murni: seluruh stack didasarkan pada model zero-copy penyewaan kepemilikan dan window terkelola, stream terenkripsi menggunakan enkripsi/dekripsi in-place tanpa buffer ganda dengan dukungan offload kernel, dan engine permintaan memakai kunci situs inline serta pemindaian vektor selebar kata.

## Evaluasi Kinerja

Perbandingan di mesin yang sama dengan `tokio`, `smol`, `compio`, `monoio` serta berbagai pustaka channel, antrean, dan buffer byte di 11 mesin sungguhan, mencakup Linux (x86_64, aarch64), macOS, dan Windows, total 100 skenario yang dapat dibandingkan.

Rasio akselerasi rata-rata geometris relatif terhadap pesaing terbaik (>1 berarti hio lebih cepat):

| Platform | Jumlah Host | Rasio Akselerasi |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Primitif sinkronisasi, resolusi nama domain, sinyal, timer, dan turunan tugas unggul secara signifikan; echo paket kecil jaringan dan tabel slot masih tertinggal. Selisih dan item perbaikan tercatat di [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Ringkasan per kategori, perbandingan per skenario, dan detail per mesin tersedia di [laporan evaluasi](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Struktur Paket Bertingkat

Proyek ini mencakup 31 anggota workspace: 30 crate inti pada enam lapisan dan lapisan dasar POSIX, serta suite evaluasi lintas runtime `hio_bench`.

1. Lapisan kontrak: `hio_trait` (protokol dekomposisi buffer, topologi perangkat keras, wake-up lintas inti, dan trait driver ortogonal).
2. Lapisan fondasi: `hio_slab` (linked list intrusif dan tabel slot halaman mikro), `hio_buf` (dekomposisi pointer mentah, buffer slice nonatomik, pool memori lima tingkat, dan combinator stream umum), `hio_queue` (ring memori bersama lock-free lintas proses, tabel slot seqlock, dan sinkronisasi tunggu berbasis alamat).
3. Lapisan dasar POSIX: `hio_posix` (pembungkus POSIX yang digunakan bersama oleh backend Linux dan macOS), `hio_linux_sys` (primitif sistem yang digunakan bersama oleh dua event loop Linux), `hio_fsblock` (mesin file blocking), `hio_reactor` (mesin kesiapan yang digunakan bersama oleh dua event loop POSIX).
4. Lapisan backend: `hio_uring` (akses langsung tanpa pembungkus ke ring `io_uring`), `hio_linux` (adaptasi otomatis `io_uring` dan `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backend pengujian chaos deterministik murni berbasis memori `hio_mock`, dan backend bare-metal `hio_bare`.
5. Lapisan penjadwalan: `hio_exec` (event loop inti tunggal dan pool pemblokiran yang dimulai secara lazy), `hio_sync` (primitif sinkronisasi inline di stack tanpa alokasi heap), `hio_mesh` (mesh kanal lintas inti dengan alokasi lazy sesuai kebutuhan), `hio_chan` (kanal lock-free blocking dan asinkron).
6. Lapisan domain: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls`, dan `hio_req`.
7. Lapisan fasad: `hio_macro` (makro prosedural murni berbasis pustaka standar dan tanpa dependensi) serta fasad perakitan statis tingkat atas `hio`.
8. Suite evaluasi: `hio_bench` (evaluasi benchmark lintas runtime).

## Penggunaan dan Antarmuka

Pemisahan tugas dan evolusi arsitektur tersedia di [issue](https://atomgit.com/net3/hio/tree/main/issue). Nama paket fasad adalah `hio_runtime`, nama pustakanya adalah `hio`.

Facade secara default hanya mengaktifkan `macro`; contoh single-core di bawah memerlukan fitur `req` (secara implisit menarik `tcp`, `dns`, `tls`, `fs`), contoh multi-core memerlukan fitur `tcp`.

Contoh eksekusi single-core minimalis:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Buat klien dan kirimkan permintaan HTTPS, baca body respons lengkap
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

Contoh mendengarkan simetris multi-core (nol overhead antrean lintas-core):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Bind dan gunakan ulang alamat listen
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Terima via managed window, lalu tulis balik nol-salinan secara utuh
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
