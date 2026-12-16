# hio

Fasad runtime asinkron dengan satu thread per inti. Aplikasi hanya bergantung pada satu crate ini, dan backend platform dipilih secara statis saat kompilasi: Linux menggunakan io_uring atau epoll, macOS menggunakan kqueue, Windows menggunakan IOCP, dan bare metal menggunakan ring penyelesaian yang disediakan papan.

Nama paket dan nama pustaka sama-sama `hio`. Simbol penghubung seperti grup penjadwalan, label jenis kanal, dan konversi kTLS ditandai `#[doc(hidden)]`; kontrak backend seperti `DriverCfg` dan `PollMode` kini diekspos melalui `hio::r#trait`, sedangkan permukaan publik mengacu pada modul-modul berikut.

Setiap layer diaktifkan sesuai kebutuhan: jaringan (TCP/UDP/UDS), file, DNS, TLS, klien HTTP, sinyal, timer, penjadwalan lintas-core, dan channel. Tidak ada work stealing global, dan tidak ada state yang dibagikan lintas-core; setiap core memiliki driver, buffer pool, dan antrean task miliknya sendiri, dan kolaborasi lintas-core hanya melalui pesan dan wake-up.

## Fitur Inti

- Ketergantungan tunggal: aplikasi hanya menulis `use hio::...`, backend dan paket domain dirakit secara statis oleh fitur, pemilihan platform tidak turun ke setiap panggilan.
- Eksklusif per-core: satu `Runtime` menggerakkan satu core, task tidak memerlukan `Send`, driver, buffer pool, dan antrean tidak melintasi thread.
- Alias platform statis: `PlatPlatform`, `PlatDriver`, dan `PlatTopo` terikat pada sistem target saat kompilasi, dan kode bisnis dimonomorfisasi berdasarkan alias tersebut; `PlatWake` adalah handle wake-up yang dikembalikan oleh `local_wake`.
- Tingkat perangkat keras: `RuntimeBuilder` menurunkan kedalaman ring, mode tunggu, dan batas pool blocking berdasarkan preset dan deteksi perangkat keras; `Runtime::profile` melaporkan nilai yang benar-benar berlaku.
- Entri dua mode: `Runtime::block_on` digerakkan secara manual, `#[hio::main]` dan `#[hio::test]` merakit entri single-core atau simetris multi-core pada waktu kompilasi.
- Fitur ortogonal: jaringan, file, DNS, TLS, HTTP, sinyal, channel, dan mesh lintas-core masing-masing di-gate; layer yang tidak diaktifkan tidak masuk ke dalam graf dependensi.
- Fasade bare-metal: di bawah `target_os = "none"`, dikompilasi dengan `#![no_std]` + `alloc`, mempertahankan tipe domain, dan menghilangkan `Runtime` yang khusus host.

## Penggunaan dan Antarmuka

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Bangun runtime single-core, loop peristiwa terikat ke thread saat ini.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Task tidak perlu Send, dapat menangkap state single-thread seperti Rc dan RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Runtime Single-Core

`Runtime::new` membangun dengan konfigurasi default; gunakan `RuntimeBuilder` saat perlu menentukan backend, tingkat, atau pengikatan CPU.

- `RuntimeBuilder::new`: default `Backend::Auto`, `ProfilePreset::Balanced`, tidak mengikat CPU.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue`, dan `Iocp`; jika loop yang tidak didukung platform saat ini ditentukan, `build` mengembalikan `Unsupported`.
- `preset` / `profile`: memilih tingkat, atau langsung memasang `HardwareProfile` yang sudah diturunkan.
- `pin_cpu` / `pin_li` / `numa_local`: mengikat ke satu core logis, sekelompok core, atau node NUMA terdekat.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: tick roda waktu dan geometri ring.
- `build`: membuat `Runtime`; polling atau registrasi yang ditolak oleh kernel akan jatuh kembali, dan `profile` melaporkan secara akurat.

`Runtime` menyediakan:

- `block_on`: menggerakkan satu future di thread saat ini, menginstal konteks driver aktif selama masuk.
- `spawn` / `spawn_in`: mengantrekan tugas `!Send` ke grup penjadwalan inti ini dan mengembalikan `JoinHandle` yang dapat di-await; grup penjadwalan dan parameter penyetelan kuota tersedia di `hio::rt::tuning`.
- `spawn_blocking`: menyerahkan closure blocking ke pool thread worker yang dimulai secara lazy di core ini.
- `set_group_share` / `group_share`: menyesuaikan pangsa adil grup penjadwalan.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: membaca driver, kemampuan, tingkat, dan handle wake-up di core ini.
- `current_driver` / `try_current_driver`: mengambil kembali driver core saat ini di dalam runtime.

### Sinyal dan Ctrl+C

`hio::signal` mengekspos aliran sinyal, penantian sekali pakai, pemuatan ulang dan palang penutup, serta titik masuk Ctrl+C yang terikat secara implisit ke runtime saat ini. `ShutdownFlag` mencatat Ctrl+C (`watch_ctrl_c_shutdown` juga mencakup `SIGTERM` Unix) ke dalam palang yang dapat dibagikan lintas inti; siklus frame yang tidak dapat ditunggu cukup melakukan polling `hit` di antara setiap frame.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Panggilan di luar runtime mengembalikan kesalahan, tidak lagi dilipat menjadi false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Pulihkan terminal, cetak ringkasan, lalu keluar.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: membuat palang, melakukan polling, membaca jenis sinyal, serta menyetel dan mereset secara manual.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: masing-masing memantau Ctrl+C dan sinyal penutupan pada runtime saat ini, mencatat pengiriman ke palang yang sudah ada dan mengembalikan `SignalWatch` backend; panggilan di luar runtime akan mengembalikan kesalahan.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: menjalankan callback sekali saat pengiriman pertama, sementara tugas tetap menjadi milik runtime saat ini.

Saat `SignalWatch` dibuang, hanya handle yang dilepaskan; tugas pemantauan tetap hidup bersama runtime. Jika perlu dibatalkan, panggil `abort`-nya.

### Buffer tetap

`hio::fs` mengekspos operasi baca/tulis buffer terdaftar yang telah diimplementasikan backend, sehingga pemanggil tidak perlu menyebutkan tipe `io_uring`:

- `fixed_buf`: apakah driver saat ini mendukung buffer terdaftar tetap; `epoll`, `kqueue`, dan IOCP mengembalikan `false`, sedangkan bare metal tidak menyediakan kumpulan fasad ini.
- `register_buf_li` / `unregister_buf_li`: mendaftarkan suatu wilayah memori yang berkesinambungan sebagai buffer tetap; selama terdaftar, wilayah memori ini tidak boleh dibebaskan atau direalokasi.

Setelah pendaftaran, `read_at` / `write_at` biasa akan otomatis beralih ke `READ_FIXED` / `WRITE_FIXED` ketika seluruh buffer berada dalam suatu slot terdaftar, sedangkan buffer yang berada di luar slot tetap menggunakan jalur biasa. Transfer tetap tetap membawa kepemilikan buffer, dan ketika future dibatalkan, driver menyimpan buffer tersebut hingga operasi selesai, sehingga tidak diperlukan antarmuka pointer mentah tambahan. Penyebab umum kegagalan pendaftaran adalah batas memori terkunci kernel; dalam hal ini `fixed_buf` tetap `true`, dan pemanggil harus menentukan apakah pendaftaran akan dilanjutkan berdasarkan nilai kembalian `register_buf_li`. `unregister_buf_li` bersifat `unsafe`: semua transfer tetap harus selesai sebelum pembatalan pendaftaran.

### Multi-Core dan Entri Makro

`run_each` membuat `Runtime` terikat untuk setiap core, menjalankan secara simetris pada closure yang sama, dan akhirnya mengumpulkan hasil sesuai urutan core.

```rust
use hio_trait::Placement;

// 4 core masing-masing mengembalikan indeksnya sendiri.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` dan `#[hio::test]` diekspor ulang oleh [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) di bawah fitur `macro`. Default `mode = "master"`; saat `mode = "each"`, setiap core menjalankan satu salinan dan mengembalikan nilai dari core 0.

```rust
use std::io;

// Rakit entri single-core pada saat kompilasi.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Server HTTP

Setelah mengaktifkan fitur `srv`, `hio::srv` mengikat `hio_srv` ke driver platform saat ini, serta menyediakan `Server::bind` dan `with_ctrl_c` yang secara implisit mengambil runtime saat ini:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Alamat pemantauan diikat pada inti runtime, dan palang Ctrl+C terpasang bersamanya.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: mengikat pada inti runtime saat ini, inti jaringan eksplisit, atau soket yang sudah dipantau.
- `with_ctrl_c`: memasang pemantauan Ctrl+C / `SIGTERM` yang hanya diaktifkan sekali oleh `serve`, setara dengan meneruskan `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: mengembalikan `hio_srv::Server` dengan parameter driver yang eksplisit.
- `with_tls` dan `serve_h3` masing-masing diperkenalkan oleh fitur `srv-tls` dan `srv-h3`.

### Tingkat Perangkat Keras

`ProfilePreset` memiliki `Balanced`, `Latency`, `Throughput`, dan `LowMemory`. `Runtime::profile` mengembalikan kedalaman ring, `poll_mode`, `napi`, `page_byte`, dll. yang benar-benar diterima oleh driver; permintaan yang ditolak oleh kernel muncul sebagai nilai fallback, tidak menulis nilai permintaan sebagai fakta.

### Ekspor Ulang Modul

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc`, dan `hio::tty` mengexposikan tipe crate yang sesuai berdasarkan fitur. `hio::rt` menyediakan `Runtime`, `CoreCtx`, `run_each`, dan alias platform statis (termasuk `PlatWake`); submodul `tuning`-nya mengexposikan penyetelan grup penjadwalan, preempti, dan status inti; `hio::r#trait` menyediakan kontrak backend seperti `DriverCfg`, `PollMode`, dan `SetupTier`. `hio::time` menyediakan `sleep`, `timeout`, `interval`, `TimerSlot`, dan pembacaan jam dinding; `hio::slab` menambahkan ekspor ulang rantai intrusif, `WakerSlot`, `WeakHookList`, dan antrean tunda; `hio::buf` menambahkan ekspor ulang `ManagedBuf` dan primitif salin berbasis pool; `hio::sync` memuat saluran broadcast `watch`; `hio::topo` menyediakan deteksi topologi, daftar inti yang tersedia, dan pengikatan inti. `hio::tcp` juga menyediakan `listen`, `listen_reused`, `connect`, dan `connect_host`; `hio::idle` menyediakan `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with`, dan `idle_set_on` di bawah fitur `idle`; `hio::dns` mengimpor ulang `connect_happy` dan `connect_happy_with` di bawah fitur `tcp`; `hio::tls` mengimpor ulang `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf`, dan `ktls_compiled`; `hio::cert` mengagregasi dan mengimpor ulang `hio_cert` serta `hio_cert_trait` di bawah fitur `cert`; `hio::signal` juga menyediakan `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload`, dan `watch_ctrl_c*`. Pencari konteks thread dan hook pasca-aktifkan secara seragam diambil dari akar crate: `current_driver`, `current_net_core`, `current_resolver` (dan bentuk `try_`-nya), serta `register_wake_hook` / `unregister_wake_hook`.

## Gate Fitur

| Fitur      | Mengaktifkan ikut               | Kemampuan baru                                       |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Default       | `macro`, `epoll`, `uring`       | `Runtime`, alias platform, titik masuk makro, dan event loop default            |
| `macro`    | Tidak ada                          | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                          | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Tidak ada                              | Primitif sinkronisasi single-core `hio::sync`                             |
| `mesh`     | Tidak ada                              | Penjadwalan lintas-core `hio::mesh`                                 |
| `chan`     | `hio_chan/rt`                   | Kanal blocking dan asinkron `hio::chan`                           |
| `net`      | Backend `net`                      | Fondasi socket `hio::net`                                |
| `tcp`      | `net`                           | Aliran dan listener TCP `hio::tcp`                              |
| `idle`    | `tcp`, `hio_tcp/idle`           | Pemantauan batch TCP idle berdensitas tinggi dari `hio::idle` (tanpa overhead jalur panas normal) |
| `udp`      | `net`                           | Datagram dan kirim/terima massal `hio::udp`                          |
| `uds`      | `net`                           | Socket domain Unix `hio::uds`                             |
| `dns`      | `net`, `udp`, `sync`            | Resolver `hio::dns`                                    |
| `fs`       | Backend `fs`                       | File asinkron `hio::fs`                                   |
| `tls`      | `hio_tls`, `hio_req?/tls`       | Aliran TLS user-space dari `hio::tls`                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | Kache sertifikat dinamis single-core dan kontrak pemuatan `hio::cert`               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Unloading TLS kernel opsional setelah handshake                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | Klien HTTP `hio::req`                               |
| `req-json` | `req`                           | Body permintaan JSON                                  |
| `srv`      | `hio_srv`, `tcp`, `signal` | Server HTTP `hio::srv`                              |
| `srv-mw`   | `srv`                          | Middleware HTTP umum `hio::srv`                          |
| `srv-tls`  | `srv`, `tls`                   | Handshake TLS sisi server                                      |
| `srv-h2`   | `srv`                           | Sisi server HTTP/2                                        |
| `srv-h3`   | `srv-tls`, `udp`                | Sisi server HTTP/3                                        |
| `srv-cert` | `srv-tls`, `cert`              | Server TLS yang menyelesaikan sertifikat secara dinamis berdasarkan SNI                      |
| `signal`   | `hio_signal`, backend `signal`     | `hio::signal` aliran sinyal                                 |
| `shm`      | `hio_queue`                     | Memori bersama `hio::shm`                                  |
| `watch`    | Backend `watch`                    | Pengawasan direktori dan mount `hio::watch`                          |
| `proc`     | Backend `proc`                     | Proses anak `hio::proc`                                   |
| `tty`      | Backend `tty`                      | Info terminal `hio::tty`                                  |
| `ext`      | `hio_fs`                       | Fungsi praktis ekstensi sistem berkas `hio_fs::ext`                    |
| `bare`     | `hio_bare`                      | Backend bare-metal                                             |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Termasuk `srv-h2`/`srv-h3`/`srv-cert`, tidak termasuk `mock` dan `bare` |

Di `target_os = "none"`, slice `bare`、`net`、`fs`、`watch`、`proc`、`tty` dan `shm` dapat dikompilasi; `Runtime` khusus host, serta `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` dan lainnya di lapisan host tidak tersedia, sehingga setelah diaktifkan tidak dapat dikompilasi (`unresolved import` atau `std` tidak ada).
