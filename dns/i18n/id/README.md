[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Lapisan resolusi DNS dari hio. Ia menyelesaikan kueri nama domain di dalam runtime asinkron single-core, tanpa lagi melempar pemanggilan blocking sinkron seperti `getaddrinfo` ke thread pool. Socket berasal dari [hio_net](https://docs.rs/hio_net), kontrak driver I/O berasal dari [hio_trait](https://docs.rs/hio_trait).

Paket kueri ditulis ke buffer stack tetap, respons diparsing di tempat pada paket aslinya; hasil parsing di-cache menurut TTL di dalam core, kueri konkuren dengan nama yang sama hanya mengirim satu paket jaringan. Domain dual-stack diparsing paralel `A` dan `AAAA` sesuai RFC 8305, lalu daftar alamat yang di-interleave digunakan untuk racing koneksi.

## Fitur Inti

- Enkoding/dekoding tanpa penyusunan heap: `encode_query` menulis pertanyaan ke array stack 512 byte, `decode_reply` membaca respons di tempat. Pointer kompresi hanya boleh melompat ke belakang secara ketat; jumlah lompatan, batas target, dan panjang nama semuanya dibatasi, pointer loop yang jahat akan menghasilkan `PointerLoop` 或 `MalformedPkt`.
- Cache TTL ringkas: LRU doubly-linked dengan kapasitas tetap, slot di-reuse dari free list, cache tidak bertambah setelah mencapai batas. Setiap entri merekam waktu kedaluwarsa absolut, hook reclamation 1 Hz akan menghapus entri yang sudah kedaluwarsa.
- Penggabungan kueri in-flight: kueri konkuren untuk `(domain, tipe)` yang sama berbagi satu `Notify`, hanya pemanggil pertama yang mengakses jaringan, pemanggil lainnya membaca hasil yang sama setelah diwakeup. Ketika leader dibatalkan, hasil timeout tetap dipublikasikan sehingga pemanggil kemudian tidak akan menggantung selamanya.
- Racing dual-stack: kueri `AAAA` dan `A` dilakukan secara bersamaan, keluarga yang berhasil lebih dulu langsung digunakan; jika `A` berhasil lebih dulu, keluarga lain mendapat waktu mengejar 50 milidetik, jika satu keluarga gagal atau kosong, keluarga lain tetap menunggu hingga timeout kuerinya sendiri, tidak akan menyerah lebih awal karena satu keluarga gagal. Saat koneksi, alamat diurutkan selang-selang IPv6 dan IPv4, dengan interval 250 milidetik untuk memulai percobaan; jika satu-satunya percobaan in-flight gagal, alamat berikutnya langsung dimulai, koneksi pertama yang berhasil akan membatalkan semua tugas yang kalah dan mereclaim socket-nya.
- Dua jalur UDP dan TCP: respons biasa lewat UDP; ketika fitur `tcp` diaktifkan dan driver mengimplementasikan `TcpDriver`, respons 截断标志的响应自动改为两字节长度前缀的 TCP 查询.
- Konfigurasi sistem: `load_system_cfg` membaca `/etc/resolv.conf` dan `/etc/hosts`. Jika file tidak ada, fallback ke `127.0.0.1:53` dan tabel host kosong, perilaku konsisten di lingkungan sandbox dan Miri.

## Struktur Modul

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply`, dan perlindungan pointer kompresi.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file`, dan `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, tabel slot LRU, dan penggabungan kueri in-flight.
- `src/resolver.rs`: `Resolver`, menangani tabel host, cache, kueri UDP, dan fallback TCP.
- `src/eyeball.rs`: interleaving alamat, racing resolusi dual-stack, dan racing koneksi.
- `examples/dns_resolve.rs`: demo lengkap resolusi, interleaving alamat, dan racing.

## Contoh Penggunaan

Berikut contoh lengkap yang dapat dieksekusi, sesuai dengan `examples/dns_resolve.rs`:

```rust
//! Resolves one dual-stack name and races the resulting addresses.
//!
//! The program runs on the deterministic in-memory backend: a task plays the
//! name server, the resolver sends real datagrams through the mock fabric and
//! the executor advances the simulated clock. The printed address order is
//! therefore identical on every platform.
//!
//! With `--features tcp` the example also resolves and connects through
//! [`hio_dns::connect_happy`], which retries a truncated UDP reply over TCP and
//! then applies the same connection race.

use std::{
  error::Error,
  io,
  net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut};
#[cfg(feature = "tcp")]
use hio_dns::connect_happy;
use hio_dns::{DnsCfg, MAX_PKT_LEN, QType, Resolver, interleave_addr_li, race_connect, reply_flag};
use hio_exec::Executor;
use hio_mock::{MockDriver, MockSock};
use hio_net::{NetCore, SockOpt};
use hio_trait::{Domain, DriverCfg, SockType, TcpDriver, UdpDriver};

/// Port the example connects to.
const PORT: u16 = 8080;
/// TTL of every answer the example server returns.
const TTL: u32 = 60;

/// Opens and adopts one unbound stream socket.
fn open_stream(core: &NetCore<MockDriver>) -> io::Result<MockSock> {
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &SockOpt::new())?;
  unbound.adopt(core.driver())
}

/// Binds one datagram socket on an ephemeral loopback port.
fn bind_udp(core: &NetCore<MockDriver>) -> io::Result<(MockSock, SocketAddr)> {
  let unbound = core.open_unbound(Domain::V4, SockType::Dgram, &SockOpt::new())?;
  let sock = unbound.adopt(core.driver())?;
  core
    .driver()
    .udp_bind(&sock, SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))?;
  let local = core.driver().udp_local_addr(&sock)?;
  Ok((sock, local))
}

/// Echoes the question of `query` with one loopback answer.
fn reply_pkt(query: &[u8], ip: IpAddr) -> Vec<u8> {
  let mut out = query.to_vec();
  out[2..4].copy_from_slice(&reply_flag(false, 0).to_be_bytes());
  out[6..8].copy_from_slice(&1u16.to_be_bytes());
  out[8..12].fill(0);
  let qtype_off = query.len() - 4;
  let qtype = u16::from_be_bytes([query[qtype_off], query[qtype_off + 1]]);
  out.extend_from_slice(&[0xC0, 0x0C]);
  out.extend_from_slice(&qtype.to_be_bytes());
  out.extend_from_slice(&1u16.to_be_bytes());
  out.extend_from_slice(&TTL.to_be_bytes());
  match ip {
    IpAddr::V4(v4) => {
      out.extend_from_slice(&4u16.to_be_bytes());
      out.extend_from_slice(&v4.octets());
    }
    IpAddr::V6(v6) => {
      out.extend_from_slice(&16u16.to_be_bytes());
      out.extend_from_slice(&v6.octets());
    }
  }
  out
}

/// Answers `A` with `127.0.0.1` and `AAAA` with `::1` until the loop is dropped.
async fn serve(driver: Rc<MockDriver>, sock: MockSock) {
  loop {
    let (res, buf) = driver
      .udp_recv_from(&sock, LocalBufMut::with_cap(MAX_PKT_LEN))
      .await;
    let Ok((n, src)) = res else {
      continue;
    };
    let query = &buf.as_slice()[..n];
    let qtype_off = query.len() - 4;
    let qtype = u16::from_be_bytes([query[qtype_off], query[qtype_off + 1]]);
    let ip = if qtype == QType::Aaaa.code() {
      IpAddr::V6(Ipv6Addr::LOCALHOST)
    } else {
      IpAddr::V4(Ipv4Addr::LOCALHOST)
    };
    let pkt = reply_pkt(query, ip);
    let _ = driver
      .udp_send_to(&sock, LocalBuf::copy_from_slice(&pkt), src)
      .await;
  }
}

fn main() -> Result<(), Box<dyn Error>> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (server, nameserver) = bind_udp(&core)?;
  let _server_task = exec.spawn(serve(Rc::clone(&driver), server));

  let cfg = DnsCfg::new()
    .with_nameserver_li(vec![nameserver])
    .with_timeout(Duration::from_secs(5))
    .with_attempt_cnt(1);
  let resolver = Resolver::new(core.clone(), cfg);

  let listener = open_stream(&core)?;
  core
    .driver()
    .tcp_bind(&listener, SocketAddr::from((Ipv4Addr::LOCALHOST, PORT)))?;
  core.driver().tcp_listen(&listener, 16)?;

  exec.block_on(async {
    let v4_li = resolver.resolve("example.com", QType::A).await?;
    let v6_li = resolver.resolve("example.com", QType::Aaaa).await?;
    println!("A    {v4_li:?}");
    println!("AAAA {v6_li:?}");

    let addr_li = interleave_addr_li(&v6_li, &v4_li, PORT);
    println!("race {addr_li:?}");
    let dial_core = core.clone();
    let sock = race_connect(addr_li, Duration::from_millis(250), move |addr| {
      let core = dial_core.clone();
      async move {
        let unbound =
          core.open_unbound(Domain::from_addr(addr), SockType::Stream, &SockOpt::new())?;
        let sock = unbound.adopt(core.driver())?;
        core.driver().tcp_connect(&sock, addr).await?;
        Ok(sock)
      }
    })
    .await?;
    println!("connected {:?}", core.driver().tcp_peer_addr(&sock)?);
    drop(sock);

    #[cfg(feature = "tcp")]
    {
      let (sock, peer) = connect_happy(&resolver, "example.com", PORT).await?;
      println!("happy {peer:?}");
      drop(sock);
    }
    Ok::<(), Box<dyn Error>>(())
  })?;
  Ok(())
}
```

## Antarmuka Resolusi

`Resolver::resolve` mengambil nilai secara berurutan dari tabel host, cache TTL, penggabungan in-flight, dan kueri UDP, mengembalikan daftar alamat untuk tipe yang diminta. Nama domain dinormalisasi ke huruf kecil dan titik akhir dihapus; literal IP dikembalikan apa adanya.

`Resolver::resolve_auto` tersedia ketika fitur `tcp` diaktifkan. Ia mengikuti jalur UDP yang sama terlebih dahulu, setelah menerima flag truncation otomatis beralih ke kueri TCP, dan hasil lengkap ditulis ke cache yang sama.

`connect_happy` juga melalui `Resolver::resolve_auto` untuk resolving alamat dual-stack, sehingga respons UDP yang terpotong akan dilengkapi lewat TCP terlebih dahulu, lalu masuk ke racing koneksi.

`Resolver::new` menggunakan clock sistem dan cache default; `Resolver::with_cache` menerima cache kustom, memudahkan pengujian atau berbagi hasil yang sudah ada.

## Antarmuka Enkoding/Dekoding

`QType` merepresentasikan `A` atau `AAAA`. `encode_query` menulis satu kueri rekursif ke array 512 byte milik pemanggil dan mengembalikan panjangnya; `decode_reply` memvalidasi nomor transaksi, bit respons, dan pointer kompresi, lalu mengekstrak flag truncation, TTL minimum, dan rekaman alamat.

## Antarmuka Konfigurasi

`DnsCfg` menyimpan daftar nameserver, tabel host, timeout per kueri, dan jumlah ronde retry. Timeout default 250 milidetik, retry dua ronde.

`parse_resolv_conf` dan `parse_host_file` adalah fungsi parsing teks murni, tidak mengakses sistem file. `load_system_cfg` membaca file platform dan mengisi konfigurasi; jika file tidak ada, server loopback dan tabel host kosong tetap dipertahankan.

## Antarmuka Cache

`DnsCache` menyimpan daftar alamat dengan `QueryKey` sebagai kunci. `insert` menulis dengan TTL dalam detik, `get` membaca dan menyegarkan urutan LRU, `evict_expired` segera membersihkan entri yang kedaluwarsa. Saat cache dibuat dan sudah berada dalam konteks core, hook reclamation 1 Hz akan didaftarkan secara otomatis.

## Antarmuka Racing

`interleave_addr_li` menghasilkan daftar alamat target secara selang-selang IPv6 dan IPv4.

`race_resolve` memarsing dua keluarga alamat secara paralel, keluarga yang tiba lebih dulu langsung digunakan, keluarga lain mendapat waktu mengejar 50 milidetik.

`race_connect` memulai percobaan koneksi satu per satu dengan interval yang ditentukan, setelah hasil pertama yang berhasil dikembalikan, tugas-tugas lainnya dibatalkan.

`connect_happy` tersedia ketika fitur `tcp` diaktifkan, menggabungkan resolusi, interleaving alamat, dan racing koneksi menjadi satu pemanggilan, mengembalikan stream pemenang dan alamat peer.
