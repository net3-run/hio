# hio_linux

Backend Linux untuk runtime hio, menyediakan event loop berbasis penyelesaian `io_uring` dan event loop berbasis kesiapan `epoll`, serta menyediakan ke eksekusi loop single-core: deteksi topologi, wake antarmuka thread, slot file tetap, TCP, TLS kernel, pemrosesan batch dan agregasi segmen UDP, soket domain Unix, dan primitive asinkron file.

Satu artefak rilis secara otomatis memilih backend berdasarkan lingkungan runtime: kernel baru menggunakan `io_uring`, kernel lama atau container terbatas fallback ke `epoll`. Kedua loop berbagi satu set tipe publik yang sama, `LinuxDriver` dan setiap handle adalah enum backend saat kompilasi, lapisan protokol tidak perlu mengetahui implementasi aktual.

Permintaan kernel berbasis penyelesaian terus menahan buffer dan state deskripsi hingga kembali, sedangkan thread sistem biasa tidak berafiliasi dengan ring mana pun. `hio_linux` memfiksasi instance ring, slot in-flight, dan pool buffer pada satu kerja core, hanya berbagi handle wake antarmuka thread `LinuxWake`; wake diprioritaskan melalui flag atomik wake bersama, core kerja dalam proses yang sama dapat langsung mengirim event penyelesaian melalui message ring.

## Fitur Utama

- Adaptasi otomatis dual-backend: `LinuxBackend` membedakan otomatis, paksa `io_uring`, dan paksa `epoll`; mode otomatis menyimpan kesimpulan deteksi ke cache tiga-state tingkat proses (tidak diketahui, tersedia, tidak tersedia). Saat tidak diketahui, cek `io_uring_disabled` dulu lalu buat ring secara aktual, sukses catat tersedia, ditolak capability catat tidak tersedia; saat tersedia langsung buat ring, jika dinonaktifkan saat runtime maka ubah catat tidak tersedia; saat tidak tersedia langsung gunakan `epoll`. Kekurangan sumber daya sementara hanya fallback, tidak mengubah cache.
- Gagal berarti fallback: ketika `io_uring_setup` mengembalikan `ENOSYS`, `EPERM`, `EACCES`, atau `EINVAL`, catat sebagai tidak tersedia permanen dan beralih ke `epoll`; sistem dengan `io_uring_disabled=2` tidak dideteksi. Kesalahan lain di luar kekurangan sementara dilempar apa adanya dan tidak di-cache.
- Handle lintas-backend langsung error: menyerahkan soket atau file dari loop `epoll` ke driver `io_uring` akan menghasilkan `InvalidInput`, tidak akan menyentuh deskriptor yang tidak milik loop tersebut.
- Antarmuka kernel tanpa wrapper: submission queue entry, completion queue entry, dan shared ring header dipetakan byte-per-byte sesuai ABI kernel, diverifikasi oleh assert ukuran dan offset di waktu kompilasi, tanpa library wrapper pihak ketiga.
- Negosiasi fitur progresif: inisialisasi ring melakukan fallback flag `EINVAL` sesuai tingkat dukungan versi kernel; deteksi opcode dan registrasi deskriptor ring diaktifkan secara best-effort dan kembali ke jalur generik jika tidak tersedia.
- Hybrid cross-core wake: `LinuxWake` memegang awake flag, `eventfd`, dan deskriptor ring target; jika target core tidak sedang sleep, tidak ada sistem call yang dipicu — antar worker core diprioritaskan melalui `IORING_OP_MSG_RING` zero-handle delivery, thread biasa fallback ke `eventfd`.
- Pembatalan asinkron dan rekapitulasi orphan: `OpFuture` memindahkan ownership buffer ke slot context dan membaris pembatalan asinkron saat state in-flight dibuang; buffer, blok pinjaman buffer ring, atau deskriptor penerima baru dilepaskan setelah kernel melakukan delay return.
- Satu kali submit-and-wait: polling wake-up dan submit tersimpan masuk ke kernel melalui `submit_and_wait(1, ...)` yang sama, sehingga ronde tunggu tidak lagi membebani satu panggilan sistem ekstra untuk submit.
- Reuse buffer sementara: open jalur pendek dan scatter-gather kecil berbagi `ScratchPool` di dalam driver; buffer jalur dan tabel `iovec` dipakai ulang antar ronde, dan direclaim dengan throttle sesuai batas retensi saat idle.
- Pencarian slot tunggal: event penyelesaian menggunakan satu panggilan `get_checked_mut` untuk memvalidasi generasi sekaligus mengambil slot; penyelesaian yang sudah dilepas atau kedaluwarsa langsung dibuang tanpa pencarian tabel berulang.
- Destruct sinkron: `LinuxFile` dan `LinuxSock` berbagi `Rc<OwnedFd>` single-thread; operasi in-flight masing-masing memegang klon; `Drop` melepaskan secara cancellation-safe di thread pemanggil via `file_drop` / `sock_drop` bawaan tanpa mengantrikan tugas.
- Reclaim idle bersyarat: `has_dirty_reclaim` hanya diset true saat halaman yang dapat direclaim muncul di slab, hook reclaim terdaftar, atau buffer tersimpan melebihi batas retensi; loop spin dengan demikian dapat memblokir tanpa batas tanpa berputar.
- Slicing fitur orthogonal: `uring`, `poll` dan `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` masing-masing dikendalikan secara independen saat kompilasi; target non-Linux dikompilasi menjadi pustaka kosong, menjamin workspace tingkat atas dapat menyelesaikan pemeriksaan lintas platform.
- Deteksi hardware dan lingkungan: modul `tune` membaca `topology/core_type` dan `cpu_capacity` untuk membedakan core Perf/Eff (file hilang atau nilai tidak diketahui dianggap semua Perf), mengikuti chain ancestor cgroup v2 `cpu.max` proses ini (atau `cpu.cfs_quota_us` di bawah mount `cpu,cpuacct` v1) untuk menentukan kuota CPU, dan dari tier platform ACPI atau status baterai untuk menentukan mode daya rendah; `profile_env` merakit hasil menjadi `ProfileEnv`. `probe_eff_cpu_li` memberikan daftar core efisienergi dalam deteksi yang sama, `confine_eff_cpu` membatasi worker blocking pada himpunan tersebut, `bind_local_numa` mengatur `MPOL_PREFERRED` untuk node NUMA core pertama yang diizinkan, pemanggil yang sudah memiliki topologi gunakan `bind_local_numa_node` untuk langsung menentukan node; kernel tidak mendukung, izin tidak cukup, atau node out-of-bound mengembalikan `false` tanpa kegagalan.
- Primitive Linux bersama: topologi, clock, signal engine, pemindaian direktori batch, derivasi proses, shared memory, file watching, dan kernel TLS diimplementasi secara terpusat oleh [hio_linux_sys](https://docs.rs/hio_linux_sys), crate ini hanya melakukan binding kontrak dan re-eksportasi.

## Fitur Gate

| Nama fitur   | Mengaktifkan terkait              | Kemampuan baru                                                                                       |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Fitur default | `uring`, `poll`       | Dual-backend dapat dipilih                                                                                   |
| `uring`  | Tidak ada                    | Loop `io_uring` berbasis penyelesaian, opcode ring mentah `op_code`                                                  |
| `poll`   | `hio_epoll`           | Loop `epoll` berbasis kesiapan                                                                             |
| `net`    | Tidak ada                    | `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` yang dipakai bersama kedua backend; tabel slot file tetap `io_uring` |
| `tcp`    | `net`                 | `TcpDriver`; `io_uring` buffer ring untuk penerimaan paket (termasuk pengisian ulang `ENOBUFS`) dan `SEND_ZC`, `epoll` readiness-driven rx/tx   |
| `ktls`   | Tidak ada                    | Instalasi kunci `SOL_TLS` / `TCP_ULP`; saat `tcp` juga diaktifkan, `LinuxSock` mengimplementasi `AsKtlsFd`                      |
| `udp`    | `net`                 | `UdpDriver`, pengiriman/penerimaan batch 64 paket dan fast-path burst non-blocking; `io_uring` juga memiliki agregasi segmen GSO/GRO                   |
| `uds`    | `net`                 | Implementasi `UdsDriver`, jalur `AF_UNIX` dan koneksi/penerimaan asinkron soket abstrak                                       |
| `fs`     | Tidak ada                    | `LinuxFile`, `FsDriver` baca/tulis posisi tetap, `O_DIRECT`, `fsync`/`fdatasync`, pra-alokasi dan manajemen direktori            |
| `signal` | Tidak ada                    | `SignalDriver`, `LinuxSignal`; kedua backend berbagi handler `sigaction` dan slot deskriptor wake                   |
| `shm`    | Tidak ada                    | `ShmDriver` dan `LinuxShm`                                                                      |
| `proc`   | Tidak ada                    | `ProcSpawnDriver`, `proc_spawn` dan `proc_kill`                                                  |
| `tty`    | Tidak ada                    | `TtyDriver` dan `LinuxRawGuard`                                                                 |
| `watch`  | Tidak ada                    | `WatchDriver`, monitoring direktori, penanti kelulusan proses dan penanti deskriptor mentah                                           |

Minimal perlu `uring` atau `poll`, jika tidak target Linux gagal kompilasi. Saat `fs` dan `tcp` diaktifkan bersamaan, `LinuxDriver` mengimplementasi tambahan `SendFileDriver`: `io_uring` menggunakan pipe pool `splice`, `epoll` menggunakan `sendfile`.

## Struktur File

Crate ini hanya mempertahankan lapisan pemilihan backend dan handle portabel, implementasi kedua event loop berada di crate backend masing-masing.

- `src/lib.rs`: organisasi modul, fitur gate, dan ekspor publik di akar crate.
- `src/tune.rs`: tipe core P/E dan daftar core efisienergi, kuota CPU cgroup, status daya rendah, dan deteksi binding lokal NUMA.
- `src/select/mod.rs`: pemilihan `LinuxBackend`, deteksi sekali jalan, forward kontrak `LinuxDriver` / `LinuxWake` / `LinuxPlatform` dan enum handle lainnya.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` yang dipakai bersama kedua backend, serta instalasi per-kunci `AsKtlsFd` untuk `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: meneruskan kontrak driver masing-masing ke `io_uring` atau `epoll` sesuai backend saat ini.
- Topologi, clock, signal engine, pemindaian direktori batch, derivasi proses, shared memory, file watching, dan kernel TLS diimplementasi oleh hio_linux_sys, root crate hanya re-eksportasi `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` dan antarmuka kTLS.
- Implementasi berbasis penyelesaian `io_uring` (ABI kernel, ring, pembatalan, wake, soket, buffer ring, dan primitive file) terdapat di [hio_uring](https://docs.rs/hio_uring).
- Implementasi berbasis kesiapan `epoll` terdapat di [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: demonstrasi cross-thread wake, async no-op, dan pengembalian buffer saat timeout.

## Penggunaan dan Antarmuka

Contoh lengkap yang dapat dieksekusi di bawah sesuai dengan `examples/wake_cancel.rs`:

```rust
//! Wake campuran, nop asinkron, dan pengembalian buffer timeout pada satu event loop Linux.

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

  /// Jalankan demo.
  pub fn run() -> io::Result<()> {
    // Nop mentah dan slot timeout hanya ada di backend berbasis penyelesaian.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Thread sistem biasa tidak memegang ring, sehingga hanya bisa menaikkan penghitung event.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Nop asinkron diselesaikan melalui loop yang sama.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Timeout mempertahankan buffer tetap hidup, setelah jatuh tempo dikembalikan apa adanya.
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

### Pemilihan backend

- `LinuxBackend::Auto` secara default melakukan deteksi otomatis: variabel lingkungan `HIO_LINUX_BACKEND` diprioritaskan, kemudian membaca `/proc/sys/kernel/io_uring_disabled`, terakhir memverifikasi dengan satu `io_uring_setup` nyata; ring yang berhasil dibuat langsung digunakan, tidak membuat ring deteksi tambahan.
- `HIO_LINUX_BACKEND` menerima `auto`, `uring`, `io_uring`, `epoll`, dan `poll`, nilai lain mengembalikan `InvalidInput`.
- `LinuxDriver::with_backend` dapat memaksa backend secara eksplisit; backend yang tidak dikompilasi mengembalikan `Unsupported`.
- `LinuxDriver::backend` mengembalikan `IoUring` atau `Epoll` yang sebenarnya digunakan.
- `LinuxPlatform::new_driver` ekuivalen dengan `LinuxDriver::new`, menggunakan mode otomatis.

### Driver Dasar dan Cross-Core Wake

- `LinuxPlatform` mengimplementasikan `Platform`, melalui `new_driver` membuat `Rc<LinuxDriver>` yang terikat ke thread saat ini dan `LinuxWake` yang dapat dikirim lintas thread.
- `LinuxDriver` mengimplementasi `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), dan menyediakan `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` serta metode observasi status (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). Backend `epoll` tidak memiliki slot ring mentah, metode observasi ini mengembalikan nol atau `false`, metode submit mengembalikan `Unsupported`.
- `LinuxWake` mengimplementasi `RemoteWake`, `wake` untuk thread biasa, `wake_from_core` secara prioritas menggunakan message ring langsung saat thread pemanggil memegang driver dan kedua ujung adalah `io_uring`, jika tidak fallback ke `eventfd`.
- `op_code` mengekspos konstanta kode operasi `io_uring` yang digunakan oleh probe internal.

### Deteksi Topologi dan Jam

- `LinuxTopo` mengimplementasikan `Topology`, membaca CPU sistem, node NUMA, grup hyperthreading, dan batasan cpuset/cgroup serta menyediakan core affinity binding.
- `LinuxClock` mengimplementasikan `Clock`, `mono_now_ns` mengembalikan timestamp nanosecond monoton.
- `platform::IS_NATIVE` menunjukkan apakah build saat ini ditargetkan ke platform Linux.

### Socket Generik dan Tabel File Fixed

Perlu mengaktifkan fitur `net`.

- `UnboundSock` membungkus deskriptor soket underlying yang belum terikat ke event loop spesifik (mengimplementasi `AsRawFd` dan `AsFd`, `domain` / `sock_type` untuk melihat family protokol dan tipe), dapat dimigrasikan ke target core melalui `sock_adopt`.
- `LinuxSock` terdiri dari varian `io_uring` atau `epoll`, menyediakan `raw_fd`, `domain`, `sock_type`, dan `detach_fd`; varian `io_uring` juga memiliki indeks slot file tetap `fixed_idx`, saat dekonstruksi ownership secara otomatis mendaftarkan ulang slot dan menutup deskriptor.
- `LinuxBufPool` dan `LinuxManagedBuf` menyediakan buffer penerimaan yang dikelola berdasarkan arena halaman, observasi `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; varian `io_uring` juga memiliki `pbuf_active`, `enobuf_cnt`, dan `alloc` langsung, varian `epoll` menyewa sesuai kebutuhan melalui byte hint kernel.
- Kedua backend `LinuxDriver` mengimplementasi `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, default `sock_drop`); observasi tabel file tetap (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) mengembalikan nol di bawah `epoll`.

### Transfer TCP dan Enkripsi Kernel

- Setelah mengaktifkan fitur `tcp`, `LinuxDriver` mengimplementasikan `TcpDriver`, mencakup `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (mendukung TFO connection), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, dan `tcp_shutdown`.
- Saat `tcp` dan `ktls` diaktifkan bersamaan, mengekspor `install_ktls_key`, konstanta `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` serta struktur keluarga `TlsCryptoInfo`; `LinuxSock` menyediakan `AsKtlsFd` yang dapat digunakan untuk menyuntikkan kunci transmit/receive ke kernel.

### Batch UDP dan Agregasi Segmentasi

Perlu mengaktifkan fitur `udp`.

- `LinuxDriver` mengimplementasikan `UdpDriver`, mencakup konfigurasi sinkron (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), I/O paket tunggal dan batch asinkron (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) serta fast path non-blocking (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Batas batch tunggal 64 datagram, batas payload GSO per paket dikonvergensi per protocol family ke IPv4 65507 byte / IPv6 native 65487 byte (`gso_max_seg` probe gagal atau fallback mengembalikan 1); jika kernel tidak mendukung `UDP_SEGMENT` atau error melebihi batas, otomatis melakukan split atau beralih ke jalur `sendmmsg` untuk pengiriman.

### Unix Domain Socket

Perlu mengaktifkan fitur `uds`.

- `LinuxDriver` mengimplementasikan `UdsDriver`, menyediakan `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, dan `uds_shutdown`, mendukung socket path dan abstract namespace.

### Operasi File dan Zero-Copy Send

- Setelah fitur `fs` diaktifkan, `LinuxFile` (`raw_fd` dan `AsRawFd`) diekspor, `LinuxDriver` mengimplementasi `FsDriver`, `Cap::direct_io` bernilai true, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (di `io_uring` `SyncMode::Data` dan `SyncMode::Barrier` menggunakan `IORING_FSYNC_DATASYNC`, di `epoll` berkorespondensi dengan `fdatasync`, `SyncMode::Full` menggunakan `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, serta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Saat `fs` dan `tcp` diaktifkan bersamaan, `LinuxDriver` mengimplementasi `SendFileDriver::send_file_raw`: `io_uring` meng-cache pipe berpasangan dalam core dan menggunakan `splice` untuk transfer asinkron interval file ke soket streaming, `epoll` menggunakan `sendfile(2)` untuk pengiriman zero-copy yang sama.
- `io_uring` mendukung buffer tetap: `register_buf_li` mendaftarkan `IORING_REGISTER_BUFFERS` dengan daftar `IoSliceRaw`, `file_read_fixed_at` dan `file_write_fixed_at` menggunakan indeks slot untuk `READ_FIXED` / `WRITE_FIXED`, menghemat overhead page lock per transfer; `unregister_buf_li` mendaftarkan ulang, dan saat dekonstruksi driver secara otomatis mendaftarkan ulang sebelum menutup ring.
- `register_buf_li` adalah metode `unsafe`: selama periode registrasi, alamat dan panjang buffer harus tetap valid, tidak boleh dilepaskan atau dialokasikan ulang. Backend `epoll` tidak memiliki tabel buffer tetap, registrasi mengembalikan `Unsupported`, pembatalan registrasi adalah no-op.

### Cross-Build Non-Linux

Di target non-Linux, driver, tipe jaringan, dan file tidak diekspor, tubuh crate kosong, menjamin workspace tingkat atas dapat menyelesaikan kompilasi dan pemeriksaan lintas platform di lingkungan macOS, Windows, dll.
