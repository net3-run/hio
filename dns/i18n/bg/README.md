[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

DNS слой за разрешаване в hio. Извършва заявки за имена в едноядрен асинхронен рантайм, без да е нужно да прехвърля синхронни блокиращи извиквания като `getaddrinfo` в пул от нишки. Сокетите са от [hio_net](https://docs.rs/hio_net), а договорът за драйвери за изпращане/получаване е от [hio_trait](https://docs.rs/hio_trait).

Заявките се записват в фиксирано стеково буфер, отговорите се декодират върху оригиналната заявка; резултатите от разрешаването се кешират в ядрото според TTL, а едновременни заявки за същото име изпращат само едно мрежово съобщение. Имената от двустак се разрешават паралелно според RFC 8305 за `A` и `AAAA`, след което се използва преплетен списък с адреси за състезание при свързване.

## Основни характеристики

- Кодиране/декодиране без съединяване в куп: `encode_query` записва въпроса в 512-байтов стеков масив, `decode_reply` четe отговора на място. Компресираните указатели позволяват само строго назад-насочени скокове; броят на скоковете, границите на целевата област и дължината на името имат горни лимити – злонамерени циклични указатели водят до `PointerLoop` или `MalformedPkt`.
- Компактен TTL кеш: двусъвръзък LRU с фиксиран максимум, слотовете се повторно използват от списък на свободни позиции; след достигане на границата кешът не се разширява. Всяка записва абсолютния момент на изтичане, хукът за събиране с честота 1 Hz премахва изтеклите записи.
- Обединяване на заявки в процес: едновременни заявки за същото `(име, тип)` споделят един `Notify`; само първият повикващ достъпва мрежата, останалите четат същия резултат след събуждане. При преустановяване на лидера се публикува резултат за изтичане на отговор – по-късните не остават вечнo блокирани.
- Състезание на двустак: първо едновременно се изпращат заявки за `AAAA` и `A`; успешното семейство се използва веднага. Когато `A` успее първо, другото семейство получава 50 ms за догонване; при неуспех или празно семейство другото продължава да чака до изтичане на собствената си заявка – не се отказва преждевременно заради неуспех на едно семейство. При свързване адресите се разполагат наредно IPv6, IPv4, опитите се стартират с интервал 250 ms; при неуспех на единствената заявка в процес веднага се стартира следващият адрес; първото успешно свързване преустановява всички останали задачи и освобождава техните сокети.
- Две пътя – UDP и TCP: обикновените отговори минават през UDP; при активирано свойство `tcp` и драйвер, имплементиращ `TcpDriver`, отговорите с флаг за отрязване автоматично се превръщат в TCP заявки с двубайтов префикс за дължина.
- Системна конфигурация: `load_system_cfg` четe `/etc/resolv.conf` и `/etc/hosts`. При липса на файлове се прилагат `127.0.0.1:53` и празна таблица с имена; в пясници и среда Miri поведението остава последователно.

## Структура на модулите

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` и защита от компресирани указатели.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` и `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU таблица със слотове и обединяване на заявки в процес.
- `src/resolver.rs`: `Resolver` – отговаря за таблицата с имена, кеша, UDP заявки и TCP резервен път.
- `src/eyeball.rs`: преплитане на адреси, състезание при разрешаване на двустак и състезание при свързване.
- `examples/dns_resolve.rs`: пълна демонстрация на разрешаване, преплитане на адреси и състезание.

## Примери за употреба

Следният пълноценен изпълним пример съответства на `examples/dns_resolve.rs`:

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

## Интерфейс за разрешаване

`Resolver::resolve` взема стойност според ред: таблица с имена → TTL кеш → обединяване в процес → UDP заявка и връща списък с адреси за поискания тип. Имената се превеждат единно в малки букви и се премахва последната точка; IP литералите се връщат както са.

`Resolver::resolve_auto` е налично при активирано свойство `tcp`. Първо следва същия UDP път; след получаване на флаг за отрязване автоматично преминава на TCP заявка и записва пълния резултат в същия кеш.

`connect_happy` също разрешава двустак адреси чрез `Resolver::resolve_auto`, затова отрязан UDP отговор първо се допълва през TCP, преди да влезе в състезанието за свързване.

`Resolver::new` използва системния часовник и кеша по подразбиране; `Resolver::with_cache` приема собствен кеш за улеснено тестване или споделяне на съществуващи резултати.

## Интерфейс за кодиране/декодиране

`QType` представлява `A` или `AAAA`. `encode_query` записва рекурсивна заявка в 512-байтовия масив на повикващия и връща дължината; `decode_reply` проверява транзакционния номер, флаг за отговор и компресирани указатели, извлича флаг за отрязване, минимален TTL и записи за адреси.

## Интерфейс за конфигурация

`DnsCfg` запазва списъка със сървъри за имена, таблицата с имена, изчакване за един опит и брой повторни опити. По подразбиране изчакване 250 ms, два повторни опита.

`parse_resolv_conf` и `parse_host_file` са чисти текстови функции за разпадане и не достъпват файловата система. `load_system_cfg` четe платформените файлове и попълва конфигурацията; при липса на файлове се запазва сървър за обръщане и празна таблица с имена.

## Интерфейс за кеш

`DnsCache` запазва списъци с адреси с ключ `QueryKey`. `insert` записва с TTL в секунди, `get` четe и обновява LRU ред, `evict_expired` незабавно премахва изтеклите записи. При създаване на кеша, ако вече сме в основен контекст, се регистрира автоматично хук за събиране с честота 1 Hz.

## Интерфейс за състезание

`interleave_addr_li` генерира целеви списък с адреси, черпейки наредно IPv6 и IPv4.

`race_resolve` паралелно разрешава двете семейства адреси; първото пристигнало се използва веднага, другото получава 50 ms за догонване.

`race_connect` стартира опити за свързване един по един с даден интервал; след връщане на първия успешен резултат останалите задачи се преустановяват.

`connect_happy` е налично при активирано свойство `tcp`; обединява разрешаване, преплитане на адреси и състезание за свързване в едно извикване и връща победилата поток и адреса на събеседника.
