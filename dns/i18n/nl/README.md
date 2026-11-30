[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

De DNS-oplossingslaag van hio. Het voert domeinnaamopvragen uit in de single-core asynchrone runtime en plaatst synchrone blokkerende aanroepen zoals `getaddrinfo` niet meer in een threadpool. Sockets komen van [hio_net](https://docs.rs/hio_net); het stuurcontract voor verzenden en ontvangen komt van [hio_trait](https://docs.rs/hio_trait).

Query-pakketten worden in een vaste stackbuffer geschreven; antwoorden worden in het oorspronkelijke pakket geparsed. Geparste resultaten worden per TTL in de kernel gecached; concurrente queries met dezelfde naam zorgen voor slechts één netwerkbericht. Dual-stack domeinen worden parallel opgelost als `A` en `AAAA` volgens RFC 8305, waarna de connectiewedstrijd met een geïntervallen adreslijst plaatsvindt.

## Kernfuncties

- Codering/decodering zonder heap-allocatie: `encode_query` schrijft de vraag in een stackarray van 512 bytes; `decode_reply` leest het antwoord op de oorspronkelijke plek. Compressievijzers mogen alleen strikt naar achteren springen; het aantal sprongen, de doelgrenzen en de naamslengte zijn begrensd. Kwade cirkelvijzers leveren `PointerLoop` of `MalformedPkt` op.
- Compacte TTL-cache: een dubbelgelinkte LRU met vaste limiet, waarbij slots uit een vrijelijst hergebruikt worden; de cache groeit niet meer nadat het maximum is bereikt. Elke entry bevat een absolute vervaltijd; een ophaalhaak met 1 Hz ruimt verlopen entries op.
- Merging van lopende queries: concurrente queries met hetzelfde `(domein, type)` delen één `Notify`; alleen de eerste aanroeper gaat naar het netwerk, de overige aanroeperen lezen na het wakker worden hetzelfde resultaat. Als de leader geannuleerd wordt, wordt een time-out-resultaat gepubliceerd zodat laterkomende aanroeperen niet permanent hangen.
- Dual-stack wedstrijd: eerst gelijktijdig `AAAA` en `A` opvragen; de eerst geslaagde familie wordt onmiddellijk gebruikt. Als `A` eerst slaagt, krijgt de andere familie een inhaaltermijn van 50 milliseconden. Als één familie faalt of leeg is, wacht de andere familie totdat de eigen query time-out is; een mislukking van één familie leidt niet tot voorafgaand opgeven. Bij het maken van de connectie worden adressen in wisselende IPv6- en IPv4-volgorde gesorteerd en pogingen op intervallen van 250 milliseconden gestart. Bij falen van de enige lopende poging wordt onmiddellijk het volgende adres gestart; de eerste geslaagde connectie annuleert alle verloren taken en hergebruikt hun sockets.
- Twee paden, UDP en TCP: gewone antwoorden gaan via UDP; met de `tcp`-feature geactiveerd en de driver implementeert `TcpDriver`, worden antwoorden met de truncatievlag automatisch omgezet naar TCP-query's met een tweebytelengtevoorvoegsel.
- Systeemconfiguratie: `load_system_cfg` leest `/etc/resolv.conf` en `/etc/hosts`. Bij ontbrekende bestanden wordt teruggevallen op `127.0.0.1:53` en een lege hosttabel; in sandbox- en Miri-omgevingen is het gedrag consistent.

## Moduulstructuur

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` en compressievijzer-bescherming.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` en `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU-sloten en merging van lopende queries.
- `src/resolver.rs`: `Resolver`, verantwoordelijk voor de hosttabel, cache, UDP-query's en TCP-fallback.
- `src/eyeball.rs`: adresintervallen, dual-stack resolutiewedstrijd en connectiewedstrijd.
- `examples/dns_resolve.rs`: volledige demonstratie van resolutie, adresintervallen en wedstrijd.

## Gebruiksvoorbeeld

Onderstaand volledig draaibaar voorbeeld komt overeen met `examples/dns_resolve.rs`:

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

## Resolutie-interface

`Resolver::resolve` haalt waarden op in de volgorde hosttabel, TTL-cache, lopende-merge en UDP-query, en geeft de adreslijst voor het gevraagde type terug. De domeinnaam wordt naar kleine letters omgezet en het achterste puntje wordt verwijderd; IP-literals worden direct naar zichzelf teruggestuurd.

`Resolver::resolve_auto` is beschikbaar met de `tcp`-feature. Het volgt eerst dezelfde UDP-pad, schakelt na ontvangst van de truncatievlag automatisch over naar een TCP-query en schrijft het volledige resultaat naar dezelfde cache.

`connect_happy` resoluteert eveneens via `Resolver::resolve_auto` voor dual-stack adressen, dus een getrunceerd UDP-antwoord wordt eerst via TCP aangevuld alvorens in de connectiewedstrijd te stappen.

`Resolver::new` gebruikt de systeemklok en de standaardcache; `Resolver::with_cache` accepteert een aangepaste cache, handig voor testing of delen van bestaande resultaten.

## Codec-interface

`QType` vertegenwoordigt `A` of `AAAA`. `encode_query` schrijft een recursieve query in het 512-byte-array van de aanroeper en geeft de lengte terug; `decode_reply` valideert het transactienummer, de response-bits en compressievijzers, en extrahert de truncatievlag, minimale TTL en adresrecords.

## Config-interface

`DnsCfg` bewaart de namenresolverlijst, hosttabel, individuele time-out en aantal retryrondes. Standaard time-out is 250 milliseconden, twee retryrondes.

`parse_resolv_conf` en `parse_host_file` zijn puur tekstparsfuncties zonder bestandssysteem-toegang. `load_system_cfg` leest platformbestanden en vult de configuratie; bij ontbrekende bestanden blijft de loopback-server en de lege hosttabel behouden.

## Cache-interface

`DnsCache` bewaart adreslijsten met `QueryKey` als sleutel. `insert` schrijft met een TTL in seconden, `get` leest en vernieuwt de LRU-volgorde, `evict_expired` ruimt verlopen entries direct op. Als de cache in een kernelcontext wordt aangemaakt, wordt automatisch een ophaalhaak van 1 Hz geregistreerd.

## Wedstrijd-interface

`interleave_addr_li` genereert in wisselende IPv6- en IPv4-volgorde de doeladreslijst.

`race_resolve` resoluteert parallel twee families adressen; de eerst aangekomene wordt onmiddellijk gebruikt, de andere krijgt een inhaaltermijn van 50 milliseconden.

`race_connect` start connectiepogingen één voor één op het opgegeven interval; na het eerste succesvolle resultaat worden de resterende taken geannuleerd.

`connect_happy` is beschikbaar met de `tcp`-feature en bundelt resolutie, adresintervallen en connectiewedstrijd in één aanroep; het geeft de winnende stream en het tegenpartijadres terug.
