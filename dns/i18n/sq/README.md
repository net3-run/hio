[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Shtresa e zgjidhjes DNS e hio. Ajo kryen kërkimet e emrave të domenit brenda një runtime asinkron me bërthorë të vetme, pa i hedhur më thirrjet sinkrone bllokuese si `getaddrinfo` në një pushtesë fushash. Soketet vijnë nga [hio_net](https://docs.rs/hio_net), ndërsa marrëveshja e drejtuesit për dërgim-përfitim vjen nga [hio_trait](https://docs.rs/hio_trait).

Paketet e kërkesave shkruhen në një bufer fikse mbi shtrydheshëm, ndërsa përgjigjet interpretohet mbi paketën origjinale; rezultati i zgjidhjes ruhet me TTL brenda bërthorës, dhe kërkesat e njëkohshme me të njëjtin emër kryhen me vetëm një paketë në rrugë. Domenet me dy-stak zgjidhen në paralel sipas RFC 8305 për `A` dhe `AAAA`, pastaj ndërthurin listën e adresave për garën e lidhjes.

## Veçori kryesore

- Kodek pa bashkim mbi shtesë: `encode_query` shkruan pyetjen në një rrjetë 512 bajtesh mbi shtrydheshëm, `decode_reply` lexon përgjigjen në vend. Treguesit e komprimimit lejojnë vetëm kthim strikt prapa, me kufiza për numrin e kthimeve, kufijtë e destinacionit dhe gjatësinë e emrit; tregues të keqformuar me rrotullim do të kthejnë `PointerLoop` ose `MalformedPkt`.
- Kosh TTL i ngjeshur: LRU me dy lidhje me kufi fikse, ku vendet ripërdoren nga lista e lirë, dhe koshi nuk rritet më përtej kufirit. Çdo njësi regjistron momentin absolut të skadimit, dhe një çapësojë 1 Hz pastron njisitë e skaduara.
- Bashkim i kërkesave në transit: Kërkesat e njëkohshme me të njëjtin `(emër, tipi)` pjestojnë një `Notify`; vetëm thirrësi i parë akseson rrugën, ndërsa të tjerët, pas zgjalljes, lexojnë të njëjtin rezultat. Nëse udhëheqësi anulohet, publikohet rezultat skadimi, dhe të vonuarit nuk mbahen përgjithmonë.
- Garë me dy-stak: Së pari kërkohen paralel `AAAA` dhe `A`; familja e suksesshme përdoret menjëherë; nëse `A` arrijtë para, familja tjetër fiton 50 milisekonda kohë ndjekjeje; nëse një familje dështon ose është bosh, familja tjetër pret deri në skadimin e vet, pa u braktisur për shkak të dështimit të vetëm një familje. Kur lidhet, adresat renditen me ndërthurje IPv6, IPv4 dhe tentativat nisin me intervale 250 milisekonda; kur tentativa e vetme në transit dështon, adresa tjetër nis menjëherë; lidhja e parë e suksesshme anulon të gjitha dështimet e mbetura dhe i rikthen soketet.
- Dy rrugë, UDP dhe TCP: Përgjigjet e zakonshme ecin me UDP; kur veçoria `tcp` është aktivizuar dhe drejtuesi implementon `TcpDriver`, përgjigjet me shenjën e prerjes kalohen automatikisht në kërkesë TCP me prefiks gjatësie dy bajtesh.
- Konfigurim sistemi: `load_system_cfg` lexon `/etc/resolv.conf` dhe `/etc/hosts`. Kur skedarët mungojnë, kthehet te `127.0.0.1:53` dhe tabela e bosh e pritësve; sjellja është e njëjtë edhe në sandbox dhe Miri.

## Struktura e moduleve

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` dhe mbrojtja nga treguesit e komprimimit.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` dhe `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, tabela e vendeve LRU dhe bashkimi i kërkesave në transit.
- `src/resolver.rs`: `Resolver`, përgjegjës për tabelën e pritësve, koshe, kërkesat UDP dhe rikthimin në TCP.
- `src/eyeball.rs`: ndërthurja e adresave, gara e zgjidhjes me dy-stak dhe gara lidhjeje.
- `examples/dns_resolve.rs`: demonstrim i plotë i zgjidhjes, ndërthurjes dhe garës.

## Shembull përdorimi

Shembulli i plotë dhe i ekzekutueshëm më poshtë përputhet me `examples/dns_resolve.rs`:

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

## Ndërfaqja e zgjidhjes

`Resolver::resolve` merr vlerat sipas rendit tabelës së pritësve, koshe me TTL, bashkimin në transit dhe kërkesës UDP, dhe kthen listën e adresave të tipit të kërkuar. Emri i domenit normalizohet në letra të vogla dhe hiqet pika mbrapsht; vlerat e drejtpërdrejta IP kthehen vetëveti.

`Resolver::resolve_auto` është i dësyshëm kur veçoria `tcp` është aktivizuar. Së pari ec me të njëjtën rrugë UDP; mbrapsht shenjës së prerjes, kalon automatikisht në kërkesë TCP dhe shkruan rezultatin e plotë në të njëjtin kosh.

`connect_happy` gjithashtu përdor `Resolver::resolve_auto` për të zgjidhur adresat me dy-stak, prandaj përgjigjet e prera UDP plotësohen së pari me TCP, pastaj hyjnë në garën e lidhjes.

`Resolver::new` përdor orën e sistemit dhe koshe default; `Resolver::with_cache` pranon një kosh të personalizuar, të dobishëm për testime ose për pjestim rezultatish ekzistues.

## Ndërfaqja e kodekut

`QType` përfaqëson `A` ose `AAAA`. `encode_query` shkruan një kërkesë rekursive në rrjetën 512 bajtesh të thirrësit dhe kthen gjatësinë; `decode_reply` verifikon numrin e transaksionit, bitin e përgjigjes dhe treguesit e komprimimit, dhe ekstragon shenjën e prerjes, TTL-in minimal dhe regjistrat e adresave.

## Ndërfaqja e konfigurimit

`DnsCfg` ruaj listën e shërbuesve të emrave, tabelën e pritësve, kohën e skadimit për kërkesë dhe numrin e raundëve ripërsëritjeje. Koha e skadimit default është 250 milisekonda, me dy raunde ripërsëritjeje.

`parse_resolv_conf` dhe `parse_host_file` janë funksione interpretimi teksti të pastër, pa aksesuar sistemin e skedarëve. `load_system_cfg` lexon skedarët e platformës dhe i plotëson në konfigurim; kur skedarët nuk ekzistojnë, ruhet shërbuesi me rrugë të mbyllur dhe tabela e bosh e pritësve.

## Ndërfaqja e koshe

`DnsCache` ruaj listat e adresave me çelës `QueryKey`. `insert` shkruan me TTL në sekonda, `get` lexon dhe rifreskon rendin LRU, `evict_expired` pastron menjëherë njisitë e skaduara. Nëse koshi krijohet brenda kontekstit të bërthorës, regjistron automatikisht një çapësojë 1 Hz.

## Ndërfaqja e garës

`interleave_addr_li` gjeneron listën e adresave destinacione me ndërthurje IPv6, IPv4.

`race_resolve` zgjidh paralel dy familje adresash; familja që mbërrin e para përdoret menjëherë, ndërsa familja tjetër fiton 50 milisekonda kohë ndjekjeje.

`race_connect` nis tentativat e lidhjes një nga një me intervalin e dhënë; pas kthimit të rezultati të parë suksesor, anulohen të gjitha detyrat e mbetura.

`connect_happy` është i dësyshëm kur veçoria `tcp` është aktivizuar; bashkon zgjidhjen, ndërthurjen e adresave dhe garën e lidhjes në një thirrje të vetme dhe kthen rrudhën fituese dhe adresën e përballë.
