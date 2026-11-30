# hio

Fasad runtime asinkron berasaskan treng bagi setiap teras. Aplikasi hanya bergantung pada satu crate ini; backend platform dipilih secara statik pada masa terbit: Linux menggunakan io_uring atau epoll, macOS menggunakan kqueue, Windows menggunakan IOCP, dan mesin telanjang menggunakan cincin penyelesaian yang disediakan oleh papan.

Tingkat-tingkat diaktifkan mengikut keperluan: rangkaian (TCP/UDP/UDS), fail, DNS, TLS, klien HTTP, isyarat, pemasa, jadualan rentas-teras dan saluran. Tiada pencurian kerja global dan tiada keadaan perkongsian rentas-teras; setiap teras mempunyai pemacu, kolam bufer dan barisan tugasan sendiri, dan kerjasama rentas-teras hanya melalui mesej dan pangsahan.

## Ciri Teras

- Kebergantungan tunggal: aplikasi hanya menulis `use hio::...`, backend dan pakej domain dipasang secara statik melalui ciri, pilihan platform tidak dipaksa pada setiap panggilan.
- Ekklusif setiap teras: satu `Runtime` memacu satu teras, tugasan tidak memerlukan `Send`, pemacu, kolam bufer dan barisan tidak merentangi treng.
- Alias platform statik: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` diikat ke sistem sasaran pada masa terbit, kod perniagaan disempitkan secara monomorfik mengikutnya.
- Aras perkakasan: `RuntimeBuilder` menurunkan kedalaman cincin, kaedah menunggu dan had kolam pembuncuan berdasarkan prapetetapkan dan pendesanan perkakasan; `Runtime::profile` melaporkan nilai yang benar-benar berkuat kuasa.
- Entri dwimoda: `Runtime::block_on` memacu secara manual; `#[hio::main]` dan `#[hio::test]` memasang entri teras tunggal atau simetri multi-teras pada masa terbit.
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
- `spawn` / `spawn_in`: masukkan tugasan `!Send` ke kumpulan jadual teras ini, mengembalikan `JoinHandle` yang boleh menunggu.
- `spawn_blocking`: serahkan penutup pembuncuan kepada kolam treng kerja yang dimulakan secara malas pada teras ini.
- `set_group_share` / `group_share`: laraskan perkongsian adil kumpulan jadual.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: baca pemacu, keupayaan, aras dan pemegang pangsahan bagi teras ini.
- `current_driver` / `try_current_driver`: ambil semula pemacu teras semasa dalam runtime.

### Multi-Teras dan Entri Makro

`run_each` membina `Runtime` terikat bagi setiap teras, melaksanakan secara simetri pada penutup yang sama, lalu mengumpul keputusan mengikut urutan teras.

```rust
use hio_trait::Placement;

// 4 teras masing-masing mengembalikan indeksnya.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` dan `#[hio::test]` dieksport semula oleh [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) di bawah ciri `macro`. Lalai `mode = "master"`; apabila `mode = "each"`, setiap teras melaksanakan satu salinan dan mengembalikan nilai teras nombor 0.

```rust
use std::io;

// Pasang entri teras tunggal pada masa terbit.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Aras Perkakasan

`ProfilePreset` mempunyai `Balanced`, `Latency`, `Throughput` dan `LowMemory`. `Runtime::profile` mengembalikan kedalaman cincin yang benar-benar diterima oleh pemacu, `poll_mode`, `napi`, `page_byte` dan lain-lain; permintaan yang ditolak oleh teras muncul sebagai nilai jatuh balik, bukan nilai permintaan ditulis sebagai fakta.

### Eksport Semula Modul

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` dan `hio::tty` mendedahkan jenis crate yang sepadan mengikut ciri. `hio::time` menyediakan `sleep`, `timeout` dan `interval`; `hio::topo` menyediakan pendesanan topologi, senarai teras tersedia dan ikatan teras.

## Kawalan Pintu Ciri

| Ciri         | Mengaktifkan Seiring              | Keupayaan Baharu                                     |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Lalai        | `macro`                          | `Runtime`, alias platform dan entri makro            |
| `macro`      | Tiada                            | `#[hio::main]`, `#[hio::test]`                       |
| `mock`       | `hio_mock`                       | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`  |
| `sync`       | Tiada                            | primitif sinkron teras tunggal `hio::sync`            |
| `mesh`       | Tiada                            | jadualan rentas-teras `hio::mesh`                     |
| `chan`       | `hio_chan/rt`                    | saluran pembuncuan dan asinkron `hio::chan`           |
| `bytes`      | `hio_buf/bytes`                  | `ByteBuf`, `ByteBufMut`                               |
| `net`        | backend `net`                    | asas soket `hio::net`                                 |
| `tcp`        | `net`                            | aliran dan pendengar TCP `hio::tcp`                   |
| `udp`        | `net`                            | datagram dan penghantaran/penerimaan berpasang `hio::udp` |
| `uds`        | `net`                            | soket domain Unix `hio::uds`                          |
| `dns`        | `net`, `udp`, `sync`            | pengurai `hio::dns`                                   |
| `fs`         | backend `fs`                     | fail asinkron `hio::fs`                               |
| `tls`        | `hio_tls/ktls`                  | aliran TLS `hio::tls`                                 |
| `req`        | `tcp`, `dns`, `tls`, `fs`       | klien HTTP `hio::req`                                 |
| `req-json`   | `req`                            | badan permintaan JSON                                 |
| `signal`     | `hio_signal`                     | aliran isyarat `hio::signal`                          |
| `shm`        | `chan`                           | memori perkongsian `hio::shm`                         |
| `watch`      | backend `watch`                  | pendengar direktori dan gantungan `hio::watch`        |
| `proc`       | backend `proc`                   | proses anak `hio::proc`                                |
| `tty`        | backend `tty`                    | maklumat terminal `hio::tty`                           |
| `ext`        | pengembangan `fs`, `net`        | pilihan fail dan soket tambahan                        |
| `pass`       | `uds`                            | penghantaran penerang domain Unix                     |
| `bare`       | `hio_bare`                       | backend mesin telanjang                                |
| `full`       | Semua                            | pemasangan penuh                                      |

`target_os = "none"` hanya membenarkan slais `bare`, `net`, `fs` dan `watch`: `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` dan `mock` yang khusus hos tidak tersedia pada mesin telanjang; apabila diaktifkan, `compile_error!` memberikan diagnosis yang jelas.
