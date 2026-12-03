# hio

Runtime asinkron per-core single-thread ber-memori rendah lintas platform, dirancang khusus untuk mesin penyimpanan dan transmisi jaringan multi-jalur.

Tiap core eksekusi menjalankan event loop dan pool memori privat secara independen, menghilangkan operasi atomik dan kontesi lock di jalur panas, serta secara otomatis mengembalikan memori fisik idle ke sistem operasi setelah lonjakan konkurensi tinggi mereda.

## Evaluasi Kinerja

11 perangkat fisik dikompilasi secara native, dibandingkan di perangkat yang sama dengan `tokio`, `smol`, `compio`, `monoio`, serta berbagai pustaka kanal, antrean, dan buffer byte, mencakup Linux (x86_64, aarch64), macOS, dan Windows, dengan total 103 skenario perbandingan. Rata-rata geometris rasio percepatan seluruh skenario adalah ×1.4 (lebih dari 1 berarti hio lebih cepat):

| Platform | Jumlah host | Rata-rata geometrik rasio percepatan |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Primitif sinkronisasi (×6,6), resolusi nama domain (×4,4), timer (×3,8), sinyal (×3), dan penerbitan tugas (×2,6) memimpin; saluran, jaringan, dan klien permintaan telah menyamai baseline (×1), sementara tabel slot (×0,7) masih tertinggal. Item perbaikan dicatat di [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Ringkasan kategori, perbandingan per skenario, dan rincian per host dapat dilihat di [laporan pengujian](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Ciri Utama

- Penjadwalan single-core: header tugas penghitung bias 56 byte, ring siap tetap 2 KB dipasangkan dengan linked list overflow invasif, time wheel hierarkis berbasis bitmap 4 KB, memori resident single-core di bawah 64 KB, nol instruksi atomik di jalur panas.
- Reklamasi elastis halaman fisik: tabel slot bitmap dua tingkat untuk halaman mikro 4 KB dan `PagedGenSlab` dengan diskriminan nol dipadukan dengan batas bawah generasi monoton untuk mencegah hit palsu; pool buffer sejajar halaman lima tingkat secara otomatis mengembalikan memori fisik berdasarkan watermark geser. Bersama crate independen `hio_idle`, di Linux, 20,000 koneksi TCP idle hanya memakai 15 byte heap per koneksi (total memori heap 311.2 KiB, selengkapnya lihat [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) dan [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Driver native lintas platform: Linux pada kernel modern (5.1+) menggunakan `io_uring` secara default dan tetap menyediakan offloading kernel, serta otomatis melakukan fallback ke `epoll` pada kernel lama atau container dengan akses terbatas. Backend dapat ditentukan melalui `RuntimeBuilder::backend` / `Backend` atau `HIO_LINUX_BACKEND`, dan backend aktual dapat dikueri melalui `Runtime::backend()`; macOS menyesuaikan kelas layanan untuk core performa dan efisiensi serta petunjuk jumlah byte pada peristiwa; Windows menggabungkan probe keepalive nol byte dengan ring I/O tanpa thread. Setiap platform dikemas secara terpisah untuk mengisolasi kompilasi.
- Penyetelan adaptif terhadap platform: saat build, sistem mendeteksi kondisi daya rendah, kuota CPU cgroup, dan node lokal NUMA, lalu otomatis beralih ke penantian berbasis interupsi, menghindari thread polling kernel, dan mengalokasikan ring queue di node lokal; thread pemblokiran diturunkan kelasnya sesuai platform (kelas layanan latar belakang di macOS, EcoQoS di Windows, dan pembatasan ke himpunan core efisiensi di Linux), serta dapat ditimpa menggunakan `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, dan `HIO_NO_NUMA_LOCAL`.
- Pemotongan kemampuan ortogonal: fondasi jaringan, transmisi streaming, datagram, socket domain lokal, baca/tulis file, resolusi nama domain, transmisi terenkripsi, dan permintaan hiperteks terdekopel satu sama lain; aktifkan fitur sesuai kebutuhan, modul yang tidak diaktifkan memiliki nol overhead kompilasi.
- Penyewaan kepemilikan murni: seluruh stack didasarkan pada model zero-copy penyewaan kepemilikan dan window terkelola, stream terenkripsi menggunakan enkripsi/dekripsi in-place tanpa buffer ganda dengan dukungan offload kernel, dan engine permintaan memakai kunci situs inline serta pemindaian vektor selebar kata.

## Struktur Paket Bertingkat

Proyek ini mencakup 33 anggota workspace: 30 crate inti dibagi ke dalam tujuh kelompok, yaitu kontrak, landasan, basis POSIX, backend, penjadwalan, domain, dan fasad; selain itu terdapat suite evaluasi lintas runtime `hio_bench`, benchmark perbandingan memori idle independen `hio_bench_mem`, dan paket adaptor Ctrl+C `hio_ctrl_c`.

1. Lapisan kontrak: `hio_trait` (protokol dekomposisi buffer, topologi perangkat keras, wake-up lintas inti, dan trait driver ortogonal).
2. Lapisan fondasi: `hio_slab` (linked list intrusif dan tabel slot halaman mikro), `hio_buf` (dekomposisi pointer mentah, buffer slice nonatomik, pool memori lima tingkat, dan combinator stream umum), `hio_queue` (ring memori bersama lock-free lintas proses, tabel slot seqlock, dan sinkronisasi tunggu berbasis alamat).
3. Lapisan dasar POSIX: `hio_posix` (pembungkus POSIX yang digunakan bersama oleh backend Linux dan macOS), `hio_linux_sys` (primitif sistem yang digunakan bersama oleh dua event loop Linux), `hio_fsblock` (mesin berkas blocking yang menghasilkan penerusan driver berkas dengan `fs_driver_impl!`), `hio_reactor` (mesin readiness yang digunakan bersama oleh dua event loop POSIX, menghasilkan penerusan driver soket dengan `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`, dan `uds_driver_impl!`).
4. Lapisan backend: `hio_uring` (terhubung langsung ke ring `io_uring` tanpa pembungkus, dengan waiter multi-shot yang menggunakan state machine `multishot` secara bersama), `hio_linux` (adaptasi otomatis `io_uring` dan `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backend pengujian chaos deterministik sepenuhnya di memori `hio_mock`, serta backend bare-metal `hio_bare`. Driver soket dan berkas `hio_epoll` serta `hio_mac` dihasilkan oleh makro lapisan dasar; hanya event loop, handle publik, dan system call platform yang dipertahankan.
5. Lapisan penjadwalan: `hio_exec` (event loop inti tunggal dan pool pemblokiran yang dimulai secara lazy), `hio_sync` (primitif sinkronisasi inline di stack tanpa alokasi heap), `hio_mesh` (mesh kanal lintas inti dengan alokasi lazy sesuai kebutuhan), `hio_chan` (kanal lock-free blocking dan asinkron).
6. Lapisan domain: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls`, dan `hio_req`.
7. Lapisan fasad: `hio_macro` (makro prosedural tanpa dependensi yang hanya menggunakan pustaka standar) dan fasad perakitan statis tingkat atas `hio` (nama paket dan nama pustaka sama-sama `hio`, simbol penyetelan dan pengkabelan internal disembunyikan melalui `#[doc(hidden)]`, serta fitur `idle-poll` hanya dipertahankan di lapisan fasad ini).
8. Lapisan adaptasi: `hio_ctrl_c` (latch polling `Ctrl+C` di atas fasad, bergantung pada fitur `signal` dari `hio`)。
9. Suite evaluasi: `hio_bench` (benchmark performa lintas runtime) dan `hio_bench_mem` (pembuktian memori koneksi idle dengan proses terisolasi).

## Penggunaan dan Antarmuka

Pemecahan tugas dan evolusi arsitektur dapat dilihat di [issue](https://atomgit.com/net3/hio/tree/main/issue). Paket fasad memiliki nama paket `hio` dan nama pustaka `hio`.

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

### Endpoint Baru

Fasade `hio::tcp` menambahkan fungsi praktis berbasis inti saat ini, sehingga tidak perlu membuat `NetCore` secara manual:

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

- `listen` / `listen_reused`: mengikat alamat listen di inti runtime saat ini; yang kedua mengaktifkan reuse alamat.
- `connect`: mengkoneksikan ke alamat numerik.
- `connect_host`: IP literal terhubung langsung; nama domain di-resolve dengan pola A/AAAA bergantian dan setiap alamat dihubungkan secara race staggered, sehingga keluarga rusak atau alamat mati hanya kehilangan pecahan kecil satu RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: mengambil resolver thread-local di inti saat ini.

Sisi buffer dan file menambahkan dua antarmuka baru:

- `hio::buf::ReadRentExt::append(buf)`: membaca langsung ke sisa kapasitas `Vec` dan memperpanjang panjangnya; jika sisa kapasitas nol, mengembalikan `Ok(0)` tanpa alokasi perantara.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: tulis terarah diubah menjadi penerima bersama; backend mengonfirmasi berdasarkan offset eksplisit, sehingga beberapa tulis pada interval yang tidak saling berpotongan dapat berjalan simultan.

Polling `Ctrl+C` / `SIGTERM` lihat crate terpisah [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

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
