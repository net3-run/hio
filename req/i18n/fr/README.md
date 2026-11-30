[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Client HTTP thread-local de hio.

Il rassemble l'URL, la pool de connexions, les messages HTTP/1.1, le multiplexage HTTP/2, HPACK, DNS, TLS et JSON dans une même couche, mais chaque composant reste indépendant : chaque connexion n'appartient qu'à un seul cœur, l'état est géré par `Rc`, `RefCell` et `Cell`, et le chemin chaud ne contient ni verrou ni opération atomique.

Au niveau supérieur, on écrit `get`, `post` et `.await` comme avec un client classique ; en aval, la pool de connexions mono-cœur et les connexions multiplexées restent réutilisées. Les middlewares sont composés avec `AsyncFn` de Rust 2024, toute la chaîne est monomorphisée à la compilation, sans produire de `Box<dyn ...>`.

## Caractéristiques principales

- Mono-cœur sans verrou : la pool de connexions, la table de flux et les fenêtres de débit sont modélisées par propriété de thread, sans partage inter-cœurs.
- Réutilisation de connexions : les connexions HTTP/1.1 inactives sont réintroduites dans la pool par site ; après épuisement d'une réponse `keep-alive`, elle revient automatiquement dans la pool. Les connexions HTTP/2 persistent par site et sont réutilisées.
- Négociation automatique du protocole : TLS propose `h2` et `http/1.1` selon `AlpnPolicy` ; après la poignée de main, `alpn_protocol` détermine si l'on utilise le multiplexage ou la connexion par messages. En clair, HTTP/2 Prior Knowledge est utilisable directement.
- Téléversement sans copie : `.body_file(file, offset, len)` passe par `send_file` sur une connexion en clair ou déléguée au noyau ; en TLS utilisateur, bascule automatiquement en lecture/écriture chiffrée, sans jamais contourner la protection des enregistrements.
- Réception sans copie : `chunk_managed` de HTTP/2 renvoie directement des blocs de frames poolés ; HTTP/1.1 copie depuis la fenêtre de lecture de la connexion puis la restitue immédiatement.
- Middlewares monomorphisés : `AsyncFn`, `Next`, `pipe` et `Middleware` forment un pipeline sans boîtier ; les retry, timeouts et en-têtes d'authentification sont inlinés à la compilation.
- Protection stricte des messages : les risques de request smuggling tels que `Content-Length` conflictuels, coexistence de `Transfer-Encoding` et `Content-Length`, `obs-fold`, etc., sont tous rejetés.
- JSON optionnel : `sonic-rs` n'est introduit qu'avec la fonctionnalité `json` ; le build par défaut ne contient aucune dépendance JSON.

## Démarrage rapide

L'exemple ci-dessous correspond à `examples/req_basic.rs` : sur un backend simulé déterministe, un serveur keep-alive est lancé, puis on démontre successivement le middleware de retry, le middleware d'en-tête d'authentification, les fonctions thread-local `get`/`post` et `into_buf`.

```rust
//! Démo HTTP/1.1 exécutée sur un backend simulé déterministe.
//!
//! Le programme lance d'abord un serveur keep-alive in-process, tronque volontairement la première réponse pour donner du travail au middleware de retry,
//! puis envoie des requêtes respectivement via le client typé et les fonctions thread-local.
//! Aucun socket réel n'est touché ; le programme s'exécute instantanément sur toute plateforme.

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

/// Nombre maximal d'octets lus en une seule lecture par le serveur de démo.
const READ_CHUNK: usize = 4096;

/// Corps de réponse renvoyé par le serveur une fois la connexion établie.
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

    // La première requête rencontre une réponse tronquée ; le middleware de retry ouvre une nouvelle connexion et réussit.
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

    // Le middleware d'en-têtes injecte un champ dans une requête ordinaire.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Le chemin pratique utilise le client par défaut thread-local.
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

    // Le constructeur du middleware n'est qu'une valeur ordinaire ; cette ligne montre qu'on peut construire une valeur auxiliaire d'en-tête sans détenir de client.
    let _mid = header_mid("x-example", "value");
  });
}

/// Lit davantage d'octets dans `buf` ; renvoie `false` en fin d'entrée.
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

/// Lit un en-tête de requête et renvoie sa longueur.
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

/// Gère les requêtes keep-alive ; la première réponse est volontairement tronquée.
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

## Fonctions optionnelles

Aucune dépendance optionnelle n'est activée par défaut.

- `json` : active le codec `sonic-rs` et ajoute `.json_body()`, `Response::json()` et `DefaultResponse::json()`.
- `tls` : active `hio_tls` et `rustls` ; ajoute HTTPS, la négociation ALPN et `ClientBuilder::with_tls_cfg`.
- `ktls` : sur `tls`, délégue la couche d'enregistrements TLS au noyau Linux ; après la poignée de main, la connexion n'occupe plus d'état TLS en espace utilisateur. Si le module `tls` n'est pas chargé dans le noyau, bascule automatiquement en espace utilisateur.

Activez-les dans les dépendances de `Cargo.toml` selon les besoins, par exemple JSON et TLS ensemble : `features = ["json", "tls"]`.

## Client

`ClientBuilder::new(driver)` prend un driver ; une fois construit, on obtient un `Client` clonable. Le clone n'incrémente qu'un compteur de référence ; toutes les poignées partagent la pool de connexions, le parseur et la configuration TLS.

Configuration courante :

- `with_timeout(Duration)` : délai par défaut pour l'ensemble de la requête ; `.timeout()` permet de le passer par requête.
- `with_pool_cfg(PoolCfg)` : plafonds de connexions inactives par site et globaux, durée de survie en inactivité.
- `with_alpn(AlpnPolicy)` : `Http1Only`, `Auto` ou `H2PriorKnowledge`.
- `with_default_header(name, value)` : injecté lorsque la requête ne contient pas ce champ.
- `with_max_redirect(u32)` : défaut 5 ; à 0, ne suit aucun redirection.
- `with_resolver(Resolver)` : remplace le résolveur DNS par défaut.
- `with_clock(Rc<dyn Clock>)` : remplace l'horloge utilisée pour les horodages d'inactivité ; en test déterministe, on passe un driver simulé.
- `with_tls_cfg(ClientConfig)` : utilise la configuration rustls construite par l'appelant ; à la construction, `alpn_protocols` est tout de même écrasée et l'extraction des clés de débit est activée.
- `with_root_cert(der)` : ajoute une ancre de confiance DER à la configuration par défaut.

L'ensemble de certificats racines de la configuration TLS par défaut est vide ; pour HTTPS, il faut fournir explicitement une ancre de confiance ou une configuration complète, sinon la poignée de main échouera faute de pouvoir vérifier le certificat du serveur.

```rust
// system_root_li() lit le store de certificats de la plateforme et renvoie une liste de CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// On peut aussi simplement appeler .with_root_cert(der) pour ajouter une ancre de confiance individuelle.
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

`Client` propose `get`, `post`, `put`, `delete`, `head` et `request(method, url)`. Les méthodes de `RequestBuilder` sont toutes chaînables :

- `header(name, value)` : ajoute un champ ; le nom est normalisé en minuscules.
- `body_buf(impl IoBuf)` : copie le préfixe visible en corps mémoire.
- `body_local(LocalBuf)` : transfère directement le corps mémoire sans copie supplémentaire.
- `body_file(file, offset, len)` : utilise une plage de fichier comme corps de requête.
- `timeout(Duration)` : écrase le délai de cette requête.
- `json_body(&T)` : sérialise en corps JSON et définit le type de contenu.
- `send()` : envoie via le pipeline par défaut.
- `send_with(mid)` : encapsule une couche de middleware supplémentaire autour de `Client::execute`.
- `into_request()` : ne fait que résoudre l'URL et renvoie un `Request`, pratique pour composer des services sur mesure.

`Response` expose :

- `status()` : renvoie un `StatusCode`, avec `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` et `is_informational()`.
- `header(name)` : cherche le premier champ par nom, insensible à la casse.
- `header_li()` : renvoie des vues de tous les champs dans l'ordre filaire.
- `chunk_managed()` : renvoie le prochain fragment `LocalBuf` ; `None` en fin.
- `into_buf()` : agrège le reste du corps de réponse dans un `LocalBuf`.
- `json::<T>()` : décode le reste du corps de réponse en JSON.

Les types de corps de requête et de code d'état sont `Body`, `Method`, `StatusCode` et `HeaderPair` ; `Method::custom` valide les méthodes personnalisées selon la syntaxe token de RFC 9110.

## Middlewares

Les middlewares reposent sur `AsyncFn` : un service est n'importe quel `AsyncFn(Request) -> Result<Response>`, un middleware est `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` compose les deux, `Middleware` encapsule le résultat ; toute la chaîne est sans dispatch dynamique.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Les middlewares qui doivent conserver une configuration s'implémentent via `Mid` : sa méthode `run` prend le service interne comme paramètre générique, les fonctions auxiliaires n'ont donc pas à nommer le type de service concret, et tout reste entièrement monomorphisé.

- `retry_mid(RetryCfg)` : ne retente que les méthodes idempotentes ; par défaut, deux tentatives. `RetryCfg` prend en charge `with_max_retry`, `with_delay`, `with_backoff` et `with_retry_if` ; les critères intégrés couvrent `UnexpectedEof`, reset de connexion, broken pipe et timeout. Les requêtes dont le corps n'est pas rejouable (ex. fichier ouvert) ne sont pas retentées.
- `timeout_mid(Duration)` : délai par tentative ; en dépassement, renvoie `ReqError::Timeout`.
- `header_mid(name, value)` : injecté lorsque le champ est absent.
- `bearer_auth_mid(token)` : injecte `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` branche un middleware `AsyncFn` brut, `Middleware::with_mid` branche un constructeur `Mid` ; les deux peuvent alterner en chaînage.

## Client par défaut thread-local

`install_default_client(client)` installe un client concret sur le thread courant ; `clear_default_client()` le retire. On peut ensuite appeler les fonctions libres sans détenir explicitement de client :

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Les fonctions libres incluent `get`, `post`, `put`, `delete`, `head` et `request(method, url)` ; elles renvoient un `DefaultRequestBuilder` et, après envoi, un `DefaultResponse`. Le slot par défaut est conservé dans `thread_local! { LazyCell<RefCell<Option<...>>> }`, aucune allocation si inutilisé.

Ce chemin pratique doit effacer le type de driver concret, chaque appel boîte donc un futur local ; le `Client` typé et tout le pipeline de middlewares restent sans boîtier. Si aucun client n'est installé, l'envoi renvoie `ReqError::NoDefaultClient`.

## Réutilisation de connexions et négociation de protocole

Les connexions HTTP/1.1 sont classées par site dans `ConnPool`. Lorsque le corps de réponse est entièrement épuisé et que `keep-alive` est actif, le bail est marqué réutilisable via `mark_reusable` ; les connexions abandonnées prématurément, en erreur de protocole ou en timeout sont fermées immédiatement. Un hook de récupération à 1 Hz sur l'exécuteur nettoie les connexions inactives expirées ; `Client::idle_conn_cnt()` et `idle_site_cnt()` permettent d'observer l'état de la pool.

Les connexions HTTP/2 sont conservées par site dans une carte mono-cœur ; plusieurs requêtes sur une même connexion détiennent chacune un `H2Stream` indépendant. Après réception d'un `GOAWAY`, une défaillance de transport ou une fermeture, la prochaine consultation retire la connexion et en crée une nouvelle si besoin ; la carte a un plafond par site, au-delà duquel les connexions indisponibles sont éliminées en priorité.

Pour le choix du protocole :

- Clair + `H2PriorKnowledge` : scinde directement le `TcpStream` et envoie le préambule HTTP/2.
- Clair + toute autre politique : utilise HTTP/1.1.
- TLS : après la poignée de main, lit ALPN ; si `h2` est négocié, scinde le flux TLS pour basculer en HTTP/2, sinon HTTP/1.1.

Si l'hôte de l'URL est un littéral IPv4 ou IPv6, la connexion est directe sans requête DNS ; pour les autres hôtes, le traitement suit Happy Eyeballs v2 de RFC 8305 : requêtes AAAA et A en parallèle, tri en entrelaçant les familles, prochaine tentative de connexion toutes les 250 ms, le premier succès l'emporte et annule les autres. L'échec ou le vide d'une famille n'entrave pas l'autre.

Les redirections sont suivies par défaut jusqu'à 5 sauts, gérant 301, 302, 303, 307 et 308. Pour 303 et 301/302 non idempotents, la requête devient `GET` et le corps est abandonné, les champs décrivant ce corps sont également retirés ; 307/308 conservent la méthode et le corps rejouable, sinon la réponse est renvoyée telle quelle. Les `Location` relatifs sont résolus selon RFC 3986 ; les références purement fragmentaires comme `#fragment` conservent le chemin et la chaîne de requête actuels ; un saut cross-origin supprime `authorization`, `cookie`, `proxy-authorization` et l'ancien `host`. À épuisement des sauts, renvoie `ReqError::TooManyRedirect` ; avec `with_max_redirect(0)`, aucun suivi, la réponse `3xx` est renvoyée directement.

## Structure des modules

- `src/client.rs` : client, constructeur, requêtes et réponses, client par défaut et dispatch de protocole.
- `src/mid.rs` : middlewares `AsyncFn`, `Next`, `pipe`, `Middleware` et injection de retry, timeout et en-têtes.
- `src/auth.rs` : analyse d'URL et authority inline de 24 octets.
- `src/pool.rs` : pool de connexions inactives contrôlée par site et par volume, avec hooks de récupération.
- `src/h1.rs` : scan des messages HTTP/1.1, analyse des en-têtes, décodage par chunks et encodage des requêtes.
- `src/hpack.rs` : table statique RFC 7541, codec Huffman conforme et table dynamique de 4 Ko.
- `src/h2.rs` : codec de frames RFC 9113, contrôle de débit bidirectionnel, machine à états de flux et point d'entrée de connexion.
- `src/error.rs` : `ReqError` unifié, les erreurs de dépendances sont transmises transparentement.
- `tests/client.rs` : cas fin en fin pour HTTP/1.1, HTTP/2, upload de fichier, redirections, JSON, middlewares, client par défaut et TLS.
- `tests/h2.rs` : régressions sur le codec HPACK, la machine à états de frames, le contrôle de débit, l'annulation et le réveil.
- `tests/miri_mem.rs` : annulation, retry sur demi-paquet, annulation cent flux, retour à zéro de la récupération et audit de densité sur mille connexions.

## Tests

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

La partie simulée de `tests/miri_mem.rs` s'exécute sous Miri avec Tree Borrows et vérification stricte de provenance ; la partie boucle réelle établit mille connexions keep-alive sur Linux et macOS, affiche `ktls_cnt`, `user_tls_size`, `rss_delta_kb` et `kb_per_conn`, et vérifie que le nombre de descripteurs revient au point de départ. Sur Linux avec `ktls` activé et le module `tls` chargé dans le noyau, `ktls_cnt` doit être 1000 et `user_tls_size` doit être 0 ; sinon, bascule en TLS utilisateur avec moins de 2 Ko par connexion.
