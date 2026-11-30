[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

DNS vrstva resolutingu v hio. V jednordicím asynchronním runtimes vykonává dotazy na domény a již neposílá synchronní blokující volání typu `getaddrinfo` do poolu vláken. Sockety pocházejí z [hio_net](https://docs.rs/hio_net), smlouva pro ovladač vstupu a výstupu z [hio_trait](https://docs.rs/hio_trait).

Dotazová zpráva se zapisuje do pevného zásobníkového pole, odpověď se parsová přímo na původní zprávě. Výsledky parsování se ukládají do cache podle TTL v jádru runtime; souběžné dotazy se stejným názvem odešlou jen jedinou síťovou zprávou. Dvoustavové domény se podle RFC 8305 řeší paralelně pro `A` i `AAAA`, poté se připojení spouští závodem se střídavým seznamem adres.

## Hlavní vlastnosti

- Kódování a dekódování bez alokace na kope: `encode_query` zapíše dotaz do 512bajtového zásobníkového pole, `decode_reply` čte odpověď na místě. Komprimované ukazatele umožňují pouze striktně zpáteční skoky; počet skoků, cílové hranice i délka názvu mají stanovené limity. Zlý cyklický ukazatel vrací `PointerLoop` nebo `MalformedPkt`.
- Kompaktní TTL cache: dvousměrný LRU s pevným limitem, sloty se recyklují z volného seznamu, po dosažení limitu cache dále neroste. Každý záznam obsahuje absolutní čas vypršení, úklidný hák s frekvencí 1 Hz odstraní expirované záznamy.
- Slučování dotazů v letu: souběžné dotazy se stejným `(doména, typ)` sdílejí jeden objekt `Notify`; pouze první volající přistupuje k síti, zbývající volající po probuzení přečtou tentýž výsledek. Když je lídr zrušen, zveřejní se i výsledek s timeoutem – později přicházející volající nezbudou navěky zavěšení.
- Dvoustavový závod: nejdříve se zároveň dotazují `AAAA` i `A`, úspěšná rodina se použije okamžitě; když `A` uspěje dříve, druhá rodina dostane 50 ms na doženutí. Když jedna rodina selže nebo je prázdná, druhá rodina dále čeká do vlastního timeoutu dotazu – neskloní se předčasně kvůli selhání jediné rodiny. Při připojování se adresy řadí střídavě IPv6, IPv4, pokusy se spouštějí s 250 ms intervalem; selhání jediného probíhajícího pokusu okamžitě spustí další adresu, první úspěšné připojení zruší všechny prohrané úkoly a uvolní jejich sockety.
- Dvě cesty – UDP i TCP: běžné odpovědi putují po UDP; když je zapnutá vlastnost `tcp` a ovladač implementuje `TcpDriver`, odpověď s příznakem zkrácení se automaticky přepne na TCP dotaz s dvoubajtovým prefiksem délky.
- Konfigurace systému: `load_system_cfg` načte `/etc/resolv.conf` a `/etc/hosts`. Chybějící soubory vyvolají návrat k `127.0.0.1:53` a prázdné tabulce hostů; chování v prostředí sandbox i Miri zůstává konzistentní.

## Struktura modulů

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` a ochrana proti komprimovaným ukazatelům.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` a `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, tabulka LRU slotů a sluchování dotazů v letu.
- `src/resolver.rs`: `Resolver`, zodpovídá za tabulku hostů, cache, UDP dotazy a TCP fallback.
- `src/eyeball.rs`: střídání adres, dvoustavový závod resolutingu a závod připojení.
- `examples/dns_resolve.rs`: kompletní ukázka resolutingu, střídání adres a závodů.

## Příklad použití

Níže uvedený kompletně spustitelný příklad odpovídá `examples/dns_resolve.rs`:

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

## Rozhraní resolutingu

`Resolver::resolve` načítá hodnoty v pořadí: tabulka hostů, TTL cache, sluchování dotazů v letu, UDP dotaz; vrací seznam adres požadovaného typu. Domény se unifikovaně převádějí na malá písmena a odstraňuje se koncová tečka; IP literál vrací sám sebe.

`Resolver::resolve_auto` je k dispozici při zapnuté vlastnosti `tcp`. Nejdříve projde stejnou UDP cestou, po příjmu příznaku zkrácení automaticky přepne na TCP dotaz a kompletní výsledek zapíše do téže cache.

`connect_happy` stejně přes `Resolver::resolve_auto` řeší dvoustavové adresy, proto zkrácenou UDP odpověď nejdřív doplní TCP cestou a teprve pak vstoupí do závodů připojení.

`Resolver::new` používá systémové hodiny a výchozí cache; `Resolver::with_cache` přijímá vlastní cache, což usnadňuje testování nebo sdílení stávajících výsledků.

## Rozhraní kódu a dekódu

`QType` vyjadřuje `A` nebo `AAAA`. `encode_query` do 512bajtového pole volajícího zapíše rekurzivní dotaz a vrátí délku; `decode_reply` ověří transakční číslo, příznak odpovědi a komprimované ukazatele, extrahuje příznak zkrácení, minimální TTL a záznamy s adresou.

## Konfigurační rozhraní

`DnsCfg` ukládá seznam name serverů, tabulku hostů, jednorázový timeout a počet opakovacích kol. Výchozí timeout 250 ms, dvě kola opakování.

`parse_resolv_conf` a `parse_host_file` jsou čistě textové parsovací funkce, nepřistupují k souborovému systému. `load_system_cfg` načte platformové soubory a vyplní konfiguraci; neexistující soubory ponechají smyčkový server a prázdnou tabulku hostů.

## Cache rozhraní

`DnsCache` ukládá seznamy adres podle klíče `QueryKey`. `insert` zapisuje podle souborového TTL, `get` načte a obnoví LRU pořadí, `evict_expired` okamžitě uklidí expirované záznamy. Pokud je cache vytvořena v kontextu jádra runtime, automaticky se registruje úklidný hák s frekvencí 1 Hz.

## Rozhraní závodů

`interleave_addr_li` střídavě IPv6, IPv4 generuje cílový seznam adres.

`race_resolve` paralelně řeší obě rodiny adres; první dorazivší rodina se použije okamžitě, druhá dostane 50 ms na doženutí.

`race_connect` postupně spouští pokusy o připojení daným intervalem; po návratu prvního úspěšného výsledku se zruší zbývající úkoly.

`connect_happy` je k dispozici při zapnuté vlastnosti `tcp`; spojuje resoluting, střídání adres a závod připojení v jednom volání a vrací vítězný stream a vzdálenou adresu.
