# hio_api

Marc d'HTTP unificat (HTTP/1.1, HTTP/2 i HTTP/3), amb emmagatzematge dinàmic de certificats i processament per lots en flux, basat en el temps d'execució asíncron local per fils hio i en la codificació/descodificació binària columnar [icode](https://atomgit.com/i18n-site/rs/tree/main/icode).

Les sol·licituds RPC utilitzen uniformement el mètode PUT; les entrades, sortides i errors de negoci s'encodegen amb icode. Una sola sol·licitud admet crides concurrents multiplexades i enviament en flux des del servidor, i genera automàticament enumeracions incrementals i mòduls de crida per al navegador mitjançant un escaneig basat exclusivament en convencions i sense macros.

## Objectius de disseny

- Servidor unificat multiprotocol: per defecte ofereix HTTP/1.1, i mitjançant característiques permet activar TLS, HTTP/2 i les implementacions pròpies de QUIC i HTTP/3, exposant externament una abstracció coherent de rutes i respostes en flux.
- Arquitectura local per fils sense bloquejos: manté el model d'hio d'un bucle d'esdeveniments exclusiu per nucli; la ruta crítica no introdueix bloquejos entre nuclis, operacions atòmiques ni despatxament dinàmic amb embalatge, i la cadena de middleware es monostabilitza en temps de compilació.
- Processament per lots agrupats i fluxos multiplexats: permet connectar middleware independents a cada ruta; les crides concurrents d'una mateixa ruta s'empaqueten en una única sol·licitud PUT. El servidor les executa concurrentment i les reenvia en flux segons l'ordre de finalització mitjançant un encadrat explícit, i també admet l'enviament continu des del servidor per a una sola crida.
- Mecanisme de barrera per als caps: el generador de codi analitza en temps de compilació si la signatura de la interfície conté SetCookie o SetHeader i genera RpcHandler::writes_head. El servidor retarda l'enviament dels caps de resposta fins que s'hagin completat totes les crides que els modifiquen; un cop tots estan llests, els envia agrupats i reprèn la sortida en flux.
- Emmagatzematge dinàmic de certificats sense bloquejos i per a un sol nucli: carrega i combina certificats segons SNI quan calgui, gestiona sol·licituds concurrents i admet l'ús compartit de certificats comodí i callbacks d'expiració. La mateixa instància d'emmagatzematge genera configuracions de servidor TCP i QUIC segons ALPN.
- Generació de codi basada exclusivament en convencions i sense macros: analitza amb la sintaxi de Rust els directoris designats i les funcions asíncrones públiques, manté de manera incremental una enumeració de funcions amb identificadors mai reutilitzats i un despatxador, i en correspondència amb [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) genera mòduls JS amb eliminació selectiva de codi i declaracions de tipus completes.
- Agrupació automàtica transparent i reintent amb captca: el temps d'execució del navegador executa microtasques per ruta i les agrupa automàticament; les crides en flux del servidor s'envien de manera independent i es poden cancel·lar. Quan es rep un codi d'estat de captca, no es combinen finestres emergents: cada crida es torna a enviar per separat i les credencials es retransmeten mitjançant els caps de sol·licitud.
- Reinici sense interrupcions i aturada elegant: integra ShutdownFlag per buidar les operacions pendents abans d'apagar; per a Linux, ofereix un procés de reinici en calent sense pèrdua de paquets compatible amb systemd, que cobreix la migració TCP i el ruteig del nucli QUIC basat en la codificació DCID.

## Divisió de mòduls

El directori api només conté els components RPC de nivell superior:

- api/core (hio_api_core): nucli de processament per lots en flux basat en icode, que defineix l'encadrat explícit de respostes, els codis d'estat State, el context de sol·licitud Ctx i l'accés als atributs, l'emmagatzematge per a extractors del mateix lot, la barrera de caps RpcHandler::writes_head i StreamTx.
- api/cookie (hio_api_cookie): middleware de cookies de dispositiu i extractor de DeviceId; cada i Cookie inclou un identificador de longitud fixa i la data d'emissió.
- api/captcha (hio_api_captcha): extractor de credencials per reintentar el captca, que descodifica el base64url sense farciment contingut al cap c.
- api/gen (hio_api_gen / hio-api-gen): eina de línia d'ordres per a l'escaneig de la sintaxi de Rust i la generació de codi. Analitza els paràmetres mitjançant clap_args i produeix enumeracions Func incrementals i estables, el despatxador del servidor, els mòduls de codificació/descodificació del front-end i les declaracions de tipus.
- api/js: temps d'execució del navegador en forma de _.js, que proporciona una cua de microtasques per a l'agrupació automàtica, un analitzador d'encadrat en flux, reintents independents per al captca i ganchos per als codis d'estat.

## Ergonomia del backend

### Definició d'interfícies basada exclusivament en convencions i sense macros

Seguint la convenció de directoris de [hpc](https://github.com/i18n-site/hpc), els submòduls públics del directori arrel corresponen a grups de rutes, i les funcions asíncrones públiques que contenen s'exposen directament com a interfícies, sense necessitat d'afegir macros de procés a les funcions de negoci.

Per exemple, el mapeig de directoris és el següent:

- pub mod pub_api dins d'api/mod.rs s'exposa com el mòdul de ruta gen::pub_api
- pub async fn signin dins d'api/auth.rs s'exposa com una interfície d'aquest grup

Els paràmetres es distingeixen automàticament segons el tipus durant l'anàlisi sintàctica:

- Les primitives i els manipuladors del marc, inclosos &Ctx, SetCookie, SetHeader i StreamTx, no s'inclouen a la llista de paràmetres del front-end.
- Els extractors es declaren uniformement mitjançant Ext, per exemple Ext(user): Ext<AuthUser>; els tipus de negoci s'escriuen amb la ruta completa, com Ext<hio_srv_mw::Ip> o Ext<hio_api_cookie::DeviceId>, i s'extreuen automàticament del context del servidor.
- Tots els altres paràmetres es mapegen, segons l'ordre de declaració, als paràmetres d'entrada de les crides del front-end, i es transmeten completament codificats amb icode.

Exemple d'escriptura d'una funció de negoci:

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

// Crida unària: quan no cal definir un tipus d'error personalitzat, s'omet el segon paràmetre genèric
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Extractor personalitzat i error de negoci fortament tipat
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

// Interfície per escriure caps de resposta: si la signatura conté SetCookie o SetHeader, writes_head del codi generat queda marcada com true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Retorna un codi d'estat de captca amb una càrrega útil opcional challenge
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Els errors de negoci es converteixen automàticament en trames d'error fortament tipades mitjançant ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Enviament en flux des del servidor: envia entrades de manera contínua mitjançant StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // Si el client talla la connexió, send retorna un error; la funció surt immediatament i allibera les tasques ascendents
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Extractors i emmagatzematge per al mateix lot

Totes les crides concurrents d'un mateix lot comparteixen el context de sol·licitud Ctx. Un cop un extractor personalitzat implementa Extract, queda emmagatzemat en el context local per fils segons TypeId dins del mateix lot, cosa que evita que múltiples subcrides concurrents consultin repetidament l'estat d'inici de sessió o la base de dades.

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
      // Interromp directament la subcrida actual amb un codi d'estat del marc
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Barrera per als caps de resposta i execució concurrent

Els caps de resposta HTTP s'han d'enviar abans del primer fragment del cos de resposta; altrament, el servidor ja no podrà emetre Set-Cookie.

El generador de codi crea RpcHandler::writes_head(&self, func_id: u32) -> bool segons la signatura de la funció de negoci. El servidor canvia de mode de sortida segons si el lot conté o no crides que modifiquen els caps:

- Quan un lot normal no conté cap interfície que escrigui caps, el middleware extern envia immediatament els caps de resposta HTTP després d'haver-los escrit, i les subcrides s'executen concurrentment i reenvien les trames segons l'ordre de finalització.
- Quan un lot conté interfícies d'escriptura de caps, totes les subcrides s'initien simultàniament i de manera concurrent, però l'enviament dels caps de resposta HTTP queda ajornat fins que totes les interfícies d'escriptura de caps hagin finalitzat; les trames de crides normals que acaben primer s'emmagatzemen temporalment en un búfer de memòria, i quan la darrera interfície d'escriptura de caps finalitza o surt abans d'hora, es combinen els caps de resposta i s'envien immediatament; tot seguit, es buida el búfer i es reprèn l'enviament en flux directe.

### Enrutejament, middleware i inici

L'enrutejament utilitza una composició encadenada i genèrica, i permet que coexisteixin les rutes HTTP normals i les rutes de processament per lots agrupats; totes les rutes i els middleware es combinen en un únic estat durant la compilació, sense sobrecàrrega de distribució dinàmica. Les capes s'encasten de dins cap a fora segons l'ordre de registre: les registrades posteriorment queden a l'exterior i reben primer les sol·licituds.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Grup públic: muntatge del middleware de la cookie d'identificació del dispositiu
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Grup d'autenticació: es poden connectar middleware independents segons calgui abans d'integrar-los a la ruta principal
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Ruta HTTP normal
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Middleware públic de capa externa
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // La cookie de dispositiu requereix activar explícitament les credencials per al trànsit entre dominis
        .with_credential(true)
        // El cap de reintent del codi de verificació cal permetre'l explícitament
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

El component subacent hio_srv::Server ofereix punts d'entrada explícits: Server::on(core, addr) i Server::with_listener(listener); quan s'activa la característica h3, mitjançant with_alt_svc i serve_h3(app, h3_cfg) es poden servir simultàniament HTTP/1.1, HTTP/2 i HTTP/3 al mateix port, compartint el mateix conjunt de rutes, middleware i senyal d'aturada.

### Middleware i eines de sol·licitud

Consulteu [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) i [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) per extreure'n un middleware i un extractor locals al fil. La cookie de dispositiu la proporciona `hio_api_cookie`, els middleware HTTP genèrics els proporciona `hio_srv_mw` i les credencials del codi de verificació les proporciona `hio_api_captcha`:

- CookieI: només utilitza una cookie i, el valor de la qual és una identificació de dispositiu de setze bytes més una data d'emissió de quatre caràcters de longitud fixa; si falta o és invàlida, es generen bytes aleatoris, s'codifiquen en base64url i s'envien amb els atributs HttpOnly, Secure, Path=/ i Partitioned, i amb una validesa màxima de quatre-cents dies.
- Renovació automàtica: si la data d'emissió supera l'interval de renovació predeterminat d'uns dotze dies, o si es troba en el futur, es torna a enviar la mateixa cookie i i s'actualitza la data d'emissió; les sol·licituds efectuades dins de l'interval no escriuen cap cap de resposta. El proxy perimetral pren els primers 22 caràcters com a clau d'enrutejament estable.
- Estratègia de domini: per defecte, s'utilitza CookieDomain::AUTO_TLD per extreure l'etiqueta del domini principal final a partir del Host de la sol·licitud (el nombre d'etiquetes es pot ajustar mitjançant with_tld_level); també es permet CookieDomain::fixed per especificar un domini fix o CookieDomain::HOST_ONLY perquè només s'apliqui al Host actual.
- RealIp: per defecte, no es confia en els caps de sol·licitud dels proxies; després de cridar .trusted(), es resol l'adreça real del client seguint l'ordre de prioritat CF-Connecting-IP, X-Real-IP i X-Forwarded-For; si no coincideix cap cap o la confiança no està activada, es torna a l'adreça del punt final de la connexió.
- CaptchaToken: llegeix la credencial del codi de verificació codificada en base64url del cap de sol·licitud de reintent c i la injecta en el context perquè la interfície la pugui verificar.
- Cors: admet CorsOrigin::Any, CorsOrigin::Echo i CorsOrigin::Fixed, i intercepta automàticament les prevalidacions OPTIONS per retornar 204; per defecte només permet content-type, i el cap del codi de verificació s'afegeix mitjançant allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: comprova durant la fase de middleware que la longitud en bytes del cos de la sol·licitud no superi el límit màxim; si el supera, retorna 413 Payload Too Large.
- TraceLog: quan està activat l'objectiu de registre Info corresponent, registra el mètode, la ruta, el codi d'estat, l'adreça del punt final i el temps d'execució en microsegons de cada sol·licitud.

## Protocol de línia i codis d'estat

### Fragmentació de sol·licituds i respostes

El mètode de sol·licitud és sempre PUT, i el cos conté un únic CallLi codificat amb icode:

- id_li: llista de números de seqüència de les crides; dins del mateix lot, cap número de seqüència no es repeteix
- func_li: llista de números d'enumeració de funcions
- arg_li: llista de bytes codificats amb icode corresponents als paràmetres d'entrada

La resposta retorna HTTP 200 i utilitza una fragmentació explícita per longitud dins del flux DATA de HTTP/1.1 amb Transfer-Encoding: chunked o de HTTP/2 i HTTP/3; l'anàlisi és independent dels límits de fragmentació de la capa de transport:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Dins del mateix lot, els diferents call_id s'escriuen de nou segons l'ordre real de finalització; les interfícies de flux del servidor emeten diverses trames StreamItem consecutives per al mateix call_id i, finalment, envien StreamEnd o una trama d'error. Quan call_id és 0, indica un error de marc a nivell de lot, com ara un error durant la decodificació de tot el lot o un excés del límit de quantitat o volum.

### Definició dels codis d'estat

El nivell subacent utilitza u8 per representar l'estat d'una única crida; el marc reserva els següents valors:

- Ok: crida unitària satisfactòria; la càrrega útil conté els bytes del valor retornat codificats amb icode
- StreamItem: enviament en flux d'una única dada; la càrrega útil conté els bytes de l'element codificats amb icode segons el seu tipus
- StreamEnd: finalització normal dels enviaments en flux; la càrrega útil és buida
- Err: error retornat per la capa d'aplicació; la càrrega útil conté els bytes del tipus d'error de la interfície codificats amb icode
- Captcha: cal una verificació d'humà; la càrrega útil conté opcionalment dades del repte del codi de verificació
- NeedSignin: no s'ha iniciat sessió o la sessió ha caducat
- NoPermission: permisos insuficients
- RateLimit: s'ha activat la limitació de velocitat
- MissFunc: el número de funció no existeix o ja no està disponible
- ArgsInvalid: error en decodificar el cos de la sol·licitud, els paràmetres d'entrada o el cap de sol·licitud del codi de verificació
- BatchLimit: el nombre de crides o la mida de la càrrega útil d'un lot superen el límit màxim
- Internal: error intern no previst al servidor
- MiddlewareErr: el middleware ha rebutjat l'operació o ha fallat durant l'execució

### Mecanisme de reintent del codi de verificació

Quan diverses subcrides concurrents activen Captcha alhora, el front-end no fusiona els quadres emergents del codi de verificació, sinó que activa de manera independent la funció asíncrona de codi de verificació registrada per l'usuari per a cada call_id; un cop obtinguda la credencial, torna a enviar una sol·licitud PUT individual i la transmet directament al servidor mitjançant el cap de sol·licitud HTTP c, que porta la credencial codificada en base64url.

## Generació de codi i evolució incremental

### Escaneig i paràmetres de comandament

L'eina de línia d'ordres analitza els paràmetres mitjançant clap_args i escaneja els mòduls i les funcions públics del directori de codi font especificat:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Paràmetre posicional: ruta del directori de codi font de l'API de Rust (que conté mod.rs o lib.rs)
- --rs: directori de sortida per a les enumeracions, les vinculacions de rutes i el distribuïdor de Rust generats
- --js: directori de sortida per al codi de codificació/descodificació frontend, les funcions d'interfície i les declaracions de tipus generades
- --runtime: ruta d'importació del temps d'execució frontend en el codi generat; per defecte, ./_.js
- --icode-pkg: nom del paquet de temps d'execució bàsic d'icode a importar en el codi generat; per defecte, @i18n.site/icode
- --bigint-type: mapeja els àlies de tipus especificats a la codificació/descodificació de BigInt (u64n o i64n); admet separació per comes o passes repetides

### Generació incremental i estable d'enumeracions i estructures de paràmetres d'entrada

Cada escaneig llegeix primer els fitxers generats existents i alinea els números originals segons el nom complet de la funció; les funcions noves reben números consecutius, mentre que les funcions eliminades conserven els seus números com a comentaris (ocupació de lloc) i no es reutilitzen mai; si més endavant es recupera una funció amb el mateix nom, es continua utilitzant el número original, garantint així la compatibilitat del protocol entre versions durant el desplegament gradual i els reinicis en calent:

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

Pels paràmetres d'entrada de les funcions de negoci, excepte els paràmetres del marc, s'apliquen automàticament les regles següents:

- Quan no hi ha cap paràmetre de negoci, s'envia directament una càrrega útil buida, sense generar cap estructura addicional.
- Si l'únic paràmetre de negoci ja és una estructura personalitzada, es reutilitza directament aquesta estructura.
- Un únic paràmetre d'entrada escalar, de contenidor o d'enumeració, així com les funcions amb múltiples paràmetres, generen automàticament una estructura oculta de paràmetres d'entrada al fitxer generat, de manera que pugui portar el peu de metadades d'icode i permeti afegir opcionalment paràmetres al final sense trencar la compatibilitat amb els clients antics.
- Si una funció de negoci rep paràmetres com a &str o &[u8], l'estructura de paràmetres d'entrada generada inclou automàticament paràmetres de temps de vida i els descodifica mitjançant un préstec sense còpia des del búfer de sol·licitud; els paràmetres Option consecutius al final reben automàticament la marca de valor per defecte d'icode.

### Seguiment i verificació de l'accessibilitat dels tipus

El comprovador parteix dels tipus arrel de les interfícies exposades per cada ruta i segueix cap avall a través dels paràmetres d'entrada, els valors de retorn, les entrades de StreamTx i els errors de negoci, per localitzar estructures personalitzades, enumeracions i àlies de tipus que es refereixen entre mòduls i espais de treball:

- Només es generen els tipus realment accessibles des de les interfícies; les estructures de dades privades internes no queden exposades al frontend.
- Les estructures genèriques s'expandeixen mitjançant la monomorfització segons els arguments reals de la interfície; els àlies de tipus es resolen automàticament.
- Es sincronitzen els atributs skip i default constant dels camps; si el valor per defecte conté expressions complexes que no es poden avaluar en l'extrem estàtic, es genera un error durant l'escaneig.
- Pels tipus enteros que requereixen precisió completa de seixanta-quatre bits, es pot utilitzar --bigint-type per mapejar àlies especificats a la codificació/descodificació de BigInt, evitant així la pèrdua de precisió dels nombres de flotant de doble precisió dels navegadors.
- Si falta la derivació Encode o Decode d'icode en algun tipus personalitzat accessible, l'escaneig localitza directament la ruta del fitxer i genera un error.

### Estructura dels productes JS i transmissió transparent de comentaris

Seguint l'estil de compilació estàtica de [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), la generació de codi frontend s'implementa íntegrament en Rust, sense dependències del temps d'execució de Node o Bun:

- Les estructures i les tuples continuen expressant-se mitjançant arrays compactes per posició; en temps de compilació, els combinadors natius reutilitzats s'extreuen als fitxers compartits _e.js i _d.js, i els tipus amb la mateixa signatura es reexporten automàticament per reutilitzar-los, de manera que l'empaquetador pugui eliminar el codi no utilitzat segons calgui.
- Per a cada estructura es genera simultàniament un objecte constant d'índexs de camps, que permet tant la desestructuració en array com l'accés per nom mitjançant constants d'índex, sense cap sobrecàrrega d'objectes intermediaris.
- Les enumeracions sense càrrega útil generen objectes constants d'enters amb nom; les enumeracions amb càrrega útil generen unions de tuples discriminables; i les enumeracions i estructures d'errors de negoci es vinculen automàticament al descodificador d'errors corresponent a cada crida.
- Cada fitxer d'interfície importa les primitives de crida bàsiques des de ./_.js i vincula automàticament el número de funció, el codificador de paràmetres d'entrada, el descodificador de paràmetres de sortida i el descodificador d'errors.
- Es produeixen simultàniament fitxers de declaració .d.ts complets, que utilitzen tuples amb nom de TypeScript per conservar tots els noms de camps, els tipus de constants d'índex de camps i les definicions de variants d'enumeració.
- Els comentaris de documentació del codi font Rust s'extreuen i es transmeten automàticament a les funcions, els paràmetres, les estructures, els camps i les variants d'enumeració generats en .js i .d.ts.

## Ergonomia del frontend

### Configuració del temps d'execució

El temps d'execució frontend ./_.js exporta State, StatusError i els següents ganchs de configuració d'entorn:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Estableix l'adreça base de la interfície o el prefix de la ruta
setBase('/api')

// Opcional: ajusta el límit màxim de consolidació (per defecte, fins a seixanta-quatre entrades i dos-cents cinquanta-sis KiB per lot)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Registra la lògica de la finestra emergent de codi de verificació asíncrona; cada activació es crida per separat, sense fusionar-se
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Registra un ganxo global per als codis d'estat; el valor retornat es pot utilitzar per cancel·lar la subscripció
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Crides de negoci i consolidació automàtica

Les funcions frontend generades es comporten com les funcions asíncrones normals; el temps d'execució manté una cua de pendent per ruta i admet la transmissió de signal i headers mitjançant un paràmetre opcional final:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Les crides adreçades a la mateixa ruta dins del mateix bucle d'esdeveniments es fusionen automàticament en una única petició PUT mitjançant microtasques
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Es poden accedir els camps mitjançant desestructuració o constants d'índex de l'estructura, sense objectes intermediaris
const [uid, name] = user
console.log(uid, name, user[User.name])

// Els errors de negoci fortament tipats es descodifiquen automàticament i es llancen
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Contrasenya incorrecta')
  }
}

// La transmissió en flux del servidor retorna un AsyncIterable i admet la interrupció activa mitjançant AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Hola', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Regles de consolidació i enviament directe:

- Les crides unàries a la mateixa ruta s'afegeixen a la cua i, quan s'hi afegeix la primera entrada, es programa una microtasca per buidar-la de manera unificada; quan el nombre d'entrades de la cua o la mida en bytes després de codificar arriba al límit, s'envia immediatament abans d'hora.
- Les crides de reintent que porten el capçal de codi de verificació c, les càrregues útils excessivament grans que superen el límit de bytes d'un lot i les crides en flux del servidor es salten automàticament la cua de consolidació i inicien sol·licituds PUT independents, per evitar que la cancel·lació d'una sol·licitud en flux al frontend interrompi accidentalment crides curtes del mateix lot.

## Emmagatzematge en memòria cau dinàmic de certificats

Pels escenaris TLS i QUIC amb múltiples dominis, s'ofereix un contracte de càrrega de certificats i una memòria cau sense bloquejos d'un nucli:

- Aïllament de l'adaptació d'emmagatzematge: hio_cert_trait::CertLoader no requereix la restricció Send i el nivell inferior pot mantenir directament un grup de connexions local al fil; load accepta un SNI opcional (si no hi ha SNI, pot retornar CertScope::Default) i admet els àmbits Exact i Wildcard.
- Fusió concurrent i eliminació: hio_cert::CertStore es comparteix mitjançant un Rc d'un nucli; les càrregues en fred concurrents per al mateix domini es fusionen en una única recuperació des de l'origen i estan subjectes a un temps límit; admet estratègies d'eliminació S3-FIFO i LRU, memòria cau negatiu per a resultats buits i errors, així com neteja programada en segon pla.
- Eliminació segura en caducar: quan es detecta que un certificat ha caducat, s'envia a CertLoader::remove un ExpiredCert que conté l'empremta SHA-256 del certificat fulla, per evitar eliminar per error un certificat nou en escenaris de renovació concurrent.
- Reutilització entre protocols: el mateix CertStore genera i emmagatzema en memòria cau les configuracions de servidor TCP i QUIC mitjançant resolve_tcp i resolve_quic, respectivament, segons les llistes ALPN configurades, i implementa la interfície SniResolve per connectar-se directament al handshake TLS.

## Tancament elegant i reinici sense interrupcions

### Senyals d'aturada i buidatge de connexions

El servidor monitoritza les senyals d'interrupció i terminació mitjançant hio_signal::ShutdownFlag (Server::with_shutdown_flag o la façana Server::with_ctrl_c):

- Tan bon punt rep el senyal, deixa d'acceptar noves connexions de manera immediata, desperta les connexions llargues inactives i les tanca; alhora, envia trames GOAWAY a les connexions HTTP/2 i HTTP/3 actives per notificar als clients que migrin.
- Espera que les peticions en curs i els fluxos actius finalitzin de manera natural dins del període drain_timeout; un cop superat el temps límit, recupera ordenadament les connexions restants i finalitza el procés.

### Reinici en calent a Linux en coordinació amb systemd

Destinada a l'arquitectura de bucles d'esdeveniments independents per nucli a Linux, implementa reinicis en calent sense pèrdua de paquets mitjançant la coordinació entre hio_restart i hio_quic_dcid:

- Desviament a nivell de nucli i migració TCP: cada nucli de treball escolta el port mitjançant SO_REUSEPORT; a Linux, KernelRouter crea una taula de mapeig compartida i hi adjunta BpfProg (BPF_PROG_TYPE_SK_REUSEPORT); un cop la nova instància està a punt, canvia la generació active_gen perquè les noves connexions entrin al nou procés i, conjuntament amb net.ipv4.tcp_migrate_req, migra les connexions de mà que encara no han estat acceptades mitjançant accept.
- Enruteament QUIC basat en DCID: el servidor QUIC codifica la versió màgica, el número de generació i el número del nucli de treball dins de l'identificador de connexió de destinació DcidRoute; durant la finestra d'actualització, el programa eBPF lliura els paquets de mà de capçalera llarga a la nova generació i reenvia els paquets de dades de capçalera curta que porten la generació antiga al nucli corresponent del procés antic; aquest procés antic, al seu torn, emet HTTP/3 GOAWAY per orientar la migració dels clients.
- Procés coordinat amb systemd: la unitat de servei utilitza el mode Type=notify, i SdNotify informa a systemd dels estats Ready, Reloading i Stopping; després transmet els descriptors de fitxer de la taula de mapeig BPF mitjançant un sòcol de domini Unix i notifica a la instància antiga que buidi les connexions.
- Replantejament per a màquines de desenvolupament i entorns restringits: a macOS o en entorns sense els permisos CAP_BPF / CAP_NET_ADMIN, es redueix automàticament a transmetre els descriptors de fitxer d'escolta mitjançant SCM_RIGHTS en sòcols de domini Unix (handoff_listener) i completar el buidatge de connexions mitjançant GOAWAY.
