[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Warstwa rozwiązywania nazw DNS w hio. Wykonuje zapytania nazw domen w jednordzeniowym asynchronicznym runtime, nie delegując już synchronizujących, blokujących wywołań typu `getaddrinfo` do puli wątków. Gniazda pochodzą z [hio_net](https://docs.rs/hio_net), kontrakt sterownika nadawania i odbierania z [hio_trait](https://docs.rs/hio_trait).

Pakiet zapytania jest zapisywany do stałego bufora stosu, odpowiedź parsowana jest bezpośrednio na oryginalnym pakiecie; wyniki parsowania są buforowane w jądrze według TTL, a równoległe zapytania o tę samą nazwę wysyłają tylko jeden pakiet sieciowy. Domeny dual-stack są rozwiązywane równoległą metodą `A` i `AAAA` zgodnie z RFC 8305, a następnie nawiązywanie połączenia odbywa się wyścigiem z przemienną listą adresów.

## Kluczowe cechy

- Kodowanie i dekodowanie bez łączenia na stosie: `encode_query` zapisuje pytanie do 512-bajtowej tablicy stosu, `decode_reply` odczytuje odpowiedź in place. Wskaźniki kompresyjne pozwalają wyłącznie na skok w tył; liczba skoków, granice celu i długość nazwy mają górną granicę, a złośliwe pętle wskaźnikowe zwracają `PointerLoop` lub `MalformedPkt`.
- Kompaktowa pamięć podręczna TTL: dwulinkowa LRU o stałej granicy, sloty ponownie wykorzystywane z listy wolnych, po osiągnięciu limitu pamięć nie rośnie. Każdy wpis zapisuje bezwzględną godzinę wygaśnięcia, hook odzyskiwania 1 Hz usuwa przeterminowane wpisy.
- Łączenie zapytań w toku: równoległe zapytania o ten sam `(nazwa, typ)` współdzielą jeden `Notify`, tylko pierwszy wywołujący dostęp do sieci, pozostali po przebudzeniu odczytują ten sam wynik. Gdy lider zostanie anulowany, również opublikowany zostaje wynik timeoutu, późniejsi wywołujący nie zawieszają się na stałe.
- Wyścig dual-stack: najpierw równoległe zapytania `AAAA` i `A`, rodzinie, która się powiedzie, natychmiast użyta; gdy `A` powiedzie się pierwsza, druga rodzina otrzymuje 50 ms czasu dogonienia, gdy jedna rodzina się nie powiedzie lub będzie pusta, druga czeka do własnego timeoutu zapytania, nie rezygnuje wcześnie z powodu porażki jednej rodziny. Przy nawiązywaniu połączenia adresy są sortowane naprzemiennie IPv6, IPv4, próby uruchamiane co 250 ms; gdy jedyna próba w toku się nie powiedzie, natychmiast uruchamiany jest następny adres, pierwsze udane połączenie anuluje wszystkie przegrane zadania i odzyskuje ich gniazda.
- Dwie ścieżki UDP i TCP: zwykłe odpowiedzi idą przez UDP; gdy włączona jest cecha `tcp` i sterownik implementuje `TcpDriver`, odpowiedzi z flagą obcięcia są automatycznie konwertowane na zapytanie TCP z dwubajtowym prefiksem długości.
- Konfiguracja systemowa: `load_system_cfg` odczytuje `/etc/resolv.conf` i `/etc/hosts`. Przy braku plików cofa się do `127.0.0.1:53` i pustej tabeli hostów, zachowanie pozostaje spójne w środowisku piaskownicy i Miri.

## Struktura modułów

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` i ochrona przed wskaźnikami kompresyjnymi.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` i `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, tablica slotów LRU i łączenie zapytań w toku.
- `src/resolver.rs`: `Resolver`, odpowiedzialny za tabelę hostów, pamięć podręczną, zapytania UDP i fallback TCP.
- `src/eyeball.rs`: przestawianie adresów, wyścig rozwiązywania dual-stack i wyścig nawiązywania połączenia.
- `examples/dns_resolve.rs`: kompletna demonstracja rozwiązywania, przestawiania adresów i wyścigu.

## Przykład użycia

Poniższy kompletny przykład do wykonania odpowiada `examples/dns_resolve.rs`:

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

## Interfejs rozwiązywania

`Resolver::resolve` pobiera wartości kolejno: tabela hostów, pamięć podręczna TTL, łączenie w toku, zapytanie UDP, zwracając listę adresów zadanego typu. Nazwy domen są normalizowane do małych liter z usunięciem końcowej kropki; literały IP zwracają się bez zmian.

`Resolver::resolve_auto` jest dostępny, gdy włączona jest cecha `tcp`. Najpierw podąża tą samą ścieżką UDP, po otrzymaniu flagi obcięcia automatycznie przełącza się na zapytanie TCP i zapisuje pełny wynik do tej samej pamięci podręcznej.

`connect_happy` również rozwiązuje adresy dual-stack przez `Resolver::resolve_auto`, dlatego obcięte odpowiedzi UDP najpierw uzupełniają się przez TCP, a następnie wchodzą w wyścig nawiązywania połączenia.

`Resolver::new` używa systemowego zegara i domyślnej pamięci podręcznej; `Resolver::with_cache` akceptuje niestandardową pamięć podręczną, co ułatwia testy lub współdzielenie istniejących wyników.

## Interfejs kodowania i dekodowania

`QType` reprezentuje `A` lub `AAAA`. `encode_query` zapisuje rekurencyjne zapytanie w 512-bajtowej tablicy wywołującego i zwraca długość; `decode_reply` weryfikuje numer transakcji, bit odpowiedzi i wskaźniki kompresyjne, wyodrębnia flagę obcięcia, minimalny TTL i rekordy adresowe.

## Interfejs konfiguracji

`DnsCfg` przechowuje listę serwerów nazw, tabelę hostów, limit czasowy pojedynczego zapytania i liczbę rund ponowień. Domyślny limit to 250 ms, ponowienia w dwóch rundach.

`parse_resolv_conf` i `parse_host_file` to funkcje parsowania czystego tekstu, nie dostępują do systemu plików. `load_system_cfg` odczytuje pliki platformy i wypełnia konfigurację; gdy pliki nie istnieją, zachowuje serwer pętli i pustą tabelę hostów.

## Interfejs pamięci podręcznej

`DnsCache` przechowuje listy adresów z kluczem `QueryKey`. `insert` zapisuje z TTL w sekundach, `get` odczytuje i odświeża kolejność LRU, `evict_expired` natychmiast czyści przeterminowane wpisy. Przy tworzeniu pamięci podręcznej, jeśli już znajduje się w kontekście rdzenia, automatycznie rejestruje hook odzyskiwania 1 Hz.

## Interfejs wyścigu

`interleave_addr_li` generuje listę adresów docelowych naprzemiennie IPv6, IPv4.

`race_resolve` równolegle rozwiązuje dwie rodziny adresów, rodzina, która nadejdzie pierwsza, jest natychmiast używana, druga otrzymuje 50 ms czasu dogonienia.

`race_connect` uruchamia próby połączenia kolejno w zadanej interwacji, po otrzymaniu pierwszego udanego wyniku anuluje pozostałe zadania.

`connect_happy` jest dostępny, gdy włączona jest cecha `tcp`, łączy rozwiązywanie, przestawianie adresów i wyścig nawiązywania połączenia w jedno wywołanie, zwracając zwycięski strumień i adres drugiej strony.
