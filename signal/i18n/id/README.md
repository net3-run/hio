[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Perpustakaan hio untuk pemantauan sinyal proses lintas platform, hot reload, dan graceful shutdown.

Sistem operasi berbeda di lapisan bawah menyediakan kontrak sinyal terpadu melalui `hio_trait::SignalDriver`. Di atasnya, `hio_signal` menyembunyikan perbedaan platform dan menyediakan aliran sinyal multipel persisten, satu kali tunggu asinkron, aliran kontrol layanan terpadu `Control`, flag reload dan shutdown lintas thread tanpa lock, serta callback listening dengan arsin senkron.

Pada lapisan kontrak, reload dan shutdown adalah dua set sinyal yang saling eksklusif: Unix menggunakan `SIGHUP` untuk reload, Windows menggunakan event penutupan konsol untuk shutdown. Daemon tidak akan salah mengidentifikasi penutupan jendela sebagai hot reload, maupun salah mengidentifikasi SIGHUP sebagai shutdown.

Memanggil `watch_with`, `ShutdownFlag::watch`, atau `ReloadFlag::watch` akan menyelesaikan registrasi handler sinyal sistem operasi secara sinkron sebelum mengembalikan. Jika sinyal tiba segera setelah pengembalian, backend akan mengantrekan ke antrean handle sehingga tidak akan hilang pada jendela sebelum penjadwalan pertama tugas asinkron.

## Poin Desain

- Nol kompilasi kondisional platform: paket tidak mengandung `#[cfg]`, ditulis secara terpadu menghadap `SignalDriver` dan `SignalSet`.
- Tunggu kontinyu tanpa kehilangan sinyal: `Signal` terus-menerus latching sinyal yang sudah disubscribe selama siklus hidupnya; event yang tiba di antara dua `recv` akan langsung dikembalikan pada tunggu berikutnya.
- Aliran kontrol terpadu: `Control` menerima sinyal reload dan shutdown bersamaan dalam satu `recv`, lalu diinterpretasikan berdasarkan kategori sinyal menjadi `ControlEvent`; jika satu sinyal bersamaan ada di kedua set, diperlakukan sebagai reload.
- Polling lintas thread tanpa lock: `ShutdownFlag` menggunakan status atomik satu byte untuk mencatat apakah shutdown dan `SignalKind` spesifiknya, `ReloadFlag` menggunakan generasi monoton menaik agar beberapa thread masing-masing memelihara kursor untuk memeriksa reload.
- Arsin senkron untuk mencegah race condition: pembukaan listening backend dilakukan sebelum derivasi tugas; jika thread saat ini tidak menjalankan eksekutor `hio_exec`, handle akan segera dilepaskan dan mengembalikan `SignalError::NoRuntime`.

## Tata Letak Berkas

| Berkas              | Isi                                                                                 |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Ringkasan tingkat paket dan ekspor simbol publik.                                   |
| `src/error.rs`      | Definisi error `SignalError` dan konversi ke `io::Error`.                           |
| `src/signal.rs`     | Aliran sinyal persisten `Signal`, satu kali tunggu asinkron, dan aliran kontrol terpadu `Control`. |
| `src/flag.rs`       | Flag shutdown `ShutdownFlag`, generasi reload `ReloadFlag`, penjaga tugas `SignalWatch`, dan callback listening. |
| `examples/watch.rs` | Demo menjalankan aliran kontrol terpadu, polling generasi reload, dan flag shutdown pada backend simulasi. |

## Penggunaan dan Antarmuka

```rust
//! Menjalankan aliran kontrol layanan terpadu pada backend simulasi deterministik: menggunakan satu handle [`Control`] untuk mendistribusikan event reload dan shutdown,
//! menggunakan [`ReloadFlag`] untuk melacak generasi reload lintas thread, dan [`ShutdownFlag`] untuk mencatat sinyal shutdown.

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// Batas atas timeout thread polling saat menunggu sinyal reload.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Kedua flag merupakan status atomik bersama; thread worker dapat mem-poll generasi reload dengan kursor independen, eksekutor tetap memegang
  // handle listening; baca generasi awal sebelum memulai thread untuk menghindari meleset dari reload pertama saat thread terlambat dimulai.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // Satu handle kontrol menangani dua jenis sinyal bersamaan: menerima reload berarti lanjut, menerima shutdown berarti keluar.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Registrasi sinyal diselesaikan secara sinkron sebelum await pertama; sinyal yang tiba segera setelah pengembalian akan diantrekan oleh backend dan tidak akan hilang.
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // Suntikkan sinyal satu per satu dan jalankan eksekutor di antara dua penyuntikan, memastikan setiap pengantaran diamati secara individual.
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

Demo berjalan pada backend simulasi deterministik, dengan output seperti `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` adalah generasi yang diamati oleh thread polling; menunggu lebih lama untuk melihat reload kedua, sehingga bisa menjadi `Some(1)` atau `Some(2)`.

## Antarmuka

### Aliran Sinyal Persisten

`Signal<D>` menyediakan `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv`, dan `close`.

- `open` memvalidasi secara ketat bahwa set tidak kosong dan seluruh sinyal didukung oleh backend saat ini, jika tidak masing-masing mengembalikan `SignalError::EmptySet` atau `SignalError::Unsupported`.
- `open_supported` mengambil irisan antara set permintaan dan kemampuan backend; jika irisan kosong mengembalikan `SignalError::Unsupported`; `shutdown` berkorespondensi dengan `SignalSet::TERM`, `shutdown_all` dengan `SignalSet::SHUTDOWN`, `reload` dengan `SignalSet::RELOAD`.

### Tunggu Asinkron Satu Kali

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all`, dan `reload` mengarsinkan handle selama satu kali `await` dan melepaskannya saat mengembalikan atau dibatalkan. `wait_any` memvalidasi set input secara ketat; fungsi praktis lainnya secara otomatis memfilter menjadi subset yang didukung oleh platform saat ini.

### Aliran Kontrol Layanan Terpadu

`Control<D>` menggabungkan satu set reload dan satu set shutdown ke dalam handle listening yang sama.

- `open` menggunakan kombinasi default: `SignalSet::SHUTDOWN` untuk shutdown, `SignalSet::RELOAD` untuk reload.
- `with_set` menerima dua set kustom; jika gabungan kosong mengembalikan `SignalError::EmptySet`, jika backend tidak mendukung satu pun mengembalikan `SignalError::Unsupported`.
- `set` mengembalikan set sinyal yang sebenarnya diarsinkan.
- `recv` menunggu event berikutnya dan mengembalikan `ControlEvent::Reload` atau `ControlEvent::Shutdown(SignalKind)`. Jika set memiliki irisan, sinyal tersebut diperlakukan sebagai `Reload`; oleh karena itu set kustom sebaiknya tetap tidak beririsan, jika tidak sinyal shutdown akan diturunkan menjadi reload.
- Satu handle hanya boleh memiliki satu `recv` yang sedang berlangsung pada satu waktu; kontrak driving mendaftarkan satu waker per handle.
- `close` melepaskan handle listening.

### Flag Shutdown dan Reload Lintas Thread

`ShutdownFlag` menyediakan `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, serta `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` yang mengikat eksekutor saat ini.

`ReloadFlag` adalah penghitung generasi monoton, menyediakan `new`, `epoch`, `trigger`, `changed`, `watch`, dan `watch_set`. `changed(&mut seen)` memperbarui kursor dan mengembalikan `true` saat generasi maju; beberapa thread masing-masing memegang kursor untuk secara independen mengamati reload yang sama, beberapa reload yang tiba di antara dua polling akan digabungkan menjadi satu observasi, tetapi nilai generasi tidak akan hilang.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with`, dan `watch_control_with` mengembalikan `SignalWatch`. `watch_control_with` meng-callback berdasarkan `ControlEvent`, setara dengan membuka `Control` secara sinkron lalu meneruskan event per event. Saat di-drop, `SignalWatch` memisahkan tugas dan menjaga listening tetap valid; juga dapat memanggil `cancel`, `abort`, atau `is_finished` untuk secara aktif membatalkan dan menanyakan status.

### Error

`SignalError` membedakan empat jenis status: `Io` meneruskan error sistem lapisan bawah secara transparan, `EmptySet` menunjukkan set sinyal kosong, `Unsupported` menunjukkan backend tidak mendukung sinyal yang diminta, `NoRuntime` menunjukkan thread saat ini tidak berada dalam konteks eksekusi `hio_exec`, dan mengimplementasikan `From<SignalError> for io::Error`.
