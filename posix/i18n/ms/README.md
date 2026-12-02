# hio_posix

Asas bersama POSIX runtime hio, mengandungi keupayaan Unix biasa yang dikongsi antara backend Linux dan macOS: percubaan semula panggilan sistem, alamat dan pilihan soket, soket domain Unix, panggilan sistem fail dan pemetaan isyarat. Pengesanan topologi khusus Linux, enjin isyarat, imbasan direktori berbatch, terbitan proses dan penyegeraan fail disediakan oleh [hio_linux_sys](https://docs.rs/hio_linux_sys); bahagian boleh alih bagi pemetaan memori berkongsi dan penkodan persekitaran subproses dikekalkan di sini; kolam fail penyekat dan kontrak fail sejagat disediakan oleh [hio_fsblock](https://docs.rs/hio_fsblock).

Kitaran siap bagi kedua-dua backend sistem berbeza, tetapi panggilan sistem lapisan bawah hampir seragam. Meletakkan kod ini di satu tempat, backend hanya mengekalkan mekanisme siap masing-masing, perbezaan penyesuaian teras diekspresikan secara berpusat melalui cawangan `cfg`.

## Ciri-ciri teras

- Pengodekan alamat soket sekali: `SockAddrBuf` menyokong kedua-dua alamat panjang tetap Linux dan prefix `sin_len` Darwin, dikongsi oleh bind, connect, accept dan pertanyaan nama.
- Menghapus tiga salinan soket domain Unix: `SockAddrUn`, `bind_fd`, `reclaim_stale` menangani laluan fail, ruang nama abstrak Linux dan pengesanan soket sisa secara bersepadu.
- Pemetaan isyarat bersepadu: penukaran antara nombor isyarat POSIX dan `SignalKind` hanya dikekalkan satu salinan. Penyelesai `sigaction` Linux, slot penanda penerangan dan daftar tahap proses dikendalikan oleh hio_linux_sys; `kqueue` macOS mengekalkan mekanisme pemasangan dan penghantaran miliknya sendiri.
- Memori berkongsi boleh alih: `PosixShm` mengkoordinasi pemetaan `MAP_SHARED`, pengesahan panjang objek sandaran, penyerapan dan pelepasan penanda aras; cara cipta masih disediakan oleh setiap backend.
- Asas subproses: `encode_env_pair` / `build_envp` melengkapkan penkodan persekitaran sebelum fork atau `posix_spawn`, `proc_kill` menghantar isyarat standard secara bersepadu.
- Daftar hook lemah: `AuxList` menggunakan `WeakHookList` daripada [hio_slab](https://docs.rs/hio_slab) untuk menyimpan hook pengurasan, setiap pusingan hook yang masih hidup dinaik taraf kepada `Rc` dan diserahkan kepada pihak pemanggil; callback dijalankan selepas pinjaman tamat, boleh diulang masuk ke dalam gelung; hook yang sudah mati dipotong bersama pengurasan yang sama.

## Gerbang ciri

| Nama ciri       | Dibuka bersama | Keupayaan baharu                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Ciri kosong lalai   | Tiada       | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | Tiada       | `SockAddrBuf`, `sock_name`, pilihan soket integer, konfigurasi tidak menyekat, pembantu pendengaran dan `sock_fionread` eksplisit |
| `tcp`        | `net`    | `iov_dst` dan `class_for_hint`                                              |
| `udp`        | `net`    | Pilihan terima kelas trafik paket data                                                     |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | Tiada       | Pembantu POSIX buka/sinkron/alokasi awal/saranan/kunci julat/pautan                                |
| `signal`     | Tiada       | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | Tiada       | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | Tiada       | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Sasaran bukan Unix tidak mengompil apa-apa modul, crate masih boleh dibina secara normal, memudahkan pemeriksaan potongan ruang kerja penuh.

## Susunan fail

- `src/lib.rs`: Susunan modul dan gerbang ciri.
- `src/err.rs`: Penangkapan ralat, percubaan semula gangguan isyarat dan pembinaan parameter tidak sah.
- `src/aux.rs`: Daftar hook siap bantuan `AuxList` (lapisan bawah ialah `hio_slab::WeakHookList`) dan pemungutan semula senarai penerangan.
- `src/guard.rs`: Pembantu penanda aras mentah `check_raw_fd` dan `set_cloexec`.
- `src/net.rs`: Alamat soket, pertanyaan nama, pilihan integer dan peringkat saiz hantar/terima.
- `src/uds.rs`: Alamat soket domain Unix, buka, ikatan dan pemungutan semula fail sisa.
- `src/fs.rs`: Pembantu panggilan sistem fail dan direktori POSIX.
- `src/signal.rs`: Pemetaan nombor isyarat POSIX dan jenis isyarat, dikongsi oleh setiap backend dan hio_linux_sys.
- `src/shm.rs`: Pemetaan `MAP_SHARED` dan penyerapan penanda aras memori berkongsi.
- `src/proc.rs`: Penkodan persekitaran subproses dan penghantaran isyarat.

## Penggunaan dan antaramuka

Contoh di bawah memerlukan ciri `net` dibuka:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Kodkan alamat IPv4 dan IPv6 sekali, bind, connect, accept dikongsi menggunakan buffer yang sama.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Percubaan semula apabila panggilan sistem diganggu isyarat, ralat lain dikembalikan seperti sedia ada.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Tolak penanda aras yang sudah ditutup, elak menyerahkan -1 kepada teras.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Alamat soket

`SockAddrBuf` memuatkan kedua-dua alamat panjang tetap Linux dan prefix `sin_len` Darwin, `from_addr`, `as_ptr`, `addr_len` dan `to_addr` merangkumi bind, connect, accept dan pertanyaan nama.

### Percubaan semula panggilan sistem

`retry_eintr` menjalankan semula penutup apabila `EINTR` dikembalikan, `retry_eintr_size` menangani panggilan sistem yang mengembalikan `isize`; ralat lain segera dikembalikan sebagai `IoError`, `interrupted` dan `would_block` digunakan untuk membezakan percubaan semula dan kesiapan.

### Pembantu penanda aras

`check_raw_fd` menolak penanda aras yang sudah ditutup sebelum diserahkan kepada teras, `set_cloexec` menanda penanda aras supaya dilepaskan apabila ditutup.

### Daftar hook lemah

`AuxList` menggunakan `Weak<dyn AuxDrain>` untuk mendaftar hook pengurasan, `register` menambah, `reclaim_idle` memotong item mati mengikut kapasiti, `has_idle_capacity` membolehkan gelung peristiwa menentukan sama ada pengurasan diperlukan.
