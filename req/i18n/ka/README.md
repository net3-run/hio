[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio-ს ფილარზე მოკავშირებული HTTP კლიენტი.

ის URL-ს, მიერთების აუზს, HTTP/1.1 შეტყობენებს, HTTP/2 მულტიპლექსირებას, HPACK-ს, DNS-ს, TLS-ს და JSON-ს ერთ სართულზე აერთიანებს, თუმცა თითოეული კომპონენტი მარტოხეულია: თითოეული მიერთება მხოლოდ ერთ კერას ეკუთვნის, მდგომარეობას `Rc`, `RefCell`, `Cell` მართავს, ცხელი გზაზე კი ღობილები და ატომური ოპერაციები არ არის.

ზედა ფენა ჩვეულებრივ კლიენტს მსგავსადაა – `get`, `post` და `.await` იწერება; ქვედა ფენა კვლავ იყენებს ერთკერის მიერთების აუზს და მულტიპლექსირებულ მიერთებებს; middleware Rust 2024-ის `AsyncFn`-ით კომბინირდება, მთლიანი ჯაჭვი კომპილაციის დროს მონოსტატიზდება და `Box<dyn ...>` არ ქმნის.

## ძირითადი მახასიათებლები

- ერთკერა, ღობილამოც: მიერთების აუზი, ნაკადის ცხრილი და სირჩოს ფანჯარა ყველა ფილარის მფლობლობით არის მოდელირებული და კერებს შორის არ იზიარება.
- მიერთების ხელახლა გამოყენება: HTTP/1.1 სიცარიელის მიერთებები საიტების მიხედვით აუზში ბრუნდება, `keep-alive` პასუხის გამორუგების შემდეგ ავტომატურად მიერთების აუზში ადის; HTTP/2 მიერთებები საიტების მიხედვით მუდმივია და ხელახლა გამოიყენება.
- პროტოკოლის ავტომატური შეთანხმება: TLS `AlpnPolicy`-ის მიხედვით აყავს `h2` და `http/1.1`, ხელის შეკრის შემდეგ `alpn_protocol`-ის მიხედვით ირჩევს მულტიპლექსირებას ან შეტყობენის მიერთებას; მკაფიო ტექსტში HTTP/2 წინასწარი ცოდნის პირდაპირი გამოყენება შესაძლებელია.
- ნულოვანი კოპირების ატვირთვა: `.body_file(file, offset, len)` მკაფიო ტექსტში ან ბირთვში გადატვირთულ მიერთებაზე `send_file`-ს იყენებს; მომხმარებლის მოდის TLS-ზე ავტომატურად უბრუნდება კრიფტოგრაფირულ წაკითხვა-დაწერას, რეკორდების დაცვას არასოდეს აგვლებს.
- ნულოვანი კოპირების მიღება: HTTP/2-ის `chunk_managed` პირდაპირ აუზში დამუშავებულ ჩარჩოებს აბრუნებს; HTTP/1.1 მიერთიდან წაკითხვის ფანჯარას ერთხელს კოპირებს და立აუბედველად აბრუნებს.
- მონოსტატიზებული middleware: `AsyncFn`, `Next`, `pipe` და `Middleware` შექმნიან ნულოვანი შეფუთვის კანალს; retry, ვადის გასვლა და ავთენტიფიკაციის ჯიხვა ყველა კომპილაციის დროს ინლაინდება.
- მკაცრი შეტყობენების დაცვა: წინააღმდეგობითი `Content-Length`, `Transfer-Encoding` და `Content-Length`-ის პარალელური არსებობა, obs-fold და სხვა მოთხოვნების მიტაცვის რისკები – ყველა უარდება.
- ვარუდი JSON: `sonic-rs` მხოლოდ `json` ფუნქციონალის გააქტიურების შემთხვევაში ჩართავს, ნაგულისხმევ აწყობაში JSON-ის დამოკიდებულება არ არის.

## სწრაფი დაწყება

ქვემოთ მოცემული მაგალიტი შეესაბამება `examples/req_basic.rs`-ს; განსაზღვრადი მსგავსი უკანა პლანზე აყენებს keep-alive სერვერს და თანმიმდევრულად ასაჩქარებს retry middleware-ს, ავთენტიფიკაციის ჯიხვის middleware-ს, ფილარზე მოკავშირებულ `get`/`post`-ს და `into_buf`-ს.

```rust
//! HTTP/1.1 დემონსტრაცია, რომელიც განსაზღვრადი მსგავსი უკანა პლანზე მუშაობს.
//!
//! პროგრამა ჯერ პროცესში აყენებს keep-alive სერვერს, ეყონი მონაკვეთით კვეთს პირველ პასუხს, რათა retry middleware-ს გასაღალის საშუალება მიეცეს,
//! შემდეგ გამოაგზავნის მოთხოვნებს ტიპიზებული კლიენტისა და ფილარზე მოკავშირებული გასაწევი ფუნქციების გავლით.
//! მთლიანი პროცესის განმავლობაში რეალური სოკეტები არ შეეხება, ამიტომ ნებისმიერ პლატფორმაზე მყისიერად იტარება.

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

/// დემონსტრაციის სერვერის ერთჯერადი წაკითხვის მაქსიმალური ბაიტების რაოდენობა.
const READ_CHUNK: usize = 4096;

/// მიერთების სტაბილური მდგომარეობის შემდეგ სერვერის მიერ დაბრუნებული პასუხის სხეული.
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

    // პირველი მოთხოვნა ეყონი მონაკვეთით კვეთილ პასუხს ემყარება, retry middleware დამატებითი მიერთების გახსნის შემდეგ წარმატებით აბრუნდება.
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

    // ჯიხვის middleware ჩვეულებრივ მოთხოვნაში ერთ მინიშვნას ატყობს.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // გასაწევი გზა ფილარზე მოკავშირებულ ნაგულისხმევ კლიენტს იყენებს.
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

    // middleware-ის კონსტრუქტორი უბრალო მნიშვნოობაა; ეს სტრიქონი მხოლოდ იმას აჩვენებს, რომ კლიენტის მფლობლობის გარეშეც შეიძლება შექმნას ჯიხვის დამხმარე მნიშვნოობა.
    let _mid = header_mid("x-example", "value");
  });
}

/// მუდმივად კითხულობს დამატებით ბაიტებს და წერს `buf`-ში; შეყვანის დასრულებისას ბრუნავს `false`.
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

/// კითხულობს ერთ მოთხოვნის ჯიხვს და აბრუნებს მის სიგრძეს.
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

/// ამბავს keep-alive მოთხოვნებს; პირველი პასუხი ეყონი მონაკვეთით კვეთილია.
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

## ფუნქციონალური გასხმაჯები

ნაგულისხმევად რომელიმე ვარუდი დამოკიდებულება არ არის გააქტიურებული.

- `json`: აყავს `sonic-rs` კოდირება/დეკოდირება, იმატება `.json_body()`, `Response::json()` და `DefaultResponse::json()`.
- `tls`: აყავს `hio_tls` და `rustls`, იმატება HTTPS, ALPN შეთანხმება და `ClientBuilder::with_tls_cfg`.
- `ktls`: `tls`-ის თავზე TLS რეკორდების ფენას გადასცემს Linux ბირთვში; ხელის შეკრის შემდეგ მიერთებები აღარ იყენებენ მომხმარებლის მოდის TLS მდგომარეობას; თუ ბირთვში `tls` მატრიცული არ არის დატვირთული, ავტომატურად უბრუნდება მომხმარებლის მოდის TLS-ზე.

`Cargo.toml`-ის დამოკიდებულებებში საჭიროებისამებრ გახსენით, მაგალითად JSON და TLS ერთდროულად: `features = ["json", "tls"]`.

## კლიენტი

`ClientBuilder::new(driver)` მიიღებს ერთ მომქმედს; აწყობის შემდეგ მიიღება კლონირებადი `Client`. კლონირება მხოლოდ ერთხელს ზრდის მითითების რაოდენობას; ყველა ხელსაწემა იზიარებს მიერთების აუზს, განმტვრევს და TLS კონფიგურაციას.

ხშირად გამოყენებული კონფიგურაცია:

- `with_timeout(Duration)`: მთლიანი მოთხოვნის ნაგულისხმევ ვადა, `.timeout()` მოთხოვნის მიხედვით გადაწერა შესაძლებელია.
- `with_pool_cfg(PoolCfg)`: თითოეული საიტისა და ჯამური სიცარიელის მიერთების ზედადაღმული ზღვარი, სიცარიელის ხანგრძლივობა.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` ან `H2PriorKnowledge`.
- `with_default_header(name, value)`: მოთხოვნაში ამ მინიშვნის არარსებობის შემთხვევაში ინექტირება.
- `with_max_redirect(u32)`: ნაგულისხმევია 5; 0-ზე დაყენებისას რედაირექტი არ ითვლება.
- `with_resolver(Resolver)`: ნაგულისხმევ DNS განმტვრევის ჩანაცვლება.
- `with_clock(Rc<dyn Clock>)`: სიცარიელის მარკერისათვის გამოყენებული საათის ჩანაცვლება; განსაზღვრადი ტესტებში გადაეცემა მსგავსი მომქმედი.
- `with_tls_cfg(ClientConfig)`: გამოხმობის მხარის აწყობილი rustls კონფიგურაციის გამოყენება; აწყობის დროს მაინც გადაწერს `alpn_protocols`-ს და აკტივურებს სირჩოს გასაღების წარმოებულობას.
- `with_root_cert(der)`: ნაგულისხმევ კონფიგურაციას უმატებს ერთ DER თავსდადებით რჩილს.

ნაგულისხმევ TLS კონფიგურაციაში ფესვის სერტიფიკატების სია ცარიელია; HTTPS-ს ღიად აკეთებს თავსდადების რჩილი ან სრული კონფიგურაცია, წინააღმდეგ შემთხვევაში ხელის შეკრა სერვერის სერტიფიკატის ვალიდაციის შეუძლებლობის გამო წარუმატებლად დასრულდება.

```rust
// system_root_li() იკითხებს პლატფორმის სერტიფიკატების ბაზას და აბრუნებს CertificateDer სიას.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// შესაძლებელია მხოლოდ .with_root_cert(der) გამოძახილით ერთი თავსდადებით რჩილის დამატება.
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

`Client` გთავაზობთ `get`, `post`, `put`, `delete`, `head` და `request(method, url)`. `RequestBuilder`-ის მეთოდები ყველა ჯაჭვია:

- `header(name, value)`: მინიშვნის დამატება, სახელი ავტომატურად ქვედა რეგისტრში გარდაიქმნება.
- `body_buf(impl IoBuf)`: ხილული წინა ნაწილის მეხსიერებაში სხეულად კოპირება.
- `body_local(LocalBuf)`: მეხსიერებაში სხეულის პირდაპირი გადაცემა, კოპირების გარეშე.
- `body_file(file, offset, len)`: ფაილის დიაპაზონი მოთხოვნის სხეულად გამოყენება.
- `timeout(Duration)`: ამ მოთხოვნის ვადის გადაწერა.
- `json_body(&T)`: JSON სხეულად სერიალიზაცია და კონტენტის ტიპის დაყენება.
- `send()`: ნაგულისხმევ კანალში გაგზავნა.
- `send_with(mid)`: `Client::execute`-ის გარეთ კიდევ ერთი middleware ფენის გარსში აყენება.
- `into_request()`: მხოლოდ URL-ის განმტვრევა და `Request`-ის დაბრუნება, შექმნილია თვითნებურ სერვისების კომპოზიციისთვის.

`Response` ახსნის:

- `status()`: `StatusCode`, რომელსაც აქვს `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` და `is_informational()`.
- `header(name)`: სახელის მიხედვით პირველი მინიშვნის მოძიება, რეგისტრის მიუხედობით.
- `header_li()`: ყველა მინიშვნის ხილვას აბრუნებს კონვეია-ს წიგნში.
- `chunk_managed()`: შემდეგ `LocalBuf` ნაწილს აბრუნებს; დასრულებისას `None`-ს.
- `into_buf()`: დარჩენილი პასუხის სხეულს ერთ `LocalBuf`-ში ააგრობს.
- `json::<T>()`: დარჩენილი პასუხის სხეულს JSON-ად დეკოდირებს.

მოთხოვნის სხეულის და სტატუს-კოდის ტიპები შესაბამისად არის `Body`, `Method`, `StatusCode` და `HeaderPair`; `Method::custom` RFC 9110-ის token სინტაქსით ადგებს თვითნებურ მეთოდებს.

## Middleware

Middleware დაფუძნებულია `AsyncFn`-ზე: სერვისი ნებისმიერი `AsyncFn(Request) -> Result<Response>`-ია, middleware კი `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` აერთიანებს ორს, `Middleware` კი კომბინირებული შედეგს კიდევ უფრო აფუძნებს; მთელ ჯაჭვში დინამიური დისპატირება არ არის.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

კონფიგურაციის შენახვაზე საჭირო middleware `Mid`-ით რეალიზდება: მისი `run` მეთოდი შიდა სერვისს ჯენერიკულ პარამეტრად იღებს, ამიტომ დამხმარე ფუნქციებს კონკრეტული სერვისის ტიპის დასახელება არ სჭირდებათ, მაინც სრულად მონოსტატიზებულია.

- `retry_mid(RetryCfg)`: მხოლოდ იდემპოტენტი მეთოდების retry; ნაგულისხმევად ორჯერ retry. `RetryCfg` მხარს უჭერს `with_max_retry`, `with_delay`, `with_backoff` და `with_retry_if`; ჩასმული განსაზღვრება აფარებენ `UnexpectedEof`, მიერთების გადატვირთვას, მილების გაწყვეტას და ვადის გასვლას. პასუხის სხეულის განმეორებითი გამოყენების უუნარობის მოთხოვნები (მაგალითად გახსნილი ფაილი) retry-ს არ ექვემდებარებიან.
- `timeout_mid(Duration)`: ერთი მცდელობის ვადა; ვადის გასვლისას `ReqError::Timeout`-ს აბრუნებს.
- `header_mid(name, value)`: მინიშვნის არარსებობის შემთხვევაში ინექტირება.
- `bearer_auth_mid(token)`: ატყობს `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` პრიმიტიულ `AsyncFn` middleware-ს აერთებს, `Middleware::with_mid` კი `Mid` კონსტრუქტორს; ორივე მონაცვლეობით ჯაჭვურად კომბინირდება.

## ფილარზე მოკავშირებული ნაგულისხმევ კლიენტი

`install_default_client(client)` კონკრეტულ კლიენტს მიმდინარე ფილარზე აყენებს, `clear_default_client()` ხსნის. შემდეგ ლიბერალურ ფუნქციებს პირდაპირ გამოიძახებთ, კლიენტის ღია მფლობლობის გარეშე:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

ლიბერალური ფუნქციების სია მოიცავს `get`, `post`, `put`, `delete`, `head` და `request(method, url)`-ს, აბრუნებს `DefaultRequestBuilder`-ს, გაგზავნის შემდეგ მიიღება `DefaultResponse`. ნაგულისხმევ სლოტი `thread_local! { LazyCell<RefCell<Option<...>>> }`-ით ინახება და გამოყენების გარეშე არ გამოიყოფა.

ეს გასაწევი გზა კონკრეტული მომქმედის ტიპის ამოგდებას მოითხოვს, ამიტომ თითოეულ გამოძახებაზე ლოკალური future იფუძნება; ტიპიზებული `Client` და მთელი middleware კანალი ნულოვანი შეფუთვას ზრდის. კლიენტის დაყენებამდე გაგზავნა `ReqError::NoDefaultClient`-ს აბრუნებს.

## მიერთების ხელახლა გამოყენება და პროტოკოლის შეთანხმება

HTTP/1.1 მიერთებები საიტების მიხედვით `ConnPool`-ში ითავსება. პასუხის სხეულის სრულად გამორუგებისა და `keep-alive`-ის მოქმედების შემთხვევაში, ლეიაზი `mark_reusable`-ით აუზში ბრუნდება; ადრეული გარდამტყვევა, პროტოკოლის შეცდომა ან ვადის გასვლა – მიერთება პირდაპირ იხურება. ექსპონენცირის 1 Hz ციკლური ჰუქი აწმინდებს გასაგზავრ სიცარიელის მიერთებებს; `Client::idle_conn_cnt()`, `idle_site_cnt()` პოლის მდგომარეობისკენ ხილვას იძლევა.

HTTP/2 მიერთებები საიტების მიხედვით ერთკერის მაპში ინახება; ერთ მიერთებაზე მრავალი მოთხოვნა თითოეული დამოუკიდებელ `H2Stream`-ს ფლობს. მიერთების `GOAWAY` მიღების, გადაცემის შექცევის ან დახურვის შემდეგ, შემდეგი მოძიება მას წმენდს და საჭიროებისამებრ ახლას; მაპს აქვს საიტების ზღვარი, გადასვლას პირველ რიგში წმინდობს მიუწვდომელ მიერთებებს.

პროტოკოლის არჩევნისას:

- მკაფიო ტექსტი + `H2PriorKnowledge`: `TcpStream`-ის პირდაპირი განცალკევება, HTTP/2 წინასწარი ცოდნის გაგზავნა.
- მკაფიო ტექსტი + სხვა პოლიტიკა: HTTP/1.1-ის გამოყენება.
- TLS: ხელის შეკრის შემდეგ ALPN-ის წაკითხვა; თუ შეთანხმებულია `h2`, TLS ნაკადი განცალკევდება და გადადის HTTP/2-ზე, სხვა შემთხვევაში HTTP/1.1 გამოიყენება.

თუ URL-ის მასტერი IPv4 ან IPv6 ლიტერალურია, მიერთება პირდაპირ ხდება, DNS ჯილდო არ იმუშავება; სხვა მასტერები RFC 8305-ის Happy Eyeballs v2-ით ტრიალდება: AAAA და A პარალელურად ჯილდოვდება, ოჯახების მიხედვით ნაცვლადებულად მარტავდება, ყოველ 250 მილიწამში შემდეგი მიერთება იწყება, პირველი წარმატებული გრძელდება და დარჩენილი მცდელობები გაუქმდება. ერთი ოჯახის ჯილდოს შექცევა ან ცარილობა მეორეს არ შეაფერხებს.

რედაირექტი ნაგულისხმევად მაქსიმუმ 5 ხტოლას აკეთებს, მხარს უჭერს 301, 302, 303, 307, 308. 303-ის და 301/302-ის არაიდემპოტენტი მოთხოვნები `GET`-ად გარდაიქმნება და მოთხოვნის სხეული გადარტყამული იქნება, ერთდროულად ამიშვქება მოთხოვნის სხეულის აღმკვეთი მინიშვნებიც; 307/308 მეთოდსა და გამაყენებელ მოთხოვნის სხეულს ინარჩუნებს, განმეორებითი გამოყენების შეუძლებლობისას პასუხს უცვლელად აბრუნებს. relatvie `Location` RFC 3986-ით ერგება, `#fragment`-ის ტიპის მხოლოდ ფრაგმენტული მითითება მიმდინარე ბილიკსა და საკვები წრფეს ინარჩუნებს, წყაროს გადაკვეთის ხტოლა აწმინდებს `authorization`, `cookie`, `proxy-authorization` და ძველ `host` მინიშვნებს. ხტოლების ზღვრის ამოწურვისას `ReqError::TooManyRedirect`-ს აბრუნებს; `with_max_redirect` 0-ზე დაყენებისას რედაირექტი არ იგულისხმება და პირდაპირ `3xx` პასუხი ბრუნდება.

## მოდულების სტრუქტურა

- `src/client.rs`: კლიენტი, აგდამშენებელი, მოთხოვნა და პასუხი, ნაგულისხმევ კლიენტი და პროტოკოლის დისპატირება.
- `src/mid.rs`: `AsyncFn` middleware, `Next`, `pipe`, `Middleware` და retry, ვადის გასვლა, ჯიხვის ინექტირება.
- `src/auth.rs`: URL-ის განმტვრევა და 24 ბაიტიანი ინილიანი authority.
- `src/pool.rs`: საიტებისა და ჯამური რაოდენობით მართული სიცარიელის მიერთების აუზი და ციკლური ჰუქი.
- `src/h1.rs`: HTTP/1.1 შეტყობენების სკანირება, ჯიხვების განმტვრევა, ჩანჭრეკილი დეკოდირება და მოთხოვნის კოდირება.
- `src/hpack.rs`: RFC 7541 სტატიკური ცხრილი, სტანდარტული Huffman კოდირება/დეკოდირება და 4 KB დინამიური ცხრილი.
- `src/h2.rs`: RFC 9113 ჩარჩოების კოდირება/დეკოდირება, ორივემხრივი სირჩოს კონტროლი, ნაკადის მდგომარეობის მანქანა და მიერთების შესვლა.
- `src/error.rs`: გაერთიანებული `ReqError`, დამოკიდებულების შეცდომების გამჭვირვალე გადაცემა.
- `tests/client.rs`: HTTP/1.1, HTTP/2, ფაილის ატვირთვა, რედაირექტი, JSON, middleware, ნაგულისხმევ კლიენტი და TLS ჩვეულებრივი/სრული ტესტები.
- `tests/h2.rs`: HPACK კოდირება/დეკოდირება, ჩარჩოს მდგომარეობის მანქანა, სირჩოს კონტროლი, გაუქმება და გამოღვიძება – რეგრესიის ტესტები.
- `tests/miri_mem.rs`: გაუქმება, ნახევარ ჩანჭრეკილი retry, ასი ნაკადის გაუქმება, ციკლურ აუზში ნულოვანი და ათიას მიერთების სიმკვრივის აუდიტი.

## ტესტირება

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs`-ის მსგავსი ნაწილი Miri-ის Tree Borrows-ისა და მკაცრი წყაროს შემოწმების პირობებში მუშაობს; რეალური loopback ნაწილი Linux და macOS-ზე ადგენს ათას keep-alive მიერთებას, ატეხავს `ktls_cnt`, `user_tls_size`, `rss_delta_kb` და `kb_per_conn`-ს და შემოწმებს, რომ დესკრიპტორების რაოდენობა საწყის წერტილში ბრუნდება. Linux-ზე `ktls`-ის გააქტიურებისა და ბირთვში `tls` მატრიცულის ჩატვირთვის შემთხვევაში `ktls_cnt` უნდა იყოს 1000, `user_tls_size` – 0; სხვა შემთხვევაში მომხმარებლის მოდის TLS-ზე ბრუნდება და თითო მიერთების მოხმარება 2 KB-ზე ნაკლებია.
