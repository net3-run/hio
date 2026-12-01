# hio_ctrl_c

Antara muka terminal, gelung permainan atau program render biasanya tidak dapat `.await` di tengah-tengah bingkai; apabila proses menerima `Ctrl+C`, ia akan dibunuh terus di tengah output dan keadaan terminal tidak sempat dipulihkan.

`hio_ctrl_c` memasang pemerhati isyarat sekali gus untuk masa pelaksanaan [hio](https://crates.io/crates/hio), merekam `Ctrl+C` (serta `SIGTERM` Unix) ke dalam litar tanpa kunci yang boleh dikongsi merentasi teras; kod perniagaan hanya perlu melakukan pengemaskinian secara aktif selepas setiap bingkai tamat.

Penginterbengan isyarat hanya menangguhkan masa penghentian, bukan menelan permintaan keluar: selepas isyarat dikesan, pihak pemanggil yang menentukan sama ada memulihkan terminal, menyimpan kemajuan, atau terus keluar.

## Penggunaan

Kod contoh boleh dilihat di [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Perintah pelaksanaan: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Tunggu Ctrl+C dan laporkan keputusan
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

`watch()` mesti dilaksanakan di dalam masa pelaksanaan hio; pengembalian `false` bermakna tiada masa pelaksanaan pada masa ini, dan tingkah laku lalai sistem pengendalian tidak berubah.

### Pengemaskinian dalam gelung bingkai

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Lukis satu bingkai, kemudian semak sama ada isyarat interupsi diterima
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` hanya melakukan satu bacaan acquire, tanpa alokasi dan tanpa kunci, boleh dipanggil setiap bingkai pada laluan panas.

### Pemberitahuan merentasi teras

`flag()` mengembalikan `hio::signal::ShutdownFlag` lapisan bawah; kos kloning ialah satu kiraan rujukan, boleh diserahkan kepada teras pelaksanaan lain atau benang sekatan untuk pengemaskinian.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Serahkan flag kepada teras lain yang perlu mendeteksi penghentian
  while !flag.hit() {
    // ...
  }
}
```

### Jalankan pembersihan sekali sebelum keluar

`watch_with` memanggil fungsi penutup apabila isyarat diterima buat pertama kali; sesuai untuk memulihkan terminal, menulis ke cakera, atau mencetak statistik; isyarat berulang tidak akan mencetuskan semula.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Pulihkan terminal, simpan kemajuan
  }));
  // Gelung utama
}
```

Apabila perlu memantau Unix `SIGTERM` secara serentak, tukar kepada `watch_shutdown` atau `watch_shutdown_with`.

## Antaramuka

### CtrlC

Litar yang boleh diklon dan titik masuk pemerhati.

- `CtrlC::new()`: cipta litar dalam keadaan rehat, tidak memasang pengendali isyarat.
- `watch()`: pasang pemerhati `Ctrl+C` pada masa pelaksanaan hio semasa, kembalikan sama ada pemasangan berjaya.
- `watch_shutdown()`: secara tambahan memantau Unix `SIGTERM`; pada Windows hanya memantau `Ctrl+C`.
- `hit()`: sama ada litar telah ditetapkan oleh isyarat atau permintaan manual.
- `set()`: tetapkan secara manual, boleh digunakan untuk ujian, butang suai atau meneruskan sumber penghentian lain.
- `flag()`: klon `ShutdownFlag` lapisan bawah, untuk pengemaskinian oleh teras lain.

Setiap panggilan `watch` / `watch_shutdown` akan memasang tugas pemerhati yang bebas; tugas tersebut milik masa pelaksanaan semasa dan kekal sepanjang kitaran hayat masa pelaksanaan.

### watch_with dan watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Pasang pemerhati pada masa pelaksanaan semasa dan laksanakan `on_signal` sekali apabila isyarat diterima buat pertama kali. Fungsi penutup dijalankan dalam tugas isyarat, tidak boleh disekat; pembersihan tak segerak yang diperlukan harus membangkitkan tugas perniagaan melalui saluran.

Mengembalikan `false` bermakna tiada masa pelaksanaan hio pada masa ini, dan pemerhati tidak dipasang.

## Hubungan dengan hio::signal

Litar menggunakan semula `hio::signal::ShutdownFlag` secara langsung, tiada saluran atau kunci set kedua:

- `CtrlC` hanyalah pembungkusan nipis ke atas `ShutdownFlag`, bertanggungjawab mencari pemandu masa pelaksanaan semasa semasa `watch`.
- Backend isyarat, penghapusan penduaan dan kebangkitan merentasi teras disediakan oleh `hio::signal`; crate ini tidak mendaftarkan sebarang keadaan global.
- Menyokong Unix dan Windows; sasaran lain akan memaparkan ralat pada peringkat penyusunan.
