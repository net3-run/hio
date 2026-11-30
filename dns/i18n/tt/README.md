[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio DNS чиеләү катламы. Ул бер ядролы асинхрон утыру сүлеләмәсендә домен исеме соравларын алып бара, `getaddrinfo` кебек синхрон бәйләү чакыруларын юл пулына ташып җибәрми. Сокетлар [hio_net](https://docs.rs/hio_net) пакетыннан алына, җибәрү/алучы драйвер килешүе [hio_trait](https://docs.rs/hio_trait) пакетыннан.

Сорав пакеты турыста билгеләнгән стак буферына яза, җавап шул ук пакет өстендә анализлана; анализ нәтиҗәләре TTL буенча төп эчке кэштә саклана, бер исемле параллель соравлар барысы да бер генә сәгать пакетын җибәрә. Ике стаклы доменнар RFC 8305 буенча `A` һәм `AAAA` параллель чиелә, аннары аралаш адрес исемлеге белән тоташу ярышына керә.

## Төп мөмкинлекләр

- Җыелмалы (heap) ябыштырусыз кодлау-сүләү: `encode_query` сорауны 512 байтлы стак массивына яза, `decode_reply` җавапны урынында укый. Кыскарту укышлары тик артка гына очырыла, очырылу саны, максат чикләре һәм исем озынлыгы өсте чикләнгән; куркынычлы циклик укышлар `PointerLoop` яки `MalformedPkt` бирә.
- Тыгыз TTL кэш: турыста чикләнгән ике яклы LRU, слотлар буш исемлектән кабат кулланыла, кэш чиккә җиткәч өстәлми. Хәр керем абсолют истәргәч вакытны тора, 1 Hz кайтару хуксы истәргән керемнәрне чистарта.
- Бара торган соравларны берләштерү: бер `(домен, тип)` параллель соравлары бер `Notify` уртак куллана, бары тик беренче чакыручы сәгатькә керә, калган чакыручылар уятылганнан соң шул ук нәтиҗәне укый. Җитәкче cancel ителгәндә дә вакыт чыгу нәтиҗәсе таратыла, соңрак килүчеләр мәңге тукталмас.
- Ике стаклы ярыш: башта `AAAA` һәм `A` бер үк вакытта сорала, уңышлы нәсел тизән кулланыла; `A` беренче уңышлы булса, икенче нәсел 50 миллисекунта өстәү вакыты ала, бер нәсел уңыссыз яки буш булса икенче нәсел үз соравы вакыты чыгуына кадәр көтә, бер нәселнең уңыссызлыгы аркасында алдан бирелми. Тоташканда IPv6, IPv4 алышкан рәвештә тезелә, 250 миллисекунта аралык белән алыш-балаш сынаулар башлана; бердәнбер бара торган сынау уңыссыз булса тизән икенче адрес башлана, беренче уңышлы тоташу җиңелгән барлык бурычларны cancel итә һәм аларның сокетларын кире җыя.
- UDP һәм TCP ике юл: гади җаваплар UDP аша бара; `tcp` мохит ачылганда һәм драйвер `TcpDriver` алып барганда, киселгән билгеле җаваплар автоматик ике байтлы озынлык алдылы TCP соравына әйләнә.
- Система бастыруы: `load_system_cfg` `/etc/resolv.conf` һәм `/etc/hosts` укый. Файллар юк булганда `127.0.0.1:53` һәм буш хост таблицасына кире кайтыла, сандар һәм Miri мохитедә эшләү үзгәрешсез кала.

## Модуль төзелеше

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` һәм кыскарту укышларыннан саклану.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` һәм `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU слот таблицасы һәм бара торган соравларны берләштерү.
- `src/resolver.rs`: `Resolver`, хост таблицасы, кэш, UDP соравлар һәм TCP кире кайту.
- `src/eyeball.rs`: адресларны аралаш куйу, ике стаклы чиеләү ярышы һәм тоташу ярышы.
- `examples/dns_resolve.rs`: чиеләү, адресларны аралаш куйу һәм ярышның тулы күрсәтмәсе.

## Куллану мисалы

Түбәндәге тулы эшләнә торган мисал `examples/dns_resolve.rs` файлына туры килә:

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

## Чиеләү интерфейсы

`Resolver::resolve` хост таблицасы, TTL кэш, бара торган соравларны берләштерү, UDP соравы тәртибе буенча кыйммәт ала, соралган типның адрес исемлеген кайтара. Домен исеме бердәм кечкенә хәрефкә әйләнә һәм ахыргы нокта алына; IP литерал үзен кайтара.

`Resolver::resolve_auto` `tcp` мохит ачылганда файдалана. Ул башта шул ук UDP юлыннан бара, киселгән билгә алганнан соң автоматик TCP соравына күчә һәм тулы нәтиҗәне шул ук кэшка яза.

`connect_happy` шулай ук `Resolver::resolve_auto` аша ике стаклы адресларны чиелә, шуңа күрә киселгән UDP җавабы башта TCP аша тултырыла, аннары тоташу ярышына керә.

`Resolver::new` системалык сәгать һәм рәсми кэш куллана; `Resolver::with_cache` үз кэшен кабул итә, сынау яки бар нәтиҗәләрне уртаклау өчен җайлы.

## Кодлау-сүләү интерфейсы

`QType` `A` яки `AAAA` аңлата. `encode_query` чакыручының 512 байтлы массивына бер рекурсив сорав яза һәм озынлыгы кайтара; `decode_reply` транзакция номеры, җавап биты һәм кыскарту укышларын тикшерә, киселгән билгәне, минималь TTL һәм адрес керемнәрен аерып ала.

## Бастыру интерфейсы

`DnsCfg` исем серверлары исемлеген, хост таблицасын, бер тапкыр вакыт чыгуын һәм кабат сынау раундлар санын саклый. Рәсми вакыт чыгы 250 миллисекунта, кабат сынау ике раунд.

`parse_resolv_conf` һәм `parse_host_file` таза текст анализ функцияселәре, файл системасына керми. `load_system_cfg` платформа файлларын укый һәм бастыруга тутыра; файллар юк булганда циклик сервер һәм буш хост таблицасы саклана.

## Кэш интерфейсы

`DnsCache` `QueryKey` ачкычы белән адрес исемлекләрен саклый. `insert` секундлы TTL буенча яза, `get` укый һәм LRU тәртибен яңарты, `evict_expired` истәргән керемнәрне тизән чистарта. Кэш ясалганда төп контекстка инде кергән булса, автоматик 1 Hz кайтару хуксы теркәлә.

## Ярыш интерфейсы

`interleave_addr_li` IPv6, IPv4 алышкан рәвештә максат адрес исемлеген җыя.

`race_resolve` ике нәсел адресларын параллель чиелә, беренче килгән нәсел тизән кулланыла, икенче нәсел 50 миллисекунта өстәү вакыты ала.

`race_connect` бирелгән аралык белән алыш-балаш тоташу сынауларын башлата, беренче уңышлы нәтиҗә кайтканнан соң калган бурычларны cancel итә.

`connect_happy` `tcp` мохит ачылганда файдалана, чиеләү, адресларны аралаш куйу һәм тоташу ярышын бер чакыруга бәйләп кайтара, җиңүче агымны һәм каршы як адресын кайтара.
