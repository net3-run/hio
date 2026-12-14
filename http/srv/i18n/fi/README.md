# hio_srv

hio:n HTTP-palvelin, joka tarjoaa oletusarvoisesti HTTP/1.1:n ja jonka kautta HTTP/2 ja HTTP/3 voidaan ottaa käyttöön ominaisuuksilla.

Pyyntöotsikot analysoidaan suoraan luettunaikkunassa, reititys ja välityspalvelut yhdistetään käännösaikana geneeriseksi tyypiksi, ja vastaukset tukevat sekä kertakäyttöistä puskurointia että suoratoistoa. Jokainen yhteys pysyy ytimellä, joka vastaanotti sen, eikä pyyntöpolussa ole `Arc`-viittauksia, lukkoja, `dyn`-olioita tai pakattuja futureja.

## Keskeiset ominaisuudet

- Kopioimaton pyyntöotsikoiden analysointi: kentännimet ja -arvot ovat luettunaikkunan bittivälejä, eikä niitä kopioida `String`-arvoiksi; SIMD-haku, RFC 9110 -token-taulukko ja chunked-purku perustuvat `hio_http1`-kirjastoon ja jakavat asiakkaan kanssa saman turvallisyssydämen.
- Tiukka suoja pyyntöjen salakuljetusta vastaan: hylätään yhtä aikaa olevat `Content-Length` ja `Transfer-Encoding`, päällekkäiset pituudet, obs-fold ja ohjausmerkit, sekä rajoitetaan pyyntöotsikoiden kokoa ja kenttien määrää.
- Tukee tyhjää pyyntörunkoa sekä `Content-Length`- ja `Transfer-Encoding: chunked` -pyyntörunkoja, jotka purkautuvat yhtenäisesti `LocalBuf`-muotoon.
- `H1Conn` voi lukea pyyntöruodon kokonaan `LocalBuf`-puskuriin tai tuottaa sen lohko kerrallaan; `Router`-polku kerää koko pyyntöruodon ennen jakelua, joten käsittelyfunktiot saavat aina kokonaisen sisällön.
- Vastaukset tukevat sekä kertakäyttöistä puskurointia että lohkoittaista suoratoistoa, ja suoratoistolähetyksen käsittelijä on `ChunkTx`.
- `StreamBody::deferred` ja `ChunkTx::write_head` tukevat vastausotsikoiden viivästettyä lähettämistä; synkroninen `ChunkTx::release_head` on tarkoitettu `Drop`-suojille, ja molempien avulla ylemmällä tasolla voidaan toteuttaa otsikkobarjääri.
- Jos yhteyskirjoitus epäonnistuu, kanava suljetaan välittömästi, `ChunkTx`-lähetys ilmoittaa virheen ja sovelluksen korutiini voidaan keskeyttää heti.
- Geneerinen `Router` tukee `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` ja `layer`.
- Valinnainen `tls`-ominaisuus, joka toteuttaa palvelimen käsittelyprosessin `hio_tls`-kirjaston avulla.
- Valinnainen `h2`-ominaisuus tarjoaa HTTP/2-palvelimen: HPACK, moniplexoidut virrat, virransäätely, `PRIORITY`-analyysi, `PING`, `RST_STREAM` ja `GOAWAY`.
- Valinnainen `h3`-ominaisuus tarjoaa HTTP/3-palvelimen `hio_quic`-kirjaston avulla: RFC 9114 -kehykset, RFC 9204 QPACK, TCP- ja UDP-kaksiprotokollakuuntelu samalla portilla sekä `Alt-Svc`-löydettävyys. Ominaisuuden poistaminen käytöstä estää kaiken HTTP/3- ja QUIC-koodin kääntämisen.
- TLS-yhteydet jaetaan ALPN:n perusteella; salaamattomissa yhteyksissä ensin etsitään h2c-yhteyden alkuviesti, ja HTTP/1.1-pyyntö voidaan luovuttaa HTTP/1.1-analysaattorille ilman alkuviestin odottamista.
- HTTP/2:n suoratoistovastaukset käyttävät edelleen `ChunkTx`-käsittelijää ja viivästettyä otsikkobarjääriä virransäädelyn takapaineella; kun vastaanottaja nollaa virran, sovelluspuoli keskeytetään välittömästi.
- `hio_signal::ShutdownFlag` ja `watch_ctrl_c` tarjoavat Ctrl+C/SIGTERM-lukituksen, jolla sammutus tapahtuu siististi odottaen käynnissä olevien yhteyksien päättymistä tyhjennysikkunan kuluessa.

## Käyttö

Seuraava esimerkki vastaa tiedostoa `examples/hello.rs`.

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

Tämä crate tarjoaa vain eksplisiittisesti vastaanotolla ohjattavat `Server::on` ja `Server::with_listener`. Implisiittiset nykyisen suoritusympäristön `bind` ja `with_ctrl_c` tarjoaa fasadi [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), jotta protokollapaketti ei joutuisi riippumaan käänteisesti fasadista.

## Rajapinnat

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; `serve_h3`:n QUIC-päätepisteen ja QPACK-taulukon parametrit, yhteyksien enimmäismäärä ja aikakatkaistavat arvot haetaan yhdenmukaisesti `SrvCfg`:stä.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` ja `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; ennen viivästetyn otsikon lähettämistä voidaan edelleen kutsua `header`, `set_cookie` ja `set_status`.
- `Layer` ja `Service`: välityspalvelun rajapinta, joka kietoo sisemmän palvelun arvona.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: pyyntöotsikoiden ja pyyntöruumiiden enimmäiskoot, pidennetyn yhteyden tuki, yhden lukukerran aikakatkaisu, otsikoiden kokonaisbudjetti, tyhjennysikkuna ja `with_max_stream_limit`; `with_head_timeout` määrittää `head_timeout`-otsikoiden kokonaisbudjetin, joka rajoittaa erikseen TLS-kättelyn, selkokielisen HTTP/2-tutkimuksen, kättelyn jälkeisen prefacen sekä ensimmäisestä otsikkobajtilta kokonaiseen pyyntöotsikkoon; myös HTTP/3:n yhden pyyntöotsikon käsittely noudattaa samaa budjettia. Jo muodostetun yhteyden keep-alive-idle-odotusta rajoittaa edelleen vain `read_timeout`.
## Tiedostorakenne

- `src/server.rs`: `Server`-sidos, kuuntelu, siistiytyvä sammutus ja protokollien välitys.
- `src/router.rs`, `src/layer.rs`: geneerinen reititys, metodien sovitus ja välityspalvelukerrokset.
- `src/ctx.rs`, `src/body.rs` ja `src/http.rs`: yhteiset tyypit kuten pyyntökonteksti, pyyntöruumis ja HTTP-versio.
- `src/response.rs` ja `src/write.rs`: puskuroitu vastaus, `StreamBody`, `ChunkTx` ja kirjoituspään este.
- `src/h1/`: HTTP/1.1-yhteydet ja päätyynäkymät; ruutujen kielioppi, kenttien jakaminen ja chunket-dekoodaus perustuvat kirjastoon `hio_http1`, ja `scan.rs` sisältää vain palvelinpuolen erikoistukset.
- `src/h2/`: HTTP/2-yhteydet ja virtataulukot; `conn/` on jaettu jakeluun, ruutuihin, elinkaareen, pumppaukseen ja tiloihin.
- `src/h3/`: HTTP/3-päätyynäkymät ja kirjoituskorotiinit.

## TLS

Kun ominaisuus `tls` otetaan käyttöön, `hio_tls::TlsAcceptor` välitetään kohteelle `Server::with_tls`. Ilman ominaisuutta TLS-riippuvuutta ei oteta käyttöön.

## HTTP/2

Ominaisuus `h2` otetaan käyttöön. Oletuskoonti sisältää edelleen vain HTTP/1.1:n, eikä ominaisuuden puuttuessa lisätä mitään riippuvuuksia.

TLS-yhteydet jaetaan ALPN:n perusteella: neuvottelu `h2`:sta johtaa HTTP/2-yhteyteen, neuvottelu `http/1.1`:stä tai neuvottelun puuttuminen johtaa HTTP/1.1-yhteyteen, ja muut protokollat suljetaan välittömästi. Palvelin ilmoittaa tuetut protokollat sisäisellä vakioarvolla:

```rust
// rustlsin palvelinmäärityksessä luetellaan tämän palvelimen tukemat ALPN-protokollat.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Selkokielinen yhteys havaitsee HTTP/2-yhteyden alkuosan vertaamalla tavu kerrallaan ja pysähtyy ensimmäiseen epäsopivaan tavuun. Lyhyitä HTTP/1.1-pyyntöjä ei siis tarvitse odottaa seuraavien tavujen saapumista, vaan ne välitetään suoraan HTTP/1.1-tulkille; havainnoinnin aikana luetut tavut toistetaan tulkille sellaisinaan.

Kun käsittelytoiminto havaitsee HTTP/2-pyynnöstä arvon `Version::Http2`, se käyttää edelleen samoja `Ctx`, `Router`, `Response`, `StreamBody` ja `ChunkTx` -komponentteja. Puskuroitu vastaus koodataan yhdeksi `HEADERS`-ruuduksi sekä virtanhallinnan rajoittamaksi `DATA`-ruuduksi. Suoratoistovastaus noudattaa viivästetyn päätteen estettä ennen päätteiden lähettämistä, minkä jälkeen kukin datalohko jaetaan vastaanottajan ruutukoon sekä yhteyden ja virtan kahden tason lähetysikkunoiden perusteella. Kun vastaanottaja lähettää `RST_STREAM`, kyseinen virta keskeytetään välittömästi ja liiketoimintapuolen seuraava `ChunkTx::send` palauttaa `StreamClosed`. `SrvCfg::with_max_stream_limit` määrittää ulospäin ilmoitetun samanaikaisten virtojen enimmäismäärän.

Sammutettaessa yhteys lähettää `GOAWAY`-viestin, joka sisältää ensimmäisen hylätyn virtanumeron, kieltäytyy uusista vioista ja odottaa hyväksyttyjen virtojen päättymistä. Yhteys suljetaan, kun virtataulukko on tyhjentynyt tai lähetysikkunan aikaraja on umpeutunut.

## HTTP/3

Kun ominaisuus `h3` otetaan käyttöön, järjestelmä tukee QUIC-siirtoa ja HTTP/3-protokollakasausta. Ilman ominaisuutta koonti ei sisällä HTTP/3- tai QUIC-koodia.

`Server::serve_h3` sitoo UDP-socketin samaan osoitteeseen kuin TCP-kuuntelija ja ohjaa samanaikaisesti molempia siirtotapoja. HTTP/1.1- ja HTTP/2-yhteydet kulkevat TCP:llä, QUIC-yhteydet UDP:llä ja ne muuntuvat HTTP/3-pyyntövirroiksi. Molemmat siirtotavat jakavat saman `Router`in, saman sammutuskatkaisimen sekä samat `Ctx`, `Response`, `StreamBody` ja `ChunkTx` -komponentit: kun käsittelytoiminto havaitsee arvon `Version::Http3`, muu toiminta on täysin samanlaista kuin HTTP/1.1:ssä ja HTTP/2:ssa. Viivästetyt vastauspäätteet ja suoratoistettavat vastausruumiit käyttävät edelleen samoja kirjoituspään estettä ja peruutuksen merkityksiä.

Kun jokin silmukoista päättyy, `serve_h3` pysäyttää muut siirtotavat ja palauttaa päättymisen aiheuttaneen virheen. Normaali sammutus ja QUIC:n tyhjennys palauttavat `Ok`.

QUIC:n TLS-määrityksessä on lueteltava `hio_h3::ALPN_H3`. Kun asiakas on saanut päätepisteen osoitteen `Alt-Svc`-kentästä, se muodostaa UDP-yhteyden samaan porttiin.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` ja `Response::with_alt_svc` lisäävät HTTP/1.1-, HTTP/2- ja HTTP/3-vastauksiin kentän `Alt-Svc: h3=":PORT"; ma=86400`. Jos vastauksessa on jo `alt-svc`-kenttä, sen alkuperäinen arvo säilytetään; jos portti on 0, kenttä jätetään huomiotta. Jos QUIC päätetään välityspalvelimella, anna välityspalvelimen oma portti.

Kun asiakas lähettää `STOP_SENDING`-viestin vastausvirralle, HTTP/3-kirjoituskorotiini herää välittömästi. Kirjoituskorotiini hylkää vastausruumiin vastaanottopään, ja liiketoimintapuolen seuraava `ChunkTx::send` palauttaa heti `StreamClosed`:n, jolloin suoratoistettavan RPC-pyynton generaattorin ei tarvitse odottaa pyyntöä, joka ei koskaan pääty.

Kuumakäynnistyksen aikana QUIC-piste sisällyttää palvelimen antamaan DCID:hen sukupolven ja ydinnumeron. eBPF-ohjelma `SK_REUSEPORT` ohjaa vanhan sukupolven lyhytpäiset paketit takaisin niihin soketteihin, joilla niiden avaimet ovat, ja uudet Initial-paketit seuraavat nykyistä sukupolvea. Kun sammutuskatkaisin aktivoituu, vanha piste lähettää `GOAWAY`-viestin ensimmäisellä hylätyllä virtanumerolla, kieltäytyy uusista pyynnöistä ja jatkaa kaikkien hyväksyttyjen virtojen palvelemista. Kun piste on tyhjentynyt, se poistuu.
