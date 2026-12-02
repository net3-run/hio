# hio_ctrl_c

Terminal UI, game loop, atau program render umumnya tidak bisa `.await` di tengah frame; saat proses menerima `Ctrl+C`, proses tersebut dibunuh langsung di tengah output sehingga status terminal tidak sempat dipulihkan.

`hio_ctrl_c` memasang listener sinyal sekali-pakai pada runtime [hio](https://crates.io/crates/hio), merekam `Ctrl+C` (serta `SIGTERM` di Unix) ke dalam latching flag tanpa kunci yang dapat dibagikan lintas core; kode bisnis cukup melakukan polling secara aktif setelah setiap frame selesai.

Menangkap sinyal hanya menunda waktu terminasi, bukan menelan permintaan keluar: setelah sinyal terdeteksi, pemanggil menentukan apakah memulihkan terminal, menyimpan progres, atau langsung keluar.

## Penggunaan

Lihat kode demo di [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Perintah jalankan: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Tunggu Ctrl+C dan laporkan hasil
//!
//! cargo run -p hio_ctrl_c --example watch

use std::time::Duration;

use hio::time::sleep;
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch(), "requires a running hio runtime");

  println!("Press Ctrl+C to exit");
  while !sig.hit() {
    sleep(Duration::from_millis(100)).await;
  }
  println!("Interrupted");
}
```

`watch()` harus dijalankan di dalam runtime hio; mengembalikan `false` berarti tidak ada runtime aktif, dan perilaku default sistem operasi tetap tidak berubah.

### Polling dalam loop frame

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Gambar satu frame, lalu periksa apakah interupsi diterima
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` hanya melakukan satu baca acquire, tanpa alokasi maupun kunci, sehingga dapat dipanggil setiap frame di jalur panas.

### Notifikasi lintas core

`flag()` mengembalikan `hio::signal::ShutdownFlag` dasar; biaya clone hanyalah increment penghitung referensi, sehingga dapat diserahkan ke core eksekusi lain atau thread pemblokir untuk polling.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Serahkan flag ke core lain yang perlu mendeteksi shutdown
  while !flag.hit() {
    // ...
  }
}
```

### Jalankan pembersihan sekali sebelum keluar

`watch_with` memanggil closure saat sinyal pertama diterima, cocok untuk memulihkan terminal, flush disk, atau mencetak statistik; sinyal berulang tidak akan memicu ulang.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Pulihkan terminal, simpan progres
  }));
  // Loop utama
}
```

Jika perlu memonitor Unix `SIGTERM` secara bersamaan, gunakan `watch_shutdown` atau `watch_shutdown_with`.

## Antarmuka

### CtrlC

Latching flag yang dapat di-clone dan titik masuk untuk monitoring sinyal.

- `CtrlC::new()`: membuat latching flag dalam keadaan idle, tanpa memasang handler sinyal.
- `watch()`: memasang monitor `Ctrl+C` di runtime hio saat ini, mengembalikan apakah pemasangan berhasil.
- `watch_shutdown()`: memonitor tambahan Unix `SIGTERM`; di Windows hanya memonitor `Ctrl+C`.
- `hit()`: apakah latching flag telah diset oleh sinyal atau permintaan manual.
- `set()`: menyet secara manual, dapat digunakan untuk pengujian, tombol kustom, atau meneruskan sumber keluar lainnya.
- `flag()`: meng-clone `ShutdownFlag` dasar untuk polling oleh core lain.

Setiap pemanggilan `watch` / `watch_shutdown` memasang tugas monitor independen yang terikat ke runtime saat ini dan tetap ada selama siklus hidup runtime.

### watch_with dan watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Memasang monitor di runtime saat ini dan menjalankan `on_signal` sekali saat sinyal pertama diterima. Closure berjalan di tugas sinyal dan tidak boleh memblokir; jika perlu pembersihan asinkron, gunakan channel untuk membangunkan tugas bisnis.

Mengembalikan `false` berarti tidak ada runtime hio saat ini, monitor tidak terpasang.

## Hubungan dengan hio::signal

Latching flag secara langsung menggunakan `hio::signal::ShutdownFlag`, tanpa channel atau kunci kedua:

- `CtrlC` hanyalah wrapper tipis di atas `ShutdownFlag`, yang bertugas menemukan driver runtime saat ini saat `watch` dipanggil.
- Backend sinyal, deduplikasi, dan wake lintas core disediakan oleh `hio::signal`; crate ini tidak mendaftarkan status global apa pun.
- Mendukung Unix dan Windows; target lainnya akan menghasilkan error saat kompilasi.
