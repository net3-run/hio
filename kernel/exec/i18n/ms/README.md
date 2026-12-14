# hio_exec

Teres penjadwalan teras tunggal hio. Satu helai sistem operasi mendominasi satu teres eksekusi; tugas, barisan sedia, roda masa dan kolam blokir semua dimiliki oleh helai tersebut; laluan panas penjadwalan tidak berkunci dan tidak menghantar arahan atomik。

Ia menyediakan tiga perkara ke lapisan atas: mencipta dan mengaktifkan tugas, mengaktifkan tugas mengikut garis masa tamat, dan menyerahkan panggilan blok kepada thread di luar teras. Peristiwa siap dihantar oleh pemandu pihak pemanggil, justeru teras yang sama boleh dijalankan pada pemandu platform sebenar mahupun pada backend ujian penentuanan bermemori tulen.

## Ujian Prestasi

${ ./bench.md }

## Ciri-ciri Inti

- Pengiraan rujukan berbias: Kepala tugas 56 bait menggunakan pengiraan biasa pada thread pemilikan; hanya pengaktif yang diklon silang-teras yang menggunakan pengiraan jauh. Pengaktifan tempatan, klon, dan pelepasan kesemuanya merupakan baca-tulis biasa.
- Slot tugas berhalaman: lima kelas saiz 128 hingga 2048 bait dijemput 16 bait, dibelahkan daripada halaman 16 KiB; setiap teres mengekang blok kosong dalam kumpul; laluan panas terbitan dan siap tidak menghantar arahan atomik, alamat tidak berubah sepanjang tempoh hidup tugas; apabila semua blok halaman penuh dikembalikan, halaman diserahkan terus kepada pembagi global; kelas saiz yang tidak digunakan selama satu denyut 1 Hz berturut juga mengemparkan blok kumpul balik ke halaman, teres kosong dengan itu tidak memegang memori untuk masa lama。Fujur yang memerlukan penjajaran melebihi 16 bait kembali kepada pembahagian tumbuk berasingan。
- Pengaktifan akar sifar atomik: pengaktif futur akar `block_on` meletakkan kiraan rujukan dan bit pengaktif dalam unit biasa helai pemilik; pengaktifan tempatan, klon dan pelepasan tidak menghantar arahan atomik; hanya pengaktif yang diklon ke helai lain naik ke rujukan kuat dan meneruskan ke gelung melalui medan atomik。Pengaktifan rentas teres dihantar melalui satu slot hook tanpa kunci, tidak lagi mengunci untuk setiap pengaktifan; semasa isyarat penutupan, tunggu dahulu isyarat rentas teres yang sedang berjalan untuk keluar, kemudian tukar rujukan tempatan yang masih ada kepada kiraan rujukan kuat; pengaktif lewat ditarik balik oleh helai terakhir yang melepaskannya。
- Gelung masuk sekali: eksekutor hanya masuk konteks sekali setiap pusingan; tiket pengaktifan, kemajuan masa dan penggerak tugas memakai semula keadaan masuk yang sama; pusingan tanpa penentu mengumpula balik jam secara malas mengikut denyut 64 pusingan; gelung kosong atau tempatan sepenuhnya tidak lagi memanggil jam setiap pusingan。
- Pendakian adaptif didorong pengaktifan jarak jauh: hanya apabila tiket benar-benar mengalir balik rentas teres, atau futur akar memerhati pengaktifan jarak jauh, bajet berhenti dibuang semula kepada `SHORT_SPIN_CNT`; setiap putaran pendakian yang tidak menunggu kerja akan dipangkah separuh。Gelung I/O teres tunggal sahanya dengan itu sifar pendakian sebelum menunggu teras, dan semasa letusan pengeluar jarak jauh, dapat menangkap pengaktifan seterusnya yang menyusul。
- Tugas tidak memegang rujukan: tugas yang diterbitkan melalui konteks teres hanya merekodkan nombor konteks, penunjuk peti masuk dan janaan; penjanaan dan pelepasan masing-masing menjimatkan satu kiraan rujukan; tiket rentas teres terus ke peti masuk tersebut, tidak lagi mengimbas registri global。Peti masuk dipulihkan mengikut janaan; tiket tamat tarikh dikembalikan kepada penghantar, maka pengaktif lewat tidak akan menulis ke konteks baharu。
- Barisan antrean sedia tanpa alokasi: Gelung tetap 2 KB sentiasa mendiami sandaran L1, disertai satu slot pengaktifan terkini dan satu senarai rentai limpahan invusif yang memperkualisi medan kepala tugas; apabila puncak berlalu, barisan kembali kepada penggunaan tetap.
- Pemasaan masa tetap: roda masa peta bit empat peringkat, 64 slot, menggunakan jumlah 4 KB. Tarikh akhir seterusnya dikira sekali gus melalui putaran peta bit dan pengiraan sifar hujung, dengan semua slot kosong dilangkau; disediakan juga `TimerSlot` berasingan yang boleh dipasang semula dan dibatalkan di tempat. `with_tick_ns` boleh mengubah skala kepada 250 µs atau 500 µs; susun atur 64 slot empat peringkat dan penggunaan 4 KB tidak berubah, tempoh yang boleh diwakili oleh satu pusingan penuh memendek mengikut skala. Tarikh akhir subskala menggunakan laluan pantas nanosaat yang tepat; selagi belum tiba masanya, senarai berantai tidak diubah. Apabila bersambung merentasi peringkat, keseluruhan senarai berantai yang tamat tempoh diagihkan semula secara pukal, manakala urutan FIFO dikekalkan dalam slot yang sama. Pembatalan pukal hanya melakukan pengiraan semula sekali selepas mengalih keluar nilai minimum semasa, bagi mengelakkan pengimbasan semula satu persatu.
- Jam dinding lengai dan cangkuk selepas kebangkitan: `now_ns` / `now_ms` membaca jam monotonik yang dikumpulkan oleh pelaksana bagi setiap pusingan; `wall_clock_us` / `wall_clock_ms` menggunakan penentukuran lengai untuk mengelakkan panggilan sistem `clock_gettime` yang kerap; `register_wake_hook` membenarkan kumpulan sambungan atau mesin keadaan mendaftar panggilan balik berkos rendah selepas kembali daripada kebangkitan kernel, mengikut generasi.
- Penjadualan kumpulan berpemberat: kumpulan penjadualan pembantu memilih berdasarkan masa operasi maya berskala minimum. Penukaran kuota kini menggunakan songsangan tetap yang telah diprakira; satu pendaraban-penambahan dan satu anjakan kanan sudah cukup untuk mengebil, tanpa lagi pembahagian integer. Setiap pertanyaan mengebil berdasarkan perbezaan jam dinding; pengebilan sekali dihadkan oleh hirisan kolaboratif, dan masa yang diambil alih oleh sistem operasi daripada bebenang teras tidak dicatatkan ke dalam kumpulan yang diambil alih. Sekatan sebenar dalam `poll` juga hanya dicatatkan sebagai satu hirisan, kerana ia telah menguasai keseluruhan teras dan tugas yang disekat sepatutnya diserahkan kepada kumpulan sekatan. Teras yang tidak pernah menggunakan kumpulan pembantu akan melangkau sepenuhnya penetapan semula masa lengang.
- Pemulihan memori kosong: hook pemulihan 1 Hz maju mengikut gelung; jadual slot, kolam penimbal atau pemandu boleh memulakan memori fizikal kosong, tanpa tugas penentuaan khusus; hook disimpan dalam jadual slot padat berjana; nyahdaftar dan semakan aktif kedua-duanya masa pemalar; rakaman denyut menggunakan semula penimbal yang sama; semasa operasi stabil, tidak membahagikan lagi; kelas saiz kosong dalam jadual slot tugas juga digantung pada denyut ini; dan hanya apabila ada blok kumpul yang benar-benar wujud, masa pemulihan seterusnya dimasukkan ke dalam had berhenti。
- Kolam blokir mulakan malas: helai kerja hanya dicipta apabila tugas blokir pertama; helai keluar sendiri selepas tamat masa kosong; teras yang tidak menggunakan keupayaan blokir tidak meninggalkan helai; keputusan dikembalikan melalui laluan nilai tunggal tanpa kunci; pihak menunggu tidak berkunci semasa mengimbas; pembatalan dan penutupan kolam kedua-duanya ditukarkan kepada ralat yang jelas。
- Penutupan berurutan: Pelaksana dahulu menutup pengaktifan akar, kemudian membatalkan tugas aktif, mengosongkan roda pemasa, menyatukan thread pekerja, dan akhirnya membebaskan pemandu; pengaktifan lewat hanya akan mengenai isyarat yang telah ditutup.
- Laluan berganda `no_std` + `alloc`: ciri `std` lalai menyediakan jam sistem, kolam helai blokir dan penukaran ralat pustaka standard; selepas ciri lalai dimatikan, teras penjadwalan, roda masa dan peti masuk tiket dikompilasi sepenuhnya; keadaan tempatan ditampung oleh antara muka slot bersepadu; platform bare boleh menggunakan `register_bare_tls_hook` untuk mendaftar panggilan balik "nombor teres semasa + penunjuk slot per-teras"; apabila tidak didaftarkan, kembali ke slot statik terbina teres 0。

## Susun Atur Fail

- `src/lib.rs`: Gambaran keseluruhan peringkat pakej dan eksport antara muka awam.
- `src/task/`: Kepala tugas, kiraan rujukan bias, mesin keadaan dan pemegang tugas mentah.
- `src/slab.rs`: Cache slot tugas mengikut kelas saiz bagi setiap teras, pembahagian halaman 16 KiB dan pemulihan peringkat halaman.
- `src/tls.rs`: Slot seragam bagi keadaan setempat teras, keadaan setempat bebenang hos dan panggilan balik slot mod mentah.
- `src/cold_mutex.rs`: Eksklusi laluan sejuk: `Mutex` hos atau kunci putaran satu bait mod mentah.
- `src/portable.rs`: Penumpuan panik, penamatan akibat limpahan kiraan rujukan dan undur pelepasan giliran.
- `src/waker.rs`: Jadual kebangkitan dwilaluan, peminjam alat kebangkitan dan peti masuk tiket rentas teras.
- `src/queue/`: Gelanggang sedia, senarai berantai limpahan, bajet kolaboratif dan konteks teras.
- `src/timer/`: Roda masa, primitif tidur dan tamat tempoh, pemasaan berkala dan cangkuk pemulihan.
- `src/blocking.rs`: Kumpulan bebenang sekatan yang dicipta mengikut keperluan dan keluar apabila lengang (hanya `std`).
- `src/exec/`: Gelung pelaksana, jam sistem dan urutan penutupan.
- `src/join.rs`: Pemegang sambungan tugas dan peluasan hasil.
- `src/comb.rs`: `join`, `try_join`, `select` dan `Either` tanpa alokasi.
- `src/error.rs`: Punca kegagalan tugas.
- `examples/exec_loop.rs`: Demonstrasi lengkap: tugas terbitan, pelepasan giliran, pemasaan, sekatan dan pembersihan semasa penutupan.

## Penggunaan dan Antara Muka

```rust
//! Menggerakkan satu `Executor` di atas backend mock deterministik: terbitkan tugas,
//! kolaborasi pelepasan, tunggu `sleep`, `interval` dan `timeout`, muat turun satu
//! penutup blokir, gantung hook pemulihan 1 Hz, dan tunjukkan apabila eksekutor
//! dilepaskan, tugas latar belakang dibatalkan。

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Mengira bilangan denyut pemulihan yang diterima。
struct TickHook {
  /// Bilangan denyut yang diterima。
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Setkan satu tanda apabila futur yang memilikinya dibuang。
struct DropProbe {
  /// Tanda dikongsi dengan helai utama。
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Nilai yang dikumpulkan untuk demonstrasi。
struct Summary {
  /// Output tugas terbitan, dibaca melalui `JoinResultExt`。
  joined: u32,
  /// Output tugas diterbitkan melalui pintu bebas。
  nested: u32,
  /// Output penutup blokir yang dimuat turun。
  offloaded: u32,
  /// Bilangan denyut pemulihan yang diterima semasa tidur futur akar。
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
    // Tugas terbitan melepas tiga kali sebelum menghasilkan nilai。
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Pintu bebas menunjuk ke konteks yang dimasuki oleh helai ini。
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Penutup blokir berjalan di luar teras, dan melaporkan hasil melalui gelung。
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Satu denyut setiap kitaran, disediakan oleh roda masa 4 KB yang sama。
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Sleep dalaman melebihi tamat masa, maka perlumbaan tamat lebih dahulu。
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Tugas yang dibatalkan melaporkan pembatalan, bukan nilai pulangan。
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Setelah jam simulasi melepasi satu selang, hook 1 Hz dipicu。
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Tugas latar belakang berhenti di sini; eksekutor yang dibuang akan membatalkannya。
    // Probes ditangkap oleh futur, maka tugas yang tidak dikimaskan masih akan membuangnya。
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

`Executor<D, C = SystemClock>` ialah alias `ExecutorWithClock<D, C>` di bawah `std`, mengikat satu konteks teres dengan satu pemandu; bare tidak mempunyai jam sistem, maka `Executor<D, C>` mesti menyatakan jenis jam secara eksplisit。Struktur generik tunggal memikul kedua-dua bina pada masa yang sama; gelung dan urutan penutupan hanya ditulis sekali。

- `new`, `with_driver_clock`, `with_clock`: membina masing-masing dengan jam sistem, jam pemandu sendiri atau sebarang jam; `new` hanya tersedia di bawah `std`。
- `driver`, `ctx`, `local_wake`, `enter`: mengambil pemandu, konteks teras, pemegang pengaktifan kitaran, atau memasuki konteks.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: terbitkan tugas, hantar penutup blokir, tetapkan konfigurasinya sebelum kolam dicipta; dua yang terakhir hanya wujud di bawah `std`。
- `set_poll_budget`, `poll_budget`: pasang atau baca bajet imbas; `PollBudget` membahagikan bajet tugas kolaborasi dan bajet imbas-busy keadaan pengguna; `from_mode` memetakan `PollMode::BusyPoll` kepada tetingkap pendakian tidak melebihi 50 µs; strategi tunggu lain mengekalkan bajet gangguan。
- `register_reclaim`, `unregister_reclaim`: menambah atau membuang hook pemulihan 1 Hz.
- `block_on`: menggerakkan futur akar。Setiap pusingan, kosongkan dahulu tiket rentas teres, majukan roda masa dan denyut pemulihan, jalankan satu pusingan bajet kolaborasi; laluan pantas teres tunggal masuk terus ke pusingan berikutnya apabila barisan tempatan, tiket belum diproses atau pengaktifan akar masih ada kerja; hanya apabila ketiganya kosong barulah tunggu。Tanpa penentu dan `has_dirty_reclaim()` pemandu palsu, hantar `None` untuk blokir tak terhingga; jika tidak, tunggu terhad mengikut tamat masa terdekat。Keputusan barisan tempatan kosong hanya membaca kiraan panjang, tidak mengimbas cincin sedia。Pusingan di mana roda masa tiada tamat masa, tiada hook pemulihan dan pemandu bersih, melangkau bacaan jam; bacaan berhenti pada lokasi kemajuan terakhir; tamat masa relatif dan denyut kitaran yang digantung kemudian menggunakan jam untuk membaiki bacaan ini, kemudian diurai kepada masa mutlak。Masuk semula ke dalam futur yang dipandu sendiri akan terus memberi ralat。
- Mewujudkan `Clock` dan `LocalSpawn`; pemusnahan mengikut urutan tetap: tutup isyarat, batalkan tugas, satukan thread pekerja, dan bebaskan pemandu.

`SystemClock` menggunakan `Instant` sebagai titik asal, bacaan dalam nanometer monotonik, mengecualikan masa tidur sistem, hanya disediakan di bawah `std`。Di bare, pihak panggil menghantar `Clock` sendiri melalui `with_clock`。

### Konteks Teras dan Tugas

`CoreContext` memegang barisan antrean sedia, jadual tugas aktif, roda pemasa, peti masuk tiket silang-teras, dan kolam blok.

- `new`, `with_now_ns`: mencipta daripada sifar atau bacaan yang diberi.
- `enter`: memasuki konteks sehingga penjaga dimusnahkan; `spawn` melahirkantugas.
- `drive_budget`, `drive_until_idle`, `drain_remote`: melaksanakan satu pusingan bajet kerjasama, berjalan sehingga menganggur, atau hanya memproses tiket jauh.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: maju dan tanya garisan masa; `next_deadline_ns` membaca kumpul yang dibaiki setiap kali digantung, dicabut dan dimajukan; semakan sendiri tidak meminjam roda masa。
- `next_slab_reclaim_ns`: denyut 1 Hz pemulihan slot tugas kosong seterusnya, hanya dikembalikan apabila ada blok kumpul。
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` hanya wujud di bawah `std`.

Barisan sedia dipacu oleh `CoreContext::drive_budget` dan `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` dan `clear` merupakan butiran susun atur dalaman crate. `drive_budget` mengembalikan `DriveStat { polled, has_more }`. `COOP_BUDGET` ialah bajet kolaboratif awam; kapasiti gelanggang, had pengambilan berterusan LIFO dan bentuk tetap semuanya merupakan pemalar susun atur dalaman crate, yang tidak dinamakan oleh bahagian luar.

`spawn_local` dan `try_spawn_local` menerbitkan tugas ke konteks yang sedang dimasuki; `yield_now` melepas sekali dan menyerahkan susun semula ke hujung FIFO。`RawTask` menyediakan penjadwalan, pembatalan, pengaktifan dan penyambungan peringkat tugas; `TaskSched` ialah kontrak penjadwal yang dibawa oleh tugas; `TaskHdr` ialah kepala tugas 56 bait tetap; `current_owner_id` mengembalikan nombor pemilik helai semasa。

Tugas penyatuan yang menunggu `JoinHandle<T>` disusun ke hujung FIFO oleh pemberitahuan siap, bukan slot pengaktifan terbaru: tugas seperingkat yang baru siap biasanya tamat dalam pusingan yang sama; menjalankan penyatu dahulu hanya akan membuatnya blokir sekali lagi。`JoinHandle<T>` melaksanakan `Future<Output = ExecResult<T>>`; di `std`, alias ini ialah `io::Result<T>`; di bare, `hio_trait::IoResult<T>` yang tidak bergantung pada pembahagian; menyediakan `is_finished`, `cancel`, `detach` dan `abort`。`JoinResultExt` menyediakan `exec_error`, `is_cancelled`, `is_panicked` dan `unwrap_or_cancel` pada hasil, membolehkan pembatalan dan panic dibezakan。

### Penjadualan

`TimerWheel` ialah roda masa peta bit empat peringkat; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` dan `next_deadline_ns` meliputi pemasangan, pembatalan, kemajuan dan pertanyaan; `SLOT_CNT` dan `WHEEL_SPAN` ialah pemalar susun atur dalaman crate, `NS_PER_TICK` ialah skala lalai awam, manakala `NS_PER_TICK_NZ` ialah bentuk `NonZeroU64` yang digunakan oleh pembina skala; `tick_ns` dan `span_ns` melaporkan skala masa operasi dan tempoh maksimum yang boleh diwakili. `WHEEL_SPAN` sentiasa dikira mengikut skala (2²⁴ denyutan), justeru `span_ns = WHEEL_SPAN × tick_ns`: secara lalai, 1 ms bersamaan kira-kira 4.7 jam, 250 µs kira-kira 70 minit, dan 125 µs kira-kira 35 minit.

`sleep` dan `sleep_until` mengembalikan `Sleep` yang menampar `TimerNode`, tidak membahagikan memori; nod dimulakan di tempat pada imbasan pertama, maka `Timeout` dalaman yang sedia dan tidak pernah dikimaskan hanya menulis deskripsi tamat masa, tidak membina nod; `node` mengembalikan `None` sebelum imbasan pertamanya。`timeout` dan `timeout_at` mengembalikan `Timeout<F>`; tamat masa melaporkan `Elapsed`; `interval` mengembalikan `Interval`; `tick` maju mengikut kitaran dan melangkau denyut tertunggak。`Deadline` menerima `Instant` (hanya `std`) atau bacaan nanometer。

`register_reclaim`, `try_register_reclaim` dan `unregister_reclaim` menguruskan cangkuk pemulihan 1 Hz yang memasuki konteks, dengan kitaran `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` melaporkan bilangan nod yang dicetuskan dan bilangan cangkuk yang dilaksanakan dalam satu kemajuan. Pendaftaran berlaku dalam konteks yang dimasuki semasa panggilan atau dalam konteks yang dinamakan oleh `Executor`/`CoreContext`. `ReclaimId` yang dikembalikan mencatatkan konteks pemilik dan kunci slot bersama generasinya, serta bersifat `!Send`: pembatalan hanya menyemak pemilik, tanpa mengira konteks yang sedang dimasuki; jika pemilik dimusnahkan, ia mengembalikan `false`.

`WeakReclaim<T>` didaftarkan selepas menurunkan `Rc<T>` kepada rujukan lemah; rentak pengambilan semula tidak memanjangkan jangka hayat pemilik: setiap rentak hanya mencuba menaik taraf sekali, apabila pemilik telah dibebaskan ia menjadi operasi kosong, `is_alive` dan `has_reclaim` kedua-duanya mengembalikan `false`, dan gelung melahu seterusnya digantung tanpa had berdasarkan keadaan ini。`new` membungkus pemilik, manakala `is_alive` menyemak secara langsung sama ada ia masih hidup。

### Kolam Blok

Kolam blokir sepenuhnya di bawah ciri `std`。`BlockingPool` hanya mencipta helai kerja pertama pada `spawn` pertama; helai yang kosong melebihi `idle_timeout` keluar sendiri。

- `new(cfg)`, `with_wake(cfg, wake)`: mencipta kolam mengikut konfigurasi, yang kedua turut dilengkapi dengan sumber pengaktifan gelung。
- `spawn`: menghantar closure dan mengembalikan `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: memerhati kiraan atau menutup kolam.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: had lalai `DEFAULT_MAX_THREAD`, kosong lalai `DEFAULT_IDLE_TIMEOUT`; `worker_init` ialah hook yang dijalankan sekali sebelum tugas pertama setiap helai kerja, lalai tiada operasi; platform boleh menggunakannya untuk menetapkan pengikatan teres kecekapan atau QoS latar belakang。
- `BlockingHandle` mewujudkan `Future<Output = io::Result<R>>`, menyediakan `is_finished`, `cancel`, dan `abort`; membuang pemegang membatalkan tugas.
- `spawn_blocking` dan `try_spawn_blocking`: menghantar closure ke konteks semasa yang dimasuki.

### Pengaktifan Silang-Teras dan Ralat

`WakeDrainQueue` ialah peti masuk tiket di sisi thread pemilik, `set_remote_wake` memasang sumber pengaktifan gelung; `WakeReturn` ialah pemegang pengeluar yang diserahkan kepada thread jauh。

Tiket rentas teras terus dihantar ke penunjuk peti masuk yang direkodkan dalam tugas, tanpa melalui sebarang daftar atau mengunci; peti masuk digunakan semula mengikut generasi, dan tiket yang generasinya tidak sepadan akan dikembalikan begitu sahaja kepada pengirim, justeru alat kebangkitan yang lewat tidak akan ditulis ke dalam konteks baharu; apabila konteks dimusnahkan, peti masuknya dikembalikan ke kumpulan guna semula dalam proses, bukannya dibatalkan pendaftaran.

`ExecError` membezakan pembatalan tugas, panic tugas, tiada eksekutor dan eksekutor telah ditutup; di `std` ditukar kepada `std::io::Error`; di bare, ditukar kepada `hio_trait::IoError`, dengan sebab khusus dikodkan dalam medan kod sistem asal; `JoinResultExt` dengan itu masih dapat membezakan pembatalan dan panic。`TaskWakeRef` kekal 8 bait pemegang sifar atomik; `TaskHdr` kekal 56 bait; kedua-duanya ditambat oleh `assert_size!` masa kompil。

## Perincian Ujian Prestasi

${ ./bench/detail.md }
