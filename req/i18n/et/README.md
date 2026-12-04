[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio traadilokaalne HTTP klient.

See paneb URL-i ja ühenduste pooli, HTTP/1.1 teavitud, HTTP/2 multiplexingu, HPACKi, DNSi, TLSi ja JSON-i samale kihile, kuid iga komponent on omavahel sõltumatu: iga ühendus kuulub ainult ühele tuumale, olekut haldavad `Rc`, `RefCell` ja `Cell`, kuumal teel pole lukke ega atoomseid toiminguid.

Ülemine kiht saab kirjutada `get`, `post` ja `.await` nagu tavapärases kliendis, alumine kiht kasutab siiski üdtuumalist ühenduste pooli ja multiplexing-ühendusid; middleware koostatakse Rust 2024 `AsyncFn` abil, kogu ketas on kompileerimisperioodil monomorfiseeritud, ei teki `Box<dyn ...>`.

## Põhiomadused

- Üdtuumaline, lukuvaba: ühenduste pool, voogutabelid ja voogukontrolli aknad on modelleeritud traadi omanduse järgi, ei jagata tuumade vahel.
- Ühenduste taaskasutus: HTTP/1.1 vabaühendused taastatakse saidi kaupa, pärast `keep-alive` vastuse tühjendamist naasevad automaatselt pooli; HTTP/2 ühendused püsivad saidi kaupa ja taaskasutatakse.
- Protokolli automaatne kokkulepe: TLS pakub `AlpnPolicy` järgi `h2` ja `http/1.1`, käepigistusjärgsel valitakse `alpn_protocol` alusel multiplexing või teavitusühendus; tavalises tekstis saab otse kasutada HTTP/2 eaktundmist.
- Nulli kopeerimisega üleslaadimine: `.body_file(file, offset, len)` kasutab tavalises tekstis või tuuma offloadi ühenduses `send_file`-i; kasutaja taseme TLS-il taganeb automaatselt krüpteeritud lugemisse ja kirjamisse, ei taha kunagi logide kaitse ümber.
- Nulli kopeerimisega vastuvõtt: HTTP/2 `chunk_managed` tagastab otse poolitud raamibloke; HTTP/1.1 kopeerib ühe koopia ühenduse lugemisaknast ja seejärel tagastab akna.
- Monomorfiseeritud middleware: `AsyncFn`, `Next`, `pipe` ja `Middleware` moodustavad nulli pakendamise toru, kordamine, aja lõpp ja autentimispead on kõik kompileerimisperioodil sisseviidud.
- Situ teavituskaitse: konflikti `Content-Length`, `Transfer-Encoding` ja `Content-Length` koos esinemine, obs-fold ja muud paljunduse riskid keeldetakse.
- Valikuline JSON: `sonic-rs` viitatakse ainult siis, kui `json` omadus on lubatud, vaikimisi ehituses ei ole JSON sõltuvust.

## Kiire algus

Allpool toodud näide vastab `examples/req_basic.rs`-ile, käivitab kindlusega simuleeritud tagaosa peal keep-alive serveri ja näitab järjest kordamismiddleware, autentimispea middleware, traadilokaalset `get`/`post` ja `into_buf`-i.

```rust
//! HTTP/1.1 demontreerimine deterministlikul simuleeritud taandosal.
//!
//! Kava käivitab esmalt protsessis keep-alive serveri, lõigab esimese vastuse tahtlikult katki, et kordamismiddleware'il oleks tööd,
//! seejärel saadab taotlused eraldi tipustatud kliendi ja traadilokaalsete mugavusfunktsioonide kaudu.
//! Kogu protsessi jooksul ei puuduta see reaalset sokleid, seetõttu saab iga platvormil kohe täita.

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

/// Demonstreerib serveri ühekordse lugemise maksimaalset baitside arvu.
const READ_CHUNK: usize = 4096;

/// Serveri vastuse keha pärast normaalse ühenduse loomist.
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

    // Esimene taotlus kohtub katki lõigatud vastusega, kordamismiddleware avab uue ühenduse ja edastab edukalt.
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

    // Pead middleware sisestab tavalisse taotlusse ühe väli.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Mugavuse teekond kasutab traadilokaalset vaikimisi klienti.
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

    /// Middleware konstruktor on lihtne väärtus; see rida demonstreerib ainult, et peade abiväärtust saab konstrueerida kliendita.
    let _mid = header_mid("x-example", "value");
  });
}

/// Jätkab rohkemate baitside lugemist kirjutades `buf`-i, sisseseande lõpus tagastab `false`.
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

/// Loeb ühe taotluspea ja tagastab selle pikkuse.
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

/// Teenindab keep-alive taotluse; esimene vastus on tahtlikult katki lõigatud.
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

## Omaduse lülitid

Vaikimisi ei lubata ühtegi valikulist sõltuvust.

- `json`: lubab `sonic-rs` kodeerimise ja dekodeerimise, lisab `.json_body()`, `Response::json()` ja `DefaultResponse::json()`.
- `tls`: lubab `hio_tls` ja `rustls`, lisab HTTPSi, ALPN kokkuleppe ja `ClientBuilder::with_tls_cfg`.
- `ktls`: `tls`-i kohal annab TLS logikihi üle Linux tuumale, käepigistusjärgne ühendus ei hõiva enam kasutaja taseme TLS olekut; kui tuumas ei ole `tls` moodulit laaditud, taganeb automaatselt kasutaja tasemele.

Lubage vajadusel `Cargo.toml` sõltuvustes, näiteks lubage JSON ja TLS korraga: `features = ["json", "tls"]`.

## Klient

`ClientBuilder::new(driver)` võtab vastu ühe draiveri, pärast ehitamist saadakse kloonatav `Client`. Kloonimine suurendab viidete arvu ainult kord, kõik käepidemed jagavad ühenduste pooli, parserit ja TLS konfiguratsiooni.

Sagedasti kasutatud seadistused:

- `with_timeout(Duration)`: kogu taotluse vaikimisi tähtaeg, `.timeout()` võib seda iga taotluse kaupa kaotada.
- `with_pool_cfg(PoolCfg)`: iga saidi ja globaalne vabaühenduste ülemine piir, vabaühenduste eluiga.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` või `H2PriorKnowledge`.
- `with_default_header(name, value)`: sisestatakse, kui taotlusel puudub see väli.
- `with_max_redirect(u32)`: vaikimisi 5; väärtusega 0 ei jälgenda ümbersuunamisi.
- `with_resolver(Resolver)`: asendab vaikimisi DNS parseri.
- `with_clock(Rc<dyn Clock>)`: asendab vabaühenduste ajapaigistuseks kasutatava kellu, kindlustestides edastatakse simuleeritud draiver.
- `with_tls_cfg(ClientConfig)`: kasutab kutsuja ehitatud rustls konfiguratsiooni; ehitamisel kaotab ikkagi `alpn_protocols` ja aktiveerib vooguvõtmete ekstraherimise.
- `with_root_cert(der)`: lisab vaikimisi konfiguratsiooni ühe DER usaldusankru.

Vaikimisi TLS konfiguratsiooni juuresertifikaatide hulk on tühi, HTTPS peab explicitilt pakkuma usaldusankrut või täielikku konfiguratsiooni, muidu käepigistus ebaõnnestub, sest serveri sertifikaati ei saa valideerida.

```rust
// `system_root_li()` loeb platvormi sertifikaatide andmebaasi, tagastab CertificateDer nimekirja.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Võib ka ainult `.with_root_cert(der)` kutsuda ühe usaldusankru lisamiseks.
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

`Client` pakub `get`, `post`, `put`, `delete`, `head` ja `request(method, url)`. `RequestBuilder` meetodid on kõik ahelased:

- `header(name, value)`: lisab väli, nimi ühtlustatakse väiketähtedega.
- `body_buf(impl IoBuf)`: kopeerib nähtava eesliite mälukeske.
- `body_local(LocalBuf)`: edastab mälukeske otse, ilma kopeerimata.
- `body_file(file, offset, len)`: kasutab taotlusekehaks faili vahemikku.
- `timeout(Duration)`: kaotab praeguse taotluse tähtaja.
- `json_body(&T)`: serialiseerib JSON kehaks ja seab sisutüübi.
- `send()`: saadab vaikimisi toru kaudu.
- `send_with(mid)`: määritseb `Client::execute`-i ümber lisakihina middleware.
- `into_request()`: lahendab ainult URL-i ja tagastab `Request`-i, hõlbustamaks kohandatud teenuste koostamist.

`Response` avaldab:

- `status()`: `StatusCode`, koos `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` ja `is_informational()`.
- `header(name)`: otsib esimese väli nime järgi, suuruseli tundmatult.
- `header_li()`: tagastab kogu välide vaate joonejärjekorras.
- `chunk_managed()`: tagastab järgmise `LocalBuf` tüki, lõpus tagastab `None`.
- `into_buf()`: kogub järelejäänud vastuse keha ühte `LocalBuf`-i.
- `json::<T>()`: dekodeerib järelejäänud vastuse keha JSON-iks.

Taotlusekeha ja staatusekoodi tüübid on vastavalt `Body`, `Method`, `StatusCode` ja `HeaderPair`; `Method::custom` valideerib kohandatud meetodi RFC 9110 tokeni süntaksi järgi.

## Middleware

Middleware põhineb `AsyncFn`-il: teenus on suvaline `AsyncFn(Request) -> Result<Response>`, middleware on `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` koostab mõlemad, `Middleware` määritseb koostatud tulemuse edasi, kogu ketas ei sisalda dünaamilist dispitšerimist.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Middleware, mis peab hoidma konfiguratsiooni, realiseeritakse `Mid`-iga: selle `run` meetod võtab sise teenuse üldistatuna parmeetriks, seetõttu abifunktsioonid ei pea nimelema konkreetset teenuse tüüpi, jäädes ikkagi täielikult monomorfiseerituks.

- `retry_mid(RetryCfg)`: kordab ainult idempotentseid meetodeid; vaikimisi kordab kaks korda. `RetryCfg` toetab `with_max_retry`, `with_delay`, `with_backoff` ja `with_retry_if`, sisseehitatud otsustamine katkeb `UnexpectedEof`, ühenduse lähtestamine, toru katkemine ja aja lõpp. Taotlused, mille vastuse keha ei saa uuesti esitada (nt avatud faili), ei kordata.
- `timeout_mid(Duration)`: ühe katse tähtaeg, aja lõpus tagastab `ReqError::Timeout`.
- `header_mid(name, value)`: sisestatakse, kui see väli puudub.
- `bearer_auth_mid(token)`: sisestab `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` võtab vastu algupärase `AsyncFn` middleware, `Middleware::with_mid` võtab vastu `Mid` konstruktori, mõlemat saab vaheldumisi ahelalt koostada.

## Traadilokaalne vaikimisi klient

`install_default_client(client)` paigaldab konkreetse kliendi praegusse traadi, `clear_default_client()` puhastab. Seejärel saab vabu funktsioone otse kutsuda, ilma kliendi explicitilt hoidmata:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Vabad funktsioonid hõlmavad `get`, `post`, `put`, `delete`, `head` ja `request(method, url)`, tagastavad `DefaultRequestBuilder`-i, pärast saatmist saadakse `DefaultResponse`. Vaikimisi slot salvestatakse `thread_local! { LazyCell<RefCell<Option<...>>> }`-ina, kasutamata jäädes ei jagata.

See mugavuse teekond vajab konkreetse draiveri tüübi kustutamist, seetõttu pakitakse iga kutsel ühe lokaalse future; tipustatud `Client` ja kogu middleware toru jäävad nulli pakkimiseni. Kliendi paigutamata jätmisel tagastab saatmine `ReqError::NoDefaultClient`.

## Ühenduste taaskasutus ja protokolli kokkulepe

HTTP/1.1 ühendused paigutatakse saidi kaupa `ConnPool`-i. Kui vastuse keha on täielikult tühjendatud ja `keep-alive` kehtib, naaseb rendi `mark_reusable` abil pooli; varajane loobumine, protokolliviga või aja lõpp sulgeb ühenduse otse. Katsuja 1 Hz taastamishook puhastab aegunud vabaühendused, `Client::idle_conn_cnt()` ja `idle_site_cnt()` võimaldavad vaadata pooli olekut.

HTTP/2 ühendused säilitatakse saidi kaupa üdtuumalises kaardis, sama ühenduse mitu taotlust hoiab igaüks sõltumatut `H2Stream`-i. Kui ühendus saab `GOAWAY`-i, edastamine ebaõnnestub või ühendus sulgub, eemaldatakse see järgmisel otsel ja luuakse vajadusel uus; kaardil on saidi limiit, ületamisel taandatakse esmalt kasutuskõlbmatud ühendused.

Protokolli valikul:

- Tavaline tekst koos `H2PriorKnowledge`-ga: lahkutakse otse `TcpStream`-ist, saadetakse HTTP/2 eaktundmine.
- Tavaline tekst koos teiste strateegiatega: kasutatakse HTTP/1.1.
- TLS: pärast käepigistust loetakse ALPN; kui kokku lepitud on `h2`, lahkutakse TLS voogust sisenemaks HTTP/2-isse, muidu kasutatakse HTTP/1.1.

Kui URL-i host on IPv4 või IPv6 literaal, ühendatakse otse ilma DNS päringut algatamata; teised hostid käitlatakse RFC 8305 Happy Eyeballs v2 järgi: paralleelselt päritakse AAAA ja A, sorteeritakse perekonnalt vaheldumisi, iga 250 millisekundiga algatatakse järgmine ühendus, esmalt edukas võidab ja tühistatakse ülejäänud katsed. Ühe perekonna päringu ebaõnnestumine või tühjus ei pea teist perekonda tagasi.

Ümbersuunamiste vaikimisi maksimaalselt 5 hüpet, toetab 301, 302, 303, 307, 308. 303 ja 301/302 mitt-idempotentsed taotlused muundatakse `GET`-iks ja taotlusekeha heidetakse, samal ajal kustutatakse selle keha kirjeldav väli; 307/308 säilitab meetodi ja uuesti esitatava taotlusekeha, kui see ei saa uuesti esitada, tagastatakse vastus muutumatuna. Suhteline `Location` liidetakse RFC 3986 järgi, `#fragment` tüüpi ainult fragmendi viide säilitab praeguse teekoha ja päringujärje, ristallikasu hüppede puhul kustutatakse `authorization`, `cookie`, `proxy-authorization` ja vana `host` väli. Hüpete ammendumisel tagastatakse `ReqError::TooManyRedirect`; `with_max_redirect` väärtusega 0 ei jälgenda, tagastatakse otse `3xx` vastus.

## Mooduli struktuur

- `src/client.rs`: klient, ehitaja, taotlused ja vastused, vaikimisi klient ja protokollide dispitšerimine.
- `src/mid.rs`: `AsyncFn` middleware, `Next`, `pipe`, `Middleware` ning kordamine, aja lõpp, peade sisestamine.
- `src/auth.rs`: URL-i lahendamine ja 24 baitsi sisseviidud authority.
- `src/pool.rs`: saidi ja kogumahuga kontrollitud vabaühenduste pool ja taastamishookid.
- `src/h1.rs`: HTTP/1.1 teavitude skannimine, peade lahendamine, jagatud dekodeerimine ja taotluse kodeerimine.
- `src/hpack.rs`: RFC 7541 staatiline tabel, normaalne Huffman kodeerimine/dekoding ja 4 KB dünaamiline tabel.
- `src/h2.rs`: RFC 9113 raamide kodeerimine/dekoding, kahepoolne voogukontroll, voogu olekumasin ja ühenduse sisseläbi.
- `src/error.rs`: ühendatud `ReqError`, sõltuvuse vigade läbipaistev edasiandmine.
- `tests/client.rs`: HTTP/1.1, HTTP/2, failide üleslaadimine, ümbersuunamine, JSON, middleware, vaikimisi klient ja TLS otsast otsa juhtumid.
- `tests/h2.rs`: HPACK kodeerimine/dekoding, raami olekumasin, voogukontroll, tühistamine ja ärateske taaskordne juhtumid.
- `tests/miri_mem.rs`: tühistamine, pool-paki kordamine, sadade voogude tühistamine, taastamine nulli ja tuhande ühenduse tiheduse audit.

## Testid

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` simuleeritud osa töötab Miri Tree Borrows ja range allika kontrolli all; reaalne loopback osa loob Linuxil ja macOS-il tuhande keep-alive ühenduse, prindib `ktls_cnt`, `user_tls_size`, `rss_delta_kb` ja `kb_per_conn` ning kontrollib, et descriptoride arv naaseb algpunkti. Kui Linuxil on `ktls` lubatud ja tuumas on `tls` moodul laaditud, peaks `ktls_cnt` olema 1000 ja `user_tls_size` 0; muidu taganeb kasutaja taseme TLS-ile, iga ühendus hõivab alla 2 KB.
