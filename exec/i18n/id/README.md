[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Inti penjadwalan single-core hio. Satu thread OS menduduki satu core eksekusi secara eksklusif; tugas, antrean siap, timer wheel, dan pool blocking semuanya dimiliki thread tersebut. Jalur panas penjadwalan bebas lock dan tidak mengeluarkan instruksi atomik.

Menyediakan tiga hal ke lapisan atas: membuat dan membangunkan tugas, membangunkan tugas berdasarkan tenggat, dan menyerahkan panggilan blocking ke thread di luar core. Event penyelesaian dikirim oleh driver pemanggil, sehingga kernel yang sama dapat berjalan pada driver platform nyata maupun backend pengujian deterministik berbasis memori murni.

## Ciri Inti

- Referensi count bias: header tugas 56 byte menggunakan count biasa pada thread pemilik; hanya waker yang diklon antarkore yang memakai count remote. Bangun, klon lokal, dan pelepasan semuanya berupa baca/tulis biasa.
- Tugas tidak memegang referensi: tugas yang diturunkan melalui konteks core hanya mencatat thread pemilik dan nomor konteks, sehingga pembuatan dan pelepasan masing-masing mengurangi satu referensi count; kotak masuk baru mencari berdasarkan nomor saat tiket kembali.
- Antrean siap tanpa alokasi: cincin tetap 2 KB tetap berada di cache level-1, ditambah satu slot bangun terakhir dan satu linked list overflow invasif yang memuat header tugas; setelah puncak lalu lintas berlalu, antrean kembali ke ukuran tetap.
- Penjadwalan waktu konstan: timer wheel empat tingkat dengan peta bit 64 slot totalnya menempati 4 KB; tenggat berikutnya dihitung sekali lewat rotasi bit map dan penghitungan nol ekor; slot kosong dilewati seluruhnya.
- Pembalikan memori idle: hook reclaim 1 Hz berjalan seiring siklus; tabel slot, pool buffer, atau driver dapat memulangkan memori fisik yang menganggur melalui mekanisme ini tanpa perlu tugas timer khusus.
- Pembuatan pool blocking secara malas: thread kerja baru dibuat saat tugas blocking pertama; setelah idle timeout, thread keluar sendiri; core yang tidak menggunakan kemampuan blocking tidak menyisakan thread.
- Penutupan berurutan: executor pertama-tama menutup root wake, lalu membatalkan tugas aktif, mengosongkan timer wheel, menyatukan thread kerja, dan terakhir membebaskan driver; bangun terlambat hanya akan mengenai sinyal yang telah ditutup.

## Tata Letak File

| File                    | Konten                                                                            |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Ringkasan level paket dan ekspor antarmuka publik.                                |
| `src/task.rs`           | Header tugas, referensi count bias, state machine, dan handle tugas mentah.       |
| `src/waker.rs`          | Tabel bangun jalur ganda, waker pinjam, dan kotak masuk tiket antarkore.          |
| `src/queue.rs`          | Cincin siap, linked list overflow, anggaran kolaboratif, dan konteks core.        |
| `src/timer.rs`          | Timer wheel, primitif tidur dan timeout, penjadwalan periodik, dan hook reclaim.  |
| `src/blocking.rs`       | Pool thread blocking yang dibuat saat dibutuhkan dan keluar saat idle.            |
| `src/exec.rs`           | Siklus executor, jam sistem, dan urutan penutupan.                                |
| `src/join.rs`           | Handle join tugas dan ekstensi hasil.                                             |
| `src/error.rs`          | Penyebab kegagalan tugas.                                                         |
| `examples/exec_loop.rs` | Demo lengkap: turunkan tugas, yield, timer, blocking, dan pembersihan saat tutup. |

## Penggunaan dan Antarmuka

```rust
//! Drives one `Executor` on the deterministic mock backend: spawns tasks,
//! yields cooperatively, waits on a sleep, an interval and a timeout, offloads
//! a blocking closure, arms the 1 Hz reclaim hook and shows that a background
//! task is cancelled when the executor drops.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Counts the reclaim ticks it receives.
struct TickHook {
  /// Number of offered ticks.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Sets a flag when the future holding it is dropped.
struct DropProbe {
  /// Flag shared with the main thread.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Values collected by the demonstration.
struct Summary {
  /// Output of a spawned task, read through `JoinResultExt`.
  joined: u32,
  /// Output of a task spawned through the free entry point.
  nested: u32,
  /// Output of the offloaded blocking closure.
  offloaded: u32,
  /// Reclaim ticks received while the root future slept.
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
    // A spawned task yields three times before it produces a value.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // The free entry point targets the context entered on this thread.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // A blocking closure runs off core and reports back through the loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // One tick per period, served by the same 4 KB wheel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // The inner sleep outlives the deadline, so the race expires first.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // A cancelled task reports the cancellation instead of a value.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // The 1 Hz hook fires once the simulated clock passes one interval.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // A background task stays parked here; dropping the executor cancels it.
    // The probe is captured by the future, so an unpolled task still drops it.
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

`Executor<D, C = SystemClock>` mengikat satu konteks core dengan satu driver.

- `new`, `with_driver_clock`, `with_clock`: konstruir dengan jam sistem, jam driver itu sendiri, atau jam apa pun.
- `driver`, `ctx`, `local_wake`, `enter`: ambil driver, konteks core, handle bangun siklus, atau masuk ke dalam konteks.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: turunkan tugas, kirimkan closure blocking, dan atur konfigurasi pool sebelum pool dibuat.
- `register_reclaim`, `unregister_reclaim`: tambah/hapus hook reclaim 1 Hz.
- `block_on`: menggerakkan future root. Setiap putaran pertama-tama mengosongkan tiket lintas inti, memajukan roda waktu dan ritme reklamasi, lalu menjalankan satu putaran dengan anggaran kooperatif; jalur cepat inti tunggal langsung masuk ke putaran berikutnya jika antrean lokal, tiket tertunda, atau wake-up root masih memiliki pekerjaan, dan hanya menunggu jika ketiganya kosong. Jika tidak ada timer dan `has_dirty_reclaim()` pada driver bernilai false, `None` diteruskan untuk memblokir tanpa batas; jika tidak, penantian dibatasi berdasarkan tenggat terdekat. Pemeriksaan antrean lokal kosong hanya membaca penghitung panjang, tanpa memindai ring siap. Reentrancy di dalam future yang digerakkan oleh dirinya sendiri akan langsung menghasilkan error.
- Mengimplementasikan `Clock` dan `LocalSpawn`; destructuring menutup sinyal, membatalkan tugas, menyatukan thread kerja, dan membebaskan driver dalam urutan tetap.

`SystemClock` menggunakan `Instant` sebagai titik nol, bacaan berupa nanodetik monoton yang tidak termasuk waktu hibernasi sistem.

### Konteks Core dan Tugas

`CoreContext` memegang antrean siap, tabel tugas aktif, timer wheel, kotak masuk tiket antarkore, dan pool blocking.

- `new`, `with_now_ns`: buat dari nol atau dari bacaan yang diberikan.
- `enter`: masuk ke konteks hingga guard di-destructor; `spawn` menurunkan tugas.
- `drive_budget`, `drive_until_idle`, `drain_remote`: jalankan satu putaran anggaran kolaboratif, jalankan hingga idle, atau hanya proses tiket remote.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: dorong dan kueri timeline.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` adalah antrean siap tanpa alokasi, menyediakan `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear`, dan kueri panjang; `drive_budget` mengembalikan `DriveStat { polled, has_more }`. Bentuk tetap digambarkan oleh konstanta `L1_RING_CAP`, `LIFO_STREAK_MAX`, dan `COOP_BUDGET`.

`spawn_local` dan `try_spawn_local` menurunkan tugas ke konteks yang sedang masuk; `yield_now` mengorbankan satu putaran dan menyerahkan penjadwalan ulang ke sisi FIFO. `RawTask` dan `LocalWakeHandle` menyediakan penjadwalan, pembatalan, bangun, dan join di level tugas; `TaskSched` adalah kontrak penjadwal yang dibawa tugas, `TaskHdr` adalah header tugas tetap 56 byte, dan `current_owner_id` mengembalikan nomor pemilik thread saat ini.

`JoinHandle<T>` mengimplementasikan `Future<Output = io::Result<T>>`, menyediakan `is_finished`, `cancel`, `detach`, dan `abort`. `JoinResultExt` menyediakan `exec_error`, `is_cancelled`, `is_panicked`, dan `unwrap_or_cancel` pada hasil, sehingga pembatalan dan panic dapat ditangani secara berbeda.

### Penjadwalan Waktu

`TimerWheel` adalah timer wheel peta bit empat tingkat; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` mencakup pemasangan, pembatalan, dorongan, dan kueri; `TOTAL_SLOT`, `WHEEL_SPAN`, dan `NS_PER_TICK` menggambarkan skala tetapnya.

`sleep` dan `sleep_until` mengembalikan `Sleep` yang menyematkan `TimerNode` tanpa alokasi memori; `timeout` dan `timeout_at` mengembalikan `Timeout<F>`, melaporkan `Elapsed` saat timeout; `interval` mengembalikan `Interval`, `tick` mendorong per periode dan melompati beat yang menumpuk. `Deadline` menerima `Instant` atau bacaan nanodetik.

`register_reclaim`, `try_register_reclaim`, dan `unregister_reclaim` mengelola hook reclaim 1 Hz yang masuk ke konteks, dengan periode `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` melaporkan jumlah node yang terpicu dan hook yang dijalankan dalam satu dorongan.

### Pool Blocking

`BlockingPool` baru membuat thread kerja pertama saat `spawn` pertama kali; thread yang idle melampaui `idle_timeout` keluar dengan sendirinya.

- `new`, `with_wake`: buat tanpa atau dengan sumber bangun siklus.
- `spawn`: kirimkan closure dan kembalikan `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: amati penghitung atau tutup pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: batas default `DEFAULT_MAX_THREAD`, idle default `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` mengimplementasikan `Future<Output = io::Result<R>>`, menyediakan `is_finished`, `cancel`, dan `abort`; melepas handle berarti membatalkan tugas.
- `spawn_blocking` dan `try_spawn_blocking`: kirimkan closure ke konteks yang sedang masuk.

### Bangun Antarkore dan Error

`WakeDrainQueue` adalah kotak masuk tiket di sisi thread pemilik; `set_remote_wake` memasang sumber bangun siklus; `WakeReturn` adalah handle produsen yang diserahkan ke thread remote; `WakerRef` adalah waker pinjam yang tidak menaikkan count.

Kotak masuk setiap konteks core terdaftar di registry sharding berdasarkan thread pemilik dan nomor konteks; handle produsen diambil berdasarkan nomor hanya saat tiket tugas kembali. Pendaftaran dihapus hanya saat kotak masuk ditutup; tiket terlambat dilepaskan di tempat oleh pengirim.

`ExecError` membedakan pembatalan tugas, panic tugas, executor tidak ada, dan executor telah ditutup; dapat dikonversi ke `std::io::Error`.
