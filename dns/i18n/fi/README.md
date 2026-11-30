[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio:n DNS-resolverkerros. Se suorittaa domain-kyselyt yksiydillisessä asynkronisessa runtime-ympäristössä eikä enää siirrä `getaddrinfo`-tyyppisiä synkronisia estäviä kutsuja vienninpooliin. Soketit tulevat [hio_net](https://docs.rs/hio_net)-kirjastosta, ja lähetys- ja vastaanottoajurisolmari [hio_trait](https://docs.rs/hio_trait)-kirjastosta.

Kyselyviestit kirjoitetaan kiinteään stack-muistiin, vastaukset parseerataan alkuperäisviestin päälle; tulokset cacheoitetaan TTL:n perusteella ydinmuistiin, ja saman nimen samanaikaisissa kyselyissä verkkoviesti lähetetään vain kerran. Dual-stack-domain-nimien `A`- ja `AAAA`-osoitteet parseerataan samanaikaisesti RFC 8305:n mukaisesti, ja yhteyden muodostus suoritetaan kilpailuna vaihtelullisella osoiteluettelolla.

## Keskeiset ominaisuudet

- Koodaus ilman heap-liittymiä: `encode_query` kirjoittaa kyselyn 512 tavun stack-tauluun, ja `decode_reply` lukee vastauksen paikallaan. Puristetut osoittimet sallivat vain tiukasti taakseen osoittavan siirron; siirtojen lukumäärällä, kohderajoilla ja nimien pituudella on rajat. Haitalliset kierre-osoittimet tuottavat `PointerLoop`- tai `MalformedPkt`-virheen.
- Tiivis TTL-cache: kaksinkertainen LRU-jono kiinteällä ylärajalla, lokein uudelleenkäyttöä tapahtuu vapaata ketjua. Kun cache saavuttaa rajansa, se ei enää kasva. Jokainen kohde tallentaa absoluuttisen vanhentumisaian, ja 1 Hz:n kiertäjäpoiston kutsu siivoaa vanhentuneet kohteet.
- Kulkemissa olevien kyselyiden yhdistäminen: samaa `(domain, tyyppi)`-yhdistelmää koskevat samanaikaiset kyselyt jakavat saman `Notify`-objekti. Vain ensimmäinen kutsuja käyttää verkkoa, ja loput kutsujat lukevat saman tuloksen herättyään. Kun johtaja peruutetaan, aikakatkaisutulos julkaistaan, joten myöhemmät kutsujat eivät jää odottamaan loputtomiin.
- Dual-stack-kilpailu: `AAAA`- ja `A`-osoitteet kysytään ensin samanaikaisesti, ja onnistunut perhe käytetään välittömästi. Jos `A` onnistuu ensin, toinen perhe saa 50 millisekuntia juoksuaikaa. Jos toinen perhe epäonnistuu tai on tyhjä, toinen odottaa edelleen omaa kyselyaikakatkaisuaan eikä luovuta etukäteen yhden perheen epäonnistumisen vuoksi. Yhteyden muodostuksessa osoitteet järjestetään IPv6- ja IPv4-vaihteluna, ja yrityksiä käynnistetään 250 millisekunnin välein. Jos ainoa käynnissä oleva yritys epäonnistuu, seuraava osoite käynnistetään välittömästi. Ensimmäinen onnistunut yhteys peruu kaikki menneet tehtävät ja palauttaa niiden soketit.
- UDP- ja TCP-reitit: tavalliset vastaukset käsitellään UDP:llä; kun `tcp`-ominaisuus on käytössä ja ajuri toteuttaa `TcpDriver`-rajapinnan, vastaukset, joissa on katkos-merkki, ohjataan automaattisesti TCP-kyselyiksi, joissa on kaksi tavun pituuden etuliite.
- Järjestelmän asetukset: `load_system_cfg` lukee tiedostot `/etc/resolv.conf` ja `/etc/hosts`. Jos tiedostoja ei ole, käyttää oletuksena `127.0.0.1:53`-palvelintaa ja tyhjää isäntätietuehtoa. Sandbox- ja Miri-ympäristöissä toiminta on sama.

## Moduulirakenne

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` ja puristettujen osoittimien suojaukset.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` ja `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU-lokkataulukko ja kulkemissa olevien kyselyiden yhdistäminen.
- `src/resolver.rs`: `Resolver`, joka vastaa isäntätiedosta, cachesta, UDP-kyselyistä ja TCP-takaisinkytköstä.
- `src/eyeball.rs`: osoitteiden vaihtelu, dual-stack-kyselykilpailu ja yhteyden muodostuksen kilpailu.
- `examples/dns_resolve.rs`: täysi esittely kyselystä, osoitteiden vaihtelusta ja kilpailusta.

## Käyttöesimerkki

Seuraava täysi ja suoritettava esimerkki vastaa tiedostoa `examples/dns_resolve.rs`:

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

## Kyselyrajapinta

`Resolver::resolve` hakee arvot järjestyksessä isäntätieto, TTL-cache, kulkemissa olevien yhdistäminen ja UDP-kysely, ja palauttaa pyydetyn tyypin osoiteluettelon. Domain-nimet normalisoidaan pienin kirjaimiin ja peruspilku poistetaan; IP-litraali palautetaan sellaisenaan.

`Resolver::resolve_auto` on käytettävissä, kun `tcp`-ominaisuus on käytössä. Se kulkene ensin saman UDP-reitin kautta, ja kun katkos-merkki vastaanotetaan, siirtyy automaattisesti TCP-kyselyyn ja kirjoittaa täydellisen tuloksen samaan cacheen.

`connect_happy` parseerakin dual-stack-osotteet `Resolver::resolve_auto`-metodia, joten katkos UDP-vastaukset täydennetään ensin TCP:llä, ja sen jälkeen siirrytään yhteyden muodostuksen kilpailuun.

`Resolver::new` käyttää järjestelmän kelloa ja oletus-cachea; `Resolver::with_cache` hyväksyy mukautetun cachet, mikä helpottaa testauksen ja aiempien tulosten jakamista.

## Koodausrajapinta

`QType` esittää `A`- tai `AAAA`-tyyppiä. `encode_query` kirjoittaa rekursiivisen kyselyn kutsujan 512 tavun tauluun ja palauttaa pituuden; `decode_reply` validoi transaktion numeron, vastausbitin ja puristetut osoittimet, sekä poimii katkos-merkin, pienimmän TTL:n ja osoitteen tallennuksen.

## Asetusrajapinta

`DnsCfg` tallentaa nimipalvelinten luettelon, isäntätiedot, yksittäisen aikakatkaisun ja uudelleenyritysten kierroslukumäärän. Oletusaikakatkaisu on 250 millisekuntia ja uudelleenyrityksiä on kaksi kierrosta.

`parse_resolv_conf` ja `parse_host_file` ovat puhtaan tekstin parseeraustietoka, jotka eivät käsittele tiedostojärjestelmää. `load_system_cfg` lukee alustan tiedostot ja täyttää asetukset; jos tiedostoja ei ole, käyttää oletuksena takaisinkytköspalvelintaa ja tyhjää isäntätietuehtoa.

## Cache-rajapinta

`DnsCache` tallentaa osoiteluetteloita `QueryKey`-avaimilla. `insert` kirjoittaa sekuntitasoisella TTL:llä, `get` lukee ja päivittää LRU-järjestyksen, ja `evict_expired` siivoaa vanhentuneet kohteet välittömästi. Jos cache luodaan ydinkontekstiin, rekisteröi automaattisesti 1 Hz:n kiertäjäpoiston kutsun.

## Kilpailu-rajapinta

`interleave_addr_li` luo tavoitusosoitteiden luettelon IPv6- ja IPv4-vaihteluna.

`race_resolve` parseerakin molemmat osoitteiden perheet samanaikaisesti, ja ensimmäisenä valmiina oleva perhe käytetään välittömästi, toinen perhe saa 50 millisekuntia juoksuaikaa.

`race_connect` käynnistää yhteyden yrityksiä annetuilla välein yksi kerrallaan, ja ensimmäisen onnistuneen tuloksen palautuessa peruu loput tehtävät.

`connect_happy` on käytettävissä, kun `tcp`-ominaisuus on käytössä, ja yhdistää kyselyn, osoitteiden vaihtelun ja yhteyden muodostuksen kilpailun yhdeksi kutsuksi, palauttaen voittajan virtauksen ja vastapuolen osoitteen.
