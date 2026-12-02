[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

A hio szállokális HTTP-kliense.

A URL-t és a kapcsolatkezelési medencét, az HTTP/1.1-közleményeket, az HTTP/2 multiplexolást, a HPACK-ot, a DNS-t, az TLS-t és a JSON-t egy rétegbe helyezi, de minden komponens egymástól elválasztható: minden kapcsolathoz csak egyetlen mag tartozik, az állapotot `Rc`, `RefCell` és `Cell` kezeli, a forró úton nincs zárolás és atomi művelet.

A felső rétegben a szokásos kliensekhez hasonlóan írhatók `get`, `post` és `.await` hívások, alulra pedig továbbra is a magonkénti kapcsolatkezelési medence és a multiplexolt kapcsolatok újrahasznosításával működik; a middleware-eket a Rust 2024 `AsyncFn`-jei fogják össze, az egész lánc fordási időben monomorfizálódik, nem jön létre `Box<dyn ...>`.

## Főbb jellemzők

- Magonkénti zárolásmentes: a kapcsolatkezelési medence, az áramtáblázat és a forgalmi ablak mind a szál tulajdonjoga alapján modellezett, nem oszlik meg magok között.
- Kapcsolat-újrahasznosítás: az HTTP/1.1 inaktív kapcsolatok siteonként kerülnek visszakerülésre, a `keep-alive` válaszok kiürítése után automatikusan visszatérnek a medencébe; az HTTP/2 kapcsolatok siteonként perzisztensek és újrahasznosíthatók.
- Protokoll-automatikus egyeztetés: a TLS az `AlpnPolicy` szerint kínálja a `h2`-t és az `http/1.1`-et, a kézrázást követően az `alpn_protocol` alapján választ multiplexolt vagy közleményszerű kapcsolatot; szöveges módban közvetlenül használható az HTTP/2 előzetes tudás.
- Zéró másolású feltöltés: a `.body_file(file, offset, len)` szöveges vagy kernel-offload kapcsolaton a `send_file`-t használja; user-space TLS-en automatikusan visszatér titkosított írás/olvasásra, soha nem kerül meg a rekordvédelem.
- Zéró másolású fogadás: az HTTP/2 `chunk_managed` közvetlenül visszaadja a medencézett keretdarabot; az HTTP/1.1 a kapcsolati olvasási ablakból egyetlen másolatot készít, majd azonnal visszaadja az ablakot.
- Monomorf middleware: az `AsyncFn`, `Next`, `pipe` és a `Middleware` nulladobozozású csövet alkot, az újrapróbálás, az időtúllépés és a hitelesítési fejlépek mind fordási időben inlinálnak.
- Szigorú közleményvédelem: az ütköző `Content-Length`, a `Transfer-Encoding` és `Content-Length` egyidejű jelenléte, az obs-fold és más kérésrabló kockázatok mind elutasításra kerülnek.
- Opcionális JSON: csak a `json` funkció engedélyezése esetén vonja be a `sonic-rs`-t, az alapértelmezett buildben nincs JSON-függőség.

## Gyors indulás

Az alábbi példa a `examples/req_basic.rs` mintát követi: determinisztikus szimulált hátlapon indít keep-alive szervert, majd sorban bemutatja az újrapróbáló middlewared, a hitelesítési fejléc-middlewared, a szállokális `get`/`post` hívásokat és az `into_buf`-ot.

```rust
//! HTTP/1.1 demó determinisztikus szimulált hátlapon.
//!
//! A program először processzen belüli keep-alive szervert indít, szándékosan levágja az első választ, hogy az újrapróbáló middleware-nek legyen mit tennie,
//! majd tippezett kliens és szállokális kényelmi függvényeken keresztül ad kéréseket.
//! A teljes folyamat nem érint valódi socketeket, így bármilyen platformon azonnal lefut.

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

/// A demószerver egyetlen olvasási ciklusának maximális bájtszáma.
const READ_CHUNK: usize = 4096;

/// A válasz törzse, amelyet a szerver normál kapcsolat után visszaküld.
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

    // Az első kérés egy levágott válaszba ütközik, az újrapróbáló middleware új kapcsolatot nyit, és az sikeresen elvégezi.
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

    // A fejlécmiddleware egy mezőt injektál egy sima kérésbe.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // A kényelmi útvonal a szállokális alapértelmezett klienst használja.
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

    // A middleware konstruktor csak egy sima érték; ez a sor csak azt mutatja, hogy a klient tárolása nélkül is létrehozható egy fejléckiegészítő érték.
    let _mid = header_mid("x-example", "value");
  });
}

/// További byte-ok olvasása a `buf`-ba, végekor `false`-t ad vissza.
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

/// Egy kérésfej beolvasása és hosszának visszaadása.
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

/// Keep-alive kérések kiszolgálása; az első válasz szándékosan levágott.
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

## Funkciókapcsolók

Alapértelmezetten nincs engedélyezve opcionális függőség sem.

- `json`: engedélyezi a `sonic-rs` kódolást/dekódolást, hozzáadja a `.json_body()`-t, a `Response::json()`-t és a `DefaultResponse::json()`-t.
- `tls`: engedélyezi a `hio_tls`-t és a `rustls`-t, hozzáadja az HTTPS-t, az ALPN-egyeztetést és a `ClientBuilder::with_tls_cfg`-t.
- `ktls`: a `tls`-re építve a TLS-rekordréteget a Linux kernelre delegálja, a kézrázást követően a kapcsolatok már nem foglalnak user-space TLS-állapotot; ha a kernel nem töltötte be a `tls` modult, automatikusan visszatér user-space TLS-re.

A `Cargo.toml` függőségeiben igény szerint nyitható meg, például a JSON és TLS egyidejű engedélyezéséhez: `features = ["json", "tls"]`.

## Klient

A `ClientBuilder::new(driver)` egy meghajtót vesz fel, építés után klónozható `Client`-et ad. A klónozás csak egy referenciaszámlálót növel, minden kezelő megosztja a kapcsolatkezelési medencét, a parsert és a TLS-konfigurációt.

Gyakori beállítások:

- `with_timeout(Duration)`: egy teljes kérésre vonatkozó alapértelmezett határidő, amelyet a `.timeout()` kérésenként felülírhat.
- `with_pool_cfg(PoolCfg)`: siteonkénti és globális inaktív kapcsolatok felső korlátja, inaktív élettartama.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` vagy `H2PriorKnowledge`.
- `with_default_header(name, value)`: ha a kérésből hiányzik a mező, injektálja.
- `with_max_redirect(u32)`: alapértelmezetten 5; 0-ra állítva nem követi az átirányításokat.
- `with_resolver(Resolver)`: felülírja az alapértelmezett DNS-feloldót.
- `with_clock(Rc<dyn Clock>)`: felülírja az inaktív időbélyegekhez használt órákat; determinisztikus tesztekben szimulált meghajtó adható át.
- `with_tls_cfg(ClientConfig)`: használja a hívó által készített rustls-konfigurációt; az építés során felülírja az `alpn_protocols`-t és bekapcsolja a forgalmi titkos kulcs kinyerését.
- `with_root_cert(der)`: az alapértelmezett konfigurációhoz DER-ben tárolt bizalmi horgonyt ad.

Az alapértelmezett TLS-konfiguráció gyökértanúsítvány-halma üres, az HTTPS-nél explicit módon meg kell adni a bizalmi horgonyt vagy a teljes konfigurációt, egyébként a kézrázás a szervertanúsítvány nem ellenőrizhetősége miatt elbukik.

```rust
// A system_root_li() a platformtanúsítvány-tárból olvas, CertificateDer listát ad vissza.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Helyette csak a .with_root_cert(der) hívásával egyedi bizalmi horgony is hozzáadható.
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

A `Client` nyújt `get`, `post`, `put`, `delete`, `head` és `request(method, url)` metódusokat. A `RequestBuilder` metódusai láncolhatók:

- `header(name, value)`: mezőt ad hozzá, a név egységesen kisbetűsre konvertálódik.
- `body_buf(impl IoBuf)`: a látható előtagot memóriabeli törzsként másolja.
- `body_local(LocalBuf)`: közvetlenül átadja a memóriabeli törzst, további másolás nélkül.
- `body_file(file, offset, len)`: fájli tartományt használ kéréstörzsként.
- `timeout(Duration)`: felülírja az aktuális kérés határidejét.
- `json_body(&T)`: JSON-törzsként sorosítja és beállítja a tartalom típusát.
- `send()`: az alapértelmezett csövön keresztül küldi.
- `send_with(mid)`: a `Client::execute`-en kívül egy további middleware-réteget tesz köré.
- `into_request()`: csak a URL-t parsesz és `Request`-et ad vissza, így egyedi szolgáltatási kombinációkhoz használható.

A `Response` a következőket teszi elérhetővé:

- `status()`: `StatusCode`, `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` és `is_informational()` metódusokkal.
- `header(name)`: név alapján az első mezőt keresi, kis- és nagybetűk közötti különbségtétel nélkül.
- `header_li()`: vezetéki sorrendben adja vissza minden mező nézetét.
- `chunk_managed()`: a következő `LocalBuf` darabot adja vissza, végén `None`-t.
- `into_buf()`: a maradék választörzset egy `LocalBuf`-ba gyűjti.
- `json::<T>()`: a maradék választörzset JSONként dekódolja.

A kéréstörzs és az állapotkód típusai: `Body`, `Method`, `StatusCode` és `HeaderPair`; a `Method::custom` az RFC 9110 token szintaxisa szerint ellenőrzi az egyedi módszereket.

## Middleware

A middleware az `AsyncFn`-en alapul: a szolgáltatás bármilyen `AsyncFn(Request) -> Result<Response>`, a middleware pedig `AsyncFn(Request, Next<&S>) -> Result<Response>`. A `pipe` a kettőt kombinálja, a `Middleware` pedig tovább csomagolja az eredményt, az egész láncban nincs dinamikus elosztás.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

A konfigurációt mentő middleware-k a `Mid`-et használják: a `run` metódusa a belső szolgáltatást általános paraméterként adja meg, így a segédfüggvényeknek nem kell a konkrét szolgáltatástípust nevezniük, mégis teljesen monomorfizált marad.

- `retry_mid(RetryCfg)`: csak idempotens módszereket próbál újra; alapértelmezetten kétszer. A `RetryCfg` támogatja a `with_max_retry`-t, `with_delay`-t, `with_backoff`-ot és `with_retry_if`-et, a beépített ellenőrzés lefedi az `UnexpectedEof`-t, a kapcsolat visszaállítását, a cső törését és az időtúllépést. A nem újrafuttatható választörzsű kérések (pl. nyitott fájl) nem újrapróbálhatók.
- `timeout_mid(Duration)`: egy próbálkozás határideje, időtúllépés esetén `ReqError::Timeout`-ot ad vissza.
- `header_mid(name, value)`: ha hiányzik a mező, injektálja.
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` mezőt injektál.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

A `Middleware::with` nyers `AsyncFn` middlewaredet csatlakoztat, a `Middleware::with_mid` pedig `Mid` konstruktorokat; a kettő váltakozva láncolható.

## Szállokális alapértelmezett klient

Az `install_default_client(client)` egy konkrét klienst telepít az aktuális szálra, a `clear_default_client()` eltávolítja. Ezután szabad függvények közvetlenül hívhatók, nincs szükség explicit módon klienta tárolni:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

A szabad függvények: `get`, `post`, `put`, `delete`, `head` és `request(method, url)`, `DefaultRequestBuilder`-t adnak vissza, küldés után `DefaultResponse`-t kapunk. Az alapértelmezett helyet `thread_local! { LazyCell<RefCell<Option<...>>> }` tárolja, nem használat esetén nem foglal memória.

Ez a kényelmi útvonal a konkrét meghajtótípus eltávolítását igényli, így minden hívás egy helyi future-t dobozol; a tippezett `Client` és a teljes middleware-cső nulla dobozozást biztosít. Ha nincs telepített klient, a küldés `ReqError::NoDefaultClient`-t ad vissza.

## Kapcsolat-újrahasznosítás és protokoll-egyeztetés

Az HTTP/1.1 kapcsolatok siteonként kerülnek a `ConnPool`-ba. Ha a választörzs teljesen kiürült és a `keep-alive` érvényes, a lízing `mark_reusable`-t használva tér vissza a medencébe; az idő előtt eldobott, protokollhibás vagy időtúllépéses kapcsolatok közvetlenül lezárulnak. A futtató 1 Hz-es visszaállítási akrelája eltávolítja az elavult inaktív kapcsolatokat, a `Client::idle_conn_cnt()` és `idle_site_cnt()` segítségével figyelhető a medence állapota.

Az HTTP/2 kapcsolatok siteonként egy magonkénti mappingben tárolódnak, ugyanazon kapcsolaton lévő több kérés mindegyike saját `H2Stream`-et tart. Amikor a kapcsolat `GOAWAY`-t kap, a továbbítás meghiúly vagy lezárul, a következő keresés eltávolítja és igény szerint újat hoz létre; a mappingnek siteonkénti felső korlátja van, túllépésnél először az nem működőképes kapcsolatok szűnnek meg.

Protokollválasztásnál:

- Szöveges mód + `H2PriorKnowledge`: közvetlenül szétválasztja a `TcpStream`-et, HTTP/2 előzetes tudást küld.
- Szöveges mód + más stratégia: HTTP/1.1-et használ.
- TLS: kézrázás után ALPN-olvasás; ha `h2` egyeztetett, szétválasztja a TLS-áramot és HTTP/2-re vált, egyébként HTTP/1.1-et használ.

Ha a URL hostja IPv4- vagy IPv6-literál, közvetlen csatlakozás történik DNS-keresés nélkül; a többi hostot az RFC 8305 Happy Eyeballs v2 szerint kezeli: párhuzamosan keres AAAA és A rekordokat, családok szerint átszőtt sorrendben, 250 ms-enként indít egy új kapcsolatot, az első sikeres nyer és lemondja a többit. Egy család sikertelen vagy üres keresése sem lassítja a másik családot.

Az átirányítás alapértelmezetten max. 5 ugrás, 301, 302, 303, 307 és 308 támogatása. A 303 és a 301/302 nem idempotens kérései `GET`-re alakulnak, a kéréstörzs elvetetik, a törzst leíró mezők is törlődnek; a 307/308 megtartja a módszert és a újrafuttatható kéréstörzset, ha nem újrafuttatható, az eredeti választ adja vissza. A relatív `Location`-t az RFC 3986 szerint egyesíti, a `#fragment`-szerű, csupán darabra mutató hivatkozások megőrzik az aktuális útvonalat és lekérdezési sztringet, források közötti ugrásnál az `authorization`, `cookie`, `proxy-authorization` és a régi `host` mezők törlődnek. Ha a ugrások kimerülnek, `ReqError::TooManyRedirect`-t ad vissza; a `with_max_redirect` 0-ra állítása esetén nem követi az átirányítást, közvetlenül `3xx` választ ad vissza.

## Modullábatap

- `src/client.rs`: klient, builderek, kérés és válasz, alapértelmezett klient és protokoll-elosztás.
- `src/mid.rs`: `AsyncFn` middleware, `Next`, `pipe`, `Middleware`, újrapróbálás, időtúllépés, fejlécinjekció.
- `src/auth.rs`: URL-parselés és 24 bájtos inline authority.
- `src/pool.rs`: siteonkénti és összesített kontroll alatt álló inaktív kapcsolatmedence és visszaállítási akrelák.
- `src/h1.rs`: HTTP/1.1 közlemény-szkenelés, fejléc-parselés, darabos dekódolás és kérés-kódolás.
- `src/hpack.rs`: RFC 7541 statikus tábla, normatív Huffman-kódolás/dekódolás és 4 KB-os dinamikus tábla.
- `src/h2.rs`: RFC 9113 keret kódolás/dekódolás, kétszempártú forgalomirányítás, áram-állapotgépezet és kapcsolat-bejárat.
- `src/error.rs`: egységes `ReqError`, függőségi hibák átlátszó továbbítása.
- `tests/client.rs`: HTTP/1.1, HTTP/2, fájlfeltöltés, átirányítás, JSON, middleware, alapértelmezett klient és TLS végponttól végpontig tesztelések.
- `tests/h2.rs`: HPACK kódolás/dekódolás, keret-állapotgépezet, forgalomirányítás, lemondás és ébresztés regressziós tesztelések.
- `tests/miri_mem.rs`: lemondás, félkész csomag újrapróbálása, száz áram lemondása, visszaállítás nullázása és ezer kapcsolatos sűrűségvizsgálat.

## Tesztelés

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

A `tests/miri_mem.rs` szimulációs része a Miri Tree Borrows és szigorú forrásellenőrzés alatt fut; a valódi loopback része Linuxon és macOS-on ezer keep-alive kapcsolatot állít, kinyomtatja a `ktls_cnt`-et, `user_tls_size`-t, `rss_delta_kb`-t és `kb_per_conn`-t, és ellenőrzi, hogy a deskriptorok száma visszatért az induláshoz. Amikor Linuxon `ktls` engedélyezve van és a kernel betöltötte a `tls` modult, a `ktls_cnt` legyen 1000, a `user_tls_size` 0; egyébként user-space TLS-re tér vissza, kapcsolatanként 2 KB-nál kevesebb foglalással.
