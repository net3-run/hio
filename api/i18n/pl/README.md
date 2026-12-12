# hio_api

Zintegrowany framework HTTP (HTTP/1.1, HTTP/2, HTTP/3) z dynamicznym cache'owaniem certyfikatów i strumieniowym przetwarzaniem wsadowym, oparty na asynchronicznym środowisku wykonawczym z lokalnością wątkową hio oraz binarnym kodowaniu/dekodowaniu kolumnowym [icode](https://atomgit.com/i18n-site/rs/tree/main/icode).

Żądania RPC jednolicie wykorzystują metodę PUT; dane wejściowe, wyjściowe oraz błędy biznesowe są kodowane za pomocą icode. Pojedyncze żądanie obsługuje wielokrotne równoległe wywołania oraz strumieniowe przesyłanie po stronie serwera, a na podstawie czystych konwencji i skanowania bez makr automatycznie generowane są inkrementalne wyliczenia oraz moduły wywołań po stronie przeglądarki.

## Cele projektowe

- Ujednolicony serwer wieloprotokołowy: domyślnie udostępniane jest HTTP/1.1, a TLS, HTTP/2 oraz w pełni autorskie QUIC i HTTP/3 są włączane na żądanie za pomocą odpowiednich funkcji, eksponując spójną abstrakcję routingu i odpowiedzi strumieniowych.
- Architektura bez blokad na poziomie wątków: kontynuowany jest model hio, w którym każdy rdzeń posiada wyłączną pętlę zdarzeń; ścieżki krytyczne nie wprowadzają blokad między rdzeniami, operacji atomowych ani dynamicznego rozpakowywania w dyspozytorze, a łańcuch middleware jest monomorfizowany w czasie kompilacji.
- Grupowe przetwarzanie wsadowe i wielokrotne strumienie: możliwe jest podpinanie niezależnych middleware do poszczególnych tras; równoległe wywołania na tej samej trasie są pakowane w jedno żądanie PUT, serwer wykonuje je równolegle i zwraca w kolejności ukończenia za pomocą jawnego strumienia z podziałem na ramki; obsługiwane jest również ciągłe przesyłanie po stronie serwera dla pojedynczego wywołania.
- Mechanizm bariery nagłówków wyjściowych: generator kodu w czasie kompilacji skanuje sygnatury interfejsów pod kątem SetCookie lub SetHeader i generuje RpcHandler::writes_head; serwer wstrzymuje wysyłanie nagłówków odpowiedzi aż do zakończenia wszystkich operacji zapisu nagłówków, a następnie po zebraniu wszystkich gotowych danych wysyła nagłówki zbiorczo i wznawia strumieniowe przesyłanie.
- Bezzablokowany dynamiczny cache certyfikatów na jednym rdzeniu: certyfikaty są ładowane na żądanie na podstawie SNI, a równoległe żądania są łączone; obsługiwane są certyfikaty wildcard oraz wywołania zwrotne po wygaśnięciu; ta sama instancja cache'u dostarcza osobne konfiguracje serwera TCP i QUIC w zależności od ALPN.
- Generowanie kodu oparte wyłącznie na konwencjach, bez makr: za pomocą analizy składni Rust skanowane są katalogi konfiguracyjne oraz publiczne funkcje asynchroniczne; inkrementalnie utrzymywane są wyliczenia funkcji i dyspozytorzy, w których identyfikatory nigdy nie są ponownie wykorzystywane; na wzór [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) generowane są moduły JS z optymalizacją tree-shakingu na żądanie oraz kompletne deklaracje typów.
- Transparentne automatyczne łączenie wsadowe i ponawianie CAPTCHA: środowisko wykonawcze przeglądarki wykonuje mikro-zadania według tras, automatycznie łącząc je w partie; wywołania strumieniowe po stronie serwera są wysyłane niezależnie i obsługują anulowanie; w przypadku kodu stanu CAPTCHA wyskakujące okna nie są łączone, a poszczególne wywołania są ponawiane niezależnie, przy czym poświadczenia są przekazywane z powrotem w nagłówkach żądania.
- Restart bez przerw i eleganckie wyłączanie: zintegrowano ShutdownFlag do sygnalizowania wyłączenia i opróżniania kolejków; dla Linuksa udostępniono proces gorącego restartu bez utraty pakietów, współpracujący z systemd, obejmujący migrację TCP oraz routowanie jądra QUIC oparte na kodowaniu DCID.

## Podział modułów

Katalog api zawiera wyłącznie zestawy RPC wyższego poziomu:

- api/core (hio_api_core): rdzeń strumieniowego przetwarzania wsadowego oparty na icode, definiujący jawne ramki odpowiedzi, kody stanu State, kontekst żądania Ctx i odczyt atrybutów, cache ekstraktorów w ramach tej samej partii, barierę nagłówków wyjściowych RpcHandler::writes_head oraz StreamTx.
- api/cookie (hio_api_cookie): middleware plików cookie urządzenia oraz ekstraktor DeviceId; pojedynczy plik cookie i zawiera identyfikator o stałej długości oraz datę wystawienia.
- api/captcha (hio_api_captcha): ekstraktor poświadczeń do ponawiania CAPTCHA, dekodujący bezpodszyjny base64url z nagłówka c.
- api/gen (hio_api_gen / hio-api-gen): narzędzie wiersza poleceń do skanowania składni Rust i generowania kodu; na podstawie clap_args analizuje parametry i wytwarza inkrementalne, stabilne wyliczenia Func, dyspozytor serwerowy, moduły kodowania/dekodowania frontendu oraz deklaracje typów.
- api/js: środowisko wykonawcze po stronie przeglądarki _.js, oferujące kolejkę mikro-zadań do automatycznego łączenia wsadowego, parsowanie strumieniowe z podziałem na ramki, niezależne ponawianie CAPTCHA oraz hooki dla kodów stanu.

## Ergonomia backendu

### Definiowanie interfejsów wyłącznie na podstawie konwencji, bez makr

Zgodnie z konwencją katalogową [hpc](https://github.com/i18n-site/hpc) publiczne podmoduły w katalogu głównym są skanowane i mapowane na odpowiednie grupy tras; publiczne funkcje asynchroniczne w podmodułach są bezpośrednio eksponowane jako interfejsy, bez konieczności oznaczania funkcji biznesowych makrami proceduralnymi.

Przykładowe mapowanie katalogów:

- pub mod pub_api w api/mod.rs jest eksponowane jako moduł trasy gen::pub_api
- pub async fn signin w api/auth.rs jest eksponowane jako interfejs w tej grupie

Parametry są automatycznie rozróżniane na etapie analizy składni według typu:

- Pierwotne elementy frameworka i uchwyty, w tym &Ctx, SetCookie, SetHeader oraz StreamTx, nie trafiają do listy parametrów frontendu.
- Ekstraktory są deklarowane jednolicie za pomocą Ext, na przykład Ext(user): Ext<AuthUser>; typy biznesowe podaje się w pełnej ścieżce, np. Ext<hio_srv_mw::Ip> lub Ext<hio_api_cookie::DeviceId>, a kontekst serwera automatycznie je pobiera.
- Wszystkie pozostałe parametry są mapowane na argumenty wejściowe wywołania frontendu zgodnie z kolejnością deklaracji; całość jest przesyłana w kodowaniu icode.

Przykład implementacji funkcji biznesowej:

```rust
use hio_api_core::{Ext, Result, SetCookie, State, StreamTx};
use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct User {
  pub id: u64,
  pub name: String,
}

#[derive(Encode, Decode)]
pub enum SigninErr {
  BadPassword,
  Locked,
}

// Wywołanie jednomianowe: gdy nie jest potrzebny niestandardowy typ błędu, drugi parametr generyczny można pominąć
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Niestandardowy ekstraktor oraz silnie typowany błąd biznesowy
pub async fn profile(
  user: Ext<AuthUser>,
  ip: Ext<hio_srv_mw::Ip>,
) -> Result<User, SigninErr> {
  let _ = ip;
  Ok(User {
    id: user.id,
    name: user.name,
  })
}

// Interfejs zapisujący nagłówek odpowiedzi: jeśli sygnatura zawiera SetCookie lub SetHeader, w wygenerowanym kodzie writes_head zostanie ustawiona wartość true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Zwracanie kodu stanu CAPTCHA z opcjonalnym ładunkiem challenge
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Błędy biznesowe są automatycznie konwertowane na silnie typowane ramki błędów za pomocą ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Strumieniowe przesyłanie po stronie serwera: ciągłe wysyłanie wpisów za pomocą StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // W przypadku zerwania połączenia przez klienta send zwraca błąd; funkcja natychmiast kończy działanie i zwalnia zasoby powiązane z zadaniami nadrzędnymi
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Ekstraktory i cache w ramach tej samej partii

Wszystkie równoległe wywołania w ramach tej samej partii współdzielą kontekst żądania Ctx. Po zaimplementowaniu Extract dla niestandardowego ekstraktora jego wynik jest buforowany w kontekście lokalnym dla wątku na podstawie TypeId, co zapobiega wielokrotnemu odpytywaniu stanu logowania lub bazy danych przez równoległe podwywołania.

```rust
use hio_api_core::{Ctx, Extract, Result, State};

pub struct AuthUser {
  pub id: u64,
  pub name: String,
}

impl Extract for AuthUser {
  async fn from_ctx(ctx: &Ctx) -> Result<Self> {
    let device = ctx.extract::<hio_api_cookie::DeviceId>().await?;
    let Some(user) = load_session(device.bin()).await? else {
      // Bezpośrednie przerwanie bieżącego podwywołania za pomocą kodu stanu frameworka
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Bariera nagłówków wyjściowych i wykonanie równoległe

Nagłówki odpowiedzi HTTP muszą zostać wysłane przed pierwszą ramką treści odpowiedzi; w przeciwnym razie serwer nie będzie już mógł wysłać Set-Cookie.

Generator kodu na podstawie sygnatury funkcji biznesowej generuje RpcHandler::writes_head(&self, func_id: u32) -> bool; serwer w zależności od tego, czy dana partia zawiera wywołania zapisujące nagłówki, przełącza tryb wyjścia:

- W przypadku zwykłej partii bez interfejsów zapisujących nagłówki zewnętrzne middleware po zapisaniu nagłówków natychmiast wysyła nagłówki odpowiedzi HTTP, a podwywołania są wykonywane równolegle i ich ramki zwracane w kolejności ukończenia.
- Gdy partia zawiera interfejsy piszące nagłówki, wszystkie podwywołania są nadal uruchamiane równolegle, ale wypisywanie nagłówków odpowiedzi HTTP jest wstrzymywane do momentu zakończenia wszystkich interfejsów piszących nagłówki; ramki zwykłych wywołań, które zakończyły się wcześniej, są tymczasowo przechowywane w buforze pamięci. Gdy ostatni interfejs piszący nagłówki zakończy działanie lub wyjdzie przedwcześnie, nagłówki odpowiedzi są łączone i natychmiast wysyłane, a następnie bufor jest opróżniany i przywracane jest bezpośrednie wyjście strumieniowe.

### Routing, middleware i uruchamianie

Routing wykorzystuje łańcuchowe składanie generyczne, umożliwiając współistnienie zwykłego routingu HTTP i routingu grupowego z obsługą wsadową; wszystkie trasy i middleware są łączone w czasie kompilacji jako pojedyncza instancja, bez narzutu dynamicznej dystrybucji. Warstwy są nakładane od wewnątrz na zewnątrz zgodnie z kolejnością rejestracji; warstwy zarejestrowane później znajdują się na zewnątrz i jako pierwsze otrzymują żądania.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Grupa publiczna: zamontowanie middleware do pliku cookie z identyfikatorem urządzenia
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Grupa uwierzytelniania: można w razie potrzeby podpiąć niezależne middleware, a następnie włączyć je do głównego routingu
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Zwykły routing HTTP
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Publiczne zewnętrzne middleware
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Plik cookie urządzenia w kontekście cross-domain wymaga jawnego włączenia poświadczeń
        .with_credential(true)
        // Nagłówek ponownej próby weryfikacji captcha wymaga jawnego dozwolenia
        .allow_header(CAPTCHA_HEADER),
    )
    .layer(BodyLimit::new(1024 * 1024))
    .layer(TraceLog::new());

  Server::bind("0.0.0.0:443")?
    .with_tls(tls_cfg)
    .with_ctrl_c()
    .serve(app)
    .await
}
```

Podstawowy hio_srv::Server udostępnia jawne punkty wejścia dla sterowania: Server::on(core, addr) oraz Server::with_listener(listener); po włączeniu funkcjonalności h3 można za pomocą with_alt_svc i serve_h3(app, h3_cfg) jednocześnie obsługiwać HTTP/1.1, HTTP/2 i HTTP/3 na tym samym porcie, współdzieląc ten sam zestaw tras, middleware i flagę wyłączenia.

### Middleware i narzędzia do obsługi żądań

Na podstawie [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) i [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) wyodrębniono middleware i ekstraktory lokalne dla wątku. Pliki cookie urządzenia są dostarczane przez `hio_api_cookie`, uniwersalne middleware HTTP przez `hio_srv_mw`, a poświadczenia weryfikacji captcha przez `hio_api_captcha`:

- CookieI: wykorzystuje wyłącznie jeden plik cookie o nazwie i, którego wartość to szesnastobajtowy identyfikator urządzenia połączony ze stałej długości czteroznakową datą wystawienia; w przypadku braku lub nieprawidłowej wartości generowane są losowe bajty, kodowane jako base64url i wysyłane. Atrybuty: HttpOnly, Secure, Path=/, Partitioned; okres ważności ustawiono na maksymalnie czterysta dni.
- Automatyczne odnowienie: gdy data wystawienia przekroczy domyślny około dwunastodniowy interwał odnawiania lub znajduje się w przyszłości, ponownie wysyłany jest ten sam plik cookie i zaktualizowana data wystawienia; żądania w obrębie interwału nie zapisują nagłówków odpowiedzi. Proxy brzegowe pobiera pierwsze 22 znaki jako stabilny klucz routingu.
- Strategia domeny: domyślnie stosowane jest CookieDomain::AUTO_TLD, które na podstawie wartości Host w żądaniu wyodrębnia końcową etykietę domeny głównej (liczbę etykiet można dostosować za pomocą with_tld_level); obsługiwane są również CookieDomain::fixed do określenia stałej domeny oraz CookieDomain::HOST_ONLY, która działa wyłącznie dla bieżącego Hosta.
- RealIp: domyślnie nie ufa nagłówkom żądań od proxy; po wywołaniu .trusted() analizuje rzeczywisty adres klienta w kolejności priorytetowej: CF-Connecting-IP, X-Real-IP, X-Forwarded-For; jeśli żaden nagłówek nie zostanie znaleziony lub zaufanie nie jest włączone, zwraca się do adresu zdalnej strony połączenia.
- CaptchaToken: odczytuje poświadczenie weryfikacji captcha zakodowane jako base64url z nagłówka żądania ponownej próby c i wstrzykuje je do kontekstu w celu weryfikacji przez interfejs.
- Cors: obsługuje CorsOrigin::Any, CorsOrigin::Echo oraz CorsOrigin::Fixed; automatycznie przechwytuje żądania preflight OPTIONS i zwraca 204; domyślnie zezwala wyłącznie na content-type, a nagłówek weryfikacji captcha jest dodawany za pomocą allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: na etapie middleware sprawdza maksymalną długość ciała żądania w bajtach; w przypadku przekroczenia zwraca 413 Payload Too Large.
- TraceLog: gdy włączony jest odpowiedni cel logowania Info, rejestruje metodę, ścieżkę, kod statusu, adres zdalnej strony oraz czas wykonania w mikrosekundach dla każdego żądania.

## Protokół liniowy i kody statusu

### Podział żądań i odpowiedzi na ramki

Metoda żądania jest stała i wynosi PUT, a ciało żądania zawiera pojedyncze CallLi zakodowane w icode:

- id_li: lista numerów kolejnych wywołań; numery w obrębie tej samej partii są wzajemnie niepowtarzalne
- func_li: lista numerów wyliczeń funkcji
- arg_li: lista bajtów zakodowanych w icode odpowiadających argumentom wejściowym

Odpowiedź zwraca HTTP 200; w strumieniu DATA protokołów HTTP/1.1 z Transfer-Encoding: chunked, HTTP/2 i HTTP/3 stosowane są ramki o jawnie określonej długości, których parsowanie jest niezależne od granic fragmentacji warstwy transportowej:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

W obrębie tej samej partii różne call_id są zwracane w kolejności faktycznego zakończenia; interfejsy strumieniowe serwera wysyłają dla tego samego call_id kolejno wiele ramek StreamItem, a na końcu ramkę StreamEnd lub ramkę błędu. Gdy call_id wynosi 0, oznacza to błąd ramowy na poziomie partii, np. niepowodzenie dekodowania całej partii, przekroczenie limitu liczby elementów lub rozmiaru.

### Definicje kodów statusu

Na poziomie niskopoziomowym do reprezentacji statusu pojedynczego wywołania stosowany jest typ u8; framework zachowuje następującą semantykę:

- Ok: wywołanie atomowe zakończone sukcesem; ładunek to bajty wartości zwróconej zakodowane w icode
- StreamItem: strumieniowe przesłanie pojedynczego elementu danych; ładunek to bajty typu elementu zakodowane w icode
- StreamEnd: normalne zakończenie strumieniowego przesyłania; ładunek jest pusty
- Err: błąd zwrócony przez warstwę biznesową; ładunek to bajty typu błędu interfejsu zakodowane w icode
- Captcha: wymagana weryfikacja „jestem człowiekiem"; ładunek to opcjonalne dane wyzwania weryfikacyjnego
- NeedSignin: użytkownik nie jest zalogowany lub stan logowania wygasł
- NoPermission: niewystarczające uprawnienia
- RateLimit: uruchomiono ograniczenie częstotliwości żądań
- MissFunc: numer funkcji nie istnieje lub został wycofany
- ArgsInvalid: niepowodzenie dekodowania ciała żądania, argumentów wejściowych lub nagłówka żądania weryfikacji captcha
- BatchLimit: liczba wywołań w pojedynczej partii lub rozmiar ładunku przekroczył limit
- Internal: nieoczekiwany błąd wewnętrzny po stronie serwera
- MiddlewareErr: middleware odrzuciło żądanie lub wystąpił błąd podczas jego wykonania

### Mechanizm ponownej próby weryfikacji captcha

Gdy wiele współbieżnych podwywołań jednocześnie wyzwala Captcha, front-end nie łączy okienek weryfikacyjnych, lecz dla każdego call_id niezależnie uruchamia zarejestrowaną przez użytkownika asynchroniczną funkcję weryfikacji captcha. Po uzyskaniu poświadczeń wysyłane jest pojedyncze ponowne żądanie PUT, a poświadczenie zakodowane jako base64url jest przekazywane bezpośrednio do serwera za pomocą nagłówka żądania HTTP c.

## Generowanie kodu i ewolucja przyrostowa

### Skanowanie i parametry poleceń

Narzędzie wiersza poleceń analizuje parametry za pomocą clap_args i skanuje publiczne moduły oraz funkcje w określonym katalogu z kodem źródłowym:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Parametr pozycyjny: ścieżka do katalogu z kodem źródłowym Rust API (zawierającego mod.rs lub lib.rs)
- --rs: katalog wyjściowy dla generowanych wyliczeń Rust, powiązań routingowych i dystrybutora
- --js：Katalog wyjściowy dla wygenerowanych funkcji kodowania/dekodowania frontendu, funkcji interfejsu i deklaracji typów
- --runtime：Ścieżka importu runtime'u frontendu w generowanym kodzie, domyślnie ./_.js
- --icode-pkg：Nazwa pakietu podstawowego runtime'u icode importowanego w generowanym kodzie, domyślnie @i18n.site/icode
- --bigint-type：Mapowanie wskazanych aliasów typów na kodowanie/dekodowanie BigInt（u64n lub i64n）, obsługiwane rozdzielanie przecinkiem lub wielokrotne przekazywanie

### Inkrementalne, stabilne numerowanie i generowanie struktur parametrów wejściowych

Każde skanowanie najpierw odczytuje istniejące pliki generowane i dopasowuje numery według pełnej nazwy funkcji; nowym funkcjom przydzielane są kolejno kolejne numery, usunięte funkcje zachowują miejsce numeracyjne w komentarzu i są nigdy ponownie przydzielane; jeżeli w przyszłości przywróci się funkcję o tej samej nazwie, nadal użyje się pierwotnego numeru, co zapewnia kompatybilność protokołu między wersjami podczas stopniowego wdrażania i gorącego restartu:

```rust
// DON'T EDIT , GEN BY hio_api_gen

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Func {
  PubInfo = 1,
  // PubLegacy = 2,
  AuthSignin = 3,
  AuthComplete = 4,
}
```

Parametry wejściowe funkcji biznesowych (poza parametrami ramowymi) są automatycznie przetwarzane według następujących zasad:

- W przypadku braku parametrów biznesowych wysyłane jest puste obciążenie, bez dodatkowego generowania struktury.
- Gdy jedyny parametr biznesowy jest już własną strukturą, struktura ta jest bezpośrednio ponownie używana.
- Pojedyncze parametry skalarne, kontenerowe lub wyliczeniowe, jak również funkcje wieloargumentowe, automatycznie syntezują ukrytą strukturę parametrów wejściowych w pliku generowanym, co pozwala nosić metadane icode w stopce, ułatwiając późniejsze dodawanie opcjonalnych parametrów na końcu bez naruszania kompatybilności starszych klientów.
- Gdy funkcja biznesowa przyjmuje parametry jako &str lub &[u8], wygenerowana struktura parametrów wejściowych automatycznie zawiera parametry czasu życia i dekoduje przez pożyczanie zero-kopiowe z bufora żądania; kolejne parametry Option na końcu automatycznie otrzymują oznaczenie wartości domyślnej icode.

### Śledzenie i walidacja osiągalności typów

Skaner startuje od typów korzeniowych interfejsów wystawianych przez poszczególne trasy, a następnie śledzi w dół przez parametry wejściowe, wartości zwracane, elementy StreamTx oraz błędy biznesowe, identyfikując niestandardowe struktury, wyliczenia i aliasy typów referencjonowane między modułami i obszarami roboczymi:

- Generowane są wyłącznie typy faktycznie osiągalne przez interfejs; wewnętrzne prywatne struktury danych nie są ujawniane na froncie.
- Struktury generyczne są monomorfizowane i rozwijane według argumentów rzeczywistych interfejsu; aliasy typów są automatycznie przenikane i mapowane.
- Synchronizuje atrybuty skip oraz stałe default na polach; jeśli wartość domyślna zawiera złożony wyrażenie nie do wyliczenia po stronie statycznej, zgłaszany jest błąd w fazie skanowania.
- Dla typów całkowitych wymagających pełnej precyzji 64-bitowej, obsługuje mapowanie wskazanych aliasów na kodowanie/dekodowanie BigInt przez --bigint-type, unikając utraty precyzji zmiennoprzecinkowej podwójnej w przeglądarce.
- Gdy osiągalny typ niestandardowy nie posiada wyprowadzenia Encode lub Decode z icode, faza skanowania bezpośrednio wskazuje ścieżkę pliku i zgłasza błąd.

### Struktura artefaktów JS i transparentne przekazywanie komentarzy

Zgodnie z stylem kompilacji statycznej [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), generowanie kodu frontendu jest zrealizowane w czystym Rust, bez zależności od środowiska Node lub Bun:

- Struktury i krotki nadal wykorzystują zwartą reprezentację tablic pozycyjnych; w fazie kompilacji powtarzalne natywne kompozyty są wyciągane do wspólnego _e.js i _d.js, typy o identycznych sygnaturach są automatycznie ponownie eksportowane do ponownego użycia, w połączeniu z drzewkiem pakera według wymagań.
- Dla struktur synchronicznie generowany jest obiekt stałych indeksów pól, obsługujący zarówno destrukcję tablic, jak i dostęp do pól po nazwie przez stałe indeksów bez żadnego nakładu opakowania obiektowego.
- Wyliczenia bez obciążenia generują obiekt nazwanych stałych całkowitych, wyliczenia z obciążeniem generują rozróżnialne unie krotek; wyliczenia i struktury błędów biznesowych są automatycznie wiązane z dekodera błędów odpowiedniego wywołania.
- Każdy plik interfejsu importuje podstawowe prymitywy wywołań z ./_.js, automatycznie wiążąc numer funkcji, enkoder parametrów wejściowych, dekodery parametrów wyjściowych i dekodera błędów.
- Synchronicznie generowany jest kompletny plik deklaracji .d.ts, wykorzystujący nazwane krotki TypeScript do zachowania wszystkich nazw pól, typów stałych indeksów pól oraz definicji wariantów wyliczeń.
- Komentarze dokumentacyjne z kodu źródłowego Rust są wyciągane i automatycznie przenoszone na funkcje, parametry, struktury, pola i warianty wyliczeń w generowanych plikach .js i .d.ts.

## Ergonomia frontendu

### Konfiguracja runtime'u

Runtime frontendu ./_.js eksportuje State, StatusError oraz następujące hooki konfiguracji środowiska:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Ustawia bazowy adres interfejsu lub prefiks trasy
setBase('/api')

// Opcjonalnie: dostosowanie limitu partii（domyślnie maks. 64 wpisy i 256 KiB na partię）
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Rejestruje asynchroniczną logikę okna dialogowego weryfikacji CAPTCHA; każde wywołanie jest osobne, bez łączenia
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Rejestruje globalny hook kodów statusu; wartość zwrócona można użyć do anulowania subskrypcji
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Wywołania biznesowe i automatyczne łączenie w partie

Wygenerowane funkcje frontendu są spójne ze zwykłymi funkcjami asynchronicznymi; runtime utrzymuje kolejkę oczekujących wg trasy i obsługuje przekazywanie signal oraz headers przez opcjonalny ostatni parametr:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Wywołania kierowane do tej samej trasy w tej samej pętli zdarzeń są automatycznie łączone w jedno żądanie PUT przez mikrozadania
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Pola można uzyskać przez destrukcję lub stałe indeksów struktury, bez dodatkowego obiektu opakowania
const [uid, name] = user
console.log(uid, name, user[User.name])

// Typowane błędy biznesowe są automatycznie dekodowane i rzucane
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Błędne hasło')
  }
}

// Serwerowy streaming zwraca AsyncIterable, obsługuje aktywne przerywanie przez AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Cześć', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Zasady łączenia w partie i wysyłki bezpośredniej:

- Jednoargumentowe wywołania do tej samej trasy są dodawane do kolejki, a przy dodaniu pierwszego elementu planowane jest mikrozadanie do jednoczesnego opróżnienia; gdy liczba elementów w kolejce lub liczba zakodowanych bajtów osiągnie limit, wysyłka następuje natychmiast.
- Powtórzone wywołania z nagłówkiem weryfikacji CAPTCHA c, nadwymiarowe obciążenia przekraczające próg bajtów pojedynczej partii oraz wywołania streamingowe po stronie serwera automatycznie omijają kolejkę łączenia, inicjując niezależne żądania PUT, aby uniknąć przypadkowego przerwania krótkich wywołań w tej samej partii przy anulowaniu żądania streamingowego po stronie frontendu.

## Dynamiczne cache certyfikatów

Dla scenariuszy TLS i QUIC z wieloma domenami, zapewnia kontrakt ładowania certyfikatów i bezblokową cache jednowątkową:

- Odczepione adaptacje magazynowania: hio_cert_trait::CertLoader nie wymaga ograniczenia Send, niższa warstwa może bezpośrednio trzymać lokalny po wątku pulę połączeń; load przyjmuje opcjonalne SNI（przy braku SNI może zwrócić CertScope::Default）, obsługując zakresy Exact i Wildcard.
- Łączenie współbieżne i eliminacja: hio_cert::CertStore jest współdzielone przez jednowątkowe Rc, współbieżne zimne ładowania tej samej domeny są łączone w jedno wywołanie do źródła z ograniczeniem timeoutu; obsługuje strategie eliminacji S3-FIFO i LRU, ujemną cache pustych wyników i błędów oraz okresowe czyszczenie w tle.
- Bezpieczne usuwanie wygasłych: po wykryciu wygaśnięcia certyfikatu do CertLoader::remove przekazywany jest ExpiredCert zawierający odcisk SHA-256 certyfikatu liściowego, aby uniknąć przypadkowego usunięcia nowego certyfikatu przy współbieżnym przedłużaniu.
- Wieloprotokołowe ponowne użycie: ten sam CertStore przez resolve_tcp i resolve_quic generuje i przechowuje w cache konfiguracje serwera TCP i QUIC zgodnie z skonfigurowanymi listami ALPN, a także implementuje interfejs SniResolve do bezpośredniego podłączenia z handshake TLS.

## Płynne zamknięcie i restart bez przerwania

### Sygnał zatrzymania i opróżnianie połączeń

Serwer nasłuchuje sygnałów przerwania i zakończenia za pomocą hio_signal::ShutdownFlag (Server::with_shutdown_flag lub interfejsu Server::with_ctrl_c):

- Po otrzymaniu sygnału natychmiast wstrzymuje przyjmowanie nowych połączeń, budzi uśpione długotrwałe połączenia i je zamyka; jednocześnie wysyła ramki GOAWAY do aktywnych połączeń HTTP/2 i HTTP/3, informując klienty o konieczności migracji.
- Oczekuje, aż oczekujące żądania i aktywne strumienie zakończą się naturalnie w oknie drain_timeout; po przekroczeniu tego czasu uporządkowanie zwalnia pozostałe połączenia i kończy proces.

### Hot-restart w Linux i współpraca z systemd

Dla architektury z niezależną pętlą zdarzeń na każdy rdzeń w Linuxie, moduły hio_restart i hio_quic_dcid wspólnie realizują hot-restart bez utraty pakietów:

- Dystrybucja w jądrze i migracja TCP: każdy rdzeń roboczy nasłuchuje portu za pomocą SO_REUSEPORT; w systemie Linux KernelRouter tworzy współdzieloną tabelę mapowań i montuje BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); po przygotowaniu nowej instancji przełącza generację active_gen, aby nowe połączenia trafiały do nowego procesu, a wraz z net.ipv4.tcp_migrate_req migruje połączenia, których uzgodnienie nie zostało jeszcze zaakceptowane.
- Routing QUIC oparty na DCID: serwer QUIC koduje magiczną wersję, numer generacji i numer rdzenia roboczego w identyfikatorze docelowego połączenia DcidRoute; w oknie aktualizacji program eBPF przekazuje pakiety uzgadniające z długim nagłówkiem do nowej generacji, a pakiety danych z krótkim nagłówkiem zawierające starą generację odsyła do odpowiedniego rdzenia w starym procesie; stary proces wysyła HTTP/3 GOAWAY, kierując klientów do migracji.
- Współpraca z systemd: jednostka usługi używa trybu Type=notify; za pomocą SdNotify zgłasza do systemd stany Ready, Reloading i Stopping, a następnie przekazuje deskryptory plików tabel mapowań BPF przez gniazdo domeny Unix i dopiero po tym informuje starą instancję o opróżnieniu zasobów.
- Rezerwa dla maszyn deweloperskich i środowisk z ograniczeniami: w systemie macOS lub w środowiskach bez uprawnień CAP_BPF / CAP_NET_ADMIN automatycznie przełącza się na przekazywanie deskryptorów plików nasłuchu za pomocą SCM_RIGHTS w gnieździe domeny Unix (handoff_listener) i kończy opróżnianie połączeń za pomocą GOAWAY.
