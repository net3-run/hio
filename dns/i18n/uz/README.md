[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio ning DNS resulyutsiya qatlami. U bitta yadroli asinxron runtime ichida domen nomlarini so'rovlashni bajaradi va `getaddrinfo` kabi sinxron bloklashuvchi chaqiruvlarni endi potok havzasiga tashlamaydi. Soketlar [hio_net](https://docs.rs/hio_net) da, qabul-yuborish haydovchi shartnomasi esa [hio_trait](https://docs.rs/hio_trait) da.

So'rov paketlari o'zgarmas stak buferiga yoziladi, javoblar bir xil paket ustida joyida tahlil qilinadi; natijalar TTL asosida yadro ichida keshga saqlanadi, bir xil nomdagi parallel so'rovlar faqat bitta tarmoq paketi yuboradi. Ikki to'plamli domenlar RFC 8305 bo'yicha `A` va `AAAA` ni parallel tahlil qiladi, so'ng almashinuvchi manzil ro'yxati bilan ulanishni yarishda o'rnatadi.

## Asosiy xususiyatlar

- Heap'da yig'ishtirmas kodlash/dekodlash: `encode_query` savolni 512 baytli stak massiviga yozadi, `decode_reply` javobni joyida o'qiydi. Siqilgan ko'rsatkichlar faqat qat'iy orqaga sakrashga ruxsat etiladi; sakrashlar soni, maqsad chegaralari va nom uzunligi yuqori chegaraga ega. Xavfli aylanma ko'rsatkichlar uchun `PointerLoop` yoki `MalformedPkt` qaytadi.
- Ixcham TTL keshi: o'zgarmas yuqori chegarali ikki zanjirli LRU, slotlar bo'sh zanjirli ro'yxatdan qayta ishlatiladi, kesh chegaraga yetgach o'smaydi. Har bir yozuv mutlaqo muddati o'tish vaqtini yozib oladi, 1 Hz to'plash iligi muddati o'tgan yozuvlarni tozalaydi.
- Yo'ldagi so'rovlarni birlashtirish: bir xil `(domen, tur)` parallel so'rovlari bitta `Notify` ni baham ko'radi, faqat birinchi chaqiruvchi tarmoqqa murojaat qiladi, qolganlari uyg'onilgach bir xil natijani o'qiydi. Lider bekor qilinganda ham vaqt tugashi natijasi e'lon qilinadi, keyin kelganlar doimiy so'ragan qolmaydi.
- Ikki to'plamli yarish: avval bir vaqtda `AAAA` va `A` so'rovlantiriladi, muvaffaqiyatli oila darhol ishlatiladi; `A` avval muvaffaqiyatga erishganda boshqa oila 50 millisekund ta'qib vaqti oladi, bir oila muvaffaqiyatsiz yoki bo'sh bo'lganda ikkinchi oila o'z so'rov vaqt tugashigacha kutishni davom ettiradi, bitta oila muvaffaqiyatsizligi tufayli oldin tashlab yuborilmaydi. Ulanish o'rnatishda manzillar IPv6, IPv4 almashinuv tartibida saralanadi, 250 millisekund oralik bilan urinmalar boshlanadi; yagona yo'ldagi urinma muvaffaqiyatsiz bo'lganda darhol keyingi manzil boshlanadi, birinchi muvaffaqiyatli ulanish barcha mag'lub vazifalarni bekor qilib, ularning soketlarini qayta yig'adi.
- UDP va TCP ikkita yo'l: oddiy javoblar UDP orqali o'tadi; `tcp` xususiyati yoqilgan va haydovchi `TcpDriver` ni amalga oshirganda, kesilgan belgisi bor javoblar avtomatik ravishda ikki bayt uzunlik prefiksi bilan TCP so'roviga o'tkaziladi.
- Tizim sozlamalari: `load_system_cfg` `/etc/resolv.conf` va `/etc/hosts` ni o'qiydi. Fayllar topilmasa `127.0.0.1:53` va bo'sh xost jadvaliga qaytadi; sandbox va Miri muhitlarda xatti-harjat o'zgarishsiz saqlanadi.

## Modul tuzilmasi

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` va siqilgan ko'rsatkichlar himoyasi.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` va `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU slot jadvali va yo'ldagi so'rovlarni birlashtirish.
- `src/resolver.rs`: `Resolver` — xost jadvali, kesh, UDP so'rovlari va TCP zaxira yo'liga javobgar.
- `src/eyeball.rs`: Manzil almashinuvi, ikki to'plamli tahlil yarishi va ulanish yarishi.
- `examples/dns_resolve.rs`: Tahlil, manzil almashinuvi va yarishning to'liq namoyishi.

## Ishlatish namunalari

Quyidagi to'liq ishlaydigan namunalar `examples/dns_resolve.rs` ga mos:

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

## Resulyutsiya interfeysi

`Resolver::resolve` xost jadvali, TTL keshi, yo'lda birlashtirish va UDP so'rovlari tartibida qiymat oladi, so'ralgan turdagi manzil ro'yxatini qaytaradi. Domen nomlari bir xil kichik harflarga o'zgartiriladi va oxirgi nuqta olib tashlanadi; IP literal o'zi qaytariladi.

`Resolver::resolve_auto` `tcp` xususiyati yoqilganda mavjud. U avval xuddi shu UDP yo'lini o'taydi, kesilgan belgi qabul qilinsa avtomatik TCP so'rovg'a o'tadi va to'liq natijani bir xil keshga yozadi.

`connect_happy` ham `Resolver::resolve_auto` orqali ikki to'plamli manzillarni tahlil qiladi, shuning uchun kesilgan UDP javoblar avval TCP orqali to'ldiriladi, so'ng ulanish yarishiga kiradi.

`Resolver::new` tizim soati va standart keshdan foydalanadi; `Resolver::with_cache` maxsus keshni qabul qiladi, test yoki mavjud natijalarni baham ko'rish uchun qulay.

## Kodlash/dekodlash interfeysi

`QType` `A` yoki `AAAA` ni ifodalaydi. `encode_query` chaqiruvchi 512 baytli massivida bitta rekursiv so'rov yozadi va uzunlikni qaytaradi; `decode_reply` tranzaksiya raqami, javob bitlari va siqilgan ko'rsatkichlarni tekshiradi, kesilgan belgi, minimal TTL va manzil yozuvlarini ajratib oladi.

## Sozlamalar interfeysi

`DnsCfg` nom serverlari ro'yxati, xost jadvali, yagona so'rov vaqt tugashi va takror raundlarini saqlaydi. Standart vaqt tugashi 250 millisekund, takror ikki raund.

`parse_resolv_conf` va `parse_host_file` sof matn tahlil funksiyalari bo'lib, fayl tizimiga murojaat qilmaydi. `load_system_cfg` platforma fayllarini o'qib sozlamalarni to'ldiradi; fayllar mavjud bo'lmasa loopback server va bo'sh xost jadvali saqlanadi.

## Kesh interfeysi

`DnsCache` `QueryKey` ni kalit sifatida manzil ro'yxatini saqlaydi. `insert` sekund darajasidagi TTL bilan yozadi, `get` o'qib LRU tartibni yangilaydi, `evict_expired` muddati o'tgan yozuvlarni darhol tozalaydi. Kesh yaratilganda agar allaqachon yadro kontekstiga kirilgan bo'lsa, 1 Hz to'plash iligi avtomatik ro'yxatdan o'tkaziladi.

## Yarish interfeysi

`interleave_addr_li` IPv6 va IPv4 almashinuv tartibida maqsad manzil ro'yxatini hosil qiladi.

`race_resolve` ikki oila manzillarni parallel tahlil qiladi, birinchi kelgan oila darhol ishlatiladi, ikkinchi oila 50 millisekund ta'qib vaqti oladi.

`race_connect` berilgan oralik bilan ulanish urinmalarini navbat bilan boshlaydi, birinchi muvaffaqiyatli natija qaytgach qolgan vazifalarni bekor qiladi.

`connect_happy` `tcp` xususiyati yoqilganda mavjud; tahlil, manzil almashinuvi va ulanish yarishini bitta chaqiruvga birlashtiradi, g'olib oqim va qarshi tomon manzilini qaytaradi.
