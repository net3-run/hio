[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Mteja wa HTTP wa ki-mstari wa hio.

Inaweka URL pamoja na mkusanyiko wa miunganisho, ujumbe wa HTTP/1.1, utumishi wa njia nyingi wa HTTP/2, HPACK, DNS, TLS na JSON katika tabaka moja, lakini kila sehemu inajitegemea: kila muunganisho unagusurika kiini kimoja, hali inabandaliwa na `Rc`, `RefCell` na `Cell`, njia za joto hazina kizizi wala vitendo vya atomiki.

Tabaka la juu linaweza kuandika `get`, `post` na `.await` kama mteja wa kawaida, ambapo tabaka la chini bado linarejesha kutumia mkusanyiko wa miunganisho wa kiini kimoja na miunganisho ya njia nyingi; middleware huchanganyika kwa kutumia `AsyncFn` ya Rust 2024, mnyororo wote unakamilika kwa utegemezi kwa wakati wa kushika, hakipatikani `Box<dyn ...>`.

## Sifa za Msingi

- Kiini kimoja bila kizizi: mkusanyiko wa miunganisho, jedwali la mtiririko na dirisho la mtiririko vyote vimeundwa kulingana na umiliki wa ki-mstari, hawagawanyiki kwa viini nyingine.
- Kurejesha miunganisho: miunganisho ya kupumzika ya HTTP/1.1 inarejeshwa kulingana na tovuti, jibu la `keep-alive` limekamilika kupumzisha linarejea mkusanyikoni; miunganisho ya HTTP/2 inabaki kulingana na tovuti na kutumika tena.
- Kujadiliwa la kiotomatiki la protokoli: TLS inatoa `h2` na `http/1.1` kulingana na `AlpnPolicy`, baada ya msukumo yanachochaguliwa kwa `alpn_protocol` ni utumishi wa njia nyingi au muunganisho wa ujumbe; data isiyoimbwa inaweza kutumia maarifa ya awali ya HTTP/2 moja kwa moja.
- Upakiaji bila nakili: `.body_file(file, offset, len)` hutumia `send_file` kwenye miunganisho ya data isiyoimbwa au iliyoletwa nje na kiini cha mfumo; kwenye TLS ya hali ya mtumiaji inajirudi kwenye kusoma na kuandika kwa usimbaji, ikikata tamaa kabisa kuzungusha kinga ya rekodi.
- Kupokea bila nakili: `chunk_managed` ya HTTP/2 inarudisha sehemu za fremu zilizokusanywa moja kwa moja; HTTP/1.1 huchana nakili mpya kutoka dirishoni la kusoma muunganishoni na mara inarejesha dirisho.
- Middleware ya utegemezi: `AsyncFn`, `Next`, `pipe` na `Middleware` huunda mlolongo bila kupakia, mjaribio tena, muda umeisha na kichwa cha ushahidi vyote vinaingizwa kwa wakati wa kushika.
- Kinga imara ya ujumbe: hatari za kupinda ujumbe kama `Content-Length` zenye mgongano, uwiano wa `Transfer-Encoding` na `Content-Length`, na obs-fold zote zitatikizwa.
- JSON chaguzi: `sonic-rs` huingizwa tu wakati sifa ya `json` imeandikishwa, kusanisha wa chanzuri halina utegemezi wa JSON.

## Kuanzisha Haraka

Mifano zifuatazo inalingana na `examples/req_basic.rs`, hufungua huduma ya kubaki hai kwenye mabackend ya uaminifu, kisha kuonyesha kwa mpangilio middleware ya mjaribio tena, middleware ya kichwa cha ushahidi, `get`/`post` ya ki-mstari na `into_buf`.

```rust
//! Onyesho la HTTP/1.1 linalofanya kazi kwenye mabackend ya uaminifu.
//!
//! Programu kwanza hufungua huduma ya kubaki hai ndani ya mchakato, ikikata adimu jibu la kwanza ili middleware ya mjaribio tena iwe na kazi,
//! kisha hutuma ombi tofauti tofauti kwa mteja wenye aina na kazi rahisi za ki-mstari.
//! Hakuna soketi halisi inayoguswa wakati wote, hivyo inaweza kumaliza papo hapo kwenye jukwaa lolote.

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

/// Idadi ya juu ya baiti huduma inayoweza kusoma mara moja.
const READ_CHUNK: usize = 4096;

/// Mwili wa jibu huduma hutaratiza baada ya muunganisho wa kawaida.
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

    // Ombi la kwanza linakutana na jibu lililotikwa, middleware ya mjaribio tena inafungua muunganisho mpya kisha inafanikiwa.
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

    // Middleware ya kichwa huingiza sehemu moja kwenye ombi la kawaida.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Njia rahisi hutumia mteja wa chanzuri wa ki-mstari.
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

    // Kujenga middleware ni thamani ya kawaida; mstari huu huonyesha tu kwamba thamani ya kichwa inaweza kujengwa bila kubadilisha mteja.
    let _mid = header_mid("x-example", "value");
  });
}

/// Kuendelea kusoma baiti zaidi kuandika kwenye `buf`, inarudisha `false` ukaribu wa vitu vya kuingiza.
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

/// Kusoma kichwa cha ombi na kutaratisha urefu wake.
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

/// Huduma ombi la kubaki hai; jibu la kwanza linatikwa kwa kusudia.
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

## Vitambo vya Sifa

Chanzuri hakifutii utegemezi wowote wa chaguzi.

- `json`: Huandikisha usimbaji na kutambua kwa `sonic-rs`, hufanya kuongezeka `.json_body()`, `Response::json()` na `DefaultResponse::json()`.
- `tls`: Huandikisha `hio_tls` na `rustls`, hufanya kuongezeka HTTPS, kujadiliwa la ALPN na `ClientBuilder::with_tls_cfg`.
- `ktls`: Juu ya `tls` huhesabu tabaka la rekodi za TLS kwenye kiini cha Linux, baada ya msukumo muunganisho hataji hali ya TLS ya mtumiaji; kama kiini hakuna moduli ya `tls` iliyopakwa, inajirudi kwenye hali ya mtumiaji kiotomatiki.

Andika katika vitengwa vya `Cargo.toml` kama inavyohitajika, kama vile kuandikisha JSON na TLS pamoja: `features = ["json", "tls"]`.

## Mteja

`ClientBuilder::new(driver)` hupokea mtelemeko mmoja, baada ya kujenga hutoa `Client` anayeweza kusanishwa. Kusanisha huongeza hesabu ya rejea mara moja tu, vidhibu vyote vinagawana mkusanyiko wa miunganisho, mchambuzi na muundo wa TLS.

Muundo wa kawaida:

- `with_timeout(Duration)`: Muda wa chanzuri wa ombi lote, `.timeout()` inaweza kugeuzwa kwa ombi lolote.
- `with_pool_cfg(PoolCfg)`: Kikomo cha miunganisho ya kupumzika kwa kila tovuti na kwa jumla, muda wa kubaki hai wa kupumzika.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` au `H2PriorKnowledge`.
- `with_default_header(name, value)`: Huongezwa kwenye ombi linapokosa sehemu hii.
- `with_max_redirect(u32)`: Chanzuri ni 5; ikiwa imeandikishwa 0, mwingizi haifuatiiwi.
- `with_resolver(Resolver)`: Huweka badala ya mchambuzi wa DNS wa chanzuri.
- `with_clock(Rc<dyn Clock>)`: Huweka badala ya saa inayotumika kwa tamshi ya kupumzika, katika majaribio ya uaminifu hupita mtelemeko uliosimuliwa.
- `with_tls_cfg(ClientConfig)`: Hutumia muundo wa rustls ulioundwa na aliyeitaka; wakati wa kushika inabaki kugeuza `alpn_protocols` na kuandikisha kutambua siri za mtiririko.
- `with_root_cert(der)`: Huongeza mwako wa imani wa DER mmoja kwenye muundo wa chanzuri.

Seti ya vichati vya chanzuri ya muundo wa TLS ni tupu, HTTPS inahitaji mwelekeo wa mwako wa imani au muundo kamili, kwa upande mwingine msukumo utashindwa kwa sababu cheti cha huduma hakitajiridhishwa.

```rust
// system_root_li() huchota kumbukumbu ya cheti za jukwaa, inataratisha orodha ya CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Pia unaweza kuita tu .with_root_cert(der) kuongeza mwako wa imani mmoja.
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

`Client` hutoa `get`, `post`, `put`, `delete`, `head` na `request(method, url)`. Vito vya `RequestBuilder` vyote vina mnyororo:

- `header(name, value)`: Huingiza sehemu, jina huwekwa chati ndogo zote.
- `body_buf(impl IoBuf)`: Huchana nakili ya awali inayonekana kwenye kiini.
- `body_local(LocalBuf)`: Huhesabu kiini chochote moja kwa moja, hakina nakili zaidi.
- `body_file(file, offset, len)`: Inatumia sehemu ya faili kama mwili wa ombi.
- `timeout(Duration)`: Hubeba muda wa ombi hili.
- `json_body(&T)`: Inapanga JSON na kuweka aina ya maudhui.
- `send()`: Hutuma kwa njia ya mlolongo wa chanzuri.
- `send_with(mid)`: Huzunguka tabaka lingine la middleware nje ya `Client::execute`.
- `into_request()`: Huchambua tu URL na kutaratisha `Request`, kwa ajili ya mchanganyiko wa huduma maalum.

`Response` inaonyesha:

- `status()`: `StatusCode`, yenye `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` na `is_informational()`.
- `header(name)`: Inatafuta sehemu ya kwanza kulingana na jina, haijulani herufu na nyembamba.
- `header_li()`: Inarudisha machoni ya sehemu zote kwa mpangilio wa mstari.
- `chunk_managed()`: Inarudisha sehemu inayofuata ya `LocalBuf`, inarudisha `None` ukaribu.
- `into_buf()`: Inaunganisha mwili uliosalia wa jibu kwenye `LocalBuf` moja.
- `json::<T>()`: Inatambua mwili uliosalia wa jibu kuwa JSON.

Aina za mwili wa ombi na kodi ya hali ni `Body`, `Method`, `StatusCode` na `HeaderPair`; `Method::custom` huchunguza mbinu maalum kulingana na muundo wa token wa RFC 9110.

## Middleware

Middleware hutegemea `AsyncFn`: huduma ni `AsyncFn(Request) -> Result<Response>` yoyote, middleware ni `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` huunganisha viwili, `Middleware` huzunguka matokeo ya mchanganyiko, mnyororo wote haina msambazaji wa utendaji.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Middleware inayohitaji kuhifadhi muundo hutumia `Mid`: njia yake ya `run` hufanya huduma ya ndani kama kipi chakijenzi, hivyo kazi za msaidizi hawahi hitaji kuita aina maalum ya huduma, bado ziko tayari kabisa za utegemezi.

- `retry_mid(RetryCfg)`: Inajaribu tena tu mbinu za idempotent; chanzuri ni mjaribio mawili. `RetryCfg` hutumia `with_max_retry`, `with_delay`, `with_backoff` na `with_retry_if`, ukaguzi wa ndani hufunika `UnexpectedEof`, marejesho ya muunganisho, ukatili na muda umeisha. Ombi lenye mwili usioweza kurejeshwa (kama faili lililofunguliwa) halijaribiwi tena.
- `timeout_mid(Duration)`: Muda wa jaribio moja, ikiwa muda umeisha inarudisha `ReqError::Timeout`.
- `header_mid(name, value)`: Huingizwa ikiwa sehemu hii haijapati.
- `bearer_auth_mid(token)`: Huingiza `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` huunganya middleware ya asili ya `AsyncFn`, `Middleware::with_mid` huunganya kizinduisho cha `Mid`, viwili huweza kuchanganyika kwa mnyororo.

## Mteja wa Chanzuri wa Ki-mstari

`install_default_client(client)` huhifadhi mteja maalum kwenye ki-mstari cha sasa, `clear_default_client()` hukuta. Baadae unaweza kuita vito vya bure moja kwa moja, bila kuwa na mteja wazi:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Vito vya bure vina `get`, `post`, `put`, `delete`, `head` na `request(method, url)`, vinataratisha `DefaultRequestBuilder`, baada ya kutuma unapata `DefaultResponse`. Nafasi ya chanzuri huhifadhiwa kwa `thread_local! { LazyCell<RefCell<Option<...>>> }`, haiundwi isipokuwa inatumika.

Njia rahisi hii inahitaji kukata aina maalum ya mtelemeko, hivyo kila itakipokea inapaka futcha ya ndani; `Client` yenye aina na mlolongo mzima wa middleware hubaki bila kupakia. Mteja ukishakuhifadhi kutuma inarudisha `ReqError::NoDefaultClient`.

## Kurejesha Miunganisho na Kujadiliwa la Protokoli

Miunganisho ya HTTP/1.1 inawekwa kwenye `ConnPool` kulingana na tovuti. Mwili wa jibu umeondolewa na `keep-alive` bado ni thabiti, mkopa unarejeshwa mkusanyikoni kwa `mark_reusable`; miunganisho iliyouzwa mapema, makosa ya protokoli au muda umeisha inafungwa moja kwa moja. Hukuti ya urejeshaji ya 1 Hz kwenye mkamilishi huondoa miunganisho ya kupumzika iliyopita muda, `Client::idle_conn_cnt()` na `idle_site_cnt()` zinaweza kuangalia hali ya mkusanyiko.

Miunganisho ya HTTP/2 inahifadhiwa kwenye ramani ya kiini kimoja kulingana na tovuti, ombi nyingi kwenye muunganisho mmoja kila moja ina `H2Stream` yake ya kupelekana. Baada ya muunganisho kupokea `GOAWAY`, msamba umejishindwa au kufungwa, utafutaji unaofuata unamvuta na kuanzisha upya kama inavyohitajika; ramani ina kikomo cha tovuti, kizivyo inavuta kwanza miunganisho isiyotumika.

Kuchagua protokoli:

- Data isiyoimbwa na `H2PriorKnowledge`: Gawanya `TcpStream` moja kwa moja, tuma maarifa ya awali ya HTTP/2.
- Data isiyoimbwa na mbinu nyingine: Tumia HTTP/1.1.
- TLS: Baada ya msukumo soma ALPN; ikiwa imejadiliwa `h2` gawanya mtiririko wa TLS kuingia HTTP/2, kwa upande mwingine tumia HTTP/1.1.

Ikiwa majina ya URL ni IPv4 au IPv6 moja kwa moja, unaunganisha moja kwa moja bila kutuma utafutaji wa DNS; majina mengine hulengwa kwa RFC 8305 Happy Eyeballs v2: utafutaji wa AAAA na A pamoja, mpangilio wa mwingiliano kwa familia, kila 250 milisekunde anza muunganisho unaofuata, wa kwanza kufanikiwa anashinda na wengine waghairi. Utaratibu wa familia moja kushindwa au kupuuza hautang'atua familia nyingine.

Mwingizi wa chanzuri ni hadi hatua 5, inaruhusu 301, 302, 303, 307, 308. Ombi lisilo idempotent la 303 na 301/302 hubadilishwe `GET` na mwili wa ombi uondolewe, pamoja na sehemu zinazoelezea mwili huo zikafutwe; 307/308 hubaki mbinu na mwili wa ombi unaweza kurejeshwa, ikiwa haiwezi kurejeshwa jibu linataratishwa kama ilivyotoka. `Location` ya kimwendo inachanganyikiwa kulingana na RFC 3986, marejeleo ya kina sehemu kama `#fragment` hubaki njia ya sasa na mstari wa utafutaji, mwingizi wa kuzunguka chanzo hufuta `authorization`, `cookie`, `proxy-authorization` na sehemu ya `host` ya zamani. Hatua zikikamilika inataratisha `ReqError::TooManyRedirect`; `with_max_redirect` ikikuwa 0 haifuatwi, jibu la `3xx` linataratishwa moja kwa moja.

## Muundo wa Moduli

- `src/client.rs`: Mteja, mjenzi, ombi na jibu, mteja wa chanzuri na usambazaji wa protokoli.
- `src/mid.rs`: Middleware ya `AsyncFn`, `Next`, `pipe`, `Middleware` na mjaribio tena, muda umeisha, uingizaji wa kichwa.
- `src/auth.rs`: Uchambuzi wa URL na msingi wa 24 baiti za ndani.
- `src/pool.rs`: Mkusanyiko wa miunganisho ya kupumzika uliokuwa kulingana na tovuti na jumla na hukuti za urejeshaji.
- `src/h1.rs`: Ukaguzi wa ujumbe wa HTTP/1.1, uchambuzi wa kichwa, kutambua sehemu na usimbaji wa ombi.
- `src/hpack.rs`: Jedwali la kimastari la RFC 7541, usimbaji na kutambua kwa Huffman ya maadili na jedwali la kinachobadilika la 4 KB.
- `src/h2.rs`: Usimbaji na kutambua kwa fremu za RFC 9113, udhibiti wa mtiririko wa pande mbili, mashine ya hali ya mtiririko na mlango wa muunganisho.
- `src/error.rs`: `ReqError` moja kwa moja, makosa ya utegemezi hushuhudhiwa kwa wazi.
- `tests/client.rs`: Mifano ya nchi hadi nchi ya HTTP/1.1, HTTP/2, upakiaji wa faili, mwingizi, JSON, middleware, mteja wa chanzuri na TLS.
- `tests/h2.rs`: Mifano ya mrejesho ya usimbaji na kutambua kwa HPACK, mashine ya hali ya fremu, udhibiti wa mtiririko, ughairi na kuelimishwa.
- `tests/miri_mem.rs`: Ughairi, mjaribio tena wa nusu-kitongo, ughairi wa mtiririko mia, urejeshaji hadi sifuri na ukaguzi wa msongamano wa miunganisho elfu.

## Majaribio

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Sehemu ya uigaji ya `tests/miri_mem.rs` inafanyika chini ya Tree Borrows ya Miri na ukaguzi imara wa chanzo; sehemu ya mzunguko halisi kwenye Linux na macOS huunda miunganisho elfu ya kubaki hai, huchapisha `ktls_cnt`, `user_tls_size`, `rss_delta_kb` na `kb_per_conn`, na kuchunguza idadi ya maelezo kutoka hadi mwanzo. Linux ikikuwa `ktls` umeandikishwa na kiini kilichopakia moduli ya `tls`, `ktls_cnt` inapaswa kuwa 1000, `user_tls_size` inapaswa kuwa 0; kinyamchi inajirudi kwenye TLS ya hali ya mtumiaji, kila muunganisho unatumia chini ya 2 KB.
