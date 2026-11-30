[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio's DNS-resolutionslag. Det udfører domæneopslag i en enkeltkerneasynkron runtime og undgår at kaste synkrone, blokerende kald som `getaddrinfo` ud i trådpoolen. Sockeder leveres af [hio_net](https://docs.rs/hio_net), og I/O-styringskontrakten stammer fra [hio_trait](https://docs.rs/hio_trait).

Spørgselsbeskeder skrives til en fast stakkobuffer, og svarene parse's på den oprindelige besked; de parsete resultater cache's efter TTL i kerne, og samtidige opslag med samme navn udsender kun én netværksbesked. Dual-stack-domæner løses parallel efter RFC 8305 for `A` og `AAAA`, hvorefter en skiftende adresseliste bruges til konkurrence ved opbygning af forbindelse.

## Kærnemæssige egenskaber

- Koder uden heap-konkatering: `encode_query` skriver spørgsmålet til et 512 byte stort stakkarræ, og `decode_reply` læser svaret på plads. Komprimerede pointer tillader kun strengt baglæns spring; antallet af spring, målgrenser og navnelængde har alle grænser, og ondsinnede loop-pointer vil udløse `PointerLoop` eller `MalformedPkt`.
- Kompakt TTL-cache: Dobbeltlænket LRU med fast grænse, hvor pladser genbruges fra en ledig list; cache'ns stør fastes når grænsen er nået. Hver post registrerer et absolut udløbetidspunkt, og en 1 Hz genopvindingskrog fjerner forældede poster.
- Samling af igangværende opslag: Samtidige opslag for samme `(domæne, type)` deler én `Notify`; kun den første kalder tilgår netværket, mens de øvrige kalder læser samme resultat efter opvågning. Hvis lederen afbrydes, offentliggøres et timeout-resultat, så senere kalder ikke hænger evigt.
- Dual-stack-konkurrence: Først foretages forespørgsler til `AAAA` og `A` simultant; den første succesrige familie bruges straks. Hvis `A` lykkes først, får den anden familie 50 millisekunders ophentningstid. Hvis en familie fejler eller er tom, fortsætter den anden familie, indtil sin egen forespørgselstid udløber, uden at give tidligt op på grund af én families fejling. Ved forbindelsesoprettning sorteres IPv6- og IPv4-adresser skiftevis, med 250 millisekunders interval for start af forsøg; hvis det eneste igangværende forsøg fejler, starter næste adresse straks, og den første vellykkede forbindelse afbryder alle tabende opgaver og genindsamler deres sockeder.
- To stier – UDP og TCP: Normale svar uses UDP; med `tcp`-feature aktiveret og `TcpDriver` implementeret skiftes trunkeerede svar automatisk til TCP-forespørgsel med to bytes længdeforpræfiks.
- Systemkonfiguration: `load_system_cfg` læser `/etc/resolv.conf` og `/etc/hosts`. Ved manglende filer falder man tilbage til `127.0.0.1:53` og en tom værteliste; opførsel er ens i sandbox- og Miri-miljø.

## Modulstruktur

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` og beskyttelse mod komprimerede pointer.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` og `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU-pladsetabel og samling af igangværende opslag.
- `src/resolver.rs`: `Resolver`, ansvarlig for værteliste, cache, UDP-forespørgsel og TCP-tilbageslåing.
- `src/eyeball.rs`: Adresseskiftning, dual-stack opløsningskonkurrence og forbindelseskonkurrence.
- `examples/dns_resolve.rs`: Fulldemonstration af opløsning, adresseskiftning og konkurrence.

## Brugsexample

Følgende fuldt kørbart eksempel svarer til `examples/dns_resolve.rs`:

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

## Opløsningsgrænseflade

`Resolver::resolve` henter i rækkefølgen: værteliste, TTL-cache, igangværende samling, UDP-forespørgsel, og returnerer adresseliste for den anmodede type. Domænenavne normaliseres til små bogstaver med endelig prikk fjernet; IP-literaler returneres direkte som sig selv.

`Resolver::resolve_auto` er tilgængeligt når `tcp`-feature er aktiveret. Det følger først samme UDP-sti, skifter automatisk til TCP-forespørgsel ved trunkeeret svar og skriver det fulde resultat til den samme cache.

`connect_happy` bruger også `Resolver::resolve_auto` til dual-stack opløsning, så trunkeerede UDP-svar først udfyldes via TCP, før forbindelseskonkurrence påbegyndes.

`Resolver::new` bruger systemuret og standardcache; `Resolver::with_cache` accepterer en tilpasset cache, hvilket gør det nemmere at teste eller dele eksisterende resultater.

## Kodekgrænseflade

`QType` repræsenterer `A` eller `AAAA`. `encode_query` skriver en rekursiv forespørgsel i kalderens 512 byte store array og returnerer længden; `decode_reply` validerer transaktionsnummer, svarbit og komprimerede pointer og udtrækker trunkeeret flag, minimum TTL og adresseposter.

## Konfigurationsgrænseflade

`DnsCfg` gemmer navneserverliste, værteliste, enkelt timeout og antal genforsøgsrunder. Standard timeout er 250 millisekunder med to genforsøgsrunder.

`parse_resolv_conf` og `parse_host_file` er rene tekstparsefunktioner, der ikke tilgår filsystemet. `load_system_cfg` læser platformfiler og udfylder konfigurationen; ved manglende filer bevares loopback-server og tom værteliste.

## Cachegrænseflade

`DnsCache` gemmer adresselister med `QueryKey` som nøgle. `insert` skriver med sekundes TTL, `get` læser og opdaterer LRU-rækkefølgen, og `evict_expired` fjerner forældede poster med det samme. Når cache oprettes i en kerne-kontekst, registreres en 1 Hz genopvindingskrog automatisk.

## Konkurrencegrænseflade

`interleave_addr_li` genererer en skiftende liste over måladresser, alternerende IPv6 og IPv4.

`race_resolve` opløser de to adressefamilier parallel; den første, der når frem, bruges straks, mens den anden får 50 millisekunders ophentningstid.

`race_connect` starter forbindelsesforsøg én ad gangen med givet interval; når det første vellykkede resultat returneres, afbrydes de øvrige opgaver.

`connect_happy` er tilgængeligt med `tcp`-feature aktiveret; den samler opløsning, adresseskiftning og forbindelseskonkurrence i ét kald og returnerer den vindende stream samt modpartens adresse.
