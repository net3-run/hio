[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

DNS-reševalna sloj knjižnice hio. V enojedrnem asinhronem pogonskem okolju izvaja iskanje gostiteljskih imen in sinhronih blokade klicev, kot je `getaddrinfo`, ne pušča več v bazen navojev. Socketi izhajajo iz [hio_net](https://docs.rs/hio_net), pogodba gonil za sprejem in pošiljanje pa iz [hio_trait](https://docs.rs/hio_trait).

Poizvedbeni paketi se zapišejo v fiksne kockovske pomnilnike, odzivi pa se razčlenijo v izvornem paketu; rezultati razčlenitve se po TTL predpomnijo v jedrnem kontekstu, sočasne poizvedbe z istim imenom pa po omrežju pošljejo le en paket. Dvojni-protokol domeni se po RFC 8305 vzporedno razrešita za `A` in `AAAA`, nato pa se prepleten seznami naslovov tekmovalno vzpostavlja povezavo.

## Ključne lastnosti

- Kodiranje in razkodiranje brez povezovanja v kopici: `encode_query` vprašanje zapiše v 512-bajtno kockovsko polje, `decode_reply` pa odziv prebere na mestu. Stisnjeni kazalniki omogočajo izključno skake nazaj; število skokov, meje cilja in dolžina imena imajo zgornje meje, zlonamerni zankasti kazalniki pa povrnejo `PointerLoop` ali `MalformedPkt`.
- Kompaktni TTL predpomnilnik: dvojno povezan LRU s fiksno mejo, prostori se ponovno uporabijo iz verige prostih mest, ob doseganju meje predpomnilnik ne raste več. Vsaka postavka zapiše absolutni čas izteka, ponovno-poraba klešče ob 1 Hz pa počisti iztekle postavke.
- Združevanje poizvedb v teku: sočasne poizvedbe z istim `(gostitelj, vrsta)` delijo isti `Notify`, samo prvi klicatelj dostopa do omrežja, preostali klicatelji pa po prebujanju preberejo isti rezultat. Če se vodilni prekliči, se objavi tudi rezultat ob izteku, kasnejši klicatelji pa ne ostanejo trajno zavrtjeni.
- Tekmovanje dvojnega protokola: najprej vzporedno poizvedemo `AAAA` in `A`, uspešna družina se takoj uporabi; če `A` uspeši prva, druga družina dobi 50 milisekund za dohitevanje. Če ena družina odpove ali je prazna, druga počaka, dokler se njenem poizvedbi ne izteče rok – zaradi neuspeha ene družine se ne odpove predčasno. Ob vzpostavljanju povezave so naslovi razvrščeni izmenično po IPv6 in IPv4, poskusi se začenjajo s presledkom 250 milisekund; če edini poskus v teku spodleti, se takoj začne naslednji naslov, prva uspešna povezava pa prekliče vse izgubljene naloge in revidira njihove sockete.
- Dve poti: UDP in TCP: običajni odzivi potujejo po UDP; ko je omogočena funkcija `tcp` in gonilo implementira `TcpDriver`, se odzivi z oznako prekinitve samodejno preusmerijo v TCP poizvedbe z dvobajtno dolžinsko predpono.
- Sistemska nastavitev: `load_system_cfg` prebere `/etc/resolv.conf` in `/etc/hosts`. Če datotek manjka, se umakne na `127.0.0.1:53` in prazen seznam gostiteljev; v peskovniku in okolju Miri je obnašanje skladno.

## Zgradba moduli

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` in zaščita pred stisjenimi kazalniki.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` in `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU tablica mest in združevanje poizvedb v teku.
- `src/resolver.rs`: `Resolver`, odgovoren za seznam gostiteljev, predpomnilnik, UDP poizvedbe in TCP rezervni pot.
- `src/eyeball.rs`: prepletanje naslovov, tekmovanje razreševanja dvojnega protokola in tekmovanje vzpostavljanja povezave.
- `examples/dns_resolve.rs`: celoten prikaz razreševanja, prepletanja naslovov in tekmovanja.

## Primer uporabe

Naslednji celoten zagon primer ustreza datoteki `examples/dns_resolve.rs`:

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

## Vmesnik za razreševanje

`Resolver::resolve` vrednosti pridobiva v vrstnem redu: seznam gostiteljev, TTL predpomnilnik, združevanje v teku, UDP poizvedba – vrne seznam naslovov zahtevane vrste. Gostiteljska imena se izenačijo v malo pisavo in odstrani zadnja pika; IP-literal se vrne nespremenjen.

`Resolver::resolve_auto` je na voljo, ko je omogočena funkcija `tcp`. Najprej gre po isti UDP poti, po prejemu oznake prekinitve pa samodejno preklopi na TCP poizvedbo in celoten rezultat zapiše v isti predpomnilnik.

`connect_happy` prav tako z `Resolver::resolve_auto` razreši naslove dvojnega protokola, zato se prekinjen UDP odziv najprej dopolni s TCP, nato pa vstopi v tekmovanje za vzpostavljanje povezave.

`Resolver::new` uporabi sistemsko uro in privzeti predpomnilnik; `Resolver::with_cache` sprejme prilagojen predpomnilnik, kar olajša teste ali deljenje obstoječih rezultatov.

## Vmesnik za kodiranje in razkodiranje

`QType` predstavlja `A` ali `AAAA`. `encode_query` v 512-bajtnem polju kliceva zapiše eno rekurzivno poizvedbo in vrne dolžino; `decode_reply` preveri transakcijsko številko, odzivni bit in stisnjene kazalnike ter izloči oznako prekinitve, najmanjši TTL in zapise naslovov.

## Vmesnik za nastavitev

`DnsCfg` shrani seznam imenskih strežnikov, seznam gostiteljev, enkratno čakanje in število ponovnih poskusov. Privzeto čakanje je 250 milisekund, ponovnih poskusov pa dva.

`parse_resolv_conf` in `parse_host_file` sta čisti tekstualni funkciji za razčlenjevanje, ne dostopata do datotečnega sistema. `load_system_cfg` prebere platformsko datoteko in zapolni nastavitev; če datoteke ne obstajajo, ostaneta strežnik v kroženju in prazen seznam gostiteljev.

## Vmesnik predpomnilnika

`DnsCache` seznami naslovov shranjuje s ključem `QueryKey`. `insert` zapiše s sekundnim TTL, `get` prebere in osveži LRU vrstni red, `evict_expired` pa takoj počisti iztekle postavke. Če je ob ustvarjanju predpomnilnika že v jedrnem kontekstu, se samodejno prijavi klešče za ponovno porabo ob 1 Hz.

## Vmesnik tekmovanja

`interleave_addr_li` izmenično po IPv6 in IPv4 generira seznam ciljnih naslovov.

`race_resolve` vzporedno razreši obe družini naslovov; prva prišedla družina se takoj uporabi, druga pa dobi 50 milisekund za dohitevanje.

`race_connect` s podanim presledkom posamezno zagnava poskuse povezave; po vrnitvi prvega uspešnega rezultata prekliče preostale naloge.

`connect_happy` je na voljo, ko je omogočena funkcija `tcp`; razreševanje, prepletanje naslovov in tekmovanje vzpostavljanja povezave združi v en klic in vrne zmagovalni tok ter naslov nasprotnika.
