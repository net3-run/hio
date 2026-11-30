[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

DNS резолуциони слој hio-а. Завршава упите домена у једнојезгро асинхромом рантајму, више не баци синхрона блокирајућа позива као `getaddrinfo` у базен нити. Сокови потичу из [hio_net](https://docs.rs/hio_net), уговор за возач слања/примања из [hio_trait](https://docs.rs/hio_trait).

Пакет упита се уписује у фиксни стоп буфер, одговор се парсира на месту оригиналног пакета; резултати парсирања се кеширају по TTL-у унутар кернела, а конкурентни упити истог назива шаљу само један мрежни пакет. Домени са двостанком се паралелно резолују за `A` и `AAAA` у складу са RFC 8305, затим се везе успостављају трком по наизменичној листи адреси.

## Основне особине

- Кодирање/декодирање без алокације на хипу: `encode_query` уписује питање у стопски низ од 512 бајта, `decode_reply` чита одговор на месту. Компресовани показивачи дозвољавају само строго назадње скокове, са ограничењима за број скокова, циљне границе и дужину назива; злонамерне петље показивача резултирају са `PointerLoop` или `MalformedPkt`.
- Компактан TTL кеш: двострано ланчана LRU фиксног капацитета, слотови се поново користе из слободне листе, кеш не расте након достизања границе. Сваки унос бележи апсолутни тренутак истека, хук за ослобађање од 1 Hz чисти истекле уносе.
- Уједињавање упита у току: конкурентни упити за исти `(домен, тип)` деле један `Notify`, само први позивалац приступа мрежи, остали читају исти резултат после буђења. Када се вођа поништи, објави се и резултат са истеком времена, да каснији позивалци не биху заглављени заувек.
- Трка двостанке: прво се истовремено упитују `AAAA` и `A`, успела породица се одмах користи; када `A` успе први, друга породица добија 50 милисекунди за настигање, када једна породица не успе или је празна, друга породица чекá до сопственог истека упита, не одустаје раније због неуспеха једне породице. При успостављању везе адресе се сортирају наизменично IPv6, IPv4, покушаји се покрећу на интервалима од 250 милисекунди; када једини покушај у току не успе, одмах се покрене следећа адреса, прва успешна веза поништава све изгубљене задатке и ослобађа њихове сокове.
- Две путање за UDP и TCP: обични одговори иду преко UDP; када је `tcp` опција укључена и возач имплементира `TcpDriver`, одговори са ознаком скраћења се аутоматски пребацују на TCP упит са двобайтним дужинским префиксом.
- Системска конфигурација: `load_system_cfg` чита `/etc/resolv.conf` и `/etc/hosts`. Када датотеке недостају, враћа се на `127.0.0.1:53` и празну табелу домаћина, понашање остаје конзистентно у сандбокс и Miri окружењима.

## Структура модула

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` и заштита од компресованих показивача.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` и `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU табела слотова и уједињавање упита у току.
- `src/resolver.rs`: `Resolver`, одговара за табелу домаћина, кеш, UDP упите и повратак на TCP.
- `src/eyeball.rs`: наизменица адреси, трка двостанке резолуције и трка успостављања везе.
- `examples/dns_resolve.rs`: комплетна демонстрација резолуције, наизменице адреси и трке.

## Пример употребе

Следећи комплетан пример који се може извршити одговара `examples/dns_resolve.rs`:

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

## Интерфејс за резолуцију

`Resolver::resolve` узима вредности у редоследу: табела домаћина, TTL кеш, уједињавање у току, UDP упит, враћа листу адреси захтеваног типа. Домени се уједначено претварају у мала слова и уклања се завршна тачка; IP литерали се враћају непромењени.

`Resolver::resolve_auto` је доступан када је `tcp` опција укључена. Прво прати исту UDP путању, приликом пријема ознаке скраћења аутоматски прелази на TCP упит и уписује комплетан резултат у исти кеш.

`connect_happy` такође резолује двостанке адресе преко `Resolver::resolve_auto`, па скраћени UDP одговори прво прелазе на TCP, затим улазе у трку успостављања везе.

`Resolver::new` користи системски сат и подразумевани кеш; `Resolver::with_cache` прихвата произвољни кеш, погодан за тестирање или дељење постојећих резултата.

## Интерфејс за кодирање/декодирање

`QType` представља `A` или `AAAA`. `encode_query` уписује рекурзивни упит у стопски низ од 512 бајта позивалаца и враћа дужину; `decode_reply` проверава транзакциони број, одговарни бит и компресоване показиваче, издваја ознаку скраћења, минимални TTL и адресне записе.

## Интерфејс за конфигурацију

`DnsCfg` чува листу називних сервера, табелу домаћина, једнократни таймаут и број рунди поновљења. Подразумевани таймаут је 250 милисекунди, две рунде поновљења.

`parse_resolv_conf` и `parse_host_file` су чисто текстуалне парсирајуће функције, не приступају фасксистему. `load_system_cfg` чита платформске датотеке и попуњава конфигурацију; када датотеке не постоје, чува лупбек сервер и празну табелу домаћина.

## Интерфејс за кеш

`DnsCache` чува листе адреси са кључем `QueryKey`. `insert` уписује са секундним TTL-ем, `get` чита и освежава LRU редослед, `evict_expired` одмах чисти истекле уносе. При креирању кеша, ако је већ у кернел контексту, аутоматски се региструје хук за ослобађање од 1 Hz.

## Интерфејс за трку

`interleave_addr_li` генерише листу циљних адреси наизменично IPv6, IPv4.

`race_resolve` паралелно резолује две породице адреси, прва дошла се одмах користи, друга породица добија 50 милисекунди за настигање.

`race_connect` покреће покушаје везе појединачно на датом интервалу, након повpа првог успешног резултата поништава остале задатке.

`connect_happy` је доступан када је `tcp` опција укључена, спаја резолуцију, наизменицу адреси и трку успостављања везе у један позив, враћа победнички ток и адресу партнера.
