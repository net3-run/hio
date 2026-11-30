[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Слојот за DNS-резолуција на hio. Тој врши барања за домени во еднојадрено асинхроно извршувачко окружување, наместо синхроните блокирачки повици како `getaddrinfo` да ги префрла во базен на нишки. Сокетите доаѓаат од [hio_net](https://docs.rs/hio_net), а договорот за драјверите за испраќање и примање — од [hio_trait](https://docs.rs/hio_trait).

Пораката за барање се запишува во фиксен бафер на стекот, а одговорот се анализира врз истиот пакет; резултатите од анализата се кешираат во јадрото според TTL, а истовремените барања за исто име испраќаат само еден мрежен пакет. Имињата со двоен стек според RFC 8305 паралелно се резолвираат за `A` и `AAAA`, а потоа врската се воспоставува со трка преку список на наизменични адреси.

## Клучни карактеристики

- Кодирање и декодирање без конкатенација на хипот: `encode_query` го запишува прашањето во низа од 512 бајти на стекот, а `decode_reply` го чита одговорот на место. Компресираните покажувачи смеат да скокаат само строго наназад; бројот на скокови, границите на целта и должината на името се ограничени, а злонамерните кружни покажувачи резултираат со `PointerLoop` или `MalformedPkt`.
- Компактен TTL-кеш: двонасочен LRU со фиксен горен лимит, слотовите се повторно користат од списокот на слободни слотови, а кешот престанува да расте откако ќе го достигне лимитот. Секоја ставка го бележи апсолутниот момент на истекување, а куката за чистење од 1 Hz ги отстранува истечените ставки.
- Спојување на барања во тек: истовремените барања за истото `(домен, тип)` делат еден `Notify`, само првиот повикувач пристапува до мрежата, а останатите по будењето го читаат истиот резултат. Ако лидерот биде откажан, тој сепак објавува резултат за истек на време, па подоцнежните повикувачи нема да останат суспендирани засекогаш.
- Трка со двоен стек: прво истовремено се бараат `AAAA` и `A`, а семејството што успее веднаш се користи; ако `A` успее прв, другото семејство добива 50 милисекунди да го достигне, а ако едно семејство не успее или е празно, другото продолжува да чека додека не истече сопственото барање, без предвреме да се откаже поради неуспех на само едно семејство. При воспоставување врска, адресите се подредуваат наизменично IPv6 и IPv4, а обидите започнуваат на интервали од 250 милисекунди; ако единствениот обид во тек не успее, веднаш се започнува следната адреса, а првата успешна врска ги откажува сите поразени задачи и ги ослободува нивните сокети.
- Две патеки, UDP и TCP: обичните одговори одат преку UDP; кога е овозможена карактеристиката `tcp` и драјверот го имплементира `TcpDriver`, одговорот со знаме за скратеност автоматски се префрла на TCP-барање со двобајтен префикс за должина.
- Системска конфигурација: `load_system_cfg` ги чита `/etc/resolv.conf` и `/etc/hosts`. Ако датотеките недостасуваат, се враќа на `127.0.0.1:53` и празна табела на домаќини, а однесувањето останува доследно во песочник и во окружувањето Miri.

## Структура на модулите

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` и заштита од компресирани покажувачи.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` и `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, табела на LRU-слотови и спојување на барања во тек.
- `src/resolver.rs`: `Resolver`, одговорен за табелата на домаќини, кешот, UDP-барањата и враќањето на TCP.
- `src/eyeball.rs`: наизменично редење на адреси, трка при резолуција со двоен стек и трка при воспоставување врска.
- `examples/dns_resolve.rs`: целосна демонстрација на резолуција, наизменично редење на адреси и трка.

## Пример за употреба

Следниот целосен извршлив пример одговара на `examples/dns_resolve.rs`:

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

## Интерфејс за резолуција

`Resolver::resolve` ги проверува табелата на домаќини, TTL-кешот, спојувањето на барања во тек и UDP-барањето по тој редослед и враќа список адреси од бараниот тип. Имињата на домени секогаш се претвораат во мали букви и им се отстранува крајната точка; IP-литералите директно се враќаат како такви.

`Resolver::resolve_auto` е достапен кога е овозможена карактеристиката `tcp`. Прво оди по истата UDP-патека, по примање знаме за скратеност автоматски преминува на TCP-барање и го запишува целосниот резултат во истиот кеш.

`connect_happy` исто така ги резолвира адресите со двоен стек преку `Resolver::resolve_auto`, затоа скратениот UDP-одговор прво се комплетира преку TCP, а потоа започнува трката за воспоставување врска.

`Resolver::new` го користи системскиот часовник и стандардниот кеш; `Resolver::with_cache` прифаќа прилагоден кеш, што е погодно за тестирање или споделување постоечки резултати.

## Интерфејс за кодирање и декодирање

`QType` претставува `A` или `AAAA`. `encode_query` запишува едно рекурзивно барање во низата од 512 бајти на повикувачот и ја враќа должината; `decode_reply` ги проверува идентификаторот на трансакцијата, битот за одговор и компресираните покажувачи и ги извлекува знамето за скратеност, минималниот TTL и записите за адреси.

## Интерфејс за конфигурација

`DnsCfg` ги чува списокот на сервери за имиња, табелата на домаќини, истекот на време по обид и бројот на рунди повторувања. Стандардниот истек е 250 милисекунди, со две рунди повторувања.

`parse_resolv_conf` и `parse_host_file` се функции за парсирање на обичен текст и не пристапуваат до датотечниот систем. `load_system_cfg` ги чита платформските датотеки и ја пополнува конфигурацијата; ако датотеките не постојат, ги задржува loopback-серверот и празната табела на домаќини.

## Интерфејс за кеш

`DnsCache` чува списоци на адреси со `QueryKey` како клуч. `insert` запишува со TTL изразен во секунди, `get` чита и го освежува редоследот на LRU, а `evict_expired` веднаш ги чисти истечените ставки. Ако при создавањето на кешот веќе е внесен контекстот на јадрото, автоматски се регистрира кука за чистење од 1 Hz.

## Интерфејси за трка

`interleave_addr_li` генерира список на целни адреси со наизменични IPv6 и IPv4.

`race_resolve` паралелно ги резолвира адресите од двете семејства, првото пристигнато семејство веднаш се користи, а другото добива 50 милисекунди да го достигне.

`race_connect` започнува обиди за поврзување еден по еден во дадениот интервал и, откако ќе се врати првиот успешен резултат, ги откажува останатите задачи.

`connect_happy` е достапен кога е овозможена карактеристиката `tcp` и ги обединува резолуцијата, наизменичното редење на адресите и трката за воспоставување врска во еден повик, враќајќи го победничкиот поток и адресата на спротивната страна.
