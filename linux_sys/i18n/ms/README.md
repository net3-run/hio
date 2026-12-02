# hio_linux_sys

Asas primitif sistem khusus Linux bagi runtime hio, dikongsi bersama antara backend lengkap `io_uring` dan backend siap `epoll`: pengesanan topologi, jam monoton, TLS kernel, imbasan bersekala direktori, penjadian proses, memori berkongsi anonim, enjin isyarat, serta pemantauan fail dan proses berasaskan `inotify` dan `pidfd`.

Mekanisme penamatan kedua-dua backend Linux berbeza, tetapi panggilan sistem terasnya hampir serupa. Primitif ini dipusatkan di satu tempat; backend hanya mengekalkan gelung peristiwa dan pengikatan kontrak, perbezaan kernel diekspresikan melalui `cfg` dan pintu ciri.

## Ciri utama

- Topologi dibaca sekali sahaja: `probe_cpu_li` hanya membaca topeng afiniti dan atribut sysfs yang dilaporkan oleh kernel; had cpuset kontena dan `taskset` terpakai secara semula jadi; teras besar/kecil, nod NUMA dan kumpulan teras SMT dianalisis sekali, `LinuxTopo` dan `LinuxClock` melaksanakan `Topology` dan `Clock` secara langsung.
- Pengikatan teras dan jam dipisahkan: `pin_current` menetapkan topeng afiniti dan dasar memori, `confine_current` mengekalkan thread pada sekumpulan CPU dengan kelenturan penjadwalan, `pin_verify` mengesahkan semula sama ada thread semasa hanya terikat pada CPU sasaran, `mono_now_ns` membaca `CLOCK_MONOTONIC` dalam nanosaat.
- TLS kernel dipetakan terus ke ABI kernel: `TlsCryptoInfo` dan tiga struktur kunci rekod disusun mengikut `linux/tls.h` byte demi byte; saiz, penjajaran dan pepenjara disahkan oleh pendakwaan masa kompilasi; byte kunci dikosongkan dengan penulisan volatile semasa pemusnahan. `probe_kernel_tls` menyimpan hasil pengesanan sekali dalam cache proses; selepas kunci dipasang dengan berjaya, cuba mengaktifkan `TLS_TX_ZEROCOPY_RO` (5.19+) dan `TLS_RX_EXPECT_NO_PAD` (6.0+), penolakan kernel lama tidak menjejaskan pemasangan.
- Enjin isyarat aras proses: pemproses `sigaction` hanya meningkatkan pengiraan generasi tanpa kunci dan menulis ke penerangan penghidupan berdaftar; `LinuxSignalState` mengunci penghantaran ke bit belum diproses mengikut generasi, pemasangan `0 -> 1` dan pemuliharaan `1 -> 0` berkongsi satu pemprosesan proses.
- Imbasan direktori satu pusingan: `read_dir_bulk` menggelung `getdents64` pada satu penerangan direktori, setiap entri disempurnakan metadatanya dengan `statx` pada penerangan yang sama; kernel lama kembali ke `fstatat`; `volume_info` menentukan ruang dan pelipatan huruf besar/kecil melalui `statfs` dan `FS_IOC_GETFLAGS`.
- Penjadian proses tanpa persaingan: carian laluan, penggabungan persekitaran, pengkodan parameter, pengesahan penerangan diwarisi dan perwayaran aliran piawai disiapkan sebelum `fork`; proses anak hanya menggunakan panggilan sistem selamat isyarat asynchronous, kegagalan `execve` dihantar balik melalui paip ralat close-on-exec dan proses anak ditunaikan.
- Memori berkongsi anonim disegel: `shm_create` menggunakan `memfd_create` untuk peruntukan dan disegel dengan `F_SEAL_SHRINK`, mengelakkan pertembungan nama `/dev/shm` dan sisa kejatuhan; `shm_from_raw` mengesan keabsahan penerangan sebelum mengambil alih pemilikan.
- Pemantauan penerangan tunggal: `LinuxDirWatch` hanya memegang satu penerangan `inotify` tidak bloquean dan satu pengenal watch kernel; nama peristiwa dianalisis mengikut byte mentah; `open_pidfd` dan `reap_pidfd` menunggu proses anak tamat dengan `pidfd`, kernel lama kembali ke `waitpid`.

## Pintu ciri

| Nama ciri    | Ciri disertakan         | Keupayaan tambahan                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Ciri kosong lalai | Tiada              | `LinuxSysError`, modul `topo` (topologi, pengikatan teras, jam monoton)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Tiada               | Ciri kosong; pemalar `SOL_TLS`, `TCP_ULP`, `TLS_*`, struktur kunci rekod dan `install_ktls_key` sentiasa dikompilasi pada Linux |
| `proc`    | Tiada               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Tiada               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` dan eksport semula `POSIX_SUPPORTED`                                |
| `watch`   | Tiada               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Sasaran bukan Linux hanya mengompilasi modul ralat dan `LinuxSysError`, semua modul lain dikecualikan melalui `cfg`, crate masih boleh dibina dengan baik, memudahkan pemeriksaan potongan seluruh ruang kerja.

## Susun atur fail

- `src/lib.rs`: Susunan modul dan pintu ciri.
- `src/error.rs`: `LinuxSysError` dan penukaran kepada `IoError`.
- `src/topo.rs`: Topeng afiniti, analisis sysfs teras besar/kecil dan NUMA, pengikatan teras, `parse_cpu_list`, CPU semasa, `LinuxTopo`, `LinuxClock` dan `mono_now_ns`.
- `src/eventfd.rs`: Ciptaan dan pengosongan pengira penghidupan yang dikongsi oleh kedua-dua backend Linux.
- `src/volume.rs`: Pengesanan geometri blok volume dan pelipatan huruf besar/kecil, dikongsi oleh imbasan direktori bersekala dan captor mount.
- `src/ktls.rs`: Pemalar TLS kernel, struktur kunci rekod, `probe_kernel_tls` dan `install_ktls_key` (sentiasa dikompilasi pada Linux, ciri `ktls` kekal kosong untuk mengekalkan keortogonalan graf ketergantungan).
- `src/signal.rs`: Pemproses `sigaction`, slot penerangan penghidupan, daftar aras proses dan pemegang isyarat (ciri `signal`).
- `src/fs_bulk.rs`: Imbasan bersekala `getdents64` dan metadata `statx` (ciri `fs`).
- `src/proc.rs`: Penjadian `fork`/`execve` tanpa persaingan, senarai putih penerangan dan penghantaran isyarat (ciri `proc`).
- `src/shm.rs`: Peruntukan, import dan pemetaan memori berkongsi disegel `memfd` (ciri `shm`).
- `src/watch.rs`: pemantauan direktori `inotify`, menunggu proses keluar `pidfd` dan topeng tinjauan deskriptor mentah (ciri `watch`); `drive_dir_watch`, `wait_proc_exit` dan `wait_raw_fd` menghimpunkan satu-satunya perbezaan aliran menunggu yang masih tinggal antara dua backend Linux.
- `src/mount.rs`: Captor `/proc/self/mountinfo`, beza tersusun dan pemantauan mount (ciri `watch`).

## Penggunaan dan antaramuka

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Hanya mengembalikan teras logik yang dibenarkan oleh topeng afiniti kernel; had cpuset kontena dan taskset terpakai secara semula jadi.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Ikatkan thread semasa, dan semak semula dengan pembacaan balik.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Jam nanosaat monoton, asalnya mana-mana, hanya boleh dibandingkan dengan bacaan dari jam yang sama.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologi dan jam

`probe_cpu_li` mengembalikan teras logik yang dibenarkan; `LinuxTopo` dan `LinuxClock` masing-masing melaksanakan `Topology` dan `Clock`. `pin_current` mengikat thread, `confine_current` mengekalkan thread pada sekumpulan teras dengan kelenturan penjadwalan, `pin_verify` semak semula dengan pembacaan balik.

### TLS kernel

`TlsCryptoInfo` dan kunci rekod hantar/terima disusun mengikut `linux/tls.h`, `probe_kernel_tls` menyimpan satu hasil pengesanan dalam cache, `install_ktls_key` memasang kunci pada socket.

### Pemantauan direktori dan proses

`LinuxDirWatch::open` mencipta pemantauan `inotify`, `drain_event_li` menganalisis peristiwa mengikut byte mentah; `open_pidfd` dan `reap_pidfd` menunggu proses anak tamat, kernel lama kembali ke `waitpid`.

### Memori berkongsi

`shm_create` menggunakan `memfd_create` untuk peruntukan dan disegel dengan `F_SEAL_SHRINK`, `shm_from_raw` mengesahkan keabsahan penerangan sebelum mengambil alih.
