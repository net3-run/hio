[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_dns

Livello di risoluzione DNS di hio. Esegue le ricerche di dominio all'interno di un runtime asincrono a singolo nucleo, senza più delegare chiamate sincrone bloccanti come `getaddrinfo` a un thread pool. I socket provengono da [hio_net](https://docs.rs/hio_net), il contratto dei driver di I/O proviene da [hio_trait](https://docs.rs/hio_trait).

Le query vengono scritte in un buffer fisso sulla pila; le risposte vengono parseate in-place sul pacchetto originale. I risultati vengono memorizzati in cache in base al TTL nel contesto di core, e query concorrenti per lo stesso dominio generano un solo pacchetto di rete. I domini dual-stack vengono risolti in parallelo come `A` e `AAAA` in conformità a RFC 8305, poi si effettua una corsa per la connessione con un elenco di indirizzi intercalato.

## Caratteristiche principali

- Codifica e decodifica senza allocazioni in heap: `encode_query` scrive la query in un array di 512 byte sulla pila, `decode_reply` legge la risposta in-place. I puntatori compressi consentono solo salti rigorosamente indietro; numero di salti, confini degli obiettivi e lunghezze dei nomi sono tutti limitati. Puntatori circolari maliziosi restituiranno `PointerLoop` o `MalformedPkt`.
- Cache TTL compatta: LRU a doppio elenco con limite fisso; i slot vengono recuperati da un elenco di slot liberi e la cache non cresce oltre il limite. Ogni voce registra un momento di scadenza assoluto; un hook di reclamation a 1 Hz rimuove le voci scadute.
- Aggregazione delle query in-flight: query concorrenti con lo stesso `(dominio, tipo)` condividono una `Notify`; solo il primo chiamante accede alla rete, gli altri, una volta svegliati, leggono lo stesso risultato. Se il leader viene annullato, viene comunque pubblicato un risultato di timeout, evitando che i ritardatari restino in sospeso indefinitamente.
- Corsa dual-stack: si query in parallelo `AAAA` e `A`; la famiglia che riesce per prima viene usata immediatamente. Se `A` riesce per prima, l'altra famiglia ottiene 50 millisecondi per recuperare; se una famiglia fallisce o restituisce vuoto, l'altra continua fino al timeout della propria query, senza rinunciare prematuramente a causa di un singolo fallimento. Per la connessione gli indirizzi vengono ordinati in modo alternato IPv6/IPv4 e i tentativi avviati con un intervallo di 250 millisecondi; se l'unico tentativo in-flight fallisce, il successivo indirizzo viene avviato immediatamente; la prima connessione di successo annulla tutte le attività perdenti e recupera i relativi socket.
- Due percorsi, UDP e TCP: le risposte normali passano via UDP; se la feature `tcp` è abilitata e il driver implementa `TcpDriver`, le risposte con flag di troncamento vengono automaticamente convertite in query TCP con prefisso di lunghezza a due byte.
- Configurazione di sistema: `load_system_cfg` legge `/etc/resolv.conf` e `/etc/hosts`. In assenza dei file si ripiega su `127.0.0.1:53` e una tabella host vuota; il comportamento è coerente anche in ambienti sandbox e Miri.

## Struttura dei moduli

- `src/codec.rs`: `QType`, `encode_query`, `decode_reply`, `DnsReply` e protezione dai puntatori compressi.
- `src/conf.rs`: `DnsCfg`, `parse_resolv_conf`, `parse_host_file` e `load_system_cfg`.
- `src/cache.rs`: `DnsCache`, `QueryKey`, tabella dei slot LRU e aggregazione delle query in-flight.
- `src/resolver.rs`: `Resolver`, responsabile della tabella host, della cache, delle query UDP e del fallback TCP.
- `src/eyeball.rs`: intercalazione degli indirizzi, corsa di risoluzione dual-stack e corsa di connessione.
- `examples/dns_resolve.rs`: demo completa di risoluzione, intercalazione degli indirizzi e corsa.

## Esempi di utilizzo

Il seguente esempio completo ed eseguibile corrisponde a `examples/dns_resolve.rs`:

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

## Interfaccia di risoluzione

`Resolver::resolve` recupera il valore nell'ordine: tabella host, cache TTL, aggregazione in-flight, query UDP; restituisce l'elenco di indirizzi del tipo richiesto. I domini vengono uniformati in minuscolo e con il punto finale rimosso; i letterali IP restituiscono se stessi.

`Resolver::resolve_auto` è disponibile quando la feature `tcp` è abilitata. Prima percorre lo stesso percorso UDP; al ricevimento del flag di troncamento passa automaticamente a una query TCP e scrive il risultato completo nella stessa cache.

`connect_happy` risolve anch'esso gli indirizzi dual-stack tramite `Resolver::resolve_auto`; pertanto una risposta UDP troncata viene prima completata via TCP, poi si entra nella corsa di connessione.

`Resolver::new` utilizza l'orologio di sistema e la cache predefinita; `Resolver::with_cache` accetta una cache personalizzata, utile per test o per condividere risultati esistenti.

## Interfaccia di codifica/decodifica

`QType` rappresenta `A` o `AAAA`. `encode_query` scrive una query ricorsiva nell'array di 512 byte del chiamante e restituisce la lunghezza; `decode_reply` valida il numero di transazione, i bit di risposta e i puntatori compressi, estraendo il flag di troncamento, il TTL minimo e i record di indirizzo.

## Interfaccia di configurazione

`DnsCfg` conserva l'elenco dei server di nome, la tabella host, il timeout per singola query e il numero di round di retry. Timeout predefinito 250 millisecondi, due round di retry.

`parse_resolv_conf` e `parse_host_file` sono funzioni di parsing puramente testuale, non accedono al filesystem. `load_system_cfg` legge i file di piattaforma e popola la configurazione; in assenza dei file mantiene il server di loopback e una tabella host vuota.

## Interfaccia cache

`DnsCache` memorizza elenchi di indirizzi con chiave `QueryKey`. `insert` scrive con TTL in secondi, `get` legge e aggiorna l'ordine LRU, `evict_expired` rimuove immediatamente le voci scadute. Se alla creazione della cache ci si trova già in un contesto di core, viene registrato automaticamente un hook di reclamation a 1 Hz.

## Interfaccia di corsa

`interleave_addr_li` genera l'elenco degli indirizzi di destinazione in modo alternato IPv6/IPv4.

`race_resolve` risolve in parallelo le due famiglie di indirizzi; la famiglia che arriva per prima viene usata immediatamente, l'altra ottiene 50 millisecondi per recuperare.

`race_connect` avvia i tentativi di connessione uno per uno con l'intervallo dato; al ritorno del primo risultato di successo, tutte le attività rimanenti vengono annullate.

`connect_happy` è disponibile quando la feature `tcp` è abilitata; unisce risoluzione, intercalazione degli indirizzi e corsa di connessione in una singola chiamata, restituendo lo stream vincente e l'indirizzo del peer.
