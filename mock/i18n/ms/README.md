[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

Backend kekacauan deterministik hio menyediakan penyuntikan gangguan yang boleh diulang, sistem fail dan rangkaian dalam memori tulen, serta jam yang didorong secara manual bagi gelung peristiwa teras tunggal. Ia meletakkan penyerahan, penyempurnaan, pembatalan dan pemuliharaan bagi operasi model penyempurnaan dalam gelung ujian yang sama, membolehkan laluan nol-salinan, penyewaan penampan dan pemuliharaan halaman dipengesahkan berulang kali tanpa kernel sebenar.

## Ciri Utama

- Penyuntikan gangguan teras tunggal: Semua operasi berbaris dalam pemandu pada benang yang sama, mengikut benih menyuntik penyempurnaan tidak-sekala, penghantaran pendek, kehabisan penampan urus dan penyempurnaan lewat.
- Jadual slot berhalaman: `PagedSlab` menggunakan halaman 4KB untuk menampung 64 slot dalam penerbangan, halaman kosong sepenuhnya dilepaskan pada paras air purata gerak eksponen semasa pemuliharaan berkala atau manual; pemuliharaan menaikkan `gen_floor`, penyempurnaan lewat tidak akan melanggar slot guna-semula.
- Nol-salinan dua fasa: `tcp_send_zc` pertama-tama menerima penyempurnaan dengan `MORE`, penampan masih dimiliki oleh kernel, kemudian `NOTIF` menggangu tugas dan menyerahkan kembali blok yang sama; apabila tugas dibuang, token `ManuallyDrop` membiarkan pemilikan kekal dalam slot, hanya dilepaskan apabila notifikasi tiba.
- Backend dalam memori tulen: `MockFs` menyimpan pokok direktori dan kandungan fail, `MockNet` menghubungkan hujung aliran dengan cincin bait, gram menyokong penghantaran dan penerimaan berpusat, pelepasan segmen dan bit notifikasi kongesti eksplisit.
- Penyuntikan isyarat keadaan memori: `SignalState` menggunakan senarai bebas slot untuk mengurus pemantauan `MockSignal`, `inject_signal` dan `inject_signal_err` mengunci penyampaian dan kerosakan mengikut petak isyarat, tiada peristiwa hilang antara `await` bersambung, tanpa memerlukan panggilan sistem dan arahan atomik.
- Jam manual: `MockClock` tidak membaca masa OS, didorong oleh gelung ujian langkah demi langkah, setiap langkah memajukan tepat satu milisaat.
- Boleh diulang mengikut benih: Benih `ChaosCfg` yang sama menghasilkan urutan gangguan yang sama, penunjuk dan perubahan slot halaman boleh dibandingkan ketik demi ketik.

## Susunan Fail

| Fail                     | Kandungan                                                                                                  |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Ekspor modul, semua antara muka awam diimport dari akar pakej.                                             |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs` dan aliran rawak.                                |
| `src/clock.rs`           | `MockClock` dan pemalar nanosaat per milisaat.                                                             |
| `src/wake.rs`            | `MockWake`, pendaftaran ganguan setempat benang dan nombor pemandu.                                        |
| `src/signal.rs`          | `SignalState`, `MockSignal` dan senarai bebas slot isyarat.                                |
| `src/topo.rs`            | `MockTopo` dan susun atur 12 pemproses tetap.                                                              |
| `src/fs.rs`              | `MockFs` pokok direktori dalam memori tulen dan pemegang `MockFile`.                                       |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` dan `MockUnboundSock`.                              |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, barisan operasi dan pelbagai tugas tersambungan.                             |
| `examples/mock_chaos.rs` | Demonstrasi lengkap: topologi, nol-salinan, pembatalan, fail, penampan sewa, pemuliharaan halaman dan jam. |

## Penggunaan dan Antara Muka

```rust
//! Drives the deterministic chaos backend on one thread: probes the simulated
//! topology, sends with the two-stage zero-copy path, cancels a future while
//! the kernel still owns its buffer, streams a mock file onto a mock socket,
//! rents managed receive buffers and shrinks the 4KB slot pages.

use std::{
  future::Future,
  path::Path,
  pin::pin,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_mock::{ChaosCfg, MockClock, MockDriver, MockPlatform, MockTopo, is_enobufs};
use hio_trait::{
  Clock, CoreKind, DriverCfg, FsDriver, IoDriver, NetDriver, OpenOpt, Placement, Platform,
  SendFileDriver, TcpDriver, Topology,
};

/// Seed of the reproducible fault stream.
const SEED: u64 = 0x5eed_cafe;
/// Payload of the zero-copy demonstration.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Payload written to the mock file.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Payload sent to the managed receive.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Nanoseconds in one simulated millisecond.
const NS_PER_MS: u64 = 1_000_000;
/// Slots submitted in the page-shrink demonstration, above two 4KB pages.
const BURST_CNT: usize = 130;

/// Polls `fut` between loop steps until it completes.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    let _ = driver.tick();
  }
}

/// Prints the 12-CPU, two-node topology and one core placement.
fn show_topo() {
  let topo = MockPlatform::probe_topo().expect("probe mock topology");
  let cpu_li = topo.allowed_cpu_li();
  let mut numa_li = Vec::new();
  for cpu in cpu_li {
    if !numa_li.contains(&cpu.numa) {
      numa_li.push(cpu.numa);
    }
  }
  let perf_cnt = cpu_li
    .iter()
    .filter(|cpu| cpu.kind == CoreKind::Perf)
    .count();
  let eff_cnt = cpu_li.len() - perf_cnt;
  let core_li = topo.select_core_li(4, Placement::PerfCoreFirst);
  let id_li: Vec<u16> = core_li.iter().map(|cpu| cpu.id).collect();

  MockTopo::reset_pin();
  let head = core_li.first().expect("one selected core");
  MockTopo::pin_current(head).expect("pin selected core");
  assert!(MockTopo::pin_verify(head.id));

  println!(
    "topo: {} CPU, {} NUMA node, {} perf, {} eff",
    cpu_li.len(),
    numa_li.len(),
    perf_cnt,
    eff_cnt,
  );
  println!("placement: {id_li:?}, pinned to CPU {}", head.id);
}

/// Runs the two-stage zero-copy send and returns the same buffer.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // First stage: the kernel posts `MORE` and keeps the buffer.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Second stage: `NOTIF` wakes the future and hands the same buffer back.
  let mut spin = 0;
  let (res, back) = loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      break out;
    }
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  };
  let sent = res.expect("zero-copy send");
  assert!(sent <= want);
  assert_eq!(back.len(), want);
  assert_eq!(&back[..sent], &ZC_TEXT[..sent]);

  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; want]));
  let got_len = res.expect("zero-copy receive");
  assert!(got_len <= sent);
  assert_eq!(&got[..got_len], &ZC_TEXT[..got_len]);
  println!("zero-copy: MORE then NOTIF, sent len {sent}, received len {got_len}");
}

/// Drops a zero-copy future while the kernel still owns its buffer.
fn show_cancel(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("cancel pair");
  let more_before = driver.chaos_stat().zc_more_cnt;
  let notif_before = driver.chaos_stat().zc_notif_cnt;
  let cancel_before = driver.chaos_stat().cancel_cnt;

  {
    let mut fut = pin!(driver.tcp_send_zc(&tx, b"orphan".to_vec()));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    assert_eq!(driver.live_slot_cnt(), 1);
  }

  // The future is gone, yet the slot still owns the buffer.
  assert_eq!(driver.chaos_stat().cancel_cnt, cancel_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let mut spin = 0;
  while driver.chaos_stat().zc_notif_cnt == notif_before {
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  }
  assert_eq!(driver.live_slot_cnt(), 0);
  println!("cancel: the orphaned buffer is released only after NOTIF");
}

/// Writes a mock file, reserves space and streams it onto a mock socket.
fn show_file(driver: &MockDriver) {
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(driver, driver.file_open(Path::new("/mock.bin"), opt)).expect("open file");
  let (res, _buf) = block_on(driver, driver.file_write_at(&file, FILE_TEXT.to_vec(), 0));
  let written = res.expect("write file");
  assert!(written <= FILE_TEXT.len());
  block_on(driver, driver.file_alloc(&file, 0, 4096)).expect("reserve file space");
  let stat = block_on(driver, driver.file_stat(&file)).expect("stat file");
  assert!(stat.is_file);
  assert!(!stat.is_dir);
  assert_eq!(stat.size, written as u64);

  let (tx, rx) = driver.tcp_pair().expect("send-file pair");
  let sent = block_on(driver, driver.send_file_raw(&file, &tx, 0, stat.size)).expect("send file");
  assert!(sent <= stat.size);
  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; FILE_TEXT.len()]));
  let got_len = res.expect("receive file stream");
  assert!(got_len <= sent as usize);
  assert_eq!(&got[..got_len], &FILE_TEXT[..got_len]);
  block_on(driver, driver.file_close(file)).expect("close file");
  println!(
    "file: wrote {written}, stat size {}, sent {sent}, received {got_len}",
    stat.size,
  );
}

/// Rents managed receive buffers and tolerates the injected exhaustion.
fn show_managed(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("managed pair");
  let pool = driver.buf_pool_new(2, 64).expect("managed pool");
  let (res, _buf) = block_on(driver, driver.tcp_send(&tx, MANAGED_TEXT.to_vec()));
  let sent = res.expect("managed send");
  assert!(sent <= MANAGED_TEXT.len());

  let mut rented_len = None;
  for _ in 0..8 {
    match block_on(driver, driver.tcp_recv_managed(&rx, &pool)) {
      Ok(buf) => {
        rented_len = Some(buf.as_slice().len());
        println!(
          "managed: len {} in a {} byte chunk, {} chunk free",
          buf.as_slice().len(),
          buf.cap(),
          pool.free_cnt(),
        );
        break;
      }
      Err(err) if is_enobufs(&err) => {
        println!("managed: injected ENOBUFS, retrying after one tick");
        let _ = driver.tick();
      }
      Err(err) => panic!("managed receive failed: {err}"),
    }
  }
  match rented_len {
    Some(len) => assert!(len <= sent),
    None => println!("managed: every attempt hit the injected ENOBUFS"),
  }
}

/// Fills several slot pages, then returns the idle pages to the allocator.
fn show_slab(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("slab pair");
  let mut fut_li = Vec::new();
  for _ in 0..BURST_CNT {
    fut_li.push(Box::pin(driver.tcp_send(&tx, b"page".to_vec())));
  }
  let page_before = driver.live_page_cnt();
  assert!(page_before >= 3);
  let _ = driver.tick();
  for fut in &mut fut_li {
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_ready());
  }
  drop(fut_li);
  assert_eq!(driver.live_slot_cnt(), 0);

  let floor_before = driver.slab_gen_floor();
  let reclaim_before = driver.reclaim_idle_cnt();
  driver.advance_clock(Duration::from_secs(1));
  for _ in 0..4 {
    driver.reclaim_idle();
  }
  // Let the late completions of the recycled pages arrive and be discarded.
  for _ in 0..4 {
    let _ = driver.tick();
  }
  let floor_after = driver.slab_gen_floor();
  let reclaim_after = driver.reclaim_idle_cnt();
  println!(
    "slab: {} page before, {} page after, {} page reclaimed, floor {floor_before} -> {floor_after}",
    page_before,
    driver.live_page_cnt(),
    reclaim_after - reclaim_before,
  );
  println!(
    "stale: {} injected, {} ignored",
    driver.chaos_stat().stale_cqe_injected_cnt,
    driver.chaos_stat().stale_cqe_ignored_cnt,
  );
  assert!(driver.live_page_cnt() < page_before);
}

/// Reads both clocks and advances the driver time by hand.
fn show_clock(driver: &MockDriver) {
  let mut clock = MockClock::new();
  clock.advance(Duration::from_millis(1));
  assert_eq!(Clock::now_ns(&clock), NS_PER_MS);
  assert_eq!(clock.tick_cnt(), 0);

  let before = Clock::now_ns(driver);
  driver.advance_clock(Duration::from_millis(5));
  let after = Clock::now_ns(driver);
  assert_eq!(after, before + 5 * NS_PER_MS);
  println!(
    "clock: MockClock {} ns, driver {} ns -> {} ns",
    Clock::now_ns(&clock),
    before,
    after,
  );
}

/// Prints the counters collected by the chaos engine.
fn print_summary(driver: &MockDriver) {
  let stat = driver.chaos_stat();
  println!(
    "chaos seed {SEED}: submit {}, complete {}, reorder {}, short {}, enobufs {}",
    stat.submit_cnt, stat.complete_cnt, stat.reorder_cnt, stat.short_io_cnt, stat.enobufs_cnt,
  );
  println!(
    "zc_more {}, zc_notif {}, cancel {}, orphan_drop {}, stale_inject {}, stale_ignore {}, reclaim {}",
    stat.zc_more_cnt,
    stat.zc_notif_cnt,
    stat.cancel_cnt,
    stat.orphan_drop_cnt,
    stat.stale_cqe_injected_cnt,
    stat.stale_cqe_ignored_cnt,
    stat.reclaim_page_cnt,
  );
  println!(
    "live slot {}, live page {}",
    driver.live_slot_cnt(),
    driver.live_page_cnt(),
  );
}

fn main() {
  show_topo();

  let chaos = ChaosCfg::new(SEED)
    .with_zc_notif_delay_max(2)
    .with_stale_cqe_pct(30)
    .with_enobufs_pct(25)
    .with_short_io_pct(15)
    .with_short_max_len(8)
    .with_reorder_pct(20)
    .with_reclaim_every_tick(8);
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("chaos driver");

  show_zero_copy(&driver);
  show_cancel(&driver);
  show_file(&driver);
  show_managed(&driver);
  show_slab(&driver);
  show_clock(&driver);
  print_summary(&driver);
}
```

Lihat demonstrasi lengkap yang boleh dijalankan di [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Antara Muka

### Pemandu dan Platform

`MockPlatform` melaksanakan `Platform`: `probe_topo` mengembalikan `MockTopo`, `new_driver` mengembalikan pemandu dan pemegang ganguan; jenis berkaitan `Topo`, `Wake` dan `Driver` masing-masing `MockTopo`, `MockWake` dan `MockDriver`.

`MockDriver` memegang keadaan seluruh gelung ujian, hanya boleh digunakan pada benang yang menciptakannya.

- `new` / `with_chaos`: Mencipta pemandu tenang mengikut `DriverCfg`, atau dengan konfigurasi kekacauan eksplisit; kedua-duanya mengembalikan `Rc<Self>` dan `MockWake`.
- `tick`: Memindahkan barisan pra-stag ke senarai dalam penerbangan dan memajukan satu langkah, mengembalikan bilangan operasi yang disempurnakan pada langkah ini.
- `advance_clock` / `now_ns`: Menggeser jam simulasi secara manual atau membacanya.
- `chaos_stat`: MengambilSnapshot penunjuk.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: Bilangan slot dalam penerbangan, bilangan halaman 4KB, lantai generasi dan jumlah halaman yang dimulihkan.
- `tcp_pair` / `uds_pair`: Mencipta sepasang hujung aliran yang tersambung.
- `set_direct_supported`: Memilih sama ada menerima pembukaan tanpa penampan.
- `take_wake_cnt` / `take_wake_record`: Membaca dan menetapkan sifar rekod ganguan setempat; yang terakhir juga mengembalikan teras sumber terkini yang didaftarkan melalui `wake_from_core` pada benang pemilik.
- Melaksanakan `Clock`: `now_ns` teraju ke jam simulasi.
- Melaksanakan `IoDriver`: `flush_submit` memindahkan barisan pra-stag, `submit_wait` memajukan satu langkah, `reclaim_idle` memulihkan halaman kosong serta-merta, `local_wake` mengembalikan pemegang ganguan yang menunjuk ke gelung ini.
- Juga melaksanakan `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` dan `FsDriver`, menyusun permintaan fail dan soket ke dalam senarai dalam penerbangan yang sama.

### Konfigurasi dan Penunjuk Kekacauan

`ChaosCfg` menggambarkan kadar gangguan, medan persentase dipotong ke 100 bila ditetapkan melalui kaedah `with_*`.

- `seed`: Benih aliran rawak yang boleh diulang.
- `reorder_pct`: Persentase penyempurnaan tidak-sekala.
- `short_io_pct`: Persentase penghantaran terpotong.
- `short_max_len`: Bait maksimum bagi penghantaran pendek.
- `enobufs_pct`: Persentase kegagalan alokasi penampan urus.
- `zc_notif_delay_max`: Bilangan ketuk tunda maksimum sebelum notifikasi nol-salinan.
- `stale_cqe_pct`: Persentase penyempurnaan lewat yang ditinggalkan.
- `reclaim_every_tick`: Memulihkan halaman kosong setiap N ketuk, sifar bermakna dimatikan.
- `new`: Konfigurasi tenang, tiada penyuntikan gangguan; `Default` sama dengan `new(0)`.
- `stress`: Konfigurasi intensiti tinggi, tidak-sekala 40%, penghantaran pendek 35%, had penghantaran pendek 64 bait, kehabisan 15%, tunda notifikasi 3 ketuk, lewat 30%, pulihkan setiap 16 ketuk.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: Melebihkan medan sepadan satu demi satu.

`ChaosStat` menyimpan penunjuk: `submit_cnt` bilangan penyerahan, `complete_cnt` bilangan penyempurnaan, `reorder_cnt` bilangan tidak-sekala, `short_io_cnt` bilangan penghantaran pendek, `enobufs_cnt` bilangan kehabisan (kedua-dua kehabisan kolam dan kehabisan yang disuntik dikira), `zc_more_cnt` bilangan penyempurnaan pertama dengan `MORE`, `zc_notif_cnt` bilangan penyempurnaan notifikasi, `cancel_cnt` bilangan tugas dalam penerbangan yang dibuang, `orphan_drop_cnt` bilangan slot anak yatim yang dilepaskan (slot anak yatim yang dilepaskan semasa penyempurnaan dan hujung yang tidak diadopsi yang dilepaskan semasa pemusnahan kedua-duanya dikira), `stale_cqe_injected_cnt` bilangan penyempurnaan lewat yang disuntik, `stale_cqe_ignored_cnt` bilangan penyempurnaan lewat yang dibuang, `reclaim_page_cnt` bilangan halaman yang dimulihkan.

`MOCK_ENOBUFS_MSG` ialah mesej ralat yang dibawa semasa menyuntik kehabisan; `is_enobufs` memeriksa sama ada ralat ialah suntikan tersebut, syaratnya `OutOfMemory` dan mesej mengandungi `ENOBUFS`.

### Topologi

`MockTopo` mensimulasikan 2 nod akses memori tidak seragam, setiap nod mempunyai 2 teras prestasi dan 2 teras kecekapan tenaga, setiap teras prestasi membawa 2 adik-beradik hiperthread, jumlah 12 pemproses logik.

- `new` / `with_cpu_li` / `Default`: Membina susun atur lalai, atau membina mengikut senarai pemproses yang diberikan oleh pemanggil.
- `reset_pin`: Mengosangkan rekod pin teras benang semasa.
- `Topology`: `probe` mengembalikan susun atur tetap, `allowed_cpu_li` memberikan senarai pemproses, `pin_current` merekodkan pemproses semasa, `pin_verify` memverifikasi rekod.

### Ganguan

`MockWake` ialah pemegang ganguan antara-benang, melaksanakan `RemoteWake`.

- `wake` / `wake_from_core`: Mengumpul kiraan pada benang pemilik, `wake_from_core` juga merekodkan teras sumber; pada benang lain kedua-duanya hanya memanggil `Thread::unpark`, tidak mengubah daftar.
- Ganguan yang tiba selepas pemusnahan pemandu tidak akan membina semula item daftar, daftar setempat benang tidak akan tertinggal.
- `MockDriver::take_wake_record` membaca dan menetapkan sifar kiraan serta teras sumber terkini; `take_wake_cnt` hanya mengembalikan kiraan, juga menetapkan sifar rekod tersebut.

### Jam

`MockClock` ialah jam monotonik yang tidak membaca masa OS.

- `new`: Berhenti pada saat sifar.
- `now_ns` / `tick_cnt`: Bilangan nanosaat semasa dan bilangan langkah yang telah dijalankan.
- `advance` / `advance_ns`: Memajukan mengikut selang masa atau bilangan nanosaat, penambahan tepu.
- `step_tick`: Memajukan bilangan nanosaat yang diberikan dan menambah satu pada bilangan langkah.
- `Clock::now_ns`: Nama sama dengan kaedah tetap, teraju ke pembacaan yang sama.

### Sistem Fail

`MockFs` ialah pelaksanaan dalam memori tulen di sebalik `FsDriver`: direktori akar ialah `/`, laluan dipecah mengikut `/` dan `\` dan menumpukan `.` dan `..`, setiap fail terbuka sepadan dengan sebuah pemegang, senarai direktori disusun mengikut nama. `MockFile` ialah pemegang bernombor, melaksanakan `Debug`.

- Semasa membuka, semak `direct`, `create`, `create_new` dan `truncate`; laluan ibu mestilah direktori, penciptaan berulang mengembalikan `AlreadyExists`.
- Baca/tulis memeriksa kebenaran mengikut mod pembukaan; tulis tambah di hujung fail; tulisan akan meluaskan fail dengan sifar; `file_alloc` hanya melambatkan kapasiti; `file_set_len` menyesuaikan panjang.
- Operasi direktori meliputi cipta, cipta rekursif, padam fail, padam direktori kosong, namakan semula, segerakkan direktori dan senaraikan; direktori akar tidak boleh dipadam atau dinamakan semula, namakan semula tidak boleh memindahkan direktori ke subpokoknya sendiri.
- Laluan yang bukan UTF-8 sah, rentang melampaui ruang alamat, direktori tidak kosong dan sebagainya dipetakan ke `io::ErrorKind` sepadan.

Jenis berkaitan `File` bagi `FsDriver` ialah `MockFile`, kaedah termasuk `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, serta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` dalam `SendFileDriver` membaca julat tertentu dari fail simulasi dan menulis ke hujung aliran, mengembalikan bilangan bait sebenar.

### Kolam Penampan dan Soket

`MockBufPool` dicipta oleh `NetDriver::buf_pool_new`, menyimpan bilangan tetap blok yang diinisialisasi sifar.

- `total_cap` / `buf_len` / `free_cnt`: Jumlah blok, bait per blok dan bilangan kosong semasa.
- Kegagalan pengambilan blok melaporkan `ENOBUFS`, kehabisan yang disuntik juga mencapai ralat yang sama.
- `MockManagedBuf` ialah blok yang disewakan: `as_slice` memberikan prafiks yang telah diinisialisasi, `cap` memberikan kapasiti keseluruhan blok, melaksanakan `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` dan `SetLen`; semasa pemusnahan, mengembalikan blok ke kolam.

`MockSock` ialah pemegang soket yang didaftarkan pada pemandu. `MockUnboundSock` ialah pemegang yang dibuka oleh pemandu tetapi belum diserahkan ke gelung peristiwa; `sock_adopt` memverifikasi pemandu dan benang pemilik, pemegang luar melaporkan `Unsupported`; hujung yang diterima tetapi tidak diadopsi didaftarkan semasa pemusnahan benang pemilik, pemandu melepaskan hujung pada langkah berikutnya.

Kaedah `NetDriver` termasuk `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` dan `sock_close`, dua kaedah yang mengambil alih dari soket pustaka piawai mengembalikan `Unsupported`.

`TcpDriver` merangkumi `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` dan `tcp_shutdown`; `tcp_connect_with` menghubungkan dahulu kemudian menghantar penampan.

`UdpDriver` merangkumi `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch` dan `udp_send_gso`, serta `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch` dan `try_send_gso` bukan-sekat. Muat segmen lalai ialah 1472 bait, port sementara gram dimulakan dari 50000.

`UdsDriver` merangkumi `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` dan `uds_shutdown`; jadual pendengaran laluan memastikan laluan yang sama hanya boleh diikat sekali, alamat setempat menggunakan alamat tidak ditetap.

### Perluasan Simulasi Kekacauan

- `ExtChaosCfg` dan `ExtChaosStat`: masing-masing menyuntak limpahan pemantauan direktori (`watch_overflow_pct`), susunan rawak (`watch_reorder_pct`), pertembungan kekunci byte (`lock_conflict_pct`), had kuota pemegang UDS (`handle_quota_cap`) dan pengpotongan mesej kawalan (`cmsg_trunc_pct`).
- Kontrak liputan: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, pautan keras, pautan lembut, kekunci julat, cap masa dan baca/tulis vektor), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` dan `TtyDriver`, kesemuanya mengekalkan uniproses tanpa panggilan sistem dan serasi dengan pemeriksaan ketat Miri.
