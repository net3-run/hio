[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio gijai lokalus HTTP klientas.

Jis URL, jungčių telkinį, HTTP/1.1 pranešimus, HTTP/2 multipleksavimą, HPACK, DNS, TLS ir JSON išdėsto viename sluoksnyje, tačiau visi komponentai yra nepriklausomi vienas nuo kito: kiekviena jungtis priklauso tik vienam branduoliui, būseną valdo `Rc`, `RefCell` ir `Cell`, o kritiniame vykdymo kelyje nėra nei užraktų, nei atominių operacijų.

Virkšutiniame sluoksnyje galima, kaip ir įprastame kliente, rašyti `get`, `post` ir `.await`, o apatiniame vis tiek pakartotinai naudojamas vieno branduolio jungčių telkinys ir multipleksuojamos jungtys; tarpinės programos komponuojamos naudojant Rust 2024 `AsyncFn`, visa grandinė kompiliavimo metu monomorfizuojama ir nesukuriamas joks `Box<dyn ...>`.

## Pagrindinės savybės

- Vieno branduolio režimas be užraktų: jungčių telkinys, srautų lentelė ir srauto valdymo langai modeliuojami pagal gijos nuosavybę ir nėra dalijamasi tarp branduolių.
- Jungčių pakartotinis naudojimas: HTTP/1.1 laisvos jungtys tvarkomos pagal svetainę ir, visiškai nuskaičius `keep-alive` atsaką, automatiškai grąžinamos į telkinį; HTTP/2 jungtys nuolat laikomos kiekvienai svetainei ir pakartotinai naudojamos.
- Automatinis protokolo suderinimas: TLS pagal `AlpnPolicy` siūlo `h2` ir `http/1.1`, o po rankos paspaudimo pagal `alpn_protocol` parenkama multipleksuojama arba pranešimais grindžiama jungtis; nešifruotoje jungtyje galima tiesiogiai naudoti HTTP/2 išankstinio žinojimo režimą.
- Įkėlimas be kopijavimo: `.body_file(file, offset, len)` nešifruotose jungtyse arba jungtyse su branduolio perimtu TLS apdorojimu naudoja `send_file`; vartotojo erdvės TLS atveju automatiškai grįžtama prie šifruoto skaitymo ir rašymo, niekada neapeinant įrašų apsaugos.
- Gavimas be kopijavimo: HTTP/2 `chunk_managed` tiesiogiai grąžina telkinyje laikomus kadro fragmentus; HTTP/1.1 vieną kartą nukopijuoja iš jungties skaitymo lango ir nedelsdamas grąžina langą.
- Monomorfizuotos tarpinės programos: `AsyncFn`, `Next`, `pipe` ir `Middleware` sudaro vamzdyną be dinaminio įpakavimo, o pakartojimai, laiko limitai ir autentifikavimo antraštės kompiliavimo metu įterpiami tiesiogiai.
- Griežta pranešimų apsauga: atmetamos užklausos su prieštaraujančiomis `Content-Length` reikšmėmis, `Transfer-Encoding` kartu su `Content-Length`, obs-fold ir kitomis užklausų kontrabandos grėsmėmis.
- Pasirenkamas JSON palaikymas: `sonic-rs` įtraukiamas tik įjungus `json` funkciją, o numatytojoje kompilacijoje JSON priklausomybių nėra.

## Greita pradžia

Šis pavyzdys atitinka `examples/req_basic.rs`: deterministiniame imitaciniame serverio sluoksnyje paleidžiamas nuolatinį ryšį palaikantis serveris ir nuosekliai demonstruojamos pakartojimų tarpinė programa, autentifikavimo antraštės tarpinė programa, gijai lokalūs `get`/`post` ir `into_buf`.

```rust
//! HTTP/1.1 demonstracija, veikianti deterministiniame imitaciniame serverio sluoksnyje.
//!
//! Programa pirmiausia procese paleidžia nuolatinį ryšį palaikantį serverį ir tyčia nutraukia pirmąjį atsaką, kad pakartojimų tarpinė programa turėtų ką veikti,
//! o tada užklausas siunčia tiek per tipizuotą klientą, tiek per gijai lokalias patogumo funkcijas.
//! Niekada nenaudojami tikri lizdai, todėl programa bet kurioje platformoje iškart įvykdoma iki galo.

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

/// Didžiausias baitų skaičius, kurį demonstracinis serveris gali perskaityti vienu kartu.
const READ_CHUNK: usize = 4096;

/// Atsako turinys, kurį serveris grąžina, kai jungtis veikia normaliai.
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

    // Pirmosios užklausos atsakas nutraukiamas; pakartojimų tarpinė programa atidaro kitą jungtį ir užklausa pavyksta.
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

    // Antraščių tarpinė programa įprastai užklausai įterpia lauką.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Patogumo kelyje naudojamas gijai lokalus numatytasis klientas.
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

    // Tarpinės programos konstruktorius yra paprasta reikšmė; šioje eilutėje tik parodoma, kaip antraštės pagalbinę reikšmę sukurti neturint kliento.
    let _mid = header_mid("x-example", "value");
  });
}

/// Tęsia baitų skaitymą ir rašymą į `buf`; pasiekus įvesties pabaigą grąžina `false`.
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

/// Nuskaito užklausos antraštę ir grąžina jos ilgį.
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

/// Aptarnauja nuolatinio ryšio užklausas; pirmasis atsakas tyčia nutraukiamas.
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

## Funkcijų jungikliai

Pagal numatymą neįjungiama jokia pasirenkama priklausomybė.

- `json`: įjungia `sonic-rs` kodavimą ir dekodavimą, prideda `.json_body()`, `Response::json()` ir `DefaultResponse::json()`.
- `tls`: įjungia `hio_tls` ir `rustls`, prideda HTTPS, ALPN suderinimą ir `ClientBuilder::with_tls_cfg`.
- `ktls`: papildo `tls` ir perduoda TLS įrašų sluoksnį Linux branduoliui, todėl po rankos paspaudimo jungtis nebeužima vartotojo erdvės TLS būsenos; jei branduolys neįkėlė `tls` modulio, automatiškai grįžtama į vartotojo erdvę.

Jas pagal poreikį įjunkite `Cargo.toml` priklausomybėse, pavyzdžiui, JSON ir TLS kartu: `features = ["json", "tls"]`.

## Klientas

`ClientBuilder::new(driver)` priima tvarkyklę, o sukūrus gaunamas klonuojamas `Client`. Klonavimas padidina nuorodų skaitliuką vienetu, o visi valdikliai naudoja bendrą jungčių telkinį, analizatorius ir TLS konfigūraciją.

Dažnai naudojama konfigūracija:

- `with_timeout(Duration)`: numatytoji visos užklausos laiko riba, kurią kiekvienai užklausai gali perrašyti `.timeout()`.
- `with_pool_cfg(PoolCfg)`: laisvų jungčių skaičiaus ribos kiekvienai svetainei ir visame telkinyje bei jų laisvo buvimo trukmė.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` arba `H2PriorKnowledge`.
- `with_default_header(name, value)`: įterpia lauką, jei užklausoje jo nėra.
- `with_max_redirect(u32)`: numatytoji reikšmė – 5; nustačius 0 peradresavimai nesekami.
- `with_resolver(Resolver)`: pakeičia numatytąjį DNS sprendiklį.
- `with_clock(Rc<dyn Clock>)`: pakeičia laikrodį, naudojamą laisvų jungčių laiko žymoms; deterministiniuose testuose perduodama modeliavimo tvarkyklė.
- `with_tls_cfg(ClientConfig)`: naudoja kvietėjo sukurtą rustls konfigūraciją; kuriant vis tiek perrašomi `alpn_protocols` ir įjungiamas srauto raktų išgavimas.
- `with_root_cert(der)`: prie numatytosios konfigūracijos prideda vieną DER pasitikėjimo inkarą.

Numatytojos TLS konfigūracijos šakninių sertifikatų rinkinys yra tuščias, todėl HTTPS turi aiškiai pateikti pasitikėjimo inkarą arba visą konfigūraciją; kitaip rankos paspaudimas nepavyks, nes nepavyks patvirtinti serverio sertifikato.

```rust
// system_root_li() nuskaito platformos sertifikatų saugyklą ir grąžina CertificateDer sąrašą.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Taip pat galima tiesiog iškviesti .with_root_cert(der) ir pridėti vieną pasitikėjimo inkarą.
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

`Client` siūlo `get`, `post`, `put`, `delete`, `head` ir `request(method, url)`. Visi `RequestBuilder` metodai yra grandininiai:

- `header(name, value)`: prideda lauką, o pavadinimas visada paverčiamas mažosiomis raidėmis.
- `body_buf(impl IoBuf)`: nukopijuoja matomą prefiksą kaip atmintyje laikomą turinį.
- `body_local(LocalBuf)`: tiesiogiai perduoda atmintyje laikomą turinį, jo nebekopijuodama.
- `body_file(file, offset, len)`: failo intervalą naudoja kaip užklausos turinį.
- `timeout(Duration)`: perrašo šios užklausos laiko ribą.
- `json_body(&T)`: serializuoja į JSON turinį ir nustato turinio tipą.
- `send()`: siunčia numatytuoju vamzdynu.
- `send_with(mid)`: apgaubia `Client::execute` dar viena tarpine programa.
- `into_request()`: tik išanalizuoja URL ir grąžina `Request`, kad būtų patogu komponuoti pasirinktas paslaugas.

`Response` suteikia:

- `status()`: `StatusCode` su `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` ir `is_informational()`.
- `header(name)`: randa pirmą lauką pagal pavadinimą, nekreipdamas dėmesio į raidžių dydį.
- `header_li()`: grąžina visų laukų rodinius eilučių tvarka.
- `chunk_managed()`: grąžina kitą `LocalBuf` fragmentą, o pasibaigus – `None`.
- `into_buf()`: sujungia likusį atsako turinį į vieną `LocalBuf`.
- `json::<T>()`: dekoduoja likusį atsako turinį kaip JSON.

Užklausos turinio, metodo, būsenos kodo ir antraštės poros tipai yra atitinkamai `Body`, `Method`, `StatusCode` ir `HeaderPair`; `Method::custom` pasirinktinį metodą tikrina pagal RFC 9110 token sintaksę.

## Tarpinės programos

Tarpinės programos grindžiamos `AsyncFn`: paslauga yra bet kokia `AsyncFn(Request) -> Result<Response>`, o tarpinė programa – `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` juos sujungia, o `Middleware` toliau apgaubia sujungimo rezultatą, todėl visoje grandinėje nėra dinaminio iškvietimo.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Tarpinėms programoms, kurioms reikia saugoti konfigūraciją, naudojamas `Mid`: jo `run` metodas vidinę paslaugą priima kaip bendrinį parametrą, todėl pagalbinėms funkcijoms nereikia įvardyti konkretaus paslaugos tipo ir viskas lieka visiškai monomorfizuota.

- `retry_mid(RetryCfg)`: kartoja tik idempotentinius metodus; pagal numatymą atliekami du pakartojimai. `RetryCfg` palaiko `with_max_retry`, `with_delay`, `with_backoff` ir `with_retry_if`, o įtaisytieji sprendimo kriterijai apima `UnexpectedEof`, jungties atstatymą, nutrauktą vamzdį ir laiko limito viršijimą. Užklausos, kurių turinio negalima pakartoti, pavyzdžiui, su atidarytu failu, nėra kartojamos.
- `timeout_mid(Duration)`: vieno bandymo laiko riba; viršijus ją grąžinama `ReqError::Timeout`.
- `header_mid(name, value)`: įterpia lauką, jei jo nėra.
- `bearer_auth_mid(token)`: įterpia `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` priima tiesioginę `AsyncFn` tarpinę programą, o `Middleware::with_mid` – `Mid` konstruktorių; abu būdai gali būti pakaitomis jungiami grandine.

## Gijai lokalus numatytasis klientas

`install_default_client(client)` įdiegia konkretų klientą dabartinėje gijoje, o `clear_default_client()` jį pašalina. Po to galima tiesiogiai kviesti laisvąsias funkcijas ir nereikia aiškiai turėti kliento:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Laisvąsias funkcijas sudaro `get`, `post`, `put`, `delete`, `head` ir `request(method, url)`; jos grąžina `DefaultRequestBuilder`, o po išsiuntimo gaunamas `DefaultResponse`. Numatytoji vieta saugoma `thread_local! { LazyCell<RefCell<Option<...>>> }` ir, kol nenaudojama, atmintis jai neskiriama.

Šiame patogumo kelyje reikia panaikinti konkretų tvarkyklės tipą, todėl kiekvieno iškvietimo metu vienas lokalus asinchroninis objektas dinamiškai įpakuojamas; tipizuotas `Client` ir visas tarpinių programų vamzdynas lieka visiškai be dinaminio įpakavimo. Siunčiant neįdiegus kliento grąžinama `ReqError::NoDefaultClient`.

## Jungčių pakartotinis naudojimas ir protokolo suderinimas

HTTP/1.1 jungtys pagal svetainę dedamos į `ConnPool`. Kai atsako turinys visiškai nuskaitytas ir `keep-alive` galioja, jungties nuoma su `mark_reusable` grąžinama į telkinį; anksti atmestos, su protokolo klaidomis arba viršijusios laiko ribą jungtys iškart uždaromos. Vykdyklės 1 Hz atlaisvinimo kabliukas pašalina nebegaliojančias laisvas jungtis, o telkinio būseną galima stebėti naudojant `Client::idle_conn_cnt()` ir `idle_site_cnt()`.

HTTP/2 jungtys pagal svetainę saugomos vieno branduolio atvaizdyje, o kelios tos pačios jungties užklausos turi po nepriklausomą `H2Stream`. Gavus `GOAWAY`, įvykus perdavimo klaidai ar uždarius jungtį, kito paieškos metu ji pašalinama ir pagal poreikį sukuriama nauja; atvaizdyje nustatyta svetainių skaičiaus riba, kurią viršijus pirmiausia pašalinamos netinkamos naudoti jungtys.

Renkantis protokolą:

- Nešifruota jungtis ir `H2PriorKnowledge`: `TcpStream` iškart padalijamas ir išsiunčiamas HTTP/2 išankstinio žinojimo pranešimas.
- Nešifruota jungtis ir kita strategija: naudojamas HTTP/1.1.
- TLS: po rankos paspaudimo nuskaitomas ALPN; jei suderinamas `h2`, TLS srautas padalijamas ir naudojamas HTTP/2, priešingu atveju – HTTP/1.1.

Jei URL pagrindinis kompiuteris yra IPv4 arba IPv6 literatūra, jungiamasi tiesiogiai ir DNS užklausa neatliekama; kiti pagrindiniai kompiuteriai apdorojami pagal RFC 8305 Happy Eyeballs v2: AAAA ir A užklausomis lygiagrečiai, rezultatai pakaitomis rikiuojami pagal adresų šeimas, kas 250 ms inicijuojama kita jungtis, pirmoji pavykusi jungtis laimi, o kiti bandymai atšaukiami. Vienos šeimos užklausos klaida ar tuščias rezultatas nesulaiko kitos šeimos.

Peradresavimai pagal numatymą ribojami 5 šuoliais ir palaikomi 301, 302, 303, 307, 308. 303 bei neidempotentinės 301/302 užklausos paverčiamos `GET`, jų turinys atmetamas, o jį aprašantys laukai pašalinami; 307/308 išsaugo metodą ir pakartotinai pateikiamą užklausos turinį, o jei jo pakartoti negalima, atsakas grąžinamas nepakeistas. Santykinis `Location` sujungiamas pagal RFC 3986, o tik fragmento nuorodos, tokios kaip `#fragment`, išsaugo dabartinį kelią ir užklausos eilutę; pereinant į kitą kilmę pašalinami `authorization`, `cookie`, `proxy-authorization` ir senasis `host` laukai. Išnaudojus šuolius grąžinama `ReqError::TooManyRedirect`; nustačius `with_max_redirect` reikšmę 0 peradresavimas nesekamas ir iškart grąžinamas `3xx` atsakas.

## Modulių struktūra

- `src/client.rs`: klientas, konstruktorius, užklausos ir atsakai, numatytasis klientas bei protokolų paskirstymas.
- `src/mid.rs`: `AsyncFn` tarpinės programos, `Next`, `pipe`, `Middleware`, pakartojimai, laiko limitai ir antraščių įterpimas.
- `src/auth.rs`: URL analizavimas ir 24 baitų tiesiogiai saugoma authority dalis.
- `src/pool.rs`: laisvų jungčių telkinys su svetainės ir bendru apribojimu bei atlaisvinimo kabliuku.
- `src/h1.rs`: HTTP/1.1 pranešimų nuskaitymas, antraščių analizavimas, fragmentuoto perdavimo dekodavimas ir užklausų kodavimas.
- `src/hpack.rs`: RFC 7541 statinė lentelė, kanoninis Huffman kodavimas ir dekodavimas bei 4 KB dinaminė lentelė.
- `src/h2.rs`: RFC 9113 kadrų kodavimas ir dekodavimas, dvipusis srauto valdymas, srautų būsenų automatа ir jungties įėjimo taškas.
- `src/error.rs`: vieninga `ReqError` klaida, o priklausomybių klaidos perduodamos skaidriai.
- `tests/client.rs`: HTTP/1.1, HTTP/2, failų įkėlimo, peradresavimo, JSON, tarpinių programų, numatytojo kliento ir TLS testai nuo pradžios iki galo.
- `tests/h2.rs`: HPACK kodavimo ir dekodavimo, kadrų būsenų automato, srauto valdymo, atšaukimo ir pažadinimo regresiniai testai.
- `tests/miri_mem.rs`: atšaukimo, dalinių paketų pakartojimo, šimto srautų atšaukimo, atlaisvinimo iki nulio ir tūkstančio jungčių tankio auditai.

## Testavimas

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` modeliavimo dalis vykdoma naudojant Miri Tree Borrows ir griežtą kilmės kontrolę; realiojoje grįžtamojo ryšio dalyje Linux ir macOS sukuriamos tūkstantis nuolatinio ryšio jungčių, išspausdinami `ktls_cnt`, `user_tls_size`, `rss_delta_kb` ir `kb_per_conn`, taip pat tikrinama, ar deskriptorių skaičius grįžta į pradinę reikšmę. Linux įjungus `ktls` ir branduoliui įkėlus `tls` modulį, `ktls_cnt` turi būti 1000, o `user_tls_size` – 0; kitaip grįžtama į vartotojo erdvės TLS ir kiekviena jungtis naudoja mažiau nei 2 KB.
