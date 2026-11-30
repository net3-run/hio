[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Backend macOS bagi masa jalan hio, dilaksanakan secara langsung berasaskan antara muka `kevent64` `kqueue`, menyediakan pengurusan topologi dan kualiti perkhidmatan, pengawakan rentas benang, cache kesediaan soket, TCP, UDP, soket domain Unix serta kumpulan fail yang dimulakan mengikut keperluan bagi gelung pelaksanaan teras tunggal.

macOS tidak mempunyai `eventfd` dan juga tidak dapat memulakan penyerahan tak segerak pada soket. `hio_mac` menggunakan satu deskriptor `kqueue` untuk menampung gelung, dengan penyerahan, pengutipan hasil dan pengawakan semuanya ditumpukan pada laluan yang sama; fail biasa tidak dapat dikendalikan melalui `kqueue`, maka diserahkan kepada benang kumpulan fail yang dimulakan mengikut keperluan.

## Ciri-ciri teras

- Gelung peristiwa penerang tunggal: hantaran, penuaian dan pengaktifan berkongsi satu `kqueue`; perubahan dihantar kepada kernel secara batch 128 item dan membaca balikan `EV_ERROR`, had batch peristiwa juga 128.
- Kesediaan berpicu pinggir: pada pengambilalihan pertama, `EVFILT_READ` dan `EVFILT_WRITE` (`EV_CLEAR`) disimpan sementara, dan pendaftarannya diserahkan secara berkelompok pada pusingan `submit_wait` berikutnya; semasa keadaan mantap, penghantaran dan penerimaan tidak lagi menyerahkan perubahan; setiap soket disambungkan terus ke cache teras tunggal `Rc<SockReady>`, dengan laluan panas bebas kunci.
- Pengaktifan antara thread: `MacWake` memegang tanda amang kongsi dan `EVFILT_USER` yang telah didaftarkan; apabila gelung sasaran sedang berjalan, hanya tandanya diubah; apabila sasaran tidur atau akan tidur, `NOTE_TRIGGER` digunakan untuk memasuki kernel.
- Penempatan kelas perkhidmatan: `MacTopo` menguraikan teras prestasi dan teras kecekapan daripada `hw.perflevel*`, menetapkan kelas perkhidmatan `pthread` semasa penempatan, dan menambah petunjuk afiniti cache Mach.
- Kumpulan cakera pilihan: `FsPool` dimulakan pada operasi fail pertama, dengan benang pekerja ditempatkan pada teras prestasi menggunakan `QOS_CLASS_USER_INITIATED` bagi mengelakkan lonjakan segerak daripada menanggung kependaman pengawakan merentasi kluster; teras dan benang pekerja berkomunikasi melalui dua gelang pengeluar tunggal-pengguna tunggal dengan penjajaran 128 bait, slot gelang dihadkan kepada satu baris cache (`FsOp` ≤ 48 bait, `SubJob` dan `DoneJob` ≤ 64 bait), dan kotak `OpenPath` serta `IovSet` yang terbiar dikembalikan ke kumpulan untuk digunakan semula.
- Pemusnahan segerak: `Drop` bagi `MacFile` dan `MacSock` terus membebaskan deskriptor dan pendaftaran kesediaan pada benang pemanggil melalui `file_drop` / `sock_drop` lalai, tanpa memperuntukkan tugas mahupun bergantung pada gelung yang sedang berjalan.
- Petikan ciri ortogon: `net`, `tcp`, `udp`, `uds`, `fs` masing-masing dikawal, dan primitif berkaitan dimasukkan mengikut keperluan.

## Kawalan ciri

| Nama Ciri     | Dikaktifkan Serentak | Kemampuan Baharu                                                                                     |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Ciri Lalai Kosong | Tiada    | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | Tiada    | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, jadual kesediaan soket                       |
| `tcp`      | `net`    | implementasi `TcpDriver`, penubuhan sambungan `connectx`, hantar-terima vektor, penerimaan pakeit yang diurus mengikut isyarat `kevent64_s::data` |
| `udp`      | `net`    | implementasi `UdpDriver`, hantar-terima 64 pakeit sekumpulan, hantar-terima ECN, pengesahan destinasi soket berhubung |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (pemindahan berbilang pemegang secara atomik melalui `SCM_RIGHTS`)  |
| `fs`       | Tiada    | `MacFile`, `FsOp`, `FsPool`, keseluruhan fail asinkron dan `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | Tiada    | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pays) dan `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Tiada    | `ShmDriver` dan `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | Tiada    | `ProcSpawnDriver` (pusat warisan senarai putih `posix_spawnp`, `Suspend`/`Resume`/`Kill`)             |
| `tty`      | Tiada    | `TtyDriver` dan `MacRawGuard`                                                                         |
| `signal`   | Tiada    | `SignalDriver` dan `MacSignal` (`EVFILT_SIGNAL`)                                                       |

Apabila `fs` dan `tcp` diaktifkan serentak, `MacDriver` melaksanakan `SendFileDriver` secara tambahan, menggunakan `sendfile` Darwin untuk menghantar julang fail ke soket.

## Susunan fail

- `src/lib.rs`: Susunan modul, kawalan ciri dan eksport awam punca crate.
- `src/error.rs`: `MacError` dan penukaran kepada `io::Error`.
- `src/topo.rs`: Penguraian topologi dan penempatan kelas perkhidmatan `MacTopo`, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: Tanda amang kongsi dan pelaksanaan pengaktifan `EVFILT_USER` bagi `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` dan gelung peristiwa `kevent64`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, pengekodan alamat soket dan menunggu kesiapan.
- `src/tcp.rs`: `TcpDriver`, sambungan `connectx`, penghantaran dan penerimaan vektor, penerimaan terurus dan `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, pemprosesan batch `recvmsg_x`/`sendmsg_x` dan penurunan semula pakej demi pakej.
- `src/uds.rs`: `UdsDriver`, pengekodan alamat domain Unix dan pemulihan laluan usang.
- `src/fs_pool.rs`: `FsPool`, gelang pengeluar tunggal pengguna tunggal, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` dan `SendFileDriver`.
- `examples/wake_cancel.rs`: Demonstrasi pengaktifan antara thread, pengurasan bantu, hantaran tertangguh dan pemulihan menganggur.

## Penggunaan dan paparan

Contoh lengkap boleh laksana berikut sepadan dengan `examples/wake_cancel.rs`:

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

### Pemacu asas dan pengaktifan antara thread

- `MacPlatform` melaksanakan `Platform`, `probe_topo` mengembalikan `MacTopo`, `new_driver` cipta `Rc<MacDriver>` yang terikat kepada thread semasa dan `MacWake` yang boleh dipindahkan antara thread. `MacDriver::new` juga boleh digunakan.
- `MacDriver` melaksanakan `IoDriver`, menyediakan `flush_submit`, `submit_wait`, `reclaim_idle` dan `local_wake`. `submit_wait(None)` menunggu sehingga selesai, diaktifkan atau isyarat; `Some(d)` menghadkan tempoh tunggu; luput masa melebihi `i32::MAX` saat akan dipotong.
- `MacDriver` turut mempunyai `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` dan `register_aux_drain`. Setelah `net` diaktifkan, menyediakan `ready_live_cnt` dan `ready_seg_cnt`; setelah `fs` diaktifkan, menyediakan `fs_pool_started` dan `fs_pool`.
- `AuxDrain::drain` mengembalikan bilangan item yang diproses dalam pusingan ini. `submit_wait` menguras sumber berdaftar sekali sebelum tidur dan sekali selepas kembali, jadi item yang didorong oleh thread teras tidak perlu menunggu pemasa; item yang didorong oleh thread lain sampai bersama pengaktifan.
- `MacWake` melaksanakan `RemoteWake`, `wake` boleh dipanggil dari mana-mana thread. Panggilan selepas pemegang ditutup menjadi operasi kosong; apabila gelung sasaran sedang berjalan, hanya tanda kongsi ditetapkan; apabila sasaran menganggur, `EVFILT_USER` dipicu.

### Pengesanan topologi dan jam

- `MacTopo` melaksanakan `Topology`, membaca `hw.nperflevels` serta `hw.perflevel{level}.logicalcpu` dan `hw.perflevel{level}.physicalcpu`, menanda tahap sifar sebagai teras prestasi dan yang lain sebagai teras kecekapan; jika pohon ini tiada, turun kepada `hw.logicalcpu`, `hw.ncpu` dan `hw.physicalcpu`.
- `pin_current` menetapkan `QOS_CLASS_USER_INTERACTIVE` atau `QOS_CLASS_UTILITY` mengikut jenis teras, dan menulis label afiniti cache menggunakan `thread_affinity_policy`; `pin_verify` membaca balik dasar afiniti, jika kernel tidak menyokong pertanyaan, gunakan petunjuk kelas perkhidmatan thread semasa.
- `MacClock` melaksanakan `Clock`, `now_ns` dan `mono_now_ns` keduanya membaca `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Jam ini disediakan oleh commpage; penggambaran tidak masuk ke panggilan sistem dan kekal monoton sepanjang kitaran hidup proses.
- Modul `platform` hanya wujud dalam pembinaan macOS; `IS_NATIVE` sentiasa benar.

### Soket am dan tampung

Ciri `net` perlu diaktifkan.

- `UnboundSock` membungkus penerang yang belum ditugaskan kepada mana-mana gelung; melaksanakan `AsRawFd` dan `AsFd`; boleh gunakan `domain` dan `sock_type` untuk melihat keluarga protokol dan jenis; dipindah mengikut nilai antara teras.
- `MacSock` ialah soket yang telah diadopsi oleh gelung; menyediakan `raw_fd`, `domain`, `sock_type` dan `AsRawFd`. Jenis ini tidak boleh dipindahkan antara thread; slot kesiapan dikembalikan semasa pemusnahan.
- `MacBufPool` menyediakan `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` dan `mapped_byte_cnt`; `MacManagedBuf` menyediakan `len`, `cap`, `is_empty`, `class`, `as_slice`, dan melaksanakan `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` dan `SetLen`.
- `MacDriver` melaksanakan `NetDriver`, menyediakan `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` dan `sock_drop` lalai. Semua deskriptor baharu ditetapkan secara seragam sebagai tidak menyekat serta dengan `FD_CLOEXEC` dan `SO_NOSIGPIPE`, dan penggunaan semula alamat, `TCP_NODELAY`, penimbal penghantaran dan penerimaan serta `IPV6_V6ONLY` diterapkan mengikut `SockCfg`.
- Pengekodan alamat menulis ke `sin_len` atau `sin6_len`; semasa penguraian, sahkan dahulu bahawa panjang mencukupi untuk merangkumi keluarga alamat dan variasi sepadan, kemudian baca medan.

### Penulisan TCP dan penghantaran fail

- Setelah ciri `tcp` diaktifkan, `MacDriver` melaksanakan `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` dan `tcp_shutdown`.
- `tcp_connect_with` utamakan panggilan `connectx` dan menghantar pakej pertama bersama SYN; jika kernel menolak panggilan ini, turun kepada `connect` biasa diikuti penghantaran. Selepas sambungan automatik selesai, `SO_ERROR` digunakan untuk membezakan berjaya dan ditolak.
- Penghantaran dan penerimaan vektor menggunakan `readv` dan `writev`; `iovec` sehingga 16 diletak pada tumpuan, melebihi itu dipindah ke timbunan dan dihadkan oleh `IOV_MAX`. `tcp_send_zc` tiada laluan salinan sifar di Darwin, sama seperti `tcp_send`.
- `tcp_recv_managed` membaca petunjuk bait yang dibawa oleh peristiwa kesiapan; jika perlu, gunakan `FIONREAD` dan satu `MSG_PEEK` untuk mengesahkan semula, kemudian pinjam blok kolam saiz minimum mengikut petunjuk; jika petunjuk meleset, kembalikan blok kolam dan tidur semula.
- Apabila `fs` dan `tcp` diaktifkan serentak, `MacDriver::send_file_fd` dan `SendFileDriver::send_file_raw` menggunakan `sendfile` untuk memindahkan julang fail. Kernel akan menulis bilangan bait yang telah digerakkan walaupun `EAGAIN` atau gangguan isyarat; gelung mengikut ini untuk menggerakkan anjakan; permintaan panjang sifar dikembalikan terus sebelum dipanggil.

### Pemprosesan batch UDP dan ECN

Ciri `udp` perlu diaktifkan.

- `MacDriver` melaksanakan `UdpDriver`, merangkumi konfigurasi segerak (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), penghantaran dan penerimaan pakej tunggal dan batch automatik (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) serta laluan pantas tidak blok (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Had batch tunggal ialah 64 datum. `recvmsg_x` dan `sendmsg_x` diuraikan melalui `dlsym(RTLD_DEFAULT, ...)` pada penggunaan pertama dan dikastrankan per proses; jika simbol tiada atau mengembalikan `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, turun pakej demi pakej ke `recvmsg` dan `sendmsg`. Pembinaan penyahralatan menetapkan `HIO_MAC_UDP_NO_MSG_X` untuk memaksa laluan penurunan semula.
- `MsghdrX` diisytihar mengikut `struct msghdr_x` XNU; penegasan masa penterjemah menetapkan setiap anjakan medan `msghdr` awam serta saiz dan selari keseluruhan terikat kepada struktur tersebut.
- Hujung penerima membaca kelas trafik setiap pakej melalui `IP_RECVTOS` atau `IPV6_RECVTCLASS`, mengambil dua bit bawah sebagai kod ECN; `set_tos_ecn` menulis ke `IP_TOS` dan `IPV6_TCLASS` masing-masing.
- Penghantaran batch soket tersambung dahulu baca pihak lawan dengan `getpeername` dan bandingkan pakej demi pakej; jika tidak sepadan, laporkan `EISCONN`, untuk mengelak `sendmsg_x` senyap-senyap mengabaikan alamat destinasi di laluan pantas sambungan.
- `set_gro` menerima permintaan tetapi tidak melaksanakan penggabungan; `gso_max_seg` mengembalikan 1; `udp_send_gso` menyerahkan setiap segmen sebagai datum bebas kepada panggilan batch.

### Soket domain Unix

Ciri `uds` perlu diaktifkan.

- `MacDriver` melaksanakan `UdsDriver`, menyediakan `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` dan `uds_shutdown`.
- Laluan mesti menjadi laluan sistem fail bukan kosong: nama abstrak dengan bait pertama NUL ditolak, NUL dalaman dan laluan termasuk NUL akhir yang tidak muat dalam panjang `sun_path` turut memberi ralat; semasa pengekodan, tulis `sun_len`, panjang merangkumi keluarga alamat, laluan dan NUL akhir.
- Apabila `uds_bind` bertemu `EADDRINUSE`, sambung laluan itu dengan sonda datum dahulu: hanya item usang yang masih fail soket dan mengembalikan `ECONNREFUSED` akan dipadamkan dan dicuba semula; pemerhati aktif, fail biasa, direktori dan pautan simbolik dikekalkan seperti sedia.

### Operasi fail dan kolam disk

Ciri `fs` perlu diaktifkan.

- `MacFile` menyediakan `raw_fd`, `AsRawFd` dan `Debug`. Penerang disimpan sebagai `Rc<OwnedFd>`; operasi yang sedang berjalan memegang salinan sendiri; selepas masa depan dibatalkan dan pemegang dibuang, masih ditutup oleh pemegang terakhir.
- `FsPool` dimulakan oleh `MacDriver::fs_pool` mengikut keperluan. `submit` mengembalikan `FsFuture`; `submit_batch` mengembalikan `Vec<FsFuture<R>>` disusun mengikut urutan input, dan outputnya semua `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` dan `worker_qos` digunakan untuk pemerhatian.
- `FsOp` menyediakan `nop`, `callback`, serta pembina tidak selamat `read_at` dan `write_at` yang memerlukan pemanggil memastikan penerang dan tampung masih hidup. Apabila masa depan dibuang awal, pintasan mengikut tanda pembatalan slot gelang; beban yang ditinggalkan berlabuh di sisi slot dan dibebaskan oleh thread teras semasa pengurasan peristiwa selesai.
- Antara teras dan thread pekerja terdapat dua gelang pengeluar tunggal pengguna tunggal 256 slot; setiap indeks menempati satu baris cache 128 bait; thread pekerja sebelum tidur dan thread teras sebelum menolok bel semuanya melaksanakan pagar `SeqCst`, untuk mengelak susun atur semula storan dan muat di ARM64 menyebabkan kehilangan pengaktifan. Thread pekerja menangkap panic operasi dan menerbitkan selesai ralat, untuk mengelak slot gelang hilang selama-lamanya.
- `MacDriver` melaksanakan `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` lalai, serta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin tidak mempunyai `O_DIRECT`; `direct_supported` mengembalikan benar; semasa pembukaan, `F_NOCACHE` digunakan untuk menutup cache tampung seragam penerang tersebut; menolak petunjuk ini akan menyebabkan kegagalan pembukaan; `no_cache` hanya berusaha sedaya mungkin menutup cache. Baca dan tulis biasa masing-masing diserahkan kepada thread pekerja melalui `pread` dan `pwrite`; panjang tunggal tidak melebihi `i32::MAX`; pemegang dengan `O_APPEND` menggunakan `write` kerana XNU akan membuang semantik tambah dalam `pwrite`.
- `SyncMode::Data` dan `SyncMode::Barrier` bagi `file_sync` menggunakan `F_BARRIERFSYNC`; `SyncMode::Full` menggunakan `F_FULLFSYNC`; jika volume tidak menyokong perintah sepadan, turun ke `fsync`. `fs_sync_dir` membuka direktori dengan `O_DIRECTORY` kemudian laksanakan `F_FULLFSYNC`.
- `file_alloc` menggunakan `F_PREALLOCATE` dan `F_PEOFPOSMODE` untuk melabur sehingga hujung sasaran; mula-mula mahukan kesinambungan, jika gagal, buang kesinambungan dan cuba semula; `file_advise` menggunakan `F_RDAHEAD` untuk togol prabaca berurutan; `Advise::DontNeed` terus dikembalikan.

### Pembinaan silang bukan macOS

Pada sasaran bukan macOS, modul pemacu, rangkaian dan fail tidak diterjemah; hanya `MacError` dan `From<MacError> for io::Error` dieksportkan; modul `platform` juga tiada. Oleh itu, ruang kerja atas boleh melakar penterjemahan dan pemeriksaan rentas platform di persekitaran Linux, Windows dan lain-lain.
