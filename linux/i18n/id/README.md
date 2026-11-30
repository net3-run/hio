[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Backend Linux untuk runtime `hio`, diimplementasikan langsung berdasarkan antarmuka kernel mentah `io_uring`, menyediakan deteksi topologi, hybrid wake, fixed file slot, TCP, kernel TLS, batch UDP dan agregasi segmentasi, Unix domain socket, serta primitive asinkron file untuk loop eksekusi single-core.

Request kernel tipe completion tetap menahan buffer dan state deskriptor sebelum kembali, sementara thread sistem biasa tidak terikat ke ring mana pun. `hio_linux` mengikat instance ring, in-flight slot, dan buffer pool ke satu worker core, hanya berbagi handle wake `LinuxWake` antar thread; wake diprioritaskan melalui shared atomic awake flag, worker core dalam proses yang sama dapat langsung mengirim event completion melalui message ring.

## Fitur Utama

- Antarmuka kernel tanpa wrapper: submission queue entry, completion queue entry, dan shared ring header dipetakan byte-per-byte sesuai ABI kernel, diverifikasi oleh assert ukuran dan offset di waktu kompilasi, tanpa library wrapper pihak ketiga.
- Negosiasi fitur progresif: inisialisasi ring melakukan fallback flag `EINVAL` sesuai tingkat dukungan versi kernel; deteksi opcode dan registrasi deskriptor ring diaktifkan secara best-effort dan kembali ke jalur generik jika tidak tersedia.
- Hybrid cross-core wake: `LinuxWake` memegang awake flag, `eventfd`, dan deskriptor ring target; jika target core tidak sedang sleep, tidak ada sistem call yang dipicu — antar worker core diprioritaskan melalui `IORING_OP_MSG_RING` zero-handle delivery, thread biasa fallback ke `eventfd`.
- Pembatalan asinkron dan rekapitulasi orphan: `OpFuture` memindahkan ownership buffer ke slot context dan membaris pembatalan asinkron saat state in-flight dibuang; buffer, blok pinjaman buffer ring, atau deskriptor penerima baru dilepaskan setelah kernel melakukan delay return.
- Satu kali submit-and-wait: polling wake-up dan submit tersimpan masuk ke kernel melalui `submit_and_wait(1, ...)` yang sama, sehingga ronde tunggu tidak lagi membebani satu panggilan sistem ekstra untuk submit.
- Reuse buffer sementara: open jalur pendek dan scatter-gather kecil berbagi `ScratchPool` di dalam driver; buffer jalur dan tabel `iovec` dipakai ulang antar ronde, dan direclaim dengan throttle sesuai batas retensi saat idle.
- Pencarian slot tunggal: event penyelesaian menggunakan satu panggilan `get_checked_mut` untuk memvalidasi generasi sekaligus mengambil slot; penyelesaian yang sudah dilepas atau kedaluwarsa langsung dibuang tanpa pencarian tabel berulang.
- Destruct sinkron: `LinuxFile` dan `LinuxSock` berbagi `Rc<OwnedFd>` single-thread; operasi in-flight masing-masing memegang klon; `Drop` melepaskan secara cancellation-safe di thread pemanggil via `file_drop` / `sock_drop` bawaan tanpa mengantrikan tugas.
- Reclaim idle bersyarat: `has_dirty_reclaim` hanya diset true saat halaman yang dapat direclaim muncul di slab, hook reclaim terdaftar, atau buffer tersimpan melebihi batas retensi; loop spin dengan demikian dapat memblokir tanpa batas tanpa berputar.
- Slicing fitur ortogonal: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` masing-masing di-gate secara independen saat kompilasi; target non-Linux tetap dapat dikompilasi normal, hanya mengekspor `LinuxError`.

## Fitur Gate

| Nama Fitur           | Mengaktifkan                          | Kemampuan Baru                                                                                                                  |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Fitur default kosong | Tidak ada                             | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                            |
| `net`                | Tidak ada                             | Tabel fixed file slot sparse, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                     |
| `tcp`                | `net`                                 | Implementasi `TcpDriver`, managed receive buffer ring (termasuk `ENOBUFS` replenishment) dan `SEND_ZC` zero-copy write fallback |
| `ktls`               | Tidak ada (perlu aktifkan `tcp` juga) | Pemasangan kunci `SOL_TLS` / `TCP_ULP` dan `AsKtlsFd`                                                                           |
| `udp`                | `net`                                 | Implementasi `UdpDriver`, batch I/O 64 paket, GSO/GRO segment aggregation dan non-blocking burst fast path                      |
| `uds`                | `net`                                 | Implementasi `UdsDriver`, `AF_UNIX` path dan abstract socket async connect I/O                                                  |
| `fs`                 | Tidak ada                             | `LinuxFile`, `FsDriver` read/write pada offset tetap, `O_DIRECT`, `fsync`/`fdatasync`, pre-aloasi dan manajemen direktori       |

Saat `fs` dan `tcp` diaktifkan bersamaan, `LinuxDriver` juga mengimplementasikan `SendFileDriver`, menggunakan pipe pool untuk melakukan transfer zero-copy dari file ke socket melalui `splice`.

## Struktur File

- `src/lib.rs`: organisasi modul, fitur gate, dan ekspor publik di akar crate.
- `src/error.rs`: `LinuxError` dan konversi ke `io::Error`.
- `src/topo.rs`: `LinuxTopo` parsing topologi (mengikuti kuota cgroup/cpuset) dan `LinuxClock`.
- `src/uring/abi.rs`: struktur kernel `io_uring`, konstanta, `op_code` dan wrapper system call.
- `src/uring/ring.rs`: pemetaan memori ring dan pengajuan kursor submission serta completion.
- `src/uring/mod.rs`: implementasi event loop `LinuxPlatform` dan `LinuxDriver`.
- `src/wake.rs`: implementasi `LinuxWake` dengan atomic awake flag, `eventfd`, dan message ring wake.
- `src/cancel.rs`: state machine pembatalan dan rekapitulasi `UringOp`, `OpFuture` serta primitive timeout.
- `src/net.rs`: fixed file slot sparse, `LinuxSock`, `UnboundSock`, `LinuxBufPool` dan `NetDriver`.
- `src/bufring.rs`: buffer ring terdaftar kernel `PbufRing` dan rekapitulasi slot.
- `src/tcp.rs`: `TcpDriver`, I/O vektor dan koneksi `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: managed receive, self-healing `ENOBUFS` pada buffer ring dan `SEND_ZC` zero-copy send.
- `src/ktls.rs`: struktur kunci `SOL_TLS` dan `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, encoding/decoding kontrol GSO/GRO dan fallback otomatis saat kernel tidak mendukung.
- `src/uds.rs`: `UdsDriver` dan rekapitulasi deskriptor penerimaan koneksi orphan.
- `src/fs.rs`: `LinuxFile` dan `FsDriver` dengan primitive asinkron lengkap untuk file, direktori, dan sinkronisasi.
- `src/splice.rs`: manajemen pipe pool dan `SendFileDriver`.
- `examples/wake_cancel.rs`: demonstrasi cross-thread wake, async no-op, dan pengembalian buffer saat timeout.

## Penggunaan dan Antarmuka

Contoh lengkap yang dapat dieksekusi di bawah sesuai dengan `examples/wake_cancel.rs`:

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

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

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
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

### Driver Dasar dan Cross-Core Wake

- `LinuxPlatform` mengimplementasikan `Platform`, melalui `new_driver` membuat `Rc<LinuxDriver>` yang terikat ke thread saat ini dan `LinuxWake` yang dapat dikirim lintas thread.
- `LinuxDriver` mengimplementasikan `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), dan menyediakan `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` serta metode observasi status (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` mengimplementasikan `RemoteWake`, `wake` untuk thread biasa, `wake_from_core` memprioritaskan message ring direct delivery saat thread pemanggil memegang driver.
- `op_code` mengekspos konstanta kode operasi `io_uring` yang digunakan oleh probe internal.

### Deteksi Topologi dan Jam

- `LinuxTopo` mengimplementasikan `Topology`, membaca CPU sistem, node NUMA, grup hyperthreading, dan batasan cpuset/cgroup serta menyediakan core affinity binding.
- `LinuxClock` mengimplementasikan `Clock`, `mono_now_ns` mengembalikan timestamp nanosecond monoton.
- `platform::IS_NATIVE` menunjukkan apakah build saat ini ditargetkan ke platform Linux.

### Socket Generik dan Tabel File Fixed

Perlu mengaktifkan fitur `net`.

- `UnboundSock` membungkus deskriptor socket mendasar yang belum terikat ke ring `io_uring` tertentu (mengimplementasikan `AsRawFd` dan `AsFd`, `domain` / `sock_type` untuk melihat protocol family dan tipe), dapat dipindahkan ke target core melalui `sock_adopt`.
- `LinuxSock` memuat indeks fixed file slot opsional (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), slot otomatis didaftarkan dan deskriptor ditutup saat ownership di-dropp.
- `LinuxBufPool` dan `LinuxManagedBuf` menyediakan buffer penerimaan yang dikelola berdasarkan page arena; mendukung registrasi kernel buffer ring (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` mengimplementasikan `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` bawaan), dan menyediakan antarmuka observasi dan polling tabel file tetap (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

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

- Setelah fitur `fs` diaktifkan, `LinuxFile` (`raw_fd` dan `AsRawFd`) diekspor; `LinuxDriver` mengimplementasikan `FsDriver`, menyediakan deteksi `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` dan `SyncMode::Barrier` melewati `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` bawaan, serta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Saat `fs` dan `tcp` diaktifkan bersamaan, `LinuxDriver` mengimplementasikan `SendFileDriver::send_file_raw`, meng-cache pipe berpasangan dalam core dan secara asinkron memindahkan rentang file ke socket streaming melalui `splice`.

### Cross-Build Non-Linux

Pada target non-Linux, driver, network, dan tipe file tidak diekspor; hanya `LinuxError` dan `From<LinuxError> for io::Error` yang dipertahankan, menjamin workspace upper dapat menyelesaikan kompilasi dan pemeriksaan lintas platform di lingkungan macOS, Windows, dll.
