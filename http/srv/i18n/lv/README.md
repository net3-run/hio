# hio_srv

hio HTTP serveris pēc noklusējuma nodrošina HTTP/1.1, un, iespējojot atbilstošās funkcijas, to var paplašināt līdz HTTP/2 un HTTP/3.

Pieprasījuma galvenes tiek parsētas tieši lasīšanas logā, maršrutēšana un starpārstekas kompilācijas laikā tiek apvienotas ģeneriskā tipā, atbildes var tikt nosūtītas vienā buferī vai straumē. Katrs savienojums paliek tajā pašā procesora kodolā, kas to pieņēma, un pieprasījuma ceļā nav `Arc`, slēdzeņu, `dyn` objektu vai iepakotu future.

## Galvenās funkcijas

- Nulle kopiju pieprasījuma galveņu parsēšana: lauku nosaukumi un vērtības ir baistu diapazoni lasīšanas logā, netiek kopēti tipa `String`; SIMD skenēšana, RFC 9110 tokenu tabula un chunked dekodēšana nāk no `hio_http1` un koplieto ar klientu to pašu drošības kodolu.
- Stingra pieprasījumu kontrabandas novēršana: tiek noraidīta `Content-Length` un `Transfer-Encoding` vienlaicīga klātbūtne, dubultie garumi, obs-fold, kontroles simboli, kā arī tiek ierobežots pieprasījuma galveņu izmērs un lauku skaits.
- Atbalsta tukšu pieprasījuma ķermeni, `Content-Length` un `Transfer-Encoding: chunked` pieprasījuma ķermeni; visi tiek vienoti dekodēti uz `LocalBuf`.
- `H1Conn` var nolasīt pieprasījuma ķermeni vienā `LocalBuf` vai izvadīt to pa daļām; `Router` ceļš pirms izplatīšanas savāc pilnīgu pieprasījuma ķermeni, apstrādes funkcija vienmēr saņem pilnu saturu.
- Atbildes atbalsta gan vienreizēju buferizāciju, gan pa daļām straumētu izsūtīšanu; straumētās sūtīšanas rokturis ir `ChunkTx`.
- `StreamBody::deferred` un `ChunkTx::write_head` atbalsta atbildes galveņu aizkavētu izsūtīšanu; sinhronais `ChunkTx::release_head` ir paredzēts `Drop` sarga lietošanai, un abi augstākā līmenī var realizēt galveņu rakstīšanas šķēršli.
- Ja savienojuma rakstīšana neizdodas, kanāls tiek nekavējoties aizvērts, `ChunkTx` sūtīšana uzreiz rada kļūdu, un biznesa korutīna var nekavējoties atcelt darbību.
- Ģeneriskais `Router` atbalsta `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` un `layer`.
- Opcionāla `tls` īpašība, kas, izmantojot `hio_tls`, pabeidz servera roku satveršanu.
- Opcionāla `h2` īpašība, kas nodrošina HTTP/2 serveri: HPACK, daudzu plūsmu multiplexēšanu, plūsmas kontroli, `PRIORITY` parsēšanu, `PING`, `RST_STREAM` un `GOAWAY`.
- Opcionāla `h3` īpašība, kas, izmantojot `hio_quic`, nodrošina HTTP/3 serveri: RFC 9114 kadrus, RFC 9204 QPACK, TCP un UDP dubultā steka klausīšanos tajā pašā portā, kā arī `Alt-Svc` atklāšanu. Izslēdzot šo īpašību, netiek kompilēts neviens HTTP/3 vai QUIC kods.
- TLS savienojumi tiek izplatīti saskaņā ar ALPN; nešifrētiem savienojumiem vispirms tiek pēts h2c savienojuma priekšvārdi, HTTP/1.1 pieprasījumus var nodot HTTP/1.1 parsētājam, negaidot priekšvārdus.
- HTTP/2 straumētās atbildes turpina izmantot `ChunkTx` un aizkavēto galveņu šķēršli, ar plūsmas kontroles pretspiedienu; ja pretējā puse atiestata plūsmu, biznesa puses darbība tiek nekavējoties apturēta.
- Izmantojot `hio_signal::ShutdownFlag` un `watch_ctrl_c` nodrošināto Ctrl+C/SIGTERM slēģi, tiek veikts elegants izslēgšanās process, gaidot, līdz darba gaitā esošie savienojumi pabeigsies iztukšošanas logā.

## Lietošana

Tālākdotais piemērs atbilst failam `examples/hello.rs`.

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

Šis crate nodrošina tikai eksplītus, pieņemšanas vadītus `Server::on` un `Server::with_listener`. Implicitās pašreizējā izpildlaika `bind` un `with_ctrl_c` metodes nodrošina fasāde [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), lai protokola pakotne neradītu apgrieztu atkarību no fasādes.

## Interfeiss

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; `serve_h3` QUIC galapunkta un QPACK tabulas parametri, savienojumu maksimais skaits un laika limiti vienoti ņemti no `SrvCfg`.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` un `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; pirms aizkavētās galveņu sūtīšanas joprojām var izsaukt `header`, `set_cookie` un `set_status`.
- `Layer` un `Service`: starpnieka līgums, kas ietver iekšējo pakalpojumu pēc vērtības.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: pieprasījuma galveņu un ķermeņa robežas, ilgstoši savienojumi, vienas lasīšanas darbības laika limits, kopējais galveņu budžets, iztukšošanas logs un `with_max_stream_limit`; `with_head_timeout` nosaka `head_timeout` — kopējo galveņu budžetu, kas atsevišķi ierobežo TLS roku satveršanu, nešifrētu HTTP/2 atpazīšanu, priekšvārdus pēc roku satveršanas, kā arī laiku no pirmā galvenes baita līdz pilnīgai pieprasījuma galvenei; viena HTTP/3 pieprasījuma galvainei piemērojamais ir tas pats budžets; jau izveidotu savienojumu keep-alive neaktīvās gaidīšanas laiks joprojām ir ierobežots tikai ar `read_timeout`.
## Failu izkārtojums

- `src/server.rs`: `Server` piesaiste, klausīšanās, elegants izslēgšanās un protokolu izplatīšana.
- `src/router.rs`, `src/layer.rs`: ģeneriskā maršrutēšana, metožu atbilstība un starpnieku slāņi.
- `src/ctx.rs`, `src/body.rs`, `src/http.rs`: kopīgie tipi – lūguma konteksts, lūguma saturs un HTTP versija u. c.
- `src/response.rs`, `src/write.rs`: buferizēta atbilde, `StreamBody`, `ChunkTx` un virsrakstu rakstīšanas barjera.
- `src/h1/`: HTTP/1.1 savienojumi un virsrakstu skats; ieražu gramatika, lauku šķelšana un chunked dekodēšana nāk no `hio_http1`, `scan.rs` satur tikai servera specifikācijas.
- `src/h2/`: HTTP/2 savienojumi un plūsmu tabula; `conn/` sadalīts pa dispečēšanu, ieradiem, dzīves ciklu, sūknī un stāvokli.
- `src/h3/`: HTTP/3 virsrakstu skats un rakstīšanas korents.

## TLS

Ieslēdzot `tls` funkciju, `hio_tls::TlsAcceptor` tiek nodots `Server::with_tls`. Neieslēdzot netiek ieviestas nekādas TLS atkarības.

## HTTP/2

Ieslēdzot `h2` funkciju. Noklusējuma uzbūvē joprojām satur tikai HTTP/1.1; neieslēdzot netiek pievienotas nekādas atkarības.

TLS savienojumi tiek dispečēti pa ALPN: sarunots `h2` → HTTP/2 savienojums, sarunots `http/1.1` vai nesarunots protokols → HTTP/1.1, citi protokoli tiek uzreiz aizvērti. Serveris ar iebūvētu konstanti deklarē atbalstīto protokolu sarakstu:

```rust
// rustls servera konfigurācijā uzskaitīti ALPN protokoli, kurus atbalšo šis serviss.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Plainteksta savienojums detektē HTTP/2 savienojuma sākumu, salīdzinot bajeti pa bajetē un apstājoties pie pirmā nesakritējuma, tāpēc īss HTTP/1.1 lūgums netiek nodots HTTP/1.1 parserim, negaidot turpmākos bajetus; detektēšanas laikā nolasītie bajeti tiek atskaņoti parserim nemainīti.

Apstrādes funkcija HTTP/2 lūgumā nolasīta `Version::Http2` un tālāk izmanto to pašu `Ctx`, `Router`, `Response`, `StreamBody` un `ChunkTx`. Buferizēta atbilde tiek kodēta kā viena `HEADERS` ierade un plūsmas kontrolei pakļautas `DATA` ierades; straumes atbilde pirms virsrakstu nosūtīšanas ievēro atlikto virsrakstu barjeru, pēc tam katru datu bloku sadalīta pēc pretējās puses ieražu lieluma un divu līmeņu sūtīšanas loga (savienojums un plūsma); pretējās puses `RST_STREAM` nosūtīšanas gadījumā plūsma tiek nekavējoties pārtraukta, un biznesa līmenī nākamais `ChunkTx::send` atgriež `StreamClosed`. `SrvCfg::with_max_stream_limit` iestata publiski pieejamo vienlaicīgo plūsmu limitu.

Apstādināšanas laikā savienojums nosūta `GOAWAY` ar pirmo noraidīto plūsmas numuru, noraida jaunas plūsmas un gaida pieņemto plūsmu pabeigšanu; pēc plūsmu tabulas iztīrīšanas vai iztukšošanas loga beigu savienojums tiek aizvērts.

## HTTP/3

Ieslēdzot `h3` funkciju, tiek pievienots QUIC pārsūtījums un HTTP/3 protokola kopa; neieslēdzot uzbūvē nav nekādas HTTP/3 vai QUIC kodas.

`Server::serve_h3` tādā pašā adresē kā TCP klausīšanās piesaistītu UDP ligzdu un vienlaikus vadītu abas pārsūtīšanas. HTTP/1.1 un HTTP/2 savienojumi iet pa TCP, QUIC savienojumi pa UDP un tiek pārvērti par HTTP/3 lūgumu plūsmām. Abas pārsūtīšanas koplieto vienu un to pašu `Router`, vienu un to pašu apstādināšanas slēdzi, kā arī to pašu `Ctx`, `Response`, `StreamBody` un `ChunkTx`: apstrādes funkcija nolasīta `Version::Http3`, pārējās uzvedības pilnībā sakrīt ar HTTP/1.1 un HTTP/2. Aizkavētās atbilžu virsraksti un straumes atbilžu saturs izmanto to pašu virsrakstu rakstīšanas barjeru un atcelšanas semantiku.

Kad jebkurš cikls beidzas, `serve_h3` aptur pārējās pārsūtīšanas un atgriež kļūdu, kas izraisīja beigas. Normāla apstādināšana un QUIC iztukšošanas pabeiga atgriež `Ok`.

QUIC TLS konfigurācijā ir jāuzskaita `hio_h3::ALPN_H3`. Klients, uzzinājis par galapunktu caur `Alt-Svc`, savieno ar to pašu portu caur UDP.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` un `Response::with_alt_svc` HTTP/1.1, HTTP/2 un HTTP/3 atbildēm pievieno `Alt-Svc: h3=":PORT"; ma=86400`. Ja atbildei jau ir `alt-svc` lauks, tiek saglabāta sākotnējā vērtība; ports 0 tiek ignorēts. Ja QUIC beidzas ar reverse proxy, ir pietiekami pārsūtīt paša proxy portu.

Kad klients atbilžu plūsmai nosūta `STOP_SENDING`, HTTP/3 rakstīšanas korents tiek nekavējoties pamodināts. Rakstīšanas korents atsauk atbilžu satura saņēmēju, un biznesa līmenī nākamais `ChunkTx::send` nekavējoties atgriež `StreamClosed` – straumes RPC ģenerators vairs negaida lūgumu, kas nekad nesasniegs pabeigumu.

Karstās pārstarta laikā QUIC galapunkts servera izsniegumā DCID nes paaudzes un kodola numuru. eBPF `SK_REUSEPORT` programma vecās paaudzes īsos galviņu datu pakotnes atgriež ligzdā, kas tur tās atslēgu, savukārt jauni Initial pakas sekos pašreizējai paaudzei. Apstādināšanas slēdzim trūkoties, vecais galapunkts ar pirmo noraidīto plūsmas numuru nosūta `GOAWAY`, noraida jaunos lūgumus, turpina apkalpot visas pieņemtās plūsmas un pēc galapunkta iztukšošanas iziet.
