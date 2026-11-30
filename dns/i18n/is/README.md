[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

DNS-leiðritunslag hio. Það framkvæmir dómennaleiðritun í einkjarna óhjákvæmilegri keyrslumistökulogi og sendir ekki lengur samhverfa blókaðri kalli eins og `getaddrinfo` í þráðahóp. Sökkur eru frá [hio_net](https://docs.rs/hio_net), og drætti samningur fyrir innsendingu og móttöku frá [hio_trait](https://docs.rs/hio_trait).

Kvótakort eru ritað í fastan stakbúnað og svar er túlkuð á sama korti; leiðritunarútkoma er geymd í kjarna TLL-búnaði og samstíðir kvótar með sömu nöfnum senda einungis einn netkvóta. Tvísmíð dómennir eru leiðir samstíðir `A` og `AAAA` samkvæmt RFC 8305 og keppni um tengingu fer fram með skiptilegum vistburðalista.

## Kjarna eiginleikar

- Róðun án staks: `encode_query` skrefar spurning í 512 bæta stakbúnað og `decode_reply` les svar á sama stað. Stílaðir bendlar vísa einungis aftur, og vísfjöldi, markmiðamörk og nafnslengd eru takmarkað; illviljandi lykkubendlar gefa `PointerLoop` eða `MalformedPkt`.
- Þéttur TLL-búnaður: fastur takmarkaður tvíkjaðri LRU, slóðir endurnýjaðar úr laus slóðalista, búnaður vex ekki þegar mark er náð. Hver færsla skráar alveg útrúnartíma og 1 Hz endurnýtingarhákur hreinsar útrúnna færslur.
- Samþjöppun gangandi kvótara: samstíðir kvótar með sömu `(dómi, tegund)` deila einum `Notify`, einungis fyrsti boðandinn notar netið, hinir boðendarnir lesa sömu útkomu eftir vaki. Ef efst maður er síðan sigrar, boðast útrún útkoma og síðar komnir boðendur hanga ekki að eilífu.
- Tvísmíð keppni: fyrst er spurt um `AAAA` og `A` samstíðir, sigrandi fjöl notar beint; ef `A` sigrar fyrst fær hin fjöl 50 millisekúnda að jafna, ef ein fjöl misheppnast eða er tóma fær hin fjöl bíða eftir sínum eigin útrúnartíma án þess að gefast upp vegna eins fjöl. Við tengingu er raðað saman IPv6, IPv4 skiptilega og tilraunir er rækt með 250 millisekúnda bil; ef eina gangandi tilraun misheppnast, er næsti vistburður rækt strax og fyrsta sigrandi tenging sigrar öll ósigraverk og endurnýtir sökkur þeirra.
- Tvennti slóðir fyrir UDP og TCP: venjulegar svörunar fara yfir UDP; þegar `tcp` eiginleiki er virkjaður og drætti er framkvæmdur með `TcpDriver` eru svörunar með skurðmerki sjálfvirkulega skipt yfir í TCP kvótar með tveggja bíta lengdarforskeyti.
- Kerfisstilling: `load_system_cfg` les `/etc/resolv.conf` og `/etc/hosts`. Ef skrá vantar, er skilið aftur að `127.0.0.1:53` og tómu verðatöflu, hegðun í sandkassa og Miri umhverfi er óbreytt.

## Aðgerðarbygging

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` og stílaðir bendla verndun.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` og `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU slóðarborð og samþjöppun gangandi kvótara.
- `src/resolver.rs`: `Resolver`, ábyrgð fyrir verðatöflu, búnaði, UDP kvótara og TCP endurköllun.
- `src/eyeball.rs`: vistburðaskipti, tvísmíð leiðritun keppni og tengingu keppni.
- `examples/dns_resolve.rs`: fullkomin sýning á leiðritun, vistburðaskipti og keppni.

## Notkunaratriði

Eftirfarandi fullkomin keyranlegt dæmi samsvarar `examples/dns_resolve.rs`:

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

## Leiðritunarhnútur

`Resolver::resolve` tekur gildi í röð: verðatöfla, TLL-búnaður, samþjöppun í gangi, UDP kvóti, og skilar lista yfir vistburði eftir beiðnartegund. Dómi er samþyktaður í lágstafa og lokapunktur er fjarlægður; IPV lita er beint skilað sjálfu.

`Resolver::resolve_auto` er aðgengileg þegar `tcp` eiginleiki er virkjaður. Hún fer fyrst í sama UDP slóð og þegar skurðmerki færist, er sjálfvirkulega skipt yfir í TCP kvóta og fullt niðurstaða er ritað í sama búnað.

`connect_happy` fer einnig í gegnum `Resolver::resolve_auto` til að leiða tvísmíð vistburði, svo skurður UDP svar fer fyrst í gegnum TCP og síðan í tengingu keppni.

`Resolver::new` notar kerfisklukka og sjálfgefinn búnað; `Resolver::with_cache` tekur inn sérsniðinn búnað, hentugt fyrir prófanir eða deilingu af fyrri niðurstöðum.

## Róðunarhnútur

`QType` táknar `A` eða `AAAA`. `encode_query` skrefar eina endurkvótspurningu í 512 bæta búnað boðanda og skilar lengd; `decode_reply` skýr greiningartölu, svarbíta og stílaðir bendla, og dregur úr skurðmerki, lágmark TLL og vistburðar færslur.

## Stillingshnútur

`DnsCfg` geymir lista yfir nafngreynslustöðvar, verðatöflu, einfeldis útrúnartíma og endurtekningahringjar. Sjálfgefin útrúnartími er 250 millisekúndur, tveir endurtekningahringjar.

`parse_resolv_conf` og `parse_host_file` eru hrein textagreiningarfall án aðganga að skráakerfi. `load_system_cfg` les gognum skrár og fyllir stillingu; ef skrá er ekki til, er skilið aftur að lupserver og tómu verðatöflu.

## Búnaðarhnútur

`DnsCache` geymir vistburðalista með `QueryKey` sem lykil. `insert` skrefar samkvæmt sekunda TLL, `get` les og endurnýyr LRU röð, `evict_expired` eyðir útrunnum færslum strax. Ef búnaður er búin til á kjarna samhengi, er 1 Hz endurnýtingarhákur skrástrautur sjálfvirkilega.

## Keppni hnútur

`interleave_addr_li` myndar skiptilegan vistburðalista samkvæmt IPv6, IPv4.

`race_resolve` leiðir tvær vistburðafjöl samstíðir, fyrst komna fjöl notar beint og hin fjöl fær 50 millisekúnda að jafna.

`race_connect` rækir tengingu tilraunir ein eftir annað með gefnu bili, fyrsta sigrandi niðurstaða sigrar öll hin verkin.

`connect_happy` er aðgengileg þegar `tcp` eiginleiki er virkjaður, og sameinar leiðritun, vistburðaskipti og tengingu keppni í eina kalli og skilar sigrandi straumi og mótaðan vistburð.
