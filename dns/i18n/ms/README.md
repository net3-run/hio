[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Lapisan penyelesaian DNS untuk hio. Ia menyelesaikan pertanyaan nama domain dalam runtime asinkron teras tunggal, tanpa lagi melabuhkan pemanggilan blok bersepadu seperti `getaddrinfo` ke dalam kumpulan benang. Soket diperoleh daripada [hio_net](https://docs.rs/hio_net), dan kontrak pemacu penghantaran/penerimaan diperoleh daripada [hio_trait](https://docs.rs/hio_trait).

Pakej pertanyaan ditulis ke dalam penyangga stak tetap, dan respons dianalisis pada pakej asal; hasil penguraian disimpan dalam cache mengikut TTL di dalam teras, dan pertanyaan serentak dengan nama yang sama hanya menghantar satu pakej rangkaian. Nama domain dwi-stak diurai secara selari mengikut RFC 8305 untuk `A` dan `AAAA`, kemudian senarai alamat berselang digunakan untuk lumba penubuhan sambungan.

## Ciri-ciri teras

- Pengekodan dan penguraian tanpa penyambungan tumpuan: `encode_query` menulis soalan ke dalam pakej stak 512 bait, `decode_reply` membaca respons secara setempat. Penunjuk mampat hanya membenarkan lompatan ke belakang secara ketat, bilangan lompatan, sempadan sasaran dan panjang nama mempunyai had, dan penunjuk kitaran jahat akan menghasilkan `PointerLoop` atau `MalformedPkt`.
- Cache TTL padat: LRU berantai berkembar dengan had tetap, slot dikitar semula daripada senarai pautan kosong, cache tidak lagi membesar setelah mencapai had. Setiap entri merakam masa tamat tempoh mutlak, dan hook pembuangan 1 Hz akan membersihkan entri yang telah tamat.
- Penyatuan pertanyaan dalam proses: pertanyaan serentak dengan `(nama_domain, jenis)` yang sama berkongsi satu `Notify`, hanya pemanggil pertama yang mengakses rangkaian, manakala pemanggil yang lain membaca hasil yang sama selepas dibangunkan. Apabila pemimpin dibatalkan, hasil tamat masa juga akan diterbitkan, dan pemanggil kemudian tidak akan tersangkut secara kekal.
- Lumba dwi-stak: tanya `AAAA` dan `A` secara serentak, kumpulan yang berjaya digunakan serta-merta; jika `A` berjaya terlebih dahulu, kumpulan lain mendapat masa susulan 50 milisaat, jika satu kumpulan gagal atau kosong, kumpulan lain terus menunggu sehingga tamat masa pertanyaan sendiri, tidak akan berputus asa terlalu awal disebabkan kegagalan satu kumpulan. Semasa penubuhan sambungan, disusun secara berselang mengikut IPv6, IPv4, dengan selang 250 milisaat untuk memulakan percubaan; apabila percubaan dalam proses yang tunggal gagal, alamat seterusnya dipulakan serta-merta, sambungan pertama yang berjaya akan membatalkan semua tugas yang kalah dan memulihkan soketnya.
- Dua laluan UDP dan TCP: respons biasa menggunakan UDP; apabila ciri `tcp` diaktifkan dan pemacu mengimplementasikan `TcpDriver`, respons dengan tanda pemotongan secara automatik diubah kepada pertanyaan TCP dengan prefix panjang dua bait.
- Konfigurasi sistem: `load_system_cfg` membaca `/etc/resolv.conf` dan `/etc/hosts`. Apabila fail tidak dijumpai, jatuh ke `127.0.0.1:53` dan jadual host kosong, kelakuan konsisten dalam persekitaran kotak pasir dan Miri.

## Struktur modul

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` dan perlindungan penunjuk mampat.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` dan `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, jadual slot LRU dan penyatuan pertanyaan dalam proses.
- `src/resolver.rs`: `Resolver`, bertanggungjawab atas jadual host, cache, pertanyaan UDP dan penarikan balik TCP.
- `src/eyeball.rs`: penyelang-selangan alamat, lumba penguraian dwi-stak dan lumba penubuhan sambungan.
- `examples/dns_resolve.rs`: demonstrasi lengkap penguraian, penyelang-selangan alamat dan lumba.

## Contoh penggunaan

Contoh lengkap boleh jalankan di bawah sepadan dengan `examples/dns_resolve.rs`:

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

## Antara muka penguraian

`Resolver::resolve` mengambil nilai mengikut urutan jadual host, cache TTL, penyatuan dalam proses, dan pertanyaan UDP, dan mengembalikan senarai alamat jenis yang diminta. Nama domain secara seragam ditukar kepada huruf kecil dan titik akhir dibuang; literal IP secara langsung mengembalikan dirinya.

`Resolver::resolve_auto` boleh digunakan apabila ciri `tcp` diaktifkan. Ia terlebih dahulu mengikuti laluan UDP yang sama, selepas menerima tanda pemotongan secara automatik beralih kepada pertanyaan TCP, dan menulis hasil penuh ke cache yang sama.

`connect_happy` juga menguraikan alamat dwi-stak melalui `Resolver::resolve_auto`, oleh itu respons UDP yang terpotong akan terlebih dahulu dilengkapi melalui TCP, kemudian masuk ke lumba penubuhan sambungan.

`Resolver::new` menggunakan jam sistem dan cache lalai; `Resolver::with_cache` menerima cache tersuai, memudahkan pengujian atau perkongsian hasil sedia ada.

## Antara muka pengekodan dan penguraian

`QType` mewakili `A` atau `AAAA`. `encode_query` menulis satu pertanyaan rekursif ke dalam pakej 512 bait pemanggil dan mengembalikan panjang; `decode_reply` mengesahkan nombor urusan, bit respons dan penunjuk mampat, mengekstrak tanda pemotongan, TTL minimum dan rekod alamat.

## Antara muka konfigurasi

`DnsCfg` menyimpan senarai pelayan nama, jadual host, tamat masa sekali dan bilangan pusingan cuba lagi. Tamat masa lalai 250 milisaat, cuba lagi dua pusingan.

`parse_resolv_conf` dan `parse_host_file` adalah fungsi penguraian teks tulen, tidak mengakses sistem fail. `load_system_cfg` membaca fail platform dan mengisi konfigurasi; apabila fail tidak wujud, pelayan gelung kembali dan jadual host kosong dipertahankan.

## Antara muka cache

`DnsCache` menyimpan senarai alamat dengan `QueryKey` sebagai kekunci. `insert` menulis mengikut TTL pada tahap saat, `get` membaca dan mengemas kini urutan LRU, `evict_expired` membersihkan entri yang tamat serta-merta. Apabila cache dicipta dan telah berada dalam konteks teras, hook pembuangan 1 Hz akan didaftarkan secara automatik.

## Antara muka lumba

`interleave_addr_li` menghasilkan senarai alamat sasaran secara berselang mengikut IPv6, IPv4.

`race_resolve` menguraikan dua keluarga alamat secara selari, keluarga yang tiba terlebih dahulu digunakan serta-merta, keluarga lain mendapat masa susulan 50 milisaat.

`race_connect` memulakan percubaan sambungan satu demi satu mengikut selang yang diberi, setelah keputusan pertama berjaya dikembalikan, tugas yang lain dibatalkan.

`connect_happy` boleh digunakan apabila ciri `tcp` diaktifkan, menyepadukan penguraian, penyelang-selangan alamat dan lumba penubuhan sambungan dalam satu panggilan, mengembalikan aliran pemenang dan alamat hujung lawan.
