# hio_srv

HTTP strežnik za hio; privzeto zagotavlja HTTP/1.1, HTTP/2 in HTTP/3 pa je mogoče omogočiti z ustreznimi funkcionalnostmi.

Zaglavlja zahtevkov se razčlenjujejo na mestu znotraj okna za branje, potovanje in posredniki pa se že med prevajanjem združijo v generični tip. Odzivi podpirajo enkratno shranjevanje v predpomnilnik in pretočno pošiljanje. Vsaka povezava ostane na jedru, ki jo je sprejelo; v poti zahtevka ni `Arc`, zaklepanja, objektov `dyn` ali zapakiranih futurejev.

## Ključne značilnosti

- Razčlenjevanje zaglavlja brez kopiranja: imena polj in vrednosti so zgolj razponi bajtov znotraj okna za branje, ne kopirajo pa se v `String`. SIMD-iskanje, tabela tokenov iz RFC 9110 in dekodiranje chunked izhajajo iz `hio_http1` in se z odjemalcem uporabljajo prek istega varnostnega jedra.
- Strogo preprečevanje vlivanja zahtevkov: zavrnjena sta sočasna navzočnost `Content-Length` in `Transfer-Encoding`, podvojene dolžine, obs-fold in nadzorni znaki; omejeni sta tudi velikost zaglavlja in število polj.
- Podprti so prazno telo zahtevka, telo z `Content-Length` in telo z `Transfer-Encoding: chunked`; vse se enotno dekodira v `LocalBuf`.
- `H1Conn` lahko telo zahtevka prebere v `LocalBuf` ali pa ga posreduje po blokih; pot `Router` pred razpošiljanjem zbere celotno telo, zato funkcija za obdelavo vedno prejme polno vsebino.
- Odzivi podpirajo enkratno shranjevanje v predpomnilnik in bločno pretočno pošiljanje; ro
- `StreamBody::deferred` in `ChunkTx::write_head` podpirata odloženo pošiljanje glavic odgovorov; sinhronizirani `ChunkTx::release_head` je namenjen varovalkam `Drop`, oba pa omogočata izvedbo pregrade za pisanje glavic na višji ravni.
- Ob neuspelem zapisovanju v povezavo se kanal takoj zapre, pošiljanje prek `ChunkTx` takoj vrne napako, poslovni tok pa se lahko takoj prekine.
- Generični `Router` podpira `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` in `layer`.
- Izbirna značilnost `tls`, ki s pomočjo `hio_tls` izvede strežniški handshake.
- Izbirna značilnost `h2`, ki zagotavlja strežnik HTTP/2: HPACK, multipleksirane tokove, nadzor pretoka, razlago `PRIORITY`, `PING`, `RST_STREAM` in `GOAWAY`.
- Izbirna značilnost `h3`, ki na podlagi `hio_quic` zagotavlja strežnik HTTP/3: okvirje iz RFC 9114, QPACK iz RFC 9204, dvoslošno poslušanje TCP in UDP na istem vratu ter odkrivanje `Alt-Svc`. Ko je značilnost izklopljena, se ne prevede nobena koda HTTP/3 ali QUIC.
- Povezave TLS se razdelijo po ALPN; pri nešifriranih povezavah se najprej preveri predgovor h2c povezave, zahteve HTTP/1.1 pa se lahko brez čakanja na predgovor neposredno predajo razčlenjevalniku HTTP/1.1.
- Tokoviti odgovori HTTP/2 še vedno uporabljajo `ChunkTx` in pregrado za odložene glavice ter vključujejo povratni tlak nadzora pretoka; ko nasprotna stran ponastavi tok, se poslovna stran takoj prekine.
- S kljukom Ctrl+C/SIGTERM, ki ga zagotavljata `hio_signal::ShutdownFlag` in `watch_ctrl_c`, se strežnik elegantno ustavi in počaka, da se tekoče povezave zaključijo v oknu za izpraznjenje.

## Uporaba

Naslednji primer ustreza `examples/hello.rs`.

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

Ta crate ponuja samo eksplicitno sprejemno poganjanje prek `Server::on` in `Server::with_listener`. Implicitni `bind` in `with_ctrl_c`, ki delujeta v trenutnem runtimeu, zagotavlja vstopna točka [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), da se izogne obratni odvisnosti protokolskega paketa od nje.

## Vmesniki

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; parametri QUIC končne točke in QPACK tabele za `serve_h3`, omejitev števila povezav ter časovne omejitve se enotno prevzemajo iz `SrvCfg`.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` in `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; pred odloženim pošiljanjem glavic je še vedno mogoče klicati `header`, `set_cookie` in `set_status`.
- `Layer` in `Service`: pogodba vmesnega programa, ki notranjo storitev ovije po vrednosti.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: omejitve za zahtevne glavice in telo zahteve, dolgoročne povezave, enkratna časovna omejitev branja, skupni proračun glavic, okno za izpraznjenje in `with_max_stream_limit`; `with_head_timeout` nastavi skupni proračun `head_timeout`, ki ločeno omejuje handshake TLS, zaznavanje nešifriranega HTTP/2, predgovor po handshaku ter čas od prvega bajta glavice do celotne zahtevne glavice; ena sama zahtevna glavica v HTTP/3 je prav tako predmet istega proračuna; neaktivno čakanje keep-alive na vzpostavljenih povezavah pa je še vedno omejeno samo s `read_timeout`.
## Razporeditev datotek

- `src/server.rs`: vezanje, poslušanje, elegantno ustavljanje in razdeljevanje protokolov za `Server`.
- `src/router.rs`, `src/layer.rs`: generično usmerjanje, ujemanje metod in plasti vmesnega programa.
- `src/ctx.rs`, `src/body.rs`, `src/http.rs`: skupne vrste, kot so kontekst zahtevka, telo zahtevka in različice HTTP.
- `src/response.rs`, `src/write.rs`: buferiranje odzivov, `StreamBody`, `ChunkTx` in ovira za pisanje glavic.
- `src/h1/`: povezave HTTP/1.1 in pregled glavic; gramatika razčlenjevanja na okvire, razdeljevanje polj in dekodiranje chunked izhajajo iz `hio_http1`, `scan.rs` pa ohranja le strežniške posebnosti.
- `src/h2/`: povezave HTTP/2 in tabela tokov; `conn/` je razdeljen na razdeljevanje, okvire, življenjski cikel, črpalko in stanja.
- `src/h3/`: pregled glavic HTTP/3 in korutina za pisanje.

## TLS

Ko omogočimo značilnost `tls`, `hio_tls::TlsAcceptor` premoščemo v `Server::with_tls`. Če značilnost ni omogočena, se odvisnost TLS ne uvozi.

## HTTP/2

Omogočimo značilnost `h2`. Privzeta gradnja še vedno vsebuje le HTTP/1.1; če značilnost ni omogočena, se ne doda nobena odvisnost.

Povezave TLS se razdelijo glede na ALPN: ob dogovoru `h2` se vzpostavi povezava HTTP/2, ob dogovoru `http/1.1` ali ob pomanjkanju dogovora se uporabi HTTP/1.1, drugi protokoli pa se neposredno prekinejo. Strežnik z vgrajenimi konstantami izjavi seznam podprtih protokolov:

```rust
// Konfiguracija strežnika rustls izpostavi protokole ALPN, ki jih ta storitev podpira.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Povezave brez šifriranja preiskujejo uvodni del povezave HTTP/2; primerjava poteka bajt za bajtom in se ustavi ob prvem neujemanju, zato kratke zahtevke HTTP/1.1 ni treba čakati na nadaljnje bajte, temveč se nemudoma predajo razčlenjevalniku HTTP/1.1. Bajti, prebrani med preiskovanjem, se dobesedno predajo temu razčlenjevalniku.

Ko funkcija za obdelavo v zahtevki HTTP/2 prebere `Version::Http2`, nadaljuje z uporabo istega nabora `Ctx`, `Router`, `Response`, `StreamBody` in `ChunkTx`. Buferirani odziv se kodira kot en okvir `HEADERS` in okvirji `DATA`, omejeni s tokovnim nadzorom; pretočni odziv pred pošiljanjem glavic spoštuje oviro zakasnitve glavic, nato pa se vsak podatkovni blok razcepi glede na velikost okvira nasprotne strani ter pošiljni omejitvi na ravni povezave in toka. Ko nasprotna stran pošlje `RST_STREAM`, se tok takoj prekine in naslednji klic `ChunkTx::send` na poslovni strani vrne `StreamClosed`. `SrvCfg::with_max_stream_limit` nastavi zunanje razkrit zgornjo mejo hkratnih tokov.

Ob izklopu povezava pošlje `GOAWAY` s prvim zavrnjenim številom toka, zavrne nove tokove in počaka, da se sprejeti tokovi zaključijo; ko se tabela tokov izprazni ali poteče časovni okvir praznjenja, se povezava prekine.

## HTTP/3

Omogočitev značilnosti `h3` omogoči priključitev prenosa QUIC in protokolskega sklada HTTP/3; če ni omogočena, gradnja ne vsebuje nobene kode HTTP/3 ali QUIC.

`Server::serve_h3` na istem naslovu kot TCP poslušanje veže UDP vtičnik in hkrati poganja oba prenosna mehanizma. Povezave HTTP/1.1 in HTTP/2 potekajo prek TCP, povezave QUIC pa prek UDP ter se pretvorijo v tokove zahtevkov HTTP/3. Oba prenosa delita isti `Router`, isti stikalo za izklop ter isti nabor `Ctx`, `Response`, `StreamBody` in `ChunkTx`: funkcija za obdelavo prebere `Version::Http3`, ostalo pa se ravna popolnoma enako kot pri HTTP/1.1 in HTTP/2. Zakasnitev glavic odziva in pretočno telo odziva uporabljata isto oviro za pisanje glavic ter isto semantiko preklica.

Ko se kateri koli zanka zaključi, `serve_h3` ustavi preostale prenose in vrne napako, ki je povzročila zaključek. Ob normalnem izklopu in po praznjenju QUIC vrne `Ok`.

Konfiguracija TLS za QUIC mora navesti `hio_h3::ALPN_H3`. Ko odjemalec prek `Alt-Svc` izve o končni točki, se prek UDP poveže na ista vrata.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` in `Response::with_alt_svc` odzivom HTTP/1.1, HTTP/2 in HTTP/3 doda `Alt-Svc: h3=":PORT"; ma=86400`. Če odziv že vsebuje polje `alt-svc`, se ohrani njegova vrednost; če je vrata 0, se preskoči. Če QUIC zaključuje obratni proxy, preprosto prenesemo vrata tega proxyja.

Ko odjemalec na tok odziva pošlje `STOP_SENDING`, se korutina za pisanje HTTP/3 nemudoma prebudi. Korutina zavrne sprejemno stran telesa odziva, zato naslednji klic `ChunkTx::send` na poslovni strani takoj vrne `StreamClosed`; generatorju pretočnega RPC ni treba čakati na zahtevek, ki se nikoli ne bo zaključil.

Med vročim ponovnim zagonom kvicni končni toček v DCID, ki ga strežnik pošlje, vključi generacijo in številko jedra. Program eBPF `SK_REUSEPORT` pošilja kratkoglavne pakete stare generacije nazaj vtičniku, ki ima njun ključ, novi začetni paketi pa sledijo trenutni generaciji. Ko se sproži stikalo za izklop, stari končni toček pošlje `GOAWAY` s prvim zavrnjenim številom toka, zavrne nove zahtevke, nadaljuje z obravnavo vseh sprejetih tokov in po praznjenju končne točke zaključi delovanje.
