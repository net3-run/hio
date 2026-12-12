[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Thread-local klient HTTP dla hio.

Zbija URL, pulę połączeń, komunikaty HTTP/1.1, multiplexowanie HTTP/2, HPACK, DNS, TLS i JSON na jednej warstwie, przy czym każdy komponent jest od siebie niezależny: każde połączenie należy wyłącznie do jednego rdzenia, a stan zarządzany jest przez `Rc`, `RefCell` i `Cell`; ścieżki gorące są bez bloków i operacji atomowych.

Warstwa wyższa pozwala pisać `get`, `post` i `.await` jak w typowym kliencie, a pod spodem nadal działa pula połączeń per rdzeń i multiplexowane połączenia; middleware jest łączone przez `AsyncFn` z Rusta 2024, cały łańcuch jest monomorfizowany w czasie kompilacji i nie generuje `Box<dyn ...>`.

## Główne cechy

- Pojedynczy rdzeń, bez bloków: pula połączeń, tablica strumieni i okna przepływu są modelowane według własności wątkowej – nie są współdzielone między rdzeniami.
- Wiele użyć połączeń: nieaktywne połączenia HTTP/1.1 są odzyskiwane per serwis; po opróżnieniu odpowiedzi `keep-alive` automatycznie wracają do puli; połączenia HTTP/2 pozostają stałe per serwis i są ponownie wykorzystywane.
- Automatyczna negocjacja protokołu: TLS według `AlpnPolicy` oferuje `h2` i `http/1.1`; po handshake` wybiera się multiplexowane lub komunikatowe połączenie na podstawie `alpn_protocol`; w komunikacji jawnej można od razu zastosować prior knowledge HTTP/2.
- Zero-copy upload: `.body_file(file, offset, len)` korzysta z `send_file` na połączeniach jawnych lub odciążonych w jądrze; na TLS w przestrzeni użytkownika automatycznie przechodzi na szyfrowane odczyty i zapisy, nigdy nie omijając ochrony rekordów.
- Zero-copy receive: `chunk_managed` w HTTP/2 zwraca bezpośrednio zpoolowane bloki ramek; HTTP/1.1 kopiuje okno odczytu z połączenia i natychmiast je zwraca.
- Monomorfizowany middleware: `AsyncFn`, `Next`, `pipe` i `Middleware` tworzą rurociąg bez boxingowania; ponowienia, timeouty i nagłówki uwierzytelniania są inlinowane w czasie kompilacji.
- Ścisła ochrona komunikatów: konflikty `Content-Length`, współistnienie `Transfer-Encoding` i `Content-Length`, obs-fold oraz inne ryzyka request smuggling są odrzucane.
- Opcjonalny JSON: `sonic-rs` jest wprowadzane dopiero przy włączeniu funkcji `json`; domyślne zbudowanie nie zawiera zależności od JSON.

## Szybki start

Poniższy przykład odpowiada `examples/req_basic.rs` – uruchamia w-processowy serwer keep-alive na deterministycznym symulowanym backendzie, kolejno demonstrując middleware ponowień, middleware nagłówka uwierzytelniania, thread-local `get`/`post` oraz `into_buf`.

```rust
//! Demonstracja HTTP/1.1 na deterministycznym symulowanym backendzie.
//!
//! Program najpierw uruchamia w-processowy serwer keep-alive, celowo obcina pierwszą odpowiedź, żeby middleware ponowień miało robotę,
//! a następnie wysyła żądania zarówno przez typowany klient, jak i funkcje wygodne thread-local.
//! Cały czas bez dotykania rzeczywistych gniazd, więc kończy się natychmiast na każdej platformie.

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

/// Maksymalna liczba bajtów, które serwer demonstracyjny odczytuje jednorazowo.
const READ_CHUNK: usize = 4096;

/// Ciało odpowiedzi zwracane przez serwer po nawiązaniu normalnego połączenia.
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

    // Pierwsze żądanie spotyka obciętą odpowiedź – middleware ponowień otwiera nowe połączenie i osiąga sukces.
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

    // Middleware nagłówka wstrzykuje pole do zwykłego żądania.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Ścieżka wygodna korzysta z domyślnego klienta thread-local.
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

    // Konstruktor middleware to zwykła wartość; ten wiersz tylko demonstruje, że można skonstruować pomocniczą wartość nagłówka bez trzymania klienta.
    let _mid = header_mid("x-example", "value");
  });
}

/// Czyta kolejne bajty do `buf`, zwracając `false` po końcu wejścia.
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

/// Przeczytuje jeden nagłówek żądania i zwraca jego długość.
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

/// Obsługuje żądanie keep-alive; pierwsza odpowiedź jest celowo obcięta.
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

## Przełączniki funkcji

Domyślnie nie włączono żadnych opcjonalnych zależności.

- `json`: włącza kodowanie/dekodowanie `sonic-rs`, dodaje `.json_body()`, `Response::json()` i `DefaultResponse::json()`.
- `tls`: włącza `hio_tls` i `rustls`, dodaje HTTPS, negocjację ALPN oraz `ClientBuilder::with_tls_cfg`.
- `ktls`: na bazie `tls` przenosi warstwę rekordów TLS do jądra Linuxa; po handshake` połączenie nie zajmuje stanu TLS w przestrzeni użytkownika; gdy jądro nie ma załadowanego modułu `tls`, automatycznie wraca do przestrzeni użytkownika.

Włączaj w zależnościach `Cargo.toml` w miarę potrzeby, np. jednoczesne włączenie JSON i TLS: `features = ["json", "tls"]`.

## Klient

`ClientBuilder::new(driver)` przyjmuje sterownik; po zbudowaniu otrzymujemy klonowalny `Client`. Klonowanie zwiększa licznik referencji o jeden; wszystkie uchwaile dzielą pulę połączeń, parser i konfigurację TLS.

Popularne konfiguracje:

- `with_timeout(Duration)`: domyślny limit czasu dla całego żądania; `.timeout()` pozwala nadpisać per-żądanie.
- `with_pool_cfg(PoolCfg)`: górna granica nieaktywnych połączeń per serwis i globalnie, czas przeżycia nieaktywności.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` lub `H2PriorKnowledge`.
- `with_default_header(name, value)`: wstrzykiwane, gdy żądanie nie zawiera tego pola.
- `with_max_redirect(u32)`: domyślnie 5; ustawienie na 0 wyłącza podążanie za przekierowaniami.
- `with_resolver(Resolver)`: zastępuje domyślny resolver DNS.
- `with_clock(Rc<dyn Clock>)`: zastępuje zegar używany do znaczników czasu nieaktywności; w testach deterministycznych przekazuje się symulowany sterownik.
- `with_tls_cfg(ClientConfig)`: używa konfiguracji rustls zbudowanej przez wywołującego; przy budowaniu nadal nadpisuje `alpn_protocols` i włącza ekstrakcję kluczy przepływu.
- `with_root_cert(der)`: dodaje kotwicę zaufania DER do domyślnej konfiguracji.

Zbiór certyfikatów korzenia w domyślnej konfiguracji TLS jest pusty – dla HTTPS trzeba jawnie podać kotwicę zaufania lub pełną konfigurację, inaczej handshake zawiedzie z powodu braku weryfikacji certyfikatu serwera.

```rust
// system_root_li() odczytuje systemową bazę certyfikatów, zwracając listę CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Można też wywołać tylko .with_root_cert(der), żeby dodać pojedynczą kotwicę zaufania.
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

`Client` udostępnia `get`, `post`, `put`, `delete`, `head` oraz `request(method, url)`. Metody `RequestBuilder` są łańcuchowe:

- `header(name, value)`: dodaje pole; nazwa jest normalizowana do małych liter.
- `body_buf(impl IoBuf)`: kopiuje widoczny prefiks do ciała w pamięci.
- `body_local(LocalBuf)`: przenosi ciało w pamięci bezpośrednio, bez kopiowania.
- `body_file(file, offset, len)`: używa zakresu pliku jako ciała żądania.
- `timeout(Duration)`: nadpisuje limit czasu dla bieżącego żądania.
- `json_body(&T)`: serializuje do ciała JSON i ustawia typ zawartości.
- `send()`: wysyła przez domyślny rurociąg.
- `send_with(mid)`: owija dodatkową warstwą middleware wokół `Client::execute`.
- `into_request()`: tylko parsuje URL i zwraca `Request`, ułatwiając składanie niestandardowych usług.

`Response` udostępnia:

- `status()`: `StatusCode` z metodami `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` i `is_informational()`.
- `header(name)`: szuka pierwszego pola według nazwy, niezależnie od wielkości liter.
- `header_li()`: zwraca widoki wszystkich pól w kolejności liniowej.
- `chunk_managed()`: zwraca kolejny kawałek `LocalBuf`; po zakończeniu zwraca `None`.
- `into_buf()`: agreguje pozostałe ciało odpowiedzi do jednego `LocalBuf`.
- `json::<T>()`: dekoduje pozostałe ciało odpowiedzi z JSON.

Typy ciała żądania i kodów statusu to odpowiednio `Body`, `Method`, `StatusCode` i `HeaderPair`; `Method::custom` waliduje niestandardowe metody według składni token z RFC 9110.

## Middleware

Middleware opiera się na `AsyncFn`: usługa to dowolny `AsyncFn(Request) -> Result<Response>`, a middleware to `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` łączy oba, a `Middleware` dalej owija wynik składu; cały łańcuch jest bez dysponowania dynamicznego.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Middleware wymagający zapisania konfiguracji implementuje `Mid`: jego metoda `run` przyjmuje wewnętrzną usługę jako parametr generyczny, więc funkcje pomocnicze nie muszą nazywać konkretnego typu usługi – pozostaje pełna monomorfizacja.

- `retry_mid(RetryCfg)`: ponawia tylko metody idempotentne; domyślnie dwa ponowienia. `RetryCfg` obsługuje `with_max_retry`, `with_delay`, `with_backoff` i `with_retry_if`; wbudowane kryteria obejmują `UnexpectedEof`, reset połączenia, zerwany potok i timeout. Żądania z niepowtarzalnym ciałem (np. otwarty plik) nie są ponawiane.
- `timeout_mid(Duration)`: limit czasu dla pojedynczej próby; po przekroczeniu zwraca `ReqError::Timeout`.
- `header_mid(name, value)`: wstrzykiwane, gdy pole jest nieobecne.
- `bearer_auth_mid(token)`: wstrzykuje `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` podłącza surowe middleware `AsyncFn`, a `Middleware::with_mid` podłącza konstruktory `Mid`; oba można łączyć łańcuchowo na przemian.

## Domyślny thread-local klient

`install_default_client(client)` instaluje konkretnego klienta w bieżącym wątku; `clear_default_client()` go usuwa. Następnie można bezpośrednio wywoływać funkcje wolne, bez jawnego trzymania klienta:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Funkcje wolne obejmują `get`, `post`, `put`, `delete`, `head` oraz `request(method, url)`; zwracają `DefaultRequestBuilder`, a po wysłaniu dostajemy `DefaultResponse`. Domyślny slot jest przechowywany w `thread_local! { LazyCell<RefCell<Option<...>>> }` – nieprzydzielony, gdy nieużywany.

Ta wygodna ścieżka wymaga usunięcia konkretnego typu sterownika, więc każde wywołanie boxuje lokalny future; typowany `Client` i cały rurociąg middleware pozostają bez boxingowania. Gdy klient nie jest zainstalowany, wysłanie zwraca `ReqError::NoDefaultClient`.

## Wiele użyć połączeń i negocjacja protokołu

Połączenia HTTP/1.1 trafiają do `ConnPool` per serwis. Gdy ciało odpowiedzi jest całkowicie opróżnione i `keep-alive` jest ważne, leasing wraca do puli przez `mark_reusable`; połączenia porzucone przedwcześnie, z błędem protokołu lub timeoutem są zamykane bezpośrednio. Haczyk odzyskiwania 1 Hz na executorze sprząta przeterminowane nieaktywne połączenia; `Client::idle_conn_cnt()` i `idle_site_cnt()` pozwalają obserwować stan puli.

Połączenia HTTP/2 są przechowywane w single-core map per serwis; wiele żądań na tym samym połączeniu trzyma niezależne `H2Stream`. Po otrzymaniu `GOAWAY`, awarii transmisji lub zamknięciu, kolejne przeszukanie usuwa połączenie i tworzy nowe w razie potrzeby; mapa ma limit serwisów – po przekroczeniu najpierw wydalane są niedostępne połączenia.

Przy wyborze protokołu:

- Komunikacja jawna + `H2PriorKnowledge`: bezpośrednio dekomponuje `TcpStream` i wysyła prior knowledge HTTP/2.
- Komunikacja jawna + inne strategie: używa HTTP/1.1.
- TLS: po handshake` odczytuje ALPN; jeśli negocjowany jest `h2`, dekomponuje strumień TLS i wchodzi w HTTP/2, w przeciwnym razie używa HTTP/1.1.

Gdy host URL to literal IPv4 lub IPv6, połączenie jest nawiązywane bezpośrednio, bez zapytania DNS; pozostałe hosty są obsługiwane według Happy Eyeballs v2 z RFC 8305: równoległe zapytania AAAA i A, przeplatanie według rodziny, inicjowanie kolejnego połączenia co 250 ms; pierwszy sukces wygrywa i anuluje pozostałe próby. Awaria lub puste zapytanie jednej rodziny nie blokuje drugiej.

Przekierowania domyślnie do 5 skoków; obsługiwane są 301, 302, 303, 307, 308. Przy 303 oraz 301/302 nieidempotentne żądania są konwertowane do `GET` z odrzuceniem ciała, a pola opisujące ciało są usuwane; 307/308 zachowują metodę i powtarzalne ciało – gdy nie można powtórzyć, odpowiedź zwracana jest bez zmian. Relatywne `Location` są scalane według RFC 3986; odwołania tylko do fragmentu typu `#fragment` zachowują bieżącą ścieżkę i łańcuch zapytania; przekroczenie źródła usuwa pola `authorization`, `cookie`, `proxy-authorization` i stary `host`. Po wyczerpaniu skoków zwracane jest `ReqError::TooManyRedirect`; ustawienie `with_max_redirect` na 0 wyłącza podążanie i zwraca bezpośrednio odpowiedź `3xx`.

## Struktura modułów

- `src/client.rs`: klient, builder, żądania i odpowiedzi, domyślny klient i dysponowanie protokołem.
- `src/mid.rs`: middleware `AsyncFn`, `Next`, `pipe`, `Middleware` oraz ponowienia, timeouty i wstrzykiwanie nagłówków.
- `src/auth.rs`: parsowanie URL i 24-bajtowy inline authority.
- `src/pool.rs`: pula nieaktywnych połączeń kontrolowana per serwis i globalnie oraz haczyki odzyskiwania.
- `src/h1.rs`: skanowanie komunikatów HTTP/1.1, parsowanie nagłówków, dekodowanie chunked i kodowanie żądań.
- `src/hpack.rs`: statyczna tablica RFC 7541, kanoniczny kod Huffman i 4 KB tablica dynamiczna.
- `src/h2.rs`: kodowanie/dekodowanie ramek RFC 9113, dwustronne sterowanie przepływem, automaty strumieni i wejście połączenia.
- `src/error.rs`: zjednoczone `ReqError`, przezroczyste przekazywanie błędów zależności.
- `tests/client.rs`: przypadki end-to-end dla HTTP/1.1, HTTP/2, uploadu plików, przekierowań, JSON, middleware, domyślnego klienta i TLS.
- `tests/h2.rs`: przypadki regresyjne kodowania HPACK, automatów ramek, sterowania przepływem, anulowania i budzenia.
- `tests/miri_mem.rs`: anulowanie, ponowienie połów pakietu, anulowanie stu strumieni, odzyskiwanie do zera i audyt gęstości tysiąca połączeń.

## Testy

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Część symulacyjna `tests/miri_mem.rs` działa pod Miri z Tree Borrows i ścisłym sprawdzaniem provenancji; część z prawdziwą pętlą loopback na Linuxie i macOSu tworzy tysiąc połączeń keep-alive, wypisuje `ktls_cnt`, `user_tls_size`, `rss_delta_kb` i `kb_per_conn` oraz sprawdza, że liczba deskryptorów wróciła do stanu początkowego. Na Linuxie z włączonym `ktls` i załadowanym modułem `tls` w jądrze `ktls_cnt` powinno wynosić 1000, a `user_tls_size` 0; w przeciwnym razie wraca się do TLS w przestrzeni użytkownika, z zużyciem poniżej 2 KB per połączenie.
