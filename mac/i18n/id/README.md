[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Backend macOS untuk runtime hio, diimplementasikan langsung berdasarkan antarmuka `kevent64` dari `kqueue`, yang menyediakan manajemen topologi dan kualitas layanan, pengaktifan lintas thread, cache kesiapan soket, TCP, UDP, soket domain Unix, serta pool berkas yang diaktifkan sesuai kebutuhan bagi loop eksekusi satu inti.

macOS tidak memiliki `eventfd` dan tidak dapat mengirimkan operasi asinkron pada soket. `hio_mac` menjalankan loop melalui satu deskriptor `kqueue`; pengiriman operasi, pengumpulan operasi yang selesai, dan pengaktifan semuanya melalui jalur yang sama. Berkas reguler tidak dapat didukung oleh `kqueue`, sehingga ditangani oleh thread pool berkas yang diaktifkan sesuai kebutuhan.

## Fitur Inti

- Loop event deskriptor tunggal: pengiriman, panen, dan penbangunan berbagi satu `kqueue`; perubahan di-batch ke kernel sebanyak 128 item dan membaca balasan `EV_ERROR`, batas batch event juga 128.
- Kesiapan edge-triggered: saat pertama kali diadopsi, `EVFILT_READ` dan `EVFILT_WRITE` (`EV_CLEAR`) disimpan sementara, lalu pendaftarannya dikirim secara batch pada putaran `submit_wait` berikutnya; pengiriman dan penerimaan dalam kondisi stabil tidak lagi mengirimkan perubahan. Setiap soket terhubung langsung ke cache satu inti `Rc<SockReady>`, sehingga hot path bebas kunci.
- Penbangunan lintas thread: `MacWake` memegang flag wake bersama dan `EVFILT_USER` yang sudah terdaftar; saat loop target berjalan hanya mengubah flag, baru masuk ke kernel dengan `NOTE_TRIGGER` ketika target tidur atau akan tidur.
- Penempatan kualitas layanan: `MacTopo` men-parse inti kinerja dan efisiensi dari `hw.perflevel*`, mengatur kelas kualitas layanan `pthread` saat penempatan, dan menambahkan hint afinitas cache Mach.
- Pool disk opsional: `FsPool` dimulai pada operasi berkas pertama, dengan thread pekerja yang ditempatkan pada core performa menggunakan `QOS_CLASS_USER_INITIATED`, agar lonjakan operasi sinkron tidak menanggung latensi pengaktifan lintas klaster. Core dan thread pekerja berkomunikasi melalui dua ring dengan satu produsen dan satu konsumen yang memiliki alignment 128 byte; setiap slot ring dibatasi agar muat dalam satu cache line (`FsOp` ≤ 48 byte, `SubJob` dan `DoneJob` ≤ 64 byte), sedangkan box `OpenPath` dan `IovSet` yang menganggur dikembalikan ke pool untuk digunakan kembali.
- Destruksi sinkron: `Drop` pada `MacFile` dan `MacSock` langsung melepaskan deskriptor dan pendaftaran kesiapan di thread pemanggil melalui `file_drop` / `sock_drop` bawaan, tanpa mengalokasikan tugas maupun bergantung pada berjalannya loop.
- Potongan fitur ortogonal: `net`, `tcp`, `udp`, `uds`, `fs` masing-masing di-gate, membawa primitif yang sesuai sesuai kebutuhan.

## Pengendalian Fitur

| Nama Fitur     | Aktivasi Terkait | Kemampuan Baru                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Fitur Default Kosong | Tidak ada | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | Tidak ada | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabel kesiapan socket                                |
| `tcp`      | `net`    | Implementasi `TcpDriver`, koneksi `connectx`, transmisi vektor, penerimaan paket tertangani berdasarkan `kevent64_s::data`                    |
| `udp`      | `net`    | Implementasi `UdpDriver`, transmisi batch 64 paket, transmisi ECN, validasi tujuan socket terhubung                                        |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` transmisi atomik multi-handle)                                    |
| `fs`       | Tidak ada | `MacFile`, `FsOp`, `FsPool`, file asinkron lengkap dan `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)    |
| `watch`    | Tidak ada | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipe) dan `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Tidak ada | `ShmDriver` dan `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | Tidak ada | `ProcSpawnDriver` (pewarisan whitelist `posix_spawnp`, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | Tidak ada | `TtyDriver` dan `MacRawGuard`                                                                         |
| `signal`   | Tidak ada | `SignalDriver` dan `MacSignal` (`EVFILT_SIGNAL`)                                                     |

Saat `fs` dan `tcp` diaktifkan bersamaan, `MacDriver` mengimplementasikan `SendFileDriver` tambahan, mengirimkan interval file ke soket melalui `sendfile` Darwin.

## Tata Letak File

- `src/lib.rs`: organisasi modul, pengendalian fitur, dan ekspor publik akar crate.
- `src/error.rs`: `MacError` dan konversi ke `io::Error`.
- `src/topo.rs`: parsing topologi dan penempatan kualitas layanan `MacTopo`, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: flag wake bersama dan implementasi penbangunan `EVFILT_USER` untuk `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain`, dan loop event `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, enkoding alamat soket dan penantian kesiapan.
- `src/tcp.rs`: `TcpDriver`, koneksi `connectx`, kirim-terima vektor, penerimaan terkelola, dan `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, pemrosesan batch `recvmsg_x`/`sendmsg_x` dan fallback per paket.
- `src/uds.rs`: `UdsDriver`, enkoding alamat domain Unix dan pemulangan path usang.
- `src/fs_pool.rs`: `FsPool`, ring single-producer single-consumer, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver`, dan `SendFileDriver`.
- `examples/wake_cancel.rs`: demo penbangunan lintas thread, pembuangan bantuan, pengiriman sementara, dan pengumpulan kembali saat idle.

## Penggunaan dan Antarmuka

Contoh lengkap yang dapat dijalankan di bawah sesuai dengan `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Driver Dasar dan Penbangunan Lintas Thread

- `MacPlatform` mengimplementasikan `Platform`, `probe_topo` mengembalikan `MacTopo`, `new_driver` membuat `Rc<MacDriver>` yang terikat thread saat ini dan `MacWake` yang dapat diteruskan lintas thread. `MacDriver::new` tersedia setara.
- `MacDriver` mengimplementasikan `IoDriver`, menyediakan `flush_submit`, `submit_wait`, `reclaim_idle`, dan `local_wake`. `submit_wait(None)` menunggu hingga selesai, penbangunan, atau sinyal; `Some(d)` membatasi durasi tunggu; timeout melebihi `i32::MAX` detik akan dipotong.
- `MacDriver` juga memiliki `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt`, dan `register_aux_drain`. Setelah `net` diaktifkan menyediakan `ready_live_cnt`, `ready_seg_cnt`; setelah `fs` diaktifkan menyediakan `fs_pool_started` dan `fs_pool`.
- `AuxDrain::drain` mengembalikan jumlah entri yang diproses pada putaran ini. `submit_wait` menguras sumber terdaftar sekali sebelum tidur dan sekali setelah kembali, sehingga entri yang didorong thread inti tidak perlu menunggu timer, dan entri dari thread lain tiba bersama penbangunan.
- `MacWake` mengimplementasikan `RemoteWake`, `wake` dapat dipanggil dari thread apa pun. Setelah handle ditutup, panggilan menjadi no-op; saat loop target sedang berjalan hanya mengatur flag bersama, baru memicu `EVFILT_USER` saat target idle.

### Deteksi Topologi dan Jam

- `MacTopo` mengimplementasikan `Topology`, membaca `hw.nperflevels` serta `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, menandai level nol sebagai inti kinerja dan lainnya sebagai inti efisiensi; jika pohon tersebut tidak ada, kembali ke `hw.logicalcpu`, `hw.ncpu`, dan `hw.physicalcpu`.
- `pin_current` mengatur `QOS_CLASS_USER_INTERACTIVE` atau `QOS_CLASS_UTILITY` sesuai tipe inti, dan menulis label afinitas cache melalui `thread_affinity_policy`; `pin_verify` membaca kembali kebijakan afinitas, jika kernel tidak mendukung kueri, menggunakan hint kualitas layanan thread saat ini.
- `MacClock` mengimplementasikan `Clock`, `now_ns` dan `mono_now_ns` sama-sama membaca `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Jam ini disediakan oleh commpage, sampling tidak masuk system call, dan tetap monoton selama siklus hidup proses.
- Modul `platform` hanya ada pada build macOS, `IS_NATIVE` selalu benar.

### Soket dan Buffer Umum

Memerlukan fitur `net` diaktifkan.

- `UnboundSock` membungkus deskriptor yang belum dimiliki loop tertentu, mengimplementasikan `AsRawFd` dan `AsFd`, dapat menggunakan `domain` dan `sock_type` untuk melihat keluarga protokol dan tipe, serta dipindahkan by-value antar inti.
- `MacSock` adalah soket yang telah diadopsi loop, menyediakan `raw_fd`, `domain`, `sock_type`, dan `AsRawFd`. Tipe ini tidak dapat lintas thread; slot kesiapan dikembalikan saat destruct.
- `MacBufPool` menyediakan `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt`, dan `mapped_byte_cnt`; `MacManagedBuf` menyediakan `len`, `cap`, `is_empty`, `class`, `as_slice`, serta mengimplementasikan `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut`, dan `SetLen`.
- `MacDriver` mengimplementasikan `NetDriver`, dengan menyediakan `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, dan `sock_drop` bawaan. Semua deskriptor yang baru dibuat diatur ke mode nonblokir serta diberi `FD_CLOEXEC` dan `SO_NOSIGPIPE`, lalu penggunaan kembali alamat, `TCP_NODELAY`, buffer pengiriman dan penerimaan, serta `IPV6_V6ONLY` diterapkan sesuai `SockCfg`.
- Enkoding alamat menulis `sin_len` atau `sin6_len`; saat dekoding, terlebih dahulu memvalidasi bahwa panjang cukup untuk mencakup keluarga alamat dan varian yang sesuai, baru membaca field.

### Transmisi TCP dan Pengiriman File

- Setelah fitur `tcp` diaktifkan, `MacDriver` mengimplementasikan `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, dan `tcp_shutdown`.
- `tcp_connect_with` memprioritaskan pemanggilan `connectx` dan mengirimkan paket pertama bersama SYN; jika kernel menolak, kembali ke `connect` biasa ditambah pengiriman. Setelah koneksi asinkron selesai, `SO_ERROR` membedakan sukses dan penolakan.
- Kirim-terima vektor menggunakan `readv` dan `writev`; hingga 16 `iovec` diletakkan di stack, jika melebihi dipindah ke heap dan dibatasi `IOV_MAX`. `tcp_send_zc` tidak memiliki jalur zero-copy di Darwin, sama dengan `tcp_send`.
- `tcp_recv_managed` membaca hint byte dari event kesiapan, jika perlu memverifikasi dengan `FIONREAD` dan satu `MSG_PEEK`, lalu meminjam blok pool berukuran minimum sesuai hint; jika hint tidak akurat, blok pool dikembalikan dan tidur ulang.
- Saat `fs` dan `tcp` diaktifkan bersamaan, `MacDriver::send_file_fd` dan `SendFileDriver::send_file_raw` menggunakan `sendfile` untuk memindahkan interval file. Kernel juga menulis jumlah byte yang sudah maju saat `EAGAIN` atau interupsi sinyal; loop memajukan offset berdasarkan itu; permintaan panjang nol langsung dikembalikan sebelum dipanggil.

### Batch UDP dan ECN

Memerlukan fitur `udp` diaktifkan.

- `MacDriver` mengimplementasikan `UdpDriver`, mencakup konfigurasi sinkron (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), kirim-terima asinkron per paket dan batch (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), serta jalur cepat non-blocking (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Batas atas per batch adalah 64 datagram. `recvmsg_x` dan `sendmsg_x` di-resolve melalui `dlsym(RTLD_DEFAULT, ...)` pada penggunaan pertama dan di-cache per proses; jika simbol tidak ada atau mengembalikan `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, fallback per paket ke `recvmsg` dan `sendmsg`. Build debug yang mengatur `HIO_MAC_UDP_NO_MSG_X` dapat memaksa jalur fallback.
- `MsghdrX` dideklarasikan sesuai `struct msghdr_x` XNU; assert waktu kompilasi memakukan offset setiap field `msghdr` publik beserta ukuran dan alignment keseluruhan ke struktur tersebut.
- Penerima membaca kelas trafik per paket melalui `IP_RECVTOS` atau `IPV6_RECVTCLASS`, mengambil dua bit rendah sebagai code point ECN; `set_tos_ecn` menulis `IP_TOS` dan `IPV6_TCLASS` secara terpisah.
- Pengiriman batch pada soket terhubung terlebih dahulu membaca lawan dengan `getpeername` dan membandingkan per paket; jika tidak cocok, melaporkan `EISCONN`, agar `sendmsg_x` tidak mengabaikan alamat tujuan secara diam-diam pada jalur cepat koneksi.
- `set_gro` menerima permintaan tetapi tidak melakukan penggabungan, `gso_max_seg` mengembalikan 1; `udp_send_gso` menyerahkan setiap segmen sebagai datagram independen ke panggilan batch.

### Soket Domain Unix

Memerlukan fitur `uds` diaktifkan.

- `MacDriver` mengimplementasikan `UdsDriver`, menyediakan `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, dan `uds_shutdown`.
- Path harus berupa path sistem file non-kosong: nama abstrak dengan byte pertama NUL ditolak, NUL internal dan path beserta NUL akhir yang tidak muat di panjang `sun_path` juga menghasilkan error; saat enkoding, `sun_len` ditulis dengan panjang yang mencakup keluarga alamat, path, dan NUL akhir.
- Saat `uds_bind` menemui `EADDRINUSE`, terlebih dahulu menggunakan probe datagram untuk terhubung ke path tersebut: hanya entri usang yang masih berupa file soket dan mengembalikan `ECONNREFUSED` yang dihapus lalu dicoba ulang; listener aktif, file biasa, direktori, dan symbolic link tetap seperti semula.

### Operasi File dan Pool Disk

Memerlukan fitur `fs` diaktifkan.

- `MacFile` menyediakan `raw_fd`, `AsRawFd`, dan `Debug`. Deskriptor disimpan sebagai `Rc<OwnedFd>`, operasi yang sedang berjalan memegang klonnya sendiri, dan setelah future dibatalkan serta handle dibuang, tetap ditutup oleh pemegang terakhir.
- `FsPool` dimulai sesuai kebutuhan oleh `MacDriver::fs_pool`. `submit` mengembalikan `FsFuture`, `submit_batch` mengembalikan `Vec<FsFuture<R>>` yang diurutkan sesuai urutan input, outputnya berupa `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt`, dan `worker_qos` digunakan untuk observasi.
- `FsOp` menyediakan `nop`, `callback`, serta konstruktor tidak aman `read_at` dan `write_at` yang mengharuskan pemanggil menjamin deskriptor dan buffer tetap hidup. Jika future dibuang sebelum waktunya, flag pembatalan slot ring digunakan untuk short-circuit, payload yang ditinggalkan berlabur di samping slot, dan dilepaskan oleh thread inti saat menguras event selesai.
- Antara thread inti dan thread kerja ada dua ring single-producer single-consumer ber-256 slot, masing-masing index menempati satu cache line 128 byte; barrier `SeqCst` dieksekusi sebelum thread kerja masuk tidur dan sebelum thread inti mengetuk bel, mencegah reordering store dan load di ARM64 yang menyebabkan penbangunan terlewat. Thread kerja menangkap panic operasi dan mempublikasikan penyelesaian error, mencegah slot ring hilang permanen.
- `MacDriver` mengimplementasikan `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` bawaan, serta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin tidak memiliki `O_DIRECT`, `direct_supported` mengembalikan true, saat open cache buffer terintegrasi deskriptor dimatikan dengan `F_NOCACHE`, menolak hint tersebut membuat open gagal; `no_cache` hanya berusaha mematikan cache. Baca-tulis biasa diserahkan ke thread kerja melalui `pread` dan `pwrite`, panjang per operasi tidak melebihi `i32::MAX`; handle dengan `O_APPEND` beralih ke `write`, karena XNU akan membuang semantik append pada `pwrite`.
- `SyncMode::Data` dan `SyncMode::Barrier` pada `file_sync` menggunakan `F_BARRIERFSYNC`, `SyncMode::Full` menggunakan `F_FULLFSYNC`; jika volume tidak mendukung perintah tersebut, fallback ke `fsync`. `fs_sync_dir` membuka direktori dengan `O_DIRECTORY` lalu mengeksekusi `F_FULLFSYNC`.
- `file_alloc` menggunakan `F_PREALLOCATE` dan `F_PEOFPOSMODE` untuk memesan ruang hingga akhir target, terlebih dahulu meminta kontinuitas, jika gagal melepas kontinuitas lalu mencoba lagi; `file_advise` menggunakan `F_RDAHEAD` untuk mengaktifkan prabaca sekuensial, `Advise::DontNeed` langsung mengembalikan.

### Build Silang Non-macOS

Pada target non-macOS, modul driver, jaringan, dan file tidak dikompilasi, hanya `MacError` dan `From<MacError> for io::Error` yang diekspor, modul `platform` juga tidak ada. Workspace level atas dengan demikian dapat menyelesaikan kompilasi dan pemeriksaan lintas platform di lingkungan Linux, Windows, dan lainnya.
