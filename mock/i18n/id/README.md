[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio adalah backend chaos deterministik yang menyediakan injeksi kegagalan yang dapat direproduksi, sistem file dan jaringan berbasis memori murni, serta jam yang maju secara manual untuk event loop single-core. Ia menempatkan commit, completion, pembatalan, dan reclaim operasi berbasis penyelesaian dalam satu loop pengujian yang sama, sehingga jalur zero-copy, peminjaman buffer, dan reclaim halaman dapat diverifikasi berulang kali tanpa kernel riil.

## Fitur Inti

- Injeksi kegagalan single-core: seluruh operasi mengantre di driver thread yang sama; berdasarkan seed, diinjeksi completion tidak urut, transfer pendek, kehabisan buffer terkelola, dan completion terlambat.
- Tabel slot berhalaman: `PagedSlab` menampung 64 slot in-flight dalam halaman 4KB; halaman yang seluruhnya kosong dilepas berdasarkan watermark rata-rata bergerak eksponensial saat reclaim periodik maupun manual; reclaim menaikkan `gen_floor`, sehingga completion terlambat tidak akan mengenai slot yang telah digunakan ulang.
- Zero-copy dua tahap: `tcp_send_zc` terlebih dahulu menerima completion dengan `MORE`, buffer masih dipegang oleh kernel, kemudian `NOTIF` membangunkan task dan mengembalikan blok yang sama; saat task dibuang, token `ManuallyDrop` membiarkan kepemilikan tetap di slot, baru dilepas setelah notifikasi tiba.
- Backend memori murni: `MockFs` menyimpan pohon direktori dan konten file, `MockNet` menghubungkan endpoint stream melalui ring byte, datagram mendukung kirim/terima batch, offload segmentasi, dan bit explicit congestion notification.
- Injeksi sinyal status memori: `SignalState` menggunakan daftar bebas slot untuk memelihara pendengaran `MockSignal`, `inject_signal` dan `inject_signal_err` melakukan pengantaran latch dan kegagalan berdasarkan bitmap sinyal, tidak ada peristiwa yang hilang di antara `await` beruntun, tanpa pemanggilan sistem dan instruksi atomik.
- Jam manual: `MockClock` tidak membaca waktu sistem operasi, maju per langkah oleh loop pengujian; setiap langkah maju tepat satu milidetik.
- Dapat direproduksi dengan seed: seed `ChaosCfg` yang sama menghasilkan urutan kegagalan yang sama, penghitung dan perubahan slot/halaman dapat dibandingkan langkah demi langkah.

## Tata Letak File

| File                     | Konten                                                                                          |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Ekspor modul, seluruh antarmuka publik diimpor dari akar paket.                                 |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `MOCK_ENOBUFS_MSG`, `is_enobufs`, dan stream acak.                     |
| `src/clock.rs`           | `MockClock` dan konstanta nanosecond per milidetik.                                             |
| `src/wake.rs`            | `MockWake`, pendaftaran wake thread-local, dan pengidentifikasi driver.                         |
| `src/signal.rs`          | `SignalState`, `MockSignal` dan daftar bebas slot sinyal.                                |
| `src/topo.rs`            | `MockTopo` dan tata letak 12 prosesor tetap.                                                    |
| `src/fs.rs`              | Pohon direktori `MockFs` berbasis memori murni dan handle `MockFile`.                           |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock`, dan `MockUnboundSock`                   |
| `src/driver.rs`          | `MockDriver`, `MockPlatform`, antrean operasi, dan berbagai task asinkron.                      |
| `examples/mock_chaos.rs` | Demo lengkap: topologi, zero-copy, pembatalan, file, buffer pinjaman, reclaim halaman, dan jam. |

## Penggunaan dan Antarmuka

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

Demo lengkap yang dapat dieksekusi, lihat [examples/mock_chaos.rs](../../examples/mock_chaos.rs).

## Antarmuka

### Driver dan Platform

`MockPlatform` mengimplementasikan `Platform`: `probe_topo` mengembalikan `MockTopo`, `new_driver` mengembalikan driver dan handle wake; tipe asosiatif `Topo`, `Wake`, dan `Driver` masing-masing adalah `MockTopo`, `MockWake`, dan `MockDriver`.

`MockDriver` memegang seluruh state loop pengujian dan hanya dapat digunakan di thread yang membuatnya.

- `new` / `with_chaos`: membuat driver tenang berdasarkan `DriverCfg`, atau dengan konfigurasi chaos eksplisit; keduanya mengembalikan `Rc<Self>` dan `MockWake`.
- `tick`: memindahkan antrean stager ke daftar in-flight dan maju satu langkah, mengembalikan jumlah operasi yang selesai pada langkah ini.
- `advance_clock` / `now_ns`: maju atau membaca waktu simulasi secara manual.
- `chaos_stat`: mengambil snapshot penghitung.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: jumlah slot in-flight, jumlah halaman 4KB, dasar generasi, dan total halaman yang telah reclaimed.
- `tcp_pair` / `uds_pair`: membuat sepasang endpoint stream yang sudah terhubung.
- `set_direct_supported`: memilih apakah menerima pembukaan tanpa buffer.
- `take_wake_cnt` / `take_wake_record`: membaca dan menol nol catatan wake lokal; yang terakhir juga mengembalikan core sumber terakhir yang didaftarkan di thread pemilik melalui `wake_from_core`.
- Mengimplementasikan `Clock`: `now_ns` diteruskan ke jam simulasi.
- Mengimplementasikan `IoDriver`: `flush_submit` memindahkan antrean stager, `submit_wait` maju satu langkah, `reclaim_idle` langsung reclaim halaman idle, `local_wake` mengembalikan handle wake yang menunjuk ke loop ini.
- Juga mengimplementasikan `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver`, dan `FsDriver`, memasukkan permintaan file dan soket ke daftar in-flight yang sama.

### Konfigurasi Chaos dan Penghitung

`ChaosCfg` menggambarkan tingkat kegagalan; field persentase dipotong hingga 100 saat diset melalui metode `with_*`.

- `seed`: seed stream acak yang dapat direproduksi.
- `reorder_pct`: persentase completion yang tidak urut.
- `short_io_pct`: persentase transfer yang dipotong.
- `short_max_len`: jumlah byte maksimum untuk transfer pendek.
- `enobufs_pct`: persentase kegagalan alokasi buffer terkelola.
- `zc_notif_delay_max`: jumlah beat maksimum penundaan sebelum notifikasi zero-copy.
- `stale_cqe_pct`: persentase completion terlambat yang ditinggalkan.
- `reclaim_every_tick`: reclaim halaman idle setiap berapa beat, nol berarti nonaktif.
- `new`: konfigurasi tenang tanpa injeksi kegagalan; `Default` setara dengan `new(0)`.
- `stress`: konfigurasi intensitas tinggi, tidak urut 40%, transfer pendek 35%, batas transfer pendek 64 byte, kehabisan 15%, delay notifikasi 3 beat, terlambat 30%, reclaim setiap 16 beat.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: menimpa field yang sesuai satu per satu.

`ChaosStat` menyimpan penghitung: `submit_cnt` jumlah submit, `complete_cnt` jumlah completion, `reorder_cnt` jumlah tidak urut, `short_io_cnt` jumlah transfer pendek, `enobufs_cnt` jumlah kehabisan (kehabisan pool dan kehabisan yang diinjeksi sama-sama dihitung), `zc_more_cnt` jumlah completion pertama dengan `MORE`, `zc_notif_cnt` jumlah completion notifikasi, `cancel_cnt` jumlah task in-flight yang dibuang, `orphan_drop_cnt` jumlah slot yatim yang dilepas (slot yatim yang dilepas saat completion dan endpoint yang belum diadopsi saat destruktor sama-sama dihitung), `stale_cqe_injected_cnt` jumlah completion terlambat yang diinjeksi, `stale_cqe_ignored_cnt` jumlah completion terlambat yang dibuang, `reclaim_page_cnt` jumlah halaman yang reclaimed.

`MOCK_ENOBUFS_MSG` adalah pesan error yang dibawa saat injeksi kehabisan; `is_enobufs` menentukan apakah error merupakan injeksi tersebut, dengan syarat `OutOfMemory` dan pesan mengandung `ENOBUFS`.

### Topologi

`MockTopo` mensimulasikan 2 node non-uniform access memory; masing-masing node memiliki 2 core performa dan 2 core efisiensi daya, setiap core performa membawa 2 saudara hyperthreading, total 12 prosesor logis.

- `new` / `with_cpu_li` / `Default`: membangun tata letak default, atau berdasarkan daftar prosesor yang diberikan pemanggil.
- `reset_pin`: mengosongkan catatan pin thread saat ini.
- `Topology`: `probe` mengembalikan tata letak tetap, `allowed_cpu_li` memberikan daftar prosesor, `pin_current` mencatat prosesor saat ini, `pin_verify` memverifikasi catatan.

### Wake

`MockWake` adalah handle wake antar-thread, mengimplementasikan `RemoteWake`.

- `wake` / `wake_from_core`: menambah penghitung di thread pemilik; `wake_from_core` juga mencatat core sumber; di thread lain keduanya hanya memanggil `Thread::unpark`, tidak mengubah tabel pendaftaran.
- Wake yang tiba setelah driver dihancurkan tidak membangun ulang item pendaftaran; tabel pendaftaran thread-local tidak tertahan.
- `MockDriver::take_wake_record` membaca dan menol nol penghitung serta core sumber terakhir; `take_wake_cnt` hanya mengembalikan penghitung, tetapi juga menol nol catatan tersebut.

### Jam

`MockClock` adalah jam monoton yang tidak membaca waktu sistem operasi.

- `new`: berhenti di titik nol.
- `now_ns` / `tick_cnt`: nanosecond saat ini dan jumlah langkah yang telah dijalankan.
- `advance` / `advance_ns`: maju berdasarkan interval waktu atau jumlah nanosecond, menggunakan penjumlahan jenuh.
- `step_tick`: maju sejumlah nanosecond yang diberikan dan menambah jumlah langkah.
- `Clock::now_ns`: nama sama dengan metode bawaan, diteruskan ke pembacaan yang sama.

### Sistem File

`MockFs` adalah implementasi memori murni di balik `FsDriver`: direktori akar `/`, path dipecah berdasarkan `/` dan `\` serta diurai `.` dan `..`, setiap file terbuka berkorespondensi dengan satu handle, daftar direktori diurutkan berdasarkan nama. `MockFile` adalah handle bernomor, mengimplementasikan `Debug`.

- Saat membuka, memeriksa `direct`, `create`, `create_new`, dan `truncate`; path induk harus berupa direktori, pembuatan berulang mengembalikan `AlreadyExists`.
- Baca/tulis memeriksa izin berdasarkan mode saat membuka; tulis tambahan jatuh di akhir file; menulis akan memperluas file dengan nol; `file_alloc` hanya mencadangkan kapasitas; `file_set_len` menyesuaikan panjang.
- Operasi direktori mencakup pembuatan, pembuatan rekursif, penghapusan file, penghapusan direktori kosong, penamaan ulang, sinkronisasi direktori, dan penumpangan; direktori akar tidak dapat dihapus atau dinamai ulang, penamaan ulang tidak dapat memindahkan direktori ke subtree dirinya sendiri.
- Path bukan UTF-8 valid, range melampaui ruang alamat, direktori tidak kosong, dan kondisi serupa dipetakan ke `io::ErrorKind` yang sesuai.

Tipe asosiatif `File` dari `FsDriver` adalah `MockFile`; metodenya meliputi `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, serta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` dari `SendFileDriver` membaca range yang ditentukan dari file simulasi dan menuliskannya ke endpoint stream, mengembalikan jumlah byte aktual.

### Pool Buffer dan Soket

`MockBufPool` dibuat oleh `NetDriver::buf_pool_new`, menyimpan sejumlah blok zero-init yang tetap.

- `total_cap` / `buf_len` / `free_cnt`: jumlah total blok, byte per blok, dan jumlah idle saat ini.
- Gagal mengambil blok melaporkan `ENOBUFS`; injeksi kehabisan juga menuju error yang sama.
- `MockManagedBuf` adalah blok yang dipinjamkan: `as_slice` memberikan prefix yang terinisialisasi, `cap` memberikan kapasitas seluruh blok, mengimplementasikan `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut`, dan `SetLen`; saat destruktor, blok dikembalikan ke pool.

`MockSock` adalah handle soket yang didaftarkan di driver. `MockUnboundSock` adalah handle yang dibuka driver tetapi belum diserahkan ke event loop; `sock_adopt` memverifikasi driver dan thread pemilik, handle asing melaporkan `Unsupported`; handle yang diterima tetapi belum diadopsi didaftarkan saat destruktor di thread pemilik, driver melepaskan endpoint di langkah berikutnya.

Metode `NetDriver` meliputi `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, dan `sock_close`; dua metode pengambilalihan dari soket standar mengembalikan `Unsupported`.

`TcpDriver` mencakup `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, dan `tcp_shutdown`; `tcp_connect_with` terhubung dulu lalu mengirim buffer.

`UdpDriver` mencakup `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, dan `udp_send_gso`, serta `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, dan `try_send_gso` yang non-blocking. Payload segmentasi default 1472 byte; port sementara datagram dialokasikan mulai dari 50000.

`UdsDriver` mencakup `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, dan `uds_shutdown`; tabel path mendengarkan memastikan path yang sama hanya dapat diikat sekali, alamat lokal menggunakan alamat tidak ditentukan.

### Perluasan Simulasi Chaos

- `ExtChaosCfg` dan `ExtChaosStat`: masing-masing menginjeksi overflow pemantauan direktori (`watch_overflow_pct`), pengacakan urutan (`watch_reorder_pct`), konflik lock byte (`lock_conflict_pct`), batas kuota handle UDS (`handle_quota_cap`), dan pemotongan pesan kontrol (`cmsg_trunc_pct`).
- Cakupan kontrak: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, tautan keras, tautan lunak, lock rentang, timestamp dan pembacaan/penulisan vektor), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` dan `TtyDriver`, semuanya mempertahankan single-core tanpa pemanggilan sistem dan sesuai pemeriksaan ketat Miri.
