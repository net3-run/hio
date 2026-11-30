[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Teras penjadualan teras tunggal hio. Satu thread pelayan sistem memiliki satu teras pelaksanaan secara eksklusif; tugas, barisan antrean sedia, roda pemasa, dan kolam blok kesemuanya milik thread tersebut. Laluan panas penjadualan tidak menggunakan kunci dan tidak mengeluarkan arahan atomik.

Ia menyediakan tiga perkara ke lapisan atas: mencipta dan mengaktifkan tugas, mengaktifkan tugas mengikut garis masa tamat, dan menyerahkan panggilan blok kepada thread di luar teras. Peristiwa siap dihantar oleh pemandu pihak pemanggil, justeru teras yang sama boleh dijalankan pada pemandu platform sebenar mahupun pada backend ujian penentuanan bermemori tulen.

## Ciri-ciri Inti

- Pengiraan rujukan berbias: Kepala tugas 56 bait menggunakan pengiraan biasa pada thread pemilikan; hanya pengaktif yang diklon silang-teras yang menggunakan pengiraan jauh. Pengaktifan tempatan, klon, dan pelepasan kesemuanya merupakan baca-tulis biasa.
- Tugas tidak memegang rujukan: Tugas yang dilahirkan melalui konteks teras hanya merekodkan thread induk dan nombor konteks, menjimatkan satu pengiraan rujukan bagi penciptaan dan pelepasan masing-masing; peti masuk hanya mencari mengikut nombor apabila tiket mengalir semula.
- Barisan antrean sedia tanpa alokasi: Gelung tetap 2 KB sentiasa mendiami sandaran L1, disertai satu slot pengaktifan terkini dan satu senarai rentai limpahan invusif yang memperkualisi medan kepala tugas; apabila puncak berlalu, barisan kembali kepada penggunaan tetap.
- Pemasa masa tetap: Roda peta bit empat tahap dengan 64 slot sebanyak 4 KB; garis masa tamat seterusnya dicari sekali melalui putaran peta bit dan kiraan sifar ekor; slot kosong kesemuanya dilewati.
- Pemulihan memori menganggur: Hook pemulihan 1 Hz bergerak seiring kitaran; jadual slot, kolam penimbal, atau pemandu boleh memulangkan memori fizikal menganggur melalui jalan ini tanpa memerlukan tugas pengesanan khas.
- Kolam blok mulakan malas: Thread pekerja hanya diciptakan oleh tugas blok pertama; selepas tamat tempoh menganggur, thread mengundurkan diri sendiri; teras yang tidak menggunakan keupayaan blok tidak meninggalkan sebarang thread.
- Penutupan berurutan: Pelaksana dahulu menutup pengaktifan akar, kemudian membatalkan tugas aktif, mengosongkan roda pemasa, menyatukan thread pekerja, dan akhirnya membebaskan pemandu; pengaktifan lewat hanya akan mengenai isyarat yang telah ditutup.

## Susun Atur Fail

| Fail                    | Kandungan                                                                                      |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Gambaran umum peringkat pakej dan eksport antara muka awam.                                    |
| `src/task.rs`           | Kepala tugas, pengiraan rujukan berbias, mesin keadaan, dan pemegang tugas asal.               |
| `src/waker.rs`          | Jadual pengaktif dwi-laluan, pengaktif pinjam, dan peti masuk tiket silang-teras.              |
| `src/queue.rs`          | Gelung sedia, senarai rentai limpahan, bajet kerjasama, dan konteks teras.                     |
| `src/timer.rs`          | Roda pemasa, primitif tidur dan tamat tempoh, penjadualan berkala, dan hook pemulihan.         |
| `src/blocking.rs`       | Kolam thread blok yang dicipta semasa diperlukan dan mengundurkan diri semasa menganggur.      |
| `src/exec.rs`           | Kitaran pelaksana, jam sistem, dan urutan penutupan.                                           |
| `src/join.rs`           | Pemegang sambungan tugas dan peluasan hasil.                                                   |
| `src/error.rs`          | Punca kegagalan tugas.                                                                         |
| `examples/exec_loop.rs` | Demonstrasi penuh: cipta tugas, lepaskan, penjadualan, blok, dan pembersihan semasa penutupan. |

## Penggunaan dan Antara Muka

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

Demonstrasi penuh boleh dirujuk dalam `examples/exec_loop.rs`, dijalankan pada backend ujian penentuanan.

## Antara Muka

### Pelaksana

`Executor<D, C = SystemClock>` mengikat satu konteks teras dengan satu pemandu.

- `new`, `with_driver_clock`, `with_clock`: masing-masing membina dengan jam sistem, jam pemandu sendiri, atau jam arbitrary.
- `driver`, `ctx`, `local_wake`, `enter`: mengambil pemandu, konteks teras, pemegang pengaktifan kitaran, atau memasuki konteks.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: melahirkantugas, menghantar closure blok, dan menetapkan konfigurasi kolam sebelum penciptaannya.
- `register_reclaim`, `unregister_reclaim`: menambah atau membuang hook pemulihan 1 Hz.
- `block_on`：Memacu future akar. Setiap pusingan, kosongkan tiket antara teras terlebih dahulu, majukan roda masa dan rentak pengumpulan semula, laksanakan satu pusingan bajet kolaborasi; laluan pantas teras tunggal terus masuk pusingan seterusnya apabila kuaran setempat, tiket belum diproses, atau penyiakan akar masih mempunyai kerja, dan hanya menunggu apabila ketiganya kosong. Jika tiada pemasa dan `has_dirty_reclaim()` pemandu adalah palsu, masukkan `None` untuk penyumbatan tanpa had; sebaliknya, tunggu terhad mengikut masa akhir terdekat. Pemeriksaan kuaran kosong setempat hanya membaca kaunter panjang, tidak mengimbas gelang siap sedia. Masuk semula di dalam future yang dipacunya sendiri akan menghasilkan ralat segera.
- Mewujudkan `Clock` dan `LocalSpawn`; pemusnahan mengikut urutan tetap: tutup isyarat, batalkan tugas, satukan thread pekerja, dan bebaskan pemandu.

`SystemClock` menggunakan `Instant` sebagai asalan, bacaan dalam nanosaat monotonic, dengan waktu tiduran sistem dikecualikan.

### Konteks Teras dan Tugas

`CoreContext` memegang barisan antrean sedia, jadual tugas aktif, roda pemasa, peti masuk tiket silang-teras, dan kolam blok.

- `new`, `with_now_ns`: mencipta daripada sifar atau bacaan yang diberi.
- `enter`: memasuki konteks sehingga penjaga dimusnahkan; `spawn` melahirkantugas.
- `drive_budget`, `drive_until_idle`, `drain_remote`: melaksanakan satu pusingan bajet kerjasama, berjalan sehingga menganggur, atau hanya memproses tiket jauh.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: menggerakkan dan menanyai talian masa.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` ialah barisan antrean sedia tanpa alokasi, menyediakan `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear`, dan query panjang; `drive_budget` mengembalikan `DriveStat { polled, has_more }`. Bentuk tetap diterangkan oleh pemalar `L1_RING_CAP`, `LIFO_STREAK_MAX`, dan `COOP_BUDGET`.

`spawn_local` dan `try_spawn_local` melahirkantugas ke konteks semasa yang dimasuki; `yield_now` melepaskan sekali dan menyerahkan susun semula ke hujung FIFO. `RawTask` dan `LocalWakeHandle` menyediakan penjadualan peringkat tugas, pembatalan, pengaktifan, dan sambungan; `TaskSched` ialah kontrak penjadual yang dibawa oleh tugas, `TaskHdr` ialah kepala tugas tetap 56 bait, dan `current_owner_id` mengembalikan nombor pemilikan thread semasa.

`JoinHandle<T>` mewujudkan `Future<Output = io::Result<T>>`, menyediakan `is_finished`, `cancel`, `detach`, dan `abort`. `JoinResultExt` menyediakan `exec_error`, `is_cancelled`, `is_panicked`, dan `unwrap_or_cancel` pada hasil, membolehkan pembatalan dan panik diproses secara berbeza.

### Penjadualan

`TimerWheel` ialah roda pemasa peta bit empat tahap; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` meliputi pemasangan, pembatalan, penggerakkan, dan pertanyaan; `TOTAL_SLOT`, `WHEEL_SPAN`, dan `NS_PER_TICK` menerangkan skala tetapnya.

`sleep` dan `sleep_until` mengembalikan `Sleep` dengan `TimerNode` terbenam, tanpa alokasi memori; `timeout` dan `timeout_at` mengembalikan `Timeout<F>`, tamat tempoh melapor `Elapsed`; `interval` mengembalikan `Interval`, `tick` menggerakkan mengikut kitaran dan melewati takat yang bertimbun. `Deadline` menerima `Instant` atau bacaan nanosaat.

`register_reclaim`, `try_register_reclaim`, dan `unregister_reclaim` mengurus hook pemulihan 1 Hz untuk konteks yang dimasuki, dengan kitaran `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` melaporkan bilangan nod yang aktif dan bilangan hook yang dilaksanakan dalam satu penggerakkan.

### Kolam Blok

`BlockingPool` hanya mencipta thread pekerja pertama pada `spawn` pertama; thread yang menganggur melebihi `idle_timeout` mengundurkan diri sendiri.

- `new`, `with_wake`: mencipta tanpa atau dengan sumber pengaktifan kitaran.
- `spawn`: menghantar closure dan mengembalikan `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: memerhati kiraan atau menutup kolam.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: had lalai `DEFAULT_MAX_THREAD`, menganggur lalai `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` mewujudkan `Future<Output = io::Result<R>>`, menyediakan `is_finished`, `cancel`, dan `abort`; membuang pemegang membatalkan tugas.
- `spawn_blocking` dan `try_spawn_blocking`: menghantar closure ke konteks semasa yang dimasuki.

### Pengaktifan Silang-Teras dan Ralat

`WakeDrainQueue` ialah peti masuk tiket pada sisi thread pemilikan; `set_remote_wake` memasang sumber pengaktifan kitaran; `WakeReturn` ialah pemegang pengeluar yang diserahkan kepada thread jauh; `WakerRef` ialah pengaktif yang dipinjam dan tidak menambah kiraan.

Peti masuk setiap konteks teras didaftarkan dalam fail pendaftaran berkeping mengikut thread pemilikan dan nombor konteks; pemegang pengeluar hanya diambil mengikut nombor apabila tiket tugas mengalir semula. Pendaftaran dibatalkan hanya apabila peti masuk ditutup; tiket lewat dibebaskan oleh penghantar di lokasi.

`ExecError` membezakan pembatalan tugas, panik tugas, tiada pelaksana, dan pelaksana telah ditutup, dan boleh ditukar kepada `std::io::Error`.
