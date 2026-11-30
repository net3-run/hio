[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

hio DNS-resolvents-kiht. Täidab domeniinipäringud üksärelises asünkroonse ajamise keskkonnas; ei edasta enam `getaddrinfo` sarnaseid sünkroonseid blokkeerivaid helundeid kiudepooli. Soketid pärinevad [hio_net](https://docs.rs/hio_net)-st, saatmise ja vastuvõtmise draiveri leping [hio_trait](https://docs.rs/hio_trait)-st.

Päringupakett kirjutatakse fikseeritud paaklubasse, vastus dekodeeritakse originaalpakettis; dekodeerimistulemus salvestatakse TTL-puhvris tuues ja samaaegsed samanimelised päringud saadetakse ainult ühe võrgupakettina. Kahepaakne domeniin dekodeeritakse RFC 8305 järgi paralleelselt `A` ja `AAAA`-na ning seejärel luuakse ühendus vahelduva järjekorra aadressilistiga konkureerival teel.

## Põhitunnused

- Kopamälu liitmata kodeerimine ja dekodeerimine: `encode_query` kirjutab küsimuse 512-baidisesse staabmassiivi ja `decode_reply` loeb vastuse kohapealt. Kompressiooninäitajad võimaldavad ainult rangelt tagasi suunatud hüppeid; hüppearv, sihtpiir ja nime pikkus on piiratud – pahatahtlik tsükliline näitaja toob kaasa `PointerLoop` või `MalformedPkt`.
- Kompaktne TTL-puhver: fikseeritud piiriga kahepoolselt seotud LRU, kohad taaskasutatakse vabade elementide ahelalt, puhver täitumisel enam ei kasva. Iga kirje sisaldab absoluutset aegumise hetke; 1 Hz kogumiskood eemaldab aegunud kirjed.
- Teel olevate päringute liitmine: sama `(domeeniin, tüüp)` korral konkureerivad päringud jagavad ühte `Notify`-t; ainult esimene kutseja ligipäseb võrku, ülejäänud kutsejad loevad sama tulemust äratamisel. Kui juht tühistatakse, avaldatakse aegumistulemus – hilisemad kutsejad ei jää püsivalt ootusesse.
- Kahepaakne konkureerimine: esmalt küsitakse samaaegselt `AAAA` ja `A`, edukas perekond kasutatakse kohe; kui `A` jõuab esimesena valmis, teine perekond saab 50 ms järgimisaega; ühe perekonna ebaõnnestumisel või tühjusel jätkab teine perekond kuni oma päringu aegumiseni, ei loobuta ühe perekonna ebaõnnestumise tõttu varaselt. Ühenduse loomisel sortitakse IPv6 ja IPv4 vahelduva järjekorras, proovid käivitatakse 250 ms vahelistega; ainu teel oleva proovi ebaõnnestumisel käivitatakse viivitamatult järgmine aadress, esimene edukas ühendus tühistab kõik kaotanud ülesanded ja kogub nende soketid.
- UDP- ja TCP-tee: tavalised vastused läbivad UDP; kui `tcp`-omadus on lubatud ja draiver teostab `TcpDriver`-i, lülitatakse lõikamise lipuga vastused automaatselt kahebaidse pikkuseesliitega TCP-päringutele.
- Süsteemikonfiguratsioon: `load_system_cfg` loeb `/etc/resolv.conf` ja `/etc/hosts`. Failide puudumisel taganetakse `127.0.0.1:53` ja tühja perenime nimekirjani; liivakasti ja Miri keskkonnas käitumine püsib samana.

## Moodulstruktuur

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` ja kompressiooninäitajate kaitse.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` ja `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU kohade tabel ja teel olevate päringute liitmine.
- `src/resolver.rs`: `Resolver`, vastutab perenime nimekirja, puhvri, UDP-päringute ja TCP-tagasija eest.
- `src/eyeball.rs`: aadresside vaheldumine, kahepaakne dekodeerimise konkureerimine ja ühenduse loomise konkureerimine.
- `examples/dns_resolve.rs`: täielik demonstreeriv näidis – dekodeerimine, aadresside vaheldumine ja konkureerimine.

## Kasutuseeskirjad

Allpool on täielik täituvatav näidis, mis vastab failile `examples/dns_resolve.rs`:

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

## Resolvents-liides

`Resolver::resolve` haldab väärtuste taandumise perenime nimekiri, TTL-puhver, teel olevate päringute liitmine ja UDP-päringu järjekorras, tagastades päringutüüpi vastava aadressilisti. Domeeniin muudetakse ühtlaselt madalriksümboleiks ja lõpp-punkt eemaldatakse; IP-literraal tagastatakse otse iseendana.

`Resolver::resolve_auto` on kasutatav, kui `tcp`-omadus on lubatud. See läbib esmalt sama UDP-tee; lõikamise lipu saamisel lülitub automaatselt TCP-päringule ja kirjutab täieliku tulemuse samasse puhvrisse.

`connect_happy` dekodeerib samuti kahepaakse aadressi `Resolver::resolve_auto` kaudu, seega lõikatud UDP-vastus täidub esmalt TCP-teega enne ühenduse loomise konkureerimisse sisenemist.

`Resolver::new` kasutab süsteemikella ja vaikimisi puhvrit; `Resolver::with_cache` aktsepteerib kohandatud puhvrit, mis hõlbustab teste või juba olemasolevate tulemuste jagamist.

## Kodeerimis- ja dekodeerimiseliiides

`QType` tähistab `A` või `AAAA`. `encode_query` kirjutab kutseja 512-baidisesse massiivi ühe rekessiivse päringu ja tagastab pikkuse; `decode_reply` valideerib tehingunumbri, vastuse biti ja kompressiooninäitajaid, eraldab lõikamise lipu, minimaalse TTL-i ja aadressiringi.

## Konfiguratsiooni liides

`DnsCfg` hoiab nimede serverite nimekirja, perenime nimekirja, üksiku aegumisaega ja uuestikatsetuste kordi. Vaikimisi aegumine on 250 ms, uuestikatsetusi on kaks.

`parse_resolv_conf` ja `parse_host_file` on puhtad teksti tõlgendusfunktsioonid, mis ei ligipääse failisüsteemile. `load_system_cfg` loeb platvormifailid ja täidab konfiguratsiooni; failide puudumisel jäävad silmusserver ja tühj perenime nimekiri alles.

## Puhvri liides

`DnsCache` hoiab aadressiliste `QueryKey`-võtmega. `insert` kirjutab sekunditasemel TTL-iga, `get` loeb ja värskendab LRU-järjekorda, `evict_expired` puhastab aegunud kirjed viivitamatult. Puhvri loomisel, kui juba tuu kontekstis, registreeritakse automaatselt 1 Hz kogumiskood.

## Konkureerimise liides

`interleave_addr_li` genereerib eesmärgi aadressilisti IPv6 ja IPv4 vahelduva järjekorras.

`race_resolve` dekodeerib paralleelselt kahe perekonna aadresse; esimesena jõudnud perekond kasutatakse kohe, teine saab 50 ms järgimisaega.

`race_connect` käivitab ühenduseproove määratud vahelite kaupa üksteise järel; esimese edukalt tagasitulemi järel tühistatakse ülejäänud ülesanded.

`connect_happy` on kasutatav, kui `tcp`-omadus on lubatud; see ühendab dekodeerimise, aadresside vaheldumise ja ühenduse loomise konkureerimise üheks helunduseks, tagastades võitnud voo ja vastaspoolse aadressi.
