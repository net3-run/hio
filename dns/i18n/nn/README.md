[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

DNS-oppløysingslaget til hio. Det gjer domenenamnoppslag i eit asynkront køyremiljø med éi kjerne, i staden for å kaste synkrone blokkerande kall som `getaddrinfo` over i ein trådpool. Soklane kjem frå [hio_net](https://docs.rs/hio_net), og drivarkontrakten for sending og mottak kjem frå [hio_trait](https://docs.rs/hio_trait).

Spørjepakken vert skriven til ein fast stakkbuffer, og svaret vert parsa i den opphavlege pakken; oppløysingsresultata vert hurtiglagra i kjernen etter TTL, og samtidige spørjingar om same namn sender berre éi nettverkspakke. Dobbeltstakk-domenenamn vert oppløyste parallelt for `A` og `AAAA` etter RFC 8305, og deretter vert det starta eit tilkoplingskappløp med ei fletta adresseliste.

## Kjerneeigenskapar

- Koding og dekoding utan heap-samansetting: `encode_query` skriv spørsmålet til ein array på 512 byte på stakken, og `decode_reply` les svaret på staden. Komprimeringspekarar får berre hoppe strengt bakover, og både talet på hopp, målgrensene og namnelengda har øvre grenser; vondsinna sykliske pekarar gjev `PointerLoop` eller `MalformedPkt`.
- Kompakt TTL-hurtiglager: Ei dobbeltlenka LRU med fast øvre grense, der plassane vert gjenbrukte frå lista over ledige plassar, og hurtiglageret ikkje veks vidare etter at grensa er nådd. Kvar oppføring lagrar eit absolutt utløpstidspunkt, og ein oppryddingskrok på 1 Hz fjernar utløpne oppføringar.
- Samanslåing av pågåande spørjingar: Samtidige spørjingar om same `(domenenamn, type)` deler éin `Notify`; berre den fyrste kallaren går på nettverket, og resten les same resultatet etter at dei er vekte. Når leiaren vert kansellert, vert det òg publisert eit tidsavbrotsresultat, slik at seinare kallarar ikkje heng for alltid.
- Dobbeltstakk-kappløp: Fyrst vert det spurt etter `AAAA` og `A` samtidig, og familien som lykkast, vert teken i bruk med det same; når `A` lykkast fyrst, får den andre familien 50 millisekund til å hente inn, og når éin familie mislykkast eller er tom, held den andre fram til eiga spørjing får tidsavbrot, utan å gje opp tidleg fordi éin familie mislykkast. Ved tilkopling vert adressene sorterte vekselvis etter IPv6 og IPv4, og forsøka startar med 250 millisekund mellomrom; når det einaste pågåande forsøket mislykkast, startar neste adresse med det same, og den fyrste vellukka tilkoplinga kansellerer alle tapande oppgåver og frigjer soklane deira.
- To vegar, UDP og TCP: Vanlege svar går over UDP; når `tcp`-featuren er aktivert og drivaren implementerer `TcpDriver`, vert svar med avkortingsflagg automatisk gjort om til TCP-spørjingar med eit lengdeprefiks på to byte.
- Systemkonfigurasjon: `load_system_cfg` les `/etc/resolv.conf` og `/etc/hosts`. Når filene manglar, fell han tilbake på `127.0.0.1:53` og ei tom vertstabell, og åtferda er den same i sandkasser og under Miri.

## Modulstruktur

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` og vern mot komprimeringspekarar.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` og `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU-plasstabellen og samanslåing av pågåande spørjingar.
- `src/resolver.rs`: `Resolver`, som tek seg av vertstabellen, hurtiglageret, UDP-spørjingar og TCP-fallback.
- `src/eyeball.rs`: Adressefletting, kappløp ved dobbeltstakk-oppløysing og tilkoplingskappløp.
- `examples/dns_resolve.rs`: Full demonstrasjon av oppløysing, adressefletting og kappløp.

## Bruksdøme

Det fullstendige, køyrbare dømet under svarar til `examples/dns_resolve.rs`:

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

## Oppløysingsgrensesnitt

`Resolver::resolve` hentar verdiar i rekkjefølgja vertstabell, TTL-hurtiglager, samanslåing av pågåande spørjingar og UDP-spørjing, og returnerer ei liste over adresser av den etterspurde typen. Domenenamn vert konverterte til små bokstavar og får avsluttande punktum fjerna; IP-literalar vert returnerte direkte som dei er.

`Resolver::resolve_auto` er tilgjengeleg når `tcp`-featuren er aktivert. Han går fyrst same UDP-veg, og når han får eit avkortingsflagg, går han automatisk over til TCP-spørjing og skriv det fullstendige resultatet inn i same hurtiglager.

`connect_happy` oppløyser òg dobbeltstakk-adresser via `Resolver::resolve_auto`, så ved avkorta UDP-svar vert det fyrst gjort eit TCP-oppslag før tilkoplingskappløpet startar.

`Resolver::new` brukar systemklokka og standard-hurtiglager; `Resolver::with_cache` tek imot eit tilpassa hurtiglager, noko som gjer det enkelt å teste eller dele eksisterande resultat.

## Grensesnitt for koding og dekoding

`QType` står for `A` eller `AAAA`. `encode_query` skriv ei rekursiv spørjing i arrayet på 512 byte hos kallaren og returnerer lengda; `decode_reply` validerer transaksjonsnummeret, responsbiten og komprimeringspekarane, og hentar ut avkortingsflagget, minste TTL og adressepostane.

## Konfigurasjonsgrensesnitt

`DnsCfg` lagrar lista over namneserverar, vertstabellen, tidsavbrot per forsøk og talet på nye forsøksrundar. Standard tidsavbrot er 250 millisekund, og det vert prøvd på nytt i to rundar.

`parse_resolv_conf` og `parse_host_file` er reine tekstparsingsfunksjonar som ikkje går på filsystemet. `load_system_cfg` les plattformfilene og fyller inn konfigurasjonen; når filene ikkje finst, vert loopback-serveren og den tomme vertstabellen behaldne.

## Hurtiglagergrensesnitt

`DnsCache` lagrar adresselister med `QueryKey` som nøkkel. `insert` skriv med TTL i sekund, `get` les og oppdaterer LRU-rekkjefølgja, og `evict_expired` fjernar utløpne oppføringar med det same. Dersom kjernesamanhengen allereie er aktiv når hurtiglageret vert oppretta, vert oppryddingskroken på 1 Hz registrert automatisk.

## Kappløpsgrensesnitt

`interleave_addr_li` lagar ei måladresseliste som vekslar mellom IPv6 og IPv4.

`race_resolve` oppløyser dei to adressefamiliane parallelt; familien som kjem fyrst, vert teken i bruk med det same, og den andre får 50 millisekund til å hente inn.

`race_connect` startar tilkoplingsforsøk eit etter eit med det oppgjevne mellomrommet, og når det fyrste vellukka resultatet er returnert, vert resten av oppgåvene kansellerte.

`connect_happy` er tilgjengeleg når `tcp`-featuren er aktivert, og samlar oppløysing, adressefletting og tilkoplingskappløp i eitt kall. Han returnerer den vinnande straumen og motpartsadressa.
