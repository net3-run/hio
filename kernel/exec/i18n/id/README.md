# hio_exec

Inti penjadwalan single-core hio. Satu thread OS secara eksklusif memiliki satu core eksekusi; tugas, antrean siap, roda waktu, dan kolam blok semuanya milik thread tersebut. Jalur panas penjadwalan tidak mengunci, dan tidak menerbitkan instruksi atomik.

Menyediakan tiga hal ke lapisan atas: membuat dan membangunkan tugas, membangunkan tugas berdasarkan tenggat, dan menyerahkan panggilan blocking ke thread di luar core. Event penyelesaian dikirim oleh driver pemanggil, sehingga kernel yang sama dapat berjalan pada driver platform nyata maupun backend pengujian deterministik berbasis memori murni.

## Evaluasi Performa

${ ./bench.md }

## Ciri Inti

- Referensi count bias: header tugas 56 byte menggunakan count biasa pada thread pemilik; hanya waker yang diklon antarkore yang memakai count remote. Bangun, klon lokal, dan pelepasan semuanya berupa baca/tulis biasa.
- Slot tugas berpaginated: lima kelas ukuran 128 hingga 2048 byte di-chunk dari halaman 16 KiB dengan selarasan 16 byte; setiap core menyimpan blok kosong dalam cache. Jalur panas spawn dan penyelesaian tidak menerbitkan instruksi atomik, dan alamat tidak berubah selama masa hidup tugas. Ketika semua blok di satu halaman dikembalikan, halaman langsung diserahkan ke allocator global. Kelas ukuran yang tidak digunakan selama satu detak 1 Hz berturut-turut juga mengembalikan blok cache ke halaman, sehingga core yang menganggur tidak lama menahan memori. Future dengan kebutuhan selarasan melebihi 16 byte mundur ke alokasi heap terpisah.
- Bangun root zero-atomik: waker dari root future `block_on` menempatkan penghitung referensi dan bit bangun dalam sel-sel biasa milik thread pemilik; bangun lokal, klon, dan pelepasan semuanya tidak menerbitkan instruksi atomik. Hanya waker yang diklonkan ke thread lain yang ditingkatkan menjadi referensi kuat dan memberikan notifikasi loop melalui field atomik. Bangun lintas-core dikirim melalui slot hook tanpa kunci; tidak lagi mengunci untuk setiap bangun. Pada sinyal tutup, pertama tunggu sinyal lintas-core yang sedang berjalan untuk keluar, lalu konversi referensi lokal yang masih ada menjadi penghitung referensi kuat; waker yang terlambat direclaim oleh thread terakhir yang melepaskannya.
- Loop masuk tunggal: executor hanya melakukan satu masuk konteks per putaran; tiket bangun, pergeseran waktu, dan penggerak tugas semuanya menggunakan keadaan masuk yang sama; putaran tanpa timer menggunakan sampling lazy detak 64 putaran untuk memulihkan clock, loop menganggur atau murni lokal tidak lagi memanggil clock setiap putaran.
- Spin adaptif yang digerakkan bangun jarak jauh: hanya ketika tiket benar-benar mengalir balik lintas-core, atau root future mengamati bangun jarak jauh, anggaran parkir di-reset menjadi `SHORT_SPIN_CNT`; setiap spin yang tidak mendapatkan kerja dipotong setengahnya. Loop I/O single-core murni karenanya zero-spin sebelum menunggu kernel, dan saat burst produsen jarak jauh mampu menangkap bangun berikutnya yang segera menyusul.
- Tugas tidak memegang referensi: tugas yang di-spawn melalui konteks core hanya mencatat nomor konteks, pointer kotak masuk, dan generasi; spawn dan pelepasan masing-masing mengurangi satu penghitung referensi. Tiket lintas-core langsung masuk ke kotak masuk tersebut, tidak lagi memindai registry global. Kotak masuk dipakai ulang per generasi; tiket kedaluwarsa dikembalikan ke pengirim, sehingga waker terlambat tidak akan menulis ke konteks baru.
- Antrean siap tanpa alokasi: cincin tetap 2 KB tetap berada di cache level-1, ditambah satu slot bangun terakhir dan satu linked list overflow invasif yang memuat header tugas; setelah puncak lalu lintas berlalu, antrean kembali ke ukuran tetap.
- Penjadwalan waktu konstan: roda waktu bitmap empat tingkat dengan 64 slot total berukuran 4 KB; deadline berikutnya dihitung sekali lewat rotasi bitmap dan penghitungan nol ekor, semua slot kosong dilewati. `with_tick_ns` dapat mengubah tick menjadi 250 µs atau 500 µs; tata letak 64 slot empat tingkat dan okupansi 4 KB tidak berubah, durasi yang dapat direpresentasikan per roda penuh memendek seiring tick mengecil. Deadline sub-tick melalui jalur cepat nanosecond presisi; yang belum jatuh tempo mempertahankan linked list apa adanya, cascade lintas-tingkat mendistribusikan ulang seluruh linked list jatuh tempo secara batch, dan satu slot mempertahankan FIFO. Pembatalan batch hanya melakukan satu perhitungan ulang setelah memindahkan nilai minimum saat ini, menghindari re-scan per-item.
- Penjadwalan grup berbobot: grup penjadwalan aux memilih berdasarkan waktu operasi virtual terkecil yang diskalakan; konversi share kini menggunakan kebalikan floating-point presisi tetap yang telah diprecompute, cukup satu multiply-add dan satu shift kanan untuk biaya, tidak lagi melakukan pembagian bilangan bulat. Biaya mengambil sampel clock monotonic sekali per 8 tugas, mencatat per rata-rata batch ke setiap tugas, mempertahankan feedback share sekaligus mengurangi panggilan clock; core yang tidak pernah menggunakan grup aux sepenuhnya melewati reset menganggur.
- Reclaim memori menganggur: hook reclaim 1 Hz maju seiring loop; tabel slot, kolam buffer, atau driver dapat menggunakannya untuk mengembalikan memori fisik yang menganggur, tanpa tugas timer khusus. Hook disimpan dalam tabel slot padat ber-generasi; unregister dan cek hidup keduanya konstan waktu, snapshot detak menggunakan ulang buffer yang sama sehingga runtime stabil tidak lagi mengalokasikan. Kelas ukuran menganggur pada tabel slot tugas juga digantungkan ke detak ini, dan hanya ketika ada blok cache yang memasukkan waktu reclaim berikutnya ke batas atas parkir.
- Peluncuran lazy kolam blok: thread worker baru dibuat saat tugas blocking pertama; setelah idle timeout, thread keluar sendiri. Core yang tidak menggunakan kemampuan blocking tidak meninggalkan thread tersisa. Hasil dikembalikan melalui kanal single-value tanpa kunci; pihak yang menunggu mem-poll tanpa mengunci, pembatalan dan penutupan kolam keduanya dikonversi menjadi error yang eksplisit.
- Penutupan berurutan: executor pertama-tama menutup root wake, lalu membatalkan tugas aktif, mengosongkan timer wheel, menyatukan thread kerja, dan terakhir membebaskan driver; bangun terlambat hanya akan mengenai sinyal yang telah ditutup.
- Ganda jalur `no_std` + `alloc`: fitur `std` default menyediakan clock sistem, kolam thread blocking, dan konversi error pustaka standar; setelah fitur default dimatikan, inti penjadwalan, roda waktu, dan kotak masuk tiket terkompilasi lengkap. Keadaan lokal kini ditanggung oleh satu antarmuka slot terpadu; platform bare-metal dapat menggunakan `register_bare_tls_hook` untuk mendaftarkan callback "nomor core saat ini + pointer slot per-core", dan bila belum terdaftar, mundur ke slot statis bawaan core 0.

## Tata Letak File

| File                    | Konten                                                                            |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Ringkasan level paket dan ekspor antarmuka publik.                                |
| `src/task/`             | Header tugas, penghitungan referensi bias, mesin keadaan, dan pegangan tugas mentah.       |
| `src/slab.rs`           | Cache slot tugas per kelas ukuran per core, chunking berhalaman 16 KiB, dan reclaim level halaman.  |
| `src/tls.rs`            | Slot terpadu keadaan lokal per core, thread-local host, dan callback slot bare-metal.   |
| `src/cold_mutex.rs`     | Mutex jalur dingin: `Mutex` host atau spinlock satu byte bare-metal.      |
| `src/portable.rs`       | Penanganan panik, terminasi overflow penghitung referensi, dan fallback yield.             |
| `src/waker.rs`          | Tabel bangun jalur ganda, waker pinjam, dan kotak masuk tiket antarkore.          |
| `src/queue/`            | Ring siap, daftar berantai overflow, anggaran kolaboratif, dan konteks inti.             |
| `src/timer/`            | Roda waktu, primitif tidur dan timeout, penjadwalan periodik, dan hook pemungutan.       |
| `src/blocking.rs`       | Kolam thread blocking dibuat on-demand dan keluar saat menganggur (hanya `std`).       |
| `src/exec/`             | Loop eksekutor, jam sistem, dan urutan penutupan.                   |
| `src/join.rs`           | Handle join tugas dan ekstensi hasil.                                             |
| `src/comb.rs`           | `join`, `try_join`, `select`, dan `Either` zero-alokasi. |
| `src/error.rs`          | Penyebab kegagalan tugas.                                                         |
| `examples/exec_loop.rs` | Demo lengkap: turunkan tugas, yield, timer, blocking, dan pembersihan saat tutup. |

## Penggunaan dan Antarmuka

```rust
//! Menggerakkan satu `Executor` di atas backend mock deterministik: spawn tugas,
//! yield kooperatif, menunggu sleep, interval, dan timeout, offload satu
//! closure blocking, memasang hook reclaim 1 Hz, dan mendemonstrasikan
//! tugas latar belakang dibatalkan saat executor di-destroy.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Menghitung jumlah detak reclaim yang diterima.
struct TickHook {
  /// Jumlah detak yang diterima.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Menyematkan flag saat future yang memegangnya dibuang.
struct DropProbe {
  /// Flag yang dibagikan dengan thread utama.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Nilai koleksi untuk demonstrasi.
struct Summary {
  /// Output tugas yang di-spawn, dibaca melalui `JoinResultExt`.
  joined: u32,
  /// Output tugas yang di-spawn melalui entri bebas.
  nested: u32,
  /// Output closure blocking yang di-offload.
  offloaded: u32,
  /// Jumlah detak reclaim yang diterima selama root future tidur.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // Tugas yang di-spawn yield tiga kali sebelum menghasilkan nilai.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Entri bebas menunjuk ke konteks yang dimasuki oleh thread ini.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Closure blocking berjalan di luar core, dan hasilnya dilaporkan kembali melalui loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Satu detak per periode, disediakan oleh roda waktu 4 KB yang sama.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Sleep inner melewati deadline, sehingga race timeout lebih dulu.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Tugas yang dibatalkan melaporkan pembatalan, bukan nilai return.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Setelah clock simulasi melewati satu interval, hook 1 Hz terpicu.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Tugas latar belakang parkir di sini; membuang executor akan membatalkannya.
    // Probe ditangkap oleh future, sehingga tugas yang belum di-poll tetap akan membuangnya.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

Demo lengkap ada di `examples/exec_loop.rs`, dijalankan pada backend pengujian deterministik.

## Antarmuka

### Executor

`Executor<D, C = SystemClock>` adalah alias dari `ExecutorWithClock<D, C>` di bawah `std`, mengikat satu konteks core dengan satu driver; bare-metal tidak memiliki clock sistem, sehingga `Executor<D, C>` harus memberikan tipe clock secara eksplisit. Satu struct generik melayani kedua build; urutan loop dan penutupan hanya ditulis sekali.

- `new`, `with_driver_clock`, `with_clock`: membangun masing-masing dengan clock sistem, clock driver sendiri, atau clock apa pun; `new` hanya tersedia di `std`.
- `driver`, `ctx`, `local_wake`, `enter`: ambil driver, konteks core, handle bangun siklus, atau masuk ke dalam konteks.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: spawn tugas, submit closure blocking, dan mengatur konfigurasinya sebelum kolam dibuat; dua terakhir hanya ada di `std`.
- `set_poll_budget`, `poll_budget`: memasang atau membaca anggaran poll; `PollBudget` terdiri dari anggaran tugas kooperatif dan anggaran busy-poll user-space; `from_mode` memetakan `PollMode::BusyPoll` ke jendela spin yang tidak melebihi 50 µs, strategi tunggu lainnya mempertahankan anggaran interrupt.
- `register_reclaim`, `unregister_reclaim`: tambah/hapus hook reclaim 1 Hz.
- `block_on`: menggerakkan root future. Setiap putaran pertama-ta mengosongkan tiket lintas-core, memajukan roda waktu dan detak reclaim, lalu menjalankan satu putaran anggaran kooperatif; jalur cepat single-core langsung masuk ke putaran berikutnya jika antrean lokal, tiket yang belum diproses, atau bangun root masih ada kerja; hanya ketika ketiganya kosong baru menunggu. Tanpa timer dan driver `has_dirty_reclaim()` false, `None` diberikan untuk blocking tak terbatas; selain itu menunggu terbatas berdasarkan deadline terdekat. Cek antrean lokal kosong hanya membaca penghitung panjang, tidak memindai ring siap. Putaran di mana roda waktu tidak memiliki deadline, tidak ada hook reclaim, dan driver tidak dirty, melewati pembacaan clock; pembacaan tetap di posisi pengajuan terakhir. Relative deadline dan detak periodik yang dipasang setelahnya terlebih dahulu memperbarui pembacaan tersebut dengan clock, lalu di-resolve menjadi waktu absolut. Re-entrant di dalam future yang digerakkan dirinya sendiri langsung menghasilkan error.
- Mengimplementasikan `Clock` dan `LocalSpawn`; destructuring menutup sinyal, membatalkan tugas, menyatukan thread kerja, dan membebaskan driver dalam urutan tetap.

`SystemClock` menggunakan `Instant` sebagai asal, pembacaan dalam nanosecond monotonic, mengecualikan waktu sleep sistem, hanya tersedia di `std`. Di bare-metal, pemanggil menyediakan `Clock`-nya sendiri melalui `with_clock`.

### Konteks Core dan Tugas

`CoreContext` memegang antrean siap, tabel tugas aktif, timer wheel, kotak masuk tiket antarkore, dan pool blocking.

- `new`, `with_now_ns`: buat dari nol atau dari bacaan yang diberikan.
- `enter`: masuk ke konteks hingga guard di-destructor; `spawn` menurunkan tugas.
- `drive_budget`, `drive_until_idle`, `drain_remote`: jalankan satu putaran anggaran kolaboratif, jalankan hingga idle, atau hanya proses tiket remote.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: memajukan dan mengkueri timeline; `next_deadline_ns` membaca cache yang diperbarui setiap kali arm, disarm, dan advance; kueri itu sendiri tidak meminjam roda waktu.
- `next_slab_reclaim_ns`: detak 1 Hz berikutnya untuk reclaim slot tugas menganggur, hanya dikembalikan ketika ada blok cache.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `ready`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` hanya ada di `std`.

`ReadyQueue` adalah antrean siap zero-alokasi, diakses melalui `CoreContext::ready`, terdiri dari `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear`, dan kueri panjang di dalamnya; `drive_budget` mengembalikan `DriveStat { polled, has_more }`. Bentuk tetap dijelaskan oleh konstanta `L1_RING_CAP`, `LIFO_STREAK_MAX`, dan `COOP_BUDGET`.

`spawn_local` dan `try_spawn_local` spawn tugas ke konteks yang sedang dimasuki; `yield_now` yield sekali dan menyerahkan penjadwalan ulang ke sisi FIFO. `RawTask` menyediakan penjadwalan level tugas, pembatalan, bangun, dan join; `TaskSched` adalah kontrak scheduler yang dibawa tugas, `TaskHdr` adalah header tugas berukuran tetap 56 byte, dan `current_owner_id` mengembalikan nomor pemilik thread saat ini.

Tugas join yang menunggu `JoinHandle<T>` di-queue ke sisi FIFO melalui notifikasi penyelesaian, bukan slot bangun terbaru: tugas selevel yang baru selesai biasanya berakhir di putaran yang sama; menjalankan pihak join lebih dulu hanya membuatnya blocking lagi. `JoinHandle<T>` mengimplementasikan `Future<Output = ExecResult<T>>`; di `std` alias ini adalah `io::Result<T>`, di bare-metal menjadi `hio_trait::IoResult<T>` yang alokasi-independent; menyediakan `is_finished`, `cancel`, `detach`, dan `abort`. `JoinResultExt` menyediakan `exec_error`, `is_cancelled`, `is_panicked`, dan `unwrap_or_cancel` pada hasil, sehingga pembatalan dan panik dapat ditangani secara terpisah.

### Penjadwalan Waktu

`TimerWheel` adalah roda waktu bitmap empat tingkat; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` mencakup pemasangan, pembatalan, pengajuan, dan kueri. `SLOT_CNT`, `WHEEL_SPAN`, dan `NS_PER_TICK` menjelaskan slot tetap dan tick default-nya; `tick_ns` dan `span_ns` melaporkan tick saat runtime dan durasi maksimum yang dapat direpresentasikan. `WHEEL_SPAN` selalu dihitung dalam tick (2²⁴ detak), sehingga `span_ns = WHEEL_SPAN × tick_ns`: default 1 ms ≈ 4,7 jam, 250 µs ≈ 70 menit, 125 µs ≈ 35 menit.

`sleep` dan `sleep_until` mengembalikan `Sleep` dengan `TimerNode` yang disematkan, tanpa mengalokasikan memori; node diinisialisasi in-place pada poll pertama, sehingga `Timeout` di mana future inner sudah siap dan tidak pernah di-poll hanya menulis deskripsi deadline tanpa membangun node; `node` mengembalikan `None` sebelum poll pertamanya. `timeout` dan `timeout_at` mengembalikan `Timeout<F>`, timeout melaporkan `Elapsed`; `interval` mengembalikan `Interval`, `tick` maju per periode dan melewati detak yang tertinggal. `Deadline` menerima `Instant` (hanya `std`) atau pembacaan nanosecond.

`register_reclaim`, `try_register_reclaim`, dan `unregister_reclaim` mengelola hook reclaim 1 Hz yang masuk ke konteks, dengan periode `RECLAIM_INTERVAL_NS`; registrasi mengembalikan `ReclaimId` dengan generasi; `TimerStat { fired, reclaimed }` melaporkan jumlah node yang terpicu dan jumlah hook yang dieksekusi dalam satu tick.

`WeakReclaim<T>` menurunkan `Rc<T>` menjadi referensi lemah lalu mendaftarkannya; beat reclaim tidak memperpanjang umur pemilik: setiap beat hanya mencoba upgrade sekali, jika pemilik sudah dilepas menjadi no-op, `is_alive` dan `has_reclaim` keduanya mengembalikan `false`, loop idle park secara tak terbatas. `new` membungkus pemilik, `is_alive` langsung memeriksa status hidup.

### Pool Blocking

Kolam blok secara keseluruhan berada di bawah fitur `std`. `BlockingPool` hanya membuat thread worker pertama saat `spawn` pertama; thread yang menganggur melebihi `idle_timeout` keluar sendiri.

- `new(cfg)`, `with_wake(cfg, wake)`: membuat pool sesuai konfigurasi, yang kedua dilengkapi sumber wake loop.
- `spawn`: kirimkan closure dan kembalikan `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: amati penghitung atau tutup pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: batas default `DEFAULT_MAX_THREAD`, idle default `DEFAULT_IDLE_TIMEOUT`; `worker_init` adalah hook yang dijalankan sekali per thread worker sebelum tugas pertamanya, default no-op; platform dapat menggunakannya untuk mengatur binding core efisiensi energi atau QoS latar belakang.
- `BlockingHandle` mengimplementasikan `Future<Output = io::Result<R>>`, menyediakan `is_finished`, `cancel`, dan `abort`; melepas handle berarti membatalkan tugas.
- `spawn_blocking` dan `try_spawn_blocking`: kirimkan closure ke konteks yang sedang masuk.

### Bangun Antarkore dan Error

`WakeDrainQueue` adalah inbox tiket di sisi thread pemilik, `set_remote_wake` menginstal sumber wake loop; `WakeReturn` adalah handle producer yang diserahkan ke thread jarak jauh.

Kotak masuk setiap konteks core terdaftar di registry sharding berdasarkan thread pemilik dan nomor konteks; handle produsen diambil berdasarkan nomor hanya saat tiket tugas kembali. Pendaftaran dihapus hanya saat kotak masuk ditutup; tiket terlambat dilepaskan di tempat oleh pengirim.

`ExecError` membedakan pembatalan tugas, panik tugas, ketiadaan executor, dan executor sudah ditutup; di `std` dikonversi ke `std::io::Error`, di bare-metal ke `hio_trait::IoError`, dengan penyebab spesifik dikodekan dalam field kode sistem mentah; `JoinResultExt` karenanya masih dapat membedakan pembatalan dan panik. `TaskWakeRef` tetap handle 8 byte zero-atomik, `TaskHdr` tetap 56 byte, keduanya dipatok oleh `assert_size!` di compile-time.

## Rincian Evaluasi Performa

${ ./bench/detail.md }
