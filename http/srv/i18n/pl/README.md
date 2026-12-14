# hio_srv

Serwer HTTP biblioteki hio, domyślnie obsługuje HTTP/1.1, a za pomocą funkcji można włączyć HTTP/2 i HTTP/3.

Nagłówki żądań są parsowane in-place w oknie odczytu, trasy i middleware są łączone w czasie kompilacji w typy generyczne, a odpowiedzi obsługują buforowanie jednorazowe i przesyłanie strumieniowe. Każde połączenie pozostaje na rdzeniu, który je przyjął; w ścieżce żądania nie ma `Arc`, blokad, obiektów `dyn` ani opakowanych future.

## Główne cechy

- Parsowanie nagłówków żądań bez kopiowania: nazwy pól i wartości to zakresy bajtów w oknie odczytu, bez kopiowania do `String`; skanowanie SIMD, tabela tokenów RFC 9110 i dekodowanie chunked pochodzą z `hio_http1`, a klient i serwer współdzielą to samo bezpieczne jądro.
- Ścisła ochrona przed request smuggling: odrzucanie jednoczesnego wystąpienia `Content-Length` i `Transfer-Encoding`, powtórzeń długości, obs-fold i znaków kontrolnych, a także ograniczanie rozmiaru nagłówków i liczby pól.
- Obsługa pustego ciała żądania, ciała z `Content-Length` oraz z `Transfer-Encoding: chunked`; wszystkie są dekodowane do `LocalBuf`.
- `H1Conn` może odczytać ciało żądania do jednego `LocalBuf` lub dostarczać je po blokach; ścieżka w `Router` przed dystrybucją zbiera całe ciało żądania, więc funkcja obsługująca zawsze otrzymuje pełną zawartość.
- Odpowiedzi obsługują buforowanie jednorazowe i przesyłanie strumieniowe po blokach; uchwyt do przesyłania strumieniowego to `ChunkTx`.
- `StreamBody::deferred` i `ChunkTx::write_head` umożliwiają opóźnione wysłanie nagłówków odpowiedzi; synchroniczny `ChunkTx::release_head` jest używany przez strażnika `Drop`; oba mogą służyć do implementacji bariery zapisu nagłówków na wyższym poziomie.
- Gdy zapis do połączenia się nie powiedzie, kanał jest natychmiast zamykany, a wysyłanie w `ChunkTx` zgłasza błąd, dzięki czemu współwątek biznesowy może zostać natychmiast anulowany.
- Generyczny `Router` obsługuje `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge` oraz `layer`.
- Opcjonalna funkcjonalność `tls` wykonuje uzgadnianie po stronie serwera w oparciu o `hio_tls`.
- Opcjonalna funkcjonalność `h2` zapewnia serwer HTTP/2: HPACK, multipleksowane strumienie, kontrola przepływu, parsowanie `PRIORITY`, `PING`, `RST_STREAM` oraz `GOAWAY`.
- Opcjonalna funkcjonalność `h3` zapewnia serwer HTTP/3 w oparciu o `hio_quic`: ramki RFC 9114, QPACK RFC 9204, podsłuchiwanie dwuścieżkowe TCP i UDP na tym samym porcie oraz wykrywanie `Alt-Svc`. Wyłączenie tej funkcjonalności powoduje, że żaden kod HTTP/3 ani QUIC nie zostanie skompilowany.
- Połączenia TLS są dystrybuowane zgodnie z ALPN; w przypadku połączeń w tekście jawnym najpierw wykrywana jest preambuła h2c, a żądania HTTP/1.1 mogą być przekazywane do parsera HTTP/1.1 bez oczekiwania na preambułę.
- Strumieniowe odpowiedzi HTTP/2 nadal wykorzystują `ChunkTx` i barierę opóźnionych nagłówków, z kontrolą przepływu i sygnalizacją przeciążenia; gdy druga strona resetuje strumień, strona biznesowa jest natychmiast przerywana.
- Eleganckie zakończenie działania realizowane jest za pomocą blokadu Ctrl+C/SIGTERM dostarczanego przez `hio_signal::ShutdownFlag` i `watch_ctrl_c`, z oczekiwaniem na zakończenie bieżących połączeń w oknie opróżniania.

## Użycie

Poniższy przykład odpowiada plikowi `examples/hello.rs`.

```rust
use hio::{Runtime, rt::current_net_core, signal::ShutdownFlag};
use hio_srv::{Response, Router, Server};

fn main() -> hio::IoResult<()> {
  let rt = Runtime::new()?;
  rt.block_on(async {
    let app = Router::new()
      .get("/", || async { Response::ok("hello") })
      .get("/health", || async { Response::ok("ok") });
    Server::on(current_net_core(), "127.0.0.1:8080")?
      .with_shutdown_flag(ShutdownFlag::new())
      .serve(app)
      .await
  })
}
```

Ten crate udostępnia jedynie jawne metody sterowane odbiorem: `Server::on` i `Server::with_listener`. Ukryte metody pobierające bieżący kontekst wykonania, `bind` i `with_ctrl_c`, są dostarczane przez interfejs nadrzędny [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), aby uniknąć odwrotnej zależności pakietu protokołu od interfejsu nadrzędnego.

## Interfejsy

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; parametry punktu końcowego QUIC i tabeli QPACK dla `serve_h3`; limit połączeń i czasy oczekiwania są pobierane z `SrvCfg`.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` i `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; przed opóźnionym wysłaniem nagłówka nadal można wywoływać `header`, `set_cookie` oraz `set_status`.
- `Layer` i `Service`: kontrakt dla oprogramowania pośredniczącego, opakowujący usługę wewnętrzną przez wartość.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: limity nagłówka i treści żądania, połączenia długotrwałe, czas oczekiwania na pojedynczy odczyt, całkowity budżet na nagłówek, okno opróżniania oraz `with_max_stream_limit`; `with_head_timeout` ustawia `head_timeout` jako całkowity budżet na nagłówek, ograniczając kolejno: uzgadnianie TLS, wykrywanie HTTP/2 w tekście jawnym, preambułę po uzgadnianiu oraz czas od pierwszego bajtu nagłówka do pełnego nagłówka żądania; w przypadku HTTP/3 pojedynczy nagłówek żądania również podlega temu samemu budżetowi; na już nawiązanym połączeniu oczekiwanie na bezczynność keep-alive pozostaje ograniczone wyłącznie przez `read_timeout`.
## Układ plików

- `src/server.rs`: powiązanie `Server`, podsłuchiwanie, eleganckie zakończenie działania oraz dystrybucja protokołów.
- `src/router.rs`, `src/layer.rs`: generyczne routowanie, dopasowywanie metod oraz warstwy oprogramowania pośredniczącego.
- `src/ctx.rs`, `src/body.rs`, `src/http.rs`: typy wspólne, takie jak kontekst żądania, ciało żądania i wersja HTTP.
- `src/response.rs`, `src/write.rs`: buforowane odpowiedzi, `StreamBody`, `ChunkTx` oraz bariera zapisu nagłówków.
- `src/h1/`: połączenia HTTP/1.1 i widoki nagłówków; gramatyka kadrów, podział pól oraz dekodowanie chunked pochodzą z `hio_http1`, a `scan.rs` zachowuje wyłącznie specjalizację po stronie serwera.
- `src/h2/`: połączenia HTTP/2 i tabele strumieni; `conn/` jest podzielony na dystrybucję, kadry, cykl życia, pompę i stany.
- `src/h3/`: widoki nagłówków HTTP/3 i korutyny zapisu.

## TLS

Po włączeniu cechy `tls` przekaż `hio_tls::TlsAcceptor` do `Server::with_tls`. Gdy cecha nie jest włączona, nie wprowadza się zależności TLS.

## HTTP/2

Włącz cechę `h2`. Domyślna kompilacja nadal zawiera tylko HTTP/1.1; gdy cecha nie jest włączona, nie dodaje się żadnych zależności.

Połączenia TLS są dystrybuowane na podstawie ALPN: po negocjacji `h2` przechodzi się do połączenia HTTP/2, po negocjacji `http/1.1` lub braku negocjacji protokołu — do HTTP/1.1, a pozostałe protokoły są zamykane. Serwer deklaruje obsługiwane protokoły za pomocą wbudowanych stałych:

```rust
// Konfiguracja serwera rustls wymienia protokoły ALPN obsługiwane przez ten serwis.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Połączenia w tekście jawnym wykrywają preambułę połączenia HTTP/2, porównując bajty kolejno i zatrzymując się przy pierwszym niedopasowaniu. Dzięki temu krótkie żądania HTTP/1.1 są przekazywane parserowi HTTP/1.1 bez oczekiwania na dalsze bajty; bajty odczytane podczas wykrywania są odtwarzane bez zmian dla tego parsera.

Gdy funkcja obsługi odczyta `Version::Http2` w żądaniu HTTP/2, nadal korzysta z tego samego zestawu `Ctx`, `Router`, `Response`, `StreamBody` i `ChunkTx`. Buforowana odpowiedź jest kodowana jako kadr `HEADERS` oraz ograniczone kontrolą przepływu kadry `DATA`; odpowiedź strumieniowana przed wysłaniem nagłówków przestrzega bariery opóźnienia nagłówków, a następnie każdy blok danych jest dzielony zgodnie z rozmiarem kadrów po stronie odbiorcy oraz oknami wysyłania na poziomie połączenia i strumienia. Gdy odbiorca wyśle `RST_STREAM`, dany strumień jest natychmiast przerywany, a następne wywołanie `ChunkTx::send` po stronie biznesowej zwraca `StreamClosed`. `SrvCfg::with_max_stream_limit` ustawia publikowaną na zewnątrz maksymalną liczbę jednoczesnych strumieni.

Podczas wyłączania połączenie wysyła `GOAWAY` zawierający pierwszy odrzucony numer strumienia, odrzuca nowe strumienie i oczekuje na zakończenie już przyjętych strumieni. Po opróżnieniu tabeli strumieni lub wygaśnięciu okna połączenie jest zamykane.

## HTTP/3

Włączenie cechy `h3` umożliwia podłączenie transportu QUIC i stosu protokołu HTTP/3; gdy cecha nie jest włączona, w kompilacji nie ma żadnego kodu HTTP/3 ani QUIC.

`Server::serve_h3` wiąże gniazdo UDP pod tym samym adresem, co nasłuch TCP, i jednocześnie obsługuje oba transporty. Połączenia HTTP/1.1 i HTTP/2 działają przez TCP, a połączenia QUIC przez UDP, gdzie są przekształcane w strumienie żądań HTTP/3. Oba transporty współdzielą ten sam `Router`, ten sam przełącznik wyłączania oraz ten sam zestaw `Ctx`, `Response`, `StreamBody` i `ChunkTx`: gdy funkcja obsługi odczyta `Version::Http3`, pozostałe zachowanie jest w pełni zgodne z HTTP/1.1 i HTTP/2. Opóźnienie nagłówków odpowiedzi i strumieniowe ciała odpowiedzi korzystają z tej samej bariery zapisu nagłówków i semantyki anulowania.

Po zakończeniu dowolnej pętli `serve_h3` zatrzymuje pozostałe transporty i zwraca błąd, który spowodował zakończenie. Normalne wyłączenie oraz zakończenie opróżniania QUIC zwracają `Ok`.

Konfiguracja TLS dla QUIC musi zawierać `hio_h3::ALPN_H3`. Gdy klient dowie się o punkcie końcowym za pomocą `Alt-Svc`, łączy się z tym samym portem przez UDP.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` oraz `Response::with_alt_svc` dodają do odpowiedzi HTTP/1.1, HTTP/2 i HTTP/3 nagłówek `Alt-Svc: h3=":PORT"; ma=86400`. Jeśli odpowiedź już zawiera pole `alt-svc`, zachowywana jest jego oryginalna wartość; gdy port wynosi 0, pole jest ignorowane. Jeśli QUIC jest terminowany przez serwer proxy, wystarczy przekazać port samego serwera proxy.

Gdy klient wyśle `STOP_SENDING` dla strumienia odpowiedzi, korutyna zapisu HTTP/3 jest natychmiast budzona. Korutyna odrzuca odbiornik ciała odpowiedzi, a następne wywołanie `ChunkTx::send` po stronie biznesowej od razu zwraca `StreamClosed`, dzięki czemu generator strumieniowych wywołań RPC nie musi czekać na żądanie, które nigdy się nie zakończy.

Podczas gorącego restartu punkt końcowy QUIC przekazuje w DCID wysyłanym przez serwer numer generacji i numer rdzenia. Program eBPF `SK_REUSEPORT` kieruje pakiety z krótkimi nagłówkami ze starej generacji z powrotem do gniazda posiadającego ich klucze, a nowe pakiety Initial są kierowane zgodnie z bieżącą generacją. Po aktywacji przełącznika wyłączania stary punkt końcowy wysyła `GOAWAY` z pierwszym odrzuconym numerem strumienia, odrzuca nowe żądania i kontynuuje obsługę wszystkich już przyjętych strumieni; po opróżnieniu punktu końcowego kończy działanie.
