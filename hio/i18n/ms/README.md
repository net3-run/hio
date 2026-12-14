# hio

Fasad runtime tak segerak satu-bebenang bagi setiap teras. Aplikasi hanya bergantung pada crate ini, backend platform dipilih secara statik pada masa kompilasi: Linux menggunakan io_uring atau epoll, macOS menggunakan kqueue, Windows menggunakan IOCP, bare metal menggunakan gelang penyelesaian yang disediakan oleh papan.

Nama pakej dan nama pustaka kedua-duanya ialah `hio`. Simbol pendawaian seperti kumpulan penjadualan, label jenis saluran dan penukaran kTLS ditandakan sebagai `#[doc(hidden)]`; kontrak backend seperti `DriverCfg`, `PollMode` kini didedahkan melalui `hio::r#trait`, permukaan awam ditentukan oleh modul berikut.

Tingkat-tingkat diaktifkan mengikut keperluan: rangkaian (TCP/UDP/UDS), fail, DNS, TLS, klien HTTP, isyarat, pemasa, jadualan rentas-teras dan saluran. Tiada pencurian kerja global dan tiada keadaan perkongsian rentas-teras; setiap teras mempunyai pemacu, kolam bufer dan barisan tugasan sendiri, dan kerjasama rentas-teras hanya melalui mesej dan pangsahan.

## Ciri Teras

- Satu kebergantungan: aplikasi hanya menulis `use hio::...`, backend dan pakej domain dipasang secara statik oleh ciri, pilihan platform tidak jatuh ke setiap panggilan.
- Ekklusif setiap teras: satu `Runtime` memacu satu teras, tugasan tidak memerlukan `Send`, pemacu, kolam bufer dan barisan tidak merentangi treng.
- Alias platform statik: `PlatPlatform`, `PlatDriver` dan `PlatTopo` terikat kepada sistem sasaran pada masa kompilasi, kod perniagaan dimonohomorfkan berdasarkan ini; `PlatWake` ialah pemegang bangun yang dikembalikan oleh `local_wake`.
- Aras perkakasan: `RuntimeBuilder` menurunkan kedalaman cincin, kaedah menunggu dan had kolam pembuncuan berdasarkan prapetetapkan dan pendesanan perkakasan; `Runtime::profile` melaporkan nilai yang benar-benar berkuat kuasa.
- Pemasukan dwi-mod: `Runtime::block_on` didorong secara manual, `#[hio::main]` dan `#[hio::test]` memasang pemasukan teras tunggal atau multi-teras simetri pada masa kompil.
- Ciri orthogonal: rangkaian, fail, DNS, TLS, HTTP, isyarat, saluran, grid rentas-teras masing-masing dikawal melalui pintu, tingkat yang tidak diaktifkan tidak memasuki graf kebergantungan.
- Fasad mesin telanjang: apabila `target_os = "none"`, dikompilasi dengan `#![no_std]` + `alloc`, mengekalkan jenis domain, dan membuang `Runtime` yang khusus untuk hos.

## Penggunaan dan Antara Muka

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Bina runtime teras tunggal, kitaran peristiwa diikat ke treng semasa.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Tugasan tidak memerlukan Send, boleh menangkap keadaan treng tunggal seperti Rc dan RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Runtime Teras Tunggal

`Runtime::new` membina dengan konfigurasi lalai; gunakan `RuntimeBuilder` jika perlu menetapkan backend, aras atau ikatan teras.

- `RuntimeBuilder::new`: lalai `Backend::Auto`, `ProfilePreset::Balanced`, tanpa ikatan teras.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` dan `Iocp`; jika kitaran yang tidak disokong oleh platform semasa ditetapkan, `build` mengembalikan `Unsupported`.
- `preset` / `profile`: pilih aras, atau pasang `HardwareProfile` yang telah diturunkan secara langsung.
- `pin_cpu` / `pin_li` / `numa_local`: ikat satu teras logik, satu kumpulan teras, atau nod NUMA terdekat.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: skala roda masa dan geometri cincin.
- `build`: cipta `Runtime`; pengunduran atau pendaftaran yang ditolak oleh teras akan jatuh balik dan dilaporkan dengan tepat oleh `profile`.

`Runtime` menyediakan:

- `block_on`: memacu satu future pada treng semasa, memasang konteks pemacu aktif semasa berada di dalamnya.
- `spawn` / `spawn_in`: memasukkan tugas `!Send` ke dalam kumpulan penjadualan teras ini, mengembalikan `JoinHandle` yang boleh ditunggu; kumpulan penjadualan dan item penalaan bahagian diambil daripada `hio::rt::tuning`.
- `spawn_blocking`: serahkan penutup pembuncuan kepada kolam treng kerja yang dimulakan secara malas pada teras ini.
- `set_group_share` / `group_share`: laraskan perkongsian adil kumpulan jadual.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: baca pemacu, keupayaan, aras dan pemegang pangsahan bagi teras ini.
- `current_driver` / `try_current_driver`: ambil semula pemacu teras semasa dalam runtime.

### Isyarat dan Ctrl+C

`hio::signal` mendedahkan aliran isyarat, penantian sekali sahaja, pemuatan semula dan selak penutupan, serta mengikat secara tersirat titik masuk Ctrl+C bagi masa jalan semasa. `ShutdownFlag` merekodkan Ctrl+C (`watch_ctrl_c_shutdown` juga merangkumi `SIGTERM` Unix) ke dalam selak yang boleh dikongsi merentasi teras; gelung bingkai yang tidak dapat menunggu hanya perlu mengundi `hit` di antara setiap bingkai.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Panggilan di luar masa jalan akan mengembalikan ralat, dan tidak lagi diringkaskan kepada false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Pulihkan terminal, cetak ringkasan, kemudian keluar.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: mencipta selak, mengundi, membaca jenis isyarat, serta menetapkan dan memulihkan secara manual.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: masing-masing memantau Ctrl+C dan isyarat penutupan pada masa jalan semasa, merekodkan penghantaran ke selak sedia ada dan mengembalikan `SignalWatch` bahagian belakang; panggilan di luar masa jalan akan mengembalikan ralat.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: melaksanakan satu panggil balik semasa penghantaran pertama, manakala tugasan masih tergolong dalam masa jalan semasa.

Apabila `SignalWatch` dibuang, ia hanya melepaskan pemegang; tugasan pemantauan masih kekal hidup bersama masa jalan. Untuk membatalkannya, panggil `abort` padanya.

### Penimbal tetap

`hio::fs` mendedahkan baca/tulis penimbal berdaftar yang telah dilaksanakan oleh backend, pemanggil tidak perlu menamakan jenis `io_uring`:

- `fixed_buf`: sama ada pemandu semasa menggunakan penimbal berdaftar tetap; `epoll`, `kqueue` dan IOCP mengembalikan `false`, bare metal tidak menyediakan set fasad ini.
- `register_buf_li` / `unregister_buf_li`: mendaftarkan sekeping memori bersambung sebagai penimbal tetap; semasa pendaftaran, memori ini tidak boleh dilepaskan atau diperuntukkan semula.

Selepas pendaftaran, `read_at` / `write_at` biasa akan bertukar secara automatik kepada `READ_FIXED` / `WRITE_FIXED` apabila keseluruhan penimbal terletak dalam sesuatu slot berdaftar; penimbal di luar slot tersebut terus mengikut laluan biasa. Pemindahan tetap masih membawa pemilikan penimbal; apabila future dibatalkan, pemandu mengekalkan penimbal sehingga selesai, jadi antara muka penuding mentah tambahan tidak diperlukan. Punca biasa kegagalan pendaftaran ialah had memori terkunci kernel; dalam keadaan ini `fixed_buf` masih `true`, dan pemanggil harus memutuskan sama ada untuk meneruskan pendaftaran berdasarkan nilai pulangan `register_buf_li`. `unregister_buf_li` ialah `unsafe`: pendaftaran hanya boleh dibatalkan selepas semua pemindahan tetap selesai.

### Multi-Teras dan Entri Makro

`run_each` membina `Runtime` terikat bagi setiap teras, melaksanakan secara simetri pada penutup yang sama, lalu mengumpul keputusan mengikut urutan teras.

```rust
use hio_trait::Placement;

// 4 teras masing-masing mengembalikan indeksnya.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` dan `#[hio::test]` dieksport semula oleh [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) di bawah ciri `macro`. Laju `mode = "master"`; apabila `mode = "each"`, setiap teras menjalankan satu salinan dan mengembalikan nilai teras nombor 0.

```rust
use std::io;

// Pasang entri teras tunggal pada masa terbit.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Pelayan HTTP

Selepas mengaktifkan ciri `srv`, `hio::srv` menetapkan `hio_srv` kepada pemacu platform semasa, dan menyediakan `Server::bind` serta `with_ctrl_c` yang secara tersirat mengambil masa jalan semasa:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Alamat pemantauan diikat pada teras masa jalan, dan selak Ctrl+C dipasang bersamanya.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: mengikat pada teras masa jalan semasa, teras rangkaian secara eksplisit, atau soket yang sedang dipantau.
- `with_ctrl_c`: memasang pemantauan Ctrl+C / `SIGTERM` yang hanya diaktifkan sekali oleh `serve`, setara dengan menghantar `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: mendapatkan semula `hio_srv::Server` yang parameter pemacunya dinyatakan secara eksplisit.
- `with_tls` dan `serve_h3` masing-masing diperkenalkan oleh ciri `srv-tls` dan `srv-h3`.

### Aras Perkakasan

`ProfilePreset` mempunyai `Balanced`, `Latency`, `Throughput` dan `LowMemory`. `Runtime::profile` mengembalikan kedalaman cincin yang benar-benar diterima oleh pemacu, `poll_mode`, `napi`, `page_byte` dan lain-lain; permintaan yang ditolak oleh teras muncul sebagai nilai jatuh balik, bukan nilai permintaan ditulis sebagai fakta.

### Eksport Semula Modul

`hio::buf`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::idle`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::cert`、`hio::req`、`hio::srv`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` dan `hio::tty` mendedahkan jenis crate yang sepadan mengikut ciri masing-masing。`hio::rt` menyediakan `Runtime`、`CoreCtx`、`run_each` serta alias platform statik (termasuk `PlatWake`)；submodul `tuning`-nya mendedahkan penalaan kumpulan penjadualan, penjarakan dan status teras；`hio::r#trait` menyediakan kontrak bahagian belakang seperti `DriverCfg`、`PollMode` dan `SetupTier`。`hio::time` menyediakan `sleep`、`timeout`、`interval`、`TimerSlot` serta bacaan jam dinding；`hio::slab` menambah eksport semula senarai berantai intrusif、`WakerSlot`、`WeakHookList` dan baris gilir tertunda；`hio::buf` menambah eksport semula `ManagedBuf` serta primitif salinan berpuak；`hio::sync` merangkumi saluran siaran `watch`；`hio::topo` menyediakan pengesanan topologi、senarai teras tersedia dan penempelan teras。`hio::tcp` turut menyediakan `listen`、`listen_reused`、`connect` dan `connect_host`；`hio::idle` di bawah ciri `idle` menyediakan `IdleTcpSet`、`IdleEvent`、`IdleKey`、`idle_set`、`idle_set_with` dan `idle_set_on`；`hio::dns` di bawah ciri `tcp` mengeksport semula `connect_happy` dan `connect_happy_with`；`hio::tls` mengeksport semula `TlsSplit`、`TlsReadHalf`、`TlsReadIo`、`TlsWriteHalf` dan `ktls_compiled`；`hio::cert` di bawah ciri `cert` menggabungkan eksport semula `hio_cert` dan `hio_cert_trait`；`hio::signal` turut menyediakan `ShutdownFlag`、`ReloadFlag`、`PlatSignal`、`PlatControl`、`open_signal`、`open_control`、`watch_reload` dan `watch_ctrl_c*`。Pengakses konteks bebenang serta cangkuk selepas kebangkitan semua diperoleh dari akar crate：`current_driver`、`current_net_core`、`current_resolver` (berserta bentuk `try_`-nya) dan `register_wake_hook` / `unregister_wake_hook`。

## Kawalan Pintu Ciri

| Ciri         | Mengaktifkan Seiring              | Keupayaan Baharu                                     |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Lalai       | `macro`, `epoll`, `uring`       | `Runtime`, alias platform, titik masuk makro dan gelung peristiwa lalai            |
| `macro`    | Tiada                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Tiada                           | `hio::sync` primitif segerak teras tunggal           |
| `mesh`     | Tiada                           | `hio::mesh` penjadualan antara teras                 |
| `chan`     | `hio_chan/rt`                   | `hio::chan` saluran berblokir dan asinkron           |
| `net`      | backend `net`                   | `hio::net` asas soket                                |
| `tcp`      | `net`                           | `hio::tcp` aliran TCP dan pendengaran                |
| `idle`    | `tcp`, `hio_tcp/idle`           | Pemantauan berkelompok TCP lengai berketumpatan tinggi `hio::idle` (tanpa overhed laluan panas biasa) |
| `udp`      | `net`                           | `hio::udp` datagram dan hantar terima pukal         |
| `uds`      | `net`                           | `hio::uds` soket domain Unix                         |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` penyelesai                                |
| `fs`       | backend `fs`                   | `hio::fs` fail asinkron                              |
| `tls`      | `hio_tls`, `hio_req?/tls`       | Aliran TLS ruang pengguna `hio::tls`                             |
| `cert`     | `tls`、`hio_cert`、`hio_cert_trait` | cache dan kontrak pemuatan sijil dinamik teras tunggal bagi `hio::cert`               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Pembebanan luar TLS kernel pilihan selepas jabat tangan                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` klien HTTP                                |
| `req-json`   | `req`                            | badan permintaan JSON                                 |
| `srv`      | `hio_srv`, `tcp`, `signal` | Pelayan HTTP `hio::srv`                              |
| `srv-mw`   | `srv`                          | Middleware HTTP umum `hio::srv`                          |
| `srv-tls`  | `srv`, `tls`                   | Perjanjian TLS pelayan                                      |
| `srv-h2`   | `srv`                           | Pelayan HTTP/2                                        |
| `srv-h3`   | `srv-tls`, `udp`                | Pelayan HTTP/3                                        |
| `srv-cert` | `srv-tls`、`cert`              | pelayan TLS yang menghurai sijil secara dinamik mengikut SNI                      |
| `signal`   | `hio_signal`、backend `signal`     | Aliran isyarat `hio::signal`                                 |
| `shm`      | `hio_queue`                     | Memori kongsi `hio::shm`                                  |
| `watch`    | backend `watch`                 | `hio::watch` pemantauan direktori dan titik gantungan|
| `proc`     | backend `proc`                  | `hio::proc` proses anak                               |
| `tty`      | backend `tty`                   | `hio::tty` maklumat terminal                         |
| `ext`      | `hio_fs`                       | Fungsi mudah sambungan sistem fail `hio_fs::ext`                    |
| `bare`     | `hio_bare`                      | backend mesin telanjang                                |
| `full`     | `macro`、`sync`、`mesh`、`chan`、`idle`、`tcp`、`udp`、`uds`、`shm`、`watch`、`ext`、`proc`、`tty`、`signal`、`dns`、`fs`、`tls`、`cert`、`req-json`、`srv-mw`、`srv-h2`、`srv-h3`、`srv-cert` | termasuk `srv-h2`/`srv-h3`/`srv-cert`，tidak termasuk `mock` dan `bare` |

`target_os = "none"` boleh menyusun hirisan `bare`、`net`、`fs`、`watch`、`proc`、`tty` dan `shm`; `Runtime` khusus hos, serta lapisan hos seperti `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` tidak tersedia, dan tidak dapat disusun selepas diaktifkan (`unresolved import` atau `std` hilang).
