[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Cliant HTTP áitiúil tráite de hio.

Cuardaíonn sé URL le pocain cheangail, pacáistí HTTP/1.1, iolrú bealaí HTTP/2, HPACK, DNS, TLS agus JSON sa chéad chiseal, ach tá gach codán neamhspleách óna chéile: tá gach ceangal saor in aisce do chró amháin amháin, agus bhailítear stádas le `Rc`, `RefCell` agus `Cell`; níl sloc ná oibríochtaí adamhaí ar an gconair tábach.

Is féidir leis an gciseal uachtarach a scríobh `get`, `post` agus `.await` mar a dhang airíonn seirbhíseanna coitianta, ach athúsáideann an gciseal íochtarach fós an póca ceangail aonchoí agus ceangail iolrú bealaí; déantar iarmheán a chomhcheangal le `AsyncFn` ó Rust 2024, agus monamorfítear an slabhra iomlán ag an am cóimeála, gan `Box<dyn ...>` a ghineadh.

## Príomhthréithe

- Aon-chroí gan sloc: tá pocain cheangail, tábla sreang agus fuinneog sreafa modelaithe de réir úinéis thráite, gan iad a roinnt idir chróin.
- Athúsáid ceangail: athbhailítear ceangail HTTP/1.1 inéagair de réir suímh, agus cuirtear isteach sa phóca go huathoibríoch i ndiaidh `keep-alive` freagra a dréanadh; tá ceangail HTTP/2 bunaithe de réir suímh agus á n-athúsáid.
- Comhar ginearálta uathoibríoch: cuireann TLS `h2` agus `http/1.1` ar fáil de réir `AlpnPolicy`; roghnaítear iolrú bealaí nó pacáiste-ceangal de réir `alpn_protocol` i ndiaidh na lámhdháile; is féidir HTTP/2 a úsáid go díreach le aitheantas roimh aghaidh ar an bpleáin.
- Uaslódáil gan cóipeáil: téann `.body_file(file, offset, len)` trí `send_file` ar cheangal gan criptiú nó ar cheangal díghlasáilte ón ngnúth; ar TLS stáit-úsáideora, tiontaíonn sé go huathoibríoch ar léamh/dhátá criptithe, agus ní éaceálfar cosaint taifid ar chor ar bith.
- Glacadh gan cóipeáil: ní bhainíonn `chunk_managed` HTTP/2 ach aon chodán fráma pócaistithe; aistríonn HTTP/1.1 cóip amháin ón bhfuinneog léim ceangail agus cuireann sé an fuinneog ar ais go díreach.
- Iarmheán monamorfach: déanann `AsyncFn`, `Next`, `pipe` agus `Middleware` phíobáil gan clabhsáigh, agus innlíneáiltear athbhearta, amaisiú agus ceangal gléasúcháin ag an am cóimeála.
- Cosaint dhocht ar phacáistí: cónflict `Content-Length`, `Transfer-Encoding` in éineacht le `Content-Length`, ríoga obs-fold agus rioscaí cínití pacáistí eile glacadh go léir.
- JSON roghnach: ní chuirtear `sonic-rs` isteach ach nuair a bhíonn gné `json` cruthaithe, gan bhunábhar JSON ar an gcothromú réamhshocraithe.

## Tosaigh Go Luath

Oiread `examples/req_basic.rs` an sampla seo; déanann sé freagróir cothaith a thosú ar chúl-bhaile móide imighitheach, agus taispeánann sé iarmheán athbhearta, iarmheán ceangail gléasúcháin, `get`/`post` áitiúil tráite agus `into_buf` as chéile.

```rust
//! Taispeántas HTTP/1.1 ar chúl-bhaile móide imighitheach.
//!
//! Tosann an ríomhchlár ar fhreagróir cothaith istigh sa phróiseas, gearrann sé an chéad fhreagra go ciníoch ionas go mbeadh oibre ar an iarmheán athbhearta a dhéanamh,
//! ansin cuirtear iarrataí as a chéile trí chliant seicthe agus trí fheidhmeanna áisiúla áitiúla tráite.
//! Ní théann sé le soicéad dearfach ar aon nós, mar sin féadfaidh sé rith láithreach ar aon phlátafóirm.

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

/// Is í an uimh mheasta is mó de shreang a léann an tseirbhéil taispeána ar aghaidh amháin.
const READ_CHUNK: usize = 4096;

/// Comhtháth freagra a fhaigheann an t-úsáideoir ón seirbhéil nuair atá an ceangal ag obair go ceart.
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

    // Tagann an chéad iarratas ar fhreagra gearrtha; osclaíonn an t-iarmheán athbhriathráil ceangal nua agus rithíonn sé go rithiúil.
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

    // Ionsaíonn an t-iarmheán ceangail réimse amháin isteach in iarratas gnáth.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Úsáidtear an chliant réamhshocraithe áitiúil tráite ar an mbealach áisiúil.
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

    // Níl tógán an iarmhain ach luach gnáth; ní dhéanann an líne seo ach taispeáint go bhféadfaí luach cabhrach ceangail a thógáil gan cliant a bheith in áireamh.
    let _mid = header_mid("x-example", "value");
  });
}

/// Lean ar aghaidh ag léamh níos mó bíteanna isteach i `buf`; faigheann tú `false` nuair a bhíonn an t-ionsrád críochnaithe.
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

/// Léigh ceangal iarrata amháin agus faigh a fhaid.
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

/// Freagair iarratas cothaith; gearrta an chéad fhreagra go ciníoch.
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

## Roghanna Cainta

Níl aon spleáchas roghnach cruthaithe ar an réamhshocrú.

- `json`: cruthaíonn sé eancadú/díeancadú `sonic-rs`, agus cuireann sé `.json_body()`, `Response::json()` agus `DefaultResponse::json()` leis.
- `tls`: cruthaíonn sé `hio_tls` agus `rustls`, agus cuireann sé HTTPS, comhar ALPN agus `ClientBuilder::with_tls_cfg` leis.
- `ktls`: ar dheigh `tls`, seolann sé an sraith taifid TLS don ghnúth Linux; i ndiaidh na lámhdháile ní úsáideann an ceangal stáid TLS stáit-úsáideora a thuilleadh; nuair nach bhfuil an módúl `tls` lódáilte ag an ngnúth, athraíonn sé go huathoibríoch ar stáid-úsáideora.

Osclaítear i gcuid na n-ábhar spionta i `Cargo.toml` de réir riachtanas, mar shampla JSON agus TLS ag an am céanna: `features = ["json", "tls"]`.

## Cliant

Ghlacann `ClientBuilder::new(driver)` tiománaí; tar éis cothromú, faightear `Client` a ghrádófar. Ní mhéadaíonn grádú ach comhairimh aonair, agus roinneann gach lámhán an póca ceangail, an parséalaí agus an chomhláthas TLS.

Comhláthais ghinearálta:

- `with_timeout(Duration)`: teorainn réamhshocraithe don iarratas iomlán; is féidir le `.timeout()` a athrú faoi iarratas ar leith.
- `with_pool_cfg(PoolCfg)`: teorainneacha ceangail inéagair in aghaidh an suímh agus go huilíoch, agus am beatha ceangail inéagair.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` nó `H2PriorKnowledge`.
- `with_default_header(name, value)`: ionsaítear an réimse nuair atá iarratas gan é.
- `with_max_redirect(u32)`: 5 ar an réamhshocrú; nuair a chuirtear 0, ní leanfar atáthruithe.
- `with_resolver(Resolver)`: cuir ann parséalaí DNS eile in ionad an cheann réamhshocraithe.
- `with_clock(Rc<dyn Clock>)`: cuir ann cloc eile in ionad na cloe a úsáidtear do stampanna ama inéagair; i ngnáth imíochta, cuir isteach tiománaí móide.
- `with_tls_cfg(ClientConfig)`: úsáideann sé comhláthas rustls a thógann an glaoigh; ar an am cothromaithe, athraítear `alpn_protocols` fós agus níl ach earráid eochracha sreafa cruthaithe.
- `with_root_cert(der)`: cuirtear bosca muiníne DER leis an gcomhláthas réamhshocraithe.

Tá tacar deichreatach an chomhláthais TLS réamhshocraithe folamh; caithfidh HTTPS muinín a chur in iúl nó comhláthas iomlán, ar a mhícheann nach ríthíonn an lámhdháil mar gheall ar dhífhostú teiste an tseirbhéil.

```rust
// Léann system_root_li() eangaí teasta na plátafórma, agus faigheann tú liosta de CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Is féidir leat ach .with_root_cert(der) a ghlaoigh chun bosca muiníne amháin a chur leis.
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

Cuireann `Client` `get`, `post`, `put`, `delete`, `head` agus `request(method, url)` ar fáil. Tá feidhmeanna `RequestBuilder` go léir slabhrach:

- `header(name, value)`: cuirtear réimse leis, agus déantar an t-ainm i n-íocair.
- `body_buf(impl IoBuf)`: aistrítear réamhchodán inléir chuig comhtháth ar an gcuimhne.
- `body_local(LocalBuf)`: seoltar an comhtháth ar an gcuimhne go díreach, gan aistriú.
- `body_file(file, offset, len)`: úsáidtear eatramh comhaid mar chomhtháth an iarratais.
- `timeout(Duration)`: athraíonn sé teorainn an iarratais seo.
- `json_body(&T)`: séasálann sé mar chomhtháth JSON agus socraíonn sé an cineál ábhair.
- `send()`: seolann sé ar an bpiothach réamhshocraithe.
- `send_with(mid)`: cuanann iarmheán eile lasmuigh de `Client::execute`.
- `into_request()`: parsálann sé an URL amháin agus faigheann tú `Request`, chun comhcheangal seirbhísí saincheaptha a éascú.

Nochtar ag `Response`:

- `status()`: `StatusCode`, le `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` agus `is_informational()`.
- `header(name)`: lorgaíonn sé an chéad réimse de réir ainm, gan aird ar íos agus uachtar.
- `header_li()`: faigheann tú léaráid ar gach réimse i dtréithe an líne.
- `chunk_managed()`: faigheann tú an chodán `LocalBuf` eile, agus faigheann tú `None` ag an deireadh.
- `into_buf()`: cruannaítear an chomhtháth fhreagra atá fágtha i `LocalBuf` amháin.
- `json::<T>()`: dhíchrioptaíonn sé an chomhtháth fhreagra atá fágtha mar JSON.

Tá cineálacha comhtháth iarratais agus códanna stádais mar `Body`, `Method`, `StatusCode` agus `HeaderPair`; déanfaidh `Method::custom` seiceáil chúnaithe saincheaptha de réir sintéise token RFC 9110.

## Iarmheán

Tá an iarmheán bunaithe ar `AsyncFn`: is é an seirbhís aon `AsyncFn(Request) -> Result<Response>`, agus is é an iarmheán `AsyncFn(Request, Next<&S>) -> Result<Response>`. Chuanghlaíonn `pipe` an dá rud, agus cuanann `Middleware` an toradh comhcheangailte go leanúnach; níl aon dháileadh dinimiciúil ar an slabhra iomlán.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Úsáideann iarmhain a theastaíonn comhláthas a stóradh `Mid`: déanann a mhodh `run` an tseirbhís inmheánach a bheith ina pharaiméad ghinearálta, mar sin ní gá do fheidhmeanna cabhracha cineál seirbhíse shonracha a ainmniú, agus fanann sé iomlán monamorfach.

- `retry_mid(RetryCfg)`: athbheartaíonn sé modhanna chumhdaigh amháin; athbheartaítear dhá uair ar an réamhshocrú. Tacaíonn `RetryCfg` le `with_max_retry`, `with_delay`, `with_backoff` agus `with_retry_if`; tá rangaíocht bhunaithe ann a dhúnann `UnexpectedEof`, athshocraíocht cheangail, píobáil briste agus amaisiú. Ní athbheartaítear iarratas nach féidir a athchruthú a chomhtháth freagra (mar shampla comhad oscailte).
- `timeout_mid(Duration)`: teorainn do iarracht amháin; faigheann tú `ReqError::Timeout` má tá amaisiú ann.
- `header_mid(name, value)`: ionsaítear an réimse nuair atá iarratas gan é.
- `bearer_auth_mid(token)`: ionsaíonn sé `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

Nascann `Middleware::with` iarmheán `AsyncFn` amhach, agus nascann `Middleware::with_mid` tógán `Mid`; is féidir leibh iad a chomhcheangal i slabhra ilroinnte.

## Cliant Réamhshocraithe Áitiúil Tráite

Cuirtear cliant saini isteach ar an ngréasán reatha le `install_default_client(client)`, agus scriostar le `clear_default_client()`. Ansin is féidir leat feidhmeanna saora a ghlaoigh go díreach, gan gá cliant a bheith in áireamh i ngléas:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Tá `get`, `post`, `put`, `delete`, `head` agus `request(method, url)` i measc na bhfeidhmeanna saora; faigheann tú `DefaultRequestBuilder`, agus faigheann tú `DefaultResponse` tar éis seoladh. Stóráiltear an bolgán réamhshocraithe le `thread_local! { LazyCell<RefCell<Option<...>>> }`, agus níl ach a dhán as nuair atá sé i n-úsáid.

Caithfidh an bhealach áisiúil seo cineál an tiománaí shonraigh a fhágáil amach, mar sin clabhsálfear fuíreall áitiúil ar gach glao; fanann `Client` seicthe agus an píobáil iarmhain iomlán gan aon chlabhsáil. Má níl cliant suite, faigheann tú `ReqError::NoDefaultClient` ar seoladh.

## Athúsáid Cheangail agus Comhar Ginearálta

Cuirtear ceangail HTTP/1.1 i `ConnPool` de réir suímh. Nuair a bhíonn comhtháth an fhreagra dréantach go hiomlán agus `keep-alive` bailí, cuireann an cíos le `mark_reusable` isteach sa phóca; dúntar ceangail a chaitheann roimh aghaidh, atá le galar gnáth nó atá thar an teorainn díreach. Glanann húc athbhailíochta 1 Hz ar an rithéalaí na ceangail inéagair atá sártha, agus is féidir le `Client::idle_conn_cnt()`, `idle_site_cnt()` staid an phocain a mheas.

Sábháiltear ceangail HTTP/2 de réir suímh i gcomhhangraíocht aonchoí; tá `H2Stream` neamhspleách ag gach iarratas ar an gceangal céanna. Tar éis don gheangal `GOAWAY` a fháil, d'fhailiú tarchur nó dhúnadh, bainfear é amach ar an gcuardach eile agus cruthófar ceangal nua de réir riachtanais; tá sriú suímh ar an gcomhhangraíocht, agus nuair a sháraítear é, éiríonn ceangail neamh-inúsáidte ar dtús.

Ag roghnú gnáth:

- Pleáin le `H2PriorKnowledge`: scaolann `TcpStream` go díreach, agus seolann aitheantas roimh aghaidh HTTP/2.
- Pleáin le straitéis eile: úsáid HTTP/1.1.
- TLS: léitear ALPN i ndiaidh na lámhdháile; má dhúnann comhar `h2`, scaolann an sreabhán TLS iontráil i HTTP/2, má thuairníonn úsáid HTTP/1.1.

Nuair is litreacha IPv4 nó IPv6 í príomha an URL, ceanglaítear go díreach gan aon chuardach DNS; prósálfar príomhanna eile de réir Happy Eyeballs v2 ó RFC 8305: cuardaítear AAAA agus A go comhpharáidach, oiriúntar de réir chluain i n-eascra, cuirear an ceangal eile ar siúl gach 250 miliseconnd, agus buaíonn an ceann rithiúil chéanna agus cuirtear ceal ar iarrachtaí eile. Ní mheallfaidh faillíocht nó folamh ar chuardach aon chluain ceann eile.

Tá sriú atáthruithe ar 5 gán ar an réamhshocrú, agus tacaítear le 301, 302, 303, 307, 308. Tiontaíonn 303 agus 301/302 iarratas nach gcumhdaigh iarratas chun `GET` agus caitear comhtháth an iarratais, agus scriostar an réimse a dhúnann an chomhtháth sin; coinníonn 307/308 an modh agus comhtháth atá in athchruthú, agus má níl athchruthú indéanta, faigheann tú an fhreagra mar atá. Comhcheanglaítear `Location` choibhneasta de réir RFC 3986; coinníonn tagairt fragment amháin (`#fragment`) an bealach agus an tairiseach reatha, agus scriostar `authorization`, `cookie`, `proxy-authorization` agus `host` réamh i gcomhair bogadh trasfhoinse. Nuair a sroichtear sriú na n-aite, faigheann tú `ReqError::TooManyRedirect`; nuair a chuirtear `with_max_redirect` ar 0, ní leanfar atáthruithe, agus faigheann tú `3xx` freagra díreach.

## Struchtúr Mód

- `src/client.rs`: cliant, tógán, iarratas agus freagra, cliant réamhshocraithe agus aiste ginearálta.
- `src/mid.rs`: iarmheán `AsyncFn`, `Next`, `pipe`, `Middleware` agus athbhearta, amaisiú, ionseach ceangail.
- `src/auth.rs`: parsáil URL agus údarúocht 24 sheang inmheánach.
- `src/pool.rs`: póca ceangail inéagair rialaithe de réir suímh agus iomláine, agus húc athbhailíochta.
- `src/h1.rs`: scíosú pacáistí HTTP/1.1, parsáil ceangail, dhíchrioptú cóna agus crioptaíocht iarratais.
- `src/hpack.rs`: tábla statach RFC 7541, eancadú/díchrioptaíocht Huffman caighdeánach agus tábla dinimiciúil 4 KB.
- `src/h2.rs`: eancadú/díchrioptaíocht frámaí RFC 9113, rialú sreafa bheo-threocha, meaisín stádais sreafa agus iontráil cheangail.
- `src/error.rs`: `ReqError` aonair, agus cuirtear earráiteacha spleáchais ar aghaidh go hionann.
- `tests/client.rs`: cásanna tástála ón gceann go dtí an ceann eile do HTTP/1.1, HTTP/2, uaslódáil chomhaid, atáthruithe, JSON, iarmheán, cliant réamhshocraithe agus TLS.
- `tests/h2.rs`: cásanna athbháis do eancadú/díchrioptaíocht HPACK, meaisín stádais frámaí, rialú sreafa, cealt agus tógáil.
- `tests/miri_mem.rs`: cealt, athbhearta leath-phacáiste, cealt dá sraith, athbhailiú go nialas agus ailiú dhlús ceangal míle.

## Tástálacha

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Rithear cuid mhóide `tests/miri_mem.rs` faoi Tree Borrows Miri agus seiceáil bhocht foinse; ar Linux agus macOS, tógann cuid fhorgha fíor míle ceangal cothaith, agus priontáiltear `ktls_cnt`, `user_tls_size`, `rss_delta_kb` agus `kb_per_conn`, agus seiceáiltear go bhfilleann líon tásánach ar an gcéim tosaigh. Ar Linux le `ktls` cruthaithe agus an módúl `tls` lódáilte ag an ngnúth, ba chóir go mbeadh `ktls_cnt` ar 1000 agus `user_tls_size` ar 0; má thuairníonn, athraíonn sé ar TLS stáit-úsáideora, agus níl ach níos lú ná 2 KB in aghaidh an cheangail.
