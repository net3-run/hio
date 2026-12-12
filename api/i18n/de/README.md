# hio_api

Einheitliches Framework für HTTP (HTTP/1.1, HTTP/2, HTTP/3), dynamisches Zertifikatcaching und Streaming-Batch-Verarbeitung, auf Basis des threadlokalen asynchronen hio-Runtimes und der [icode](https://atomgit.com/i18n-site/rs/tree/main/icode)-basierten spaltenorientierten Binärkodierung.

RPC-Anfragen verwenden einheitlich PUT; Eingaben, Ausgaben und Geschäftsfehler werden sämtlich icode-kodiert. Eine einzelne Anfrage unterstützt mehrere parallele Aufrufe und serverseitiges Streaming-Push, und durch rein konventionsbasiertes makro-freies Scanning werden automatisch inkrementelle Enumerationen und Browser-Aufrufmodule generiert.

## Designziele

- Einheitlicher Multi-Protokoll-Server: Standardmäßig wird HTTP/1.1 bereitgestellt; TLS, HTTP/2 sowie vollständig eigenentwickelte QUIC und HTTP/3 werden bei Bedarf über Features aktiviert. Nach außen wird eine einheitliche Abstraktion für Routing und Streaming-Responses offengelegt.
- Threadlokale lockfreie Architektur: Fortführung des hio-Modells mit exklusivem Event-Loop pro Kern; der Hot Path verzichtet auf internerne Locks, atomare Operationen und dynamische Dispatch-Boxing; Middleware-Ketten werden zur Compilezeit monomorphisiert.
- Gruppierendes Batch-Verfahren und Multiplex-Streaming: Unabhängige Middleware lassen sich an Routen mounten; parallele Aufrufe derselben Route werden in einer einzelnen PUT-Anfrage gebündelt. Der Server führt sie parallel aus und schreibt in Vollständigkeitsreihenfolge über explizites Framing-Streaming zurück; gleichzeitig wird kontinuierliches serverseitiges Push für Einzelaufrufe unterstützt.
- Write-Header-Barriere-Mechanismus: Der Codegenerator scannt zur Compilezeit, ob Interface-Signaturen SetCookie oder SetHeader enthalten, und generiert RpcHandler::writes_head. Der Server verzichtet darauf, die Response-Header auszuschicken, bis alle Write-Header-Aufrufe abgeschlossen sind; anschließend werden die Header fusioniert und der Streaming-Output wiederhergestellt.
- Lockfreier dynamischer Zertifikatcache auf einem Kern: Lädt auf SNI-Basis bei Bedarf und vereint parallele Anfragen; unterstützt Wildcard-Sharing und Ablauf-Callbacks. Dieselbe Cache-Instanz liefert basierend auf ALPN separate TCP- und QUIC-Serverkonfigurationen.
- Rein konventionsbasierte makro-freie Codegenerierung: Mithilfe der Rust-Syntaxanalyse werden konventionierte Verzeichnisse und öffentliche asynchrone Funktionen gescannt; inkrementell gepflegte numerierte Funktions-Enumerationen (Nummern werden niemals wiederverwendet) und Dispatcher werden erstellt; entsprechend [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) werden on-demand-Treeshaking-fähige JS-Module und vollständige Typdeklarationen generiert.
- Nahtlose automatische Batch-Gruppierung und Captcha-Neuversuche: Die Browser-Laufzeit führt Microtasks auf Routenbasis zur automatischen Batch-Gruppierung aus; serverseitige Streaming-Aufrufe werden gesondert gesendet und storno-fähig. Wird ein Captcha-Statuscode ausgelöst, werden keine Popups zusammengefasst; jeder Aufruf wird einzeln neu gesendet und die Berechtigungen über Request-Header zurückgegeben.
- Neustart ohne Ausfallzeit und sauberes Herunterfahren: Integriertes ShutdownFlag-Signal für kontrolliertes Herunterfahren; für Linux wird ein systemd-kompatibler Null-Paketverlust-Hot-Neustart-Prozess bereitgestellt, der TCP-Migration und kernel-übergreifendes QUIC-Routing basierend auf DCID-Codierung abdeckt.

## Modulgliederung

Im api-Verzeichnis bleibt ausschließlich die RPC-Suite der oberen Ebene erhalten:

- api/core (hio_api_core): icode-basiertes Streaming-Batch-Verarbeitungskern; definiert explizites Response-Framing, State-Statuscodes, Ctx-Requestkontext und Eigenschaftslesung, gleiches-Batch-Extractor-Caching, RpcHandler::writes_head Write-Header-Barriere und StreamTx.
- api/cookie (hio_api_cookie): Cookie-Middleware für Geräte und DeviceId-Extractor; ein einzelnes i-Cookie enthält eine Kennung fester Länge und ein Ausstellungsdatum.
- api/captcha (hio_api_captcha): Captcha-Neuversuchs-Berechtigungs-Extractor; decodiert base64url ohne Padding im c-Header.
- api/gen (hio_api_gen / hio-api-gen): Rust-Syntax-Scanner und Codegenerator als CLI-Tool; analysiert Parameter auf Basis von clap_args und erzeugt inkrementell stabile Func-Enumerationen, Server-Dispatcher, Frontend-Codier-Module und Typdeklarationen.
- api/js: Browserseitige Laufzeit _.js; stellt eine Microtask-Auto-Batch-Warteschlange, einen Streaming-Framing-Parser, Captcha-Neuversuche ohne Zusammenfassung und Statuscode-Hooks bereit.

## Backend-Ergonomie

### Rein konventionsbasierte makro-freie Interface-Definition

Gemäß den Verzeichnis-Conventionen von [hpc](https://github.com/i18n-site/hpc) entsprechen die öffentlichen Unter-Module im Stammverzeichnis den Routengruppen; öffentliche asynchrone Funktionen innerhalb der Unter-Module werden direkt als Interfaces offengelegt, ohne dass Prozedurmakros auf Geschäftsfunktionen aufgetragen werden müssen.

Die Verzeichniszuordnung sieht beispielsweise wie folgt aus:

- pub mod pub_api in api/mod.rs wird als Routenmodul gen::pub_api offengelegt.
- pub async fn signin in api/auth.rs wird als Interface unter dieser Gruppe offengelegt.

Parameter werden in der Syntaxanalyse-Phase nach Typ automatisch unterschieden:

- Framework-Primitive und Handles, einschließlich &Ctx, SetCookie, SetHeader und StreamTx, fließen nicht in die Frontend-Parameterliste ein.
- Extractor werden einheitlich über Ext deklariert, z. B. Ext(user): Ext<AuthUser>; Geschäftstypen werden mit dem vollständigen Pfad angegeben, z. B. Ext<hio_srv_mw::Ip>, Ext<hio_api_cookie::DeviceId>; die Extraktion erfolgt automatisch über den Serverkontext.
- Alle übrigen Parameter werden in Erklärungsreihenfolge auf Frontend-Aufrufparameter abgebildet und insgesamt icode-kodiert übertragen.

Beispiel für die Schreibweise von Geschäftsfunktionen:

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

// Unärer Aufruf: Zweiter generischer Parameter wird weggelassen, wenn kein benutzerdefinierter Fehlertyp benötigt wird
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Benutzereigene Extractor und stark typisierte Geschäftsfehler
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

// Response-Header-Schreib-Interface: Wenn die Signatur SetCookie oder SetHeader enthält, wird in writes_head des generierten Codes der Wert true gesetzt
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Captcha-Statuscode mit optionalem challenge-Payload zurückgeben
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Geschäftsfehler werden über ? automatisch in stark typisierte Fehlerframes konvertiert
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Serverseitiges Streaming-Push: Kontinuierliche Sendung von Einträgen über StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Bei Client-Abbruch gibt send einen Fehler zurück; bricht sofort ab und gibt die Upstream-Aufgaben frei
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Extractor und gleiches-Batch-Caching

Parallele Aufrufe im selben Batch teilen sich den Requestkontext Ctx; benutzerdefinierte Extractor, die Extract implementieren, werden innerhalb desselben Batches nach TypeId im threadlokalen Kontext gecacht, um wiederholte Prüfungen des Anmelde- oder Datenbankzustands durch mehrere parallele Subaufrufe zu vermeiden.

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
      // Aktuellen Subaufruf direkt mit dem Framework-Statuscode beenden
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Write-Header-Barriere und parallele Ausführung

HTTP-Antwortheader müssen vor dem ersten Response-Body-Chunk gesendet werden, da der Server andernfalls Set-Cookie nicht mehr ausliefern kann.

Der Codegenerator erstellt basierend auf der Signatur der Geschäftsfunktion RpcHandler::writes_head(&self, func_id: u32) -> bool; der Server wechselt den Ausgabemodus je nach Vorhandensein von Write-Header-Aufrufen im Batch:

- Enthält ein regulärer Batch keine Write-Header-Interfaces, schreibt die äußere Middleware nach dem Write-Header die HTTP-Antwortheader sofort aus; Subaufrufe werden parallel ausgeführt und Frames in Vollständigkeitsreihenfolge zurückgeschrieben.
- Wenn ein Batch Schreibkopf-Schnittstellen enthält, werden alle Unteraufrufe weiterhin gleichzeitig asynchron gestartet, das Ausgeben der HTTP-Antwort-Header wird jedoch bis zum Abschluss aller Schreibkopf-Schnittstellen zurückgehalten. Zuvor abgeschlossene Frames normaler Aufrufe werden vorübergehend im Speicher-Puffer abgelegt. Sobald die letzte Schreibkopf-Schnittstelle abgeschlossen ist oder vorzeitig beendet wird, werden die Antwort-Header zusammengeführt und sofort gesendet; anschließend wird der Puffer geleert und die direkte Streaming-Ausgabe wiederhergestellt.

### Routing, Middleware und Start

Das Routing verwendet eine kettbare generische Konfiguration und unterstützt die Koexistenz von normalem HTTP-Routing und gruppiertem Batch-Routing. Alle Routen und Middlewares werden zur Kompilierzeit monomorph kombiniert, ohne Laufzeitkosten für die dynamische Verteilung. Die Schichten werden in der Reihenfolge ihrer Registrierung von innen nach außen verschachtelt; später registrierte Schichten liegen außen und erhalten Anfragen zuerst.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Öffentliche Gruppe: Mountet die Middleware für Geräte-Identifikations-Cookies
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Authentifizierungsgruppe: Kann bei Bedarf mit eigenständigen Middlewares versehen und anschließend in das Hauptrouting integriert werden
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Normales HTTP-Routing
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Gemeinsame äußere Middleware
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Für Cross-Origin-Anfragen mit Geräte-Cookies müssen Credentials explizit aktiviert werden
        .with_credential(true)
        // Der Header für Captcha-Wiederholungsversuche muss explizit zugelassen werden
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

Die zugrundeliegende hio_srv::Server stellt explizite Einstiegspunkte Server::on(core, addr) und Server::with_listener(listener) bereit. Bei Aktivierung des h3-Features können mit with_alt_svc und serve_h3(app, h3_cfg) HTTP/1.1, HTTP/2 und HTTP/3 gleichzeitig auf demselben Port bedient werden, wobei dieselben Routen, Middlewares und Abbruchkennzeichen geteilt werden.

### Middleware und Anfrage-Tools

Basierend auf [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) und [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) wurden threadlokale Middlewares und Extractoren entwickelt. Geräte-Cookies werden von `hio_api_cookie` bereitgestellt, allgemeine HTTP-Middlewares von `hio_srv_mw` und Captcha-Anmeldedaten von `hio_api_captcha`:

- CookieI: Es wird nur ein i-Cookie verwendet, dessen Wert aus einer sechzehn Byte langen Geräte-Identifikation und einem vier Zeichen langen Ausstellungsdatum besteht. Fehlt das Cookie oder ist es ungültig, werden zufällige Bytes generiert, als base64url kodiert und ausgestellt. Die Attribute sind HttpOnly, Secure, Path=/ und Partitioned; die Gültigkeitsdauer wird auf ein Maximum von vierhundert Tagen gesetzt.
- Automatische Verlängerung: Wenn das Ausstellungsdatum das standardmäßige Verlängerungsintervall von etwa zwölf Tagen überschritten hat oder in der Zukunft liegt, wird dasselbe i erneut ausgestellt und das Ausstellungsdatum aktualisiert. Anfragen innerhalb des Intervalls erhalten keinen Antwort-Header. Edge-Proxys verwenden die ersten 22 Zeichen als stabilen Routing-Schlüssel.
- Domänenstrategie: Standardmäßig wird CookieDomain::AUTO_TLD verwendet, um aus dem Host der Anfrage die letzte Domänenkomponente zu extrahieren (die Anzahl der Komponenten kann mit with_tld_level angepasst werden). Es werden auch CookieDomain::fixed für eine feste Domäne und CookieDomain::HOST_ONLY, das nur für den aktuellen Host gilt, unterstützt.
- RealIp: Standardmäßig werden Proxy-Anfrage-Header nicht vertraut. Nach Aufruf von .trusted() wird die echte Client-Adresse in der Prioritätsreihenfolge CF-Connecting-IP, X-Real-IP und X-Forwarded-For aufgelöst. Fehlt eine Übereinstimmung oder ist das Vertrauen nicht aktiviert, wird die Adresse des Verbindungspartners als Fallback verwendet.
- CaptchaToken: Liest die base64url-kodierten Captcha-Anmeldedaten aus dem Wiederholungsanfrage-Header c und injiziert sie in den Kontext, damit die Schnittstelle sie verifizieren kann.
- Cors: Unterstützt CorsOrigin::Any, CorsOrigin::Echo und CorsOrigin::Fixed. OPTIONS-Preflight-Anfragen werden automatisch abgefangen und mit 204 beantwortet. Standardmäßig wird nur content-type zugelassen; der Captcha-Header wird über allow_header(hio_api_captcha::CAPTCHA_HEADER) hinzugefügt.
- BodyLimit: Überprüft im Middleware-Stadium die maximale Länge des Anfrage-Body in Bytes. Wird diese überschritten, wird 413 Payload Too Large zurückgegeben.
- TraceLog: Zeichnet bei Aktivierung des entsprechenden Info-Log-Ziels für jede Anfrage die Methode, den Pfad, den Statuscode, die Adresse des Verbindungspartners und die Ausführungszeit in Mikrosekunden auf.

## Wire-Protokoll und Statuscodes

### Anfrage- und Antwort-Framing

Die Anfragemethode ist auf PUT festgelegt. Der Anfrage-Body enthält ein einzelnes, mit icode kodiertes CallLi:

- id_li: Liste der Aufruf-Sequenznummern; innerhalb desselben Batches sind die Nummern eindeutig
- func_li: Liste der Funktions-Enumeration-Nummern
- arg_li: Liste der mit icode kodierten Byte-Arrays für die entsprechenden Eingabeparameter

Die Antwort gibt HTTP 200 zurück. Innerhalb von HTTP/1.1 Transfer-Encoding: chunked oder der DATA-Ströme von HTTP/2 und HTTP/3 wird ein explizites Längen-Framing verwendet, dessen Analyse unabhängig von den Paketgrenzen der Transportschicht erfolgt:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Innerhalb desselben Batches werden verschiedene call_id in der Reihenfolge ihres tatsächlichen Abschlusses zurückgeschrieben. Serverseitige Streaming-Schnittstellen senden für dieselbe call_id mehrere aufeinanderfolgende StreamItem-Frames, gefolgt von einem StreamEnd oder einem Fehler-Frame. Ist die call_id 0, deutet dies auf einen Batch-übergreifenden Framework-Fehler hin, wie z. B. einen Dekodierungsfehler des gesamten Batches oder eine Überschreitung der Mengen- oder Volumengrenze.

### Definition der Statuscodes

Die untere Schicht verwendet u8 zur Darstellung des Status eines einzelnen Aufrufs. Das Framework reserviert folgende Bedeutungen:

- Ok: Der atomare Aufruf war erfolgreich; der Payload enthält die icode-Bytes des Rückgabewerts
- StreamItem: Push eines einzelnen Datenstücks im Streaming-Modus; der Payload enthält die icode-Bytes des Eintrags
- StreamEnd: Normaler Abschluss des Streaming-Pushs; der Payload ist leer
- Err: Die Anwendungsschicht hat einen Fehler zurückgegeben; der Payload enthält die icode-Bytes des Schnittstellenfehlertyps
- Captcha: Eine Mensch-Maschine-Verifizierung ist erforderlich; der Payload enthält optionale Captcha-Challenge-Daten
- NeedSignin: Nicht angemeldet oder der Anmeldestatus ist abgelaufen
- NoPermission: Unzureichende Berechtigungen
- RateLimit: Ratenbegrenzung ausgelöst
- MissFunc: Die Funktionsnummer existiert nicht oder wurde deaktiviert
- ArgsInvalid: Dekodierung des Anfrage-Body, der Eingabeparameter oder des Captcha-Anfrage-Headers fehlgeschlagen
- BatchLimit: Die Anzahl der Aufrufe oder das Volumen des Payloads innerhalb eines Batches überschreitet das Limit
- Internal: Unerwarteter interner Serverfehler
- MiddlewareErr: Die Middleware hat die Anfrage abgelehnt oder die Ausführung ist fehlgeschlagen

### Mechanismus zur Captcha-Wiederholung

Wenn mehrere gleichzeitige Unteraufrufe gleichzeitig Captcha auslösen, führt die Frontend-Seite kein zusammengeführtes Captcha-Pop-up durch. Stattdessen wird für jede call_id die vom Benutzer registrierte asynchrone Captcha-Funktion separat aufgerufen. Nach Erhalt der Anmeldedaten wird eine separate PUT-Anfrage erneut gesendet, wobei die base64url-kodierten Anmeldedaten über den HTTP-Anfrage-Header c direkt an den Server übermittelt werden.

## Codegenerierung und inkrementelle Weiterentwicklung

### Scannen und Befehlszeilenparameter

Das Befehlszeilen-Tool analysiert die Parameter mit clap_args und scannt die öffentlichen Module und Funktionen im angegebenen Quellcodeverzeichnis:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Positionsparameter: Pfad zum Rust-API-Quellcodeverzeichnis (enthält mod.rs oder lib.rs)
- --rs: Ausgabeverzeichnis für die generierten Rust-Enumerations, Routing-Bindings und den Dispatcher
- --js: Verzeichnis für die Ausgabe des generierten Frontend-Codes (Kodierung/Dekodierung, Schnittstellenfunktionen und Typdeklarationen)
- --runtime: Pfad zum Import des Frontend-Runtimes im generierten Code, standardmäßig ./_.js
- --icode-pkg: Name des icode-Basis-Runtime-Pakets, das im generierten Code importiert wird, standardmäßig @i18n.site/icode
- --bigint-type: Zuordnung der angegebenen Typaliasen zu BigInt-Kodierung/Dekodierung (u64n oder i64n); kommagetrennt oder mehrfach übergebene Werte werden unterstützt

### Generierung inkrementell stabiler Enumerationen und Eingabeparameterstrukturen

Bei jedem Scan werden zunächst die bereits existierenden generierten Dateien gelesen und die Nummern anhand des vollständigen Funktionsnamens abgeglichen. Neue Funktionen erhalten fortlaufend weitere Nummern; gelöschte Funktionen behalten ihre Nummern als Kommentarplatzhalter und werden nie wiederverwendet. Wird später eine Funktion mit demselben Namen wiederhergestellt, wird die ursprüngliche Nummer beibehalten, um die Protokollkompatibilität zwischen aufeinanderfolgenden Versionen während Canary-Releases und Hot-Neustarts zu gewährleisten:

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

Eingabeparameter von Geschäftsfunktionen (jenseits der Framework-Parameter) werden nach folgenden Regeln automatisch verarbeitet:

- Bei null Geschäftsparametern wird direkt eine leere Nutzlast gesendet, ohne eine zusätzliche Struktur zu generieren.
- Ist der einzige Geschäftsparameter bereits eine benutzerdefinierte Struktur, wird diese Struktur direkt wiederverwendet.
- Für einzelne skalare, Container- oder Enumerationseingabeparameter sowie für Funktionen mit mehreren Parametern wird automatisch eine verborgene Eingabeparameterstruktur in der generierten Datei zusammengesetzt, die icode-Metadaten-Anmerkungen trägt. So lassen sich später optionale Parameter am Ende anhängen, ohne die Kompatibilität älterer Clients zu beeinträchtigen.
- Nimmt eine Geschäftsfunktion Parameter als &str oder &[u8] entgegen, enthält die generierte Eingabeparameterstruktur automatisch Lebensdauerparameter und übernimmt die Dekodierung per Zero-Copy aus dem Anfragepuffer. Aufeinanderfolgende Option-Parameter am Ende erhalten automatisch icode-Standardwertmarkierungen.

### Verfolgung und Prüfung der Typenerreichbarkeit

Der Scanner geht von den Root-Typen der über die Routen exponierten Schnittstellen aus und verfolgt entlang von Eingabeparametern, Rückgabewerten, StreamTx-Einträgen und Geschäftsfehlern benutzerdefinierte Strukturen, Enumerationen und Typaliasen, die über Modul- und Arbeitsbereichsgrenzen hinweg referenziert werden:

- Es werden nur die für die Schnittstellen tatsächlich erreichbaren Typen generiert; interne private Datenstrukturen werden dem Frontend nicht exponiert.
- Generische Strukturen werden anhand der konkreten Schnittstellenargumente instanziiert und entfaltet; type-Aliasen werden automatisch durchgängig abgebildet.
- Attribute skip und const default auf synchronisierten Feldern werden übernommen. Enthält ein Standardwert komplexe Ausdrücke, die statisch nicht ausgewertet werden können, wird im Scan ein Fehler gemeldet.
- Für Ganzzahltypen, die vollständige 64-Bit-Präzision erfordern, kann über --bigint-type die Zuordnung der angegebenen Aliasen zu BigInt-Kodierung/Dekodierung erfolgen, um Präzisionsverluste durch doppeltpräzise Fließkommazahlen im Browser zu vermeiden.
- Fehlt einem erreichbaren benutzerdefinierten Typ die von icode bereitgestellte Encode- oder Decode-Derivierung, wird in der Scanphase direkt der Dateipfad ermittelt und ein Fehler gemeldet.

### Struktur der JS-Artefakte und Kommentare-Durchreichung

In Anlehnung an den statischen Kompilierstil von [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) wird die Frontend-Codegenerierung rein in Rust implementiert, ohne Abhängigkeit von einem Node- oder Bun-Host-Runtime:

- Strukturen und Tupel werden weiterhin als kompakte Positionsarrays dargestellt. Zur Kompilierzeit werden wiederholt genutzte native Kombinatoren in die gemeinsamen Dateien _e.js und _d.js ausgelagert; Typen mit identischer Signatur werden automatisch neu exportiert und wiederverwendet, sodass der Bundler sie bedarfsgerecht per Tree-Shaking entfernen kann.
- Für Strukturen wird parallel ein Konstantenobjekt mit Feldindizes generiert. Dies ermöglicht sowohl Array-Dekonstruktion als auch den Zugriff auf Felder über Indizes und Namen – ganz ohne zusätzlichen Objekt-Wrapper-Overhead.
- Enumerationen ohne Nutzlast erzeugen benannte Ganzzahlkonstantenobjekte; Enumerationen mit Nutzlast erzeugen unterscheidbare Tupel-Unionen. Geschäftsfehler-Enumerationen und -strukturen werden automatisch den Fehlerdekodierern des jeweiligen Aufrufs zugeordnet.
- Jede Schnittstellendatei importiert die grundlegenden Aufruf-Primitiven aus ./_.js und bindet automatisch Funktionsnummer, Eingabeparameter-Kodierer, Ausgabeparameter-Dekodierer und Fehlerdekodierer.
- Gleichzeitig werden vollständige .d.ts-Deklarationsdateien erzeugt, die über benannte Tupel in TypeScript sämtliche Feldnamen, Feldindex-Konstantentypen und Enumerationsvarianten-Definitionen beibehalten.
- Dokumentationskommentare aus dem Rust-Quellcode werden extrahiert und automatisch an die generierten Funktionen, Parameter, Strukturen, Felder und Enumerationsvarianten in den .js- und .d.ts-Dateien weitergegeben.

## Frontend-Ergonomie

### Runtime-Konfiguration

Der Frontend-Runtime ./_.js exportiert State, StatusError sowie die folgenden Umgebungs-Konfigurations-Hooks:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Schnittstellen-Basisadresse oder Routenpräfix festlegen
setBase('/api')

// Optional: Obergrenze der Bündelung anpassen (standardmäßig max. 64 Einträge und 256 KiB pro Batch)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Logik für das asynchrone CAPTCHA-Pop-up registrieren; jeder Auslöser wird einzeln aufgerufen, ohne Zusammenführung
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Globalen Statuscode-Hook registrieren; der Rückgabewert kann zum Abbestellen verwendet werden
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Geschäftsaufrufe und automatische Bündelung

Die generierten Frontend-Funktionen verhalten sich wie gewöhnliche asynchrone Funktionen. Die Runtime verwaltet pro Route eine Warteschlange für ausstehende Aufrufe und unterstützt die Übergabe von signal und headers über den optionalen letzten Parameter:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Aufrufe an dieselbe Route innerhalb desselben Event-Loop-Ticks werden über Microtasks automatisch zu einem einzigen PUT zusammengefasst
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Felder sind per Dekonstruktion oder über Strukturindex-Konstanten zugänglich – ohne zusätzlichen Wrapper-Objekt-Overhead
const [uid, name] = user
console.log(uid, name, user[User.name])

// Stark typisierte Geschäftsfehler werden automatisch dekodiert und geworfen
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Falsches Passwort')
  }
}

// Vom Server gestreamte Pushes geben ein AsyncIterable zurück und unterstützen die aktive Unterbrechung per AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Hallo', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Regeln für Bündelung und Direktsendung:

- Einzelne Aufrufe an dieselbe Route werden in die Warteschlange aufgenommen; beim Hinzufügen des ersten Eintrags wird eine Microtask zur einheitlichen Abarbeitung eingeplant. Erreichen die Anzahl der Warteschlangeneinträge oder die kodierte Byteanzahl die Obergrenze, wird die Übertragung sofort vorzeitig ausgelöst.
- Wiederholungsversuche mit dem CAPTCHA-Anfrageheader c, übermäßig große Nutzlasten, die den Byte-Schwellenwert eines Batches überschreiten, sowie serverseitige Streaming-Aufrufe umgehen die Bündelungswarteschlange und initiieren eigenständige PUT-Anfragen. So wird verhindert, dass die Unterbrechung eines Streaming-Aufrufs am Frontend versehentlich auch kürzere Aufrufe im selben Batch unterbricht.

## Dynamischer Zertifikatsspeicher

Für TLS- und QUIC-Szenarien mit mehreren Domänen werden ein Zertifikat-Ladevertrag sowie ein single-core, sperrenfreier Cache bereitgestellt:

- Entkoppelte Speicheranpassung: hio_cert_trait::CertLoader erfordert keine Send-Beschränkung und kann im Hintergrund direkt einen threadlokalen Verbindungspool halten. load akzeptiert ein optionales SNI (bei fehlendem SNI kann CertScope::Default zurückgegeben werden) und unterstützt die Bereiche Exact und Wildcard.
- Zusammenführung und Verdrängung bei Nebenläufigkeit: hio_cert::CertStore wird über einen single-core Rc geteilt. Gleichzeitig eintreffende Kaltladungen für dieselbe Domäne werden zu einem einzigen Rückgriff auf die Quelle zusammengeführt und unterliegen einer Timeout-Kontrolle. Unterstützt werden S3-FIFO- und LRU-Verdrängungsstrategien, Negative Caching für leere Ergebnisse und Fehler sowie eine periodische Bereinigung im Hintergrund.
- Sicheres Löschen nach Ablauf: Wird ein abgelaufenes Zertifikat erkannt, wird an CertLoader::remove ein ExpiredCert übergeben, der den SHA-256-Fingerabdruck des Blattzertifikats enthält. Dadurch wird verhindert, dass bei gleichzeitiger Erneuerung versehentlich ein neues Zertifikat gelöscht wird.
- Protokollübergreifende Wiederverwendung: Derselbe CertStore generiert und zwischenspeichert über resolve_tcp und resolve_quic jeweils anhand der konfigurierten ALPN-Listen die TCP- bzw. QUIC-Serverkonfigurationen und implementiert die SniResolve-Schnittstelle für die direkte Anbindung an den TLS-Handshake.

## Saubere Beendigung und unterbrechungsfreier Neustart

### Beendigungssignale und Leerung der Verbindungen

Der Server lauscht über hio_signal::ShutdownFlag (Server::with_shutdown_flag oder die Fassade Server::with_ctrl_c) auf Unterbrechungs- und Beendigungssignale:

- Nach Erhalt des Signals werden sofort keine neuen Verbindungen mehr angenommen; inaktive Langzeitverbindungen werden geweckt und geschlossen. Gleichzeitig werden an aktive HTTP/2- und HTTP/3-Verbindungen GOAWAY-Frames gesendet, um die Clients zur Migration zu veranlassen.
- Es wird gewartet, bis laufende Anfragen und aktive Streams innerhalb des drain_timeout-Zeitfensters auf natürliche Weise abgeschlossen werden. Nach Ablauf der Zeit werden die verbleibenden Verbindungen geordnet freigegeben und der Prozess beendet.

### Hot-Restart unter Linux in Kombination mit systemd

Für die Linux-Architektur mit unabhängiger Event-Loop pro Kern wird mithilfe von hio_restart und hio_quic_dcid ein Hot-Restart ohne Paketverluste realisiert:

- Kernel-Distribution und TCP-Migration: Jeder Arbeitskern lauscht über SO_REUSEPORT auf dem Port. Unter Linux erstellt der KernelRouter eine gemeinsam genutzte Zuordnungstabelle und bindet BpfProg (BPF_PROG_TYPE_SK_REUSEPORT) ein. Sobald die neue Instanz bereit ist, wird die Generation von active_gen gewechselt, sodass neue Verbindungen in den neuen Prozess geleitet werden. Zusammen mit net.ipv4.tcp_migrate_req werden Handshake-Verbindungen migriert, die noch nicht per accept übernommen wurden.
- QUIC-Routing auf Basis von DCID: Der QUIC-Server kodiert die Magic-Version, die Generationsnummer und die Arbeitskernnummer in die Zielverbindungsbezeichnung DcidRoute ein. Während des Upgrade-Zeitfensters leitet das eBPF-Programm Handshake-Pakete mit langem Header an die neue Generation weiter und sendet Datenpakete mit kurzem Header, die die alte Generation tragen, zurück an den entsprechenden Kern des alten Prozesses. Der alte Prozess leitet HTTP/3-GOAWAY-Nachrichten, um die Clients zur Migration anzuleiten.
- systemd-Kooperationsablauf: Die Diensteinheit verwendet den Modus Type=notify. Über SdNotify werden systemd die Zustände Ready, Reloading und Stopping gemeldet. Anschließend werden die Dateideskriptoren der BPF-Zuordnungstabelle über einen Unix-Domain-Socket übergeben, bevor die alte Instanz zur Leerung ihrer Verbindungen benachrichtigt wird.
- Fallback für Entwicklungsrechner und eingeschränkte Umgebungen: Unter macOS oder in Umgebungen ohne CAP_BPF bzw. CAP_NET_ADMIN-Berechtigungen wird automatisch auf einen Fallback umgeschaltet, bei dem die Listener-Dateideskriptoren über SCM_RIGHTS (handoff_listener) eines Unix-Domain-Sockets übergeben und die Verbindungen mithilfe von GOAWAY geleert werden.
