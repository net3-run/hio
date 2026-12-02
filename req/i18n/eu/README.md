[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio-ren harpa lokala HTTP bezeroa.

URLak konexioen gorputzarekin, HTTP/1.1 mezuak, HTTP/2 multiplexazioa, HPACK, DNS, TLS eta JSON maila berean jartzen ditu, baina osagai bakoitza bestetik independente da: konexio bakoitza nukleo bakarrena da, egoera `Rc`, `RefCell` eta `Cell` bidez kudeatzen da, eta bide beroetan ez dago blokeorik ezta eragiketa atomikorik.

Goiko mailak bezero arruntak moduan `get`, `post` eta `.await` idatz ditzake; behean oraindik nukleo-solo konexioen gorputza eta multiplexatutako konexioak berrerabiltzen dira. Bitartekariak Rust 2024-ren `AsyncFn` erabiliz konposatzen dira, kate osoa konpilaziounean monomorfoztatzen da, eta `Box<dyn ...>` sortzen ez da。

## Ezaugarri nagusiak

- Nukleo-solo blokeo gabea: konexioen gorputza, itsasari-taula eta trafioko leihoak hileta jabetzaren arabera modelatuta daude, nukleoen artean ez dira partekatzen.
- Konexioen berrerabilera: HTTP/1.1 konexio hutsak gunez gune berreskuratzen dira, `keep-alive` erantzuna guztiz hustuta gorputzera automatikoki itzultzen da; HTTP/2 konexioak gunez gune egonkortasunez mantentzen eta berrerabiltzen dira.
- Protokoloen negoziazio automatikoa: TLSk `AlpnPolicy` erabiliz `h2` eta `http/1.1` eskaintzen ditu; eskutarte ondoren `alpn_protocol` erabiliz multiplexazioa edo mezuzko konexioa aukeratzen da; testu argia ere HTTP/2 aurrezkitatua zuzenean erabil daiteke.
- Kopia gabeen igoketa: `.body_file(file, offset, len)` testu argiko edo nukleo-deskargadun konexioetan `send_file` bidez joaten da; erabiltzaile-estatura TLSean automatikoki zifraturiko irakurketara-itxulera bihurtzen da, inoiz ez du erregistroaren babesa gainditzen.
- Kopia gabeen jaso: HTTP/2-ren `chunk_managed` gorputzaturiko marko-blokak zuzenean itzultzen ditu; HTTP/1.1 konexioaren irakurketako leihoetik kopia bat egiten eta berehala leihoa itzultzen du.
- Monomorfoztatutako bitartekariak: `AsyncFn`, `Next`, `pipe` eta `Middleware` bidez kaxa gabeen kanala sortzen da; berriztea, denbora-muga eta autentikazio-goiburua konpilaziounean barruan jartzen dira.
- Mezuaren babes zorrotza: `Content-Length` gatazkatsuak, `Transfer-Encoding` eta `Content-Length` elkarrekin daudenean, obs-fold eta bestelako eskaera kontrabandaren arriskuak guzti baztertzen dira。
- Aukerako JSON: `json` ezaugarria gaituta soilik sartzen da `sonic-rs`; eraiketa lehenetsiak ez du JSON menpekotasunik.

## Hasi azkarra

Ondorengo adibidea `examples/req_basic.rs`-ri dagokio; simula deterministikoaren atzealdean mantena-zerbitzaria abiarazten du, eta jarraian berrizteko bitartekaria, autentikazio-goiburuko bitartekaria, harpa lokaleko `get`/`post` eta `into_buf` erakusten ditu.

```rust
//! Simula deterministikoaren atzealdean abiarazten den HTTP/1.1 erakusaldia。
//!
//! Programak prozesu barruan mantena-zerbitzaria abiarazten du lehenik, aspitxera moztuz lehen erantzuna berrizteko bitartekariak lan izan dezan;
//! eta gero motatutako bezeroa eta harpa lokaleko funtzio erraztasunak bidez eskaerak bidaltzen ditu bereizirik。
//! Inoiz ez du benetako soketei ukitzen, beraz edozein plataformatan berehala amaitzen da。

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

/// Erakusaldako zerbitzariak irakurketa batean sarbide duen byte gehienezko kopurua。
const READ_CHUNK: usize = 4096;

/// Konexioa normala denean zerbitzariak itzultzen duen erantzun-gorputza。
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

    // Lehen eskaerak aspitxera moztutako erantzuna aurkitzen du; berrizteko bitartekariak konexio berri bat zabaltzen du eta arrakastatsua izaten da。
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

    // Goiburuko bitartekariak eskaera arruntestako eremu bat sartzen du。
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Bide errazak harpa lokaleko bezero lehenetsia erabiltzen du。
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

    // Bitartekariaren eraikitzailea balio arrunta besterik ez da; lerro honek bezeroa heldu gabe ere goiburu-laguntzaile balioak eraiki daitekeela erakusten du。
    let _mid = header_mid("x-example", "value");
  });
}

/// Byte gehiago irakurri `buf`-era idatzita; sarrera amaieran `false` itzultzen du。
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

/// Eskaera-goiburu bat irakurri eta bere luzera itzuli。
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

/// Mantena-eskaerak zerbitzatu; lehen erantzuna aspitxera moztuta。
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

## Ezaugarriak

Lehenetsita ez da menpekotasun aukerakoik gaitzen。

- `json`: `sonic-rs` kodeketa-deskodeka gaitzen du, `.json_body()`, `Response::json()` eta `DefaultResponse::json()` gehituz。
- `tls`: `hio_tls` eta `rustls` gaitzen ditu, HTTPS, ALPN negoziazioa eta `ClientBuilder::with_tls_cfg` gehituz。
- `ktls`: `tls`-en gainean TLS erregistro-maila Linux nukleora ematen du; eskutarte ondoren konexioak ez du erabiltzaile-estatura TLS egoera erabiltzen. Nukleak `tls` modulia kargatu gabe baldin badu, automatikoki itzultzen da erabiltzaile-estaturako。

`Cargo.toml`-eko menpekotasunetan behar duzunean zabaldu; adibidez, JSON eta TLS batera gaituz: `features = ["json", "tls"]`。

## Bezeroa

`ClientBuilder::new(driver)` gidari bat hartzen du; eraikitzean kloka daitekeen `Client` ematen du。Klokak erreferentzia-zenbaketa bat gehitzen du soilik, eta esku-berri guztiek konexioen gorputza, analizatzailea eta TLS konfigurazioa partekatzen dute。

Konfigurazio ohikoak:

- `with_timeout(Duration)`: eskaera osoaren lehenetsitako mugadia; `.timeout()` eskaera batez gainidaz daiteke。
- `with_pool_cfg(PoolCfg)`: gune bakoitzeko eta global huts konexio muga eta huts biziraute denbora。
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` edo `H2PriorKnowledge`。
- `with_default_header(name, value)`: eskaerak eremua falta denean sartzen du。
- `with_max_redirect(u32)`: lehenetsia 5; 0 jarri bada ez dira birbidetak jarraitzen。
- `with_resolver(Resolver)`: DNS analizatzaile lehenetsia ordezten du。
- `with_clock(Rc<dyn Clock>)`: huts-orratsi erabiltzen duen erloioa ordezten du; proba deterministikoetan simula gidaria sartzen da。
- `with_tls_cfg(ClientConfig)`: deitzaileak eraikitako rustls konfigurazioa erabiltzen du; eraikitzean oraindik `alpn_protocols` gainidazten du eta trafioko giltzak ateratzea gaitzen du。
- `with_root_cert(der)`: lehenetsi konfigurazioari DER konfiantza-ankore bat gehitzen du。

Lehenetsi TLS konfigurazioaren akerra ziurtuen bilduma hutsa da; HTTPS-ek konfiantza-ankore edo konfigurazio osatua eman behar du, bestela eskutarteak zerbitzariaren zertifikatua balioztatu ezinik huts egingo du。

```rust
// system_root_li() plataformaren zertifikatu-denda irakurtzen du, CertificateDer zerrenda itzultzen du。
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// `.with_root_cert(der)` deitu eta konfiantza-ankore bakarra gehitu ere egin daiteke。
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

`Client`-ek `get`, `post`, `put`, `delete`, `head` eta `request(method, url)` eskaintzen ditu。`RequestBuilder`-ren metodoak guzti kateatuak dira:

- `header(name, value)`: eremua gehitzen du, izena zuzenean txiki bihurtzen da。
- `body_buf(impl IoBuf)`: ikusgai aurrekopia kopia egiten du memoria-gorputzatzeko。
- `body_local(LocalBuf)`: memoria-gorputza zuzenean ematen du, berriz ez du kopiatzen。
- `body_file(file, offset, len)`: fitxategi tarte bat eskaera-gorputz gisa erabiltzen du。
- `timeout(Duration)`: eskaera honen mugadia gainidazten du。
- `json_body(&T)`: JSON gisa sarbide eta eduki-mota ezartzen du。
- `send()`: kanala lehenetsia erabiliz bidaltzen du。
- `send_with(mid)`: `Client::execute`-aren kanpoan bitartekari maila bat gehiago busturaz。
- `into_request()`: URL soilik aztertu eta `Request` itzultzen du, zerbitzu konposazio pertsonalizatuen errazteko。

`Response`-k honakoak eskaintzen ditu:

- `status()`: `StatusCode`, `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` eta `is_informational()` ditu。
- `header(name)`: izenez lehen eremua bilatu; lletren tamaina ez da bereizten。
- `header_li()`: lerro-ordena gisa eremuen ikuspegi guzti itzultzen ditu。
- `chunk_managed()`: `LocalBuf` zati hurrengoa itzultzen du; amaieran `None` itzultzen du。
- `into_buf()`: erantzun-gorputza geratzen dena `LocalBuf` batean elkartzen du。
- `json::<T>()`: erantzun-gorputza geratzen dena JSON deskodekatzen du。

Eskaera-gorputza eta kode estatu motak hurrengoy dira `Body`, `Method`, `StatusCode` eta `HeaderPair`; `Method::custom`-ek RFC 9110-ren token sintaxiaren arabera metodua pertsonalizatua balioztatzen du。

## Bitartekariak

Bitartekariak `AsyncFn`-etan oinarrituta daude: zerbitzua edozein `AsyncFn(Request) -> Result<Response>` da, bitartekaria `AsyncFn(Request, Next<&S>) -> Result<Response>` da。`pipe`-k biak konposatzen ditu, `Middleware`-k konposizio-emaitza jarraian busturaz; kate osoak ez du banaketa dinamikorik。

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Konfigurazioa gordetzen duen bitartekariak `Mid` erabiltzen dute: bere `run` metodoak barneko zerbitzua parametro orokortzat hartzen du, beraz laguntza-funtzioek zerbitzu mota konkretua izendatzen ez dute, oraindik erabat monomorfoztatuta。

- `retry_mid(RetryCfg)`: metodo idempotent soilik berrizten ditu; lehenetsitakoa bi aldiz berriztea da。`RetryCfg`-k `with_max_retry`, `with_delay`, `with_backoff` eta `with_retry_if` onartzen ditu; barneko epaiek `UnexpectedEof`, konexio berrabiaraztea, pipe hautsita eta denbora-muga estaltzen dituzte. Erantzun-gorputza berrirebar ez den eskaerak (adib. fitxategia zabalik) ez dira berrizten。
- `timeout_mid(Duration)`: saio sinple baten mugadia; denbora-muga `ReqError::Timeout` itzultzen du。
- `header_mid(name, value)`: eremua falta denean sartzen du。
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` sartzen du。

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with`-ek `AsyncFn` bitartekari zuzena konektatzen du, `Middleware::with_mid`-ek `Mid` eraikitzailea konektatzen du; biak elkarren artean kateak konposatzen ahal dira。

## Harpa lokaleko bezero lehenetsia

`install_default_client(client)` bezero zehatz bat hileta horretan instalatzen du; `clear_default_client()` ezabatzen du。Gero funtzio libreak zuzenean deitu ahal izan daitezke, bezeroa espzizuki heldu behar ez da:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Funtzio libreak `get`, `post`, `put`, `delete`, `head` eta `request(method, url)` dira, `DefaultRequestBuilder` itzultzen dute; bidali ondoren `DefaultResponse` lortzen da。Lehenetsi tokia `thread_local! { LazyCell<RefCell<Option<...>>> }` bidez gordetzen da; erabiltzen ez denean ez da ezer esleitzen。

Bide erraz honek gidari mota zehatza ezabatzen du, beraz deitu bakoitzean etorkizun lokal bat kaxatzen du; motatutako `Client`-ek eta bitartekari kate osoak kaxa gabe mantentzen du。Bezeroa ezarri gabe baldin badu, bidaltzeak `ReqError::NoDefaultClient` itzultzen du。

## Konexioen berrerabilera eta protokoloen negoziazioa

HTTP/1.1 konexioak gunez gune `ConnPool`-en sartzen dira。Erantzun-gorputza guztiz hustuta eta `keep-alive` balioa denean, alokamentua `mark_reusable` bidez gorputzera itzultzen da; aurretik baztertzen diren, protokolo-akats edo denbora-muga duten konexioak zuzenean itxi egiten dira. Exekutzailearen 1 Hz berreskuratzeko hook-ak huts konexio irabasiak garbitzen ditu; `Client::idle_conn_cnt()` eta `idle_site_cnt()` gorputz-egoera behatu ahal dira。

HTTP/2 konexioak gunez gune nukleo-solo mapean gordetzen dira; konexio berean eskaera anitzek `H2Stream` independentea dute。Konexioak `GOAWAY`, transmitzio-akatsa edo itxiera jasoten duenean, bilketa hurrengoak ezabatzen du eta behar bada berria sortzen du; mapak gune muga du, gainditzean ezin erabili konexioak lehenago kendu。

Protokoloa aukeratzean:

- Testu argia eta `H2PriorKnowledge`: `TcpStream` zuzenean banatu, HTTP/2 aurrezkitatuak bidali。
- Testu argia eta beste politika bat: HTTP/1.1 erabili。
- TLS: eskutarte ondoren ALPN irakurri; `h2` negoziatzen bada TLS itsasaria banatu eta HTTP/2-ra sartu; bestela HTTP/1.1 erabili。

URL-ko arnaza IPv4 edo IPv6 literal bat denean zuzenean konektatzen da, DNS ezkerik egin gabe; beste arnazei RFC 8305-ren Happy Eyeballs v2 bidez egin zaie: AAAA eta A paraleloan ezker, familiaz txandaka ordenatu, 250 milisegundero konexio berria hasi; lehen arrakastatsua irabazten du eta gainerakoak ezabatzen ditu。Familia baten ezkerra hutsa edo hutsik bada ez du familian bestea atzeran uzten。

Birbidetuek lehenetsi gehienez 5 jauzi onartzen dituzte, 301, 302, 303, 307, 308 bezalakoak。303 eta 301/302 eskaera ez-idempenteak `GET` bihurtzen dira eta eskaera-gorputza baztertzen da, aldi berean eskaera-gorputza deskribatzen duen eremua ezabatzen da; 307/308 metodoa eta berrirebar eskaera-gorputza mantentzen ditu, ezin berrirebar denean erantzuna bezala itzultzen du。`Location` erlatiboak RFC 3986 bidez batzen dira; `#fragment` motako erreferentzia soilik orain dagoen bidea eta katekatua mantentzen du; iturri arteko jauziek `authorization`, `cookie`, `proxy-authorization` eta `host` zaharri eremua ezabatzen dute。Jauzien kopurua agortzen denean `ReqError::TooManyRedirect` itzultzen da; `with_max_redirect` 0 jartzen bada ez da jarraitzen, `3xx` erantzuna zuzenean itzultzen da。

## Modulu egitura

- `src/client.rs`: bezeroa, eraikitzailea, eskaerak eta erantzunak, bezero lehenetsia eta protokolo banaketa。
- `src/mid.rs`: `AsyncFn` bitartekariak, `Next`, `pipe`, `Middleware` eta berriztea, denbora-muga, goiburua sartzeko。
- `src/auth.rs`: URL azterketa eta 24 byte inline authoritya。
- `src/pool.rs`: gunez gune eta guztiz kudeatutako huts konexioen gorputza eta berreskuratzeko hook-ak。
- `src/h1.rs`: HTTP/1.1 mezuen eskaneaketa, goiburuen azterketa, zatiketa deskodeketa eta eskaeraren kodeketa。
- `src/hpack.rs`: RFC 7541 taula estatikoa, Huffman estandarraren kodeketa-deskodeka eta 4 KB taula dinamikoa。
- `src/h2.rs`: RFC 9113 marko kodeketa-deskodeka, bi-norabideko trafioko kontrola, itsasari-egoera makina eta konexio sarrera。
- `src/error.rs`: `ReqError` bakarra, menpekotasun-akatsak argiki aurreratu。
- `tests/client.rs`: HTTP/1.1, HTTP/2, fitxategi igoketa, birbidetua, JSON, bitartekariak, bezero lehenetsia eta TLS amaiera-amaiera kasuak。
- `tests/h2.rs`: HPACK kodeketa-deskodeka, marko-egoera makina, trafioko kontrola, ezabatzea eta esnatzeko erregresio kasuak。
- `tests/miri_mem.rs`: ezabatzea, erdi-eskaera berriztea, ehun itsasari ezabatzea, berreskuratzeko zeroa eta mila konexio dentsitate auditoria。

## Probak

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs`-ren simulazio zatiak Miriren Tree Borrows eta iturri zorrotz egoztapenaren pean exekutatzen dira; benetako loopback zatiak Linux eta macOS-en mila mantena konexio sortzen ditu, `ktls_cnt`, `user_tls_size`, `rss_delta_kb` eta `kb_per_conn` inprimatzen ditu, eta deskribatzaile kopurua hasierara itzuli egiaztatzen du。Linuxek `ktls` gaituta eta nukleak `tls` modulia kargatuta baldin bada, `ktls_cnt` 1000 izan behar da, `user_tls_size` 0 izan behar da; bestela erabiltzaile-estatura TLS-ra itzultzen da, konexio bakoitzak 2 KB azpitik erabiltzen du。
