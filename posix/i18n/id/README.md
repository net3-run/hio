# hio_posix

Dasar POSIX bersama runtime hio, mengakomodasi kemampuan Unix biasa yang dibagikan oleh backend Linux dan macOS: retry sistem panggilan, alamat dan opsi socket, socket domain Unix, panggilan sistem file, serta pemetaan sinyal. Deteksi topologi, mesin sinyal, pemindaian direktori massal, derivation proses, dan pemantauan file yang eksklusif Linux disediakan oleh [hio_linux_sys](https://docs.rs/hio_linux_sys), bagian portabel dari pemetaan memori bersama dan encoding lingkungan subproses tetap di sini; pool file memblokir dan kontrak file umum disediakan oleh [hio_fsblock](https://docs.rs/hio_fsblock).

Loop kesiapan dari kedua backend sistem berbeda, tetapi sistem panggilan tingkat dasarnya hampir identik. Memusatkan kode ini di satu tempat, backend hanya mempertahankan mekanisme penyelesaian masing-masing, dan perbedaan adaptasi kernel diekspresikan secara terpusat melalui cabang `cfg`.

## Ciri Utama

- Pengekodan alamat socket sekali: `SockAddrBuf` mendukung baik alamat berpanjang tetap Linux maupun prefiks `sin_len` Darwin, bersama digunakan untuk bind, connect, accept, dan kueri nama.
- Mengeliminasi tiga salinan socket domain Unix: `SockAddrUn`, `bind_fd`, `reclaim_stale` menangani secara terpadu path file, namespace abstrak Linux, dan deteksi socket yang tertinggal.
- Pemetaan sinyal terpadu: konversi antara nomor sinyal POSIX dan `SignalKind` hanya dipertahankan satu salinan. Penanganan `sigaction` Linux, slot deskriptor wake-up, dan registri tingkat proses ditanggung oleh hio_linux_sys; `kqueue` macOS mempertahankan mekanisme instalasi dan transmisi miliknya sendiri.
- Memori bersama portabel: `PosixShm` secara terpadu menangani pemetaan `MAP_SHARED`, validasi panjang objek cadangan, penggabungan dan pelepasan deskriptor, sementara cara pembuatan tetap disediakan oleh masing-masing backend.
- Dasar subproses: `encode_env_pair` / `build_envp` menyelesaikan encoding lingkungan sebelum fork atau `posix_spawn`, `proc_kill` mengirimkan sinyal standar secara terpadu.
- Registri hook lemah: `AuxList` menggunakan `WeakHookList` dari [hio_slab](https://docs.rs/hio_slab) untuk menyimpan hook drain, setiap siklus mempromosikan hook yang masih hidup menjadi `Rc` dan menyerahkannya ke pemanggil; callback dijalankan setelah pinjam selesai, dapat masuk ulang ke loop, dan hook yang sudah mati dipangkas pada drain yang sama.

## Gerbang Fitur

| Nama fitur       | Aktifkan terkait | Kemampuan baru                                                         |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Fitur default kosong | Tidak ada | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`    |
| `net`        | Tidak ada | `SockAddrBuf`, `sock_name`, opsi socket integer, konfigurasi non-blok, helper listen, dan `sock_fionread` eksplisit |
| `tcp`        | `net`    | `iov_dst` dan `class_for_hint`                                           |
| `udp`        | `net`    | Opsi terima kategori lalu lintas datagram                               |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                  |
| `fs`         | Tidak ada | Helper POSIX buka/sinkronisasi/pra-aloasi/advise/kunci rentang/link   |
| `signal`     | Tidak ada | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                        |
| `shm`        | Tidak ada | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`        |
| `proc`       | Tidak ada | `encode_env_pair`, `build_envp`, `proc_kill`                           |

Target non-Unix tidak mengompilasi modul apa pun, crate tetap dapat dibangun secara normal, memudahkan pemeriksaan slice seluruh workspace.

## Tata Letak File

- `src/lib.rs`: Organisasi modul dan gerbang fitur.
- `src/err.rs`: Penangkapan error, retry interupsi sinyal, dan konstruksi argumen tidak valid.
- `src/aux.rs`: Registri hook penyelesaian bantu `AuxList` (berdasar `hio_slab::WeakHookList`) dan pemulihan daftar wake-up.
- `src/guard.rs`: Helper deskriptor mentah `check_raw_fd` dan `set_cloexec`.
- `src/net.rs`: Alamat socket, kueri nama, opsi integer, dan penjenisan ukuran kirim-terima.
- `src/uds.rs`: Alamat socket domain Unix, buka, bind, dan pemulihan file yang tertinggal.
- `src/fs.rs`: Helper sistem panggilan file dan direktori POSIX.
- `src/signal.rs`: Pemetaan nomor sinyal POSIX dan jenis sinyal, bersama digunakan oleh semua backend dan hio_linux_sys.
- `src/shm.rs`: Pemetaan `MAP_SHARED` dan penggabungan deskriptor memori bersama.
- `src/proc.rs`: Encoding lingkungan subproses dan pengiriman sinyal.

## Penggunaan dan Antarmuka

Contoh berikut memerlukan fitur `net` diaktifkan:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Enkoding alamat IPv4 dan IPv6 sekali, bind, connect, accept bersama menggunakan buffer yang sama.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Retry saat sistem panggilan terputus oleh sinyal, error lainnya dikembalikan apa adanya.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Menolak deskriptor yang sudah ditutup, menghindari menyerahkan -1 ke kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Alamat Socket

`SockAddrBuf` menampung baik alamat berpanjang tetap Linux maupun prefiks `sin_len` Darwin, `from_addr`, `as_ptr`, `addr_len`, dan `to_addr` mencakup bind, connect, accept, dan kueri nama.

### Retry Sistem Panggilan

`retry_eintr` menjalankan ulang closure saat mengembalikan `EINTR`, `retry_eintr_size` menangani sistem panggilan yang mengembalikan `isize`; error lainnya langsung dikembalikan sebagai `IoError`, `interrupted` dan `would_block` digunakan untuk membedakan retry dengan siap.

### Helper Deskriptor

`check_raw_fd` menolak deskriptor yang sudah ditutup sebelum diserahkan ke kernel, `set_cloexec` menandai deskriptor agar dibuang saat ditutup.

### Registri Hook Lemah

`AuxList` menggunakan `Weak<dyn AuxDrain>` untuk mendaftarkan hook drain, `register` untuk menambahkan, `reclaim_idle` memangkas item mati berdasarkan kapasitas, `has_idle_capacity` untuk event loop menilai apakah perlu drain.
