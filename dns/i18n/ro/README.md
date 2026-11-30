[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Stratul de rezolvare DNS pentru hio. Efectuează interogările de nume de domeniu într-un runtime asincron monocore, fără a mai delega apelurile sincrone blocante precum `getaddrinfo` într-o pistă de fire. Socketele provin din [hio_net](https://docs.rs/hio_net), iar contractul pentru driverele de trimitere/primire provine din [hio_trait](https://docs.rs/hio_trait).

Mesajele de interogare sunt scrise într-un buffer de stivă fix, iar răspunsurile sunt analizate direct pe mesajul original; rezultatele de analiză sunt stocate în memoria cache internă a nucleului în funcție de TTL, iar interogările concurente cu același nume trimit doar un singur mesaj de rețea. Domeniile dual-stack sunt rezolvate în paralel pentru `A` și `AAAA` conform RFC 8305, iar conectarea se face prin cursă cu liste de adrese intercalate.

## Puncte cheie

- Codificare-decodificare fără alocare pe heap: `encode_query` scrie întrebarea într-un vector de stivă de 512 de octeți, iar `decode_reply` citește răspunsul pe loc. Indicatorii de compresare permit doar sărituri strict înapoi; numărul de sărituri, granițele țintei și lungimea numelui au limitări superioare, iar indicatorii ciclici malițioși vor produce `PointerLoop` sau `MalformedPkt`.
- Cache compact pe TTL: LRU dubl-lansat cu limită fixă; sloturile sunt reutilizate din lista de golire, iar după atingerea limitelor cache-ul nu mai crește. Fiecare intrare înregistrează momentul absolut de expirare; un cârlig de recuperare la 1 Hz elimină intrările expirate.
- Unificarea interogărilor în așteptare: interogările concurente cu același `(nume, tip)` împărtășesc un singur `Notify`; doar primul apelant accesează rețeaua, iar ceilalți citesc același rezultat după trezire. Când liderul este anulat, se publică și un rezultat de expirare; interogările ulterioare nu rămân blocate la infinit.
- Cursa dual-stack: se interogă simultan `AAAA` și `A`; familia care reușește mai întâi este folosită imediat. Dacă `A` reușește mai întâi, cealaltă familie primește 50 ms timp de urmărire; dacă o familie eșuează sau este goală, cealaltă continuă să aștepte până la expirarea propriei interogări, fără a abandona prematur din cauza eșecului unei singure familii. La conectare, adresurile sunt Alternate în ordinea IPv6, IPv4, cu încercări lansate la intervale de 250 ms; când singura încercare în așteptare eșuează, adresa următoare este lansată imediat; prima conexiune reușită anulează toate task-urile înfrânte și eliberează socketele acestora.
- Două trasee: UDP și TCP. Răspunsurile obișnuite trec pe UDP; când feature-ul `tcp` este activat și driverul implementează `TcpDriver`, răspunsurile cu flag de trunchiere sunt convertite automat în interogări TCP cu prefix de lungime de doi octeți.
- Configurarea de sistem: `load_system_cfg` citește `/etc/resolv.conf` și `/etc/hosts`. La absența fișierelor, se revine la `127.0.0.1:53` și o tabelă de gazde goală; comportamentul rămâne identic în mediile sandbox și Miri.

## Structura modulului

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` și protecția indicatorilor de compresare.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` și `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, tabelul de sloturi LRU și unificarea interogărilor în așteptare.
- `src/resolver.rs`: `Resolver`, responsabil de tabela de gazde, memoria cache, interogările UDP și fallback-ul TCP.
- `src/eyeball.rs`: intercalarea adreselor, cursa de rezolvare dual-stack și cursa de conectare.
- `examples/dns_resolve.rs`: demonstrație completă a rezolvării, intercalării adreselor și a cursei.

## Exemple de utilizare

Următorul exemplu complet și rullabil corespunde fișierului `examples/dns_resolve.rs`:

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

## Interfața de rezolvare

`Resolver::resolve` recuperează valorile în ordinea: tabelă de gazde, cache pe TTL, unificare în așteptare, interogare UDP, și returnează lista de adrese pentru tipul solicitat. Numele de domeniu sunt normalizate la minuscule și li se elimină punctul final; literalele IP sunt returnate ca atare.

`Resolver::resolve_auto` este disponibil când feature-ul `tcp` este activat. Începe pe același traseu UDP; la primirea flag-ului de trunchiere, comută automat la o interogare TCP și scrie rezultatul complet în aceeași memorie cache.

`connect_happy` rezolvă de asemenea adresele dual-stack prin `Resolver::resolve_auto`, astfel încât un răspuns UDP trunchiat va fi completat prin TCP înainte de a intra în cursa de conectare.

`Resolver::new` utilizează ceasul de sistem și cache-ul implicit; `Resolver::with_cache` acceptă un cache personalizat, util pentru teste sau pentru partajarea unor rezultate existente.

## Interfața de codare-decodificare

`QType` reprezintă `A` sau `AAAA`. `encode_query` scrie o interogare recursivă în vectorul de 512 de octeți al apelantului și returnează lungimea; `decode_reply` verifică numărul de tranzacție, bitul de răspuns și indicatorii de compresare, extrăgând flag-ul de trunchiere, TTL-ul minim și înregistrările de adresă.

## Interfața de configurare

`DnsCfg` păstrează lista de servere de nume, tabela de gazde, timeout-ul per încercare și numărul de rundi de retry. Timpul implicit de expirare este 250 ms, cu două runde de retry.

`parse_resolv_conf` și `parse_host_file` sunt funcții de analiză pur textuală, care nu accesează sistemul de fișiere. `load_system_cfg` citește fișierele platformei și completează configurația; în absența fișierelor, se păstrează serverul de loopback și tabela de gazde goală.

## Interfața de memorare

`DnsCache` stochează listele de adrese cu `QueryKey` ca cheie. `insert` scrie cu TTL la nivel de secundă, `get` citește și actualizează ordinea LRU, `evict_expired` elimină imediat intrările expirate. La crearea cache-ului, dacă se află deja în contextul nucleului, se înregistrează automat un cârlig de recuperare la 1 Hz.

## Interfața de cursă

`interleave_addr_li` generează lista de adrese-țintă în alternanța IPv6, IPv4.

`race_resolve` rezolvă în paralel ambele familii de adrese; familia care ajunge prima este folosită imediat, iar cealaltă primește 50 ms timp de urmărire.

`race_connect` lansează încercările de conectare una câte una, la intervalele date; după ce primul rezultat reușit este returnat, se anulează restul task-urilor.

`connect_happy` este disponibil când feature-ul `tcp` este activat; combină rezolvarea, intercalarea adreselor și cursa de conectare într-o singură apelare, returnând fluxul câștigător și adresa partenerului.
