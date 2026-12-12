[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Client HTTP thread-local di hio.

Colloca URL, pool di connessioni, messaggi HTTP/1.1, multiplexing HTTP/2, HPACK, DNS, TLS e JSON allo stesso livello, ma ogni componente è indipendente: ogni connessione appartiene a un solo core e lo stato è gestito da `Rc`, `RefCell` e `Cell`; il percorso critico non contiene lock né operazioni atomiche.

Il livello superiore può scrivere `get`, `post` e `.await` come con i client comuni; il livello inferiore continua a riutilizzare il pool di connessioni single-core e le connessioni multiplex. I middleware sono composti tramite `AsyncFn` di Rust 2024: l'intera catena è monomorfizzata a tempo di compilazione e non genera `Box<dyn ...>`.

## Caratteristiche principali

- Single-core senza lock: pool di connessioni, tabelle di flusso e finestre di traffico sono modellati per ownership di thread, senza condivisione tra core.
- Riutilizzo delle connessioni: le connessioni HTTP/1.1 inattive vengono recuperate per sito; dopo lo scaricamento completo di una risposta `keep-alive` tornano automaticamente nel pool; le connessioni HTTP/2 risiedono per sito e vengono riutilizzate.
- Negoziazione automatica del protocollo: TLS offre `h2` e `http/1.1` secondo `AlpnPolicy`; dopo il handshake, `alpn_protocol` determina se usare multiplexing o connessioni a messaggi. In chiaro si può usare direttamente l'HTTP/2 prior-knowledge.
- Caricamento zero-copy: `.body_file(file, offset, len)` usa `send_file` su connessioni in chiaro o offload nel kernel; su TLS in user-space torna automaticamente alla lettura/scrittura cifrata, senza mai eludere la protezione dei record.
- Ricezione zero-copy: `chunk_managed` di HTTP/2 restituisce direttamente i blocchi di frame poolizzati; HTTP/1.1 copia una volta dalla finestra di lettura della connessione e restituisce immediatamente la finestra.
- Middleware monomorfizzati: `AsyncFn`, `Next`, `pipe` e `Middleware` compongono un pipeline a zero boxing; retry, timeout e header di autenticazione vengono inlinati a tempo di compilazione.
- Protezione rigorosa delle messaggistica: rischi di request smuggling come `Content-Length` conflittuali, coesistenza di `Transfer-Encoding` e `Content-Length`, obs-fold vengono tutti rifiutati.
- JSON facoltativo: `sonic-rs` viene introdotto solo quando la feature `json` è abilitata; la build predefinita non ha dipendenze JSON.

## Avvio rapido

L'esempio seguente corrisponde a `examples/req_basic.rs`: avvia un server keep-alive su un backend simulato deterministico, dimostrando in sequenza il middleware di retry, il middleware di autenticazione, `get`/`post` thread-local e `into_buf`.

```rust
//! Demo HTTP/1.1 su un backend simulato deterministico.
//!
//! Il programma avvia prima un server keep-alive in-process, tronca intenzionalmente la prima risposta per dare lavoro al middleware di retry,
//! poi invia richieste rispettivamente tramite il client tipizzato e le funzioni di comodità thread-local.
//! Non tocca mai socket reali, quindi si esegue immediatamente su qualsiasi piattaforma.

use std::{
  cell::Cell,
  io::{Error as IoError, ErrorKind, Result as IoResult},
  net::Ipv4Addr,
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_req::{
  ClientBuilder, RetryCfg, bearer_auth_mid, get, header_mid, install_default_client, post,
  retry_mid,
};
use hio_tcp::TcpListener;
use hio_trait::{AsyncReadRent, AsyncWriteRent, Clock, DriverCfg};

/// Numero massimo di byte che il server demo legge in un singolo read.
const READ_CHUNK: usize = 4096;

/// Corpo della risposta restituita dal server dopo una connessione valida.
const BODY: &[u8] = b"hello from hio_req";

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let addr = listener.local_addr().expect("listener address");
    let first = Rc::new(Cell::new(true));
    let _server = spawn_local(async move {
      loop {
        let Ok((stream, _peer)) = listener.accept().await else {
          return;
        };
        let flag = Rc::clone(&first);
        drop(spawn_local(serve(stream, flag)));
      }
    });

    let clock: Rc<dyn Clock> = Rc::clone(&driver) as Rc<dyn Clock>;
    let client = ClientBuilder::new(Rc::clone(&driver))
      .with_clock(clock)
      .build()
      .expect("client");
    let url = format!("http://127.0.0.1:{}/demo", addr.port());

    // La prima richiesta incontra una risposta troncata; il middleware di retry apre una nuova connessione e riesce.
    let resp = client
      .get(url.clone())
      .send_with(retry_mid(
        RetryCfg::new().with_delay(Duration::from_millis(1)),
      ))
      .await
      .expect("retried request");
    println!("retry status: {}", resp.status());
    let body = resp.into_buf().await.expect("retry body");
    println!("retry body: {}", String::from_utf8_lossy(body.as_slice()));

    // Il middleware di header inietta un campo nella richiesta normale.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Il percorso di comodità usa il client predefinito thread-local.
    install_default_client(client);
    let body = get(url.clone())
      .header("x-demo", "convenience")
      .send()
      .await
      .expect("default get")
      .into_buf()
      .expect("default body");
    println!("default get: {}", String::from_utf8_lossy(body.as_slice()));

    let body = post(url)
      .body_buf(b"payload".as_slice())
      .send()
      .await
      .expect("default post")
      .into_buf()
      .expect("default post body");
    println!("default post: {}", String::from_utf8_lossy(body.as_slice()));

    // I costruttori di middleware sono semplici valori; questa riga dimostra che si può costruire un ausiliario di header senza detenere il client.
    let _mid = header_mid("x-example", "value");
  });
}

/// Continua a leggere byte in `buf`; restituisce `false` a fine input.
async fn fill<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> bool {
  let chunk = LocalBufMut::with_cap(READ_CHUNK);
  let (res, chunk) = stream.read(chunk).await;
  match res {
    Ok(0) => false,
    Ok(cnt) => {
      buf.extend_from_slice(&chunk.as_slice()[..cnt]);
      true
    }
    Err(_) => false,
  }
}

/// Legge un header della richiesta e ne restituisce la lunghezza.
async fn read_head<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> IoResult<usize> {
  loop {
    if let Some(pos) = buf.windows(4).position(|win| win == b"\r\n\r\n") {
      return Ok(pos + 4);
    }
    if !fill(stream, buf).await {
      return Err(IoError::from(ErrorKind::UnexpectedEof));
    }
  }
}

/// Serve richieste keep-alive; la prima risposta è intenzionalmente troncata.
async fn serve<S: AsyncReadRent + AsyncWriteRent>(mut stream: S, first: Rc<Cell<bool>>) {
  let mut buf = Vec::new();
  loop {
    let Ok(head_end) = read_head(&mut stream, &mut buf).await else {
      return;
    };
    buf.drain(..head_end);
    if first.replace(false) {
      let _ = stream
        .write_all(LocalBuf::from_static(b"HTTP/1.1 200 OK\r\nContent-Len"))
        .await;
      return;
    }
    let mut out = format!(
      "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nX-Demo: yes\r\n\r\n",
      BODY.len()
    )
    .into_bytes();
    out.extend_from_slice(BODY);
    if stream
      .write_all(LocalBuf::copy_from_slice(&out))
      .await
      .0
      .is_err()
    {
      return;
    }
    let _ = stream.flush().await;
  }
}
```

## Flag delle funzionalità

Nessuna dipendenza facoltativa è abilitata per impostazione predefinita.

- `json`: abilita codifica/decodifica `sonic-rs`, aggiungendo `.json_body()`, `Response::json()` e `DefaultResponse::json()`.
- `tls`: abilita `hio_tls` e `rustls`, aggiungendo HTTPS, negoziazione ALPN e `ClientBuilder::with_tls_cfg`.
- `ktls`: su `tls`, delega il livello record TLS al kernel Linux; dopo il handshake la connessione non occupa più stato TLS in user-space; se il kernel non ha il modulo `tls` caricato, torna automaticamente all'implementazione user-space.

Attivali in `Cargo.toml` nelle dipendenze secondo necessità, ad esempio abilitando JSON e TLS insieme: `features = ["json", "tls"]`.

## Client

`ClientBuilder::new(driver)` accetta un driver e produce un `Client` clonabile. La clonazione incrementa solo il conteggio di riferimenti; tutti i handle condividono pool di connessioni, resolver e configurazione TLS.

Configurazione comune:

- `with_timeout(Duration)`: termine predefinito per l'intera richiesta; `.timeout()` lo override per singola richiesta.
- `with_pool_cfg(PoolCfg)`: limiti di connessioni inattive per sito e globali, tempo di sopravvivenza inattiva.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` o `H2PriorKnowledge`.
- `with_default_header(name, value)`: viene iniettato quando la richiesta non contiene il campo.
- `with_max_redirect(u32)`: predefinito 5; a 0 non segue i redirect.
- `with_resolver(Resolver)`: sostituisce il resolver DNS predefinito.
- `with_clock(Rc<dyn Clock>)`: sostituisce l'orologio usato per i timestamp di inattività; nei test deterministici si passa un driver simulato.
- `with_tls_cfg(ClientConfig)`: usa la configurazione rustls fornita dal chiamante; alla build viene comunque sovrascritto `alpn_protocols` e abilitato l'estrazione delle chiavi di traffico.
- `with_root_cert(der)`: aggiunge un ancoraggio di fiducia DER alla configurazione predefinita.

L'insieme dei certificati radice nella configurazione TLS predefinita è vuoto: per HTTPS bisogna fornire esplicitamente un ancoraggio di fiducia o una configurazione completa, altrimenti il handshake fallirà per impossibilità di verificare il certificato del server.

```rust
// system_root_li() legge la libreria di certificati della piattaforma e restituisce una lista di CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// In alternativa si può chiamare solo .with_root_cert(der) per aggiungere un singolo ancoraggio di fiducia.
let client = hio_req::ClientBuilder::new(driver.clone())
  .with_timeout(std::time::Duration::from_secs(30))
  .with_tls_cfg(tls_cfg)
  .build()?;

let resp = client
  .post("https://example.com/api")
  .header("accept", "application/json")
  .body_buf(b"payload".as_slice())
  .send()
  .await?;
```

`Client` espone `get`, `post`, `put`, `delete`, `head` e `request(method, url)`. I metodi di `RequestBuilder` sono tutti a catena:

- `header(name, value)`: aggiunge un campo; il nome viene normalizzato in minuscolo.
- `body_buf(impl IoBuf)`: copia il prefisso visibile come corpo in memoria.
- `body_local(LocalBuf)`: trasferisce direttamente il corpo in memoria senza copia.
- `body_file(file, offset, len)`: usa un intervallo di file come corpo della richiesta.
- `timeout(Duration)`: override del termine per la corrente richiesta.
- `json_body(&T)`: serializza il corpo in JSON e imposta il content type.
- `send()`: invia tramite il pipeline predefinito.
- `send_with(mid)`: avvolge un ulteriore livello di middleware attorno a `Client::execute`.
- `into_request()`: parse solo l'URL e restituisce `Request`, comodo per combinazioni di servizi custom.

`Response` espone:

- `status()`: `StatusCode`, con `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` e `is_informational()`.
- `header(name)`: cerca il primo campo per nome, case-insensitive.
- `header_li()`: restituisce viste di tutti i campi in wire order.
- `chunk_managed()`: restituisce il prossimo frammento `LocalBuf`; a fine corpo restituisce `None`.
- `into_buf()`: aggrega il resto del corpo della risposta in un `LocalBuf`.
- `json::<T>()`: decodifica il resto del corpo della risposta in JSON.

I tipi per corpo, metodo, stato e header sono rispettivamente `Body`, `Method`, `StatusCode` e `HeaderPair`; `Method::custom` valida i metodi custom secondo la sintassi token di RFC 9110.

## Middleware

I middleware si basano su `AsyncFn`: il servizio è un `AsyncFn(Request) -> Result<Response>` arbitrario, il middleware è `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` li compone, `Middleware` avvolge il risultato della composizione; l'intera catena non ha dispatch dinamico.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

I middleware che devono conservare configurazione implementano `Mid`: il metodo `run` tratta il servizio interno come parametro generico, così le funzioni ausiliarie non devono nominare il tipo di servizio specifico e restano completamente monomorfizzate.

- `retry_mid(RetryCfg)`: ritenta solo metodi idempotenti; di default due retry. `RetryCfg` supporta `with_max_retry`, `with_delay`, `with_backoff` e `with_retry_if`; la valutazione integrata copre `UnexpectedEof`, reset di connessione, broken pipe e timeout. Le richieste con corpo non riplayable (es. file aperti) non vengono ritentate.
- `timeout_mid(Duration)`: termine per un singolo tentativo; allo scadere restituisce `ReqError::Timeout`.
- `header_mid(name, value)`: inietta il campo quando assente.
- `bearer_auth_mid(token)`: inietta `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` accetta un middleware `AsyncFn` grezzo, `Middleware::with_mid` un costruttore `Mid`; i due si possono comporre in catena alternando.

## Client thread-local predefinito

`install_default_client(client)` installa un client specifico sul thread corrente; `clear_default_client()` lo rimuove. Dopo è possibile chiamare le funzioni free senza detenere esplicitamente il client:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Le funzioni free includono `get`, `post`, `put`, `delete`, `head` e `request(method, url)`, restituiscono `DefaultRequestBuilder` e dopo l'invio si ottiene `DefaultResponse`. Lo slot predefinito è salvato con `thread_local! { LazyCell<RefCell<Option<...>>> }` e non viene allocato se non in uso.

Questo percorso di comodità richiede l'erasure del tipo di driver specifico, quindi ogni chiamata boxa un future locale; il `Client` tipizzato e l'intero pipeline di middleware restano a zero boxing. Se nessun client è installato, l'invio restituisce `ReqError::NoDefaultClient`.

## Riutilizzo delle connessioni e negoziazione del protocollo

Le connessioni HTTP/1.1 sono inserite in `ConnPool` per sito. Quando il corpo della risposta è completamente scaricato e `keep-alive` è valido, il lease usa `mark_reusable` per tornare nel pool; connessioni abbandonate precocemente, con errore di protocollo o timeout vengono chiuse direttamente. L'hook di reclamation a 1 Hz sull'esecutore pulisce le connessioni inattive scadute; `Client::idle_conn_cnt()` e `idle_site_cnt()` permettono di osservare lo stato del pool.

Le connessioni HTTP/2 sono conservate in una mappa single-core per sito; più richieste sulla stessa connessione detengono ciascuna un `H2Stream` indipendente. Dopo `GOAWAY`, fallimento di trasporto o chiusura, la successiva lookup la rimuove e ne crea una nuova on demand; la mappa ha un limite di siti e in eccesso elimina prima le connessioni non utilizzabili.

Selezione del protocollo:

- In chiaro con `H2PriorKnowledge`: si spezza direttamente il `TcpStream` e si invia l'HTTP/2 prior-knowledge.
- In chiaro con altre policy: si usa HTTP/1.1.
- TLS: dopo il handshake si legge l'ALPN; se la negoziazione produce `h2` si spezza il flusso TLS e si passa a HTTP/2, altrimenti si usa HTTP/1.1.

Quando l'host dell'URL è un letterale IPv4 o IPv6, si connette direttamente senza query DNS; per gli altri host si applica Happy Eyeballs v2 di RFC 8305: query parallele AAAA e A, interleave per famiglia, un nuovo tentativo di connessione ogni 250 ms; il primo successo vince e si annullano gli altri. Una query di famiglia che fallisce o è vuota non blocca l'altra.

I redirect seguono di default al massimo 5 hop e supportano 301, 302, 303, 307, 308. Per 303 e per richieste non idempotenti su 301/302 si converte in `GET` e si scarta il corpo, rimuovendo i campi che lo descrivono; 307/308 preservano il metodo e il corpo riplayable — se non riplayable, la risposta viene restituita invariata. I `Location` relativi vengono risolti secondo RFC 3986; riferimenti solo a frammento tipo `#fragment` conservano il percorso e la query correnti; un redirect cross-origin rimuove `authorization`, `cookie`, `proxy-authorization` e il vecchio `host`. A hop esauriti si restituisce `ReqError::TooManyRedirect`; con `with_max_redirect` a 0 non si segue e si restituisce direttamente la risposta `3xx`.

## Struttura dei moduli

- `src/client.rs`: client, builder, richieste e risposte, client predefinito e dispatch del protocollo.
- `src/mid.rs`: middleware `AsyncFn`, `Next`, `pipe`, `Middleware` e retry, timeout, iniezione di header.
- `src/auth.rs`: parsing dell'URL e authority inline di 24 byte.
- `src/pool.rs`: pool di connessioni inattive con controllo per sito e per quantità totale, e hook di reclamation.
- `src/h1.rs`: scanning messaggi HTTP/1.1, parsing header, decodifica chunked e encoding delle richieste.
- `src/hpack.rs`: tabella statica RFC 7541, codifica/decodifica Huffman canonico e tabella dinamica da 4 KB.
- `src/h2.rs`: codifica/decodifica frame RFC 9113, controllo del traffico bidirezionale, macchinina a stati dei flussi e punto d'ingresso della connessione.
- `src/error.rs`: `ReqError` unificato, con forward trasparente degli errori delle dipendenze.
- `tests/client.rs`: test end-to-end per HTTP/1.1, HTTP/2, upload di file, redirect, JSON, middleware, client predefinito e TLS.
- `tests/h2.rs`: test regression per codifica/decodifica HPACK, macchinina a stati dei frame, controllo del traffico, cancellazione e risveglio.
- `tests/miri_mem.rs`: audit per cancellazione, retry di mezzo-pacchetto, cancellazione di cento flussi, reclamation a zero e densità di mille connessioni.

## Test

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

La parte simulata di `tests/miri_mem.rs` gira sotto Tree Borrows e source-checking strict di Miri; la parte loopback reale apre mille connessioni keep-alive su Linux e macOS, stampa `ktls_cnt`, `user_tls_size`, `rss_delta_kb` e `kb_per_conn` e verifica che il numero di descrittori torni al valore iniziale. Su Linux con `ktls` abilitato e modulo `tls` caricato nel kernel, `ktls_cnt` deve essere 1000 e `user_tls_size` deve essere 0; altrimenti si torna a TLS user-space con occupazione inferiore a 2 KB per connessione.
