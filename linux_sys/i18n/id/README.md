# hio_linux_sys

Landasan primitif sistem khusus Linux untuk runtime hio, digunakan bersama oleh backend berbasis penyelesaian `io_uring` dan backend berbasis kesiapan `epoll`: deteksi topologi, jam monoton, kernel TLS, pemindaian massal direktori, turunan proses, memori bersama anonim, mesin sinyal, serta pemantauan file dan proses berbasis `inotify` dan `pidfd`.

Mekanisme penyelesaian kedua backend Linux berbeda, tetapi sistem panggilan di baliknya hampir identik. Primitif-primitif ini dikonsentrasikan di satu tempat; backend hanya mempertahankan loop event dan pengikatan kontrak, sedangkan perbedaan kernel diekspresikan melalui `cfg` dan gating fitur.

## Fitur Inti

- Topologi dibaca sekali: `probe_cpu_li` hanya membaca maska afinitas yang dilaporkan kernel dan atribut sysfs; pembatasan cpuset container dan `taskset` berlaku secara alami; inti besar/kecil, node NUMA, dan kelompok SMT di-parse bersama; `LinuxTopo` dan `LinuxClock` secara langsung mengimplementasikan `Topology` dan `Clock`.
- Pinning CPU dan jam dipisahkan: `pin_current` mengatur maska afinitas dan strategi memori, `confine_current` membatasi thread pada sekelompok CPU sambil mempertahankan kelenturan penjadwalan, `pin_verify` memverifikasi apakah thread saat ini hanya terikat pada CPU target, `mono_now_ns` membaca nanodetik `CLOCK_MONOTONIC`.
- Kernel TLS memetakan ABI kernel secara langsung: `TlsCryptoInfo` dan tiga struktur kunci rekaman diatur per byte sesuai `linux/tls.h`; ukuran, penyelarasan, dan offset diverifikasi oleh assert waktu kompilasi; byte kunci di-nolkan dengan tulis volatile saat destruksi. `probe_kernel_tls` meng-cache hasil deteksi sekali dalam proses; setelah pemasangan kunci berhasil, `TLS_TX_ZEROCOPY_RO` (5.19+) dan `TLS_RX_EXPECT_NO_PAD` (6.0+) diaktifkan secara best-effort; penolakan kernel lama tidak memengaruhi pemasangan.
- Mesin sinyal tingkat proses: handler `sigaction` hanya meng-increment penghitung generasi tanpa kunci dan menulis ke deskriptor wake yang telah didaftarkan; `LinuxSignalState` melatching pengiriman ke bit pending berdasarkan generasi; pemasangan `0 -> 1` dan pengembalian `1 -> 0` berbagi satu disposisi proses.
- Pemindaian direktori satu lewat: `read_dir_bulk` mem-`getdents64` secara loop pada satu deskriptor direktori; setiap entri dilengkapi metadata dengan `statx` pada deskriptor yang sama; kernel lama fallback ke `fstatat`; `volume_info` menentukan ruang dan case-folding melalui `statfs` dan `FS_IOC_GETFLAGS`.
- Turunan proses tanpa race: pencarian path, penggabungan lingkungan, encoding parameter, validasi deskriptor warisan, dan pengkabelan stream standar selesai sebelum `fork`; anak hanya menggunakan panggilan sistem aman-sinyal asinkron; kegagalan `execve` dikirim balik melalui pipe error close-on-exec dan anak dipanen.
- Memori bersama anonim tersegel: `shm_create` mengalokasikan dengan `memfd_create` dan menyegel dengan `F_SEAL_SHRINK`, menghindari konflik penamaan `/dev/shm` dan residu crash; `shm_from_raw` mendeteksi validitas deskriptor sebelum mengambil alih kepemilikan.
- Pemantauan satu deskriptor: `LinuxDirWatch` hanya memegang satu deskriptor `inotify` non-blok dan satu identifikasi watch kernel; nama event di-parse berdasarkan byte mentah; `open_pidfd` dan `reap_pidfd` menunggu pengakhiran anak melalui `pidfd`, kernel lama fallback ke `waitpid`.

## Gating Fitur

| Nama Fitur    | Mengaktifkan Bersama         | Kemampuan Baru                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Fitur default kosong | Tidak ada              | `LinuxSysError`, modul `topo` (topologi, pinning CPU, jam monoton)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Tidak ada               | Fitur kosong; konstanta `SOL_TLS`, `TCP_ULP`, `TLS_*`, struktur kunci rekaman, dan `install_ktls_key` selalu dikompilasi di Linux |
| `proc`    | Tidak ada               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Tidak ada               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` dan re-eksport `POSIX_SUPPORTED`                                |
| `watch`   | Tidak ada               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Target non-Linux hanya mengompilasi modul error dan `LinuxSysError`; seluruh modul lainnya dikecualikan oleh `cfg`, crate tetap dapat dibangun dengan normal, memudahkan pemeriksaan slice seluruh workspace.

## Tata Letak File

- `src/lib.rs`: organisasi modul dan gating fitur.
- `src/error.rs`: `LinuxSysError` dan konversi ke `IoError`.
- `src/topo.rs`: maska afinitas, parse inti besar/kecil sysfs dan NUMA, pinning CPU, `parse_cpu_list`, CPU saat ini, `LinuxTopo`, `LinuxClock`, dan `mono_now_ns`.
- `src/eventfd.rs`: pembuatan dan drain penghitung wake yang digunakan bersama oleh kedua backend Linux.
- `src/volume.rs`: deteksi geometri blok volume dan case-folding, digunakan bersama oleh pemindaian direktori massal dan snapshot mount.
- `src/ktls.rs`: konstanta kernel TLS, struktur kunci rekaman, `probe_kernel_tls`, dan `install_ktls_key` (selalu dikompilasi di Linux, fitur `ktls` tetap kosong untuk menjaga orogonalitas graf dependensi).
- `src/signal.rs`: handler `sigaction`, slot deskriptor wake, registrasi tingkat proses, dan pegangan sinyal (fitur `signal`).
- `src/fs_bulk.rs`: pemindaian massal `getdents64` dan metadata `statx` (fitur `fs`).
- `src/proc.rs`: turunan `fork`/`execve` tanpa race, whitelist deskriptor, dan pengiriman sinyal (fitur `proc`).
- `src/shm.rs`: alokasi, impor, dan pemetaan memori bersama tersegel `memfd` (fitur `shm`).
- `src/watch.rs`: pemantauan direktori `inotify`, penantian keluar proses `pidfd`, dan mask polling deskriptor mentah (fitur `watch`); `drive_dir_watch`, `wait_proc_exit`, dan `wait_raw_fd` menyatukan perbedaan alur penantian yang tersisa di antara dua backend Linux.
- `src/mount.rs`: snapshot `/proc/self/mountinfo`, diff terurut, dan pemantauan mount (fitur `watch`).

## Penggunaan dan Antarmuka

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Hanya mengembalikan core logis yang diizinkan oleh maska afinitas kernel; pembatasan cpuset container dan taskset berlaku secara alami.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Mengikat thread saat ini, lalu memverifikasi dengan baca balik.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Jam nanodetik monoton, asal waktu sembarang, hanya dapat dibandingkan dengan bacaan dari jam yang sama.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologi dan Jam

`probe_cpu_li` mengembalikan core logis yang diizinkan; `LinuxTopo` dan `LinuxClock` masing-masing mengimplementasikan `Topology` dan `Clock`. `pin_current` mengikat thread, `confine_current` membatasi thread pada sekelompok core sambil mempertahankan kelenturan penjadwalan, `pin_verify` memverifikasi dengan baca balik.

### Kernel TLS

`TlsCryptoInfo` dan kunci rekaman kirim/terima diatur sesuai tata letak `linux/tls.h`; `probe_kernel_tls` meng-cache hasil deteksi sekali, `install_ktls_key` memasang kunci pada socket.

### Pemantauan Direktori dan Proses

`LinuxDirWatch::open` membuat pemantauan `inotify`, `drain_event_li` mengurai event berdasarkan byte mentah; `open_pidfd` dan `reap_pidfd` menunggu pengakhiran anak, kernel lama fallback ke `waitpid`.

### Memori Bersama

`shm_create` mengalokasikan dengan `memfd_create` dan menyegel dengan `F_SEAL_SHRINK`; `shm_from_raw` memvalidasi deskriptor sebelum mengambil alih.
