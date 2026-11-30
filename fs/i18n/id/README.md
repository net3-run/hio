[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

Lapisan filesystem asinkron untuk hio.

Dengan satu operasi buka, sepasang transfer posisional, dan sekelompok operasi bebas, lapisan ini mencakup seluruh persyaratan engine penyimpanan terhadap disk: baca/tulis berdasarkan offset, tiga tingkat persistensi, reservasi ruang, petunjuk cache, pembuatan direktori, ganti nama, dan enumerasi.

Seluruh antarmuka tidak memiliki kompilasi bersyarat OS; satu set pemanggilan yang sama dapat menggerakkan simulasi memori, backend kqueue, io_uring, dan IOCP.

Opsi buka terikat ke driver tertentu dan langsung mengembalikan `File`. `File` mengimplementasikan trait sewa posisional, sehingga helper universal tidak perlu menyebut tipe driver spesifik.

`DirectBufWriter` merangkai slice kecil berukuran arbitrer menjadi sektor penuh, lalu menulisnya ke file yang dibuka secara non-buffered. `FileBufReader` dan `FileBufWriter` masing-masing hanya meminjam satu blok dari buffer pool per operasi; handle yang tidak aktif tidak lagi menahan buffer.

`send_file` hanya memulai transfer kernel ketika file dan socket berasal dari driver yang sama; `send_file_fallback` menyediakan relay berbasis pool untuk backend yang tidak memiliki sendfile.

Semua parameter path memiliki siklus hidup independen. Path lokal berumur pendek dapat langsung diserahkan ke operasi apa pun tanpa perlu memperpanjang peminjaman driver.

## Fitur inti

- Driver sebagai konteks: `OpenOpt::new(driver)` mengingat driver, `open` langsung mengembalikan `File`; `File` mengimplementasikan `AsyncReadAtRent`, `AsyncWriteAtRent`, dan `AsDriverFile` secara bersamaan—baca berdasarkan offset tidak menggeser kursor, sehingga banyak pembaca dapat berbagi handle yang sama.
- Tiga tingkat sinkronisasi: `sync_data` hanya mem-flush data, `sync_barrier` menuliskan data beserta metadata ke disk, `sync_all` melangkah hingga melewati write cache perangkat (di macOS yaitu `F_FULLFSYNC`).
- Perangkain sektor otomatis: `DirectBufWriter` menyimpan buffer selaras sektor di dalam; saat satu sektor penuh terisi, langsung dituliskan ke disk. Pada `flush`, blok terakhir dilengkapi sesuai `FlushMode`—pengisian nol, atau baca kembali sektor asli untuk mempertahankan byte di bagian ekor. Tidak ada alokasi heap di jalur panas.
- Baca/tulis streaming berbasis pool: `FileBufReader` dan `FileBufWriter` meminjam blok sesuai kebutuhan dari [BufPool](https://docs.rs/hio_buf), dikembalikan saat kosong; handle menganggur tidak mengonsumsi memori.
- Zero-copy tanpa dependensi silang: `send_file` hanya membatasi `SendFileDriver`, `AsDriverFile`, dan `AsDriverSock`; terlebih memverifikasi bahwa file dan socket berasal dari driver yang sama, lalu diserahkan ke backend untuk memicu `sendfile`, `SPLICE`, atau `TransmitFile`. Dengan demikian, paket ini tidak bergantung pada paket protokol jaringan apa pun.
- Kepemilikan linear atas handle: `close` mengonsumsi handle dan menunggu driver menyelesaikan penutupan asinkron; destruktor melepaskan handle secara sinkron melalui `file_drop` di thread pemanggil, tanpa alokasi, dan tidak bergantung pada executor.

## Struktur modul

- `src/error.rs`: varian `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch` dari `FsError`, alias `Result`, dan konversi ke `std::io::Error`.
- `src/opt.rs`: builder berantai `OpenOpt` yang mencakup baca/tulis, buat, buat eksklusif, potong, tambah, tulis langsung, tanpa cache, dan bit izin.
- `src/file.rs`: buka, transfer posisional, baca isian dan tulis kosongkan, sinkronisasi, potong, reservasi, petunjuk, metadata, dan tutup untuk `File`.
- `src/op.rs`: fungsi bebas untuk baca/tulis file utuh dan manajemen direktori, menerima driver dan path.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader`, dan `FileBufWriter`.
- `src/send_file.rs`: `send_file` dan `send_file_fallback`.
- `examples/fs_direct.rs`: demonstrasi lengkap penulisan non-buffered ke fragmen berukuran ganjil, lalu dibaca kembali dan divalidasi melalui pembaca berbasis pool.

## Contoh penggunaan

Contoh lengkap yang dapat dieksekusi di bawah sesuai dengan `examples/fs_direct.rs`:

```rust
//! Writes odd-sized chunks to an unbuffered file through the sector-aligned
//! writer, then reads them back through a pooled reader.
//!
//! The mock backend keeps the whole example in memory, so it runs everywhere
//! without touching a real descriptor. Every future is driven by the tiny loop
//! below, which needs no executor crate.

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// Sizes of the chunks handed to the writer, none of them sector aligned.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Directory the example writes into.
const DIR: &str = "/demo";

/// Drives `fut` to completion by polling it between loop steps.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // The mock refuses unbuffered opens until the backend claims support.
  driver.set_direct_supported(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Chunks of any length, streamed into whole sectors.
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // Trims the zero padding of the last sector back to the logical length.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Reading back through one pooled block at a time returns exactly those bytes.
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## Antarmuka

### Buka

Setiap metode `OpenOpt` mengonsumsi dan mengembalikan builder; `open` meminjam builder untuk menyelesaikan pembuka. `direct(true)` mensyaratkan backend mengaktifkan transfer non-buffered secara native; jika perangkat tidak dapat memenuhi, buka langsung gagal—bukan diam-diam kembali ke page cache—sehingga cabang degradasi di sisi pemanggil selalu dapat dijangkau.

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

`raw_opt` mengambil `hio_trait::OpenOpt` dasar; `driver` mengambil driver yang terikat.

### Transfer posisional dan tata kelola penyimpanan

`File::read_at` dan `write_at` masing-masing memulai satu transfer, mengembalikan jumlah byte aktual dan buffer. `read_exact_at` dan `write_all_at` berulang di internal; setiap iterasi hanya menyerahkan segmen yang belum diproses ke view buffer yang sama, tanpa menyalin byte sama sekali.

`sync_data`, `sync_barrier`, dan `sync_all` sesuai dengan tiga tingkat persistensi; `set_len` memotong atau memperluas, `allocate` mencadangkan ruang tanpa memperpanjang file, `advise` memberikan petunjuk pola akses, `stat` membaca metadata, dan `close` mengonsumsi handle serta menunggu pelepasannya; destruktor mengembalikannya secara sinkron melalui `file_drop`, dan kedua jalur tersebut tidak membocorkan deskriptor.

`File::open` membuka dalam mode baca saja, `File::create` menulis dan memotong, `File::from_raw` mengambil alih handle yang sudah dibuka oleh backend.

### Penulisan sektor

`DirectBufWriter::new` menggunakan sektor 4KB; `with_sector` menerima pangkat 2 apa pun yang tidak kurang dari 4KB, nilai tidak valid mengembalikan `FsError::InvalidSectorSize`.

`write` menerima slice berukuran arbitrer; sektor penuh langsung dituliskan ke disk. `flush` melengkapi blok terakhir, setelahnya penulisan dapat dilanjutkan. `close` melengkapi, memotong sesuai kebutuhan hingga panjang tertulis, lalu menutup. Saat penulisan gagal, sektor tersebut tetap tersimpan sementara di internal; `write` atau `flush` berikutnya akan mencoba ulang terlebih dahulu, pemanggil tidak perlu mengirim ulang.

`flush_mode` memilih cara pelengkapan: `FlushMode::ZeroPad` hanya mengisi nol, `FlushMode::ReadModifyWrite` membaca kembali sektor asli terlebih dahulu untuk mempertahankan byte yang sudah tersimpan setelah akhir logis. `sync_on_flush` membuat setiap penulisan ke disk melewati write cache perangkat. `exact_len` membuat panjang file sama dengan panjang penulisan logis, hanya berlaku untuk pengisian nol—baca-ubah-tulis memang bertujuan mempertahankan ekor sektor.

### Baca/tulis streaming berbasis pool

`FileBufReader::new` menggunakan blok 64KB; `with_class` menentukan `SizeClass`. `fill_buf` meminjam jendela saat ini, `consume` mengembalikan prefiks, `read` dan `read_exact` menyalin langsung ke slice pemanggil. Saat jendela habis dibaca, buffer segera dikembalikan; `release_idle` mengembalikan jendela yang belum habis ke buffer pool dan membalikkan offset file ke byte yang belum dibaca, sehingga baca berikutnya akan mengambilnya kembali.

`FileBufWriter::new` dan `with_class` digunakan dengan cara yang sama. `write_all` menyimpan sementara byte ke blok pool; saat penuh langsung dikomit. `flush` mengommit byte sisa dan mengembalikan buffer. Baca pendek melanjutkan dari offset berhenti; `Interrupted` dicoba ulang di internal, blok buffer tidak dipinjam ulang karenanya.

Untuk file non-buffered gunakan `DirectBufWriter`: penulis berbasis pool saat `flush` mungkin hanya mengommit panjang kurang dari satu sektor.

### Zero-copy transfer file

`send_file` menerima `AsDriverFile` dan `AsDriverSock`; setelah memverifikasi keduanya berasal dari driver yang sama, secara berulang memulai transfer kernel hingga panjang permintaan terkirim atau mencapai akhir file, mengembalikan jumlah byte yang ditransfer.

`send_file_fallback` ditujukan untuk transfer yang hanya memiliki `AsyncWriteRent`: meminjam blok 64KB dari buffer pool, baca langsung tulis, blok dikembalikan setelah setiap komit. Rentang yang dapat ditulis pada setiap baca disempitkan ke interval permintaan; driver tidak akan membaca di luar interval tersebut.

### Operasi bebas

`read` membaca seluruh file, `write` menimpa seluruh file, `metadata` membaca metadata path, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir`, dan `read_dir` sesuai operasi direktori yang bersesuaian, `list_file_li` hanya mengembalikan nama file biasa di bawah direktori.
