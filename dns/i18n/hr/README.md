[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

DNS sloj rezolucije za hio. Izvodi upite po domeni u jednojezgrenom asinkronom runtimeu, umjesto da sinkronizirane blokirajuće pozive poput `getaddrinfo` bacalo u bazen nitova. Soketi dolaze iz [hio_net](https://docs.rs/hio_net), a ugovor vozača za slanje i primitje iz [hio_trait](https://docs.rs/hio_trait).

Upitne poruke upisuju se u fiksni stogovni buffer, a odgovori se dekodiraju na istoj poruci; rezultati dekodiranja predmemoravaju se prema TTL-u unutar jezgre, paralelni upiti iste domene šalju samo jednu mrežnu poruku. Dvojni stog domeni dekodiraju se paralelno za `A` i `AAAA` prema RFC 8305, nakon čega se isprepletenim popisom adresa izvodi trka povezivanja.

## Ključne značajke

- Kôdec bez zlaganja na stogu: `encode_query` upisuje pitanje u stogovni niz od 512 bajtova, `decode_reply` čita odgovor na licu mjesta. Kompresijski pokazivači dozvoljavaju isključivo stroga skakanja unazad; broj skakanja, granice cilja i duljina imena imaju gornje granice, zlonamjerni kružni pokazivači vraćaju `PointerLoop` ili `MalformedPkt`.
- Kompaktna TTL predmemorija: dvokruna LRU s fiksnim gornjim ograničenjem, utori se ponovno koriste iz liste slobodnih položaja, predmemorija ne raste nakon dostizanja limita. Svaki zapis bilježi apsolutni trenutak isteka; hook za oporavak na 1 Hz uklanja istekle zapise.
- Spajanje upita u tijeku: paralelni upiti iste `(domene, tipa)` dijele jedan `Notify`; samo prvi pozivatelj pristupa mreži, ostali nakon buđenja čitaju isti rezultat. Kada se voditelj otkaže, objaviti se i rezultat isteka vremena, kasniji pozivatelji se neće trajno zaglaviti.
- Dvojni stog trka: prvo se istovremeno upituju `AAAA` i `A`; obitelj koja uspije odmah se koristi; ako `A` uspije prvi, druga obitelj dobije 50 ms za nadoknadu; ako jedna obitelj propadne ili bude prazna, druga obitelj čeka do isteka svog upita i neće rano odustati zbog propasti samo jedne obitelji. Pri povezivanju adrese se redaju u alternaciji IPv6, IPv4, s pokretanjem pokušaja na interval od 250 ms; kada jedini pokušaj u tijeku propadne, odmah se pokrene sljedeća adresa; prvo uspješno povezivanje otkaže sva izgubljena zadatka i oslobodi njihove sokete.
- Dvije staze – UDP i TCP: redovni odgovori idu preko UDP-a; kada je uključena značajka `tcp` i vozač implementira `TcpDriver`, odgovori s oznakom pretrca automatski se preusmjeravaju na TCP upit s dvobajtnom predznakom duljine.
- Sustavna konfiguracija: `load_system_cfg` čita `/etc/resolv.conf` i `/etc/hosts`. Kada datoteke ne postoje, koristi se poslužitelj `127.0.0.1:53` i prazna tablica domaćina; ponašanje je dosljedno i u sandboxu i u Miri okruženju.

## Struktura modula

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` i zaštita od kompresijskih pokazivača.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` i `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU tablica utora i spajanje upita u tijeku.
- `src/resolver.rs`: `Resolver`, zadužen za tablicu domaćina, predmemoriju, UDP upite i rezervni TCP.
- `src/eyeball.rs`: isprepletanje adresa, dvojni stog trka dekodiranja i trka povezivanja.
- `examples/dns_resolve.rs`: potpuna demonstracija dekodiranja, isprepletanja adresa i trke.

## Primjeri uporabe

Sljedeći potpuni pokretan primjer odgovara `examples/dns_resolve.rs`:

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

## Sučelje za dekodiranje

`Resolver::resolve` uzima vrijednosti redom: tablica domaćina, TTL predmemorija, spajanje u tijeku, UDP upit; vraća popis adresa zahtjevanog tipa. Domena se uniformno pretvara u mala slova i uklanja se završna točka; IP literal se vraća nepromijenjen.

`Resolver::resolve_auto` dostupan je kada je uključena značajka `tcp`. Prvo ide kroz istu UDP stazu; nakon primitka oznake pretrca automatski se prebacuje na TCP upit, a cijeli rezultat upisuje se u istu predmemoriju.

`connect_happy` također dekodira dvojni stog adresa putem `Resolver::resolve_auto`, pa pretrčani UDP odgovor prvo nadopuni TCP-om, tek onda uđe u trku povezivanja.

`Resolver::new` koristi sustavski sat i zadanu predmemoriju; `Resolver::with_cache` prima prilagođenu predmemoriju, zgodno za testiranje ili dijeljenje postojećih rezultata.

## Sučelje za kôdec

`QType` označava `A` ili `AAAA`. `encode_query` upisuje jedan rekurentni upit u niz od 512 bajtova pozivatelja i vraća duljinu; `decode_reply` provjerava transakcijski broj, bit odgovora i kompresijske pokazivače, te izvlači oznaku pretrca, minimalni TTL i zapise adresa.

## Sučelje za konfiguraciju

`DnsCfg` pohranjuje popis poslužitelja imenika, tablicu domaćina, istek vremena za jedan pokušaj i broj krugova ponavljanja. Zadani istek je 250 ms, dva kruga ponavljanja.

`parse_resolv_conf` i `parse_host_file` su funkcije za čisti tekstualni parsi, ne pristupaju datotekačkom sustavu. `load_system_cfg` čita platformene datoteke i ispuni konfiguraciju; kada datoteka ne postoji, zadržava se poslužitelj za petlju i prazna tablica domaćina.

## Sučelje za predmemoriju

`DnsCache` pohranjuje popise adresa s ključem `QueryKey`. `insert` upisuje s sekundnim TTL-om, `get` čita i osvježava LRU redoslijed, `evict_expired` odmah ukloni istekle zapise. Kada se predmemorija stvori već u kontekstu jezgre, automatski se registrira hook za oporavak na 1 Hz.

## Sučelje za trku

`interleave_addr_li` generira ciljani popis adresa u alternaciji IPv6 i IPv4.

`race_resolve` paralelno dekodira obitelji adresa; obitelj koja stigne prva odmah se koristi, druga obitelj dobije 50 ms za nadoknadu.

`race_connect` pokreće pokušaje povezivanja jedan po jedan na zadani interval; nakon povratka prvog uspješnog rezultata otkaže se ostali zadatci.

`connect_happy` dostupan je kada je uključena značajka `tcp`; spaja dekodiranje, isprepletanje adresa i trku povezivanja u jedan poziv, vraćajući pobjednički stream i adresu protivnika.
