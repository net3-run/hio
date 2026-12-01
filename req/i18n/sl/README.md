[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Nitno lokalni HTTP-klient za hio.

Združi URL, bazen povezav, HTTP/1.1 sporocila, HTTP/2 večkanalsko multipleksiranje, HPACK, DNS, TLS in JSON na isti ravni, vsaka komponenta pa je med seboj neodvisna: vsaka povezava pripada le enemu jedru, stanje pa upravljajo `Rc`, `RefCell` in `Cell`; vroča pot nima zaklepov niti atomskih operacij.

Zgornja plast lahko piše `get`, `post` in `.await` podobno kot običajni klienti, spodnja pa še vedno ponovno uporablja bazen povezav za eno jedro in večkanalske povezave; posredniki se sestavljajo iz `AsyncFn` iz Rusta 2024, celotna veriga se v fazi prevajanja monomorfizira in ne ustvari `Box<dyn ...>`.

## Glavne značilnosti

- Enoredno, brez zaklepov: bazen povezav, tabela tokov in okna pretoka so modelirani po lastništvu niti se ne delijo med jedri.
- Ponovna uporaba povezav: prazne HTTP/1.1 povezave se po spletnem mestu predelajo, `keep-alive` odzivi se po praznjenju samodejno vrnejo v bazen; HTTP/2 povezave po spletnem mestu ostanejo stalno in se ponovno uporabljajo.
- Samodejno pogajanje o protokolu: TLS prek `AlpnPolicy` ponudi `h2` in `http/1.1`, po roki se po `alpn_protocol` izbere večkanalska ali sporocilna povezava; v nesifriranem načinu se lahko neposredno uporabi HTTP/2 predznanje.
- Brez kopiranja pri nalaganju: `.body_file(file, offset, len)` na nesifriranih ali jedrnih povezavah (prenos v jedro) gre prek `send_file`; na uporabniškem TLS se samodejno umakne v šifrirano branje in pisanje ter nikoli ne obide varnosti zapisov.
- Brez kopiranja pri prejemu: `chunk_managed` za HTTP/2 neposredno vrne bazirane okvirne komade; HTTP/1.1 iz okna za branje iz povezave kopira en del in takoj vrne okno.
- Monomorfizirani posredniki: `AsyncFn`, `Next`, `pipe` in `Middleware` sestavljajo cev brez pakiranja v škatlo; ponovni poskusi, časovne omejitve in avtorizacijske glave se v fazi prevajanja vgradijo.
- Strogo varovanje sporocil: konfliktne `Content-Length`, soobstoječi `Transfer-Encoding` in `Content-Length`, obs-fold ter druga tveganja za ugrabitev zahtev se zavrnejo.
- Izbirni JSON: `sonic-rs` se uvede samo ob vklopljenosti funkcije `json`; privzeta gradnja nima odvisnosti do JSON.

## Hitri začetek

Spodnji primer ustreza `examples/req_basic.rs`; na determinističnem simulacijskem backendu zagoni keep-alive strežnik in zaporedno demostrira posrednika za ponovni poskusi, posrednika za avtorizacijsko glavo, nitno lokalni `get`/`post` in `into_buf`.

```rust
//! HTTP/1.1 demo na determinističnem simulacijskem backendu.
//!
//! Program najprej v notranjosti procesa zagoni keep-alive strežnik, namerno prekine prvi odgovor, da posrednik za ponovni poskusi ima delo,
//! nato ločeno pošlje zahteve prek tipiranega klienta in nitno lokalnih funkcij za hitrost.
//! Čez celotno pot ne dotakne pravih vtičnic, zato na katerem koli operacijskem sistemu takoj konča.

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

/// Največje število bajtov, ki jih demo strežnik prebere ob enkratnem branju.
const READ_CHUNK: usize = 4096;

/// Telo odgovora, ki ga strežnik vrne po uspešni povezavi.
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

    // Prva zahteva naleti na prekinjen odgovor; posrednik za ponovni poskusi odpre drugo povezavo in uspešno zaključi.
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

    // Glavni posrednik vpiše polje v običajno zahtevo.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Hitra pot uporablja nitno lokalni privzeti klient.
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

    // Konstruktorske funkcije posrednikov so le običajne vrednosti; ta vrstica samo pokaže, da lahko zgradiš pomožno vrednost glave brez držanja klienta.
    let _mid = header_mid("x-example", "value");
  });
}

/// Nadaljuj brati dodatne bajte v `buf`, ob koncu vhoda vrne `false`.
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

/// Prebere eno zahtevno glavo in vrne njeno dolžino.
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

/// Obreži keep-alive zahtevo; prvi odgovor je namerno prekinjen.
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

## Vklopniki funkcij

Privzeto nobena izbirna odvisnost ni vklopljena.

- `json`: vklopi `sonic-rs` kodiranje in razkodiranje, doda `.json_body()`, `Response::json()` in `DefaultResponse::json()`.
- `tls`: vklopi `hio_tls` in `rustls`, doda HTTPS, ALPN pogajanje in `ClientBuilder::with_tls_cfg`.
- `ktls`: nad `tls` prepove TLS zapisno plast v Linux jedro; po roki povezava ne zaseda uporabniškega TLS stanja; če jedro ni naložilo `tls` modula, se samodejno umakne v uporabniško.

V odvisnostih v `Cargo.toml` po potrebi vklopi, npr. hkrati JSON in TLS: `features = ["json", "tls"]`.

## Klient

`ClientBuilder::new(driver)` spreme gonilnik; po gradnji dobimo klonabilen `Client`. Kloniranje samo enkrat poveča število referenc, vse roke pa delijo bazen povezav, analizator in TLS nastavitev.

Pogoste nastavitve:

- `with_timeout(Duration)`: privzeti rok za celotno zahtevo; `.timeout()` ga lahko za posamezno zahtevo prekine.
- `with_pool_cfg(PoolCfg)`: zgornja meja praznih povezav po spletnem mestu in v celoti ter čas preživetja praznih povezav.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` ali `H2PriorKnowledge`.
- `with_default_header(name, value)`: vpiše polje, če ga zahteva nima.
- `with_max_redirect(u32)`: privzeto 5; ob nastavitvi na 0 ne sledi preusmeritvam.
- `with_resolver(Resolver)`: zamenja privzeti DNS analizator.
- `with_clock(Rc<dyn Clock>)`: zamenja uro za časovne žige praznih povezav; v determinističnih testih vstavi simulacijski gonilnik.
- `with_tls_cfg(ClientConfig)`: uporabi rustls nastavitev, ki jo je klicatelj zgradil; ob gradnji vseeno prekine `alpn_protocols` in vklopi ekstrakcijo ključev pretoka.
- `with_root_cert(der)`: doda eno DER sidro zaupanja v privzeto nastavitev.

Korenski nabor certifikatov privzete TLS nastavitve je prazen; HTTPS mora eksplicitno zagotoviti sidra zaupanja ali celotno nastavitev, sicer rok ne more preveriti strežniškega certifikata in ne uspe.

```rust
// system_root_li() prebere platformski certifikatni bazen in vrne seznam CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Lahko tudi samo kliče .with_root_cert(der) za dodajanje enega sidra zaupanja.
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

`Client` ponuja `get`, `post`, `put`, `delete`, `head` in `request(method, url)`. Metode `RequestBuilder` so verižne:

- `header(name, value)`: doda polje, ime se jedno pretvori v male črke.
- `body_buf(impl IoBuf)`: kopira viden predpona v pomnilniško telo.
- `body_local(LocalBuf)`: neposredno odda pomnilniško telo brez dodatne kopije.
- `body_file(file, offset, len)`: uporabi datotečni interval kot telo zahteve.
- `timeout(Duration)`: prekine rok za to zahtevo.
- `json_body(&T)`: serializira v JSON telo in nastavi vsebno vrsto.
- `send()`: pošlje prek privzetega cevovoda.
- `send_with(mid)`: na zunanji strani `Client::execute` obdela še eno plast posrednika.
- `into_request()`: samo analizira URL in vrne `Request`, kar omogoča prilagojeno sestavo storitev.

`Response` razkriva:

- `status()`: `StatusCode`, s `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` in `is_informational()`.
- `header(name)`: po imenu poišče prvo polje, neobčutljivo do velikosti.
- `header_li()`: v vrstnem redu vrne pogled na vsa polja.
- `chunk_managed()`: vrne naslednji `LocalBuf` komad, ob koncu vrne `None`.
- `into_buf()`: združi preostalo telo odgovora v en `LocalBuf`.
- `json::<T>()`: preostalo telo odgovora razkodira v JSON.

Tipi za zahtevno telo, metode, statusne kode in glavna para so `Body`, `Method`, `StatusCode` in `HeaderPair`; `Method::custom` preveri prilagojene metode po sintaksi žetonov iz RFC 9110.

## Posredniki

Posredniki temeljijo na `AsyncFn`: storitev je poljuben `AsyncFn(Request) -> Result<Response>`, posrednik pa `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` sestavi oba, `Middleware` pa sestavljen rezultat nadalje obdela; celotna veriga nima dinamične distribucije.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Posredniki, ki zahtevajo shranjeno nastavitev, uporabijo `Mid`: njegova metoda `run` vzame notranjo storitev kot splošni parameter, zato pomožne funkcije ne imenujejo specifične vrste storitve in ostanejo popolnoma monomorfni.

- `retry_mid(RetryCfg)`: ponovno poskusi samo idempotentne metode; privzeto dvakrat. `RetryCfg` podpira `with_max_retry`, `with_delay`, `with_backoff` in `with_retry_if`; vgrajeno presojanje pokriva `UnexpectedEof`, ponastavitev povezave, prekinitev cevi in časovno omejitev. Zahteve s ponovno nepredajljivim telesom (npr. odprta datoteka) se ne ponovijo.
- `timeout_mid(Duration)`: rok za en sam poskus; ob izteku vrne `ReqError::Timeout`.
- `header_mid(name, value)`: vpiše polje, če ga ni.
- `bearer_auth_mid(token)`: vpiše `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` vpove izvirni `AsyncFn` posrednik, `Middleware::with_mid` pa `Mid` konstruktor; oba se lahko verižno menjata.

## Nitno lokalni privzeti klient

`install_default_client(client)` namesti specifičnega klienta v trenutno nit, `clear_default_client()` ga počisti. Nato je mogoče neposredno klicati proste funkcije brez eksplicitnega držanja klienta:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Proste funkcije vključujejo `get`, `post`, `put`, `delete`, `head` in `request(method, url)`, vrnejo `DefaultRequestBuilder`, po pošiljanju pa dobimo `DefaultResponse`. Privzetno mesto se hrani z `thread_local! { LazyCell<RefCell<Option<...>>> }`; ko se ne uporablja, ne alokira.

Ta hitra pot mora izbrisati specifično vrsto gonilnika, zato vsak klic zapakoti eno lokalno prihodnjo; tipirani `Client` in celotna cevovod posrednikov ostanejo brez pakiranja v škatlo. Ko klient ni nameščen, pošiljanje vrne `ReqError::NoDefaultClient`.

## Ponovna uporaba povezav in pogajanje o protokolu

HTTP/1.1 povezave se po spletnem mestu odložijo v `ConnPool`. Ko se telo odgovora popolnoma izprazni in `keep-alive` velja, najem z `mark_reusable` vrne v bazen; zgodaj zavržene, protokolsko napačne ali prekoračene povezave se neposredno zaprejo. Kljukica za predelavo s frekvenco 1 Hz na izvajalcu počisti potrošene prazne povezave; `Client::idle_conn_cnt()` in `idle_site_cnt()` omogočata spremljanje stanja bazena.

HTTP/2 povezave se po spletnem mestu hranijo v enoredni preslikavi; več zahtev na isti povezavi vsaka drži neodvisen `H2Stream`. Ko povezava prejme `GOAWAY`, napako prenosa ali se zapre, naslednje iskanje jo odstrani in po potrebi ustvari novo; preslikava ima zgornjo mejo spletnih mest, ko je presežena, najprej izbriše neuporabljene povezave.

Ob izbiri protokola:

- Nesifrirano z `H2PriorKnowledge`: neposredno razdeli `TcpStream` in pošlje HTTP/2 predznanje.
- Nesifrirano z drugo politiko: uporabi HTTP/1.1.
- TLS: po roki preberi ALPN; če se pogajanje izide v `h2`, razdeli TLS potok v HTTP/2, sicer uporabi HTTP/1.1.

Če je gostitelj URL IPv4 ali IPv6 besedilo, se neposredno poveže brez DNS iskanja; drugi gostitelji se obdelujejo po RFC 8305 Happy Eyeballs v2: vzporedno iskanje AAAA in A, vrstno razporejanje po družini, vsakih 250 milisekund poskusi naslednjo povezavo, prvi uspešen zmaga in prekine ostale poskuse. Neuspeh ali prazno iskanje ene družine ne zadrži druge.

Preusmeritve privzeto največ 5 skokov, podpira 301, 302, 303, 307 in 308. Neidempotentne zahteve pri 303 ter 301/302 se pretvorijo v `GET` in zahtevno telo se zavrže, hkrati se izbrišejo polja, ki opisujejo to telo; 307/308 ohranita metodo in ponovno predajljivo telo, ko pa ni mogoče ponovno predati, se odgovor vrne nespremenjen. Relativni `Location` se združi po RFC 3986; samo-segmentna sklica kot `#fragment` ohranita trenutno pot in vrstni niz povpraševanja, preusmeritve med viri pa izbrišejo `authorization`, `cookie`, `proxy-authorization` in staro polje `host`. Ko so skoki izčrpani, se vrne `ReqError::TooManyRedirect`; če je `with_max_redirect` nastavljen na 0, se ne sledi in se neposredno vrne odgovor `3xx`.

## Struktura modulov

- `src/client.rs`: klient, gradnik, zahteve in odgovori, privzeti klient in protokolska razporejanja.
- `src/mid.rs`: `AsyncFn` posredniki, `Next`, `pipe`, `Middleware` ter ponovni poskusi, časovne omejitve in vnos glav.
- `src/auth.rs`: analiza URL in 24-bajtno vgrajen authority.
- `src/pool.rs`: prazni bazen povezav z nadzorstvom po spletnem mestu in skupni kontrolo ter kljukica za predelavo.
- `src/h1.rs`: raziskava HTTP/1.1 sporocil, analiza glav, razkodovanje komadov in kodiranje zahtev.
- `src/hpack.rs`: statična tabela RFC 7541, normativno Huffman kodiranje in razkodovanje ter 4 KB dinamična tabela.
- `src/h2.rs`: kodiranje in razkodovanje okvirjev po RFC 9113, dvosmerno upravljanje pretoka, samodejnik stanja toka in vhodna točka povezave.
- `src/error.rs`: jedinstven `ReqError`, napake odvisnosti se prozorno posredujejo.
- `tests/client.rs`: primeri HTTP/1.1, HTTP/2, datotečno nalaganje, preusmeritve, JSON, posredniki, privzeti klient in TLS od konca do konca.
- `tests/h2.rs`: regresijski primeri za HPACK kodiranje in razkodovanje, okvirni samodejnik, upravljanje pretoka, preklic in zbujanje.
- `tests/miri_mem.rs`: preklic, ponovni poskusi delnih paketov, preklic sto tokov, predelava do nič in revizija gostote tisoč povezav.

## Testiranje

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Simulacijski del `tests/miri_mem.rs` se izvaja pod Miri Tree Borrows in strogim preverjanjem izvora; pravi zanka del na Linux in macOS vzpostavi tisoč keep-alive povezav, natisne `ktls_cnt`, `user_tls_size`, `rss_delta_kb` in `kb_per_conn` ter preveri, da se število opisovalcev vrne na izhodišče. Na Linux z vklopljenim `ktls` in naloženim jedrnim `tls` modulom naj bo `ktls_cnt` enak 1000 in `user_tls_size` enak 0; sicer se umakne v uporabniški TLS, vsaka povezava pa zasede manj kot 2 KB.
