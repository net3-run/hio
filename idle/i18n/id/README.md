# hio_idle

Lapisan pemantauan massal koneksi TCP idle berdensitas tinggi hio, yang mengonsolidasikan tunggu idle jutaan koneksi panjang dari "satu tugas asinkron per koneksi" menjadi satu set tabel berhalaman tunggal dengan multiplexing massal OS.

Path panas `TcpStream` untuk koneksi sibuk normal sama sekali tidak memperkenalkan gating fitur atau byte tambahan; hanya setelah koneksi senyap dipindahkan ke `IdleTcpSet<D, T>`, baru soket native dan metadata inline opsional `T` disimpan per halaman, dan mendukung path cepat frame pendek `try_recv` / `try_send` / `rearm` tanpa un-park dan tanpa alokasi tugas.

## Perbandingan Pengukuran Memori

Menggunakan suite proses terisolasi [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (termasuk statistik heap global `CountingAlloc` dan sampling RSS OS, seluruhnya memverifikasi ringkasan XOR echo dua arah yang sama saat runtime):

Linux x86_64 (`sea` Ubuntu, 20,000 koneksi idle, 8 port listening):

| Model Runtime | Peningkatan Heap Idle (KiB) | Peningkatan Heap Puncak (KiB) | Penggunaan Heap per Koneksi (B) | Peningkatan RSS Idle (KiB) | Pemulihan Heap Saat Semua Tutup |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (tugas per koneksi + buffer 4 KiB) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (`readable` tanpa buffer per koneksi) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (tugas tanpa buffer per koneksi) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`, tanpa tugas per koneksi)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (lokal, 2,000 koneksi idle, 8 port listening):

| Model Runtime | Peningkatan Heap Idle (KiB) | Peningkatan Heap Puncak (KiB) | Penggunaan Heap per Koneksi (B) | Peningkatan RSS Idle (KiB) | Pemulihan Heap Saat Semua Tutup |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

Pada skala 20,000 koneksi, heap idle user-space `hio-idle` hanya 1/305 dari `tokio-buf` dan 1/48 dari `tokio-readable`; setelah puncak lonjakan kembali ke idle statis, lebih dari 98% memori heap transien dilepaskan.

## Desain Inti

- Penyimpanan slot ringkas: `ParkedUnix<()>` tetap 8 byte, `ParkedWin<()>` tidak melebihi 40 byte; mengandalkan `[MaybeUninit<T>; 64]` tanpa diskriminan pada `PagedGenSlab<T>` dan reuse hole `hole_li` $O(1)$, setelah koneksi diparkir secara massal tidak ada frame tugas atau buffer receive yang dipertahankan.
- Linux (`epoll_ctl_mod`): menggunakan deskriptor `epoll` tertanam dengan `EPOLLONESHOT`; `clear_read_ready` hanya memicu pengosongan kedua jika memang bit siap ter-cache telah dibersihkan; path utama `io_uring` dan `epoll` untuk koneksi normal tanpa perubahan dan tanpa cabang.
- macOS (rearming piggyback `EV_ONESHOT`): pendaftaran `kqueue` tertanam sebagai satu kali trigger; saat event terpicu, kernel otomatis melepaskannya; perubahan `rearm` ditambahkan ke batch dan dikirimkan sekaligus pada putaran pengambilan `kevent64` berikutnya; saat `close`, fd langsung ditutup untuk menghemat sistem panggilan `EV_DELETE`.
- Windows (`WakePage` selaras 512 byte + probe nol-byte): memanfaatkan `WSARecv` nol-byte tanpa buffer IOCP (`ZeroRecvArm` / `ZeroRecvOwner`), tidak mengunci pool memori non-paging; setiap 64 slot berbagi satu blok `WakePage` selaras 512 byte; `RawWaker` melakukan tracing pointer ketat dengan masking 9 bit bawah untuk mencapai basis halaman langsung dan memverifikasi generasi, menghilangkan `Waker` dangkal dan ABA.
- Path cepat inline: `try_recv`, `try_send`, `rearm` secara langsung mengeksekusi kirim/terima non-blok dan rearming in-place di slot park; balasan untuk permintaan pendek tidak memicu un-park, pengambilan ulang, atau registrasi ulang.
- Pengembalian tingkat halaman: setelah `close` atau `unpark` mengosongkan seluruh halaman, panggil `reclaim_idle()` untuk secara sinkron melepaskan halaman `Slab` kosong penuh dan `WakePageHandle` Windows ke allocator.

## Gating Fitur

- Build default: hanya mengompilasi platform host saat ini dan dukungan `PagedGenSlab`.
- `mock`: mengaktifkan backend memori deterministik `MockIdleSet`, untuk pengujian dan contoh lintas platform tanpa kernel.

## Tata Letak File

- `src/lib.rs`: kontrak `IdleKey`, `IdleEvent`, `IdlePollDriver` dan titik masuk terpadu `IdleTcpSet<D, T>`.
- `src/unix.rs`: `ParkedUnix<T>` 8 byte yang dipakai bersama Linux dan macOS, bit status, dan loop utama `UnixPoller`.
- `src/linux.rs`: `LinuxIdleSet<T>` berbasis `epoll` bersarang.
- `src/macos.rs`: `MacIdleSet<T>` berbasis `EV_ONESHOT` dan antrean piggyback batch.
- `src/windows.rs`: `WakePage` selaras 512B, guard pembatalan `ZeroRecvOwner`, dan `WinIdleSet<T>`.
- `src/mock.rs`: `MockIdleSet<T>` di bawah fitur `mock`.
- `examples/basic.rs`: contoh lengkap yang dapat dijalankan mencakup parkir, tunggu siap, un-park baca, dan pemulihan halaman.

## Penggunaan dan Antarmuka

Berikut contoh lengkap yang dapat dijalankan sesuai `examples/basic.rs`:

```rust
//! Contoh minimal untuk memarkir koneksi TCP idle ke `IdleTcpSet`.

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
