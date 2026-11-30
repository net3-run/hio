[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Vrstva DNS riešenia v hio. V jednojadrovom asynchrónnom prostredí vykonáva dotazovanie na domény bez toho, aby synchrónne blokujúce volania ako `getaddrinfo` zavádzala do poolu vlákien. Sokety pochádzajú z [hio_net](https://docs.rs/hio_net), kontrakt ovládača odosielania a prijímanie z [hio_trait](https://docs.rs/hio_trait).

Dotazové pakety sa zapisujú do pevného zásobníkového buffera; odpoveď sa dešifruje na mieste v pôvodnom pakete. Výsledky riešenia sa kešuju s TTL; súbežné dotazy s rovnakým menom odosielajú len jeden sieťový paket. Dvojsťackové domény sa podľa RFC 8305 riešia paralelne pre typy `A` a `AAAA`, po čom sa striedaný zoznam adries používa pre súťažné ustanovenie spojení.

## Kľúčové vlastnosti

- Kódovanie a dekódovanie bez alokácie v kópe: `encode_query` zapíše dotaz do 512-bytového zásobníkového poľa, `decode_reply` číta odpoveď na mieste. Kompresné ukazovatele povoľujú len striktne spätné skoky; počet skokov, cieľové hranice aj dĺžka mena majú horný limit – zlé cyklické ukazovatele vrátia `PointerLoop` alebo `MalformedPkt`.
- Kompaktný TTL keš: dvojito prepojený LRU s pevným limitom; sloty sa rezykujú z voľného zoznamu, po dosiahnutí limitu keš ďalej nerastie. Každá položka uchováva absolútny čas vyprchania; zberací hák s frekvenciou 1 Hz odstráni expirované položky.
- Zlučovanie bežiacich dotazov: súbežné dotazy s rovnakým `(doménou, typom)` zdieľajú jeden `Notify`; len prvý volajúci prístupuje k sieti, ostatní volajúci po prebudení čítajú rovnaký výsledok. Ak sa líder zruší, zverejní sa aj výsledok časového odmeškania, neskôr prichádzajúci nebudú visieť natrvalo.
- Súťaž dvoch stackov: najprv sa súčasne dotazujú `AAAA` aj `A`; úspešná rodina sa použije okamžite. Ak `A` úspeje skôr, druhá rodina získa 50 ms na dobehnutie; ak jedna rodina zlyhá alebo je prázdna, druhá čaká do vyprchania vlastného dotazu – neopustí súťaž vopred pre zlyhanie jednej rodiny. Pri ustanovovaní spojení sa adresy zoradia striedavo IPv6, IPv4; pokusy sa spúšťajú v 250 ms intervale. Ak jediná bežiaci skúška zlyhá, okamžite sa spustí nasledujúca adresa; prvé úspešné spojene zruší všetky prehrané úlohy a uvoľní ich sokety.
- Dve cesty – UDP a TCP: bežné odpovede putujú cez UDP; pri povolenom feature `tcp` a ovládacom prvku implementujúcom `TcpDriver` sa odpoveď so značkou zkrátenia automaticky prekonaluje do TCP dotazu s dvojbytovým dĺžkovým prefixom.
- Systémové nastavenia: `load_system_cfg` načíta `/etc/resolv.conf` a `/etc/hosts`. Pri chýbajúcom súbore prepádne použije `127.0.0.1:53` a prázdnu tabuľku hostiteľov; správanie zostáva konzistentné v sandboxe aj v prostredí Miri.

## Štruktúra modulov

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` a ochrana pred kompresnými ukazovateľmi.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` a `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, tabuľka LRU slotov a zlučovanie bežiacich dotazov.
- `src/resolver.rs`: `Resolver`, zodpovedný za tabuľku hostiteľov, keš, UDP dotazy a TCP prepád.
- `src/eyeball.rs`: striedanie adries, súťažné riešenie dvoch stackov a súťažné ustanovenie spojení.
- `examples/dns_resolve.rs`: kompletná demonštrácia riešenia, striedania adries a súťaže.

## Príklady použitia

Nasledujúci kompletný spustiteľný príklad zodpovedá `examples/dns_resolve.rs`:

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

## Rozhranie riešenia

`Resolver::resolve` získa hodnotu v poradí: tabuľka hostiteľov, TTL keš, zlučovanie bežiacich, UDP dotaz; vráti zoznam adries požadovaného typu. Doména sa jednotne prepíše na malé písmená a odstráni sa koncová bodka; IP literál sa vráti bez zmeny.

`Resolver::resolve_auto` je dostupný pri povolenom feature `tcp`. Najprv prejde rovnakou UDP cestou; po prijatí značky zkrátenia automaticky prepne na TCP dotaz a naplní výsledok do toho istého keša.

`connect_happy` taktiež rieši dvojsťackové adresy cez `Resolver::resolve_auto`, preto zkrátená UDP odpoveď najprv doplní cez TCP a až potom vstupuje do súťažného ustanovenia spojení.

`Resolver::new` používa systémové hodiny a výchozí keš; `Resolver::with_cache` prijme vlastný keš, čo uľahčí testovanie alebo zdieľanie existujúcich výsledkov.

## Rozhranie kódovania a dekódovania

`QType` označuje `A` alebo `AAAA`. `encode_query` zapíše rekurzívny dotaz do 512-bytového poľa volajúceho a vráti dĺžku; `decode_reply` overí transakčné číslo, responzný bit a kompresné ukazovatele, extrahuje značku zkrátenia, minimálne TTL a záznamy adries.

## Rozhranie nastavení

`DnsCfg` uchováva zoznam menových serverov, tabuľku hostiteľov, jednorazový časový limit a počet opakovaní. Výchozí časový limit je 250 ms, opakovaní sú dve.

`parse_resolv_conf` a `parse_host_file` sú čisto textové parsovacie funkcie, ktoré nepristupujú k súborovému systému. `load_system_cfg` načíta platformové súbory a vyplní nastavenia; pri neexistujúcom súbore zachová loopback server a prázdnu tabuľku hostiteľov.

## Rozhranie keša

`DnsCache` uchováva zoznamy adries s kľúčom `QueryKey`. `insert` zapíše s sekundovým TTL, `get` načíta a obnoví LRU poradie, `evict_expired` okamžite odstráni expirované položky. Ak pri vytvorení keša už existuje jadrový kontext, automaticky sa zaregistruje zberací hák s frekvenciou 1 Hz.

## Rozhranie súťaže

`interleave_addr_li` vytvorí cieľový zoznam adries striedaním IPv6 a IPv4.

`race_resolve` rieši obe rodiny adries paralelne; rodina, ktorá príde skôr, sa použije okamžite, druhá získa 50 ms na dobehnutie.

`race_connect` spúšťa pokusy o spojenie po jednom v danom intervale; po vrátení prvého úspešného výsledku zruší zvyšné úlohy.

`connect_happy` je dostupný pri povolenom feature `tcp`; zlúči riešenie, striedanie adries a súťažné ustanovenie spojení do jedného volania a vráti víťazný stream a adresu protistrany.
