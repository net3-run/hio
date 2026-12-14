# hio_srv

El servidor HTTP de hio ofereix per defecte HTTP/1.1 i permet activar HTTP/2 i HTTP/3 mitjançant funcionalitats opcionals.

Les capçaleres de sol·licitud s'analitzen in situ dins la finestra de lectura; l'encaminament i els intermediaris es combinen en temps de compilació en un tipus genèric, i les respostes admeten tant l'emmagatzematge en búfer d'una sola passada com l'enviament progressiu. Cada connexió roman al nucli que l'ha acceptada, i la ruta de la sol·licitud no conté `Arc`, bloquejos, objectes `dyn` ni futures empaquetats.

## Característiques principals

- Anàlisi de capçaleres sense còpies: els noms i els valors són intervals de bytes dins la finestra de lectura, sense convertir-los a `String`; l'escaneig SIMD, la taula de tokens de l'RFC 9110 i la descodificació de blocs provenen de `hio_http1` i comparteixen amb el client el mateix nucli de seguretat.
- Protecció estricta contra el contraban de sol·licituds: rebutja la coexistència de `Content-Length` i `Transfer-Encoding`, longituds duplicades, obs-fold i caràcters de control, i limita la mida i el nombre de capçaleres de sol·licitud.
- Admet cossos de sol·licitud buits, cossos amb `Content-Length` i cossos amb `Transfer-Encoding: chunked`, i els descodifica uniformement en un `LocalBuf`.
- `H1Conn` pot llegir el cos de la sol·licitud en un `LocalBuf` o produir-lo bloc a bloc; la ruta del `Router` recull el cos complet abans de distribuir-lo, de manera que la funció de processament sempre rep el contingut complet.
- Les respostes admeten tant l'emmagatzematge en búfer d'una sola passada com l'enviament progressiu per blocs; el manipulador d'enviament progressiu és `ChunkTx`.
- `StreamBody::deferred` i `ChunkTx::write_head` permeten ajornar l'enviament de les capçaleres de resposta; `ChunkTx::release_head`, síncron, està pensat per ser utilitzat amb un guardià `Drop`, i tots dos poden implementar a nivell superior una barrera per a l'enviament de capçaleres.
- Quan falla l'escritura en una connexió, el canal es tanca immediatament, l'enviament de `ChunkTx` genera un error i la corutina de negoci pot cancel·lar-se de seguida.
- El `Router` genèric admet `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` i `layer`.
- Funcionalitat opcional `tls` per completar el protocol d'apretada de mans del servidor mitjançant `hio_tls`.
- Funcionalitat opcional `h2` per oferir un servidor HTTP/2: HPACK, multiplexació de fluxos, control de flux, anàlisi de `PRIORITY`, `PING`, `RST_STREAM` i `GOAWAY`.
- Funcionalitat opcional `h3` per oferir un servidor HTTP/3 basat en `hio_quic`: trames de l'RFC 9114, QPACK de l'RFC 9204, escucha de doble pila TCP i UDP al mateix port, i descobriment mitjançant `Alt-Svc`. Desactivar aquesta funcionalitat impedeix compilar qualsevol codi HTTP/3 o QUIC.
- Les connexions TLS es distribueixen segons l'ALPN; les connexions en text pla primer detecten el preface de connexió h2c, i les sol·licituds HTTP/1.1 es poden lliurar a l'analitzador HTTP/1.1 sense esperar el preface.
- Les respostes progressives d'HTTP/2 continuen utilitzant `ChunkTx` i la barrera d'enviament ajornat de capçaleres, amb retroalimentació de control de flux; quan l'altra part reinicia un flux, el costat de negoci s'interromp immediatament.
- Mitjançant el bloqueig de Ctrl+C/SIGTERM proporcionat per `hio_signal::ShutdownFlag` i `watch_ctrl_c`, el sistema es pot aturar elegantament, esperant que les connexions en curs finalitzin dins la finestra de buidatge.

## Ús

L'exemple següent correspon a `examples/hello.rs`.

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

Aquest crate només ofereix els mètodes explícits basats en recepció `Server::on` i `Server::with_listener`. Els mètodes implícits `bind` i `with_ctrl_c`, que recuperen el runtime en vigor, els ofereix la interfície principal [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), per evitar que el paquet de protocols depengui en sentit invers de la interfície principal.

## Interfícies

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; els paràmetres del punt final QUIC i de la taula QPACK de `serve_h3` hereten el límit màxim de connexions i els temps d'espera des de `SrvCfg`.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` i `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; fins que s'enviïn les capçaleres de forma ajornada, encara es poden cridar `header`, `set_cookie` i `set_status`.
- `Layer` i `Service`: contracte per als intermediaris, que envolten el servei intern per valor.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: límits màxims per a les capçaleres i els cossos de sol·licitud, connexions persistents, temps d'espera per a cada lectura, pressupost total per a capçaleres completes, finestra de buidatge i `with_max_stream_limit`; `with_head_timeout` estableix el pressupost total `head_timeout`, que limita respectivament l'apretada de mans TLS, la detecció de HTTP/2 en text pla, el preface posterior a l'apretada de mans i el període des del primer byte de capçalera fins a la capçalera completa; una capçalera completa d'HTTP/3 també queda subjecta al mateix pressupost. L'espera d'inactivitat de keep-alive en connexions ja establertes continua estant subjecta únicament a `read_timeout`.
## Estructura dels fitxers

- `src/server.rs`: vinculació de `Server`, escucha, aturada elegant i distribució de protocols.
- `src/router.rs` i `src/layer.rs`: encaminament genèric, coincidència de mètodes i capes d'intermediaris.
- `src/ctx.rs`, `src/body.rs` i `src/http.rs`: tipus comuns com el context de sol·licitud, el cos de sol·licitud i la versió HTTP.
- `src/response.rs` i `src/write.rs`: resposta en búfer, `StreamBody`, `ChunkTx` i barrera d'escriptura d'encapçalaments.
- `src/h1/`: connexions HTTP/1.1 i vistes d'encapçalaments; la gramàtica de segmentació, la divisió de camps i la descodificació chunked provenen de `hio_http1`, mentre que `scan.rs` només conserva l'especialització del servidor.
- `src/h2/`: connexions HTTP/2 i taula de fluxos; `conn/` es divideix en distribució, fotogrames, cicle de vida, bomba i estat.
- `src/h3/`: vistes d'encapçalaments i corutines d'escriptura d'HTTP/3.

## TLS

En activar la característica `tls`, es passa `hio_tls::TlsAcceptor` a `Server::with_tls`. Si no s'activa, no s'incorpora cap dependència de TLS.

## HTTP/2

Es activa la característica `h2`. La construcció per defecte continua incloent només HTTP/1.1 i, si no s'activa, no s'afegeix cap dependència.

Les connexions TLS es distribueixen segons ALPN: si es negocia `h2`, s'entra en una connexió HTTP/2; si es negocia `http/1.1` o no es negocia cap protocol, s'entra en HTTP/1.1; qualsevol altre protocol es tanca directament. El servidor declara la llista de protocols admesos mitjançant constants integrades:

```rust
// La configuració del servidor rustls enumera els protocols ALPN admesos per aquest servei.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Les connexions en clar detecten el preàmbul de connexió HTTP/2 mitjançant una comparació byte a byte que s'atura al primer desajust, de manera que les sol·licituds HTTP/1.1 curtes no han d'esperar bytes posteriors abans de ser lliurades a l'analitzador HTTP/1.1; els bytes llegits durant la detecció es reprodueixen tal qual a aquest analitzador.

Quan una funció de processament detecta `Version::Http2` en una sol·licitud HTTP/2, continua utilitzant el mateix conjunt de `Ctx`, `Router`, `Response`, `StreamBody` i `ChunkTx`. La resposta en búfer s'encodeja com un fotograma `HEADERS` i fotogrames `DATA` subjectes al control de flux; la resposta en flux, abans d'enviar els encapçalaments, respecta la barrera d'espera d'encapçalaments i, a continuació, cada bloc de dades es divideix segons la mida dels fotogrames del client i les finestres d'enviament de la connexió i del flux. Quan el client envia `RST_STREAM`, el flux s'interromp immediatament i la següent crida a `ChunkTx::send` des del costat de l'aplicació retorna `StreamClosed`. `SrvCfg::with_max_stream_limit` estableix el límit màxim de fluxos concurrents anunciat externament.

Durant l'apagada, la connexió envia un `GOAWAY` que inclou el número del primer flux rebutjat, rebutja nous fluxos i espera que finalitzin els fluxos ja acceptats. Un cop s'esvaeix la taula de fluxos o expira la finestra de buidatge, es tanca la connexió.

## HTTP/3

En activar la característica `h3` s'accedeix al transport QUIC i a l'apilament d'HTTP/3; si no s'activa, la construcció no inclou cap codi d'HTTP/3 ni de QUIC.

`Server::serve_h3` vincula un sòquet UDP a la mateixa adreça que l'escolta TCP i gestiona simultàniament tots dos transports. Les connexions HTTP/1.1 i HTTP/2 utilitzen TCP, mentre que les connexions QUIC utilitzen UDP i es converteixen en fluxos de sol·licitud HTTP/3. Tots dos transports comparteixen el mateix `Router`, el mateix interruptor d'apagada i el mateix conjunt de `Ctx`, `Response`, `StreamBody` i `ChunkTx`: quan la funció de processament detecta `Version::Http3`, la resta del comportament és exactament igual que en HTTP/1.1 i HTTP/2. L'espera dels encapçalaments de resposta i els cossos de resposta en flux continuen utilitzant la mateixa barrera d'escriptura d'encapçalaments i la mateixa semàntica de cancel·lació.

En finalitzar qualsevol bucle, `serve_h3` atura els transports restants i retorna l'error que ha provocat la finalització. Una apagada normal o la finalització del buidatge de QUIC retornen `Ok`.

La configuració TLS de QUIC ha d'incloure `hio_h3::ALPN_H3`. Un cop el client coneix l'endpoint mitjançant `Alt-Svc`, es connecta per UDP al mateix port.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` i `Response::with_alt_svc` afegiran `Alt-Svc: h3=":PORT"; ma=86400` a les respostes HTTP/1.1, HTTP/2 i HTTP/3. Si la resposta ja inclou un camp `alt-svc`, es conserva el valor original; si el port és 0, es desestima. Si un proxy invers finalitza QUIC, n'hi ha prou de passar-hi el port del proxy.

Quan el client envia `STOP_SENDING` a un flux de resposta, la corutina d'escriptura d'HTTP/3 es desperta immediatament. Aquesta corutina descarta el receptor del cos de la resposta i, en la següent crida a `ChunkTx::send`, el costat de l'aplicació rep immediatament `StreamClosed`, de manera que el generador de RPC en flux no ha d'esperar una sol·licitud que mai no finalitzarà.

Durant un reinici en calent, l'endpoint QUIC inclou la generació i el número de nucli al DCID que el servidor proporciona. El programa eBPF `SK_REUSEPORT` reenvia els paquets de capçalera curta de la generació anterior al sòquet que conserva la seva clau, mentre que els paquets Initial nous segueixen la generació actual. Quan s'activa l'interruptor d'apagada, l'endpoint antic envia un `GOAWAY` amb el número del primer flux rebutjat, rebutja noves sol·licituds, continua atendent tots els fluxos ja acceptats i finalitza un cop s'ha buidat.
