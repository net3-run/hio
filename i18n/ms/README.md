# hio

Masa jalan tak segerak rentas platform dengan satu utas bagi setiap teras dan penggunaan memori rendah, direka khusus untuk enjin storan serta penghantaran rangkaian berbilang laluan.

Setiap teras pelaksanaan menjalankan gelung peristiwa dan kolam memori peribadi secara bebas, menghapuskan operasi atom dan pertikaian kunci pada laluan panas, serta mengembalikan memori fizikal yang terbiar kepada sistem pengendalian secara automatik selepas puncak gelombang keserempakan tinggi reda.

## Ciri Teras

- Penjaduan teras tunggal: kepala tugasan kiraan bias 56 bait, cincin sedia tetap 2 KB digandingkan dengan senarai pincang invasi, roda masa berstrata petikan bit 4 KB, memori sentiasa ada teras tunggal kurang 64 KB, dan laluan panas sifar arahan atom.
- Pemulihan elastik halaman fizikal: jadual slot peta bit dua peringkat mikrohalaman 4 KB dengan batas bawah generasi monoton bagi mengelakkan padanan palsu, kolam penimbal selaras halaman lima tahap memulangkan memori fizikal secara automatik mengikut paras air gelongsor, penggunaan memori ruang pengguna bagi 100,000 sambungan terbiar di bawah 13 MB.
- Pemacu platform penuh asli: Linux menggunakan `io_uring` secara lalai dalam teras moden (5.1+) dan mengekalkan offload teras, automatik turun ke `epoll` pada teras lama atau kontena terhad, boleh ditentukan melalui `RuntimeBuilder::backend` / `Backend` atau `HIO_LINUX_BACKEND`, dan backend sebenar boleh dipersoalkan melalui `Runtime::backend()`; macOS disesuaikan dengan tahap perkhimatan teras besar/kecil dan petuanan bait peristiwa; Windows mengintegrasikan pengekalan hayat sifar-bait dan gelung I/O tanpa benang. Setiap platform dibungkus secara berasingan dengan penterjemahan terasing.
- Penalaan adaptif platform: semasa pembinaan, mengesan mod kuasa rendah, kuota CPU cgroup dan nod NUMA setempat, secara automatik bertukar kepada menunggu interupsi, mengelakkan benang pengurnaian teras dan mengagihkan gelung kuar pada nod setempat; benang penyekatan diturunkan mengikut platform (tahap perkhimatan latar belakang macOS, EcoQoS Windows, Linux dihadkan kepada set teras kecekapan tenaga), boleh dicacah menggunakan `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Pemotongan keupayaan secara ortogon: asas rangkaian, penghantaran beraliran, datagram, soket domain tempatan, baca/tulis fail, penyelesaian nama domain, penghantaran tersulit dan permintaan hiperteks dipisahkan antara satu sama lain; ciri didayakan mengikut keperluan, sifar overhed kompilasi bagi modul yang tidak didayakan.
- Peminjaman pemilikan tulen: keseluruhan tindanan berdasarkan model sifar salinan bagi peminjaman pemilikan dan tetingkap terurus; aliran tersulit menggunakan penyulitan dan penyahsulitan di tempat tanpa penimbalan berganda serta menyokong penyahmuatan kernel, manakala enjin permintaan menggunakan kunci tapak sebaris dan imbasan vektor selebar kata.

## Penilaian Prestasi

Berdasarkan perbandingan bersebelahan dengan `tokio`, `smol`, `compio`, `monoio` serta pelbagai perpustakaan salur, barisan gilir, dan penamat byte pada 11 mesin sebenar, meliputi Linux (x86_64, aarch64), macOS dan Windows, dengan 100 senario boleh diperbandingkan.

Nisbah pecutan purata geometri berbanding pesaing terbaik (nilai > 1 bermakna hio lebih pantas):

| Platform | Bil. mesin | Nisbah pecutan |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Primifif segerak, penguraian nama domain, isyarat, pemasa dan terbitan tugasan jelas mendahului; gema pakej kecil rangkaian dan jadual celah masih ketinggalan. Jurang dan item penambahbaikan direkodkan di [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Ringkasan kategori, perbandingan mengikut senario dan butiran per mesin sila rujuk [Laporan Penilaian](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Struktur Pakej Berlapis

Projek ini mengandungi 31 ahli ruang kerja: enam lapisan dan lapisan asas POSIX jumlah 30 crate teras, ditambah suite penilaian merentas-runtime `hio_bench`.

1. Lapisan kontrak: `hio_trait` (protokol penguraian penimbal, topologi perkakasan, pembangkitan merentas teras dan ciri pemacu ortogonal).
2. Lapisan asas: `hio_slab` (senarai tercampur dan jadual slot mikro-halaman), `hio_buf` (penguraian penuding mentah, penimbal hirisan bukan-atomik, kolam memori lima gred dan penggabung aliran am), `hio_queue` (gelung memori kongsi bebas kunci merentas proses, jadual slot kunci jujukan dan penyegerakan menunggu alamat).
3. Lapisan asas POSIX: `hio_posix` (pembungkusan POSIX dikongsi antara backend Linux dan macOS), `hio_linux_sys` (primif sistem dikongsi oleh dua gelung peristiwa Linux), `hio_fsblock` (enjin fail penyekat), `hio_reactor` (enjin sedia dikongsi oleh dua gelung peristiwa POSIX).
4. Lapisan backend: `hio_uring` (penghubungan terus gelung `io_uring` tanpa pembungkusan), `hio_linux` (penyesuaian automatik `io_uring` dan `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backend ujian kekacauan deterministik memori-murni `hio_mock` dan backend telanjang `hio_bare`.
5. Lapisan penjadualan: `hio_exec` (gelung peristiwa teras-tunggal dan kolam penyekat permulaan lambat), `hio_sync` (primif penyegerakan dalam-dalam stak sifar alokasi timbunan), `hio_mesh` (jejaring saluran merentas teras alokasi lambat mengikut keperluan), `hio_chan` (saluran penyekat dan asinkron bebas kunci).
6. Lapisan domain: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` dan `hio_req`.
7. Lapisan fasad: `hio_macro` (makro prosedur pustaka piawai sifar kebergantungan) dan fasad pemasangan statik peringkat atas `hio`.
8. Suite penilaian: `hio_bench` (penilaian tolok ukur merentas-runtime).

## Penggunaan dan Antara Muka

Pembahagian tugasan dan evolusi seni bina sila rujuk [issue](https://atomgit.com/net3/hio/tree/main/issue). Nama pek gerbang ialah `hio_runtime`, dan nama perpustakaan ialah `hio`.

Fasad secara lalai hanya mengehadkan `macro`; contoh teras tunggal di bawah memerlukan ciri `req` (secara tersirat membawa masuk `tcp`, `dns`, `tls`, `fs`), contoh berbilang teras memerlukan `tcp`.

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

Contoh pendengaran simetri berbilang teras (sifar overhed baris gilir silang teras):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Ikat dan guna semula alamat pendengar
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Terima melalui tetingkap tertolong, kemudian tulis balik tanpa salinan dalam bentuk asal
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
