[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

La DNS-solva tavolo de hio. Ĝi plenumas domajnajn pridemandojn ene de unukerna asinkrona ekzeca medio, kaj ne plu ĵetas sinkronajn blokajn vokiĝojn kiel `getaddrinfo` en fadetaŭlon. Soketoj venas de [hio_net](https://docs.rs/hio_net), la send/rajvi kontrakto venas de [hio_trait](https://docs.rs/hio_trait).

Pridemandaj mesaĝoj skribiĝas en fiksan stekan bufron; respondoj analiziĝas sur la originala mesaĝo; analitaj rezultoj kaŝiĝas laŭ TTL ene de la kerno, kaj samnomaj paralelaj pridemandoj sendas nur unu retnan mesaĝon. Duŝtalan domajnon oni laŭ RFC 8305 paralele analizu `A`-n kaj `AAAA`-n, poste per interkruciĝanta adreslisto konkurad-konektu.

## Esencaj trajtoj

- Senhepa enkodo/denkodo: `encode_query` skribas la demandon en 512-bajan stekan aron; `decode_reply` legas la respondon surloke. Kompreta indikilo permesas nur strikte malantaŭenajn saltojn; salta nombro, celaj limoj kaj nomlongo havas suprajn limojn; malica cirkla indikilo donos `PointerLoop`-n aŭ `MalformedPkt`-n.
- Kompakta TTL-kaŝmemo: fiksa-supera limo, duĉena LRU; lokoj reuziĝas el la libera liglisto, kaj post atingi la limon la kaŝmemo ne plu kreskas. Ĉiu eniro registras absolutan ekspiran momenton; 1 Hz rekuperta hooko forigas ekspirintajn enirojn.
- Kongruigo de en-vojaj pridemandoj: samaj `(domajno, tipo)`-aj paralelaj pridemandoj dividas unun `Notify`-n; nur la unua vokanto atentas la reton; la restaj vokantoj legas la saman rezulton post vekiĝo. Kiam la gvidanto nuligiĝas, tempolimit-rezulto ankoraŭ publikigiĝas, kaj postenuloj ne haltos perpetue.
- Duŝtala konkurado: unue paralele pridemandu `AAAA`-n kaj `A`-n; la sukcesanta familio uzas tuj; kiam `A` sukcesas unue, la alia familio ricevas 50-milisekundan postvivaĝan tempon; kiam unu familio malsukcesas aŭ estas malplena, la alia kontinuas atendi ĝis sia propra pridemand-templimigo, ne rezontos antaŭe pro unufamilia malsukceso. Por konektado, adresojn oni laŭ IPv6, IPv4 alternigas, provojn ekigas kun 250-milisekunda intervalo; kiam la nura en-voja provo malsukcesas, la sekvan adreson oni tuj ekas; la unua sukcesa konekto nuligas ĉiujn perdintajn taskojn kaj rekkuperas iliajn soketojn.
- Du vojoj, UDP kaj TCP: ordinara responda fluas tra UDP; kiam la `tcp`-eco estas ebligita kaj la motoro plenumas `TcpDriver`-n, respondo kun trunkega flago aŭtomate ŝanĝiĝas al TCP-pridemando kun du-bajan longan prefikson.
- Sistema agordo: `load_system_cfg` legas `/etc/resolv.conf`-n kaj `/etc/hosts`-n. Kiam dosiero mankas, ĝi revenas al `127.0.0.1:53` kaj nula gastiganta tabelo; en sandboksaj kaj Miri medioj la konduto restas la sama.

## Modula strukturo

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` kaj protekto kontraŭ kompreta indikilo.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` kaj `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU-loka tabelo kaj kongruigo de en-vojaj pridemandoj.
- `src/resolver.rs`: `Resolver`, respondas por gastiganta tabelo, kaŝmemo, UDP-pridemandoj kaj TCP-reveno.
- `src/eyeball.rs`: adresala interkrucigo, duŝtala analiza konkurado kaj konekta konkurado.
- `examples/dns_resolve.rs`: Plena demonstrado de analizo, adresala interkrucigo kaj konkurado.

## Ekzemploj de uzo

Jen plena rubebla ekzemplo, korespondanta al `examples/dns_resolve.rs`:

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

## Analiza interfaco

`Resolver::resolve` prenas valoron laŭ la sekvenco: gastiganta tabelo, TTL-kaŝmemo, en-voja kongruigo, UDP-pridemandado; ĝi revenas adresliston de la petita tipo. Domajnoj unue konvertiĝas al malgrandliteroj kaj forigas finan punkton; IP-litetoj revas sin rekte.

`Resolver::resolve_auto` estas uzebla kiam la `tcp`-eco estas ebligita. Ĝi unue sekvas la saman UDP-vojon; post ricevo de trunkega flago, ĝi aŭtomate ŝanĝas al TCP-pridemandado kaj skribas la plenan rezulton en la saman kaŝmemon.

`connect_happy` ankaŭ per `Resolver::resolve_auto` analizas duŝtalajn adresojn, do trunkenitaj UDP-respondoj unue kompletege tra TCP, antaŭ ol eniri la konektan konkuradon.

`Resolver::new` uzas la sisteman horloĝon kaj defaŭltan kaŝmemon; `Resolver::with_cache` akceptas propraĵan kaŝmemon, faciligante provojn aŭ komunaĵon de ekzistantaj rezultoj.

## Enkoda/denkoda interfaco

`QType` indikas `A`-n aŭ `AAAA`-n. `encode_query` skribas rekursivan pridemandon en la 512-bajan aron de la vokanto kaj revas la longon; `decode_reply` kontrolas transakcian numeron, respondan biton kaj kompretan indikilon, kaj ekstras trunkenan flagon, minimuman TTL-on kaj adresan eniron.

## Agorda interfaco

`DnsCfg` konservas nom-servilan liston, gastigantan tablon, unuoblan tempolimon kaj ripet-rondojn. Defaŭlta tempolimo estas 250 milisekundoj, du ripet-rondoj.

`parse_resolv_conf` kaj `parse_host_file` estas puraj tekstanalitikaj funkcioj, kiuj ne aliras dosiersistemon. `load_system_cfg` legas plataformajn dosierojn kaj enmetas ilin en la agordon; kiam dosiero ne ekzistas, ĝi konservas la buklean servilon kaj malplenan gastigantan tablon.

## Kaŝmemora interfaco

`DnsCache` konservu adreslistojn kun `QueryKey` kiel ŝlosilo. `insert` skribas per sekundara TTL; `get` legas kaj ĝisdatigas LRU-ordigon; `evict_expired` tuj puras ekspirintajn enirojn. Kiam la kaŝmemo kreiĝas kaj oni jam estas en la kerna kunteksto, aŭtomate registriĝas 1 Hz rekuperta hooko.

## Konkura interfaco

`interleave_addr_li` generas celadresliston laŭ IPv6, IPv4 alternate.。

`race_resolve` paralele analizu ambaŭ adres-familiojn; la unue alvenanta familio tuj uzas; la alia ricevas 50-milisekundan postvivaĝan tempon.

`race_connect` lanĉu konekt-provojn unu post unu per la donita intervalo; post reveno de la unua sukcesa rezulto, la ceteraj taskoj nuligiĝas.

`connect_happy` estas uzebla kiam la `tcp`-eco estas ebligita; ĝi kombinas analizon, adresalan interkrucigon kaj konektan konkuradon en unu voko kaj revas la venkintan fluon kaj la kontraman adreson.。
