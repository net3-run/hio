[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hion lankapituinen HTTP-asiakasohjelma.

Se yhdistää URL:n, yhteyspoolin, HTTP/1.1-paketin, HTTP/2-multiplexauksen, HPACK:n, DNS:n, TLS:n ja JSON:n samaan kerrokseen, mutta jokainen komponentti on itsenäinen: jokainen yhteys kuuluu vain yhtä prosessoriydintä, tila hallitaan `Rc`:llä, `RefCell`:llä ja `Cell`:llä, ja kuumalla polulla ei ole lukkoja eikä atomioperaatioita.

Ylemmällä tasolla voi kirjoittaa `get`:n, `post`:n ja `.await`:n tavallisten asiakasohjelmien tavoin, alempi taso käyttää silti yksiydinstä yhteyspoolia ja multiplexoituja yhteyksiä; välialohkeet koostetaan Rust 2024:n `AsyncFn`:lla, koko ketju on monoteettinen käännösajankohtana eikä synny `Box<dyn ...>`-olioita.

## Keskeiset ominaisuudet

- Yksiydin, lukkotonta: yhteyspooli, virtauksettaulukko ja virtausikkunat mallinnetaan lankonomistajalle, niitä ei jaeta ydinten välillä.
- Yhteysten uudelleenkäyttö: HTTP/1.1-idle-yhteydet palautetaan pooliin sivustokohtaisesti, kun `keep-alive`-vastaus on tyhjennetty, ne palautetaan pooliin automaattisesti; HTTP/2-yhteydet pysyvät sivustokohtaisesti aktiivisina ja niitä uudelleenkäytetään.
- Protokollian automaattinen neuvottelu: TLS tarjoaa `AlpnPolicy`:n mukana `h2`:n ja `http/1.1`:n, kätisen jälkeen valitaan multiplexointi tai pakettiyhteys `alpn_protocol`:n perusteella; avoimessa muodossa voidaan käyttää HTTP/2-ennaltatietoa suoraan.
- Zero-copy-lähetys: `.body_file(file, offset, len)` käyttää `send_file`:a avoimissa tai kernelin offload-yhteyksissä; käyttäjätason TLS:ssä siirrytään automaattisesti suojattuun lukuun ja kirjoitukseen, eikä kirjaintasoa kiertä koskaan.
- Zero-copy-vastaus: HTTP/2:n `chunk_managed` palauttaa poolatut kehyksien palat suoraan; HTTP/1.1:ssä kopioidaan yhden osuuden yhteyden lukuikkunasta ja ikkuna palautetaan välittömästi.
- Monoteettiset välialohkeet: `AsyncFn`, `Next`, `pipe` ja `Middleware` muodostavat laatimattoman putken; uudelleenyritykset, aikakatkaisut ja autentikaatiotunnisteet inline'ataan käännösajankohtana.
- Kärsimätön pakettisuojaus: ristirihtavat `Content-Length`-kentät, `Transfer-Encoding`:n ja `Content-Length`:n yhtäaikainen käyttö sekä obs-fold -tyyppiset pyynnin sisällyttämisen riskit hylätään.
- Valinnainen JSON: `sonic-rs` tuodaan vain, kun `json`-ominaisuus on käytössä; oletusrakenteessa ei ole JSON-riippuvuuksia.

## Pika-alku

Seuraava esimerkki vastaa tiedostoa `examples/req_basic.rs`: käynnistetään pysyvän yhteyden palvelin deterministisellä simulaatiotaustalla ja esitellään vuorotellen uudelleenyritys-välialohke, autentikaatiotunnisteen välialohke, lankapituinen `get`/`post` ja `into_buf`.

```rust
//! HTTP/1.1-demonstraatio, joka ajetaan deterministisellä simulaatiotaustalla.
//!
//! Ohjelma käynnistää ensin prosessin sisällä pysyvän yhteyden palvelimen ja katkaisee tarkoituksella ensimmäisen vastauksen, jotta uudelleenyritys-välialohkeelle on tehtävää,
//! lähettää sitten pyynnöt tyypitetyn asiakasohjelman ja lankapituisen apufunktion kautta.
//! Todellisia soketteja ei kosketa, joten demo suoritetaan loppuun millä tahansa alustalla välittömästi.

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

/// Palvelimen yhden lukuoperaation enimmäissyömäärä tavua.
const READ_CHUNK: usize = 4096;

/// Palvelimen vastausruumis, kun yhteys on kunnossa.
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

    // Ensimmäinen pyyntö kohdataan katkaistun vastauksen; uudelleenyritys-välialohke avaa uuden yhteyksen ja onnistuu.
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

    // Tunnisteen välialohke lisää tavalliseen pyyntöön yhden kentän.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Apopolku käyttää lankapituisia oletusasiakasohjelmia.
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

    // Välialohkeen rakennusfunktio on tavallinen arvo; tämä rivi osoittaa, että tunnisteen avustavaa arvoa voidaan rakentaa ilman asiakasohjelman pitämistä.
    let _mid = header_mid("x-example", "value");
  });
}

/// Jatkaa lukemaan lisää tavua `buf`:iin ja palauttaa `false` syötteen päättyessä.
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

/// Luketaan yksi pyynnön tunniste ja palautetaan sen pituus.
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

/// Palvelee pysyvän yhteyden pyynnöt; ensimmäinen vastaus katkaistaan tarkoituksella.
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

## Ominaisuusliput

Oletuksena valinnaisia riippuvuuksia ei oteta käyttöön.

- `json`: ottaa käyttöön `sonic-rs`:n koodauksen ja dekoodauksen, lisää `.json_body()`, `Response::json()` ja `DefaultResponse::json()`.
- `tls`: ottaa käyttöön `hio_tls`:n ja `rustls`:n, lisää HTTPS:n, ALPN-neuvottelun ja `ClientBuilder::with_tls_cfg`:n.
- `ktls`: siirtää `tls`:n päällä TLS:n kirjaintason Linux-kernelille, yhteys ei enää vie käyttäjätason TLS-tilaa kätisen jälkeen; jos kerneli ei ole lataamassa `tls`-moduulia, siirrytään automaattisesti käyttäjätasoon.

Avataan tarvittaessa riippuvuuksista `Cargo.toml`:ssä, esimerkiksi JSON ja TLS yhdessä: `features = ["json", "tls"]`.

## Asiakasohjelma

`ClientBuilder::new(driver)` vastaanottaa kuljettimen ja tuottaa kloonoitavan `Client`:in. Klonauksessa lisätään vain yksi viitetoiminta, ja kaikki kädenteet jakavat yhteyspoolin, jäsennysmoduulin ja TLS-asetukset.

Yleisimmät asetukset:

- `with_timeout(Duration)`: koko pyynnön oletusaikaraja, `.timeout()` voi ohittaa pyyntökohtaisesti.
- `with_pool_cfg(PoolCfg)`: sivustokohtaiset ja globaalit idle-yhteyksien ylärajat sekä idle-elinkaikki.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` tai `H2PriorKnowledge`.
- `with_default_header(name, value)`: lisätään pyyntöön, jos kenttä puuttuu.
- `with_max_redirect(u32)`: oletusarvo 5; asettaessa 0 ei seuraa uudelleenohjausta.
- `with_resolver(Resolver)`: korvaa oletus-DNS-jäsennysmoduulin.
- `with_clock(Rc<dyn Clock>)`: korvaa idle-aikaleimoihin käytettävän kellon; deterministisissä testeissä välitetään simuloitu kuljettaja.
- `with_tls_cfg(ClientConfig)`: käyttää kutsujan rakentamaa rustls-asetusta; rakennettaessa ohittaa silti `alpn_protocols`-kentän ja ottaa käyttöön virtausavaimen otannon.
- `with_root_cert(der)`: lisää oletusasetukseen yhden DER-luottamusankkurin.

Oletus-TLS-asetuksen juurivakausjoukko on tyhjä; HTTPS:ssä on annettava luottamusankkuri tai täysi asetukset eksplisiittisesti, muuten käsi vaihto epäonnistuu, koska palvelimen sertifikaattia ei voi todentaa.

```rust
// system_root_li() lukee alustan sertifiikaattovaraston ja palauttaa CertificateDer-listan.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Voidaan kutsua myös vain .with_root_cert(der) lisätään yksittäinen luottamusankkuri.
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

`Client` tarjoaa `get`:n, `post`:n, `put`:n, `delete`:n, `head`:n ja `request(method, url)`:n. `RequestBuilder`:n metodit ovat ketjutettavia:

- `header(name, value)`: lisää kentän, nimi muunnetaan alakkain.
- `body_buf(impl IoBuf)`: kopioi näkyvän esiosan muistiruomuksi.
- `body_local(LocalBuf)`: siirtää muistiruomun suoraan ilman kopiointia.
- `body_file(file, offset, len)`: käyttää tiedoston väljää pyynnön ruomuna.
- `timeout(Duration)`: ohittaa tämän pyynnön aikarajan.
- `json_body(&T)`: sarjaa JSON-ruomuksi ja asettaa sisällöntyypin.
- `send()`: lähettää oletusputken kautta.
- `send_with(mid)`: kietoo lisävälialohkekerroksen `Client::execute`:n ulkopuolelle.
- `into_request()`: jäsennää vain URL:n ja palauttaa `Request`:n, mikä helpottaa mukautettujen palveluiden koostamista.

`Response` paljastaa:

- `status()`: `StatusCode`, jossa on `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` ja `is_informational()`.
- `header(name)`: etsii nimen perusteella ensimmäisen kentän, kirjainkoko ei ole merkityksellinen.
- `header_li()`: palauttaa kaikki kenttänäytöt linjarajauksen mukaisessa järjestyksessä.
- `chunk_managed()`: palauttaa seuraavan `LocalBuf`-palan ja lopussa `None`:n.
- `into_buf()`: kerää jäljelle jääneen vastausruomisen yhteen `LocalBuf`:iin.
- `json::<T>()`: dekoodaa jäljelle jääneen vastausruomisen JSON:ksi.

Pyyntöruomuun ja tilakoodeihin liittyvät tyypit ovat `Body`, `Method`, `StatusCode` ja `HeaderPair`; `Method::custom` validoi mukautetun menetelmän RFC 9110:n token-syntaxin mukaisesti.

## Välialohkeet

Välialohkeet perustuvat `AsyncFn`:ään: palvelu on mielivaltaista `AsyncFn(Request) -> Result<Response>`, välialohke on `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` yhdistää kumpikin, `Middleware` kietoo yhdistyksen jatkuvasti ja koko ketjussa ei ole dynaamista dispatchia.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Välialohkeet, jotka tarvitsevat asetusten säilyttämisen, toteutetaan `Mid`:llä: sen `run`-metodi käyttää sisäistä palvelua genertyyppiparametrina, jolloin apufunktiot eivät tarvitse mainita tiettyä palvelutyyppiä ja pysyvät täysin monoteettisina.

- `retry_mid(RetryCfg)`: uudelleenyritys vain idempotenttien menetelmien osalta; oletus on kaksi uudelleenyritystä. `RetryCfg` tukee `with_max_retry`:`tä, `with_delay`:`tä, `with_backoff`:`tä ja `with_retry_if`:`tä, sisäänrakennetut kriteerit kattavat `UnexpectedEof`:n, yhteyden resetoinnin, putkeen katkeamisen ja aikakatkaisun. Pyyntöjä, joiden vastausruomua ei voi uudelleen lähettää (kuten avattu tiedosto), ei uudelleen yritetä.
- `timeout_mid(Duration)`: yhden yrityksen aikaraja, aikakatkaisu palauttaa `ReqError::Timeout`.
- `header_mid(name, value)`: lisätään kenttä, jos se puuttuu.
- `bearer_auth_mid(token)`: lisätään `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` liittää alkuperäisen `AsyncFn`-välialohkeen, `Middleware::with_mid` liittää `Mid`:n rakennusfunktion, ja niitä voi yhdistää vuorotellen ketjumaisesti.

## Lankapituinen oletusasiakasohjelma

`install_default_client(client)` asettaa tietyn asiakasohjelman nykyiselle lankaan, `clear_default_client()` poistaa sen. Sen jälkeen vapaata funktioita voi kutsua suoraan ilman, että asiakasohjelmaa pitää pidellä eksplisiittisesti:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Vapaat funktiot sisältävät `get`:n, `post`:n, `put`:n, `delete`:n, `head`:n ja `request(method, url)`:n, jotka palauttavat `DefaultRequestBuilder`:n ja lähettämisen jälkeen `DefaultResponse`:n. Oletuspaikka säilötään `thread_local! { LazyCell<RefCell<Option<...>>> }`:llä, eikä varausta tehdä, kun ei käytössä.

Tämä apopolku vaatii tietyn kuljettajan tyypin poiston, joten jokaisessa kutsussa laatitaan paikallinen future; tyypitetty `Client` ja koko välialohkeputki pysyvät laatimattomina. Jos asiakasohjelmaa ei ole asennettu, lähettäminen palauttaa `ReqError::NoDefaultClient`.

## Yhteysten uudelleenkäyttö ja protokollian neuvottelu

HTTP/1.1-yhteydet sijoitetaan sivustokohtaisesti `ConnPool`:iin. Kun vastausruomu on täysin tyhjennetty ja `keep-alive` on voimassa, vuokra palautetaan pooliin `mark_reusable`:lla; liian varhainen hylkääminen, protokolliavirhe tai aikakatkaisu sulkee yhteyden suoraan. Ajurilla 1 Hz:n palautuskiputus siivoo vanhentuneet idle-yhteydet, ja `Client::idle_conn_cnt()` sekä `idle_site_cnt()` antavat seurata poolin tilaa.

HTTP/2-yhteydet säilötään sivustokohtaisesti yksiydinmappaukseen, ja saman yhteyden useat pyynnöt pitävät kukin oman `H2Stream`:in. Kun yhteys vastaanottaa `GOAWAY`-viestin, siirto epäonnistuu tai yhteys suljetaan, seuraava haku poistaa sen ja luo uuden tarvittaessa; mappauksessa on sivustoraja, ja sen ylittymisessä poistetaan ensin käyttämättömät yhteydet.

Protokollian valinnassa:

- Avoin muoto + `H2PriorKnowledge`: jaetaan `TcpStream` suoraan ja lähetetään HTTP/2-ennaltatieto.
- Avoin muoto + muu strategia: käytetään HTTP/1.1:ttä.
- TLS: kätisen jälkeen luetaan ALPN; neuvottelu tuottaa `h2`:n jaetaan TLS-virtaus HTTP/2:ksi, muuten käytetään HTTP/1.1:ttä.

Jos URL:n isäntä on IPv4- tai IPv6-literali, yhteys luodaan suoraan ilman DNS-hakua; muut isännät käsitellään RFC 8305:n Happy Eyeballs v2:n mukaisesti: rinnakkainen AAAA- ja A-haku, perheiden välinen vaihteleva järjestys, jokainen 250 ms:n välinen seuraava yhteysyritys, ensimmäinen onnistuja voittaa ja peruuttaa loput. Minkään perheen hakukatkaisu tai tyhjys ei viivytä toista.

Uudelleenohjauksissa on oletuksena enintään 5 hyppyä, tuetaan koodit 301, 302, 303, 307, 308. 303 sekä 301/302:n ei-idempotentit pyynnöt muunnetaan `GET`:iksi ja pyyntöruomu hylätään, samoin kentät, jotka kuvaavat ruomua; 307/308 säilyttävät menetelmän ja uudelleen lähetettävän pyyntöruomun, ja jos ruomua ei voi uudelleen lähettää, vastaus palautetaan sellaisenaan. Relatiivinen `Location` yhdistetään RFC 3986:n mukaan, `#fragment`-kaltaiset fragmenttiksiin viittaukset säilyttävät nykyisen polun ja kyselymerkin, ja lähdettä ylittävät siirrot poistavat `authorization`, `cookie`, `proxy-authorization` ja vanhan `host`-kentän. Kun hyppyjen määrä on käytetty, palautetaan `ReqError::TooManyRedirect`; asettaessa `with_max_redirect` 0:llä ei seuraa uudelleenohjausta ja palautetaan suoraan `3xx`-vastaus.

## Moduulirakenne

- `src/client.rs`: asiakasohjelma, rakennettu, pyyntö ja vastaus, oletusasiakasohjelma ja protokollian jakaminen.
- `src/mid.rs`: `AsyncFn`-välialohkeet, `Next`, `pipe`, `Middleware` sekä uudelleenyritys, aikakatkaisu ja tunnisteiden lisäys.
- `src/auth.rs`: URL-jäsennys ja 24 tavun inline-authority.
- `src/pool.rs`: sivustokohtainen ja kokonaismäärän hallitsema idle-yhteyspooli ja palautuskiputus.
- `src/h1.rs`: HTTP/1.1-pakettien skannaus, tunnisteiden jäsennys, paloitellun datan dekoodaus ja pyynnön koodaus.
- `src/hpack.rs`: RFC 7541:n staattinen taulukko, koodatun Huffmän koodaus ja dekoodaus sekä 4 KB:n dynaaminen taulukko.
- `src/h2.rs`: RFC 9113:n kehyksen koodaus ja dekoodaus, kaksisuuntainen virtauskontrolli, virtausnäkymän tilakone ja yhteyksen käyntö.
- `src/error.rs`: yhtenäinen `ReqError`, riippuvuuskirjastojen virheet lähetetään läpinäkyvästi.
- `tests/client.rs`: HTTP/1.1, HTTP/2, tiedoston siirto, uudelleenohjaus, JSON, välialohkeet, oletusasiakasohjelma ja TLS - päästä päähän -testit.
- `tests/h2.rs`: HPACK-koodaus/dekoodaus, kehyksen tilakone, virtauskontrolli, peruutus ja herättäminen - regressiokokeet.
- `tests/miri_mem.rs`: peruutus, puoli kehyksen uudelleenyritys, sadan virtauksen peruutus, palautus nollaan ja tuhden yhteyksen tiheyden tarkistus.

## Testaus

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs`:n simulaatio-osa ajetaan Mirin Tree Borrows - ja tiukan lähteiden tarkistuksen alla; todellinen silmukointiosa luo 1 000 pysyvää yhteyttä Linuxissa ja macOS:ssa, tulostaa `ktls_cnt`:n, `user_tls_size`:n, `rss_delta_kb`:n ja `kb_per_conn`:n ja varmistaa, että kuvauksen lukumäärä palaa lähtökohtaan. Kun Linuxilla `ktls` on käytössä ja kerneli on lataamassa `tls`-moduulia, `ktls_cnt`:n tulisi olla 1000 ja `user_tls_size`:n 0; muuten siirrytään käyttäjätason TLS:iin, jossa yhteen yhteyteen kohdutta on alle 2 KB.
