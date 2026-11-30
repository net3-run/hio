[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Клиенти HTTP-и маҳаллии тредӣ барои hio.

Он URL-ро бо пули пайвастҳо, пакомҳои HTTP/1.1, multiplexing-и HTTP/2, HPACK, DNS, TLS ва JSON-ро дар як қабат ҷойгир мекунад, вале ҳар як қисм аз дигарон ҷудост: ҳар пайваст танҳо ба як ядро тааллуқ дорад, ҳолат бо `Rc`, `RefCell` ва `Cell` идора мешавад, дар роҳи гарм на қулф ва на амалиёти атомӣ вуҷуд надоранд.

Қабати боло метавонад мисли клиентҳои маъмул `get`, `post` ва `.await` навишт; қабати поён ҳанӯз пули пайвастҳои яядро ва пайвастҳои multiplexed-ро такроран истифода мебарад; middleware бо `AsyncFn`-и Rust 2024 ҷамъ шудааст, тамоми занҷир дар давраи компилатсия моноизатсия мешавад, `Box<dyn ...>`-ро ҳосил намекунд.

## Хусусиятҳои асосӣ

- Яядро бе қулф: пули пайвастҳо, jadval-и оқимҳо, нафезаҳои оқим ҳама бо соҳибдории тред моделсозӣ шудаанд ва байни ядрӯҳо тақсим нестанд.
- Такроран истифодаи пайвастҳо: пайвастҳои кушои HTTP/1.1 бо сайт баргардонӣ мешаванд, пас аз холӣ шудани ҷавоби `keep-alive` худбахуд ба пу бармегарданд; пайвастҳои HTTP/2 бо сайт доимӣ ва такроран истифода мешаванд.
- Музоҳироти худкори протокол: TLS мувофиқи `AlpnPolicy` `h2` ва `http/1.1`-ро пешниҳод мекунад, пас аз дастидоштан бо `alpn_protocol` оқими multiplexed ё пайвастии пакомӣ интихоб мешавад; дар матни оддӣ HTTP/2 prior knowledge-ро мустақиман истифода бурдан мумкин аст.
- Боркунии бе копия: `.body_file(file, offset, len)` дар пайвастҳои матни оддӣ ё kernel offload бо `send_file` мегузарад; дар TLS-и фазои корбар худбахуд ба хондан-навиштани муғайяшуда бармегардад, ҳаргиз ҳимояи сабрро партояд намешавад.
- Гирфтан бе копия: `chunk_managed`-и HTTP/2 блокҳои рамҳои пулӣшударо мустақиман бармегардонад; HTTP/1.1 нахӯши навиштаҳоро аз пайваст мехонад ва фавран нафезаро бармегардонад.
- Middleware-и моноизатсия: `AsyncFn`, `Next`, `pipe` ва `Middleware` лӯлаи бе boxing-ро ташкил медиҳанд; такрор, тайм-аут ва сари ҳушуд ҳама дар давраи компилатсия инлайн мешаванд.
- Ҳимояи сахти пакомҳо: ихтилофи `Content-Length`, ҳамзамон будани `Transfer-Encoding` ва `Content-Length`, obs-fold ва дигар хатарҳои request smuggling ҳама рад карда мешаванд.
- JSON-и интихобӣ: танҳо вақти фаъолшудани хусусияти `json` `sonic-rs` ворид мешавад; сохтани поён вобастагии JSON надорад.

## Оғози тез

Намунаи зер мувофиқ бо `examples/req_basic.rs`; дар бекэнди симулосии муайян сервери keep-alive-ро оғоз мекунад ва ба тартиб middleware-и такрор, middleware-и сари ҳушуд, `get`/`post`-и маҳаллии тред ва `into_buf`-ро намоиш медиҳад.

```rust
//! Намунаи HTTP/1.1, ки дар бекэнди симулосии муайян иҷро мешавад.
//!
//! Барнома аввал дар дохили равон сервери keep-alive-ро оғоз мекунад, ҷавоби аввалро ҳаддираҳбун қатъ мекунад, то middleware-и такрор кор дошта бошад,
//! сипас бо клиентҳои типдор ва функсияҳои осони маҳаллии тред дархостҳо фиристонида мешаванд.
//! Дар тамоми раванд socket-ҳои воқеӣ истифода намешаванд, бинобар ин дар ҳар платформа фавран иҷро мешавад.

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

/// Аксар шумораи байтҳоеро, ки сервери намуна дар як маротиба мехонад.
const READ_CHUNK: usize = 4096;

/// Ҷисми ҷавобе, ки сервер пас аз пайвастшавии муқаррарӣ бармегардонад.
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

    // Дахости аввал ба ҷавоби қатъшуда мерасад, middleware-и такрор пайвасти нав мекушояд ва муваффақ мешавад.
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

    // Middleware-и сар ба дахости оддӣ як ҳудуд мегузорад.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Роҳи осон аз клиенти поёнии маҳаллии тред истифода мебарад.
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

    // Конструктори middleware танҳо қимати оддӣ аст; ин сатр намоиш медиҳад, ки бе доштани клиент низ қимати ёрдамкунандаи сар созӣ мумкин аст.
    let _mid = header_mid("x-example", "value");
  });
}

/// Боз хондан ва навиштани бештар байтҳо ба `buf`; дар охири дархуст `false`-ро бармегардонад.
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

/// Яке сари дархостро мехонад ва дарозии онро бармегардонад.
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

/// Хизматрасонии дахости keep-alive; ҷавоби аввал ҳаддираҳбун қатъ шудааст.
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

## Кушодаҳои хусусиятҳо

Дар ҳолати поён ҳеҷ вобастагии интихобӣ фаъол нест.

- `json`: codec-и `sonic-rs`-ро фаъол мекунад, `.json_body()`, `Response::json()` ва `DefaultResponse::json()`-ро илова мекунад.
- `tls`: `hio_tls` ва `rustls`-ро фаъол мекунад, HTTPS, музоҳироти ALPN ва `ClientBuilder::with_tls_cfg`-ро илова мекунад.
- `ktls`: болои `tls`, қабати сабри TLS-ро ба ядрои Linux супорӣ мекунад; пас аз дастидоштан пайваст дигар ҳолати TLS-и фазои корбарро ишғол намекунad; вақте ядро модули `tls`-ро бор накарда бошад, худбахуд ба фазои корбар бармегардад.

Дар вобастагиҳои `Cargo.toml` мувофиқи ниёз кушоед; масалан JSON ва TLS-ро якҷо фаъол кунед: `features = ["json", "tls"]`.

## Клиент

`ClientBuilder::new(driver)` як драйвер қабул мекунад; пас аз сохтан `Client`-и clone-шаванда ҳосил мешавад. Clone танҳо ҳисобкунандаи ишоратро як бор зиёд мекунад; тамоми handle-ҳо пули пайвастҳо, parser ва созмони TLS-ро мутақобила мекунанд.

Созмониҳои маъмулӣ:

- `with_timeout(Duration)`: муҳлати поёнии тамоми дархост; `.timeout()` метавонад барои ҳар дархост иваз шавад.
- `with_pool_cfg(PoolCfg)`: ҳадди аксари пайвастҳои кушои ҳар сайт ва умумӣ, вақти зиндагии пайвастҳои кушо.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` ё `H2PriorKnowledge`.
- `with_default_header(name, value)`: вақте дархост ин ҳудуд надорад, мегузорad.
- `with_max_redirect(u32)`: поён 5 аст; агар 0 гӯзоред, ба redirect пайравӣ намешавад.
- `with_resolver(Resolver)`: parser-и поёнии DNS-ро иваз мекунад.
- `with_clock(Rc<dyn Clock>)`: соатеро, ки барои timestamp-и кушод истифода мешавад, иваз мекунад; дар таҳлиси муайян драйвери симулёрӣ ворид мекунад.
- `with_tls_cfg(ClientConfig)`: созмони rustls-еро, ки ҷонибидор сохтанидааст, истифода мебарад; дар вақти сохтан ҳам `alpn_protocols`-ро иваз мекунад ва гирифтани калиди оқимро фаъол мекунад.
- `with_root_cert(der)`: ба созмони поён як ланги боварии DER илова мекунад.

Маҷмӯи сертификатҳои рӯи TLS-и поён холӣ аст; барои HTTPS бояд ланги боварӣ ё созмони пурраро мустақиман пешниҳод кунед, агар на, дастидоштан аз сабаби натавонани санҷиши сертификати сервер ноком мешавад.

```rust
// `system_root_li()` китоби сертификатҳои платформаро мехонад, рӯйхати `CertificateDer`-ро бармегардонад.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Метавон танҳо `.with_root_cert(der)`-ро фиристод, то як ланги боварӣ илова шавад.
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

`Client` `get`, `post`, `put`, `delete`, `head` ва `request(method, url)`-ро пешниҳод мекунад. Усубҳои `RequestBuilder` ҳама занҷирӣ аст:

- `header(name, value)`: ҳудуди нав илова мекунад; ном ба ҳарфҳои хурд табдил дода мешавад.
- `body_buf(impl IoBuf)`: пешниҳоди диданӣ-шаванда-ро ба ҷисми ҳафиза копия мекунад.
- `body_local(LocalBuf)`: ҷисми ҳафизаро мустақиман супорӣ мекунад, боз копия намешавад.
- `body_file(file, offset, len)`: нақшаи файлро ба ҳисоби ҷисми дархост мегирад.
- `timeout(Duration)`: муҳлати ин дархостро иваз мекунад.
- `json_body(&T)`: ба JSON serialize мекунад ва намуди мундариҷаро мегузорad.
- `send()`: бо лӯлаи поён мефиристад.
- `send_with(mid)`: дар берун аз `Client::execute` як қабати middleware илова мекунад.
- `into_request()`: танҳо URL-ро parse мекунад ва `Request`-ро бармегардонад, барои ҷамъшавии хизматҳои худмуайян омода аст.

`Response` пешниҳод мекунад:

- `status()`: `StatusCode`, бо `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` ва `is_informational()`.
- `header(name)`: ҳудуди аввалро бо ном меҷӯяд, ба ҳарфи калон-хурд ғайрибояд аст.
- `header_li()`: тамоми ҳудудҳоро бо тартиби хат бармегардонад.
- `chunk_managed()`: қисми навбатии `LocalBuf`-ро бармегардонад; дар охир `None` бармегардонад.
- `into_buf()`: боқимондаи ҷисми ҷавобро дар як `LocalBuf` ҷамъ мекунад.
- `json::<T>()`: боқимондаи ҷисми ҷавобро ба JSON decode мекунад.

Намуди ҷисми дархост ва коди ҳолат мувофиқан `Body`, `Method`, `StatusCode` ва `HeaderPair` аст; `Method::custom` усули худиро мувофиқи синтаксиси token-и RFC 9110 санҷиш мекунад.

## Middleware

Middleware бар `AsyncFn` такя медиҳад: хизмат ҳар гуна `AsyncFn(Request) -> Result<Response>` аст, middleware `AsyncFn(Request, Next<&S>) -> Result<Response>` аст. `pipe` ҳардуеро ҷамъ мекунад, `Middleware` натиҷаи ҷамъшударо баш интиқол медиҳад; тамоми занҷир бе тақсими динамикӣ аст.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Middleware-ҳое, ки бояд созмони худро нигоҳ доранд, бо `Mid` иҷро мешаванд: усули `run`-и он хизмати дохилӣ-ро ҳамчун параметри ҷинсӣ мегирад, бинобар ин функсияҳои ёрдамкунанда ном кардани намуди мушаххиси хизматро лозим намедиҳад ва ҳамон тавр пурра моноизатсия мешаванд.

- `retry_mid(RetryCfg)`: танҳо усулҳои idempotent-ро такрор мекунад; поён ду бор такрор мешавад. `RetryCfg` `with_max_retry`, `with_delay`, `with_backoff` ва `with_retry_if`-ро дастгирӣ мекунад; санҷиши дохилӣ `UnexpectedEof`, reset-и пайваст, broken pipe ва тайм-аутро фаро мегирад. Дархостҳое, ки ҷисми ҷавобашон боз истифода намешавад (масалан файли кушода), такрор намешаванд.
- `timeout_mid(Duration)`: муҳлати як маротиба кӯшиш; тайм-аут `ReqError::Timeout`-ро бармегардонад.
- `header_mid(name, value)`: вақте ҳудуд нест, мегузорad.
- `bearer_auth_mid(token)`: `authorization: Bearer <token>`-ро мегузорad.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` middleware-и аслӣ `AsyncFn`-ро пайваст мекунад, `Middleware::with_mid` конструктори `Mid`-ро пайваст мекунад; ҳарду метавонанд боззанҷирӣ ҷамъ шаванд.

## Клиенти поёнии маҳаллии тред

`install_default_client(client)` як клиенти мушаххисро ба треди ҷорӣ насб мекунад, `clear_default_client()` онро тоза мекунад. Пас аз он метавон функсияҳои озодро мустақиман фиристод, бе лозими доштани клиент:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Функсияҳои озод `get`, `post`, `put`, `delete`, `head` ва `request(method, url)`-ро дар бар мегиранд, `DefaultRequestBuilder` бармегардонанд; пас аз фиристодан `DefaultResponse` ҳосил мешавад. Ҷои поёнӣ бо `thread_local! { LazyCell<RefCell<Option<...>>> }` нигоҳ дошта мешавад, вақти истифода нашудан ҳафиза ҷудо намешавад.

Ин роҳи осон лозим аст, ки намуди мушаххиси драйверро пинҳон кунад, бинобар ин дар ҳар фиристодан як future-и маҳаллӣ ба дохил мегиряд; `Client`-и типдор ва тамоми лӯлаи middleware бе boxing мемонад. Вақте клиент насб нашуда бошад, фиристодан `ReqError::NoDefaultClient`-ро бармегардонад.

## Такроран истифодаи пайвастҳо ва музоҳироти протокол

Пайвастҳои HTTP/1.1 бо сайт ба `ConnPool` ҷойгир мешаванд. Вақте ҷисми ҷавоб пурра холӣ шуда ва `keep-alive` амалӣ бошад, иҷора бо `mark_reusable` ба пу бармегардад; пайвастҳое, ки пешрақ бароварда, хатои протокол доштанд ё тайм-аут шудаанд, мустақиман пӯшида мешаванд. Ҳуки баргардониши 1 Hz дар иҷроамалкунӣ пайвастҳои кушои гузаштаро тоза мекунад; `Client::idle_conn_cnt()` ва `idle_site_cnt()` барои назорати ҳолати пу истифода мешаванд.

Пайвастҳои HTTP/2 бо сайт дар ядрои яядро нигоҳ дошта мешаванд; дахостҳои мутанаккари як пайваст ҳар кадом `H2Stream`-и мустақил доранд. Пас аз гирифтани `GOAWAY`, ноками интиқол ё пӯшидани пайваст, ҷустуҷӯи навбатӣ онро дур мекунад ва агар лозим бошад нав месозад; дар ядро ҳадди сайҳо гузошта шудааст, агар аз ҳаддаш беш барвад, аввал пайвастҳои ноомалӣ тоза мешаванд.

Вақти интихобии протокол:

- Матни оддӣ бо `H2PriorKnowledge`: `TcpStream`-ро мустақиман ҷудо мекунад ва HTTP/2 prior knowledge мефирастад.
- Матни оддӣ бо дигар сиёсатҳо: HTTP/1.1 истифода мешавад.
- TLS: пас аз дастидоштан ALPN-ро мехонад; агар `h2` музоҳира шавад, оқими TLS-ро ҷудо мекунад ба HTTP/2, агар на, HTTP/1.1 истифода мешавад.

Агар хостгоҳи URL адади IPv4 ё IPv6 бошад, пайвастшавӣ мустақиман сурат мегирад ва ҷустуҷӯи DNS ибор нашудааст; хостгоҳҳои дигар мувофиқи Happy Eyeballs v2-и RFC 8305 кор карда мешаванд: ҷустуҷӯи AAAA ва A бо ҳамзамон, бо тартиби зинаи оилаҳо, ҳар 250 миллисекунда пайвасти навбатӣ оғоз мешавад, аввали муваффақ ғолиб мешавад ва бозмонда кӯшишҳоро бекор мекунад. Ноками ҷустуҷӯи яке аз оилаҳо ё холӣ будан дигар оиларо дер некунад.

Redirect поён то 5 қабат аст, 301, 302, 303, 307 ва 308 дастгирӣ мешаванд. Дархостҳои ғайри-idempotent барои 303 ва 301/302 ба `GET` табдил дода шуда ва ҷисми дархост партофта мешавад, ҳамзамон ҳудудҳое, ки вобаста ба ҷисми дархостанд, нест карда мешаванд; 307/308 усул ва ҷисми такроршаванда-ро нигоҳ медоранд, агар такрор ғайриимкон бошад, ҷавоб бо ҳамон ҳолат бармегардонида мешавад. `Location`-и нисбӣ мувофиқи RFC 3986 ҷамъ мешавад, ишораҳои танҳо ба fragment мисли `#fragment` роҳи ҷорӣ ва query string-ро нигоҳ медоранд, қабати ғайри-масъадӣ `authorization`, `cookie`, `proxy-authorization` ва `host`-и кӯҳноро нест мекунад. Вақте шумораи қабатҳо тамом шавад, `ReqError::TooManyRedirect` бармегардонида мешавад; агар `with_max_redirect`-ро 0 гӯзоред, redirect пайравӣ намешавад ва мустақиман ҷавоби `3xx` бармегардонӣ мешавад.

## Сохтори модулҳо

- `src/client.rs`: клиент, builder, дархост ва ҷавоб, клиенти поёнӣ ва тақсими протокол.
- `src/mid.rs`: middleware-и `AsyncFn`, `Next`, `pipe`, `Middleware` ва такрор, тайм-аут, гирифтани сар.
- `src/auth.rs`: parse-и URL ва authority-и 24-байтаи дар дохил.
- `src/pool.rs`: пули пайвастҳои кушо бо назорати сайҳо ва ҳаҷми умумӣ ва ӯки баргардонӣ.
- `src/h1.rs`: санҷиши пакомҳои HTTP/1.1, parse-и сарҳо, decode-и chunked ва encode-и дархост.
- `src/hpack.rs`: jadval-и статистики RFC 7541, codec-и Huffman-и стандартӣ ва jadval-и динамики 4 KB.
- `src/h2.rs`: codec-и рамҳои RFC 9113, идоракунии оқими дуҷониба, машинаи ҳолати оқим ва даромади пайваст.
- `src/error.rs`: `ReqError`-и мутаваққиф, хатоҳои вобастаҳо бо шакли шаффоф интиқол меёбанд.
- `tests/client.rs`: ҳолатҳои end-to-end барои HTTP/1.1, HTTP/2, боркунии файл, redirect, JSON, middleware, клиенти поёнӣ ва TLS.
- `tests/h2.rs`: ҳолатҳои regression барои codec-и HPACK, машинаи ҳолати рамҳо, идоракунии оқим, бекоркунӣ ва бигардонӣ.
- `tests/miri_mem.rs`: бекоркунӣ, такрори нима-пакет, бекоркунии сад оқим, баргашти пу ба сифр ва санҷиши зичии ҳазор пайваст.

## Таҳлис

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Қисми симулосии `tests/miri_mem.rs` дар зер Tree Borrows ва санҷиши сахти сарчашмаи Miri иҷро мешавад; қисми воқеии loopback дар Linux ва macOS ҳазор пайвисти keep-alive месозад, `ktls_cnt`, `user_tls_size`, `rss_delta_kb` ва `kb_per_conn`-ро мебарорад ва санҷиш мекунад, ки шумораи дескрипторҳо ба оғоз баргардонида шудааст. Дар Linux, агар `ktls` фаъол бошад ва ядро модули `tls`-ро бор карда бошад, `ktls_cnt` бояд 1000 ва `user_tls_size` бояд 0 бошад; агар на, ба TLS-и фазои корбар бармегардад ва ҳар пайваст камтар аз 2 KB ишғол мекунад.
