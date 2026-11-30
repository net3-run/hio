[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Asas bersama bagi susun atur rangkaian hio. Ia meletakkan bahagian yang dikongsi oleh semua backend penghantaran pada lapisan yang sama: penguraian literal alamat secara in-place, kolam buffer ciptaan malas mengikut teras, pembina pilihan soket, serta pemegang soket linear yang belum diambil alih oleh mana-mana teras.

Antarmuka direka di sekeliling kitaran acara teras tunggal. `NetCore<D>` memegang satu pendorong dan satu kolam buffer, `Unbound<D>` mewakili soket yang telah dikonfigurasi tetapi belum didaftarkan, dan `ToSockAddr` hanya menguraikan alamat nombor, tanpa pertanyaan nama domain.

## Ciri-ciri teras

- Penguraian alamat tanpa alokasi: `to_sock_addr` dan `first_sock_addr` dalam `ToSockAddr` menguraikan teks secara in-place kepada `SocketAddr`, tanpa penguraian nama domain. `SingleAddrIter` menyimpan hasil dalam `Option<SocketAddr>` pada stack; `size_hint`, `count` dan `ExactSizeIterator::len` kesemuanya diterbitkan daripada satu medan ini. Sudah dilaksanakan `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` dan `&T`; teks tidak sah mengembalikan `NetError::InvalidAddr`, sumber kosong mengembalikan `NetError::EmptyAddr`.
- Kolam buffer malas: `NetBufPool<D>` menggunakan dua `OnceCell` untuk menyimpan kolam kendali pendorong dan kolam arena tempatan masing-masing. `NetBufPool::new` dan `NetCore::new` hanya mewujudkan slot kosong, tidak mengalokasikan buffer; `driver_pool` hanya meminta kepada `NetDriver::buf_pool_new` pada panggilan pertama, kegagalan tidak dikumpulkan, panggilan seterusnya mencuba semula; `local_pool` hanya membina kolam menggunakan `BufPool::with_cfg` pada panggilan pertama. `alloc(size)` memilih `SizeClass` terkecil yang mampu menampung `size`, `alloc_class(class)` terus mengambil kelas saiz yang dinyatakan.
- Hook kumpul semula 1 Hz: apabila kolam tempatan dicipta dan telah memasuki `hio_exec::CoreContext`, ia didaftarkan sebagai `ReclaimHook` melalui `hio_exec::try_register_reclaim`, dan tick kumpul semula setiap saat eksekutor kemudian memanggil `on_reclaim` untuk membebaskan arena kosong. `is_reclaim_registered` melaporkan hasil pendaftaran; apabila belum memasuki konteks, kolam kekal tidak didaftarkan, boleh membina kolam sebelum kitaran pemulaan. `trim_idle_rss(now_ns)` mencetuskan aliran kumpul semula yang sama secara manual apabila kolam sudah wujud, kolam yang belum dicipta tidak akan dicipta dengan sebab ini; `NetBufPool` membatalkan pendaftaran hook semasa pemusnahan.
- Pemegang tak terikat linear: `Unbound<D>` membungkus `NetDriver::UnboundSock`, menyimpan `Domain` dan `SockType`, dipindah mengikut nilai merentasi benang. `adopt` memakamkan pemegang dan memanggil `NetDriver::sock_adopt` pada teras sasaran, jadi peneles yang sama tidak boleh didaftarkan dua kali. `SockOpt` ialah pembina boleh disalin bagi `SockCfg`, menyediakan `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` dan `with_v6_only`. `NetCore<D>` menggunakan dua `Rc` untuk berkongsi pendorong dan kolam, `clone` hanya meningkatkan kiraan rujukan.
- Copelan rendah dan tanpa penyegerakan benang: crate ini selain `thiserror` hanya bergantung kepada `hio_trait`, `hio_buf` dan `hio_exec`, tidak bergantung kepada `hio_sync`, `hio_dns` atau crate protokol. `NetBufPool` menggunakan `PhantomData<*mut ()>` untuk mengekalkan `!Send + !Sync`, `NetCore<D>` mewarisi kekangan yang sama melalui `Rc<NetBufPool<D>>` di dalamnya; merentasi benang hanya pemilikan `Unbound<D>` yang dipindah. Status dalam kolam disusun oleh `Rc`, `Cell` dan `RefCell`, tiada arahan atomik dan kunci.

## Struktur modul

- `src/lib.rs`: penyataan modul, dokumentasi peringkat crate, kekangan lint global dan pengeksportan semula akar crate.
- `src/error.rs`: cabang kegagalan `NetError`, nama alias `Result<T>` dan penukaran kepada `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` dan semua pelaksanaan sumber alamat.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` dan `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` dan `NetCore<D>`.
- `examples/net_base.rs`: demonstrasi lengkap penguraian alamat, kolam buffer malas dan soket tak terikat.

## Contoh penggunaan

Contoh lengkap boleh dilaksanakan di bawah sepadan dengan `examples/net_base.rs`:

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

## Latar belakang reka bentuk

`ToSocketAddrs` dalam pustaka standard menyerahkan teks kepada penguraian nama domain, yang mungkin mengalokasikan, mungkin menghalang, dan mengikat penguraian nombor dengan penguraian nama pada laluan yang sama. `hio_net` hanya mengendalikan alamat nombor: teks diserahkan secara in-place kepada `SocketAddr::parse`, rentetan nama domain diserahkan kepada `hio_dns` di lapisan atas. `ToSockAddr` menggunakan trait untuk menyatukan sumber seperti teks, `SocketAddr`, tupel alamat dan port serta tatasusunan; kod protokol tidak perlu membezakan jenis sumber yang diberikan oleh pemanggil; `SingleAddrIter` membenarkan hasil tunggal juga dikembalikan dalam bentuk pengulang, tanpa perlu dikotakkan atau dialokasikan `Vec`.

Pilihan kolam buffer bergantung kepada sama ada sambungan benar-benar menggunakan penerimaan kendali. Program yang hanya menghantar dan menerima soket biasa tidak memerlukan kolam pendorong, dan program yang hanya melakukan sedikit penguraian protokol juga tidak memerlukan arena besar. Dua `OnceCell` menangguhkan waktu penciptaan kepada pinjaman pertama; `NetBufPool::new` sendiri tidak menghasilkan alokasi tumpukan, `NetCore::new` hanya mengalokasikan satu `Rc` untuk pemegang berkongsi; hasil kegagalan `driver_pool` tidak ditulis ke dalam slot, mengelakkan kesilapan sekelip mata menjadikan kolam tidak boleh digunakan secara kekal. Kolam pendorong dialokasikan oleh backend mengikut bilangan blok tetap, kolam tempatan memetakan arena mengikut kelas saiz, kedua-duanya mempunyai kegunaan berbeza, jadi tidak mencetuskan satu sama lain.

Arena berkembang semasa lonjakan trafik, dan selepas lonjakan tamat, blok kosong masih menduduki halaman petuaan. Setiap teras telah mempunyai tick kumpul semula eksekutor; kolam hanya perlu didaftarkan sebagai `ReclaimHook`, tidak perlu membawa pengangka atau benang latar; grain satu saat sudah cukup untuk mengumpulkan semula memori kosong tanpa menjadikan kumpul semula itu sendiri sebagai beban. Kumpul semula digantung pada eksekutor, bukan pada kolam: penentuan kosong mempunyai sumber jam yang seragam, kolam sendiri tidak perlu memegang pengangka, dan tidak perlu mengandaikan ia berada dalam mana-mana kitaran berjalan.

Peneles soket hanya boleh didaftarkan sekali; `Unbound` menggunakan `adopt` gaya pengorbanan untuk menulis kekangan ini ke dalam sistem jenis: pemegang dipindah mengikut nilai, selepas diambil alih nilai asal tidak lagi wujud. Status kolam dimiliki teras tunggal; `!Send + !Sync` pada `NetBufPool` menjadikan perkongsian merentasi benang ralat kompilasi; merentasi teras hanya memindah `Unbound`, pemegang asal yang dipegangnya ialah `Send`. Dengan ini tiada kiraan atomik atau kunci diperlukan; ketepatan dijamin oleh pemilikan, bukan primitif penyegerakan.
