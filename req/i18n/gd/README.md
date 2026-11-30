[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Clìant HTTP stèidh-eadarlinn aig hio.

Tha e a' cur URL, poball cheanglaichean, teacsaidean HTTP/1.1, ioma-phasaidh HTTP/2, HPACK, DNS, TLS is JSON ann an aon èideadh, ach tha gach pàirt neo-eisimeileach: tha gach ceangal a' buntainn ri aon chrìoch a-mhàin, tha staid fo stiùir `Rc`, `RefCell` is `Cell`, chan eil sgrìoban no gnìomhan atomach air an t-slighe theth.

Faodaidh an ìre àrd `get`, `post` is `.await` a sgrìobhadh mar a nì clìant cumanta; tha an ìre shìos fhathast a' reusanachadh a' phoball aon chrìoich is ceanglaichean ioma-phasaidh; bidh an t-eadar-sreath a' cleachdadh `AsyncFn` Rust 2024 airson cruthachadh, tha an slabhraidh gu lèir air a monomorphachadh aig àm co-dhèanta, chan eil `Box<dyn ...>` ga chruthachadh.

## Prìomh fheartan

- Aon chrìoch gun sgrìoban: tha an t-seirbheis cheanglaichean, clàr sreathan is uinneagan srutha uile air an dealbhadh a rèir dligheis an eadarlinn, chan eil iad air an roinn eadar chrìochan.
- Reusanachadh ceanglaichean: tha ceanglaichean falamh HTTP/1.1 air an toirt air ais a rèir làraich, aon uair 's gu bheil freagairt `keep-alive` air a fhalamhachadh bidh iad air ais san t-seirbheis gu fèin-ghnìomhach; tha ceanglaichean HTTP/2 a' fuireach a rèir làraich is air an reusanachadh.
- Comh-sgrìobhadh protocol fèin-ghnìomhach: a' toirt `h2` is `http/1.1` gu TLS a rèir `AlpnPolicy`, a-rèir `alpn_protocol` tagh ceangal ioma-phasaidh no ceangal teacsaidean a chionn a' cheangail-dàimh; faodaidh "eòlas roimhe" HTTP/2 a bhith air a chleachdadh gu dìreach fo theacsa glan.
- Gun choipean a' cur suas: `.body_file(file, offset, len)` a' dol tro `send_file` air ceangal glan no ceangal far a bheil an cridhe a' dèanamh; air TLS staid-shiubhail, a' tilleadh gu leughadh/sgrìobhadh crioptach gu fèin-ghnìomhach, cha tèid dìon nan eachdraidhean a sheachnadh gu bràth.
- Gun choipean a' faighinn: `chunk_managed` HTTP/2 a' toirt air ais blacaichean frèim pobaill gu dìreach; HTTP/1.1 a' copadh cùl-phàirt bho uinneag-lughdadh a' cheangail is ga thilleadh sa bhad.
- Eadar-sreath monomorphaichte: `AsyncFn`, `Next`, `pipe` is `Middleware` a' dèanamh tiùb gun bhogsa, atharrachadh, fad-dhùil is ceàrnag-fosglaidh uile a' gabhail a-steach aig àm co-dhèanta.
- Dìon teacsaidean teann: cunntas `Content-Length` a' bannachd, `Transfer-Encoding` is `Content-Length` a' coimhead còmhla, obs-fold is bacadh iarrtasan – thèid gach cunnart dhiubh a dhiùltadh.
- JSON taghaidh: chan eil `sonic-rs` a' tighinn a-steach ach a-mhàin nuair a bhios `json` air a chur an sàs, chan eil buairean JSON ann an co-dhèantachd àbhaisteach.

## Tòiseachadh luath

Tha an eisimpleir a leanas a' freagairt `examples/req_basic.rs`, a' cur air dòigh seirbheiseach fèin-shuidhichte air cùl-ùine mhochar, a' sealltainn eadar-sreath atharrachaidh, eadar-sreath ceàrnag-fosglaidh, `get`/`post` stèidh-eadarlinn is `into_buf` ann an òrdugh.

```rust
//! Sealladh HTTP/1.1 a' ruith air cùl-fhond mhochar cinnteach.
//!
//! Bidh an prògram a' cur air dòigh seirbheiseach keep-alive taobh a-staigh a' phròiseis, a' gearradh a' chiad fhreagairt gu fo-sheirbh airson gun bi obair aig an t-eadar-sreath atharrachaidh,
//! An uair sin a' cur iarrtasan tro chleamhnaiche le seòrsa is tro ghnàth-ghnìomhan cothromach stèidh-eadarlinn.
//! Cha b' eil an co-dhiugh a' bualadh seòrsa sam bith fìor, mar sin a' crìochnachadh sa bhad air gach loidhne-siostaim.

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

/// An àireamh as motha de bhiatan ann an leughadh aon-tìm leis an t-seirbheiseach seallaidh.
const READ_CHUNK: usize = 4096;

/// Bodhaig fhreagairt a thilleas an seirbheiseach às deidh ceangal a bhith stèidhichte.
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

    // Tha a' chiad iarrtas a' bualadh freagairt gearrte; tha an t-eadar-sreath atharrachaidh a' fosgladh ceangal eile is a' soirbheachadh.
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

    // Tha an t-eadar-sreath ceàrnag a' cur raon a-steach do iarrtas àbhaisteach.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Tha an slighe chothromach a' cleachdadh cleamhaighe stèidh-eadarlinn àbhaisteach.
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

    // Chan eil togalach an eadar-sreath ach luach àbhaisteach; chan eil an loidhne seo ach a' sealltainn gun urrainn luach taice ceàrnag a bhith air a thogail gun a bhith a' cumail cleamhaighe.
    let _mid = header_mid("x-example", "value");
  });
}

/// Leugh barrachd biatan is sgrìobh iad do `buf`, a' tilleadh `false` nuair a bhios an cur-a-steach a' crìochnachadh.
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

/// Leugh ceàrnag-iarrtais aon is a' tilleadh a dh'fhaid.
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

/// Seirbheis iarrtasan fèin-shuidhichte; tha a' chiad fhreagairt air a ghearradh gu fo-sheirbh.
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

## Slighean fheart

Chan eil buairean taghaidh sam bith air an cur an sàs sa bhad.

- `json`: a' cur an sàs `sonic-rs` airson codachadh is dì-chodachadh, ag cur ris `.json_body()`, `Response::json()` is `DefaultResponse::json()`.
- `tls`: a' cur an sàs `hio_tls` is `rustls`, ag cur ris HTTPS, comh-sgrìobhadh ALPN is `ClientBuilder::with_tls_cfg`.
- `ktls`: os cùl `tls`, a' cur an t-ìre eachdraidhean TLS dhan chridhe Linux, chan eil ceangal a' gabhail staid TLS staid-shiubhail a-rèir a' cheangail-dàimh; ma chan eil modull `tls` air a luchdadh leis a' chridhe, a' tilleadh gu staid-shiubhail gu fèin-ghnìomhach.

Dùisg iad a rèir feum ann an buairean `Cargo.toml`, mar eisimpleir JSON is TLS aig an aon àm: `features = ["json", "tls"]`.

## Cleamhnaiche

`ClientBuilder::new(driver)` a' gabhail draibhear; aig a' chrìoch thògail gheibhear `Client` as urrainn ath-dhùblachadh. Chan eil an ath-dhùblachadh ach aon uair a' meudachadh cunntas iomraidh, tha gach clò a' roinn a' phoball cheanglaichean, an parsair is sònrachadh TLS.

Sònrachaidhean cumanta:

- `with_timeout(Duration)`: fad-dhùil àbhaisteach don iarrtas gu lèir; faodaidh `.timeout()` a chur air falbh a rèir iarrtais.
- `with_pool_cfg(PoolCfg)`: cuingeachadh as motha air ceanglaichean falamh a rèir làraich is air an t-siostam gu lèir, ùine beatha nan ceanglaichean falamh.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` no `H2PriorKnowledge`.
- `with_default_header(name, value)`: a' cur a-steach nuair a tha an raon a dhìth san iarrtas.
- `with_max_redirect(u32)`: àbhaisteach 5; nuair a thèid 0 a shuidheachadh, chan eil leantainn air ath-stiùir.
- `with_resolver(Resolver)`: a' cur an àite parsair DNS àbhaisteach.
- `with_clock(Rc<dyn Clock>)`: a' cur an àite an uaireagair a thathar a' cleachdadh airson stàinseanamaid fhalamh; ann an deuchainnean cinnteach, thoir draibhear mhochar a-steach.
- `with_tls_cfg(ClientConfig)`: a' cleachdadh sònrachadh rustls a thog an t-èisteachd; aig àm togail thèid `alpn_protocols` fhathast a dh'atharrachadh is clach-chaianean srutha fosgailte.
- `with_root_cert(der)`: a' cur àn-uisge DER a-steach don sònrachadh àbhaisteach.

Tha an t-seata fhorta stòr an sònrachaidh TLS àbhaisteach falamh; feumaidh HTTPS aisg-cleachdairean stòr no sònrachadh iomlan a thoirt gu soilleir, ma dh'fhaileas an ceangal-dàimh airson nach urrainn aisg-cleachdaire an t-seirbheiseach a dhearbhadh.

```rust
// Tha system_root_li() a' leughadh a' chatalog airgid a' phlatafoirm, a' tilleadh liosta de CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Faodaidh tu .with_root_cert(der) a ghairm a-mhàin gus aon aisg-cleachdaire a chur ris.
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

Tha `Client` a' toirt `get`, `post`, `put`, `delete`, `head` is `request(method, url)`. Tha gach dòigh `RequestBuilder` slabhraidh:

- `header(name, value)`: a' cur raon ris, tha ainmean air an tionndadh gu litreachan beaga.
- `body_buf(impl IoBuf)`: a' copadh an ro-rèir ri-fhaicsneach gu bodhaig chuimhne.
- `body_local(LocalBuf)`: a' seòladh bodhaig chuimhne gu dìreach, gun choipean.
- `body_file(file, offset, len)`: a' cleachdadh eadar-rèim fìle mar bhodhaig iarrtais.
- `timeout(Duration)`: a' cur air falbh fad-dhùil an iarrtais seo.
- `json_body(&T)`: a' cur an àite gu bodhaig JSON is a' suidheachadh seòrsa an t-ainmlich.
- `send()`: a' cur a-mach tro an t-siostam àbhaisteach.
- `send_with(mid)`: a' cuairteachadh eadar-sreath eile a-muigh `Client::execute`.
- `into_request()`: chan eil ach URL ga phàrsadh is `Request` ga thilleadh, freagairt don t-seirbheis dhut fhèin a thogail.

Tha `Response` a' nochdadh:

- `status()`: `StatusCode`, le `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` is `is_informational()`.
- `header(name)`: a' lorg a' chiad raon a rèir ainm, gun a bhith a' faireachdainn litir-mhòr no litir-bheag.
- `header_li()`: a' tilleadh sealladh air a h-uile raon ann an òrdugh-lìn.
- `chunk_managed()`: a' tilleadh an ath shuidhe de `LocalBuf`, a' tilleadh `None` aig a' chrìoch.
- `into_buf()`: a' cruinneachadh a' bhodhaig fhreagairt a th' air fhàgail ann an aon `LocalBuf`.
- `json::<T>()`: a' dhioghalachadh a' bhodhaig fhreagairt a th' air fhàgail gu JSON.

Is iad `Body`, `Method`, `StatusCode` is `HeaderPair` seòrsaichean bodhaig iarrtais is còd staid; bidh `Method::custom` a' dearbhadh dòighean sònraichte a rèir cainnt token RFC 9110.

## Eadar-sreath

Tha an t-eadar-sreath stèidhichte air `AsyncFn`: is e `AsyncFn(Request) -> Result<Response>` an t-seirbheis, is e `AsyncFn(Request, Next<&S>) -> Result<Response>` an t-eadar-sreath. Tha `pipe` a' cruinneachadh an dà, tha `Middleware` a' cur an toraidh air adhart, chan eil sgaoileadh dinamis air an t-slabhraidh gu lèir.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Airson eadar-sreath a bheir sàbhaladh sònrachaidh, cleachd `Mid`: tha an dòigh `run` a' gabhail an t-seirbheis a-staigh mar pharamadair ghinearaiche, mar sin chan fheum gnàth-ghnìomhan taice seòrsa sònraichte an t-seirbhis a ainmeachadh, fhathast gu tur monomorphaichte.

- `retry_mid(RetryCfg)`: chan eil ach dòighean idempotent air an atharrachadh; àbhaisteach atharrachadh dà uair. Bidh `RetryCfg` a' gabhail `with_max_retry`, `with_delay`, `with_backoff` is `with_retry_if`, tha ùghdarras a-staigh a' còmhdach `UnexpectedEof`, ath-shuidheachadh ceangail, caol-fìl is fad-dhùil. Chan eil iarrtas nach gabh a' bhodhaig fhreagairt a chur a-rithist (mar fhìle fosgaile) air atharrachadh.
- `timeout_mid(Duration)`: fad-dhùil aon ùine, a' tilleadh `ReqError::Timeout` nuair a bhios e a' sàbhadh.
- `header_mid(name, value)`: a' cur a-steach nuair a tha an raon a dhìth.
- `bearer_auth_mid(token)`: a' cur `authorization: Bearer <token>` a-steach.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

Tha `Middleware::with` a' ceangal eadar-sreath `AsyncFn` tùsail, tha `Middleware::with_mid` a' ceangal togalach `Mid`, faodar an dà a chruinneachadh gu mullach.

## Cleamhnaiche stèidh-eadarlinn àbhaisteach

`install_default_client(client)` a' cur cleamhnaiche sònraichte an sàs air an eadarlinn is làrach a th' ann, `clear_default_client()` a' glanadh. An uair sin faodaidh tu gnàth-ghnìomhan saora a ghairm gu dìreach, chan fheum cleamhnaiche a chumail gu soilleir:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Tha `get`, `post`, `put`, `delete`, `head` is `request(method, url)` nam gnàth-ghnìomhan saora, a' tilleadh `DefaultRequestBuilder`, a' faighinn `DefaultResponse` às deidh a chur. Tha an àite àbhaisteach air a shàbhaladh le `thread_local! { LazyCell<RefCell<Option<...>>> }`, chan eil e a' seilbh nuair nach eil e air a chleachdadh.

Tha an t-slighe chothromach seo a' feumachdainn seòrsa an draibhear a ghlanadh, mar sin a' cur aon bhogsa de fhutur ionadail aig gach gairm; tha `Client` le seòrsa agus an siostam eadar-sreath gu lèir a' cumail gun bhogsa. Cha b' eil cleamhnaiche stèidhte, a' tilleadh `ReqError::NoDefaultClient` aig cur a-mach.

## Reusanachadh ceanglaichean is comh-sgrìobhadh protocol

Ceanglaichean HTTP/1.1 air an cur a-steach don `ConnPool` a rèir làraich. Aon uair 's gu bheil bodhaig fhreagairt air falamhachadh gu tur is `keep-alive` deas, bidh an seòrsa a' dol air ais san t-seirbheis le `mark_reusable`; ceanglaichean air an dèiligeadh roimhe, mearachd protocol no fad-dhùil air an dùnadh gu dìreach. Bidh gach 1 Hz air an sgrùdair a' glanadh ceanglaichean falamh a dh'fhalbh, faodaidh `Client::idle_conn_cnt()`, `idle_site_cnt()` staid an t-seirbhis a shealltainn.

Ceanglaichean HTTP/2 air an sàbhaladh a rèir làraich ann am map aon chrìoich; iarrtasan eile air an aon cheangal a' cumail `H2Stream` eadar-dhealaichte gach aon. Às deidh `GOAWAY`, earrachd sruth no dùnadh, bidh an ath lorg a' toirt air falbh is ga ath-thogail a rèir feum; tha cuingeachadh làraich air an map, nuair a bhios e a' sàbhadh, bidh ceanglaichean nach eil rim faighinn air an toirt air falbh an toiseach.

Nuair a thathar a' taghadh protocol:

- Teacsa glan le `H2PriorKnowledge`: a' briseadh `TcpStream` gu dìreach, a' cur "eòlas roimhe" HTTP/2.
- Teacsa glan le pòla eile: cleachd HTTP/1.1.
- TLS: a-rèir a' cheangail-dàimh, leugh ALPN; ma gheibhear `h2`, bris sruth TLS a-steach do HTTP/2, ma dh'fhaileas cleachd HTTP/1.1.

Nuair a tha òstachd an URL na shuidheachadh IPv4 no IPv6, ceangal gu dìreach, gun lorg DNS; airson òstachdan eile, dealaich a rèir Happy Eyeballs v2 RFC 8305: lorg AAAA is A ann an t-àite, cruinnich a rèir gin, tog an ath cheangal gach 250 ms, buannachas a' chiad fhear soirbheachail is cealaich nan tagra eile. Ma dh'fhaileas lorg gin, chan eil e a' gabhail a' chin eile.

Ath-stiùir àbhaisteach, 5 leap ann am farsaing; taic ri 301, 302, 303, 307, 308. Iarrtasan neo-idempotent air 303 is 301/302 air an tionndadh gu `GET` is bodhaig an iarrtais air a chall, a' toirt air falbh cuideachd raon a' mion-sgrùdadh air a' bhodhaig sin; bidh 307/308 a' cumail a' dhòigh is bodhaig iarrtais rim cur a-rithist, ma chan urrainn a chur a-rithist, tilleadh an fhreagairt mar a bha i. `Location` choimeasach air a chruinneachadh a rèir RFC 3986, taghadh bloigh `#fragment` a-mhàin a' cumail an t-seòladh is an sreang-lorg, leap eadar ginearan a' toirt air falbh `authorization`, `cookie`, `proxy-authorization` is `host` a bh' ann roimhe. Nuair a bhios na leap air an cleachdadh, a' tilleadh `ReqError::TooManyRedirect`; nuair a tha `with_max_redirect` air 0 a shuidheachadh, chan eil leantainn, a' tilleadh freagairt `3xx` gu dìreach.

## Structar modull

- `src/client.rs`: cleamhnaiche, togalach, iarrtasan is freagairtean, cleamhnaiche àbhaisteach is ro-innse protocol.
- `src/mid.rs`: eadar-sreath `AsyncFn`, `Next`, `pipe`, `Middleware` is atharrachadh, fad-dhùil, cead a-steach ceàrnag.
- `src/auth.rs`: pàrsadh URL is àrd-ùdar 24 bhàth sgeama.
- `src/pool.rs`: t-seirbheis cheanglaichean falamh fo stiùir làraich is iomlan, is hoca glanaidh.
- `src/h1.rs`: sgrùdadh teacsaidean HTTP/1.1, pàrsadh ceàrnagan, dhioghalachadh bloighean is codachadh iarrtasan.
- `src/hpack.rs`: clàr stèidhichte RFC 7541, codachadh/dhioghalachadh Huffman àbhaisteach is clàr dinamis 4 KB.
- `src/h2.rs`: codachadh/dhioghalachadh frèam RFC 9113, smachd srutha dà-dhàimh, inneal staid sreath is àrd-chumhachd ceangail.
- `src/error.rs`: `ReqError` aon, a' cur mearachdan buairean air adhart gu soilleir.
- `tests/client.rs`: cùisean deireadh gu deireadh air HTTP/1.1, HTTP/2, cur fìle suas, ath-stiùir, JSON, eadar-sreath, cleamhnaiche àbhaisteach is TLS.
- `tests/h2.rs`: cùisean atharrachaidh air codachadh/dhioghalachadh HPACK, inneal staid frèim, smachd srutha, cealachadh is cuairt.
- `tests/miri_mem.rs`: cealachadh, atharrachadh leth-phacaid, cealachadh dà cheud sreath, glanadh air 0 is deuchainn dùmhlachd mìle cheangal.

## Deuchainnean

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Tha pàirt mhochar `tests/miri_mem.rs` a' ruith fo Tree Borrows is dearbhadh tùis teann Miri; tha pàirt fhìor an loopback a' togail mìle ceangal fèin-shuidhichte air Linux is macOS, a' clò-adharc `ktls_cnt`, `user_tls_size`, `rss_delta_kb` is `kb_per_conn`, is a' dearbhadh gun till a' chunntas lorgairean chun an toiseach. Nuair a tha `ktls` air a chur an sàs air Linux is modull `tls` air a luchdadh leis a' chridhe, bu chòir `ktls_cnt` a bhith 1000, `user_tls_size` 0; ma dh'fhaileas, tilleadh do TLS staid-shiubhail, nas lugha na 2 KB gach ceangal.
