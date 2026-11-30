[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Қабати таҳлили DNS-и hio. Он супоришҳои номи доменийро дар дохи муҳити асинхронии ядроягона иҷро мекунад ва дигар рафъотҳои синхронии боздоранда монанди `getaddrinfo`-ро ба пули риштаҳо нефаристад. Сокетҳо аз [hio_net](https://docs.rs/hio_net) ва шартномаи ҳаракати фиристодан-гирифтан аз [hio_trait](https://docs.rs/hio_trait) меоянд.

Паки супориш ба буфери стекии муқаррарӣ навишта мешавад ва ҷавоб ҳамон ҷо, дар асоси паки аслӣ таҳлил карда мешавад; натиҷаҳои таҳлил бо TTL дар ядро кэш карда мешаванд ва супоришҳои муваззони якном танҳо як паки шабакавӣ мефиранд. Номи доменҳои ду-стекӣ мувофиқи RFC 8305 бо таҳлили мувозии `A` ва `AAAA` таҳлил карда мешаванд, сипас бо рӯйхати навбатишии суратҳо рақобати сохтани пайвастагӣ иҷро мешавад.

## Хусусиятҳои асосӣ

- Кодгузорӣ ва кодбарории бидуни пайвасткунӣ дар куча: `encode_query` масъаларо ба массиви стекии 512-байта навишта, `decode_reply` ҷавобро дар ҷои худ мегиряд. Нишондиҳандаҳои фуккшуда танҳо ҷаҳиши қатъӣ ба пуштро иҷозат мекунанд; шумораи ҷаҳиш, ҳудуди мақсад ва дарозии ном ҳама чегара доштанд, нишондиҳандаи даври бадният `PointerLoop` ё `MalformedPkt`-ро медиҳад.
- Кэши зичи TTL: LRU-и дузанҷирӣ бо сарҳоди муқаррарӣ, ҷойҳо аз занҷири озод такрор истифода мешаванд ва кэш ба чегарасофдида дигар афзун намешавад. Ҳар як қулла лаҳзаи мутлақи саромадшавиро сабт мекунад, қӯқи ҷамъоварии 1 Hz қуллаҳои саромадаро тоза мекунад.
- Якҷоякунии супоришҳои дар роҳ: супоришҳои муваззони як `(ном, намуд)` як `Notify`-ро иштирок мекунанд, танҳо аввалин корбар ба шабака дастрасӣ мекунад, боқимонда корбарон баъд аз обоншавӣ натиҷаи якнавро мегиряд. Вақте роҳбар бекарор карда шуд, натиҷаи охиршуда низ эълон мешавад, охиррасидони ҳариги дар монда намемонанд.
- Рақобати ду-стекӣ: аввал `AAAA` ва `A` бо ҳамдампардози супориш дода мешаванд, гурӯҳи муваффақ фавран истифода мешавад; агар `A` аввал муваффақ шуд, гурӯҳи дигар 50 миллисония вақти дигарон мегирад, агар яке аз гурӯҳҳо ноком ё холӣ бошад, гурӯҳи дигар то охиршудани супориши худ навбат меҷӯяд, ноками як гурӯҳ боиси таркии пешина намешавад. Ҳангоми сохтани пайвастагӣ суратҳо бо тартиби навбатишии IPv6, IPv4 ҷойгир карда мешаванд, кӯшишҳо бо фосилаи 250 миллисония оғоз мешаванд; агар кӯшиши ягонаи дар роҳ ноком шавад, сурати оянда фавран оғоз мешавад, аввалин пайвастагии муваффақ ҳамаи вазифаҳои нокамро бекарор карда, сокетҳояшонро ҷамъ мекунад.
- Дуроҳаи UDP ва TCP: ҷавобҳои муқаррарӣ тавассути UDP мегузаранд; вақте хусусияти `tcp` фаъол бошад ва ҳаракат `TcpDriver`-ро амалӣ кунад, ҷавобҳои бо нишонаи буридашуда бечунук ба супориши TCP бо пешнавишти ду-байтае табдил меёбанд.
- Содашудаи системавӣ: `load_system_cfg` файлҳои `/etc/resolv.conf` ва `/etc/hosts`-ро меонад. Дар ҳолати набудани файлҳо ба `127.0.0.1:53` ва рӯйхати холӣ бармегардад, дар муҳити сандбокс ва Miri рафтор якхела мемонад.

## Сохтори модулҳо

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` ва ҳимояи нишондиҳандаҳои фуккшуда.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` ва `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, ҷадвали ҷойҳои LRU ва якҷоякунии супоришҳои дар роҳ.
- `src/resolver.rs`: `Resolver`, масъули рӯйхати мизҳо, кэш, супоришҳои UDP ва бозгашт ба TCP.
- `src/eyeball.rs`: навбатишии суратҳо, рақобати таҳлили ду-стекӣ ва рақобати пайвастагӣ.
- `examples/dns_resolve.rs`: намои пурраи таҳлил, навбатишии суратҳо ва рақобат.

## Намунаи истифода

Намунаи пурра ва иҷрошавандаи зер ба `examples/dns_resolve.rs` мувофиқ аст:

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

## Рӯйпечабии таҳлил

`Resolver::resolve` қимматҳоро бо тартиби рӯйхати мизҳо, кэши TTL, якҷоякунии дар роҳ, супориши UDP мегиряд, рӯйхати суратҳои намуди даъошударо бармегардонад. Номи домен ба ҳарфҳои хурд табдил дода, нуқтаи охирин дур карда мешавад; қимматҳои IP-и ҳадсӣ бевосита худро бармегардонанд.

`Resolver::resolve_auto` вақте хусусияти `tcp` фаъол бошад дастрас аст. Он аввал ҳамон роҳи UDP-ро мегирад, пас аз гирифтани нишонаи буридашуда бечунук ба супориши TCP гузашта, натиҷаи пурраро ба ҳамон кэш менависад.

`connect_happy` низ тавассути `Resolver::resolve_auto` суратҳои ду-стекӣро таҳлил мекунад, бинобар ин ҷавобҳои буридаи UDP аввал ба TCP пур карда, баъд ба рақобати пайвастагӣ ворид мешаванд.

`Resolver::new` аз соати системавӣ ва кэши муқаррарӣ истифода мебарад; `Resolver::with_cache` кэши худиегиро қабул мекунад, барои санҷиш ё иштироки натиҷаҳои мавҷуда.

## Рӯйпечабии кодгузорӣ ва кодбарорӣ

`QType` намуди `A` ё `AAAA`-ро ифода мекунад. `encode_query` дар массиви 512-байтаи корбар як супориши даврии таҳлилӣ навишта, дарозиро бармегардонад; `decode_reply` рақами муомила, бити ҷавоб ва нишондиҳандаҳои фуккшударо санҷида, нишонаи буридашуда, TTL-и камин ва сабтҳои суратҳоро бармеоварад.

## Рӯйпечабии содашуда

`DnsCfg` рӯйхати серверҳои номи, рӯйхати мизҳо, охиршудаи як маротиба ва шумораи даврҳои такрорро нигоҳ медорад. Охиршудаи муқаррарӣ 250 миллисония, такрор ду давр аст.

`parse_resolv_conf` ва `parse_host_file` функсияҳои таҳлили матнӣ-моҳӣ ҳастанд, ба системаи файл дурнамерасанд. `load_system_cfg` файлҳои платформаиеро меонад ва содашударо пур мекунад; агар файл вуҷуд надошта бошад, сервери қубурӣ ва рӯйхати холӣ нигоҳ дошта мешавад.

## Рӯйпечабии кэш

`DnsCache` бо калиди `QueryKey` рӯйхати суратҳоро нигоҳ медорад. `insert` бо TTL-и сониявӣ менависад, `get` мехонад ва тартиби LRU-ро нав мекунад, `evict_expired` қуллаҳои саромадаро фавран тоза мекунад. Вақте кэш дар контексти ядроӣ сохта шудааст, қӯқи ҷамъоварии 1 Hz бечунук ба қайд гирифта мешавад.

## Рӯйпечабии рақобат

`interleave_addr_li` рӯйхати суратҳои мақсадро бо тартиби навбатишии IPv6, IPv4 мегузорад.

`race_resolve` ду гурӯҳи суратҳоро мувозӣ таҳлил мекунад, гурӯҳи аввалинарсонида фавран истифода мешавад, гурӯҳи дигар 50 миллисония вақти дигарон мегирад.

`race_connect` кӯшишҳои пайвастагиро бо фосилаи муайян як ба як оғоз мекунад, пас аз баргашти аввалин натиҷаи муваффақ боқимонда вазифаҳоро бекарор мекунад.

`connect_happy` вақте хусусияти `tcp` фаъол бошад дастрас аст, таҳлил, навбатишии суратҳо ва рақобати пайвастагиро ба як рафъот муттаҳид карда, ҷараёни ғолиб ва сурати дигар тарафҳоро бармегардонад.
