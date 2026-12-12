[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Тэрэнна-лакальны HTTP-кліент для hio.

Яна аб'ядноўвае URL, пул злучэнняў, паведамленні HTTP/1.1, мультиплексаванне HTTP/2, HPACK, DNS, TLS і JSON на адным узроўні, але кожная частка працуе незалежна: кожнае злучэнне належыць толькі аднаму ядру, стан абслугоўваецца праз `Rc`, `RefCell`, `Cell`, а на гарачых шляхах адсутнічаюць блікі і атамавыя аперацыі.

Вышэйшыя слаі могуць пісаць `get`, `post` і `.await` так, як у звычайных кліентах, пры гэтым ніжні слой усё яшчэ выкарыстоўвае пул злучэнняў аднага ядра і мультиплексаваныя злучэнні; праміжныя слаі кампазуюцца праз `AsyncFn` Rust 2024, цэласны ланцуг манамафракізуецца ў кампіляцыйным рэжыме і не стварае `Box<dyn ...>`.

## Асноўныя асаблівасці

- Адно ядро без блікаў: пул злучэнняў, табліца патокаў і патокавае акно мадэлююцца паводле тэрэннага валодання, не перадаюцца паміж ядрамі.
- Повторнае выкарыстанне злучэнняў: неактыўныя злучэнні HTTP/1.1 па сайтах вяртаюцца ў пул; пасля поўнага чытання адказу з `keep-alive` яны аўтаматычна паставляюцца назад у пул; злучэнні HTTP/2 захоўваюцца па сайтах у пастаянным рэжыме і выкарыстоўваюцца паўтора.
- Аўтаматычнае перагаворванне пратаколаў: TLS паводле `AlpnPolicy` прапануе `h2` і `http/1.1`, пасля рукашыяння па `alpn_protocol` выбіраецца мультиплексаване або паведамленне; у тэксце можна безпосрэдна выкарыстоўваць HTTP/2 з папярэннім веданнем.
- Нулявае капіраванне пры загрузцы: `.body_file(file, offset, len)` у тэксце або на злучэннях з перадачай у ядро выкарыстоўвае `send_file`; ў карыстальніцкім TLS аўтаматычна пераходзіць на шыфраванае чытанне-запіс, ніколі не абыходзіць ахову запісаў.
- Нулявае капіраванне пры атрыманні: `chunk_managed` HTTP/2 непасрэдна вяртае пулаваныя рамкавыя блокі; HTTP/1.1 з злучэння копіруе акно і неахвярна вяртае яго.
- Монамафракізаваныя праміжныя слаі: `AsyncFn`, `Next`, `pipe` і `Middleware` утвараюць канвей без упакоўкі; паўторы, таймаўты і аўтарызацыйныя загалоўкі інлайнуцця ў кампіляцыйным рэжыме.
- Строгая абарона паведамленняў: канфліктныя `Content-Length`, `Transfer-Encoding` і `Content-Length` адначасова, obs-fold і іншыя рызыкі крадзежу запытаў адхіляюцца.
- Апцыяны JSON: `sonic-rs` ўводзіцца толькі пры ўключанай асаблівасці `json`, па замове зборка без JSON-залежнасцей.

## Хуткае пачатко

Наступны прыклад адпавядае `examples/req_basic.rs`, запуск тэрэнна-лакальнага keep-alive сэрвера на дэтэрмінаваным сімуляваным бэкэндзе, паслядоўна дэманструючы праміжны слой паўтораў, аўтарызацыйны праміжны слой, тэрэнна-лакальныя `get`/`post` і `into_buf`.

```rust
//! HTTP/1.1 дэманстрацыя на дэтэрмінаваным сімуляваным бэкэндзе.
//!
//! Праграма спачатку запускае ўнутры працэсу keep-alive сэрвер, наўмысна абрывае першы адказ, каб у праміжнага слоя паўтораў была справа,
//! затым адасляўвае запыты асобна праз тыпіраваны кліент і тэрэнна-лакальныя зручныя функцыі.
//! Увесь час не закранае рэчаісныя сакеты, таму можа неадкладна завяршыцца на любой платформе.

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

/// Макс. колькасць байтаў, якія дэманстрацыйны сэрвер чытае за адзін раз.
const READ_CHUNK: usize = 4096;

/// Цела адказу, якое сэрвер вяртае пасля нармальнага злучэння.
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

    // Першы запыт сутыкаецца з абрынутым адказам, праміжны слой паўтораў адкрывае другое злучэнне і паспяхова завершае.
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

    // Праміжны слой загалоўкаў уносіць адно поле ў звычайны запыт.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Зручны шлях выкарыстоўвае тэрэнна-лакальны кліент па замове.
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

    // Канструктар праміжнага слоя — простае значэнне; гэты радок толькі дэманструе, што загалоўнае дапаможнае значэнне можна пабудаваць без трымання кліента.
    let _mid = header_mid("x-example", "value");
  });
}

/// Працягвае чытаць больш байтаў у `buf`, вяртае `false`, калі уваход скончыўся.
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

/// Чытае загаловак запыту і вяртае яго даўжыню.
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

/// Абслугоўвае keep-alive запыты; першы адказ наўмысна абрваны.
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

## Перамыкачы асаблівасцей

Па замове нейкія апцыяныя залежнасці не ўключаны.

- `json`: ўключае `sonic-rs` для серыялізацыі і дэсерыялізацыі, дадае `.json_body()`, `Response::json()` і `DefaultResponse::json()`.
- `tls`: ўключае `hio_tls` і `rustls`, дадае HTTPS, ALPN-перагаворванне і `ClientBuilder::with_tls_cfg`.
- `ktls`: паверх `tls` перадае TLS-запісны слой у ядро Linux, пасля рукашыяння злучэнне больш не займае карыстальніцкі TLS-стан; калі ядро не загрузіла модуль `tls`, аўтаматычна пераходзіць у карыстальніцкі TLS.

У `Cargo.toml` адкрывайце патрэбныя ў залежнасцях, напрыклад адначасова ўключыце JSON і TLS: `features = ["json", "tls"]`.

## Кліент

`ClientBuilder::new(driver)` прымае драйвер, пасля пабудовы атрымліваецца кланюючы `Client`. Кланаванне толькі павялічвае лічыльнік спасылак на адзін, усе ручкі дзеляць пул злучэнняў, парсер і TLS-канфігурацыю.

Часта выкарыстоўваемыя наладкі:

- `with_timeout(Duration)`: зыходны дэдлайн цэлага запыту, `.timeout()` можна перакрыць для кожнага запыту.
- `with_pool_cfg(PoolCfg)`: максімальны лік неактыўных злучэнняў па сайце і агульным, час жыцця неактыўных.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` або `H2PriorKnowledge`.
- `with_default_header(name, value)`: ўносіцца, калі ў запіце адсутнічае гэтае поле.
- `with_max_redirect(u32)`: па замове 5; пры 0 неслідаваць за перанакіраваннямі.
- `with_resolver(Resolver)`: замяняе DNS-рэшальнік па замове.
- `with_clock(Rc<dyn Clock>)`: замяняе гадзіннік, які выкарыстоўваецца для тэстаў неактыўнасці, у дэтэрмінаваных тэстах перадаецца сімуляваны драйвер.
- `with_tls_cfg(ClientConfig)`: выкарыстоўвае rustls-канфігурацыю, пабудаваную выклікальнікам; пры пабудове ўсё яшчэ перакрывае `alpn_protocols` і ўключае вывад ключаў патоку.
- `with_root_cert(der)`: дадае адну DER-давераную калекцыю ў канфігурацыю па замове.

Канфігурацыя TLS па замове мае пусты набор каранных сертыфікатаў, для HTTPS трэба яўна даць давераныя калекцыі або поўную канфігурацыю, інакш рукашыяне не ўдастоскаецца з-за немагчымасці пацвердзіць сертыфікат сэрвера.

```rust
// system_root_li() чытае платформенныя сертыфікатныя хрыштальнікі, вяртае спіс CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Можа таксама толькі выклікаць .with_root_cert(der), каб дадаць адну давераную калекцыю.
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

`Client` прапануе `get`, `post`, `put`, `delete`, `head` і `request(method, url)`. Методы `RequestBuilder` — ланцужныя:

- `header(name, value)`: дадае поле, назва ўносіцца ў ніжнім рэгістры.
- `body_buf(impl IoBuf)`: капіруе бачны перадзакат у цела ў памяці.
- `body_local(LocalBuf)`: непасрэдна перадае цела ў памяці, без капіравання.
- `body_file(file, offset, len)`: інтэрвал файла як цела запыту.
- `timeout(Duration)`: перакрыць тэрмін гэтага запыту.
- `json_body(&T)`: серыялізуе ў JSON-цела і ўстанаўлівае тып змесці.
- `send()`: адасылае праз стандартны канвей.
- `send_with(mid)`: дадае яшчэ адзін праміжны слой навокал `Client::execute`.
- `into_request()`: толькі разбірае URL і вяртае `Request`, зручна для ўласнай кампазіцыі сэрвісаў.

`Response` адкрывае:

- `status()`: `StatusCode`, з `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` і `is_informational()`.
- `header(name)`: знаходзіць першае поле па назве, без уліку рэгістру.
- `header_li()`: вяртае ўсе загалоўныя заглыды ў лініі па лініі.
- `chunk_managed()`: вяртае наступны `LocalBuf` фрагмент, па заканчэнні вяртае `None`.
- `into_buf()`: збірае астатняе цела адказу ў адно `LocalBuf`.
- `json::<T>()`: дэсерыялізуе астатняе цела адказу ў JSON.

Цела запыту і тыпы кодаў стану — `Body`, `Method`, `StatusCode` і `HeaderPair`; `Method::custom` праверыць уласныя метады паводле токен-сінтаксісу RFC 9110.

## Праміжныя слаі

Праміжныя слаі грунтуюцца на `AsyncFn`: сэрвіс — любы `AsyncFn(Request) -> Result<Response>`, праміжны слой — `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` кампазуе абодва, `Middleware` далей абгортвае кампазіцыю, цэласны ланцуг без дынамічнага дыспатыравання.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Праміжныя слаі, якім трэба захоўваць канфігурацыю, рэалізуюцца праз `Mid`: яго метад `run` перадае унутраны сэрвіс як генеральны параметр, таму дапаможныя функцыі не павінны называць канкрэтны тып сэрвісу, усё цалкам манамафракізуецца.

- `retry_mid(RetryCfg)`: паўторы толькі для ідэмпаўтных метадаў; па замове два паўторы. `RetryCfg` падтрымлівае `with_max_retry`, `with_delay`, `with_backoff` і `with_retry_if`, ўбудаўленыя праверкі пакрываюць `UnexpectedEof`, рэсэт злучэння, разрыв трубаправода і таймаўты. Запыты з неўзнаўжным цэлам адказу (напрыклад, адкрыты файл) не паўторваюцца.
- `timeout_mid(Duration)`: тэрмін адной спробы, пры таймаўце вяртае `ReqError::Timeout`.
- `header_mid(name, value)`: ўносіцца, калі поле адсутнічае.
- `bearer_auth_mid(token)`: ўносіць `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` падключае першапачатковы `AsyncFn` праміжны слой, `Middleware::with_mid` падключае `Mid` канструктар, абодва могуць кампазавацца ў ланцуг па чарзе.

## Тэрэнна-лакальны кліент па замове

`install_default_client(client)` устаўляе канкрэтны кліент у бягучы тэрэн, `clear_default_client()` выдалае. Пасля гэтага можна безпосрэдна выклікаць свабодныя функцыі, без яўнага трымання кліента:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Свабодныя функцыі ўключаюць `get`, `post`, `put`, `delete`, `head` і `request(method, url)`, вяртаюць `DefaultRequestBuilder`, пасля адсылкі атрымліваецца `DefaultResponse`. Пазаказны слот захоўваецца праз `thread_local! { LazyCell<RefCell<Option<...>>> }`, не выкарыстоўваецца — не выдзяляецца.

Гэты зручны шлях патрабуе стэрэння канкрэтнага тыпу драйвера, таму пры кожным выкліку упакаўваецца адно лакальнае будучыня; тыпіраваны `Client` і ўвесь праміжны канвей застаюцца без упакоўкі. Калі кліент не ўстаўлены, адсылка вяртае `ReqError::NoDefaultClient`.

## Повторнае выкарыстанне злучэнняў і перагаворванне пратаколаў

Злучэнні HTTP/1.1 па сайтах паўстаўляюцца ў `ConnPool`. Калі цела адказу цалкам прачытана і `keep-alive` дзейнічае, рэнта зноў вяртае ў пул праз `mark_reusable`; павыдзелыя, пратакальныя памылкі або таймаўты злучэнні закрываюцца непасрэдна. 1 Hz прыборкавы гак на выканаўчым цыкле ачышчае састарэлыя неактыўныя злучэнні, `Client::idle_conn_cnt()`, `idle_site_cnt()` даюць назіраць за станам пула.

Злучэнні HTTP/2 захоўваюцца па сайтах у аднамоадным мапінгу, некалькі запытаў на адным злучэнні кожны мае ўласны не залежны `H2Stream`. Пасля атрымання `GOAWAY`, транспартавай хібнасці або закрыцця, наступнае пошук выдаліць яго і пры неабходнасці стварыць новае; мапінг мае абмежаванне па сайтах, пры перавышэнні спачатку эвалюцыяванне не даступныя злучэнні.

Выбар пратакола:

- Тэкст + `H2PriorKnowledge`: непасрэдна раскідаць `TcpStream`, адаслаць HTTP/2 папярэнне веданне.
- Тэкст + іншыя палітыкі: выкарыстоўваць HTTP/1.1.
- TLS: пасля рукашыяння прачытаць ALPN; калі перагаварана `h2`, раскідаць TLS-патока ў HTTP/2, інакш выкарыстоўваць HTTP/1.1.

Калі гаспадар URL — IPv4 або IPv6 літарал, злучэнне ўстанаўліваецца без DNS-запыту; іншыя гаспадары абрабцоўваюцца паводле Happy Eyeballs v2 RFC 8305: паралельныя запыты AAAA і A, інтэрляваная сартаўка па сям'ям, кожныя 250 мс запускаецца наступнае злучэнне, першы паспяхлівы перамагае і адменавае астатнія спробы. Памылка або пусты адказ адной сям'і не затрымлівае іншую.

Пераанакіраванні па замове да 5 скачкаў, падтрымліваюцца 301, 302, 303, 307, 308. 303 і неідэмпаўнтныя 301/302 ператвараюцца ў `GET` і цела запыту выдалаецца, адначасова выдалаюцца поля, якія апісваюць гэта цела; 307/308 захоўваюць метад і ўзнаўжанае цела, пры немагчымасці ўзнаўлення вяртаецца адказ як ёсць. Адносны `Location` аб'ядноўваецца паводле RFC 3986, `#fragment` і іншыя толькі фрагментныя спасылкі захоўваюць бягучы шлях і запытны радок, перасаронныя перанакіраванні выдалаюць `authorization`, `cookie`, `proxy-authorization` і старыя `host` поля. Пры вычарпанні скачкаў вяртаецца `ReqError::TooManyRedirect`; пры ўсталяванні `with_max_redirect` у 0 неслідаваць, непасрэдна вяртаецца `3xx` адказ.

## Структура модуляў

- `src/client.rs`: кліент, будоўнік, запыты і адказы, кліент па замове і пратакальнае расчараванне.
- `src/mid.rs`: `AsyncFn` праміжныя слаі, `Next`, `pipe`, `Middleware` і паўторы, таймаўты, ўноск загалоўкаў.
- `src/auth.rs`: разбірка URL і 24-байтныя інлайныя authority.
- `src/pool.rs`: неактыўны пул злучэнняў па сайтах і агульным абмежаванні і прыборкавы гак.
- `src/h1.rs`: сканаванне паведамленняў HTTP/1.1, разбірка загалоўкаў, дэкдаванне ўнутрыводных і кадзіроўка запытаў.
- `src/hpack.rs`: RFC 7541 статычная табліца, нарматыўны Huffman дэкдаванне/кадзіроўка і 4 KB дынамічная табліца.
- `src/h2.rs`: RFC 9113 рамкавае кадзіроўка/дэкдаванне, двухбаковае патокавае кіраванне, станавыя машыны патокаў і уваходныя злучэнні.
- `src/error.rs`: адзін `ReqError`, памылкі залежнасцей празпроўна перадаюцца.
- `tests/client.rs`: HTTP/1.1, HTTP/2, фалавыя загрузкі, перанакіраванні, JSON, праміжныя слаі, кліент па замове і TLS канцэр-да-канцэр выпадкі.
- `tests/h2.rs`: HPACK дэкдаванне/кадзіроўка, рамкавыя станавыя машыны, патокавае кіраванне, рэгрэсійныя выпадкі адмены і прачэння.
- `tests/miri_mem.rs`: адмены, паўторы паўпакетаў, адмена сотні патокаў, прыборка да нуля і аўдыт па тысячы злучэннях.

## Тэсты

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Сімлятыўная частка `tests/miri_mem.rs` запускаецца ў Miri з Tree Borrows і строгімі праверкамі крыніц; рэальны лупчасты частка на Linux і macOS ўстанаўлівае тысячу keep-alive злучэнняў, выводзіць `ktls_cnt`, `user_tls_size`, `rss_delta_kb` і `kb_per_conn`, і правервае, што колькасць апісаў вярнулася да пачатковага значэння. На Linux з `ktls` і загружаным модулем `tls` у ядры, `ktls_cnt` павінен быць 1000, `user_tls_size` павінен быць 0; інакш пераходзіць у карыстальніцкі TLS, на злучэнне менш за 2 KB.
