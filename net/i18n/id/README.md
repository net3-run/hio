[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Fondasi bersama untuk stack jaringan hio. Bagian yang dipakai bersama oleh berbagai backend transmisi diletakkan pada lapisan yang sama: penerjemahan in-place literal alamat, pool buffer yang dibuat secara malas per-core, pembangun opsi soket, serta handle soket linear yang belum diambil alih oleh core mana pun.

Antarmuka dirancang di sekitar event loop single-core. `NetCore<D>` memegang satu driver dan satu pool buffer, `Unbound<D>` mewakili soket yang sudah dikonfigurasi tetapi belum didaftarkan, `ToSockAddr` hanya menerjemahkan alamat numerik, tanpa resolusi nama domain.

## Ciri Utama

- Penerjemahan alamat tanpa alokasi: `to_sock_addr` dan `first_sock_addr` dari `ToSockAddr` menerjemahkan teks secara in-place menjadi `SocketAddr`, tanpa resolusi nama domain. `SingleAddrIter` menyimpan hasilnya dalam `Option<SocketAddr>` di stack; `size_hint`, `count`, dan `ExactSizeIterator::len` semuanya diturunkan dari satu field ini. Sudah diimplementasikan untuk `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]`, dan `&T`; teks tidak valid mengembalikan `NetError::InvalidAddr`, sumber kosong mengembalikan `NetError::EmptyAddr`.
- Pool buffer yang dibuat secara malas: `NetBufPool<D>` menggunakan dua `OnceCell` untuk masing-masing menyimpan pool yang ditangani driver dan pool arena lokal. `NetBufPool::new` dan `NetCore::new` hanya membuat slot kosong, tanpa mengalokasikan buffer; `driver_pool` baru meminta `NetDriver::buf_pool_new` pada pemanggilan pertama, kegagalan tidak dikaching, pemanggilan berikutnya akan mencoba ulang; `local_pool` baru membangun pool dengan `BufPool::with_cfg` pada pemanggilan pertama. `alloc(size)` memilih `SizeClass` terkecil yang dapat menampung `size`, `alloc_class(class)` langsung mengambil kelas ukuran yang ditentukan.
- Hook reklaimasi 1 Hz: Jika pool lokal sudah berada dalam `hio_exec::CoreContext` saat dibuat, ia akan didaftarkan sebagai `ReclaimHook` melalui `hio_exec::try_register_reclaim`, dan tick reklaimasi per detik dari executor kemudian memanggil `on_reclaim` untuk melepaskan arena idle. `is_reclaim_registered` melaporkan hasil pendaftaran; jika tidak berada dalam konteks, pool tetap tidak terdaftar, sehingga pool dapat dibangun sebelum loop dimulai. `trim_idle_rss(now_ns)` secara manual memicu proses reklaimasi yang sama jika pool sudah ada; pool yang belum dibuat tidak akan dibuat karenanya; saat `NetBufPool` dimusnahkan, hook dideregistrasi.
- Handle linear tidak terikat: `Unbound<D>` membungkus `NetDriver::UnboundSock`, menyimpan `Domain` dan `SockType`, dipindahkan lintas thread berdasarkan nilai. `adopt` mengonsumsi handle dan memanggil `NetDriver::sock_adopt` pada target core, sehingga deskriptor yang sama tidak dapat didaftarkan dua kali. `SockOpt` adalah builder salinan dari `SockCfg`, menyediakan `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size`, dan `with_v6_only`. `NetCore<D>` berbagi driver dan pool melalui dua `Rc`, `clone` hanya meningkatkan penghitung referensi.
- Kopling rendah dan tanpa sinkronisasi thread: crate ini selain `thiserror` hanya bergantung pada `hio_trait`, `hio_buf`, dan `hio_exec`, tidak bergantung pada `hio_sync`, `hio_dns`, atau crate protokol. `NetBufPool` menggunakan `PhantomData<*mut ()>` untuk mempertahankan `!Send + !Sync`, `NetCore<D>` mewarisi constraint yang sama melalui `Rc<NetBufPool<D>>` di dalamnya; lintas thread hanya memindahkan kepemilikan `Unbound<D>`. Status di dalam pool diatur oleh `Rc`, `Cell`, dan `RefCell`, tanpa instruksi atomik dan kunci.

## Struktur Modul

- `src/lib.rs`: deklarasi modul, dokumentasi tingkat crate, constraint lint global, dan re-eksport di akar crate.
- `src/error.rs`: cabang kegagalan `NetError`, alias `Result<T>`, dan konversi ke `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter`, dan semua implementasi sumber alamat.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP`, dan `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>`, dan `NetCore<D>`.
- `examples/net_base.rs`: demo lengkap penerjemahan alamat, pool buffer yang dibuat secara malas, dan soket tidak terikat.

## Contoh Penggunaan

Berikut contoh lengkap yang dapat dijalankan, sesuai dengan `examples/net_base.rs`:

```rust
//! Parse socket addresses in place, borrow lazily created pool buffers and
//! adopt a linear unbound socket on one core.

use std::{
  error::Error,
  net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use hio_buf::SizeClass;
use hio_exec::CoreContext;
use hio_mock::MockDriver;
use hio_net::{DEFAULT_DRIVER_BUF_CAP, DEFAULT_DRIVER_BUF_LEN, NetCore, SockOpt, ToSockAddr};
use hio_trait::{Domain, DriverCfg, SockType};

/// Parses text and value sources without touching the heap.
fn parse_demo() -> Result<(), Box<dyn Error>> {
  // A text literal is parsed in place: no DNS lookup and no intermediate
  // string. IPv4 and IPv6 literals share the same entry point.
  let v4 = "127.0.0.1:8080".first_sock_addr()?;
  let v6 = "[::1]:443".first_sock_addr()?;
  assert_eq!(v4.to_string(), "127.0.0.1:8080");
  assert_eq!(v6.to_string(), "[::1]:443");

  // An address value plus a port is already in memory, so the tuple source
  // only wraps it into a `SocketAddr`.
  let pair4 = (IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 9000).first_sock_addr()?;
  let pair6 = (IpAddr::V6(Ipv6Addr::LOCALHOST), 9001).first_sock_addr()?;
  assert_eq!(pair4.to_string(), "10.0.0.1:9000");
  assert_eq!(pair6.to_string(), "[::1]:9001");

  println!("v4={v4} v6={v6} pair4={pair4} pair6={pair6}");
  Ok(())
}

/// Creates both pools on first use and adopts one unbound socket.
fn core_demo() -> Result<(), Box<dyn Error>> {
  let cfg = DriverCfg::new();
  let (driver, _wake) = MockDriver::new(&cfg)?;
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  let core = NetCore::new(driver);

  // `NetCore::new` wraps an uninitialised pool: neither backing pool exists
  // yet, so constructing the core allocates no buffer storage.
  assert!(!core.pool().is_driver_init());
  assert!(!core.pool().is_local_init());
  assert!(!core.pool().is_reclaim_registered());

  // The first local borrow creates the arena pool. Because this runs inside an
  // entered core context, the pool also registers its 1 Hz reclaim hook.
  let block = core.pool().alloc_class(SizeClass::K1);
  assert_eq!(block.class(), SizeClass::K1);
  assert_eq!(block.cap(), SizeClass::K1.block_size());
  assert_eq!(block.len(), 0);
  assert!(core.pool().is_local_init());
  assert!(core.pool().is_reclaim_registered());

  // `alloc` picks the smallest class that holds the requested size.
  let sized = core.pool().alloc(3000).expect("3000 fits a size class");
  assert_eq!(sized.class(), SizeClass::K4);
  assert_eq!(sized.cap(), SizeClass::K4.block_size());

  // The driver-owned receive pool is created by the backend on its first
  // borrow and cached afterwards; a failed creation would not be cached.
  let pool = core.pool().driver_pool(core.driver())?;
  assert_eq!(pool.total_cap(), usize::from(DEFAULT_DRIVER_BUF_CAP));
  assert_eq!(pool.buf_len(), DEFAULT_DRIVER_BUF_LEN as usize);
  assert!(core.pool().is_driver_init());

  // Options are a copyable builder over the contract's `SockCfg`.
  let opt = SockOpt::new()
    .with_reuse_addr_port()
    .with_nodelay(true)
    .with_buf_size(64 * 1024, 32 * 1024);
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &opt)?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);

  // `Unbound` is a linear handle: adoption consumes it and registers it on
  // this core, so the same descriptor cannot be adopted twice.
  let sock = unbound.adopt(core.driver())?;
  println!("adopted socket: {sock:?}");
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  parse_demo()?;
  core_demo()?;
  Ok(())
}
```

## Latar Belakang Desain

`ToSocketAddrs` dari pustaka standar menyerahkan teks ke resolusi nama domain, yang mungkin melakukan alokasi dan mungkin memblokir, serta mengikat penerjemahan numerik dan penerjemahan nama ke satu jalur yang sama. `hio_net` hanya menangani alamat numerik: teks diterjemahkan in-place ke `SocketAddr::parse`, string nama domain dibiarkan ke `hio_dns` di lapisan atas. `ToSockAddr` menggunakan trait untuk menyatukan teks, `SocketAddr`, tuple alamat dan port, serta array dan sumber lain; kode protokol tidak perlu membedakan mana yang diberikan pemanggil; `SingleAddrIter` memungkinkan satu hasil dikembalikan dalam bentuk iterator tanpa perlu boxing atau mengalokasikan `Vec`.

Pilihan pool buffer bergantung pada apakah koneksi benar-benar menggunakan penerimaan yang ditangani. Program yang hanya mengirim-menerima soket biasa tidak perlu pool driver, program yang hanya melakukan sedikit analisis protokol juga tidak perlu arena besar. Dua `OnceCell` menunda waktu pembuatan hingga peminjaman pertama; `NetBufPool::new` sendiri tidak menghasilkan alokasi heap, `NetCore::new` hanya mengalokasikan satu `Rc` untuk handle bersama; hasil kegagalan `driver_pool` tidak dituliskan ke slot, menghindari satu kesalahan transien membuat pool tidak tersedia secara permanen. Pool driver dialokasikan oleh backend berdasarkan jumlah blok tetap, pool lokal memetakan arena berdasarkan kelas ukuran; keduanya memiliki fungsi berbeda sehingga tidak saling memicu.

Arena mengembang saat lonjakan lalu lintas, dan setelah lonjakan berakhir blok idle masih menduduki halaman terpetakan. Setiap core sudah memiliki tick reklaimasi dari executor; pool cukup didaftarkan sebagai `ReclaimHook`, tidak perlu membawa timer atau thread latar belakang sendiri; granularitas satu detik sudah cukup untuk mereklamasi memori idle tanpa menjadikan reklaimasi itu sendiri sebagai beban. Reklaimasi digantungkan pada executor, bukan pada pool: penentuan idle memiliki sumber clock yang terunifikasi, pool tidak perlu memegang timer, dan tidak perlu berasumsi berada di dalam loop yang sedang berjalan.

Deskriptor soket hanya dapat didaftarkan sekali; `Unbound` menggunakan `adopt` berbasis konsumsi untuk menuliskan constraint ini ke dalam sistem tipe: handle ditransfer berdasarkan nilai, setelah diambil alih nilai aslinya tidak lagi ada. Status pool milik satu core; `!Send + !Sync` pada `NetBufPool` menjadikan berbagi lintas thread sebagai error kompilasi; lintas core hanya memindahkan `Unbound`, dan handle mentah yang dipegangnya bersifat `Send`. Dengan demikian tidak diperlukan penghitung atomik atau kunci; kebenaran dijamin oleh kepemilikan, bukan primitive sinkronisasi.
