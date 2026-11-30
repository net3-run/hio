[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Þráðtengt HTTP-viðskipti hio.

Það leggur URL, tengistofu, HTTP/1.1 boð, HTTP/2 fjölleiðun, HPACK, DNS, TLS og JSON á sama lág, en hverur hluti er sjálfstæður: hvert tengi á eiga til einn kjarna, ástand er stjórnað af `Rc`, `RefCell`, `Cell`, og heita ferillinn er léslausur án atóma atburða.

Efri lág getur notað `get`, `post` og `.await` eins og í venjulegum viðskiptum, neðri lág endurnýtir samt ein-kjarna tengistofu og fjölleiðað tengi; miðlari er settur saman með `AsyncFn` úr Rust 2024, heildarkeðjan er stökkuð við samsetningartíma og skapar ekki `Box<dyn ...>`.

## Kjarnaþættir

- Ein-kjarna léslausur: tengistofa, straumatöflur og umferðarrúmið eru all módeluð eftir þráðeigendur, ekki deilt milli kjarna.
- Tengiafnotun: HTTP/1.1 hliðró tengi er endurheimt eftir vefsvæði, `keep-alive` svörum er alveg tæmt og farin til baka í stofu sjálfkrafa; HTTP/2 tengi eru varanleg eftir vefsvæði og endurnýtt.
- Sjálfvirk samstilling samræmda: TLS veitir `h2` og `http/1.1` í gegnum `AlpnPolicy`, eftir hrenging er valið fjölleiðun eða boðatengi í samræmi við `alpn_protocol`; opnu tengi geta notað HTTP/2 forkunnáttur beint.
- Núllafritunarpóstrun: `.body_file(file, offset, len)` fer `send_file` í opnum eða kjarnanum afturvarinnum tengjum; á notendaþarsta TLS er sjálfkrafið afturvara krypteraðri les- og skrifskeyti, aldrei umskurður skrárnaröryggi.
- Núllafritunarupptaka: HTTP/2 `chunk_managed` skilar beint pöppulkaðum rammarhöfum; HTTP/1.1 afritar eina úr tengi lesarúma og skilar strax rúminu.
- Stökkuð miðlari: `AsyncFn`, `Next`, `pipe` og `Middleware` mynda núllpakkunarrás, endurprófun, frek og auðkennsluhorn eru öll stökkuð inn í samsetningartíma.
- Strangt boðavörn: ósamhæft `Content-Length`, `Transfer-Encoding` með `Content-Length` samtímis, obs-fold og önnur ófrið í beiðni verða hýfð.
- Valfrjálst JSON: `sonic-rs` er innleidd einungis þegar `json` eiginleikur er virkjaður, sjálfgefin bygging hefur engin JSON-höml.

## Hraðbyrjun

Eftirfarandi dæmi samsvarar `examples/req_basic.rs`, hefur virkjað keep-alive þjónustandi á ákveðinnar hermunar bakenda, sýnir í raðfylgju endurprófsmiðlari, auðkennsluhornsmiðlari, þráðtengt `get`/`post` og `into_buf`.

```rust
//! HTTP/1.1 kynning sem keyrir á ákveðinnar hermunar bakenda.
//!
//! Forritið hefur fyrst inn í ferlinu keep-alive þjónustandi, skertar vitið fyrsta svarið svo endurprófsmiðlarinn hafi vinnu,
//! og sendur síðan beiðnir með staðbundnum viðskiptum og þráðtengjum hægferðum í sögu.
//! Engin raunveruleg sötka er snúð í gegnum ferlið, svo það keyrir strax á öllum kerfum.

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

/// Hámarkstala byggnæði sem þjónustandi les í einu í kynnslunni.
const READ_CHUNK: usize = 4096;

/// Svardeð sem þjónustandi skilar eftir gild tengi.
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

    // Fyrsta beiðnin lentir í skertu svari; endurprófsmiðlarinn opnar nýtt tengi og tekst.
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

    // Hornamiðlarinn setur inn eitt horn í venjulega beiðni.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Hægferðin notar þráðtengd sjálfgefin viðskipti.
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

    // Miðlaramyndari er einfalt gildi; þessi lína sýnir að hornaauka gildi má mynda án viðskipta.
    let _mid = header_mid("x-example", "value");
  });
}

/// Les fleiri byggnæði í `buf`, skilar `false` þegar inntak lokar.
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

/// Les eitt beiðnahorn og skilar lengd á þessu.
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

/// Þjónusta keep-alive beiðna; fyrsta svar er skert vitið.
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

## Eiginleikaskjaldar

Enginn valfrjálst höfundur er virkjaður sjálfgefið.

- `json`: virkjar `sonic-rs` rassa og afliðara, bætir `.json_body()`, `Response::json()` og `DefaultResponse::json()`.
- `tls`: virkjar `hio_tls` og `rustls`, bætir HTTPS, ALPN samstilling og `ClientBuilder::with_tls_cfg`.
- `ktls`: á `tls` grunni leggur TLS skrárlagið yfir í Linux kjarnann, eftir hrenging tengi notar ekki meir notendaþarsta TLS ástand; ef kjarninn hefur ekki hlaðið `tls` eininguna er sjálfkrafið afturvara notendaþarsta.

Opna í `Cargo.toml` birgðaskrá eftir þörf, t.d. virkja bæði JSON og TLS: `features = ["json", "tls"]`.

## Viðskipti

`ClientBuilder::new(driver)` tekur við stýri, eftir bygging fæst klónanlegt `Client`. Klóning eykur einu sinni vísunartöluröð, allir handfangar deila tengistofu, túlkara og TLS stillingum.

Algengar stillingar:

- `with_timeout(Duration)`: sjálfgefin freki fyrir heildarbeißni, `.timeout()` getur yfirskrift per beiðni.
- `with_pool_cfg(PoolCfg)`: hámarkstala hliðró tengja per vefsvæði og heildar, hliðró lifunartími.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` eða `H2PriorKnowledge`.
- `with_default_header(name, value)`: setur hornið inn ef beiðnin vantar það.
- `with_max_redirect(u32)`: sjálfgefið 5; sett á 0 gefur ekki eftir umleiðingum.
- `with_resolver(Resolver)`: skiptir um sjálfgefinn DNS-túlkara.
- `with_clock(Rc<dyn Clock>)`: skiptir um tíma notuð við hliðró stimpall, setur hermunar stýri í ákvæðni prófunir.
- `with_tls_cfg(ClientConfig)`: notar rustls stillingar byggðar af kalli; við bygging yfirskrifast samt `alpn_protocols` og virkjað umferðarlyklaútgreining.
- `with_root_cert(der)`: bætir einn DER traustgrip í sjálfgefar stillingar.

Sjálfgefar TLS stillingar hefur tóm ræturitsamsetningu, HTTPS krefst skýrra traustgrip eða fullra stillinga, annars mistekst hrenging vegna ómögulegrar staðfestingar þjónustanda skilaboð.

```rust
// system_root_li() les kerfisskráarsafnið og skilar CertificateDer lista.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Einnig er hægt að kalla aðeins .with_root_cert(der) til að bætja eitt traustgrip.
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

`Client` veitir `get`, `post`, `put`, `delete`, `head` og `request(method, url)`. Aðgerðir `RequestBuilder` eru alltað keðjulegt:

- `header(name, value)`: bætir hornið, nafnið er samskipt niðurlettur.
- `body_buf(impl IoBuf)`: afritar sýnilega forstofu í minnisdeð.
- `body_local(LocalBuf)`: skilar beint minnisdeð, engin afturafritun.
- `body_file(file, offset, len)`: notar skráarskeyti sem beiðnirdeð.
- `timeout(Duration)`: yfirskrifar freka þessar beiðni.
- `json_body(&T)`: rassar í JSON deð og setur innihaldslaga.
- `send()`: sendur í gegnum sjálfgefan rás.
- `send_with(mid)`: vafur einum miðlari um `Client::execute`.
- `into_request()`: skilar aðeins URL túlkun og `Request`, hentar við eigin stillt samsetningar.

`Response` opnar:

- `status()`: `StatusCode`, með `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` og `is_informational()`.
- `header(name)`: leitar að fyrsta horni eftir nafni, stórum og litlum stöfum óskipt.
- `header_li()`: skilar öllum horna sýn í línuröð.
- `chunk_managed()`: skilar næsta `LocalBuf` stykki, `None` við lok.
- `into_buf()`: sameinar eftirstandandi svardeð í eitt `LocalBuf`.
- `json::<T>()`: aflitar eftirstandandi svardeð úr JSON.

Beiðnirdeð og stöðutegundir eru aðeins `Body`, `Method`, `StatusCode` og `HeaderPair`; `Method::custom` sannframar sérstakar aðgerðir samkvæmt RFC 9110 token græðslu.

## Miðlari

Miðlari byggir á `AsyncFn`: þjónusta er hvort sem er `AsyncFn(Request) -> Result<Response>`, miðlari er `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` setur saman bæði, `Middleware` vafur sameiginlega útkomu framar, heildarkeðjan hefur enga óvissa dreifingu.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Miðlari sem þurfa að vista stillingar nota `Mid`: `run` aðgerðin setur innri þjónustu sem stöðuþátt, svo aukafalla aðgerðir þurfa ekki að nefna tegund, samt fullstökkuð.

- `retry_mid(RetryCfg)`: endurprófar aðeins idempotentar aðgerðir; sjálfgefið endurprófað tvisvar. `RetryCfg` styður `with_max_retry`, `with_delay`, `with_backoff` og `with_retry_if`, innbyggðar ákvarðanir ná `UnexpectedEof`, tengibroti, brotinni pípu og frek. Beiðnir með endurafritanlegt deð (t.d. opna skrá) eru ekki endurprófaðar.
- `timeout_mid(Duration)`: freki fyrir eina tilraun, frek skilar `ReqError::Timeout`.
- `header_mid(name, value)`: setur hornið inn ef beiðnin vantar það.
- `bearer_auth_mid(token)`: setur inn `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` tekur við frumvarpa `AsyncFn` miðlari, `Middleware::with_mid` tekur við `Mid` myndara, bæði geta verið keðju samsett á skipt.

## Þráðtengd sjálfgefin viðskipti

`install_default_client(client)` setur sjálfstætt viðskipti á núverandi þráð, `clear_default_client()` eyðir. Síðan er hægt að kalla frjálsar fall beint, án skýrrar viðskipta:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Frjálsar fall eru `get`, `post`, `put`, `delete`, `head` og `request(method, url)`, skila `DefaultRequestBuilder`, eftir sending fæst `DefaultResponse`. Sjálfgefin slóð varðveit með `thread_local! { LazyCell<RefCell<Option<...>>> }`, ónotuð þar er ekki úthlutað.

Þessi hægferð krefst að þrauta sé staðbundið framtíðatengd, svo hver kalli pakkar eina staðbundna future; staðbundin `Client` og heildarmiðlararási helst núllpakkað. Ef engin sjálfgefin viðskipti er sett, sending skilar `ReqError::NoDefaultClient`.

## Tengiafnotun og samstilling samræmda

HTTP/1.1 tengi er sett í `ConnPool` eftir vefsvæði. Þegar svardeð er alveg tæmt og `keep-alive` er gild, lísning er merkt `mark_reusable` og farin til baka í stofu; tengi sem er brotið á undan, samræmis villa eða frek lokað beint. 1 Hz endurheimtar gálf á framkvæmdarstofni hreinsar útrétta hliðró tengi, `Client::idle_conn_cnt()`, `idle_site_cnt()` getur fylgst með stofustöðu.

HTTP/2 tengi er geymt í ein-kjarna töflu eftir vefsvæði, margar beiðnir á sama tengi eiga hver sína sjálfstæða `H2Stream`. Þegar tengi fær `GOAWAY`, sendivilla eða er lokað, næsta leit eyðir því og byggir nýtt ef þörf er; töflun hefur hámarkstölur per vefsvæði, ef ofgengið er, óþjónustandi tengi er valin út fyrst.

Samræmda vali:

- Opni með `H2PriorKnowledge`: skilar beint `TcpStream`, sendir HTTP/2 forkunnáttur.
- Opni með öðrum stefnum: notar HTTP/1.1.
- TLS: eftir hrenging les ALPN; ef `h2` er samstillt skilar TLS straum og inn á HTTP/2, annars notar HTTP/1.1.

Ef URL véll er IPv4 eða IPv6 staðfylling er beint tengd, engin DNS leit; aðrar vélar eftir RFC 8305 Happy Eybballs v2: samhliða AAAA og A leit, samstillt eftir ætt, hvert 250 millisekúndum sendur næsta tengi, fyrsta veljandi sigur og hleypur af öðrum tilraunum. Önnur ætt mistekst eða tóm heldur ekki hinni á eftir.

Umleiðing sjálfgefin hámark 5 skref, styður 301, 302, 303, 307, 308. 303 og 301/302 við óidempotentar beiðnir breytist í `GET` og deðin er hýfð, samtímis hornin sem lýsa deðinni er eytt; 307/308 viðviki aðgerð og endurafritanlegt deð, ef ekki endurafritanlegt er svar skilað sem er. Hlutfall `Location` sameinað samkvæmt RFC 3986, `#fragment` einungis sýniskvísit heldur núverandi leið og fyrirspurn, milli-væði skiptir eyðir `authorization`, `cookie`, `proxy-authorization` og gömlum `host` hornum. Ef skrefnum er fjarst, skilar `ReqError::TooManyRedirect`; ef `with_max_redirect` er sett á 0 er ekki eftir umleiðingu, skilar beint `3xx` svar.

## Einingarbygging

- `src/client.rs`: viðskipti, byggjari, beiðni og svar, sjálfgefin viðskipti og samræmis skipting.
- `src/mid.rs`: `AsyncFn` miðlari, `Next`, `pipe`, `Middleware` og endurprófun, frek, horninsetting.
- `src/auth.rs`: URL túlkun og 24-byggnæði innfelld stjórn.
- `src/pool.rs`: hliðró tengistofa stjórnuð eftir vefsvæði og heildarmagn með endurheimtar gálfi.
- `src/h1.rs`: HTTP/1.1 boðasókn, hornatúlkun, klustur afritun og beiðniröðun.
- `src/hpack.rs`: RFC 7541 fastborð, regluleg Huffman rassa og afliðari og 4 KB hreyfanlegt borð.
- `src/h2.rs`: RFC 9113 rammarassa og afliðari, óbeint umferðarstjórnun, straumstaðagerð og tengiingangi.
- `src/error.rs`: sameiginlegur `ReqError`, höfundavillur eru gjörleg sendar.
- `tests/client.rs`: HTTP/1.1, HTTP/2, skráarpóstun, umleiðing, JSON, miðlari, sjálfgefin viðskipti og TLS enda-til-enda tilfelli.
- `tests/h2.rs`: HPACK rassa og afliðari, ramma staðagerð, umferðarstjórnun, afpöntun og vaki afturprófun.
- `tests/miri_mem.rs`: afpöntun, hálpakka endurprófun, hundrað straum afpöntun, endurheimtur null og þúsund tengi þéttlegrýning.

## Prófun

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Hermunarhluti `tests/miri_mem.rs` keyrir í Miri Tree Borrows og strangri uppruna rýni; raunveruleg sýnishlaup á Linux og macOS byggir þúsund keep-alive tengi, prents `ktls_cnt`, `user_tls_size`, `rss_delta_kb` og `kb_per_conn`, og sannframar að töluskipur fari aftur á upphaf. Á Linux með `ktls` virkjuðu og kjarni með hlaðnum `tls` eining, `ktls_cnt` ætti að vera 1000, `user_tls_size` ætti að vera 0; annars er afturvara notendaþarsta TLS, hvert tengi tekur undir 2 KB.
