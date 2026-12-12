# hio_api

Cadre unifié de HTTP (HTTP/1.1, HTTP/2, HTTP/3), de cache de certificats dynamique et de traitement par lots en flux, fondé sur le runtime asynchrone thread-local de hio et le codage-binaire en colonnes de [icode](https://atomgit.com/i18n-site/rs/tree/main/icode).

Les requêtes RPC utilisent uniformément la méthode PUT ; les entrées, sorties et erreurs métier sont codées en icode. Une seule requête prend en charge des appels concurrents multiplexés et la poussée en flux côté serveur, et génère automatiquement, par un balayage purement conventionnel sans macro, des énumérations incrémentales et des modules d'appel côté navigateur.

## Objectifs de conception

- Serveur multi-protocoles unifié : fournit HTTP/1.1 par défaut, active TLS, HTTP/2 et QUIC/HTTP/3 (développés intégralement en interne) via des fonctionnalités à la demande, et expose une abstraction cohérente du routage et de la réponse en flux.
- Architecture thread-local sans verrou : reprend le modèle de boucle d'événements exclusive par cœur de hio ; les chemins critiques n'introduisent ni verrou inter-cœurs
- Traitement par lots groupé et flux multiplexés : permet de monter des middlewares indépendants sur une route ; les appels simultanés sur la même route sont regroupés en un seul envoi PUT ; le serveur les exécute en parallèle et les renvoie par flux avec un encadrement explicite, dans l'ordre de leur achèvement ; il prend également en charge les envois continus du serveur pour un appel unique.
- Mécanisme de barrière pour les en-têtes : le générateur de code analyse à la compilation les signatures d'interface pour détecter la présence de SetCookie ou SetHeader et génère RpcHandler::writes_head ; le serveur retarde l'envoi des en-têtes de réponse jusqu'à ce que tous les appels d'en-tête soient terminés, puis envoie les en-têtes regroupés et reprend le flux.
- Cache de certificats dynamique sans verrou sur un seul cœur : charge et fusionne les certificats à la demande selon le SNI pour les requêtes simultanées ; prend en charge le partage de certificats génériques et les rappels d'expiration ; une même instance de cache fournit des configurations serveur TCP et QUIC distinctes selon l'ALPN.
- Génération de code purement conventionnelle et sans macro : analyse la syntaxe Rust pour scanner les répertoires conventionnels et les fonctions async publiques ; maintient de manière incrémentale une énumération de fonctions et un répartiteur dont les identifiants ne sont jamais réutilisés ; génère, en référence à [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), des modules JS optimisés par tree-shaking ainsi que des déclarations de types complètes.
- Regroupement automatique transparent et réessai des CAPTCHA : le runtime du navigateur exécute des micro-tâches par route pour regrouper automatiquement les appels ; les appels en flux côté serveur sont envoyés indépendamment et peuvent être annulés ; en cas de code d'état CAPTCHA, les fenêtres pop-up ne sont pas regroupées, et chaque appel est réessayé séparément, les identifiants étant renvoyés dans les en-têtes de requête.
- Redémarrage sans interruption et arrêt propre : intègre ShutdownFlag pour vider les files d'attente lors de l'arrêt ; fournit sous Linux un processus de redémarrage à chaud sans perte de paquets compatible avec systemd, couvrant la migration TCP et le routage noyau QUIC basé sur l'encodage DCID.

## Division en modules

Le répertoire api ne conserve que les suites RPC de haut niveau :

- api/core (hio_api_core) : noyau de traitement par lots en flux basé sur icode, définissant l'encadrement explicite des réponses, les codes d'état State, le contexte de requête Ctx et la lecture d'attributs, le cache d'extracteurs au sein d'un même lot, la barrière d'en-têtes RpcHandler::writes_head et StreamTx.
- api/cookie (hio_api_cookie) : middleware de cookies d'appareil et extracteur DeviceId ; un seul i Cookie transporte un identifiant de longueur fixe et sa date d'émission.
- api/captcha (hio_api_captcha) : extracteur d'identifiants pour le réessai des CAPTCHA, décodant le base64url sans remplissage contenu dans l'en-tête c.
- api/gen (hio_api_gen / hio-api-gen) : outil en ligne de commande d'analyse syntaxique Rust et de génération de code ; analyse les paramètres via clap_args et produit une énumération Func incrémentale et stable, un répartiteur serveur, des modules de codage-décodage front-end et des déclarations de types.
- api/js : runtime côté navigateur _.js, fournissant une file d'attente de micro-tâches pour le regroupement automatique, l'analyse en flux avec encadrement, le réessai indépendant des CAPTCHA et des hooks pour les codes d'état.

## Ergonomie du back-end

### Définition d'interfaces purement conventionnelle et sans macro

Conformément à la convention de répertoire de [hpc](https://github.com/i18n-site/hpc), les sous-modules publics du répertoire racine correspondent à des groupes de routes ; les fonctions async publiques de chaque sous-module sont directement exposées comme des interfaces, sans qu'il soit nécessaire d'annoter les fonctions métier avec des macros de processus.

Par exemple, la correspondance des répertoires est la suivante :

- pub mod pub_api dans api/mod.rs est exposé comme le module de route gen::pub_api
- pub async fn signin dans api/auth.rs est exposé comme une interface de ce groupe

Les paramètres sont automatiquement distingués par type lors de l'analyse syntaxique :

- Les primitives et gestionnaires du framework, notamment &Ctx, SetCookie, SetHeader et StreamTx, ne figurent pas dans la liste des paramètres front-end.
- Les extracteurs sont tous déclarés via Ext, par exemple Ext(user): Ext<AuthUser> ; les types métier s'écrivent avec leur chemin complet, comme Ext<hio_srv_mw::Ip> ou Ext<hio_api_cookie::DeviceId>, et sont automatiquement extraits par le contexte serveur.
- Tous les autres paramètres sont mappés dans l'ordre de leur déclaration en tant que paramètres d'entrée de l'appel front-end, l'ensemble étant transmis avec l'encodage icode.

Exemple d'écriture d'une fonction métier :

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

// Appel unaire : omettre le second paramètre générique lorsqu'aucun type d'erreur personnalisé n'est requis
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Extracteurs personnalisés et erreurs métier fortement typées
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

// Interface d'écriture des en-têtes de réponse : si la signature contient SetCookie ou SetHeader, marquer writes_head du code généré sur true
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Retourner un code d'état CAPTCHA avec une charge utile challenge optionnelle
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Les erreurs métier sont automatiquement converties en trames d'erreur fortement typées via ?
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Envoi en flux côté serveur : envoyer des éléments en continu via StreamTx
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // En cas de déconnexion du client, send renvoie une erreur ; la tâche amont est alors immédiatement interrompue et libérée
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Extracteurs et cache au sein d'un même lot

Les appels simultanés d'un même lot partagent le contexte de requête Ctx. Une fois qu'un extracteur personnalisé a implémenté Extract, il est mis en cache dans le contexte thread-local selon TypeId au sein de ce lot, évitant ainsi que plusieurs sous-appels simultanés ne recherchent à nouveau l'état de connexion ou la base de données.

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
      // Interrompre directement le sous-appel courant avec un code d'état du framework
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Barrière d'en-têtes et exécution parallèle

Les en-têtes de réponse HTTP doivent être envoyés avant la première trame du corps de réponse, sinon le serveur ne peut plus envoyer de Set-Cookie.

Le générateur de code génère RpcHandler::writes_head(&self, func_id: u32) -> bool selon la signature de la fonction métier ; le serveur bascule son mode de sortie en fonction de la présence d'appels d'en-tête dans le lot :

- Lorsqu'un lot ordinaire ne contient aucune interface d'écriture d'en-têtes, le middleware externe envoie immédiatement les en-têtes de réponse HTTP après avoir terminé leur écriture ; les sous-appels s'exécutent en parallèle et renvoient les trames dans l'ordre de leur achèvement.
- Lorsqu'un lot contient des interfaces d'écriture d'en-tête, tous les sous-appels sont toujours lancés simultanément et en parallèle, mais l'envoi des en-têtes de réponse HTTP est différé jusqu'à la fin de toutes les interfaces d'écriture d'en-tête ; les trames d'appels ordinaires terminées en premier sont temporairement stockées dans un tampon mémoire. Lorsque la dernière interface d'écriture d'en-tête se termine ou s'arrête prématurément, les en-têtes de réponse sont fusionnés et envoyés immédiatement, puis le tampon est vidé et la sortie en flux direct est reprise.

### Routage, middlewares et démarrage

Le routage est assemblé sous forme de chaîne générique, permettant la coexistence de routes HTTP ordinaires et de routes de traitement par lots groupés ; toutes les routes et tous les middlewares sont combinés en un état unique au moment de la compilation, sans surcoût lié à la distribution dynamique. Les couches sont imbriquées de l'intérieur vers l'extérieur selon l'ordre d'enregistrement : les couches enregistrées ultérieurement se situent à l'extérieur et reçoivent les requêtes en premier.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Groupe public : montage du middleware de cookie d'identification de l'appareil
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Groupe d'authentification : possibilité de monter des middlewares indépendants avant de les intégrer à la route principale
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Route HTTP ordinaire
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Middleware externe commun
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Le cross-origin des cookies d'appareil nécessite l'activation explicite des identifiants
        .with_credential(true)
        // L'en-tête de réessai du captcha doit être explicitement autorisé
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

Le composant sous-jacent hio_srv::Server fournit des points d'entrée explicites pour le pilotage : Server::on(core, addr) et Server::with_listener(listener) ; lorsque la fonctionnalité h3 est activée, with_alt_svc et serve_h3(app, h3_cfg) permettent de servir simultanément HTTP/1.1, HTTP/2 et HTTP/3 sur le même port, en partageant le même ensemble de routes, de middlewares et de drapeau d'arrêt.

### Middlewares et outils de requête

Se référer à [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) et [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) pour les extraire en tant que middleware et extracteur thread-local. Le cookie d'appareil est fourni par `hio_api_cookie`, les middlewares HTTP généraux par `hio_srv_mw`, et les identifiants de captcha par `hio_api_captcha` :

- CookieI : utilise un seul cookie i, dont la valeur est une identification d'appareil de seize octets suivie d'une date d'émission fixe de quatre caractères ; en cas d'absence ou d'invalidité, des octets aléatoires sont générés, encodés en base64url et renvoyés, avec les attributs HttpOnly, Secure, Path=/ et Partitioned, pour une durée de validité maximale de quatre cents jours.
- Renouvellement automatique : si la date d'émission dépasse l'intervalle de renouvellement par défaut d'environ douze jours, ou si elle se situe dans le futur, le même i est renvoyé avec une date d'émission mise à jour ; les requêtes effectuées dans l'intervalle n'entraînent aucun en-tête de réponse. Le proxy frontal utilise les 22 premiers caractères comme clé de routage stable.
- Stratégie de domaine : par défaut, CookieDomain::AUTO_TLD est utilisé pour extraire les étiquettes du domaine principal à partir du Host de la requête (le nombre d'étiquettes peut être ajusté via with_tld_level) ; il est également possible d'utiliser CookieDomain::fixed pour spécifier un domaine fixe, ou CookieDomain::HOST_ONLY pour limiter l'application au Host actuel.
- RealIp : par défaut, les en-têtes de requête des proxys ne sont pas considérés comme fiables. Après appel à .trusted(), l'adresse réelle du client est analysée dans l'ordre de priorité suivant : CF-Connecting-IP, X-Real-IP, X-Forwarded-For ; en l'absence de correspondance ou si la fiabilité n'est pas activée, l'adresse de l'extrémité de la connexion est utilisée en secours.
- CaptchaToken : lit l'identifiant de captcha encodé en base64url dans l'en-tête de requête de réessai c et l'injecte dans le contexte pour vérification par l'interface.
- Cors : prend en charge CorsOrigin::Any, CorsOrigin::Echo et CorsOrigin::Fixed, et intercepte automatiquement les requêtes préalables OPTIONS pour renvoyer 204 ; par défaut, seul content-type est autorisé, et l'en-tête de captcha est ajouté via allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit : vérifie la limite de taille en octets du corps de la requête au stade du middleware et renvoie 413 Payload Too Large en cas de dépassement.
- TraceLog : lorsque la cible de journalisation Info correspondante est activée, enregistre pour chaque requête la méthode, le chemin, le code d'état, l'adresse de l'extrémité distante et le temps d'exécution en microsecondes.

## Protocole en ligne et codes d'état

### Découpage des requêtes et réponses en trames

La méthode de requête est fixée à PUT, et le corps de la requête contient un seul CallLi encodé en icode :

- id_li : liste des numéros de séquence des appels, sans doublon au sein d'un même lot
- func_li : liste des numéros d'énumération des fonctions
- arg_li : liste des octets encodés en icode correspondant aux paramètres d'entrée

La réponse renvoie HTTP 200 et utilise des trames de longueur explicite au sein du flux DATA de HTTP/1.1 avec Transfer-Encoding: chunked ou de HTTP/2 et HTTP/3 ; l'analyse est indépendante des frontières de découpage au niveau de la couche de transport :

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Au sein d'un même lot, les différents call_id sont renvoyés dans l'ordre réel de leur achèvement ; pour une interface en flux côté serveur, plusieurs trames StreamItem sont émises consécutivement pour le même call_id, suivies d'une trame StreamEnd ou d'une trame d'erreur. Lorsque call_id est égal à 0, cela indique une erreur au niveau du lot, telle qu'un échec de décodage de l'ensemble du lot ou un dépassement de la quantité ou du volume autorisé.

### Définition des codes d'état

Le niveau inférieur utilise un u8 pour représenter l'état d'un seul appel ; le framework réserve les sémantiques suivantes :

- Ok : appel unitaire réussi, la charge utile contient les octets de la valeur de retour encodés en icode
- StreamItem : envoi d'une seule donnée en flux, la charge utile contient les octets de l'élément encodés en icode
- StreamEnd : fin normale de l'envoi en flux, charge utile vide
- Err : erreur renvoyée par la couche métier, la charge utile contient les octets du type d'erreur de l'interface encodés en icode
- Captcha : vérification homme-machine requise, la charge utile contient des données facultatives de défi de captcha
- NeedSignin : non connecté ou session expirée
- NoPermission : autorisation insuffisante
- RateLimit : déclenchement de la limitation de débit
- MissFunc : le numéro de fonction n'existe pas ou a été retiré
- ArgsInvalid : échec du décodage du corps de la requête, des paramètres d'entrée ou de l'en-tête de requête de captcha
- BatchLimit : dépassement de la limite de quantité d'appels ou de volume de charge utile pour un lot
- Internal : erreur interne non anticipée côté serveur
- MiddlewareErr : refus ou échec d'exécution du middleware

### Mécanisme de réessai du captcha

Lorsque plusieurs sous-appels simultanés déclenchent Captcha, le frontend ne fusionne pas les fenêtres pop-up de captcha ; il déclenche plutôt, pour chaque call_id, la fonction asynchrone de captcha enregistrée par l'utilisateur. Une fois l'identifiant obtenu, il renvoie séparément une requête PUT, en transportant l'identifiant encodé en base64url dans l'en-tête de requête HTTP c directement vers le serveur.

## Génération de code et évolution incrémentale

### Analyse et paramètres de commande

L'outil en ligne de commande analyse les paramètres via clap_args et scanne les modules et fonctions publics dans le répertoire de code source spécifié :

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Paramètre positionnel : chemin du répertoire source de l'API Rust (contenant mod.rs ou lib.rs)
- --rs : répertoire de sortie pour les énumérations, liaisons de routage et distributeurs Rust générés
- --js : répertoire de sortie des fonctions de code/décode front-end, des fonctions d'interface et des déclarations de types générées
- --runtime : chemin d'import du runtime front-end dans le code généré, par défaut ./_.js
- --icode-pkg : nom du package runtime icode de base importé dans le code généré, par défaut @i18n.site/icode
- --bigint-type : mappe un alias de type spécifié vers un code/décode BigInt (u64n ou i64n), accepte la séparation par virgule ou la répétition du paramètre

### Génération incrémentale et stable des énumérations et structures de paramètres

À chaque scan, les fichiers générés existants sont d'abord lus et les numéros d'origine sont alignés sur le nom complet de la fonction ; les nouvelles fonctions reçoivent des numéros séquentiels, les fonctions supprimées conservent leur numéro en emplacement réservé par commentaire (jamais réutilisé), et si une fonction du même nom est rétablie ultérieurement, elle reprend son numéro d'origine, garantissant la compatibilité du protocole entre versions successives lors des déploiements progressifs et des redémarrages à chaud :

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

Pour les paramètres d'entrée des fonctions métier, hormis les paramètres du framework, les règles suivantes s'appliquent automatiquement :

- En l'absence de paramètres métier, une charge vide est envoyée directement, sans génération de structure supplémentaire.
- Si le seul paramètre métier est déjà une structure personnalisée, celle-ci est réutilisée directement.
- Un paramètre d'entrée scalaire unique, conteneur ou énumération, ainsi qu'une fonction à plusieurs paramètres, génèrent automatiquement dans le fichier une structure d'entrée masquée portant une annotation de métadonnées icode, afin de permettre l'ajout ultérieur de paramètres optionnels en fin de liste sans rompre la compatibilité des anciens clients.
- Si une fonction métier reçoit un paramètre sous forme de &str ou &[u8], la structure d'entrée générée porte automatiquement un paramètre de lifetime et emprunte le décodage par zéro copie depuis le tampon de requête ; les paramètres Option consécutifs en fin de liste se voient automatiquement adjoindre le marqueur de valeur par défaut icode.

### Suivi et validation de la reachabilité des types

Le scanner part du type racine de l'interface exposée par chaque route et suit, à travers les paramètres d'entrée, les valeurs de retour, les entrées StreamTx et les erreurs métier, les structures personnalisées, énumérations et aliases de types référencés entre modules et espaces de travail :

- Seuls les types effectivement atteignables par l'interface sont générés ; les structures de données internes privées ne sont pas exposées au front-end.
- Les structures génériques sont instanciées selon les arguments réels de l'interface ; les alias de type sont résolus automatiquement par transparence.
- Synchronise les attributs skip et default constant sur les champs ; si la valeur par défaut contient une expression complexe ne pouvant être évaluée statiquement, une erreur est signalée à la phase de scan.
- Pour les types entiers nécessitant une précision complète sur 64 bits, il est possible via --bigint-type de mapper un alias donné vers un code/décode BigInt, évitant ainsi la perte de précision en virgule flottante double dans les navigateurs.
- Si un type personnalisé atteignable ne dispose pas du dérivé Encode ou Decode d'icode, le scan localise directement le chemin du fichier et signale une erreur.

### Structure des artefacts JS et transmission des commentaires

Suivant le style de compilation statique de [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), la génération de code front-end est implémentée en Rust pur, sans dépendance à un runtime hôte Node ou Bun :

- Les structures et tuples conservent une représentation en tableau positionnel compact ; à la compilation, les combinateurs natifs réutilisés sont extraits dans les fichiers partagés _e.js et _d.js, les types de signature identiques sont automatiquement réexportés en vue d'une réutilisation, en coordination avec le tree-shaking du bundler.
- Un objet de constantes d'index de champ est généré pour chaque structure, permettant à la fois la déstructuration par tableau et l'accès par nom via les constantes d'index, sans surcoût d'objet enveloppe.
- Les énumérations sans charge génèrent un objet de constantes entières nommées ; celles avec charge génèrent une union de tuples identifiables ; les énumérations et structures d'erreurs métier sont automatiquement liées au décodeur d'erreurs de l'appel correspondant.
- Chaque fichier d'interface importe les primitives d'appel de base depuis ./_.js, liant automatiquement le numéro de fonction, le codeur d'entrée, le décodeur de sortie et le décodeur d'erreurs.
- Un fichier de déclaration .d.ts complet est produit simultanément, exploitant les tuples nommés de TypeScript pour préserver tous les noms de champs, les types de constantes d'index et les définitions de variantes d'énumération.
- Les commentaires de documentation du code source Rust sont extraits et transmis automatiquement aux fonctions, paramètres, structures, champs et variantes d'énumération dans les fichiers .js et .d.ts générés.

## Ergonomie du front-end

### Configuration du runtime

Le runtime front-end ./_.js exporte State, StatusError et les hooks de configuration d'environnement suivants :

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Définir l'adresse de base ou le préfixe de routage de l'interface
setBase('/api')

// Optionnel : ajuster la limite de lot (par défaut, un lot comporte au plus 64 entrées et 256 Ko)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Enregistrer la logique de popup de captcha asynchrone ; chaque déclenchement entraîne un appel distinct, non fusionné
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Enregistrer un hook global de code de statut ; la valeur renvoyée peut servir à désabonner
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Appels métier et lotage automatique

Les fonctions front-end générées sont identiques à des fonctions asynchrones classiques ; le runtime maintient une file d'attente par route et permet de passer signal et headers via un dernier paramètre optionnel :

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Dans un même cycle d'événements, les appels dirigés vers la même route sont fusionnés par micro-tâche en un unique PUT
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Les champs sont accessibles par déstructuration ou par constantes d'index de structure, sans objet enveloppe supplémentaire
const [uid, name] = user
console.log(uid, name, user[User.name])

// Les erreurs métier fortement typées sont décodées automatiquement avant d'être levées
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Mot de passe incorrect')
  }
}

// Le streaming côté serveur renvoie un AsyncIterable, avec prise en charge de l'interruption active via AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Bonjour', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Règles de lotage et d'envoi direct :

- Les appels unaires vers la même route sont mis en file et un micro-tâche est planifié dès l'ajout de la première entrée pour effectuer un rinçage groupé ; lorsque le nombre d'entrées ou le nombre d'octets encodés atteint la limite, l'envoi est déclenché immédiatement.
- Les appels de reprise portant l'en-tête de captcha c, les charges dépassant le seuil d'octets par lot ainsi que les appels de streaming serveur contournent automatiquement la file de lotage et émettent des requêtes PUT autonomes, afin d'éviter qu'une annulation d'un flux côté front-end ne coupe à tort les courts appels du même lot.

## Cache de certificats dynamiques

Pour les scénarios TLS et QUIC multi-domaines, un contrat de chargement de certificats et un cache uniprocessus sans verrou sont proposés :

- Adaptation de stockage découplée : hio_cert_trait::CertLoader n'impose pas de contrainte Send, la couche inférieure peut détenir directement un pool de connexions thread-local ; load reçoit un SNI optionnel (en l'absence de SNI, CertScope::Default peut être retourné) et prend en charge les plages Exact et Wildcard.
- Fusion et élimination concurrentes : hio_cert::CertStore est partagé via Rc uniprocessus ; les chargements froids concurrents pour un même domaine sont fusionnés en un seul retour à la source, contrôlé par un délai d'attente ; stratégies d'éviction S3-FIFO et LRU, cache négatif pour résultats vides et erreurs, ainsi que nettoyage périodique en arrière-plan.
- Suppression sûre des expirations : à la détection de l'expiration d'un certificat, un ExpiredCert portant l'empreinte SHA-256 du certificat feuille est transmis à CertLoader::remove, afin d'éviter la suppression à tort d'un nouveau certificat lors d'un renouvellement concurrent.
- Réutilisation inter-protocoles : le même CertStore génère et met en cache via resolve_tcp et resolve_quic les configurations serveur TCP et QUIC selon les listes ALPN configurées, et implémente l'interface SniResolve pour se connecter directement à la poignée de main TLS.

## Arrêt propre et redémarrage sans interruption

### Signal d'arrêt et vidange des connexions

Le serveur surveille les signaux d'interruption et de terminaison via hio_signal::ShutdownFlag (Server::with_shutdown_flag ou la façade Server::with_ctrl_c) :

- À la réception du signal, l'acceptation de nouvelles connexions est immédiatement arrêtée et les connexions longues inactives sont réveillées puis fermées ; simultanément, une trame GOAWAY est envoyée aux connexions HTTP/2 et HTTP/3 actives pour notifier la migration des clients.
- Les demandes en cours et les flux actifs sont attendus jusqu'à leur achèvement naturel dans la fenêtre drain_timeout ; au-delà du délai, les connexions résiduelles sont récupérées de manière ordonnée avant la sortie du processus.

### Redémarrage à chaud sur Linux en coordination avec systemd

Conçu pour l'architecture Linux à boucle d'événements indépendante par cœur, le redémarrage à chaud sans perte de paquet est réalisé par la coordination de hio_restart et hio_quic_dcid :

- Routage noyau et migration TCP : chaque cœur de travail écoute sur le port via SO_REUSEPORT ; sous Linux, KernelRouter crée une table de mappage partagée et y attache BpfProg (BPF_PROG_TYPE_SK_REUSEPORT) ; une fois la nouvelle instance prête, la génération active_gen est commutée pour que les nouvelles connexions soient dirigées vers le nouveau processus, en coordination avec net.ipv4.tcp_migrate_req pour migrer les connexions de poignée de main encore non extraites par accept.
- Routage QUIC basé sur le DCID : le serveur QUIC encode la version magique, le numéro de génération et le numéro de cœur de travail dans l'identifiant de connexion cible DcidRoute ; pendant la fenêtre de montée de version, le programme eBPF achemine les paquets de poignée de main à en-tête long vers la nouvelle génération et renvoie les paquets de données à en-tête court portant l'ancienne génération vers le cœur correspondant du processus ancien, qui émet en coordination une trame HTTP/3 GOAWAY pour guider la migration des clients.
- Flux de coordination systemd : l'unité de service utilise le mode Type=notify ; SdNotify signale à systemd les états Ready, Reloading et Stopping, puis transmet le descripteur de fichier de la table de mappage BPF via un socket de domaine Unix avant de notifier l'ancienne instance pour le drain.
- Repli pour machines de développement et environnements restreints : sous macOS ou dans des environnements dépourvus des privilèges CAP_BPF / CAP_NET_ADMIN, le système dégrade automatiquement le mécanisme pour transférer le descripteur de fichier d'écoute via SCM_RIGHTS (handoff_listener) sur un socket de domaine Unix, en combinant GOAWAY pour achever le drain des connexions.
