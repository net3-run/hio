[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio šķirnes lokālais HTTP klients.

Tā apvieno URL, savienojumu pulku, HTTP/1.1 ziņojumus, HTTP/2 multiplexing, HPACK, DNS, TLS un JSON vienā slānī, bet katrs komponents ir savstarpēji neatkarīgs: katrs savienojums pieder tikai vienam kodolam, stāvokli pārvalda `Rc`, `RefCell` un `Cell`, un kritiskajā ceļā nav nekādu bloķu vai atomāru darbību.

Augšējā līmenī var rakstīt `get`, `post` un `.await` tāpat kā parastā klientā; pamatā joprojām tiek izmantots viena kodola savienojumu pulks un multiplexed savienojumi; starp.slāņi tiek kombinēti, izmantojot Rust 2024 `AsyncFn`, un visa ķēde tiek monomorfizēta kompilācijas laikā, neizveidojot `Box<dyn ...>`.

## Galvenās īpašības

- Viena kodola bez bloķēm: savienojumu pulks, plūsmu tabula un plūsmas logi tiek modelēti pēc šķirnes īpašumtiesām, tie netiek dalīti starp kodoliem.
- Savienojumu atkārtota izmantošana: HTTP/1.1 bezdarbīgie savienojumi pēc vietas tiek atgriezti; `keep-alive` atbildei, kad tā ir iztukšota, automātiski atgriežas pulkā; HTTP/2 savienojumi pēc vietas tiek saglabāti pastāvīgi un atkārtoti izmantoti.
- Automātiska protokola saskaņošana: TLS pēc `AlpnPolicy` piedāvā `h2` un `http/1.1`, pēc sūknēšanas pēc `alpn_protocol` izvēlas vai nu multiplexed, vai ziņojumu savienojumu; nešifrēts var tieši izmantot HTTP/2 priekšzināšanu.
- Nulles kopēšanas augšupielāde: `.body_file(file, offset, len)` uz nešifrēta vai kodola atbrīvota savienojuma izmanto `send_file`; lietotāja režīma TLS automatiski atgriežas uz šifrēto lasīšanu/rakstīšanu, nekad neapšaubot ierakstu aizsardzību.
- Nulles kopēšanas saņemšana: HTTP/2 `chunk_managed` tieši atgriež pulkā esošos rāmju blokus; HTTP/1.1 no savienojuma lasīšanas loga kopē vienu reizi un nekavējoties atgriež logu.
- Monomorfizēti starp.slāņi: `AsyncFn`, `Next`, `pipe` un `Middleware` veido nulles iepakojuma cauruli; atkārtošana, laika ierobežojumi un autentifikācijas virsraksti tiek iekļauti kompilācijas laikā.
- Stroga ziņojumu aizsardzība: konfliktojoši `Content-Length`, vienlaicīgi esoši `Transfer-Encoding` un `Content-Length`, obs-fold utt. pieprasījuma glabāšanas riski tiek noraidīti.
- Neobligāts JSON: `sonic-rs` tiek iekļauts tikai tad, kad ir aktivizēta `json` funkcija; noklusējuma kompilācijā nav JSON atkarību.

## Ātrs sākums

Tālāk redzamais piemērs atbilst `examples/req_basic.rs`; uz deterministiska simulētā aizmugurējā gala palaiž noturīgā savienojuma serveri, secīgi demonstrējot atkārtošanas starp.slāni, autentifikācijas virsraksta starp.slāni, šķirnes lokālo `get`/`post` un `into_buf`.

```rust
//! HTTP/1.1 demonstrācija, kas strādā uz deterministiska simulētā aizmugurējā gala。
//!
//! Programmas sākumā procesī palaiž noturīgā savienojuma serveri, apzināti nogriežot pirmo atbildi, lai atkārtošanas starp.slānim būtu darbs，
//! Tad secīgi nosūta pieprasījumus ar tipizētu klientu un šķirnes lokālām ērtības funkcijām。
//! Visa ceļa garumā netiek skarti reāli ligzdas, tāpēc jebkurā platformā to var nekavējoties izpildīt。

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

/// Maksimālais baītu skaits, ko demonstrācijas serveris var nolasīt vienā reizē.
const READ_CHUNK: usize = 4096;

/// Atbildes korpuss, ko serveris atgriež pēc veiksmīgas savienojuma uzstādīšanas.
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

    // Pirmo pieprasījumu sagaida nogriezta atbilde; atkārtošanas starp.slānis izveido jaunu savienojumu un panāk veiksmi.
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

    // Virsraksta starp.slāns parastā pieprasījumā ievieto vienu lauku.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Ērtības ceļš izmanto šķirnes lokālo noklusējuma klientu。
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

    // Starp.slāņu konstruktors ir parasta vērtība; šī rinda tikai demonstrē, ka virsraksta palīgvērtību var izveidot, neturot klientu。
    let _mid = header_mid("x-example", "value");
  });
}

/// Turpina lasīt papildu baitus un rakstīt tos `buf`; ievades beigās atgriež `false`。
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

/// Nolasī pieprasījuma virsrakstu un atgriež tā garumu。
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

/// Apkalpo noturīgā savienojuma pieprasījumus; pirmo atbildi apzināti nogriež。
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

## Funkciju pārslēgi

Noklusējumā nav aktivi nevieni neobligātie atkarības.

- `json`: aktivizē `sonic-rs` kodēšanu un atkodēšanu, pievieno `.json_body()`, `Response::json()` un `DefaultResponse::json()`.
- `tls`: aktivizē `hio_tls` un `rustls`, pievieno HTTPS, ALPN saskaņošanu un `ClientBuilder::with_tls_cfg`.
- `ktls`: uz `tls` pamata nodo TLS ierakstu slāni Linux kodolam; pēc sūknēšanas savienojums vairs neiekārto lietotāja režīma TLS stāvokli; ja kodolā nav ielādēts `tls` modulis, automatiski atgriežas uz lietotāja režīmu.

`Cargo.toml` atkarībās ieslēgiet pēc vajadzības, piem., vienlaicīgi aktivizējot JSON un TLS: `features = ["json", "tls"]`.

## Klients

`ClientBuilder::new(driver)` pieņem vadītāju; pēc izveidošanas tiek iegūts klonējams `Client`. Klonēšana vien reizi palielina atsauces skaitītāju; visi rokturi koplieto savienojumu pulku, rezolutoru un TLS konfigurāciju.

Bieži izmantota konfigurācija:

- `with_timeout(Duration)`: noklusētais laika ierobežojums visam pieprasījumam; `.timeout()` to var pārakstīt katram pieprasījumam.
- `with_pool_cfg(PoolCfg)`: katras vietas un globāls bezdarbīgo savienojumu limiti, bezdarbības eksistences laiks.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` vai `H2PriorKnowledge`.
- `with_default_header(name, value)`: ievieto lauku, ja pieprasījumā tas nav norādīts.
- `with_max_redirect(u32)`: noklusētais ir 5; iestatot 0, pārvirzīšana netiek sekota.
- `with_resolver(Resolver)`: aizstāj noklusējuma DNS rezolutoru.
- `with_clock(Rc<dyn Clock>)`: aizstāj pulksteni, ko izmanto bezdarbības laika zīmogs; noteiktos testos pārnēsāj simulētu vadītāju.
- `with_tls_cfg(ClientConfig)`: izmanto izsauces puses izveidoto rustls konfigurāciju; izveidošanas laikā joprojām tiek pārakstīti `alpn_protocols` un ieslēgta plūsmas tašu izvākšana.
- `with_root_cert(der)`: pievieno DER uzticamības ainu noklusētajai konfigurācijai.

Noklusētās TLS konfigurācijas saknes sertifikātu kopa ir tukša; HTTPS jānorāda uzticamības aina vai pilna konfigurācija, pretējā gadījumā sūknēšana nedarbosies, jo nevarēs validēt servera sertifikātu.

```rust
// system_root_li() lasa platformas sertifikātu bibliotēku un atgriež CertificateDer sarakstu.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Var arī tikai izsaukt .with_root_cert(der), lai pievienotu vienu uzticamības ainu.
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

`Client` piedāvā `get`, `post`, `put`, `delete`, `head` un `request(method, url)`. `RequestBuilder` metodes ir ķēdes:

- `header(name, value)`: pievieno lauku, nosaukums tiek pārvērsts mazajos burtos.
- `body_buf(impl IoBuf)`: kopē redzamo prefeksu par atmiņas korpusu.
- `body_local(LocalBuf)`: tieši nodod atmiņas korpusu, vairs nekopē.
- `body_file(file, offset, len)`: izmanto faila intervālu kā pieprasījuma korpusu.
- `timeout(Duration)`: pāraksta šī pieprasījuma laika ierobežojumu.
- `json_body(&T)`: serializē JSON korpusā un iestatī saturu tipu.
- `send()`: nosūta caur noklusēto cauruli.
- `send_with(mid)`: apviļo vēl vienu starp.slāņa kārtu ārpus `Client::execute`.
- `into_request()`: tikai parsē URL un atgriež `Request`, kas atvieglo pielāgotu pakalpojumu kombinēšanu.

`Response` atklāj:

- `status()`: `StatusCode` ar `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` un `is_informational()`.
- `header(name)`: meklē pirmo lauku pēc nosaukuma, nešķiro lielos un mazos burtus.
- `header_li()`: atgriež visu lauku skatu sākuma secībā.
- `chunk_managed()`: atgriež nākamo `LocalBuf` fragmentu; beigās atgriež `None`.
- `into_buf()`: apkopo atlikušo atbildes korpusu vienā `LocalBuf`.
- `json::<T>()`: atkodē atlikušo atbildes korpusu no JSON.

Pieprasījuma korpusa un stāvokļa koda tipi ir attiecīgi `Body`, `Method`, `StatusCode` un `HeaderPair`; `Method::custom` validē pielāgotās metodes pēc RFC 9110 žetona sintakses.

## Starp.slāņi

Starp.slāņi balstās uz `AsyncFn`: pakalpojums ir jebkura `AsyncFn(Request) -> Result<Response>`, starp.slānis ir `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` kombinē abus, `Middleware` turpina iesaiņot kombinācijas rezultātu; visā ķēdē nav dinamiskas dispersijas.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Starp.slāņi, kuriem jāglabā konfigurācija, tiek implementēti ar `Mid`: tā `run` metode iekšējo pakalpojumu pārnēsā kā ģenerisku parametru, tāpēc palīgfoncijām nav jānorāda konkrēts pakalpojuma tips, un viss paliek pilnībā monomorfizēts.

- `retry_mid(RetryCfg)`: atkārto tikai idempotentas metodes; noklusēti atkārto divas reizes. `RetryCfg` atbalsta `with_max_retry`, `with_delay`, `with_backoff` un `with_retry_if`; iebūvēta pārbaude klāj `UnexpectedEof`, savienojuma atiestatīšanu, pārtrauktu cauruli un laika ierobežojumu. Pieprasījumi, kuru atbildes korpusu nevar atkārtot (piem., atvērts fails), netiek atkārtoti.
- `timeout_mid(Duration)`: viena mēģinājuma laika ierobežojums; pārsniedzot to, atgriež `ReqError::Timeout`.
- `header_mid(name, value)`: ievieto lauku, ja tas nav norādīts.
- `bearer_auth_mid(token)`: ievieto `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` pieslēg sākotnējo `AsyncFn` starp.slāni, `Middleware::with_mid` pieslēg `Mid` konstruktors; abus var maiņā kombinēt ķēdē.

## Šķirnes lokālais noklusējuma klients

`install_default_client(client)` instalē konkrētu klientu pašreizējā šķirnē; `clear_default_client()` to notīra. Tālāk var tieši izsaukt brīvas funkcijas, nevis skaidri turēt klientu:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Brīvās funkcijas ietver `get`, `post`, `put`, `delete`, `head` un `request(method, url)`; tās atgriež `DefaultRequestBuilder`, nosūtot iegūst `DefaultResponse`. Noklusējuma vieta tiek saglabāta kā `thread_local! { LazyCell<RefCell<Option<...>>> }`; neizmantojot to, neko neatvēlē.

Šai ērtības ceļam ir jāizdzēš konkrētais vadītāja tips, tāpēc katrs izsaukums iesaiņo vienu lokālo nākotni; tipizētais `Client` un visa starp.slāņu caurule paliek bez iepakojuma. Ja klients nav instalēts, nosūtīšana atgriež `ReqError::NoDefaultClient`.

## Savienojumu atkārtota izmantošana un protokola saskaņošana

HTTP/1.1 savienojumi pēc vietas tiek novietoti `ConnPool`. Kad atbildes korpuss ir pilnībā iztukšots un `keep-alive` ir spēkā, līgums ar `mark_reusable` atgriež savienojumu pulkā; pāragri atlaisti, protokola kļūdu vai laika ierobežojumu pārsnieguši savienojumi tiek tieši aizvērti. Izpildītāja 1 Hz atkārtotas izmantošanas āķis notīra beigušos bezdarbīgos savienojumus; `Client::idle_conn_cnt()` un `idle_site_cnt()` ļauj novērot pulka stāvokli.

HTTP/2 savienojumi pēc vietas tiek saglabāti viena kodola kartē; vairāki pieprasījumi uz tā paša savienojuma katrs tur neatkarīgu `H2Stream`. Kad savienojums saņem `GOAWAY`, pārnes kļūdu vai tiek aizvērts, nākamā meklēšana to izdzēš un pēc vajadzības veido jaunu; kartē ir noteikts maksimālais vietu skaits, un, to pārsniedzot, vispirms tiek izslēgti nepieejamie savienojumi.

Izvēloties protokolu:

- Nešifrēts kopā ar `H2PriorKnowledge`: tieši sadala `TcpStream` un nosūta HTTP/2 priekšzināšanu.
- Nešifrēts ar citu stratēģiju: izmanto HTTP/1.1.
- TLS: pēc sūknēšanas nolasī ALPN; ja saskaņots `h2`, sadala TLS plūsmu un pāriet uz HTTP/2, citādi izmanto HTTP/1.1.

Ja URL saimniekotājs ir IPv4 vai IPv6 literāls, savienojums tiek izveidots tieši, DNS vaicājums netiek izpildīts; pārējie saimniekotāji tiek apstrādāti pēc RFC 8305 Happy Eyeballs v2: paralēli tiek vaicāti AAAA un A, kārtoti ģimenes maiņā, ik pēc 250 milisekundēm tiek izveidots nākamais savienojums; pirmais veiksmīgais uzvar un atceļ pārējās mēģinājumus. Viena ģimenes kļūda vai tukšs rezultāts neaizkavē otru.

Pārvirzīšana noklusēti seko līdz 5 lēcieniem, atbalstot 301, 302, 303, 307 un 308. Neidempenti pieprasījumi 303 un 301/302 tiek pārvērsti par `GET` un pieprasījuma korpuss tiek izmests, vienlaikus dzēšot laukus, kas apraksta šo korpusu; 307/308 saglabā metodi un atkārtojamo pieprasījuma korpusu, ja atkārtot nevar, atbilde tiek atgriezta nemainīta. Relatīvais `Location` tiek apvienots pēc RFC 3986; `#fragment` šāda tikai fragmenta atsauce saglabā pašreizējo ceļu un vaicājuma virkni; starp avotiem pārvirzot, tiek dzēsti `authorization`, `cookie`, `proxy-authorization` un vecais `host` lauks. Lēcieniem izsīkot, atgriež `ReqError::TooManyRedirect`; iestatot `with_max_redirect` uz 0, pārvirzīšana netiek sekota un tieši atgriež `3xx` atbildi.

## Moduļu struktūra

- `src/client.rs`: klients, būvētājs, pieprasījumi un atbildes, noklusējuma klients un protokola sadale.
- `src/mid.rs`: `AsyncFn` starp.slāņi, `Next`, `pipe`, `Middleware` un atkārtošana, laika ierobežojums, virsraksta ievietošana.
- `src/auth.rs`: URL parsēšana un 24 baītu ieplānota authority.
- `src/pool.rs`: bezdarbīgo savienojumu pulks ar vietas un kopējā apjoma kontroli un atkārtotas izmantošanas āķis.
- `src/h1.rs`: HTTP/1.1 ziņojumu skenēšana, virsrakstu parsēšana, blokveida atkodēšana un pieprasījumu kodēšana.
- `src/hpack.rs`: RFC 7541 statiskā tabula, kanoniskā Huffman kodēšana un atkodēšana un 4 KB dinamiskā tabula.
- `src/h2.rs`: RFC 9113 rāmju kodēšana un atkodēšana, divvirzienu plūsmas kontrole, plūsmas stāvokļa mašīna un savienojuma ieeja.
- `src/error.rs`: vienots `ReqError`, atkarības kļūdas caurlaistos pārsūtītas.
- `tests/client.rs`: HTTP/1.1, HTTP/2, faila augšupielāde, pārvirzīšana, JSON, starp.slāņi, noklusējuma klients un TLS galu no gala lietojumvietas.
- `tests/h2.rs`: HPACK kodēšana un atkodēšana, rāmju stāvokļa mašīna, plūsmas kontrole, atcelšana un atdzīvināšana — regresijas lietojumvietas.
- `tests/miri_mem.rs`: atcelšana, daļējo paketu atkārtošana, simt plūsmu atcelšana, atkārtotas izmantošanas nulles saskaitīšana un tūkstoša savienojumu blīvuma audīts.

## Testi

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` simulētā daļa darbojas Miri Tree Borrows un stingrās avota pārbaudes režīmā; reālajā atpakaļgaitas daļā uz Linux un macOS tiek izveidots tūkstošs noturīgā savienojuma savienojumi, izdrukājot `ktls_cnt`, `user_tls_size`, `rss_delta_kb` un `kb_per_conn`, un pārbaudot, vai deskriptoru skaits atgriežas uz sākuma līmeni. Ja Linux ir aktivizēts `ktls` un kodolā ir ielādēts `tls` modulis, `ktls_cnt` jābūt 1000, bet `user_tls_size` jābūt 0; citādi atgriežas lietotāja režīma TLS, un katrs savienojums izmanto mazāk par 2 KB.
