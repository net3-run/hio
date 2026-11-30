[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio-ийн DNS загсварлалтын давхарга. Энэ нь нэг цасны асинхрон ажиллагааны орчинд домен нэрийн асуулгыг гүйцэтгэж, `getaddrinfo` зэрэг синхрон блоклогч дуудгыг хөлбөмбөгийн пул руу зөөвөрлөхгүй болсон. Сокетууд [hio_net](https://docs.rs/hio_net) дотроос, илгээх/хүлээн авах драйвэр гэрээ [hio_trait](https://docs.rs/hio_trait) дотроос гардаг.

Асуулгын мессежийг тогтсон стак буферт бичиж, хариуг анхны мессежин дээр загсвардаг; загсварсан үр дүнг TTL-ээр цэгэн дотор кэшлэж, ижил нэрийн параллель асуулгууд зөвхөн нэг нэтийн мессеж илгээнэ. Давхар стак доменүүдийг RFC 8305-ээр `A` ба `AAAA`-г параллель загсварч, дараа нь холилдсон хаягийн жагсаалтаар хурдны уралдаанаар холболт үүсгэнэ.

## Үндсэн онцлогүүд

- Хуванцар нэгдэлгүй кодлох/загсрах: `encode_query` асуулгыг 512 байтын стак массив руу бичиж, `decode_reply` хариуг анхны байрлалаас уншиж байна. Компресс чиглүүрлэгч зөвхөн хойш чиглэлд хөдлөхийг зөвшөөрдөг; чиглүүрлэгчийн тоо, зорилтын хил ба нэрийн урт бүгд дээд хязгаартай, сөргүүд чиглүүрлэгч зурвасаар `PointerLoop` эсвэл `MalformedPkt` ирнэ.
- Нямтай TTL кэш: тогтсон дээд хязгаартай давхар холбоотой LRU, зайгаар хуваагдсан холбоосноос дахин ашиглах, кэш хязгаарыг хүрсний дараа нэмэгдэхгүй. Өгөгдлийн бүрэлдэхүүн бүр абсолют дэрэгдэх цагийг бүртгэж, 1 Hz цэвэрлэх хугацаанд дэрэгдсэн өгөгдлийг хасдаг.
- Явсаар асуулгуудыг нэгдүүлэх: ижил `(домен, төрөл)` параллель асуулгууд нэг `Notify`-г хуваасай, зөвхөн анхны дуудагч нэтэд хандаж, бусад дуудагчид сэрээс дараа нь ижил үр дүнг уншино. Ахлагийг цуцлах үед хугацаа давах үр дүнг хуваасай, дараах асуулгагчид эцэстэйгээр суудаггүй.
- Давхар стак хурдны уралдаан: эхлээд `AAAA` ба `A`-г параллель асуулах, амжилттай багт зэрэг ашиглах; `A` нь эхнээ амжилттай байвал нөгө баг 50 миллисекундийн дараалал цуглуулж, нэг баг хулгай эсвэл хоосон бол нөгө баг өөрийн асуулгын хугацаа дахихаас хожом хүлээж, нэг багийн хулгайгаар түлхэгдэхгүй. Холболт үүсгэхдээ IPv6, IPv4 дараалж эргүүлэн зурвас, 250 миллисекундийн интервалд оролцоог эхлүүлдэг; зөвхөн явсаар оролцоо хулгайгаар дараагийн хаягийг зэрэг эхлүүлж, анхны амжилттай холболт бүх алдагдсан үүрэгтэйгүүдийг цуцлаж тэдгээрийн сокетүүдийг буцаана.
- UDP ба TCP хоёр зам: энгийн хариу UDP-ээр дамжин; `tcp` онцлог ажиллагаатай ба драйвэр `TcpDriver` гэрээг хийвэл, огтлогдсон тэмдэгтэй хариу автоматаар хоёр байтын уртын урьд зурвастай TCP асуулгаар хөрвүүлэнэ.
- Системийн тохиргоо: `load_system_cfg` нь `/etc/resolv.conf` ба `/etc/hosts`-ийг уншиж байна. Файл байхгүй үед `127.0.0.1:53` ба хоосон хостын хүснэгт рүү буцааж, хайрцаг ба Miri орчинд үйлдэл ижил байна.

## Модулийн бүтэц

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` ба компресс чиглүүрлэгчийн хамгаалалт.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` ба `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU зайн хүснэгт ба явсаар асуулгуудын нэгдүүлэлт.
- `src/resolver.rs`: `Resolver`, хостын хүснэгт, кэш, UDP асуулга ба TCP буцалтыг хариуцсан.
- `src/eyeball.rs`: хаягийн холилдос, давхар стак загсварлын хурдны уралдаан ба холболтын хурдны уралдаан.
- `examples/dns_resolve.rs`: загсварлалт, хаягийн холилдос ба хурдны уралдааны бүрэн үзүүлэн.

## Хэрэглээгийн жишээ

Доорх бүрэн ажилладаг жишээ `examples/dns_resolve.rs`-тэй нийцэж байна:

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

## Загсварлалтын интерфейс

`Resolver::resolve` нь хостын хүснэгт, TTL кэш, явсаар нэгдүүлэлт, UDP асуулгын дарааллаар утгыг авч, асуулга төрлийн хаягийн жагсаалтыг буцаана. Домен нэрийг нэгдмэл бага үсэг болгож эсвээр цэгийг хасан; IP олонлоос зэрэг өөрийгөө буцаана.

`Resolver::resolve_auto` нь `tcp` онцлог ажиллагаатай үед ашиглагдана. Энэ нь эхлээд ижил UDP замаар хөдлөж, огтлогдсон тэмдэгт хүлээн авснаар автоматаар TCP асуулгаар хөрвүүлж, бүрэн үр дүнг ижил кэштэйгээр бичнэ.

`connect_happy` мөн `Resolver::resolve_auto`-ээр давхар стак хаягийг загсварч, иймээс огтлогдсон UDP хариуг TCP-ээр зэрэг зурвасаар, дараа нь холболтын хурдны уралдаан руу орно.

`Resolver::new` нь системийн цаг хугацаа ба дутуу кэштэйгээр ашиглаж; `Resolver::with_cache` нь өөрийн кэшийг хүлээн авч, шалгаах эсвэл өмнөх үр дүнг хуваахад хялбар.

## Кодлох/загсрах интерфейс

`QType` нь `A` эсвэл `AAAA`-г илэрхийлнэ. `encode_query` нь дуудагчийн 512 байтын массив руу нэг рекурсив асуулгыг бичиж уртныг буцааж; `decode_reply` нь транзакцийн дугар, хариу бит ба компресс чиглүүрлэгчийг шалгаж, огтлогдсон тэмдэг, хамгийн бага TTL ба хаягийн бичлэгийг гаргаж авна.

## Тохиргооны интерфейс

`DnsCfg` нь нэрлэгчийн серверийн жагсаалт, хостын хүснэгт, нэг удаагийн хугацаа дахь болон дахин оролцох тоог хадгална. Дутуу хугацаа 250 миллисекунд, дахин оролцох хоёр давтагдана.

`parse_resolv_conf` ба `parse_host_file` нь цэвэр текстийн загсварлалтын функцүүд, файлын системд хандахгүй. `load_system_cfg` нь платформын файлуудыг уншиж тохиргоо руу бөглөж; файл байхгүй үед хулгана сервер ба хоосон хостын хүснэгтийг хадгална.

## Кэшийн интерфейс

`DnsCache` нь `QueryKey`-ээр хаягийн жагсаалтыг хадгална. `insert` секунд түвшний TTL-ээр бичиж, `get` уншиж LRU дарааллыг шинэчилж, `evict_expired` дэрэгдсэн бичлэгүүдийг зэрэг цэвэрлэнэ. Кэш үүсгэгдэх үед цэгэн орчинд орсон бол 1 Hz цэвэрлэх хугацаа автоматаар бүртгэгдэнэ.

## Хурдны уралдааны интерфейс

`interleave_addr_li` нь IPv6, IPv4 дараалж эргүүлэн зурвас үйлдвэрлэнэ.

`race_resolve` нь хоёр багын хаягийг параллель загсварч, эхэнд ирсэн багт зэрэг ашиглаж, нөгө баг 50 миллисекундийн дараалал цуглуулна.

`race_connect` нь өгөгдсөн интервалд нэг нь нэгээр холболтын оролцоог эхлүүлж, анхны амжилттай үр дүн ирснээр бусад үүрэгтэйгүүдийг цуцална.

`connect_happy` нь `tcp` онцлог ажиллагаатай үед ашиглагдана, загсварлалт, хаягийн холилдос ба холболтын хурдны уралдааныг нэг дуудлагад нэгдүүлж, ялагдсан урсгал ба эсрэг талын хаягийг буцаана.
