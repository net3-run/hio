# hio_idle

Lapisan pemantauan berbatch sambungan TCP kosong bertumpat tinggi hio, yang mengurangkan menunggu kosong bagi sambungan panjang berlimpah daripada "satu tugas asinkron bagi setiap sambungan" kepada satu set jadual berhalaman dan penggiliran berbilang OS pada skala batch.

Laluan panas `TcpStream` bagi sambungan sibuk biasa sama sekali tidak memperkenalkan sebarang pintu gerbang ciri atau tambahan bait; hanya selepas sambungan senyap dipindahkan ke `IdleTcpSet<D, T>`, soket natif dan meta data `T` inline pilihan disimpan dalam paket berhalaman, dan menyokong laluan pantas bingkai pendek `try_recv` / `try_send` / `rearm` tanpa pembongkaran dan tanpa alokasi tugas.

## Perbandingan pengujian memori sebenar

Menggunakan set proses terasing bebas [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (termasuk statistik heap global `CountingAlloc` dan persampelan RSS OS, semua semasa pengendalian mengesahkan ringkas XOR gema dua hala yang sama):

Linux x86_64 (`sea` Ubuntu, 20,000 sambungan kosong, 8 port pendengaran):

| Model pengendalian | Tambah heap kosong (KiB) | Tambah heap puncak (KiB) | Penggunaan heap setiap sambungan (B) | Tambah RSS kosong (KiB) | Pulang heap bila semua ditutup |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (tugas setiap sambungan + penimbal 4 KiB) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (`readable` tanpa penimbal setiap sambungan) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (tugas tanpa penimbal setiap sambungan) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`, tanpa tugas setiap sambungan)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (mesin tempatan, 2,000 sambungan kosong, 8 port pendengaran):

| Model pengendalian | Tambah heap kosong (KiB) | Tambah heap puncak (KiB) | Penggunaan heap setiap sambungan (B) | Tambah RSS kosong (KiB) | Pulang heap bila semua ditutup |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

Pada skala 20,000 sambungan, heap kosong ruang pengguna `hio-idle` hanyalah 1/305 daripada `tokio-buf` dan 1/48 daripada `tokio-readable`; selepas puncak banjir kembali ke keadaan kosong statik, lebih daripada 98% memori heap sementara dibebaskan.

## Reka bentuk teras

- Storan slot padat: `ParkedUnix<()>` tetap 8 bait, `ParkedWin<()>` tidak melebihi 40 bait; bergantung pada `[MaybeUninit<T>; 64]` tanpa pembeda dan pemulangan semula lubang `hole_li` $O(1)$ daripada `PagedGenSlab<T>`, selepas pengparkiran berbatch sambungan, bingkai tugas atau penimbal penerimaan tidak dikekalkan.
- Linux (`epoll_ctl_mod`): menggunakan penerangan `epoll` terbina dalam bersama `EPOLLONESHOT`, `clear_read_ready` hanya mencetuskan pengurasan kedua apabila memang mengosongkan bit sedia yang ditimbal; laluan utama `io_uring` dan `epoll` bagi sambungan biasa tiada perubahan, tiada pemeriksaan.
- macOS (pemasangan semula `EV_ONESHOT` di bawa): `kqueue` terbina dalam didaftarkan sebagai satu pencetus, bila acara mencetuskan ia akan dilepaskan secara automatik dalam teras; perubahan `rearm` dijadualkan dalam batch dan dihantar sekali pada pengambilan `kevent64` pusingan seterusnya, pada `close` secara langsung menutup fd untuk menjimatkan panggilan sistem `EV_DELETE`.
- Windows (`WakePage` selaras 512 bait + penjajagan hidup sifar bait): menggunakan `WSARecv` sifar bait tanpa penimbal IOCP (`ZeroRecvArm` / `ZeroRecvOwner`), tidak mengunci kolam memori bukan berhalaman; setiap 64 slot berkongsi satu `WakePage` selaras 512 bait, `RawWaker` mengikut penjejakan penunjuk ketat menyekat 9 bit rendah untuk sampai terus ke alamat asas halaman dan memeriksa generasi, menghapuskan `Waker` tergantung dan ABA.
- Laluan pantas inline: `try_recv`, `try_send`, `rearm` secara langsung menjalankan hantar terima tanpa halangan dan pemasangan semula pada tempat di slot parkir; balasan permintaan pendek tidak mencetuskan pembongkaran, pengambilan semula, dan pendaftaran semula.
- Pembalikan aras halaman: selepas `close` atau `unpark` mengosongkan seluruh halaman, panggil `reclaim_idle()` untuk secara serentak membebaskan halaman `Slab` yang kosong sepenuhnya dan `WakePageHandle` Windows kepada allocator.

## Pintu gerbang ciri

- Binaan lalai: hanya mengompilasi platform host semasa dan sokongan `PagedGenSlab`.
- `mock`: mengaktifkan backend memori pasti `MockIdleSet`, untuk penggunaan ujian tanpa teras dan contoh antara platform.

## Susun atur fail

- `src/lib.rs`: kontrak `IdleKey`, `IdleEvent`, `IdlePollDriver` dan laluan masuk seragam `IdleTcpSet<D, T>`.
- `src/unix.rs`: `ParkedUnix<T>` 8 bait yang dikongsi Linux dan macOS, bit keadaan dan gelung utama `UnixPoller`.
- `src/linux.rs`: `LinuxIdleSet<T>` berdasarkan `epoll` tersarang.
- `src/macos.rs`: `MacIdleSet<T>` berdasarkan `EV_ONESHOT` dan barisan bawa berbatch.
- `src/windows.rs`: `WakePage` selaras 512B, pengawal pembatalan `ZeroRecvOwner` dan `WinIdleSet<T>`.
- `src/mock.rs`: `MockIdleSet<T>` di bawah ciri `mock`.
- `examples/basic.rs`: contoh boleh laksana sepenuhnya untuk parkir, menunggu sedia, bacaan pembongkaran dan kitaran semula halaman.

## Penggunaan dan antara muka

Contoh boleh laksana sepenuhnya di bawah sepadan dengan `examples/basic.rs`:

```rust
//! Contoh minimum untuk memarkir sambungan TCP kosong ke `IdleTcpSet`.

use std::{net::SocketAddr, rc::Rc};

use hio_exec::{Executor, spawn_local, yield_now};
use hio_idle::{IdleEvent, IdleKey, idle_set};
use hio_mock::MockDriver;
use hio_net::{NetCore, Unbound};
use hio_tcp::TcpStream;
use hio_trait::{
  AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, NetDriver, SockCfg, SockType, TcpDriver,
};

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let core = NetCore::new(driver);

  exec.block_on(async move {
    let listener = {
      let unbound = core
        .driver()
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open listener");
      let sock = core.driver().sock_adopt(unbound).expect("adopt listener");
      let addr: SocketAddr = "127.0.0.1:0".parse().expect("loopback");
      core.driver().tcp_bind(&sock, addr).expect("bind");
      core.driver().tcp_listen(&sock, 16).expect("listen");
      sock
    };
    let addr = core.driver().tcp_local_addr(&listener).expect("local addr");

    let mut client = TcpStream::connect(core.clone(), addr)
      .await
      .expect("connect");
    let (raw, _) = core
      .driver()
      .tcp_accept_unbound(&listener)
      .await
      .expect("accept");
    let server = TcpStream::from_unbound(core.clone(), Unbound::from_raw(raw)).expect("adopt");

    let mut set = idle_set(core).expect("idle set");
    let key = set.park(server).map_err(|(_, err)| err).expect("park");

    let waiter = spawn_local(async move {
      let mut out = [IdleEvent {
        key: IdleKey::from_u64(0),
        hup: false,
      }; 4];
      let cnt = set.wait_ready(&mut out).await.expect("wait_ready");
      assert_eq!(cnt, 1);
      assert_eq!(out[0].key, key);
      let mut sock = set.unpark(out[0].key).expect("unpark");
      let (res, buf) = sock.read(vec![0u8; 4]).await;
      let n = res.expect("read");
      assert_eq!(&buf[..n], b"hi");
      set.reclaim_idle();
    });

    yield_now().await;
    let (res, _) = client.write(b"hi".to_vec()).await;
    res.expect("write");
    waiter.await.expect("join");
  });
}
```
