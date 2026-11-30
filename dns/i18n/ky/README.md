[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio DNS чечүү катмары. Ал бир ядролуу асинхрондуу runtime'де домен ат издөөнү аткарат, `getaddrinfo` сыяктуу синхрондук блоктоочу чакырууларды thread pool'го ыргытпайт. Сокеттер [hio_net](https://docs.rs/hio_net)'тен, кабыл алуу-жөнөтүү драйвер келишимдери [hio_trait](https://docs.rs/hio_trait)'тен алынат.

Издөө пакети бекилген стак буферге жазылат, жооп ошол эле пакеттин ичинде чечилет; чечүү жыйынтыгы TTL боюнча ядро ичинде кэштелет, бир атка параллел издөөлөр бир гана тармак пакети жөнөтөт. Дубал-стек домендер RFC 8305 боюнча `A` жана `AAAA` параллелдүү чечилет, андан соң аралаш дареке тизмеси менен жарыштырып байланыш түзүлөт.

## Негизги өзгөчөлөр

- Heap'te бириктирүүсүз коддоо-декоддоо: `encode_query` суроону 512 байттык стак массивине жазат, `decode_reply` жоопту ордунда окуп чыгат. Кысылган көрсөткүчтөр катыгын артка секүү гана уруксат кылат; секүү саны, максат чектери жана ат узундугу чектелген, жаман ниеттүү циклдик көрсөткүч `PointerLoop` же `MalformedPkt` катасын берет.
- Компакттуу TTL кэши: бекилген чектүү эки тараптуу LRU, слоттор бош тизмеден кайра колдонулат, кэш чекке жеткенде өсүүдө токтойт. Ар бир жазуу абсолюттук өтүү убактын белгилейт, 1 Hz жыйноо хуку өткөн жазуларды тазалайт.
- Жолдогу издөөлөрдү бириктирүү: бир эле `(домен, тип)` үчүн параллел издөөлөр бир `Notify`'ни бөлүшөт, биринчи чакыруучу гана тармака чыгат, калгандар оятылгандан кийин ошол эле жыйынтыкты окушат. Лидер жок болсо, убакыт чегинен өтүү жыйынтыгы жарыяланат, кийинки чакыруучулар түбөлүккө кармоогон калбайт.
- Эки стек жарышы: биринчи `AAAA` менен `A` бир убакта издөнөт, ийги болгон тоо дароо колдонулат; `A` алдын ийги болсо, экинчи тоого 50 миллисекунд кууп келүү убакты берилет, бир тоо ийилбесе же бош болсо, экинчи тоо өз издөө чегине чейин күтөт, бир тоонун ийилгендиги менен алдын алып берип коюбайт. Байланыш түзүүдө IPv6, IPv4 аралаш ирет менен, 250 миллисекунд аралык менен аракеттер башталат; жолдогу жалгыз аракет ийилбесе дароо кийинки дареке башталат, биринчи ийги болгон байланыш бардык жеңилген тапшырмаларды жок кылып, алардын сокеттерин кайра жыйнайт.
- UDP жана TCP эки жолу: кадимки жооптар UDP менен; `tcp` feature ачык болсо жана драйвер `TcpDriver`'ди ишке ашырганда, кесилген белги менен жооптор автоматтык түрдө эки байттык узундук алды белгиси менен TCP издөөгө өтөт.
- Систем конфигурациясы: `load_system_cfg` `/etc/resolv.conf` жана `/etc/hosts` окуйт. Файл жок болсо `127.0.0.1:53` жана бош hosts табигине кайтат, sandbox жана Miri чөйрөлөрүндө жүрүм-турум бирдей бойдон калат.

## Модул структурасы

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` жана кысылган көрсөткүч коргоосу.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` жана `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU слоттор табиги жана жолдогу издөөлөрдү бириктирүү.
- `src/resolver.rs`: `Resolver`, hosts табигин, кэшти, UDP издөөнү жана TCP кайтууну башкарат.
- `src/eyeball.rs`: дареке аралаштыруу, эки стек чечүү жарышы жана байланыш жарышы.
- `examples/dns_resolve.rs`: чечүүнү, дареке аралаштырууну жана жарыштырууну толук көрсөтүү.

## Колдонуу мисалы

Төмөндөгү толук иштөөчү мисал `examples/dns_resolve.rs`'ке туура келет:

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

## Чечүү интерфейси

`Resolver::resolve` hosts табиги, TTL кэши, жолдогу бириктирүү, UDP издөө тартиби менен маани алат, сураган типтеги дареке тизмесин кайтараат. Домен аты бирдей кичинекей тамгаларга айланып, акыркы чекит алынат; IP дареке өзүн эле кайтарат.

`Resolver::resolve_auto` `tcp` feature ачык болгондо жеткиликтүү. Ал биринчи ошол эле UDP жолунан өтөт, кесилген белги алганда автоматтык түрдө TCP издөөгө өтөт жана толук жыйынтыкты ошол эле кэшке жазат.

`connect_happy` ошондой эле `Resolver::resolve_auto` аркылуу эки стек дареке чечет, ошондуктан кесилген UDP жооптору алгач TCP менен толукталып, андан кийин байланыш жарышына кирет.

`Resolver::new` систем убакыт жана дастан кэшти колдонот; `Resolver::with_cache` өзүңөрдүн кэшти кабыл алат, тест же мурдагы жыйынтыктарды бөлүшүү үчүн ыңгайлуу.

## Коддоо-декоддоо интерфейси

`QType` `A` же `AAAA`'ны билдирет. `encode_query` чакыруучунун 512 байттык массивине рекурсивдүү издөө жазып, узундугун кайтараат; `decode_reply` транзакция номерин, жооп белгисин жана кысылган көрсөткүчтөрдү текшерип, кесилген белгини, минималдуу TTL жана дареке жазуусун чыгарат.

## Конфигурация интерфейси

`DnsCfg` атын издөө серверлери тизмесин, hosts табигин, бир жолу чек жана кайталоо доорлорун сактайт. Дастан чек 250 миллисекунд, кайталоо эки доор.

`parse_resolv_conf` жана `parse_host_file` таза текстти чечүү функциялары, файл системасына кирбейт. `load_system_cfg` платформанын файлын окуп, конфигурацияга толтурат; файл жок болсо loopback сервер жана бош hosts табиги калат.

## Кэш интерфейси

`DnsCache` `QueryKey`'ди ачкыч кылып дареке тизмелерин сактайт. `insert` секундтык TTL менен жазат, `get` окуп LRU иретин жаңылайт, `evict_expired` дароо өткөн жазуларды тазалайт. Кэш жаратылганда эгер ядро контекстине кирген болсо, автоматтык түрдө 1 Hz жыйноо хуку катталат.

## Жарыш интерфейси

`interleave_addr_li` IPv6, IPv4 аралаш ирет менен максат дареке тизмесин түзөт.

`race_resolve` эки тоонун дарекелерин параллелдүү чечет, алгач келген тоо дароо колдонулат, экинчиси 50 миллисекунд кууп келүү убакты алат.

`race_connect` берилген аралык менен байланыш аракеттерин бирден баштайт, биринчи ийги жыйынтык келгенде калган тапшырмалар жок кылынат.

`connect_happy` `tcp` feature ачык болгондо жеткиликтүү, чечүүнү, дареке аралаштырууну жана байланыш жарышын бир чакырууда бириктирип, жеңүүчү агымды жана тарап дарекегин кайтараат.
