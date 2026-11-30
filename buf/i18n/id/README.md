[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Lapisan dasar buffer runtime hio, menyediakan penyimpanan selaras, tampilan ringkas, pemilik lokal non-atomik, kolam blok halaman selaras halaman, serta komposer baca-tulis tanpa pembungkusan.

Panggilan baca-tulis selesai menjaga buffer dipegang kernel; dalam keadaan pengguna tidak boleh membiarkan pointer eksklusif, setelah kembali buffer harus dikembalikan apa adanya. `hio_buf` mengukuhkan batasan ini ke dalam tipe: alamat stabil sepanjang siklus hidup, kepemilikan diserahkan utuh lalu dibangun ulang, kegagalan atau pembatalan tidak membocorkan alokasi.

## Fitur utama

- Serah terima tanpa alias: token memegang kepemilikan blok utuh, tidak ada referensi mengambang selama penggunaan kernel.
- Alamat stabil: muatan inline diangkat ke blok bersama sebelum diserahkan ke kernel, memindahkan token tidak membatalkan pointer.
- Tampilan ringkas: offset disimpan dengan `u32`, pemotongan berulang tidak alokasi lagi.
- Penghitung non-atomik: di dalam satu inti, jumlah pemilik dipelihara dengan integer biasa, menghemat instruksi atomik.
- Kolam nol-salinan: pembekuan hanya memindahkan kepemilikan, blok dikembalikan saat tampilan terakhir dibebaskan.
- Pemulihan idle: berdasarkan tingkat tinggi aktif, memutuskan apakah mencabut pemetaan atau membuang halaman permanen di tempat.
- Kegagalan tidak kehilangan buffer: komposer mengembalikan kesalahan dan buffer bersama-sama.
- Opsional `bytes`: menyediakan pembungkus `Bytes` dan `BytesMut`.

## Tata letak file

- `src/lib.rs`: ekspor modul, semua tipe publik diimpor dari akar crate.
- `src/error.rs`: `BufError` dan konversi ke `io::Error`.
- `src/sys.rs`: pemanggilan sistem privat, isian halaman besar, pemetaan dan pelepasan blok halaman, pembuangan halaman permanen.
- `src/raw.rs`: `IoPair`, serta `ByteBuf` dan `ByteBufMut` di bawah dependensi `bytes` opsional.
- `src/aligned.rs`: `ALIGN_4K` dan `AlignedBuf`.
- `src/slice.rs`: `Slice` dan fitur ekstensi pemotongan sisi baca-tulis `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` dan token `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` dan `CLASS_CNT`.
- `src/comb.rs`: empat fitur komposer, serta `copy_managed` dan `copy_managed_pooled`.
- `examples/buf_basic.rs`: demonstrasi lengkap yang dapat dijalankan.

## Penggunaan dan antarmuka

```rust
//! Walks the core of `hio_buf`: aligned storage and compact views, non-atomic
//! local owners, a page-aligned arena pool, and the rental stream combinators,
//! all driven by a tiny single-file executor over fragmented mock transports.

use std::{
  future::Future,
  io::{self, Error, ErrorKind},
  pin::pin,
  ptr::copy_nonoverlapping,
  slice::from_raw_parts,
  task::{Context, Poll, Waker},
};

use hio_buf::{
  ALIGN_4K, AlignedBuf, BufPool, IoBufExt, IoBufMutExt, IoPair, LocalBuf, LocalBufMut, PoolCfg,
  PooledBuf, ReadRentExt, SizeClass, WriteRentExt, copy_managed_pooled,
};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoSliceRaw,
  IoVecBuf, IoVecBufMut, SetLen,
};

/// Drives `fut` to completion on the current thread.
///
/// Every mock transport below finishes without waiting for a wake-up, so one
/// busy loop is enough.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmented source: one `read` hands out at most `frag` bytes.
struct FragRead {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragRead {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadRent for FragRead {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let take = (self.payload.len() - self.pos)
      .min(self.frag)
      .min(buf.buf_cap());
    let head = buf.as_uninit().as_mut_ptr().cast::<u8>();
    // SAFETY: `take` readable bytes start at `pos` inside the payload, and the
    // destination holds `buf_cap()` writable bytes.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: the copy above initialized exactly the first `take` bytes.
    unsafe { SetLen::set_len(&mut buf, take) };
    self.pos += take;
    (Ok(take), buf)
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (
      Err(Error::new(ErrorKind::Unsupported, "read_vec unused")),
      buf,
    )
  }
}

/// Fragmented sink: one `write` accepts at most `frag` bytes.
struct FragSink {
  out: Vec<u8>,
  frag: usize,
}

impl FragSink {
  fn new(frag: usize) -> Self {
    Self {
      out: Vec::new(),
      frag,
    }
  }
}

impl AsyncWriteRent for FragSink {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let take = buf.buf_len().min(self.frag);
    self.out.extend_from_slice(&buf.as_init()[..take]);
    (Ok(take), buf)
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut table = [IoSliceRaw::EMPTY; 2];
    let (raw, cnt) = buf.into_raw_vec(&mut table);
    let mut left = self.frag;
    let mut done = 0;
    for entry in &table[..cnt] {
      if left == 0 {
        break;
      }
      let take = entry.len.min(left);
      if take == 0 {
        continue;
      }
      // SAFETY: the split wrote one live entry per owned buffer, and `take`
      // stays inside that readable span.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` is the one un-restored token of this call.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Managed source: `fill_buf` lends a window of at most `frag` bytes.
struct FragReader {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragReader {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadManaged for FragReader {
  async fn fill_buf(&mut self) -> io::Result<&[u8]> {
    let end = (self.pos + self.frag).min(self.payload.len());
    Ok(&self.payload[self.pos..end])
  }

  fn consume(&mut self, amt: usize) {
    self.pos += amt;
  }
}

fn main() {
  // Aligned storage and compact views. `slice_mut` opens a writable window,
  // `read_exact` fills it, `into_inner` returns the owner, and `slice` then
  // reads the initialized prefix without a second allocation.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Two owned buffers become one scatter/gather vector for a single call.
  let head = aligned.slice(..7);
  let tail = LocalBuf::from_static(b" demo");
  let pair = IoPair::new(head, tail);
  let mut sink = FragSink::new(4);
  let (res, pair) = block_on(sink.write_vec_all(pair));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), b"aligned demo");
  let (head, tail) = pair.into_inner();
  assert_eq!(head.as_init(), b"aligned");
  assert_eq!(tail.as_slice(), b" demo");

  // Local owners. A frozen prefix and the frozen tail share one allocation,
  // slicing costs no copy, and the block is recovered once it is the sole
  // owner.
  let mut local = LocalBufMut::with_cap(64);
  local.put_slice(b"hello world");
  let head = local.split_to_frozen(5);
  let tail = local.freeze();
  assert_eq!(head.as_slice(), b"hello");
  assert_eq!(LocalBuf::slice(&tail, 1..).as_slice(), b"world");

  let mut seed = LocalBufMut::with_cap(64);
  seed.put_slice(b"reuse me: this payload outlives the inline slot");
  let frozen = seed.freeze();
  let view = LocalBuf::slice(&frozen, ..4);
  let frozen = frozen.try_into_mut().unwrap_err();
  drop(view);
  let mut again = frozen.try_into_mut().unwrap();
  again.clear();
  again.put_slice(b"rewritten");
  assert_eq!(again.as_slice(), b"rewritten");

  // Arena pool. One block of the smallest fitting class is filled by a
  // fragmented read and frozen without copying; the block returns when the
  // frozen view drops, and the idle arena is unmapped on the next trim.
  let pool = BufPool::with_cfg(PoolCfg::new().with_idle_tick_min(1));
  let block: PooledBuf = pool.alloc_for(2048).expect("a 2 KB block fits");
  assert_eq!(block.class(), SizeClass::K2);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  let mut stream = FragRead::new(b"pooled block", 3);
  let win = block.slice_mut(0..12);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let block = win.into_inner();
  let frozen = block.freeze();
  assert_eq!(frozen.as_slice(), b"pooled block");
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  drop(frozen);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 0);
  let reclaimed = pool.trim_idle_rss(1);
  assert_eq!(reclaimed, 1);
  assert_eq!(pool.live_arena_cnt(SizeClass::K2), 0);
  println!("pool reclaimed {reclaimed} idle arena");

  // Rental combinators. `read_exact` fills a fragmented source, `write_all`
  // drains a fragmented sink, and `copy_managed_pooled` moves a managed
  // reader's windows through one pooled block.
  let payload = b"fragmented rental transport";
  let mut src = FragRead::new(payload, 3);
  let (res, out) = block_on(src.read_exact(LocalBufMut::with_cap(payload.len())));
  res.unwrap();
  assert_eq!(out.as_slice(), payload);

  let mut sink = FragSink::new(4);
  let (res, back) = block_on(sink.write_all(out.freeze()));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(back.as_slice(), payload);

  let mut reader = FragReader::new(payload, 5);
  let mut sink = FragSink::new(4);
  let pool = BufPool::new();
  let total = block_on(copy_managed_pooled(&mut reader, &mut sink, &pool)).unwrap();
  assert_eq!(total, payload.len() as u64);
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(pool.live_block_cnt(SizeClass::K1), 0);
  println!("copied {total} byte through a pooled block");
}
```

Demonstrasi lengkap yang dapat dijalankan lihat [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Antarmuka

### Penyimpanan selaras

Alamat awal `AlignedBuf` selaras terhadap `ALIGN_4K` (4096 byte), struktur menempati 24 byte, untuk penggunaan baca-tulis langsung; ia menguasai alokasi blok utuh, dapat dipindahkan lintas thread, tetapi tidak membagikan byte yang dapat ditulis.

- `try_with_cap` / `with_cap`: mengalokasikan `cap` byte, panjang terlihat nol; jika tata letak tidak dapat merepresentasikan, yang pertama mengembalikan `BufError::CapOverflow`, yang kedua langsung panik.
- `with_zeroed`: mengalokasikan `cap` byte dan menginisialisasi nol, panjang terlihat sama dengan kapasitas.
- `from_slice`: mengalokasikan dan menyalin `src`, panjang terlihat sama dengan panjang slice.
- `cap` / `len` / `is_empty`: kapasitas, panjang terlihat, dan pemeriksaan kosong.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: alamat byte pertama dan prefiks terlihat.
- `clear` / `truncate` / `set_len`: menyembunyikan semua byte, memotong, dan menyesuaikan panjang terlihat; `set_len` bersifat `unsafe`, jika melebihi kapasitas akan dipotong ke kapasitas.
- `hint_hugepage`: meminta kernel mendukung alokasi ini dengan halaman besar, `false` berarti tidak didukung, ditolak, atau tidak ada byte untuk diinformasikan.

Nilai kosong menggunakan pointer mengambang dengan alamat `ALIGN_4K`, slice nol panjang tetap sah; `Deref`, `AsRef` dan `AsMut` semuanya menunjuk ke prefiks terlihat. Token `IoBuf` berisi alamat, kapasitas, dan panjang, `IoBufMut` tambahan menyerahkan seluruh kapasitas ke kernel.

### Tampilan ringkas

`Slice<B>` menyimpan `start..end` di atas buffer bawah, dua offset dipadatkan menjadi `u32`, `Slice<Vec<u8>>` tepat 32 byte, pemotongan lagi tidak alokasi.

- `Slice::new` / `new_mut`: masing-masing memeriksa rentang berdasarkan prefiks terinisialisasi dan kapasitas yang dapat ditulis; keluar batas mengembalikan `BufError::SliceOutOfBound`, offset akhir tidak muat dalam `u32` mengembalikan `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: mengambil kembali atau meminjam pemilik, dua yang terakhir keluar dari tampilan.
- `start` / `end` / `range`: offset absolut tampilan dalam buffer bawah.
- `sub_slice` / `sub_slice_mut` / `flatten`: lanjut memotong, atau menggabungkan dua lapisan tampilan menjadi satu.
- `IoBufExt::try_slice` / `slice`: memotong tampilan untuk setiap buffer hanya-baca, `slice` panik saat keluar batas.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: memotong tampilan dapat-tulis untuk setiap buffer dapat-tulis.

`Slice` mengimplementasikan `IoBuf`, `IoBufMut` dan `SetLen`: saat pembongkaran, alamat bawah dimajukan ke titik awal terlihat, token memegang alokasi blok utuh, saat restorasi tampilan yang sama dibangun ulang sesuai token.

### Vektor dua segmen

`IoPair<A, B>` adalah tupel dua buffer, medan terbuka, satu panggilan cukup untuk mengirim dua segmen.

- `new` / `into_inner`: membungkus dan mengambil kembali dua pemilik.
- `IoVecBuf`: `vec_len` selalu 2, `total_len` adalah jumlah dua panjang terinisialisasi, `into_raw_vec` menulis hingga dua entri.
- `IoVecBufMut`: `total_cap` adalah jumlah dua kapasitas, `into_raw_mut_vec` menulis hingga dua entri dapat-tulis, `set_vec_len` mengisi segmen pertama dulu lalu mengalokasikan segmen kedua.

Setelah pembongkaran buffer pertama, token ditahan oleh penjaga; saat pembongkaran kedua panik, penjaga memulihkan yang pertama, tidak bocor dan tidak pelepasan ganda.

### Pemilik lokal

`LocalBuf` dan `LocalBufMut` hanya milik satu inti, penghitung referensi diletakkan dalam `Cell<u32>`, tipe ditandai tidak `Send` dan tidak `Sync`.

`LocalBuf` memiliki tiga cara penyimpanan: payload yang tidak melebihi 23 byte (`INLINE_CAP`) disimpan di dalam nilai; payload statis meminjam `&'static [u8]`; payload yang lebih besar ditempatkan ke blok bersama. Blok bersama punya dua jenis header: blok biasa menempatkan 16 byte `RcShared` beserta payload dalam satu alokasi yang sama, sedangkan header terpisah `DetachedShared` dialokasikan secara terpisah dan menunjuk ke blok mentah berukuran tepat. Hanya `LocalBuf` yang mengimplementasikan `Clone`: payload inline disalin per byte, payload statis dibagikan, penghitung blok bersama ditambah satu.

- `new` / `from_static`: nilai kosong tidak alokasi, muatan statis tidak disalin.
- `copy_from_slice`: menyalin payload ke nilai inline atau blok bersama biasa.
- `from_vec`: payload tidak lebih dari `INLINE_CAP` disalin ke inline; payload yang lebih besar langsung mengambil alih alokasi heap `Vec`, tanpa menyalin dan tanpa mengalokasi ulang; vektor kosong diperlakukan sebagai salinan biasa dan dilepas secara mandiri.
- `len` / `is_empty` / `as_slice`: byte yang terlihat.
- `slice`: muatan inline disalin menjadi nilai inline baru; statis dan blok bersama dibagikan tanpa salin, blok bersama ditambah satu dulu lalu pointer dimajukan.
- `split_to` / `split_off`: di posisi yang ditentukan, byte terlihat dibagi menjadi dua, blok bersama hanya menambah referensi dan memindahkan pointer, muatan inline disalin di tempat.
- `try_into_mut`: hanya berhasil ketika payload berupa blok bersama biasa atau blok header terpisah dengan `ref_cnt == 1`; inline, statis, masih ada pemilik lain, serta blok berpool dikembalikan apa adanya. Blok header terpisah akan melepaskan header-nya sekaligus, lalu dipulihkan menjadi buffer tanpa header yang dapat ditulis berdasarkan alamat dasar dan kapasitas asli. Saat berhasil dengan `len > 0`, dari `ptr` hingga akhir blok dapat ditulis; `len == 0` langsung mereklamasi prefiks.

`IoBuf::into_raw` dari `LocalBuf` mengangkat muatan inline non-kosong ke blok bersama dulu, memindahkan token tidak membatalkan alamat yang diserahkan ke kernel; inline kosong mengembalikan alamat mengambang panjang nol. Token `LocalRaw` memegang nilai asli secara utuh, `from_raw` mengambil kembali langsung.

`LocalBufMut` tidak memiliki jalur inline, dan tidak mengimplementasikan `Clone`: `with_cap` saat `cap > 0` langsung mengalokasikan blok mentah tanpa header tepat `cap` byte, tanpa menambahkan header apa pun, sehingga permintaan 4 KiB tepat mengenai kelas ukuran 4 KiB pada alokator; `cap == 0` tidak mengalokasikan, sama seperti `new`. Destruksi eksklusif langsung melepaskan blok mentah.

- `len` / `cap` / `is_empty` / `remaining_mut`: panjang terlihat, kapasitas, pemeriksaan kosong, dan sisa dapat-tulis.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: baca-tulis byte terlihat dan penyesuaian panjang, `set_len` bersifat `unsafe`.
- `clear`: menyembunyikan seluruh byte, dan saat menjadi satu-satunya pemilik, menggeser prefiks yang kosong di awal blok kembali ke kapasitas; blok header terpisah juga melepaskan header-nya sekaligus, dipulihkan ke status tanpa header.
- `reserve`: jika sisa kapasitas sudah cukup, tidak mengalokasikan; jika satu-satunya pemilik dan seluruh blok sudah cukup, memindahkan prefiks kembali ke awal blok dan mereklamasi prefiks tersebut; jika tidak, mengalokasikan blok mentah baru dengan kapasitas diambil dari nilai maksimum antara `len + additional`, `GROW_MIN` (64), dan dua kali kapasitas lama, lalu menyalin prefiks ke blok baru.
- `put_slice` / `put_u8`: memastikan ruang dulu lalu menambahkan.
- `split_to_frozen` / `freeze`: membekukan `at` byte pertama atau seluruh segmen menjadi `LocalBuf` read-only, berbagi blok yang sama dengan nilai mutable dan rentangnya tidak tumpang tindih; blok tanpa header saat pertama kali dibagikan akan ditambah header terpisah, `freeze` untuk payload tidak lebih dari `INLINE_CAP` diubah menjadi salinan inline dan blok mentah dilepas.

`LocalMutRaw` adalah token yang diserahkan ke kernel; `into_raw` dari `LocalBufMut` menyerahkan prefiks terlihatnya, `into_raw_mut` menyerahkan seluruh kapasitas.

### Kolom blok halaman

`SizeClass` adalah lima kelas ukuran blok, `CLASS_CNT` bernilai 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` masing-masing 1, 2, 4, 16, dan 64 KB.
- `block_per_arena`: tiga kelas pertama 64 blok per arena blok halaman, `K16` 32 blok, `K64` 16 blok.
- `arena_byte_len`: ukuran blok dikali jumlah blok, selalu kelipatan 4KB.
- `for_size`: kelas minimum yang dapat menampung ukuran tersebut, nol atau melebihi 64 KB mengembalikan `None`.

`PoolCfg` mendeskripsikan strategi pemulihan, `new` secara default tidak menahan arena blok halaman, pemulihan dilakukan setelah dua beat idle berturut.

- `with_min_keep_arena` / `min_keep_arena`: jumlah minimum arena blok halaman yang ditahan saat idle per kelas.
- `with_idle_tick_min` / `idle_tick_min`: berapa beat idle berturut sebelum pemulihan diizinkan.

`BufPool` di dalam satu inti menahan lima tingkatan daerah blok halaman, setiap daerah blok halaman dipetakan langsung dari kernel, status blok dipadatkan ke bitmap `u64`: 64 daerah blok halaman pertama menyimpan bit ketersediaan-nya secara inline pada bucket, yang lebih banyak ditempatkan ke bitmap pelengkap. Alokasi dan pengembalian adalah jalur panas inline; saat pengembalian, hanya daerah blok halaman yang berubah dari penuh total menjadi memiliki blok kosong yang menulis bit ketersediaan, kasus lainnya tidak menyentuh bitmap. Status bucket ditempatkan di `UnsafeCell`, setiap operasi hanya mengambil satu peminjaman eksklusif dalam satu panggilan yang sama dan langsung mengakhirinya, sehingga tidak akan terjadi konflik peminjaman, dan tidak perlu membayar biaya pemeriksaan runtime `RefCell`; `handle_cnt` ditempatkan di field pertama struct, berbagi cache line pertama dengan penghitung `Rc` dan field panas bucket pertama, jalur pengembalian membacanya terlebih dahulu, baru memutuskan apakah perlu menyentuh status idle.

- `new` / `with_cfg` / `cfg`: membuat kolam dan membaca atau menetapkan strategi.
- `alloc` / `alloc_for`: meminjamkan blok kelas tertentu atau blok ukuran minimum yang muat, yang terakhir mengembalikan `None` untuk nol dan ukuran melebihi batas.
- `trim_idle_rss`: menerima pembacaan nanosekon monoton, memperkirakan tingkat tinggi dengan rata-rata bergerak tertimbang eksponensial bilangan bulat, mencabut pemetaan arena blok halaman idle atau membuang halaman permanen di tempat, mengembalikan jumlah yang dipulihkan.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: blok aktif, arena blok halaman terpetakan, dan jumlah byte terpetakan.
- Kloning hanya menambah penghitung handle; saat handle terakhir dibebaskan, arena blok halaman yang benar-benar idle langsung dicabut pemetaannya, arena yang sibuk dilepas sendiri saat blok terakhir dikembalikan.
- Mengimplementasikan `ReclaimHook`, `on_reclaim` meneruskan ke `trim_idle_rss`.

`PooledBuf` adalah blok dapat-tulis yang dipinjam, destruksi, pembekuan, atau pelepasan token semuanya mengembalikan blok ke arena blok halaman.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: panjang terlihat, ukuran blok, kelas, dan penyesuaian panjang.
- `as_slice` / `as_mut_slice` / `set_len`: byte terlihat dan penyesuaian panjang `unsafe`.
- `freeze`: membekukan byte terlihat menjadi `LocalBuf`, header diganti dengan header blok yang memiliki callback pelepasan khusus; bahkan jika semua handle kolam dibebaskan, saat tampilan terakhir destruksi blok tetap dikembalikan ke arena blok halaman yang benar, nilai kosong langsung dikembalikan.
- Mengimplementasikan `IoBuf`, `IoBufMut` dan `SetLen`; token `PooledRaw` memegang blok utuh.

### Komposer

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` dan `WriteAtRentExt` diimplementasikan otomatis untuk semua stream yang sesuai, mengembalikan `impl Future` native, tanpa pembungkusan.

- `read_exact`: mengisi `0..buf_cap()`; putaran pertama langsung menyerahkan buffer ke stream tanpa membungkus `Slice`, jika terisi penuh langsung kembali, hanya pembacaan sebagian atau `Interrupted` yang masuk ke loop berkelanjutan; kapasitas nol langsung berhasil, melebihi `u32::MAX` ditolak sebelum penyerahan; sumber berakhir lebih awal melaporkan `UnexpectedEof`, stream memperkecil buffer melaporkan `InvalidData`.
- `write_all`: menulis seluruh prefiks yang sudah diinisialisasi; putaran pertama juga menyerahkan buffer langsung, jika selesai dalam satu kali langsung kembali; penerima tidak menerima satu byte pun melaporkan `WriteZero`.
- `write_vec_all`: menulis seluruh vektor sesuai `total_len`, setelah sebagian ditulis, kursor internal menyembunyikan byte yang diterima, putaran berikutnya lanjut dari posisi yang benar.
- `read_exact_at`: dengan `&self` membaca berurutan terposisi mulai dari `off`, offset dimajukan seiring progres; penjumlahan offset melebihi `u64` melaporkan `BufError::OffsetOverflow`.
- `write_all_at`: dengan `&mut self` menulis terposisi eksklusif, menghindari percampuran penulisan pada handle yang sama.

Saat setiap metode mengalami kesalahan, buffer dikembalikan bersama kesalahan.

### Salinan terkelola

`copy_managed` dan `copy_managed_pooled` menulis setiap jendela yang dipinjam dari pembaca terkelola ke ujung tulis, jendela dulu disalin ke buffer sementara, lalu `consume` untuk mengundurkan, barulah diserahkan ke tulis, sehingga tulis tidak meminjam buffer cincin pembaca.

- `copy_managed`: putaran pertama mengalokasikan `LocalBufMut` tanpa header berukuran tetap 64 KB sebagai buffer sementara, setelah itu setiap putaran `clear` lalu `put_slice`.
- `copy_managed_pooled`: putaran pertama mengambil blok minimum yang muat dari kolam sesuai ukuran jendela, saat jendela membesar naik hingga `K64`, melebihi semua kelas melaporkan `InvalidInput`; blok buffer sementara berasal dari kolam, saat kegagalan atau pembatalan langsung dikembalikan.
- Keduanya mengembalikan total byte yang diterima ujung tulis, penghitung melebihi `u64` melaporkan `InvalidData`.

Perbedaan keduanya hanya pada sumber buffer sementara: yang pertama membuat blok heap sendiri, yang kedua menggunakan ulang blok kolam.

### Handle byte opsional

Ketika dependensi `bytes` opsional diaktifkan, `ByteBuf` membungkus `Bytes` yang tidak dapat diubah, `ByteBufMut` membungkus `BytesMut`, keduanya `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, serta konversi dua arah dengan `Bytes`; mengimplementasikan `IoBuf`, token-nya adalah `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; mengimplementasikan `IoBuf`, `IoBufMut` dan `SetLen`, alamat dapat-tulis mencakup seluruh kapasitas.

### Kesalahan

`BufError` memiliki tiga varian `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` dan `OffsetOverflow { off, delta }`, saat dikonversi ke `io::Error` semuanya dipetakan ke `InvalidInput`.
