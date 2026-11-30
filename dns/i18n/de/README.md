[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Die DNS-Auflösungsschicht von hio. Sie führt Domain-Abfragen innerhalb eines Single-Core-Async-Runtimes aus und schiebt synchron blockierende Aufrufe wie `getaddrinfo` nicht mehr in einen Thread-Pool. Die Sockets stammen aus [hio_net](https://docs.rs/hio_net), das I/O-Treiberkontrakt aus [hio_trait](https://docs.rs/hio_trait)。

Abfrage-Pakete werden in einen festen Stackpuffer geschrieben, die Antwort im selben Puffer geparst; Auflösungsergebnisse werden nach TTL im Kern gecacht – parallel abgefragte Domains mit identischem Namen senden nur ein Netzwerkpaket. Dual-Stack-Domains werden gemäß RFC 8305 parallel für `A` und `AAAA` aufgelöst, anschließend wird mit einer verschränkten Adressliste der Verbindungsaufbau per Race durchgeführt.

## Kerneigenschaften

- Heap-freies Encoding/Decoding: `encode_query` schreibt die Frage in ein 512-Byte-Stack-Array, `decode_reply` liest die Antwort in-place. Komprimierte Pointer erlauben ausschließlich strikt rückwärts gerichtete Sprünge; Sprunganzahl, Zielgrenzen und Namenslänge sind begrenzt – böswillige Zyklen-Pointers führen zu `PointerLoop` oder `MalformedPkt`.
- Kompakter TTL-Cache: LRU mit fester Obergrenze in doppelt verketteter Struktur, Slots werden aus einer freien Liste wiederverwendet; nach Erreichen der Kapazitätsgrenze wächst der Cache nicht weiter. Jeder Eintrag speichert einen absoluten Ablaufzeitpunkt; ein 1-Hz-Reinigungs-Hook entfernt abgelaufene Einträge.
- In-Flight-Query-Koaleszenz: Parallelabfragen desselben `(Domain, Typ)`-Paares teilen sich eine gemeinsame `Notify`; nur der erste Aufrufende greift auf das Netzwerk zu, die übrigen lesen nach dem Aufwachen das identische Ergebnis. Wird der Leader abgebrochen, wird ein Timeout-Ergebnis veröffentlicht – Späteinsteiger hängen nicht dauerhaft fest.
- Dual-Stack-Race: Zuerst werden `AAAA` und `A` parallel abgefragt; die zuerst erfolgreiche Familie wird sofort verwendet. Ist `A` zuerst erfolgreich, erhält die andere Familie 50 Millisekunden Aufholzeit. Scheitert eine Familie oder bleibt sie leer, wartet die andere bis zum Timeout ihrer eigenen Abfrage – ein Einzelversagen einer Familie führt nicht zum vorzeitigen Abbruch. Beim Verbindungsaufbau werden IPv6- und IPv4-Adressen alternierend sortiert und Versuche in 250-ms-Abständen gestartet; schlägt der einzige In-Flight-Versuch fehl, wird sofort die nächste Adresse gestartet. Die erste erfolgreiche Verbindung bricht alle unterlegenen Tasks ab und recycelt deren Sockets.
- UDP- und TCP-Pfad: Normale Antworten laufen über UDP; ist die `tcp`-Feature aktiviert und der Treiber implementiert `TcpDriver`, werden Antworten mit Truncationsflag automatisch in TCP-Abfragen mit zweibytigem Längenvorsatz umgewandelt.
- Systemkonfiguration: `load_system_cfg` liest `/etc/resolv.conf` und `/etc/hosts`. Bei fehlenden Dateien wird auf `127.0.0.1:53` und eine leere Hostliste zurückgefallen; das Verhalten bleibt in Sandbox- und Miri-Umgebungen konsistent.

## Modulstruktur

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` und Schutz vor komprimierten Pointern.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` und `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, LRU-Slot-Tabelle und In-Flight-Query-Koaleszenz.
- `src/resolver.rs`: `Resolver`, zuständig für Hostliste, Cache, UDP-Abfragen und TCP-Fallback.
- `src/eyeball.rs`: Adressen-Verschneidung, Dual-Stack-Auflösungs-Race und Verbindungs-Race.
- `examples/dns_resolve.rs`: Vollständige Demonstration von Auflösung, Adressen-Verschneidung und Race.

## Nutzungsbeispiel

Das folgende vollständig ausführbare Beispiel entspricht `examples/dns_resolve.rs`:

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

## Auflösungs-API

`Resolver::resolve` fragt in der Reihenfolge Hostliste, TTL-Cache, In-Flight-Koaleszenz und UDP-Abfrage ab und liefert die Adressliste des angeforderten Typs zurück. Domains werden durchgehend kleingeschrieben und ein eventueller Trailing-Dot entfernt; IP-Literalen werden unverändert zurückgegeben.

`Resolver::resolve_auto` ist bei aktivierter `tcp`-Feature verfügbar. Es nutzt zunächst denselben UDP-Pfad, schaltet bei empfangenem Truncationsflag automatisch auf eine TCP-Abfrage um und schreibt das vollständige Ergebnis in denselben Cache.

`connect_happy` löst Dual-Stack-Adressen ebenfalls über `Resolver::resolve_auto` auf; getruncierte UDP-Antworten werden daher zunächst per TCP vervollständigt, bevor der Verbindungs-Race einsetzt.

`Resolver::new` verwendet die Systemuhr und den Standard-Cache; `Resolver::with_cache` akzeptiert einen benutzerdefinierten Cache – ideal zum Testen oder Teilen vorhandener Ergebnisse.

## Codec-API

`QType` stellt `A` oder `AAAA` dar. `encode_query` schreibt im 512-Byte-Array des Aufrufers eine rekursive Abfrage und liefert die Länge zurück; `decode_reply` validiert Transaktionsnummer, Response-Bit und komprimierte Pointer sowie den Truncationsflag, das minimale TTL und die Adress-Einträge.

## Konfigurations-API

`DnsCfg` speichert die Liste der Name-Server, die Hostliste, das Einzel-Timeout und die Anzahl der Wiederholungen. Standard-Timeout: 250 Millisekunden, zwei Wiederholungen.

`parse_resolv_conf` und `parse_host_file` sind reine Text-Parse-Funktionen ohne Dateisystemzugriff. `load_system_cfg` liest die Plattformdateien und füllt die Konfiguration; bei nicht vorhandenen Dateien bleibt der Loopback-Server mit leerer Hostliste erhalten.

## Cache-API

`DnsCache` speichert Adresslisten, schlüsselisiert über `QueryKey`. `insert` schreibt mit sekundengenauem TTL, `get` liest und aktualisiert die LRU-Reihenfolge, `evict_expired` entfernt abgelaufene Einträge sofort. Wird der Cache innerhalb eines Core-Contexts erstellt, wird ein 1-Hz-Reinigungs-Hook automatisch registriert.

## Race-API

`interleave_addr_li` erzeugt eine Zieladressliste, in der IPv6- und IPv4-Adressen alternierend angeordnet sind.

`race_resolve` löst beide Adressfamilien parallel auf; die zuerst fertiggestellte Familie wird sofort verwendet, die andere erhält 50 Millisekunden Aufholzeit.

`race_connect` startet Verbindungsversuche in dem gegebenen Intervall nacheinander; nach Rückkehr des ersten erfolgreichen Ergebnisses werden die übrigen Tasks abgebrochen.

`connect_happy` ist bei aktivierter `tcp`-Feature verfügbar und fasst Auflösung, Adressen-Verschneidung und Verbindungs-Race in einem einzigen Aufruf zusammen; es liefert den gewinnenden Stream und die Gegenparty-Adresse zurück.
