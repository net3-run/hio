# hio_linux

Backend Linux untuk runtime hio, menyediakan secara serentak gelung peristiwa berasaskan penyelesaian `io_uring` dan gelung peristiwa berasaskan kesediaan `epoll`, serta menyuplai pengesanan topologi, pembangkitan rentas benang, slot fail tetap, TCP, TLS teras, pengelompokan UDP dan pemadatan segmen, soket domain Unix dan primitif fail asynchronous kepada gelung eksekusi teras tunggal.

Setiap pelepasan memilih backend secara automatik mengikut persekitaran larian: teras baharu menggunakan `io_uring`, teras lama atau bekas terhad jatuh kepada `epoll`. Kedua-dua gelung berkongsi set jenis awam yang sama, `LinuxDriver` dan setiap handle ialah enum backend peringkat kompilasi, lapisan protokol tidak perlu sedar akan pelaksanaan sebenar.

Permintaan teras berasaskan penyelesaian memegang buff dan keadaan penerangan sehingga sebelum dikembalikan, manakala benang sistem biasa tidak tergolong dalam mana-mana gelung. `hio_linux` memaku instans gelung, slot dalam peredaran dan kolam buff pada satu teras kerja, hanya berkongsi handle pembangkitan rentas benang `LinuxWake` secara serentak; pembangkitan mengutamakan tanda budi awam bersama, teras kerja dalam proses yang sama boleh menghantar peristiwa penyelesaian terus melalui gelung mesej.

## Ciri Teras

- Penyesuaian automatik dua backend: `LinuxBackend` membezakan mod automatik, paksa `io_uring` dan paksa `epoll`; mod automatik menyimpan kesimpulan pengesanan ke dalam cache tri-state peringkat proses (tidak diketahui, boleh guna, tidak boleh guna). Apabila tidak diketahui, semak `io_uring_disabled` dahulu kemudian bina gelung sebenar, jaya dicatat boleh guna, tolak keupayaan dicatat tidak boleh guna; apabila boleh guna, bina gelung terus, jika dilumpuhkan semasa larian maka tukar ke tidak boleh guna; apabila tidak boleh guna, terus guna `epoll`. Kekurangan sumber sementara hanya menyebabkan penurunan, tidak mengubah cache.
- Gagal terus jatuh: apabila `io_uring_setup` kembali `ENOSYS`, `EPERM`, `EACCES` atau `EINVAL`, catat sebagai tidak boleh guna kekal dan bertukar ke `epoll`; sistem dengan `io_uring_disabled=2` tidak dikesan. Ralat selain kekurangan sementara diungkapkan semula seperti asal dan tidak disimpan dalam cache.
- Ralat segera untuk handle rentas backend: menyerahkan soket atau fail dari gelung `epoll` kepada pendorong `io_uring` akan menghasilkan `InvalidInput`, tidak menyentuh penerang yang tidak dimiliki oleh gelung tersebut.
- Antara muka kernel tanpa pembungkus: entri giliran penyerahan, entri giliran penyempurnaan dan pengepala gelung kongsi dipetakan bait demi bait mengikut ABI kernel, disahkan melalui penetapan saiz dan ofset semasa penyusunan, tanpa melalui pustaka pembungkus pihak ketiga.
- Rundingan ciri berperingkat: pengawalan gelung mengundurkan bendera yang mencetuskan `EINVAL` mengikut tahap sokongan versi kernel, manakala pengesanan kod operasi dan pendaftaran deskriptor gelung diaktifkan sedaya upaya serta kembali ke laluan generik apabila tidak disokong.
- Pengaktifan hibrid rentas teras: `LinuxWake` memegang bendera terjaga, `eventfd` dan deskriptor gelung sasaran; tiada panggilan sistem dicetuskan apabila teras sasaran tidak tidur, penghantaran tanpa pemegang `IORING_OP_MSG_RING` diutamakan merentas teras pekerja, manakala thread biasa kembali menggunakan `eventfd`.
- Pembatalan tak segerak dan pengambilan semula sumber yatim: apabila `OpFuture` digugurkan dalam keadaan dalam transit, pemilikan penimbal dipindahkan kepada konteks slot dan pembatalan tak segerak dimasukkan ke dalam giliran; penimbal, blok pinjaman gelung penimbal atau deskriptor yang baharu diterima hanya dibebaskan selepas kernel akhirnya mengembalikannya.
- Satu hantaran tunggu: penjejakan kebangkitan dan hantaran terkumpul masuk ke teras bersama satu `submit_and_wait(1, ...)` yang sama; pusingan tunggu tidak lagi menanggung satu panggilan sistem tambahan untuk hantaran.
- Kitar semula buffer sementara: pembukaan laluan pendek dan penghuraian-pengumpulan kecil berkongsi `ScratchPool` dalam pendorong; buffer laluan dan jadual `iovec` dikitar semula mengikut pusingan, dan dikutip secara berperingkat mengikut had simpanan apabila kosong.
- Cari slot tunggal: acara siap menggunakan satu `get_checked_mut` untuk pada masa sama mengesahkan generasi dan memperoleh slot; acara siap yang telah dibebaskan atau tamat tempoh terus dibuang, tiada pencarian jadual berulang.
- Pemusnahan selaras: `LinuxFile` dan `LinuxSock` berkongsi teras tunggal `Rc<OwnedFd>`; operasi dalam talian masing-masing memegang salinan; `Drop` melalui `file_drop` / `sock_drop` lalai membebaskan dengan selamat pembatalan pada benang pemanggil, tidak menteroka tugasan.
- Pemulihan kongsi bersyarat: `has_dirty_reclaim` hanya ditetapkan benar apabila halaman boleh pulih muncul dalam slab, hook pemulihan didaftarkan, atau buffer terkumpul melebihi had simpanan; gelung idle boleh memblok tanpa terhingga tanpa berputar.
- Irisan ciri ortogon: `uring`, `poll` dan `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` masing-masing dikawal secara berasingan; sasaran bukan Linux dikompil sebagai pustaka kosong, memastikan ruang kerja peringkat atas dapat melengkapkan semakan rentas platform.
- Pengesanan perkakasan dan persekitaran: modul `tune` membaca `topology/core_type` dan `cpu_capacity` untuk membezakan teras Perf/Eff (jika fail tiada atau nilai tidak diketahui, semua dianggap Perf), menyemak kuota CPU melalui rantai nenek `cpu.max` cgroup v2 proses semasa (atau `cpu.cfs_quota_us` di bawah pautan v1 `cpu,cpuacct`), serta menentukan mod kuasa rendah dari darjat platform ACPI atau keadaan bateri; `profile_env` menyusun keputusan menjadi `ProfileEnv`. `probe_eff_cpu_li` memberikan senarai teras kecekapan tenaga dalam satu pengesanan yang sama, `confine_eff_cpu` mengekang pekerja penyekat dalam set tersebut, `bind_local_numa` menetapkan `MPOL_PREFERRED` untuk nod NUMA teras pertama yang dibenarkan, pemanggil yang telah memegang topologi guna `bind_local_numa_node` untuk menetapkan nod secara langsung; apabila teras tidak menyokong, keizinan tidak mencukupi atau nod di luar had, kembali `false` tanpa ralat.
- Primitif Linux bersama: topologi, jam, enjin isyarat, imbasan direktori belanjakan, pendarahan proses, memori berkongsi, pemantauan fail dan TLS teras dilaksanakan secara berpusat di [hio_linux_sys](https://docs.rs/hio_linux_sys), crate ini hanya melakukan pengikatan kontrak dan semula.

## Pengawalan Ciri

| Nama ciri   | Aktif bersama              | Keupayaan baharu                                                                                       |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Ciri lalai | `uring`, `poll`       | Dua backend boleh dipilih                                                                                   |
| `uring`  | Tiada                    | Gelung penyelesaian `io_uring`, op kod gelung mentah `op_code`                                                  |
| `poll`   | `hio_epoll`           | Gelung kesediaan `epoll`                                                                             |
| `net`    | Tiada                    | `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` yang dikongsi dua backend; jadual slot fail tetap `io_uring` |
| `tcp`    | `net`                 | `TcpDriver`; `io_uring` pengurusan buff gelung untuk penerimaan (termasuk pemenuhan semula `ENOBUFS`) dan `SEND_ZC`, `epoll` pendorong kesediaan untuk hantar dan terima   |
| `ktls`   | Tiada                    | Pemasangan kunci `SOL_TLS` / `TCP_ULP`; apabila `tcp` turut dibuka, `LinuxSock` melaksanakan `AsKtlsFd`                      |
| `udp`    | `net`                 | `UdpDriver`, hantar-terima belanjakan 64 pakej dan laluan pantas lonjakan tak sekat; `io_uring` turut mempunyai pemadatan segmen GSO/GRO                   |
| `uds`    | `net`                 | Pelaksanaan `UdsDriver`, sambungan dan hantar-terima asynchronous untuk laluan dan soket abstrak `AF_UNIX`                                       |
| `fs`     | Tiada                    | `LinuxFile`, baca-tulis titik tetap `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, pra-alokasi dan pengurusan direktori            |
| `signal` | Tiada                    | `SignalDriver`, `LinuxSignal`; dua backend berkongsi pemproses `sigaction` dan slot penerang pembangkitan                   |
| `shm`    | Tiada                    | `ShmDriver` dan `LinuxShm`                                                                      |
| `proc`   | Tiada                    | `ProcSpawnDriver`, `proc_spawn` dan `proc_kill`                                                  |
| `tty`    | Tiada                    | `TtyDriver` dan `LinuxRawGuard`                                                                 |
| `watch`  | Tiada                    | `WatchDriver`, pemantauan direktori, menunggu keluar proses dan menunggu penerang mentah                                           |

Wajib setidak-tidaknya satu daripada `uring` atau `poll`, jika tidak kompilasi sasaran Linux akan gagal. Apabila `fs` dan `tcp` dibuka serentak, `LinuxDriver` turut melaksanakan `SendFileDriver`: `io_uring` menggunakan `splice` kolam paip, `epoll` menggunakan `sendfile`.

## Susun Atur Fail

Crate ini hanya menyimpan lapisan pemilihan backend dan handle yang mudah alih, pelaksanaan dua jenis gelung peristiwa berada di dalam crate backend masing-masing.

- `src/lib.rs`: organisasi modul, pengawalan ciri dan eksport awam akar crate.
- `src/tune.rs`: Jenis teras P/E dan senarai teras kecekapan tenaga, kuota CPU cgroup, keadaan kuasa rendah dan pengesanan ikatan tempatan NUMA.
- `src/select/mod.rs`: Pemilihan `LinuxBackend`, pengesanan sekali jalan, penyerahan kontrak untuk `LinuxDriver` / `LinuxWake` / `LinuxPlatform` dan setiap enum handle.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` yang dikongsi dua backend, serta pemasangan `AsKtlsFd` `LinuxSock` mengikut kunci.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Menyerahkan kontrak setiap pendorong mengikut backend semasa ke `io_uring` atau `epoll`.
- Topologi, jam, enjin isyarat, imbasan direktori belanjakan, pendarahan proses, memori berkongsi, pemantauan fail dan TLS teras dilaksanakan oleh hio_linux_sys, akar crate hanya menyemula `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` dan antara muka kTLS.
- Implementation berasaskan penyelesaian `io_uring` (ABI teras, gelung, pembatalan, pembangkitan, soket, gelung buff dan primitif fail) berada di [hio_uring](https://docs.rs/hio_uring).
- Implementation berasaskan kesediaan `epoll` berada di [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: demonstrasi pengaktifan merentas thread, operasi kosong tak segerak dan pemulangan penimbal apabila tamat masa.

## Penggunaan dan Antara Muka

Contoh lengkap yang boleh dijalankan berikut sepadan dengan `examples/wake_cancel.rs`:

```rust
//! Pencampuran pembangkitan, operasi kosong asynchronous dan pemulangan buff tamat masa pada satu gelung peristiwa Linux.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// Demonstrasi larian.
  pub fn run() -> io::Result<()> {
    // Operasi kosong mentah dan slot tamat masa hanya wujud dalam backend berasaskan penyelesaian.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Benang sistem biasa tidak memegang gelung, maka hanya boleh meningkatkan kiraan peristiwa.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Operasi kosong asynchronous diselesaikan melalui gelung yang sama.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Tamat masa mengekalkan buff hidup, selepas tempoh tamat buff dipulangkan seperti asal.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Pemilihan Backend

- `LinuxBackend::Auto` mengesan secara automatik secara lalai: pemboleh ubah persekitaran `HIO_LINUX_BACKEND` diberi keutamaan, diikuti membaca `/proc/sys/kernel/io_uring_disabled`, terakhir disahkan dengan satu `io_uring_setup` sebenar; gelung yang berjaya dibina terus digunakan, tidak mencipta gelung pengesanan tambahan.
- `HIO_LINUX_BACKEND` menerima `auto`, `uring`, `io_uring`, `epoll` dan `poll`, nilai lain kembali `InvalidInput`.
- `LinuxDriver::with_backend` boleh memaksa backend secara tersurat; backend yang tidak dikompil akan kembali `Unsupported`.
- `LinuxDriver::backend` kembali `IoUring` atau `Epoll` yang benar-benar digunakan.
- `LinuxPlatform::new_driver` setara dengan `LinuxDriver::new`, menggunakan mod automatik.

### Pemacu Asas dan Pengaktifan Rentas Teras

- `LinuxPlatform` melaksanakan `Platform`, dan mencipta `Rc<LinuxDriver>` yang terikat pada thread semasa serta `LinuxWake` yang boleh dipindahkan merentas thread melalui `new_driver`.
- `LinuxDriver` melaksanakan `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), dan menyediakan `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` serta kaedah pemerhatian keadaan (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). Backend `epoll` tiada slot gelung mentah, kaedah pemerhatian ini kembali sifar atau `false`, kaedah penghantaran kembali `Unsupported`.
- `LinuxWake` melaksanakan `RemoteWake`, `wake` untuk benang biasa, `wake_from_core` mengutamakan penghantaran terus melalui gelung mesej apabila benang pemanggil memegang pendorong dan kedua-dua hujung ialah `io_uring`, jika tidak jatuh ke `eventfd`.
- `op_code` mendedahkan pemalar kod operasi `io_uring` yang digunakan oleh prob dalaman.

### Pengesanan Topologi dan Jam

- `LinuxTopo` melaksanakan `Topology`, membaca CPU sistem, nod NUMA, kumpulan hiperthread dan sekatan cpuset/cgroup, serta menyediakan pengikatan afiniti teras.
- `LinuxClock` melaksanakan `Clock`, dengan `mono_now_ns` mengembalikan cap masa nanosaat monoton.
- `platform::IS_NATIVE` menunjukkan sama ada binaan semasa menyasarkan platform Linux.

### Soket Generik dan Jadual Fail Tetap

Ciri `net` perlu diaktifkan.

- `UnboundSock` membungkus penerang soket bawah yang belum diikat kepada gelung peristiwa tertentu (melaksanakan `AsRawFd` dan `AsFd`, `domain` / `sock_type` untuk melihat keluarga protokol dan jenis), boleh dipindahkan ke teras sasaran melalui `sock_adopt`.
- `LinuxSock` terdiri daripada varian `io_uring` atau `epoll`, menyediakan `raw_fd`, `domain`, `sock_type` dan `detach_fd`; varian `io_uring` turut mempunyai indeks slot fail tetap `fixed_idx`, apabila pemilikan dihuraikan slot didaftarkan semula secara automatik dan penerang ditutup.
- `LinuxBufPool` dan `LinuxManagedBuf` menyediakan buff penerimaan yang diurus mengikut arena halaman, pemerhatian `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; varian `io_uring` turut mempunyai `pbuf_active`, `enobuf_cnt` dan `alloc` langsung, varian `epoll` menyewa berdasarkan petua bait teras mengikut keperluan.
- Dua backend `LinuxDriver` kedua-duanya melaksanakan `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` lalai); pemerhatian jadual fail tetap (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) kembali sifar di bawah `epoll`.

### Pengangkutan TCP dan Penyulitan Kernel

- Selepas ciri `tcp` diaktifkan, `LinuxDriver` melaksanakan `TcpDriver`, meliputi `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (menyokong penubuhan sambungan TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` dan `tcp_shutdown`.
- Apabila `tcp` dan `ktls` diaktifkan serentak, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, pemalar `TLS_CIPHER_*` dan keluarga struktur `TlsCryptoInfo` dieksport; `LinuxSock` menyediakan pelaksanaan `AsKtlsFd` yang boleh digunakan untuk menyuntik kunci hantar dan terima ke dalam kernel.

### Pemprosesan Kelompok UDP dan Agregasi Segmen

Ciri `udp` perlu diaktifkan.

- `LinuxDriver` melaksanakan `UdpDriver`, merangkumi konfigurasi segerak (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), penghantaran/penerimaan satu paket dan berkelompok secara tak segerak (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) serta laluan pantas tak menyekat (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Had setiap kelompok ialah 64 datagram, manakala had muatan satu paket GSO ditetapkan mengikut famili protokol kepada 65507 bait bagi IPv4 / 65487 bait bagi IPv6 natif (`gso_max_seg` mengembalikan 1 jika prob gagal atau diturunkan); apabila kernel tidak menyokong `UDP_SEGMENT` atau melaporkan ralat kerana had dilebihi, penghantaran akan dipecahkan secara automatik atau dialihkan ke laluan `sendmmsg`.

### Soket Domain Unix

Ciri `uds` perlu diaktifkan.

- `LinuxDriver` melaksanakan `UdsDriver`, menyediakan `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` dan `uds_shutdown`, serta menyokong soket laluan dan ruang nama abstrak.

### Operasi Fail dan Penghantaran Sifar Salinan

- Apabila ciri `fs` dibuka, `LinuxFile` (`raw_fd` dan `AsRawFd`) diekspor, `LinuxDriver` melaksanakan `FsDriver`, `Cap::direct_io` benar, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (di bawah `io_uring`, `SyncMode::Data` dan `SyncMode::Barrier` menggunakan `IORING_FSYNC_DATASYNC`, di bawah `epoll` sepadan `fdatasync`, `SyncMode::Full` menggunakan `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` lalai, serta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Apabila `fs` dan `tcp` dibuka serentak, `LinuxDriver` melaksanakan `SendFileDriver::send_file_raw`: `io_uring` menyimpan pasangan paip dalam teras dan menggunakan `splice` untuk memindahkan julat fail secara asynchronous ke soket aliran, `epoll` menggunakan `sendfile(2)` untuk melengkapkan penghantaran tanpa salinan yang sama.
- `io_uring` menyokong buff tetap: `register_buf_li` mendaftarkan `IORING_REGISTER_BUFFERS` dengan senarai `IoSliceRaw`, `file_read_fixed_at` dan `file_write_fixed_at` menggunakan indeks slot melalui `READ_FIXED` / `WRITE_FIXED`, menjimatkan kos kunci halaman bagi setiap pemindahan; `unregister_buf_li` mendaftarkan semula, dan apabila pendorong dihuraikan, pendaftaran semula dilakukan secara automatik sebelum gelung ditutup.
- `register_buf_li` ialah kaedah `unsafe`: semasa pendaftaran, alamat dan panjang buff mesti kekal sah, tidak boleh dibebaskan atau diagihkan semula. Backend `epoll` tiada jadual buff tetap, pendaftaran kembali `Unsupported`, pendaftaran semula ialah operasi kosong.

### Binaan Silang Bukan Linux

Di bawah sasaran bukan Linux, pendorong, jenis rangkaian dan fail tidak diekspor, badan crate kosong, memastikan ruang kerja peringkat atas boleh melengkapkan kompilasi dan semakan rentas platform di persekitaran macOS, Windows dan lain-lain.
