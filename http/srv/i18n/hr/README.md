# hio_srv

HTTP poslužitelj za hio, zadano nudi HTTP/1.1, a HTTP/2 i HTTP/3 mogu se omogućiti značajkama.

Zaglavlja zahtjeva parseiraju se na mjestu unutar prozora za čitanje, a rutiranje i middleware u fazi kompajliranja sastavljaju se u generičke tipove; odgovori podržavaju buferiranje u jednom potezu i strimsko slanje. Svaka veza ostaje na jezgri koja ju je prihvatila, a putanja zahtjeva ne sadrži `Arc`, brave, `dyn` objekte ni heapirane future.

## Ključne značajke

- Parseiranje zaglavlja zahtjeva bez kopiranja: imena polja i vrijednosti jesu samo rasponi bajtova unutar prozora za čitanje i ne kopiraju se u `String`; SIMD skeniranje, tablica tokena iz RFC 9110 i dekodiranje chunked sadržaja potječu iz `hio_http1` te dijele isto sigurnosno jezgro s klijentom.
- Stroga zaštita od request smugglinga: odbijaju se istodobni `Content-Length` i `Transfer-Encoding`, dupli duljinski podaci, obs-fold i kontrolni znakovi, a ograničavaju se veličina zaglavlja i broj polja.
- Podržani su prazno tijelo zahtjeva, tijela s `Content-Length` te `Transfer-Encoding: chunked`, koja se sve dekodiraju u `LocalBuf`.
- `H1Conn` može pročitati tijelo zahtjeva u jedan `LocalBuf` ili ga isporučivati po blokove; putanja `Router`a prije distribucije prikuplja cijelo tijelo zahtjeva, pa funkcija obrade uvijek prima potpuni sadržaj.
- Odgovori podržavaju buferiranje u jednom potezu i strimsko slanje po blokovima, a rukovalac strimskog slanja jest `ChunkTx`.
- `StreamBody::deferred` i `ChunkTx::write_head` podržavaju odgođeno ispisivanje zaglavlja odgovora; sinhrona `ChunkTx::release_head` namijenjena je `Drop` čuvanju, a oboje mogu na višoj razini implementirati barijeru pisanja zaglavlja.
- Kada pisanje na poveznicu ne uspije, kanal se odmah zatvara, slanje kroz `ChunkTx` odmah vrati pogrešku, a poslovni koregent se može odmah poništiti.
- Generički `Router` podržava `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` i `layer`.
- Opcionalna značajka `tls`, zasnovana na `hio_tls`, za dovršavanje poslužiteljskog rukovanja.
- Opcionalna značajka `h2` koja pruža HTTP/2 poslužitelj: HPACK, multiplexirani strimovi, kontrola prometa, analiziranje `PRIORITY`, `PING`, `RST_STREAM` i `GOAWAY`.
- Opcionalna značajka `h3` koja na temelju `hio_quic` pruža HTTP/3 poslužitelj: okviri RFC 9114, QPACK iz RFC 9204, dual-stack TCP i UDP poslušanje na istom portu te otkrivanje `Alt-Svc`. Kada je ta značajka isključena, nijedan HTTP/3 ili QUIC kod se ne kompajlira.
- TLS veze distribuiraju se prema ALPN; nešifrirane veze prvo detektiraju h2c predgovor veze, a zahtjevi HTTP/1.1 ne moraju čekati predgovor da bi se proslijedili HTTP/1.1 analizatoru.
- HTTP/2 strimovani odgovori koriste `ChunkTx` i odgođenu barijeru zaglavlja s povratnim tlakom kontrole prometa; kada protivna strana resetira strim, poslovna strana se odmah prekida.
- Kroz `hio_signal::ShutdownFlag` i `watch_ctrl_c` pružena je Ctrl+C/SIGTERM zavorek za uredno gašenje, pri čemu se čeka da se veze u tijeku završe unutar prozora za pražnjenje.

## Upotreba

Sljedeći primjer odgovara `examples/hello.rs`.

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

Ovaj crate pruža samo eksplicitno, primanjem pokretano `Server::on` i `Server::with_listener`. Implicitno uzimanje trenutne runtime okruženja putem `bind` i `with_ctrl_c` osigurava facada [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), čime se izbjavlja reverzna ovisnost protokolskog paketa o facadi.

## Sučelje

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; parametri QUIC krajnje točke i QPACK tablice za `serve_h3`; gornja granica veza i vrijeme isteka ujednočeno se uzimaju iz `SrvCfg`.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` i `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; prije odgođenog slanja zaglavlja i dalje se mogu pozvati `header`, `set_cookie` i `set_status`.
- `Layer` i `Service`: middleware ugovor, omatanje unutrašnjeg servisa po vrijednosti.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: gornja granica zahtjevnog zaglavlja i tijela, dugotrajne veze, vrijeme isteka za jedno čitanje, ukupan proračun za cijelo zaglavlje, prozor za pražnjenje i `with_max_stream_limit`; `with_head_timeout` postavlja `head_timeout` kao ukupni proračun za cijelo zaglavlje, čime se ograničavaju TLS rukovanje, otkrivanje nešifriranog HTTP/2, preface nakon rukovanja te od prvog bajta zaglavlja do potpunog zahtjevnog zaglavlja; jedno zahtjevno zaglavlje HTTP/3 podvrgnuto je istom proračunu; keep-alive prazanje na uspostavljenim vezama i dalje se ograničava samo s `read_timeout`.
## Postavljanje datoteka

- `src/server.rs`: vezanje, poslušanje, uredno gašenje i raspodjela protokola za `Server`.
- `src/router.rs`, `src/layer.rs`: generičko usmjeravanje, podudaranje metoda i middleware slojevi.
- `src/ctx.rs`, `src/body.rs`, `src/http.rs`: zajednički tipovi – kontekst zahtjeva, tijelo zahtjeva i verzija HTTP-a.
- `src/response.rs`, `src/write.rs`: baferirani odgovori, `StreamBody`, `ChunkTx` i barijera pisanja zaglavlja.
- `src/h1/`: HTTP/1.1 veza i pregled zaglavlja; gramatika okviranja, razdvajanje polja i chunked dekodiranje dolaze iz `hio_http1`, `scan.rs` zadržava samo specijalizaciju za poslužitelj.
- `src/h2/`: HTTP/2 veza i tablica tokova, `conn/` podijeljen po rasporedu, okvirima, životnom ciklusu, crpki i stanjima.
- `src/h3/`: HTTP/3 pregled zaglavlja i koreutin pisanja.

## TLS

Nakon uključivanja značajke `tls`, proslijedite `hio_tls::TlsAcceptor` u `Server::with_tls`. Ako značajka nije uključena, ovisnost o TLS ne uvodi se.

## HTTP/2

Uključite značajku `h2`. Zadano izgradnje i dalje sadrži samo HTTP/1.1, a kada značajka nije uključena, ne dodaju se nikakve ovisnosti.

TLS veze se rutiraju po ALPN-u: pregovaranje `h2` vodi u HTTP/2 vezu, pregovaranje `http/1.1` ili nepregovarani protokol vodi u HTTP/1.1, ostali protokoli zatvaraju se izravno. Poslužitelj koristi ugrađene konstante za deklaraciju popisa podržanih protokola:

```rust
// rustls konfiguracija poslužitelj navodi ALPN protokole koje ova usluga podržava.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Veze u čistom tekstu sondiraju predgovor HTTP/2 veze, uspoređuju bajt po bajt i prestaju pri prvom neskladu, pa kratki HTTP/1.1 zahtjevi ne čekaju sljedeće bajtove već se odmah predaju HTTP/1.1 parseru; bajtovi pročitani tijekom sonde reproduciraju se neizmijenjeni tom parseru.

Obradnik u HTTP/2 zahtjevu pročita `Version::Http2` i nastavlja koristiti isti set `Ctx`, `Router`, `Response`, `StreamBody` i `ChunkTx`. Baferirani odgovor enkodira se kao jedan `HEADERS` okvir i `DATA` okviri ograničeni kontrolom tokova; strujni odgovor poštuje odloženu barijeru zaglavlja prije slanja zaglavlja, zatim svaki komad podataka dijeli prema veličini okvira sugovornika i dvije razine prozora za slanje (veza i tok), kada sugovornik pošalje `RST_STREAM` taj se tok odmah prekinje, a sljedeći `ChunkTx::send` na poslovnoj strani vrati `StreamClosed`. `SrvCfg::with_max_stream_limit` postavlja objavljeno gornje ograničenje paralelnih tokova.

Pri zaustavljanju veza pošalje `GOAWAY` s prvom odbijenom brojem toka, odbije nove tokove i čeka završetak prihvaćenih tokova; veza se zatvori nakon što se tablica tokova isprazni ili istekne prozor pražnjenja.

## HTTP/3

Uključivanjem značajke `h3` uključuje se QUIC prijenos i HTTP/3 protokolski stupac; kada značajka nije uključena, izgradnja ne sadrži nikakav HTTP/3 ili QUIC kod.

`Server::serve_h3` veže UDP soket na istu adresu kao TCP slušatelj i istovremeno pokreće oba prijenosa. HTTP/1.1 i HTTP/2 veze idu preko TCP-a, QUIC veze preko UDP-a te se pretvaraju u HTTP/3 zahtjevne tokove. Oba prijenosa dijele isti `Router`, isti prekidač zaustavljanja i isti set `Ctx`, `Response`, `StreamBody` i `ChunkTx`: obradnik pročita `Version::Http3`, ostalo ponašanje je potpuno identično kao za HTTP/1.1 i HTTP/2. Odložena zaglavlja odgovora i strujno tijelo odgovora koriste istu barijeru pisanja zaglavlja i semantiku poništavanja.

Kada bilo koja petlja završi, `serve_h3` zaustavi preostale prijenose i vrati grešku koja je uzrokovala kraj. Normalno zaustavljanje i završetak QUIC pražnjenja vraćaju `Ok`.

TLS konfiguracija za QUIC mora navoditi `hio_h3::ALPN_H3`. Klijent kroz `Alt-Svc` sazna krajnju točku, zatim se poveže na isti port putem UDP-a.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` i `Response::with_alt_svc` dodaju `Alt-Svc: h3=":PORT"; ma=86400` odgovorima za HTTP/1.1, HTTP/2 i HTTP/3. Kada odgovor već ima `alt-svc` polje, zadržava se izvorna vrijednost; ako je port 0, zanemaruje se. Ako reverzni proxy završava QUIC, dovoljno je proslijediti vlastiti port proxyja.

Kada klijent pošalje `STOP_SENDING` za tok odgovora, HTTP/3 koreutin pisanja odmah se probudi. Koreutin pisanja odbaci primaoca tijela odgovora, sljedeći `ChunkTx::send` na poslovnoj strani odmah vrati `StreamClosed`, strujni RPC generator ne mora čekati zahtjev koji se nikada neće završiti.

Tijekom vrućeg ponovnog pokretanja QUIC krajnja točka u DCID-u koji poslužitelj izdaje nosi generaciju i broj jezgre. eBPF `SK_REUSEPORT` program vrati pakete s kratkim zaglavljima starijih generacija na soket koji drži njihove ključeve, a novi Initial paketi prate tekuću generaciju. Nakon okidanja prekidača zaustavljanja stara krajnja točka pošalje `GOAWAY` s prvom odbijenom brojem toka, odbije nove zahtjeve, nastavi pružati uslugu svim prihvaćenim tokovima i izađe nakon što se krajnja točka isprazni.
