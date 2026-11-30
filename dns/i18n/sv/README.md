[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hios DNS-upplösningsskikt. Det utför domänsläkningar i ett enkärnigt asynkront runtime och släpar inte längre synkrona blockerande anrop som `getaddrinfo` in i en trådpool. Socket hämtas från [hio_net](https://docs.rs/hio_net) och in-/utdata-driverskicket från [hio_trait](https://docs.rs/hio_trait)。

Förfrågningspaketen skrivs till en fast stackbuffert och svarierna tolkas på det ursprungliga paketet; tolkningsresultat cachas i kärnan enligt TTL och parallella förfrågningar med samma namn skickar endast ett nätverkspaket. Dubbla-stack-domäner slås parallellt enligt RFC 8305 för `A` och `AAAA`, varefter en växelvis adresslista används för kapplöpande anslutning.

## Centrala egenskaper

- Hapgångsfritt kodning/avkodning: `encode_query` skriver frågan till en 512 bytes stackarray, `decode_reply` läser svaret på plats. Komprimerade pekare tillåter enbart strikt bakåtgång, antalet hopp, målgrens och namnlängd har alla tak; maliciösa looppekare ger `PointerLoop` eller `MalformedPkt`.
- Kompakt TTL-cache: dubbelkopplad LRU med fast tak, platser återanvänds från ledigkedjan och cachen växer inte längre efter taket. Varje post registrerar absolut utgångstid och en 1 Hz-reklamationshook rensar utgångna poster.
- Pågående förfrågningsfusion: parallella förfrågningar för samma `(domän, typ)` delar en `Notify`, endast den första anroparen åtkommer nätverket och övriga väckes och läser samma resultat. Vid ledarens avbrott publiceras ett timeoutresultat så att senare anroparen inte hänger kvar permanent.
- Dubbelt-stack-kapplöpning: fråga samtidigt `AAAA` och `A`, den framgångsrika familjen används omedelbart; om `A` lyckas först får den andra familjen 50 millisekunders uppföljningstid, om en familj misslyckas eller är tom fortsätter den andra till sin egen förfråganstid utan att avbryta tidigt på grund av en familjs misslyckande. Vid anslutning sorteras IPv6/IPv4 växelvis med 250 millisekunders mellanrum; vid misslyckande av den enda pågående försöken startas nästa adress omedelbart och den första lyckade anslutningen avbryter alla förlorande uppgifter och återfår deras socket.
- Två stigar för UDP och TCP: vanliga svar gås via UDP; med `tcp`-egenskapen och ett driv som implementerar `TcpDriver` byts avskurna svar automatiskt till TCP-frågor med tvåbyteslängdprefix.
- Systemkonfiguration: `load_system_cfg` läser `/etc/resolv.conf` och `/etc/hosts`. Vid saknade fileråterfaller till `127.0.0.1:53` och tom värdtabell, beteendet är konsekvent i sandlåda och Miri.

## Modulsstruktur

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` och komprimeringspekarskydd.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` och `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU-platstabell och pågående förfrågningsfusion.
- `src/resolver.rs`: `Resolver`, hanterar värdtabell, cache, UDP-frågor och TCP-återgång.
- `src/eyeball.rs`: adressväxling, dubbel-stack-släkningskapplöpning och anslutningskapplöpning.
- `examples/dns_resolve.rs`: komplett demo av läsning, adressväxling och kapplöpning.

## Användningsexempel

Följande fullt körbart exempel motsvarar `examples/dns_resolve.rs`:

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

## Läsgränssnitt

`Resolver::resolve` hämtar i ordningen värdtabell, TTL-cache, pågående fusion, UDP-fråga och returnerar en adresslista för den begärda typen. Domäner konverteras till små bokstäver och slutpunkten tas bort; IP-literaler returneras som de är.

`Resolver::resolve_auto` är tillgänglig med `tcp`-egenskapen. Den går först via samma UDP-stig, byter automatiskt till TCP-fråga vid avskuren flagga och skriver det kompletta resultatet till samma cache.

`connect_happy` använder också `Resolver::resolve_auto` för dubbel-stack-adressläsning, så att avskurna UDP-svar först kompletteras via TCP innan de går in i anslutningskapplöpningen.

`Resolver::new` använder systemklocka och standardcache; `Resolver::with_cache` accepterar anpassad cache för testning eller delning av befintliga resultat.

## Kod/Avkodningsgränssnitt

`QType` representerar `A` eller `AAAA`. `encode_query` skriver en rekursiv fråga i anroparens 512-bytes array och returnerar längden; `decode_reply` validerar transaktionsnummer, svarsbitar och komprimerade pekare, extraherar avskuren flagga, minimat TTL och adressposter.

## Konfigurationsgränssnitt

`DnsCfg` lagrar serverlista, värdtabell, enstegstid och antalet omprövningsrondor. Standardtid 250 millisekunder, två omprövningsrondor.

`parse_resolv_conf` och `parse_host_file` är ren textparserfunktioner som inte åtkommer filsystemet. `load_system_cfg` läser plattformens filer och fyller i konfigurationen; vid saknade filer behålls loopback-server och tom värdtabell.

## Cachesgränssnitt

`DnsCache` lagrar adresslistor nycklade på `QueryKey`. `insert` skriver med sekundnivå-TTL, `get` läser och uppdaterar LRU-ordning, `evict_expired` rensar utgångna poster omedelbart. Om cachen skapas i en kärnkontext registreras automatiskt en 1 Hz-reklamationshook.

## Kapplöpningsgränssnitt

`interleave_addr_li` genererar en växelvis IPv6/IPv4-måladresslista.

`race_resolve` läser två adressfamiljer parallellt, den först tillbjudna familjen används omedelbart och den andra får 50 millisekunders uppföljningstid.

`race_connect` startar anslutningsförsök ett i taget med angivet mellanrum; när första lyckade resultatet returneras avbryts övriga uppgifter.

`connect_happy` är tillgänglig med `tcp`-egenskapen, kombinerar läsning, adressväxling och anslutningskapplöpning i ett enda anrop och returnerar den vinnande strömmen samt motpartens adress.
