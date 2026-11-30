[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

DNS-onthooldlaag vir hio. Dit voltooi domeinnaamnavrae binne 'n enkeldraad asinkrone runtime en gooi nie meer sinchroniese blokkerende aanrope soos `getaddrinfo` na 'n draadjiepoel nie. Sokkels kom van [hio_net](https://docs.rs/hio_net), en stuur/ontvang-rywendraadkontraktes kom van [hio_trait](https://docs.rs/hio_trait).

Navraagbekke word in 'n vaste stelselgrootte geskrif, en antwoorde word op die oorspronklike bepek ontleed; ontledingsresultate word volgens TTL in-kern gebu, en concurrente navrae met dieselfde naam stuur slegs een netwerkbepek. Dubbelstapel domeine word parallel as `A` en `AAAA` ontled volgens RFC 8305, waarna 'n afwisselende adreslys vir 'n verbindingwedloop gebruik word.

## Kernkenmerke

- Kodeering en ontkodeering sonder staphop-opsameenvoeging: `encode_query` skryf die navraag na 'n 512-byt stelselarray, en `decode_reply` lees die antwoord op sy plek. Gekomprimeerde wysers permitteer slegs streng agterwaartse spronge; die aantal spronge, teikengrense en naamlengte het alle begrensings, en bose sirkelvormige wysers lewer `PointerLoop` of `MalformedPkt`.
- Kompakte TTL-bu: 'n dubbelgekoppelde LRU met 'n vaste limiet, waar slote van 'n vrye-lys hergebruik word en die bu na die limiet toe nie verder groei nie. Elke item registreer 'n absolute vervaldagtyd, en 'n 1 Hz-opruimhaak verwyder oorgeleë items.
- Samervlegting van uitstaande navrae: concurrente navrae met dieselfde `(domein, tipe)` deel 'n `Notify`; slegs die eerste aanroeper bereik die netwerk, terwyl ander aanroeper na wekkering dieselfde resultaat lees. Wanneer die leier opgehef word, word 'n timeout-resultaat ook vrygestel, sodat laterkomende nie permanent opgehang bly nie.
- Dubbelstapel-wedloop: eers word gelyktydig `AAAA` en `A` navraag; die suksesvolle familie word onmiddellik gebruik. Wanneer `A` eers sukses is, kry die ander familie 50 millisekonde naaslooptyd; wanneer een familie misluk of leeg is, wag die ander familie aan tot sy eie navraag timeout, en gee nie weens een familie se mislukking vroeer op nie. By verbinding word adressies in afwisselende IPv6, IPv4 volgorde gesorteer, met 250 millisekonde interval begin pogings; wanneer die enigste uitstaande poging misluk, word die volgende adres onmiddellik begin; die eerste suksesvolle verbinding sal alle mislukte taken ophef en hul sokkels herwin.
- Twee paaie: UDP en TCP. Gewone antwoorde gaan via UDP; wanneer die `tcp`-kenmerk geaktfiveer is en die rywendraaad `TcpDriver` implementeer, word antwoorde met 'n afkapmerk outomaties omgeskakel na 'n TCP-navraag met 'n twee-byt lengtevoorvoegsel.
- Stelselkonfigurasie: `load_system_cfg` lees `/etc/resolv.conf` en `/etc/hosts`. As lêers ontbreek, val terug na `127.0.0.1:53` en 'n leë gasheerlys; gedrag bly konsistent in sandbak- en Miri-omgewings.

## Modulstruktuur

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` en gekomprimeerde wyserverdediging.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` en `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU-slotetabel en samervlegting van uitstaande navrae.
- `src/resolver.rs`: `Resolver`, verantwoordelik vir die gasheerlys, bu, UDP-navrae en TCP-terugsval.
- `src/eyeball.rs`: adresafwisseling, dubbelstapel-ontledingswedloop en verbindingwedloop.
- `examples/dns_resolve.rs`: Volledige demoonstraksie van ontleding, adresafwisseling en wedloop.

## Gebruiksvoorbeelde

Die volgende volledig uitvoerbare voorbeeld korrespondeer met `examples/dns_resolve.rs`:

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

## Ontleedingskoppelvlak

`Resolver::resolve` haal waardes op in die volgorde: gasheerlys, TTL-bu, uitstaande samervlegting, UDP-navraag, en terug die versoepte tipe se adreslys. Domeine word eenvormig na kleinletters omgeskakel en die agterste punt verwyder; IP-letterlikes word direk na hulself teruggegee.

`Resolver::resolve_auto` is beskikbaar wanneer die `tcp`-kenmerk geaktfiveer is. Dit volg eers dieselfde UDP-paadjie, en by ontvangs van 'n afkapmerk word outomaties oor na 'n TCP-navraag geskakel, en die volledige resultaat word in dieselfde bu geskryf.

`connect_happy` ontled dubbelstapel adresse ook via `Resolver::resolve_auto`, dus volg 'n afgekapte UDP-antwoord eers die TCP-pad voordat dit in die verbindingwedloop binnedring.

`Resolver::new` gebruik die stelselklok en die standaard-bu; `Resolver::with_cache` aanvaar 'n aangepasde bu, handig vir toetse of om bestaande resultate te deel.

## Kodeer/ontkodeer-koppelvlak

`QType` verteenwoordig `A` of `AAAA`. `encode_query` skryf 'n rekursiewe navraag in die aanroeper se 512-byt array en terug die lengte; `decode_reply` valideer die transaksienommer, antwoordbit en gekomprimeerde wysers, en extrah die afkapmerk, minimum TTL en adresrekords.

## Konfigurasiekoppelvlak

`DnsCfg` stoor die namebedienerlys, gasheerlys, enkel-timelimit en herhaalronde-aantal. Standaard-timelimit is 250 millisekonde, met twee herhaalrondes.

`parse_resolv_conf` en `parse_host_file` is suiwer tekstonleedingsfunksies wat nie die lêerstelsel aanspreek nie. `load_system_cfg` lees platformlêers en vul die konfigurasie; as lêers nie bestaan nie, bly die lusnamebediener en 'n leë gasheerlys behoue.

## Bukoppelvlak

`DnsCache` gebruik `QueryKey` as sleutel om adreslyste te stoor. `insert` skryf met sekonde-TTL, `get` lees en vernuwe die LRU-volgorde, `evict_expired` skuif oorgeleë items onmiddellik. By skepping van die bu, as reeds in kernkonteks, word 'n 1 Hz-opruimhaak outomaties geregistreer.

## Wedloopkoppelvlak

`interleave_addr_li` genereer 'n teikenadreslys in afwisselende IPv6, IPv4 volgorde.

`race_resolve` ontled die twee adresfamilies parallel; die eerste wat aandruk word onmiddellik gebruik, en die ander kry 50 millisekonde naaslooptyd.

`race_connect` begin verbindingpogings een vir een met 'n gespesifiseerde interval; nadat die eerste suksesvolle resultaat terugkeer, word die res van die taken opgehef.

`connect_happy` is beskikbaar wanneer die `tcp`-kenmerk geaktfiveer is; dit kombineer ontleding, adresafwisseling en verbindingwedloop in 'n enkele aanroep, en terug die wenner stroom en die ander kant se adres.
