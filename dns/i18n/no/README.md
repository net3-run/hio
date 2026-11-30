[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hios DNS-lagsnivå. Det utfører domeneoppslag i en enkeltkjernet asynkron kjører, uten å kaste synkron blokkerende kall som `getaddrinfo` inn i trådpoolen. Sokkeler hentes fra [hio_net](https://docs.rs/hio_net), og kontrakten for send/mottak-drev hentes fra [hio_trait](https://docs.rs/hio_trait).

Forspørselspakker skrives til en fast stakkpuffert, og responsen tolkes i originalpakken; resultater oppbevares i en kjerneintern caché etter TTL, og samtidige oppslag med samme navn sender kun én nettopakke. Dual-stack-domener løses parallelt for `A` og `AAAA` i henhold til RFC 8305, deretter konkurreres om tilkobling ved hjelp av en vekslevis addresseliste.

## Hovedfunksjoner

- Heap-fri kodek: `encode_query` skriver spørringen til en 512-bytes stakkarray, `decode_reply` leser responsen i stedet. Kompreserte pekere tillater kun strengt bakoverhopp, med øvre grenser for antall hopp, målrand og navnelengde; ondsinnete løkkepekere gir `PointerLoop` eller `MalformedPkt`.
- Kompakt TTL-caché: dobbeltlenket LRU med fast øvre gren, slott gjenvinnes fra en ledig liste, og cachéen stopper å vokse når grenen er nådd. Hvert element registrerer et absolutt utløpstidspunkt, og en 1 Hz-ryddingshak fjerner utgåtte elementer.
- Sammenstilling av løpende spørringer: Samtidige spørringer med samme `(domene, type)` deler én `Notify`; kun den første kalleren aksesserer nettverket, de andre leser samme resultat etter å være våknet. Hvis lederen oppheves, publiseres et timeout-resultat, og sent ankomne henger ikke fast permanent.
- Dual-stack-løp: `AAAA` og `A` spørres parallelt, den først vellykkede familien brukes umiddelbart; når `A` lykkes først, får den andre familien 50 millisekunders oppkjæringstid. Når én familie feiler eller er tom, venter den andre til sin egen spørringstid ut, og gir ikke opp tidlig pga. én families mislykkelse. Ved tilkobling sorteres vekslevis IPv6 og IPv4, og forsøk starter med 250 millisekunders intervall; når det eneste løpende forsøket feiler, starter neste adresse umiddelbart, og den første vellykkede tilkoblingen opphever alle taperende oppgaver og gjenvinner deres sokkeler.
- To stier for UDP og TCP: vanlige svar går via UDP; når `tcp`-egenskapen er aktivert og drevet implementerer `TcpDriver`, endres svar med avklippsflag automatisk til en TCP-spørring med to-byte lengdeforvalg.
- Systemkonfigurasjon: `load_system_cfg` leser `/etc/resolv.conf` og `/etc/hosts`. Når filer mangler, tilbakes til `127.0.0.1:53` og tom verdtavle; adferden er konsistent i sandbox- og Miri-miljøer.

## Modulsestruktur

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` og beskyttelse mot kompreserte pekere.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` og `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU-slottetabell og sammenstilling av løpende spørringer.
- `src/resolver.rs`: `Resolver`, ansvarlig for verdtavle, caché, UDP-spørringer og TCP-tilbakefall.
- `src/eyeball.rs`: veksling av adresser, dual-stack-løpsløsning og tilkoblingsløp.
- `examples/dns_resolve.rs`: full demonstrasjon av løsing, veksling av adresser og løp.

## Brukseksempel

Følgende fullt kjørbar eksempel tilsvarer `examples/dns_resolve.rs`:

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

## Oppslagsgrensesnitt

`Resolver::resolve` henter verdier i rekkefølge: verdtavle, TTL-caché, sammenstilling av løpende, UDP-spørring; returnerer addresseliste for den forespurte typen. Domener konverteres til små bokstaver og slutt-punktet fjernes; IP-literaler returneres uendret.

`Resolver::resolve_auto` er tilgjengelig når `tcp`-egenskapen er aktivert. Den går først gjennom samme UDP-sti, endrer automatisk til TCP-spørring etter mottak av avklippsflag, og skriver det komplette resultatet til samme caché.

`connect_happy` løser også dual-stack-adresser via `Resolver::resolve_auto`, så avklippede UDP-svar fullføres først via TCP før de går inn i tilkoblingsløpet.

`Resolver::new` bruker systemklokke og standard caché; `Resolver::with_cache` aksepterer en tilpasset caché, noe som er nyttig for testing eller deling av eksisterende resultater.

## Kodekgrensesnitt

`QType` representerer `A` eller `AAAA`. `encode_query` skriver en rekursiv spørring til kallerens 512-bytes array og returnerer lengden; `decode_reply` validerer transaksjons-ID, svarsbit og kompreserte pekere, og ekstraherer avklippsflag, minste TTL og adresseposter.

## Konfigurasjonsgrensesnitt

`DnsCfg` lagrer navneserverliste, verdtavle, enkeltspørringstid og antall gjentakingsrunder. Standardtid er 250 millisekunder, to gjentakingsrunder.

`parse_resolv_conf` og `parse_host_file` er rene tekstparsing-funksjoner og aksesserer ikke filsystemet. `load_system_cfg` leser plattformfiler og fyller inn konfigurasjonen; når filer ikke eksisterer, beholtes loopback-serveren og tom verdtavle.

## Cache-grensesnitt

`DnsCache` lagrer addresselister med `QueryKey` som nøkkel. `insert` skriver med sekund-nivå TTL, `get` leser og fornyer LRU-rekkefølgen, `evict_expired` rydder umiddelbart utgåtte elementer. Når cachéen opprettes i kjernekontekst, registreres en 1 Hz-ryddingshak automatisk.

## Løpsgrensesnitt

`interleave_addr_li` genererer en vekslevis IPv6 og IPv4 addresseliste.

`race_resolve` løser to addressefamilier parallelt, den først ankomne familien brukes umiddelbart, den andre familien får 50 millisekunders oppkjæringstid.

`race_connect` starter tilkoblingsforsøk én for én med gitt intervall, og når det første vellykkede resultatet returneres, oppheves de gjenstående oppgavene.

`connect_happy` er tilgjengelig når `tcp`-egenskapen er aktivert, kombinerer løsing, veksling av adresser og tilkoblingsløp i ett kall, og returnerer den vinnende strømmen og motpartens adresse.
