# hio_api

Framework unificato per HTTP (HTTP/1.1, HTTP/2, HTTP/3), caching dinamico dei certificati ed elaborazione batch in streaming, basato sul runtime asincrono thread-locale hio e sulla codifica/decodifica binaria colonnare [icode](https://atomgit.com/i18n-site/rs/tree/main/icode).

Le richieste RPC utilizzano uniformemente il metodo PUT; input, output ed errori di business sono tutti codificati con icode. Una singola richiesta supporta chiamate concorrenti multiplexate e push in streaming dal server; inoltre, tramite scansione zero-macro basata esclusivamente su convenzioni, genera automaticamente enumerazioni incrementali e moduli di chiamata lato browser.

## Obiettivi di progettazione

- Unificazione del server multi-protocollo: per default fornisce HTTP/1.1 e, tramite feature flag, abilita on-demand TLS, HTTP/2 e QUIC/HTTP/3 interamente sviluppati in-house, esponendo un'astrazione coerente per il routing e le risposte in streaming.
- Architettura zero-lock thread-locale: si mantiene il modello hio con un event loop esclusivo per core; nel percorso critico non vengono introdotti lock inter-core, operazioni atomiche né boxing per il dispatch dinamico, e la catena di middleware viene monomorfizzata in fase di compilazione.
- Elaborazione batch per gruppo e streaming multiplo: supporta il montaggio di middleware indipendenti sui router; le chiamate concorrenti sullo stesso router vengono raggruppate in un singolo invio PUT; il server le esegue in parallelo e le rispedisce tramite streaming esplicito a frame nell'ordine di completamento, supportando al contempo la spinta continua del server per una singola chiamata.
- Meccanismo di barriera per le intestazioni di scrittura: il generatore di codice scansiona in fase di compilazione se la firma dell'interfaccia include SetCookie o SetHeader e genera RpcHandler::writes_head; il server sospende l'invio delle intestazioni di risposta fino al termine di tutte le chiamate di scrittura, quindi, una volta pronte, le invia in blocco e riprende l'output in streaming.
- Cache dinamica dei certificati senza lock e a core singolo: carica i certificati su richiesta in base a SNI e unisce le richieste concorrenti; supporta la condivisione dei wildcard e i callback di scadenza; la stessa istanza di cache produce configurazioni server TCP e QUIC in base ad ALPN.
- Generazione di codice zero-macro basata esclusivamente su convenzioni: utilizza l'analisi sintattica di Rust per scansionare le directory convenzionali e le funzioni async pubbliche; mantiene in modo incrementale un'enumerazione di funzioni con identificatori univoci e un distributore; genera, in linea con [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), moduli JS con tree-shaking on-demand e le relative dichiarazioni di tipo complete.
- Raggruppamento automatico trasparente e riprova con CAPTCHA: il runtime del browser esegue microtask per router e raggruppa automaticamente le chiamate; le chiamate in streaming dal server vengono inviate in modo indipendente e supportano la cancellazione; in caso di codice di stato relativo al CAPTCHA, i popup non vengono aggregati: ogni chiamata viene riprovata in modo indipendente e le credenziali vengono ritrasmesse tramite le intestazioni della richiesta.
- Riavvio senza interruzioni e arresto elegante: integra ShutdownFlag per lo svuotamento durante lo spegnimento; per Linux fornisce un flusso di riavvio a caldo senza perdita di pacchetti in collaborazione con systemd, che copre la migrazione TCP e l'instradamento del kernel QUIC basato sulla codifica DCID.

## Divisione in moduli

La directory api conserva solo le suite RPC di livello superiore:

- api/core (hio_api_core): kernel per l'elaborazione batch in streaming basato su icode; definisce il frammentamento esplicito delle risposte, i codici di stato State, il contesto di richiesta Ctx con lettura degli attributi, la cache degli estrattori per batch, la barriera per le intestazioni di scrittura RpcHandler::writes_head e StreamTx.
- api/cookie (hio_api_cookie): middleware per i cookie del dispositivo e estrattore di DeviceId; un singolo cookie i contiene un identificatore a lunghezza fissa e la data di emissione.
- api/captcha (hio_api_captcha): estrattore di credenziali per la riprova del CAPTCHA; decodifica il base64url senza padding contenuto nell'intestazione c.
- api/gen (hio_api_gen / hio-api-gen): strumento da riga di comando per la scansione sintattica di Rust e la generazione di codice; analizza i parametri tramite clap_args e produce un'enumerazione Func incrementale e stabile, il distributore server, i moduli di codifica/decodifica front-end e le dichiarazioni di tipo.
- api/js: runtime lato browser _.js; fornisce una coda di microtask per il raggruppamento automatico, l'analisi a frame dello streaming, la riprova indipendente del CAPTCHA e hook per i codici di stato.

## Ergonomia del backend

### Definizione di interfacce zero-macro basata esclusivamente su convenzioni

Seguendo le convenzioni di directory di [hpc](https://github.com/i18n-site/hpc), i sottomoduli pubblici nella directory root corrispondono ai gruppi di routing; le funzioni async pubbliche all'interno di un sottomodulo vengono esposte direttamente come interfacce, senza necessità di annotare le funzioni di business con macro procedurali.

Ad esempio, la mappatura delle directory è la seguente:

- pub mod pub_api in api/mod.rs viene esposto come modulo di routing gen::pub_api
- pub async fn signin in api/auth.rs viene esposto come interfaccia all'interno di tale gruppo

I parametri vengono automaticamente distinti in base al tipo durante la fase di analisi sintattica:

- Le primitive e i gestori del framework, tra cui &Ctx, SetCookie, SetHeader e StreamTx, non compaiono nella lista dei parametri front-end.
- Gli estrattori vengono dichiarati uniformemente tramite Ext, ad esempio Ext(user): Ext<AuthUser>; per i tipi di business si specifica il percorso completo, come Ext<hio_srv_mw::Ip> o Ext<hio_api_cookie::DeviceId>, e vengono estratti automaticamente dal contesto server.
- Tutti gli altri parametri vengono mappati come input della chiamata front-end nell'ordine di dichiarazione e trasmessi complessivamente tramite codifica icode.

Esempio di scrittura di una funzione di business:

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

// Chiamata unaria: quando non è necessario un tipo di errore personalizzato, si omette il secondo parametro generico
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Estrattori personalizzati ed errori di business fortemente tipizzati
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

// Interfaccia per la scrittura delle intestazioni di risposta: se la firma include SetCookie o SetHeader, writes_head nel codice generato viene contrassegnata come true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Restituisce un codice di stato relativo al CAPTCHA con payload challenge opzionale
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Gli errori di business vengono automaticamente convertiti in frame di errore fortemente tipizzati tramite ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Spinta in streaming dal server: invia voci in modo continuo tramite StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Se il client interrompe la connessione, send restituisce un errore; si esce immediatamente e si rilasciano le task upstream
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Estrattori e cache per batch

Le chiamate concorrenti dello stesso batch condividono il contesto di richiesta Ctx; dopo che un estrattore personalizzato ha implementato Extract, viene memorizzato nella cache del contesto locale del thread in base a TypeId all'interno dello stesso batch, evitando che più sottocallate concorrenti interroghino ripetutamente lo stato di accesso o il database.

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
      // Interrompe direttamente la sottocallata corrente utilizzando un codice di stato del framework
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Barriera per le intestazioni di scrittura ed esecuzione concorrente

Le intestazioni di risposta HTTP devono essere inviate prima del primo blocco del corpo della risposta; altrimenti il server non potrà più inviare Set-Cookie.

Il generatore di codice produce RpcHandler::writes_head(&self, func_id: u32) -> bool in base alla firma della funzione di business; il server cambia modalità di output a seconda che il batch includa o meno chiamate di scrittura dell'intestazione:

- Nei batch normali, privi di interfacce per la scrittura dell'intestazione, il middleware esterno invia immediatamente le intestazioni di risposta HTTP dopo averle scritte, mentre le sottocallate vengono eseguite in parallelo e i frame vengono rispediti nell'ordine di completamento.
- Quando un batch include interfacce di scrittura, tutte le sottovoci vengono comunque avviate in parallelo, ma si rinvia l'invio degli header di risposta HTTP fino al completamento di tutte le interfacce di scrittura; i frame delle chiamate ordinarie completate in anticipo vengono temporaneamente accumulati in un buffer di memoria. Al termine o all'uscita anticipata dell'ultima interfaccia di scrittura, si uniscono gli header di risposta e si inviano immediatamente, dopodiché si svuota il buffer e si riprende l'output in streaming diretto.

### Routing, middleware e avvio

Il routing adotta un assemblaggio generico a catena e supporta la coesistenza di routing HTTP ordinario e routing batch per gruppi; tutti i routing e i middleware vengono combinati in forma monomorfa durante la compilazione, senza sovraccarico di dispatch dinamico. I livelli vengono annidati dall'interno verso l'esterno secondo l'ordine di registrazione: i livelli registrati successivamente si trovano all'esterno e ricevono per primi le richieste.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Gruppo pubblico: monta il middleware per il cookie di identificazione del dispositivo
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Gruppo di autenticazione: è possibile montare middleware indipendenti secondo necessità prima di integrarli nel routing principale
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Routing HTTP ordinario
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Middleware pubblico di livello esterno
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Il cross-origin per il cookie del dispositivo richiede l'abilitazione esplicita delle credenziali
        .with_credential(true)
        // L'header di riprova del captcha deve essere esplicitamente consentito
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

Il livello sottostante hio_srv::Server fornisce punti di ingresso espliciti per il driver tramite Server::on(core, addr) e Server::with_listener(listener); quando è abilitata la feature h3, è possibile servire contemporaneamente HTTP/1.1, HTTP/2 e HTTP/3 sulla stessa porta tramite with_alt_svc e serve_h3(app, h3_cfg), condividendo lo stesso routing, gli stessi middleware e lo stesso flag di shutdown.

### Middleware e strumenti per le richieste

Si faccia riferimento a [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) e [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) per estrarre middleware ed estrattori thread-local. Il cookie del dispositivo è fornito da `hio_api_cookie`, i middleware HTTP generici da `hio_srv_mw` e le credenziali del captcha da `hio_api_captcha`:

- CookieI: utilizza un unico cookie i, il cui valore è costituito da un identificatore del dispositivo di sedici byte più una data di emissione fissa di quattro caratteri; in caso di assenza o valore non valido, vengono generati byte casuali, codificati in base64url e restituiti, con attributi HttpOnly, Secure, Path=/, Partitioned e validità al massimo di quattrocento giorni.
- Rinnovo automatico: se la data di emissione supera l'intervallo di rinnovo predefinito di circa dodici giorni oppure si trova nel futuro, si reinvia lo stesso i con la data di emissione aggiornata; le richieste rientranti nell'intervallo non scrivono header di risposta. I proxy di front-end utilizzano i primi 22 caratteri come chiave di routing stabile.
- Politica del dominio: per impostazione predefinita si utilizza CookieDomain::AUTO_TLD per estrarre l'etichetta del dominio principale finale dall'Host della richiesta (il numero di etichette è regolabile tramite with_tld_level); sono supportati anche CookieDomain::fixed per specificare un dominio fisso e CookieDomain::HOST_ONLY per limitare l'applicazione all'Host corrente.
- RealIp: per impostazione predefinita non si fidano degli header di richiesta dei proxy; dopo aver chiamato .trusted(), l'indirizzo reale del client viene risolto secondo la priorità CF-Connecting-IP, X-Real-IP, X-Forwarded-For; in assenza di corrispondenza o se la fiducia non è abilitata, si ricorre all'indirizzo del peer della connessione.
- CaptchaToken: legge dall'header di richiesta di riprova c le credenziali del captcha codificate in base64url e le inietta nel contesto, affinché l'interfaccia possa verificarle.
- Cors: supporta CorsOrigin::Any, CorsOrigin::Echo e CorsOrigin::Fixed, intercettando automaticamente le richieste di preflight OPTIONS e restituendo 204; per impostazione predefinita consente solo content-type, mentre l'header del captcha viene aggiunto tramite allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: verifica durante la fase di middleware il limite massimo di byte del corpo della richiesta; in caso di superamento restituisce 413 Payload Too Large.
- TraceLog: quando è abilitato il relativo target di log Info, registra per ogni richiesta il metodo, il percorso, il codice di stato, l'indirizzo del peer e il tempo di esecuzione in microsecondi.

## Protocollo di linea e codici di stato

### Frammentazione di richieste e risposte

Il metodo di richiesta è fissato a PUT e il corpo della richiesta contiene un singolo CallLi codificato in icode:

- id_li: elenco dei numeri di sequenza delle chiamate, unici all'interno dello stesso batch
- func_li: elenco dei numeri di enumerazione delle funzioni
- arg_li: elenco dei byte codificati in icode corrispondenti ai parametri di input

La risposta restituisce HTTP 200 e, all'interno del flusso DATA di HTTP/1.1 con Transfer-Encoding: chunked o di HTTP/2 e HTTP/3, utilizza frame con lunghezza esplicita la cui analisi è indipendente dai confini di suddivisione del livello di trasporto:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Nello stesso batch, i diversi call_id vengono riscritti secondo l'ordine effettivo di completamento; le interfacce di streaming lato server emettono più frame StreamItem consecutivi per lo stesso call_id, terminando infine con StreamEnd o un frame di errore. Quando call_id è 0, indica un errore a livello di batch, come fallimento della decodifica dell'intero batch o superamento dei limiti di quantità o dimensione.

### Definizione dei codici di stato

Il livello sottostante utilizza un u8 per rappresentare lo stato di una singola chiamata; il framework riserva i seguenti significati:

- Ok: chiamata unitaria completata con successo; il payload contiene i byte del valore di ritorno codificati in icode
- StreamItem: invio in streaming di un singolo dato; il payload contiene i byte del tipo di elemento codificati in icode
- StreamEnd: terminazione normale dello streaming; il payload è vuoto
- Err: errore restituito dal livello applicativo; il payload contiene i byte del tipo di errore dell'interfaccia codificati in icode
- Captcha: è richiesta la verifica umana; il payload contiene dati opzionali per la sfida del captcha
- NeedSignin: non effettuato l'accesso o sessione scaduta
- NoPermission: permessi insufficienti
- RateLimit: attivazione del limite di frequenza
- MissFunc: il numero della funzione non esiste o è stato dismesso
- ArgsInvalid: fallimento della decodifica del corpo della richiesta, dei parametri di input o dell'header di richiesta del captcha
- BatchLimit: superamento del limite massimo di chiamate o di dimensione del payload per singolo batch
- Internal: errore interno non previsto lato server
- MiddlewareErr: rifiuto o fallimento di esecuzione del middleware

### Meccanismo di riprova del captcha

Quando più sottovoci concorrenti attivano contemporaneamente Captcha, il front-end non unisce i popup del captcha ma attiva per ogni call_id la funzione asincrona di captcha registrata dall'utente; una volta ottenute le credenziali, si reinvia una singola richiesta PUT portando le credenziali base64url nell'header HTTP c direttamente al server.

## Generazione del codice ed evoluzione incrementale

### Scansione e parametri di comando

Lo strumento da riga di comando analizza i parametri tramite clap_args e scansiona i moduli e le funzioni pubbliche nella directory di codice sorgente specificata:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Parametro posizionale: percorso della directory del codice sorgente dell'API Rust (contenente mod.rs o lib.rs)
- --rs: directory di output per l'enumerazione Rust, i binding di routing e il distributore generati
- --js: directory di output per i codificatori/decodificatori front-end, le funzioni di interfaccia e le dichiarazioni di tipo generate
- --runtime: percorso di importazione del runtime front-end nel codice generato, valore predefinito: ./_.js
- --icode-pkg: nome del pacchetto di runtime di base icode importato nel codice generato, valore predefinito: @i18n.site/icode
- --bigint-type: mappa gli alias di tipo specificati alla codifica/decodifica BigInt (u64n o i64n), supporta la separazione con virgola o la ripetizione del flag

### Generazione incrementale e stabile di enumerazioni e strutture dei parametri di input

Ogni scansione legge prima i file di generazione esistenti e allinea i numeri di sequenza in base al nome completo della funzione; alle funzioni nuove vengono assegnati numeri consecutivi, quelle eliminate conservano il numero come placeholder in commento senza mai riutilizzarlo, e se in futuro viene ripristinata una funzione con lo stesso nome si riprende il numero originale, garantendo la compatibilità del protocollo tra versioni durante il rilascio graduale e il riavvio a caldo:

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

Per i parametri di input delle funzioni di business, esclusi i parametri del framework, si applicano automaticamente le seguenti regole:

- In assenza di parametri di business, si invia direttamente un payload vuoto senza generare una struct aggiuntiva.
- Se l'unico parametro di business è già una struct personalizzata, questa viene riutilizzata direttamente.
- Per i singoli parametri di input scalari, container o enumerazioni, nonché per le funzioni con più parametri, viene automaticamente sintetizzata nel file generato una struct di input nascosta, in grado di trasportare le annotazioni metadata di icode, consentendo di aggiungere in futuro parametri opzionali in coda senza compromettere la compatibilità con i client precedenti.
- Se una funzione di business riceve parametri come &str o &[u8], la struct di input generata include automaticamente i parametri di lifetime e decodifica tramite zero-copy borrowing dal buffer della richiesta; i parametri Option consecutivi in coda ricevono automaticamente il marcatore di valore predefinito di icode.

### Tracciamento e verifica della raggiungibilità dei tipi

Lo scanner parte dai tipi

- Vengono generati solo i tipi effettivamente raggiungibili tramite l'interfaccia; le strutture dati private interne non vengono esposte al frontend.
- Le strutture generiche vengono istanziate in base agli argomenti concreti dell'interfaccia; gli alias di tipo vengono mappati automaticamente in modo trasparente.
- Gli attributi skip e default costante sui campi vengono sincronizzati; se il valore predefinito contiene espressioni complesse non valutabili in fase statica, si genera un errore durante la scansione.
- Per i tipi interi che richiedono una precisione completa a 64 bit, è supportata la mappatura di alias specificati alla codifica/decodifica BigInt tramite --bigint-type, evitando la perdita di precisione dei numeri in virgola mobile a doppia precisione dei browser.
- Se un tipo personalizzato raggiungibile è privo delle derive Encode o Decode di icode, durante la fase di scansione viene individuato direttamente il percorso del file e generato un errore.

### Struttura del prodotto JS e trasparenza dei commenti

In riferimento allo stile di compilazione statica di [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), la generazione del codice frontend è interamente implementata in Rust, senza dipendenze dal runtime Node o Bun:

- Le strutture e le tuple continuano a essere rappresentate con array posizionali compatti; in fase di compilazione, i combinatori nativi riutilizzati vengono estratti nei file condivisi _e.js e _d.js, i tipi con la stessa firma vengono riesportati automaticamente per il riutilizzo, in sinergia con lo tree-shaking del packer.
- Per le strutture viene generato simultaneamente un oggetto di costanti con gli indici dei campi, che supporta sia la destrutturazione tramite array sia l'accesso ai campi per nome tramite le costanti di indice, mantenendo un overhead nullo per oggetti wrapper.
- Le enum senza payload generano oggetti di costanti intere nominate; quelle con payload generano unioni di tuple discriminabili. Le enum e le strutture di errore di business vengono collegate automaticamente al decodificatore di errore della chiamata corrispondente.
- Ogni file di interfaccia importa le primitive di chiamata di base da ./_.js, collegando automaticamente il numero della funzione, il codificatore dei parametri in ingresso, il decodificatore dei parametri in uscita e il decodificatore
- Genera in modo sincrono i file di dichiarazione .d.ts completi, sfruttando le tuple nominate di TypeScript per preservare tutti i nomi dei campi, i tipi di costanti per l'indicizzazione dei campi e le definizioni delle varianti delle enum.
- Estrae le annotazioni di documentazione dal codice sorgente Rust e le trasferisce automaticamente alle funzioni, ai parametri, alle struct, ai campi e alle varianti delle enum nei file .js e .d.ts generati.

## Ergonomia del front-end

### Configurazione del runtime

Il runtime front-end ./_.js esporta State, StatusError e i seguenti hook di configurazione ambientale:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Imposta l'indirizzo di base dell'API o il prefisso del routing
setBase('/api')

// Opzionale: regola il limite del batching (di default, max 64 elementi e 256 KiB per batch)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Registra la logica del popup asincrono per il codice di verifica; ogni attivazione genera una chiamata separata, senza fusione
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Registra un hook globale per i codici di stato; il valore restituito può essere usato per annullare l'abbonamento
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Chiamate di business e batching automatico

Le funzioni front-end generate sono equivalenti a normali funzioni asincrone; il runtime mantiene una coda di invio in attesa per routing e consente di passare signal e headers tramite un parametro opzionale finale:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Le chiamate destinate allo stesso routing all'interno dello stesso ciclo di eventi vengono fuse automaticamente in una singola PUT tramite microtask
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// È possibile accedere ai campi tramite destrutturazione o costanti di indicizzazione della struct, senza oggetti wrapper aggiuntivi
const [uid, name] = user
console.log(uid, name, user[User.name])

// Gli errori di business fortemente tipizzati vengono decodificati e rilanciati automaticamente
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Password errata')
  }
}

// Il push in streaming dal server restituisce un AsyncIterable, con supporto per l'interruzione attiva tramite AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Ciao', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Regole di batching e invio diretto:

- Le chiamate unarie destinate allo stesso routing vengono inserite in coda e, all'aggiunta della prima voce, viene programmato un microtask per lo svuotamento unificato; quando il numero di voci in coda o i byte codificati raggiungono il limite, l'invio viene anticipato immediatamente.
- Le chiamate di retry con l'intestazione c per il codice di verifica, i payload che superano la soglia di byte per batch e le chiamate in streaming dal server aggirano automaticamente la coda di batching e avviano richieste PUT indipendenti, evitando che l'annullamento di una richiesta in streaming da parte del front-end interrompa per errore le chiamate brevi dello stesso batch.

## Cache dinamica dei certificati

Per gli scenari TLS e QUIC multi-dominio, fornisce un contratto di caricamento certificati e una cache single-core senza lock:

- Adattamento storage decoupled: hio_cert_trait::CertLoader non richiede il vincolo Send; il livello sottostante può detenere direttamente un pool di connessioni thread-local; load accetta un SNI opzionale (in assenza di SNI può restituire CertScope::Default) e supporta gli scope Exact e Wildcard.
- Fusione e rimozione concorrenti: hio_cert::CertStore è condiviso tramite Rc single-core; i cold load concorrenti per lo stesso dominio vengono fusi in una singola richiesta di back-end con controllo del timeout; sono supportate le policy di rimozione S3-FIFO e LRU, la cache negativa per risultati vuoti ed errori e la pulizia periodica in background.
- Rimozione sicura alla scadenza: al rilevamento della scadenza del certificato, a CertLoader::remove viene passato un ExpiredCert contenente l'impronta SHA-256 del certificato foglia, per evitare la rimozione errata di un nuovo certificato in scenari di rinnovo concorrente.
- Riutilizzo multiprotocollo: lo stesso CertStore, tramite resolve_tcp e resolve_quic, genera e memorizza in cache le configurazioni server TCP e QUIC rispettivamente secondo le liste ALPN configurate, e implementa l'interfaccia SniResolve per l'integrazione diretta con l'handshake TLS.

## Graceful shutdown e restart senza interruzioni

### Segnali di arresto e drenaggio delle connessioni

Il server monitora i segnali di interruzione e terminazione tramite hio_signal::ShutdownFlag (Server::with_shutdown_flag o la facciata Server::with_ctrl_c):

- All'arrivo del segnale, interrompe immediatamente l'accettazione di nuove connessioni, risveglia e chiude le connessioni long-polling inattive; contestualmente, invia un frame GOAWAY alle connessioni HTTP/2 e HTTP/3 attive per notificare ai client di migrare.
- Attende che le richieste in corso e i flussi attivi completino naturalmente entro la finestra di drain_timeout; in caso di timeout, recuperi in modo ordinato le connessioni residue ed esca dal processo.

### Hot restart su Linux in collaborazione con systemd

Progettato per un'architettura Linux con event loop indipendente per core, realizza un hot restart senza perdita di pacchetti tramite la collaborazione tra hio_restart e hio_quic_dcid:

- Smistamento a livello di kernel e migrazione TCP: ciascun core di lavoro ascolta sulla porta tramite SO_REUSEPORT; su Linux, KernelRouter crea una tabella di mappatura condivisa e vi allega un BpfProg (BPF_PROG_TYPE_SK_REUSEPORT). Una volta pronta la nuova istanza, si passa alla generazione attiva successiva (active_gen) affinché le nuove connessioni vengano indirizzate al nuovo processo; in parallelo, net.ipv4.tcp_migrate_req migra le connessioni di handshake non ancora prelevate da accept.
- Routing QUIC basato su DCID: il server QUIC codifica versione magic number, numero di generazione e numero del core di lavoro nell'identificatore di connessione di destinazione DcidRoute. Durante la finestra di aggiornamento, il programma eBPF instrada i pacchetti di handshake a testa lunga verso la nuova generazione, mentre i pacchetti dati a testa corta che recano la vecchia generazione vengono reindirizzati al core corrispondente del vecchio processo; quest'ultimo emette un GOAWAY HTTP/3 per guidare la migrazione dei client.
- Flusso di collaborazione con systemd: l'unità di servizio adotta il modello Type=notify; SdNotify segnala a systemd gli stati Ready, Reloading e Stopping, quindi trasferisce tramite socket Unix i descrittori di file della tabella di mappatura BPF prima di notificare al vecchio processo di completare il drain.
- Soluzione di fallback per macchine di sviluppo e ambienti limitati: su macOS o in ambienti privi dei permessi CAP_BPF / CAP_NET_ADMIN, si passa automaticamente al trasferimento dei descrittori di file di ascolto tramite SCM_RIGHTS su socket Unix (handoff_listener), completando lo svuotamento delle connessioni in combinazione con GOAWAY.
