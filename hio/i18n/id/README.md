# hio

Fasade runtime asinkron per thread per core. Aplikasi hanya bergantung pada satu crate ini; backend platform ditentukan secara statis pada saat kompilasi: Linux menggunakan io_uring atau epoll, macOS menggunakan kqueue, Windows menggunakan IOCP, bare-metal menggunakan completion ring yang disediakan oleh papan.

Setiap layer diaktifkan sesuai kebutuhan: jaringan (TCP/UDP/UDS), file, DNS, TLS, klien HTTP, sinyal, timer, penjadwalan lintas-core, dan channel. Tidak ada work stealing global, dan tidak ada state yang dibagikan lintas-core; setiap core memiliki driver, buffer pool, dan antrean task miliknya sendiri, dan kolaborasi lintas-core hanya melalui pesan dan wake-up.

## Fitur Inti

- Ketergantungan tunggal: aplikasi hanya menulis `use hio::...`, backend dan paket domain dirakit secara statis oleh fitur, pemilihan platform tidak turun ke setiap panggilan.
- Eksklusif per-core: satu `Runtime` menggerakkan satu core, task tidak memerlukan `Send`, driver, buffer pool, dan antrean tidak melintasi thread.
- Alias platform statis: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` diikat ke sistem target pada saat kompilasi; kode bisnis dimonomorfkan sesuai tersebut.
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
- `spawn` / `spawn_in`: mengantrekan task `!Send` ke grup penjadwalan core ini, mengembalikan `JoinHandle` yang dapat ditunggu.
- `spawn_blocking`: menyerahkan closure blocking ke pool thread worker yang dimulai secara lazy di core ini.
- `set_group_share` / `group_share`: menyesuaikan pangsa adil grup penjadwalan.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: membaca driver, kemampuan, tingkat, dan handle wake-up di core ini.
- `current_driver` / `try_current_driver`: mengambil kembali driver core saat ini di dalam runtime.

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

### Tingkat Perangkat Keras

`ProfilePreset` memiliki `Balanced`, `Latency`, `Throughput`, dan `LowMemory`. `Runtime::profile` mengembalikan kedalaman ring, `poll_mode`, `napi`, `page_byte`, dll. yang benar-benar diterima oleh driver; permintaan yang ditolak oleh kernel muncul sebagai nilai fallback, tidak menulis nilai permintaan sebagai fakta.

### Ekspor Ulang Modul

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc`, dan `hio::tty` mengekspos tipe crate yang sesuai berdasarkan fitur. `hio::time` menyediakan `sleep`, `timeout`, dan `interval`; `hio::topo` menyediakan deteksi topologi, daftar core yang tersedia, dan pengikatan core.

## Gate Fitur

| Fitur      | Mengaktifkan ikut               | Kemampuan baru                                       |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Default    | `macro`                         | `Runtime`, alias platform, dan entri makro           |
| `macro`    | Tidak ada                          | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                          | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Tidak ada                              | Primitif sinkronisasi single-core `hio::sync`                             |
| `mesh`     | Tidak ada                              | Penjadwalan lintas-core `hio::mesh`                                 |
| `chan`     | `hio_chan/rt`                   | Kanal blocking dan asinkron `hio::chan`                           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Backend `net`                      | Fondasi socket `hio::net`                                |
| `tcp`      | `net`                           | Aliran dan listener TCP `hio::tcp`                              |
| `udp`      | `net`                           | Datagram dan kirim/terima massal `hio::udp`                          |
| `uds`      | `net`                           | Socket domain Unix `hio::uds`                             |
| `dns`      | `net`, `udp`, `sync`            | Resolver `hio::dns`                                    |
| `fs`       | Backend `fs`                       | File asinkron `hio::fs`                                   |
| `tls`      | `hio_tls/ktls`                  | Aliran TLS `hio::tls`                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | Klien HTTP `hio::req`                               |
| `req-json` | `req`                           | Body permintaan JSON                                  |
| `signal`   | `hio_signal`                    | Aliran sinyal `hio::signal`                                 |
| `shm`      | `chan`                          | Memori bersama `hio::shm`                                  |
| `watch`    | Backend `watch`                    | Pengawasan direktori dan mount `hio::watch`                          |
| `proc`     | Backend `proc`                     | Proses anak `hio::proc`                                   |
| `tty`      | Backend `tty`                      | Info terminal `hio::tty`                                  |
| `ext`      | Ekstensi `fs`, `net`           | Opsi file dan socket yang diperluas                   |
| `pass`     | `uds`                           | Penurunan deskriptor domain Unix                      |
| `bare`     | `hio_bare`                      | Backend bare-metal                                             |
| `full`     | Semua                           | Rakitan penuh                                          |

`target_os = "none"` hanya memungkinkan irisan `bare`, `net`, `fs`, dan `watch`: `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls`, dan `mock` yang khusus host tidak tersedia di bare-metal; pengaktifannya menghasilkan diagnostik yang jelas melalui `compile_error!`.
