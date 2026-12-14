# hio_srv

Serverul HTTP al hio; implicit oferă HTTP/1.1, iar HTTP/2 și HTTP/3 se pot activa prin caracteristici.

Antetele de cerere sunt analizate pe loc în fereastra de citire; rutarea și middleware-ul se combină la compilare în tipuri generice, iar răspunsurile suportă atât bufferizare într-o singură trecere, cât și trimitere în flux. Fiecare conexiune rămâne pe nucleul care a acceptat-o; calea cererii nu conține `Arc`, lock-uri, obiecte `dyn` sau future-uri ambalate.

## Caracteristici principale

- Analiza antetelor de cerere fără copiere: numele câmpurilor și valorile sunt intervale de octeți din fereastra de citire, fără a fi copiate în `String`; scanarea SIMD, tabelul de token-uri RFC 9110 și decodarea chunked provin din `hio_http1` și partajează același nucleu de securitate cu clientul.
- Prevenire strictă a request smuggling: se refuză coexistența `Content-Length` și `Transfer-Encoding`, lungimile duplicate, obs-fold și caracterele de control, iar dimensiunea antetelor și numărul de câmpuri sunt limitate.
- Se suportă corpuri de cerere goale, `Content-Length` și `Transfer-Encoding: chunked`, toate fiind decodate uniform în `LocalBuf`.
- `H1Conn` poate citi corpul cererii într-un `LocalBuf` sau îl poate produce bloc cu bloc; rutarea din `Router` colectează întregul corp al cererii înainte de distribuire, astfel încât funcția de procesare primește întotdeauna conținutul complet.
- Răspunsurile suportă atât bufferizarea într-o singură trecere, cât și trimiterea în flux prin chunk-uri; handle-ul de trimitere în flux este `ChunkTx`.
- `StreamBody::deferred` și `ChunkTx::write_head` permit amânarea emiterii antetelor de răspuns; `ChunkTx::release_head` sincron este destinat pazei `Drop`, iar ambele permit implementarea unei bariere de scriere a antetelor la nivel superior.
- La eșecul scrierii pe conexiune, canalul este închis imediat, trimiterea prin `ChunkTx` returnează o eroare, iar co-routinele de business pot fi anulate pe loc.
- `Router` generic suportă `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` și `layer`.
- Caracteristica opțională `tls` realizează handshake-ul de server pe baza `hio_tls`.
- Caracteristica opțională `h2` oferă un server HTTP/2: HPACK, multiplexarea fluxurilor, controlul fluxului, analiza `PRIORITY`, `PING`, `RST_STREAM` și `GOAWAY`.
- Caracteristica opțională `h3` oferă un server HTTP/3 pe baza `hio_quic`: cadre RFC 9114, QPACK RFC 9204, ascultare duală TCP și UDP pe același port, precum și descoperirea `Alt-Svc`. Cu această caracteristică dezactivată, nu se compilează niciun cod HTTP/3 sau QUIC.
- Conexiunile TLS sunt distribuite în funcție de ALPN; conexiunile în clar detectează mai întâi prefața de conexiune h2c, iar cererile HTTP/1.1 pot fi preluate de parserul HTTP/1.1 fără a aștepta prefața.
- Răspunsurile în flux HTTP/2 reutilizează `ChunkTx` și barierea de antete amânate, cu backpressure din controlul fluxului; la resetarea fluxului de către partener, partea de business este întreruptă imediat.
- Oprirea elegantă se realizează prin lățul Ctrl+C/SIGTERM oferit de `hio_signal::ShutdownFlag` și `watch_ctrl_c`, așteptând ca conexiunile în curs să se încheie în fereastra de golire.

## Utilizare

Exemplul de mai jos corespunde fișierului `examples/hello.rs`.

```rust
use hio::{Runtime, rt::current_net_core, signal::ShutdownFlag};
use hio_srv::{Response, Router, Server};

fn main() -> hio::IoResult<()> {
  let rt = Runtime::new()?;
  rt.block_on(async {
    let app = Router::new()
      .get("/", || async { Response::ok("hello") })
      .get("/health", || async { Response::ok("ok") });
    Server::on(current_net_core(), "127.0.0.1:8080")?
      .with_shutdown_flag(ShutdownFlag::new())
      .serve(app)
      .await
  })
}
```

Acest crate oferă doar metodele explicite, bazate pe primire, `Server::on` și `Server::with_listener`. Metodele implicite, care preiau runtime-ul curent, `bind` și `with_ctrl_c`, sunt oferite de fațada [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), pentru a evita dependența inversă a pachetului de protocol față de fațadă.

## Interfețe

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; parametrii endpoint-ului QUIC și a tabelului QPACK pentru `serve_h3`, limita de conexiuni și timeout-urile sunt preluați în totalitate din `SrvCfg`.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` și `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; înainte de a amâna emiterea antetelor se pot apela în continuare `header`, `set_cookie` și `set_status`.
- `Layer` și `Service`: contractul pentru middleware, care încapsulează serviciul interior prin valoare.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: limitele pentru antetele și corpurile cererilor, conexiunile persistente, timeout-ul de citire pentru o singură operație, bugetul total pentru antete, fereastra de golire și `with_max_stream_limit`; `with_head_timeout` setează bugetul total `head_timeout`, care constrânge separat handshake-ul TLS, detectarea HTTP/2 în clar, prefața de după handshake și intervalul de la primul octet de antet până la antetul complet; un antet de cerere HTTP/3 este, de asemenea, supus aceluiași buget; așteptarea inactivă keep-alive pe conexiunile deja stabilite rămâne supusă doar lui `read_timeout`.
## Structura fișierelor

- `src/server.rs`: legarea `Server`, ascultarea, oprirea elegantă și distribuirea protocoalelor.
- `src/router.rs`, `src/layer.rs`: rutare generică, potrivirea metodelor și straturi de middleware.
- `src/ctx.rs`, `src/body.rs`, `src/http.rs`: tipuri comune precum contextul cererii, corpul cererii și versiunea HTTP.
- `src/response.rs`, `src/write.rs`: bufferizarea răspunsului, `StreamBody`, `ChunkTx` și bariera de scriere a antetelor.
- `src/h1/`: conexiunea HTTP/1.1 și vizualizarea antetelor; gramatica de segmentare a cadrelor, divizarea câmpurilor și decodarea chunked provin din `hio_http1`, iar `scan.rs` păstrează doar specializările pentru server.
- `src/h2/`: conexiunea HTTP/2 și tabelul de fluxuri; `conn/` este împărțit pe componente de distribuire, cadre, ciclu de viață, pompare și stare.
- `src/h3/`: vizualizarea antetelor HTTP/3 și corutina de scriere.

## TLS

După activarea funcționalității `tls`, transmiteți `hio_tls::TlsAcceptor` către `Server::with_tls`. Dacă nu este activată, nu se adaugă nicio dependență TLS.

## HTTP/2

Activează funcționalitatea `h2`. Compilarea implicită include totuși doar HTTP/1.1; dacă nu este activată, nu se adaugă nicio dependență.

Conexiunile TLS sunt distribuite pe baza ALPN: negocierea `h2` duce la o conexiune HTTP/2, negocierea `http/1.1` sau lipsa unei negocieri de protocol duce la HTTP/1.1, iar celelalte protocoale sunt închise direct. Serverul declară lista de protocoale suportate printr-o constantă integrată:

```rust
// Configurarea de server rustls listează protocoalele ALPN suportate de acest serviciu.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Conexiunile în clar detectează preambulul conexiunii HTTP/2, comparând octeții unul câte unul și oprindu-se la prima nepotrivire. Astfel, cererile HTTP/1.1 scurte pot fi transmise parserului HTTP/1.1 fără a aștepta octeții următori; octeții citiți în timpul detectării sunt retransmiși integral acelui parser.

Funcția de procesare citește `Version::Http2` într-o cerere HTTP/2 și continuă să folosească aceleași `Ctx`, `Router`, `Response`, `StreamBody` și `ChunkTx`. Răspunsul bufferizat este codificat într-un cadru `HEADERS` și cadre `DATA` supuse controlului de flux; răspunsul în flux respectă bariera de întârziere a antetelor înainte de trimiterea antetului, apoi fiecare bloc de date este segmentat în funcție de dimensiunea cadrului primite de la corespondent și de ferestrele de trimitere pe două niveluri (conexiune și flux). Când corespondentul trimite `RST_STREAM`, fluxul respectiv este întrerupt imediat, iar următoarea apelare a `ChunkTx::send` din partea aplicației returnează `StreamClosed`. `SrvCfg::with_max_stream_limit` stabilește limita maximă de fluxuri concurente anunțată extern.

În timpul opririi, conexiunea trimite un `GOAWAY` care conține primul număr de flux refuzat, respinge fluxurile noi și așteaptă finalizarea fluxurilor deja acceptate. După ce tabelul de fluxuri este golit sau expiră fereastra de evacuare, conexiunea este închisă.

## HTTP/3

Activarea funcționalității `h3` permite integrarea transportului QUIC și a stivei de protocoale HTTP/3; dacă nu este activată, compilarea nu include niciun cod HTTP/3 sau QUIC.

`Server::serve_h3` leagă un socket UDP pe aceeași adresă cu ascultătorul TCP și gestionează simultan ambele tipuri de transport. Conexiunile HTTP/1.1 și HTTP/2 folosesc TCP, iar conexiunile QUIC folosesc UDP și sunt convertite în fluxuri de cereri HTTP/3. Cele două tipuri de transport partajează același `Router`, același comutator de oprire, precum și aceleași `Ctx`, `Response`, `StreamBody` și `ChunkTx`: funcția de procesare citește `Version::Http3`, iar restul comportamentului este complet identic cu HTTP/1.1 și HTTP/2. Întârzierea antetelor de răspuns și corpul de răspuns în flux utilizează aceeași barieră de scriere a antetelor și aceeași semantică de anulare.

La sfârșitul oricărui ciclu, `serve_h3` oprește celelalte transporturi și returnează eroarea care a determinat încheierea. O oprire normală și finalizarea evacuării QUIC returnează `Ok`.

Configurarea TLS pentru QUIC trebuie să includă `hio_h3::ALPN_H3`. După ce clientul află punctul de acces prin `Alt-Svc`, se conectează prin UDP pe același port.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` și `Response::with_alt_svc` adaugă la răspunsurile HTTP/1.1, HTTP/2 și HTTP/3 câmpul `Alt-Svc: h3=":PORT"; ma=86400`. Dacă răspunsul conține deja un câmp `alt-svc`, valoarea originală este păstrată; dacă portul este 0, se ignoră. Dacă un proxy invers termină QUIC, se poate transmite portul propriu al proxy-ului.

Când clientul trimite `STOP_SENDING` pentru un flux de răspuns, corutina de scriere HTTP/3 este trezită imediat. Aceasta renunță la receptorul corpului de răspuns, iar următoarea apelare a `ChunkTx::send` din partea aplicației returnează imediat `StreamClosed`, astfel încât generatorul RPC în flux nu mai trebuie să aștepte o cerere care nu se va finaliza niciodată.

În timpul unei reporniri la cald, punctul de acces QUIC include în DCID-ul emis de server generația și numărul nucleului. Programul eBPF `SK_REUSEPORT` redirecționează pachetele cu antet scurt din generația veche către socket-ul care deține cheia corespunzătoare, în timp ce noile pachete Initial urmează generația curentă. După declanșarea comutatorului de oprire, punctul de acces vechi trimite un `GOAWAY` cu primul număr de flux refuzat, respinge cererile noi și continuă să deservească toate fluxurile deja acceptate; după ce punctul de acces este evacuat, acesta se închide.
