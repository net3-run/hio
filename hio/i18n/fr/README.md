# hio

Façade de runtime asynchrone à un seul thread par cœur. L'application ne dépend que de ce seul crate, le backend de plateforme étant choisi statiquement à la compilation : sous Linux, io_uring ou epoll ; sous macOS, kqueue ; sous Windows, IOCP ; en bare-metal, l'anneau de complétion fourni par la carte.

Le nom du paquet et celui de la bibliothèque sont tous deux `hio`. Les symboles de câblage tels que les groupes d'ordonnancement, les étiquettes de type de canal et les conversions kTLS sont marqués `#[doc(hidden)]` ; les contrats de backend comme `DriverCfg` et `PollMode` sont désormais exposés par `hio::r#trait`, la surface publique étant celle des modules ci-dessous.

Chaque couche est activée à la demande : réseau (TCP/UDP/UDS), fichiers, DNS, TLS, client HTTP, signaux, minuteries, planification inter-cœurs et canaux. Aucun vol de travail global, aucun état partagé entre cœurs ; chaque cœur possède son propre pilote, son pool de tampons et sa file de tâches, et la coordination inter-cœurs se fait uniquement par messages et réveils.

## Caractéristiques clés

- Dépendance unique : l'application n'écrit que `use hio::...` ; les backends et paquets de domaine sont assemblés statiquement par les features, et le choix de plateforme n'est pas délégué à chaque appel.
- Exclusivité par cœur : un `Runtime` pilote un cœur, les tâches n'exigent pas `Send` ; pilote, pool de tampons et files ne traversent aucun thread.
- Alias de plateforme statiques : `PlatPlatform`, `PlatDriver` et `PlatTopo` sont liés au système cible à la compilation, le code métier étant monomorphisé en conséquence ; `PlatWake` est le handle de réveil renvoyé par `local_wake`.
- Paliers matériel : `RuntimeBuilder` déduit la profondeur de boucle, le mode d'attente et le plafond du pool bloquant selon les préréglages et la détection matérielle ; `Runtime::profile` rapporte les valeurs réellement en vigueur.
- Entrées bimodales : `Runtime::block_on` est conduit manuellement ; `#[hio::main]` et `#[hio::test]` assemblent à la compilation un point d'entrée mononucléaire ou symétrique multinucléaire.
- Fonctionnalités orthogonales : réseau, fichiers, DNS, TLS, HTTP, signaux, canaux et grille inter-cœurs sont chacun verrouillés par feature ; les couches non activées n'entrent pas dans le graphe de dépendances.
- Facade nu : sous `target_os = "none"`, compilation avec `#![no_std]` + `alloc` ; les types de domaine sont conservés, le `Runtime` exclusif à l'hôte est retiré.

## Utilisation et interface

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Construit un runtime mono-cœur ; la boucle d'événements est liée au thread courant.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Les tâches n'exigent pas `Send` et peuvent capturer des états mono-thread comme `Rc` et `RefCell`.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Runtime mono-cœur

`Runtime::new` construit avec la configuration par défaut ; pour préciser un backend, un palier ou l'attachement à un cœur, utiliser `RuntimeBuilder`.

- `RuntimeBuilder::new` : par défaut `Backend::Auto`, `ProfilePreset::Balanced`, sans attachement à un cœur.
- `backend` : `Auto`, `IoUring`, `Epoll`, `Kqueue` et `Iocp` ; si une boucle non prise en charge par la plateforme courante est demandée, `build` renvoie `Unsupported`.
- `preset` / `profile` : choisir un palier, ou installer directement un `HardwareProfile` déduit.
- `pin_cpu` / `pin_li` / `numa_local` : attacher un cœur logique unique, un ensemble de cœurs ou le nœud NUMA le plus proche.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all` : graduation de la roue temporelle et géométrie des boucles.
- `build` : crée le `Runtime` ; les polls ou enregistrements refusés par le noyau déclenchent un repli, signalé fidèlement par `profile`.

`Runtime` fournit :

- `block_on` : pilote un future sur le thread courant et installe le contexte de pilote actif durant la phase de blocage.
- `spawn` / `spawn_in` : place une tâche `!Send` dans le groupe d'ordonnancement du cœur courant et renvoie un `JoinHandle` attendable ; les groupes d'ordonnancement et les réglages de quota s'obtiennent depuis `hio::rt::tuning`.
- `spawn_blocking` : confie une closure bloquante au pool de threads de travail à démarrage paresseux du cœur local.
- `set_group_share` / `group_share` : ajuster la part équitable du groupe de planification.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state` : lire le pilote, les capacités, le palier et le handle de réveil du cœur local.
- `current_driver` / `try_current_driver` : récupérer le pilote du cœur courant depuis l'intérieur du runtime.

### Signaux et Ctrl+C

`hio::signal` expose les flux de signaux, l'attente unique, la surcharge et le verrou de fermeture, ainsi que la liaison implicite de l'entrée Ctrl+C au runtime courant. `ShutdownFlag` enregistre Ctrl+C (`watch_ctrl_c_shutdown` inclut également `SIGTERM` sous Unix) dans un verrou partageable entre les cœurs ; les boucles de trames ne pouvant pas attendre n'ont qu'à interroger `hit` entre chaque trame.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Un appel en dehors du runtime renvoie une erreur, sans plus être converti en false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Restaure le terminal, affiche un résumé, puis quitte.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset` : créer le verrou, interroger, lire le type de signal, positionner et réinitialiser manuellement.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown` : écoutent respectivement Ctrl+C et les signaux de fermeture sur le runtime courant, enregistrent les livraisons dans le verrou existant et renvoient le `SignalWatch` du backend ; un appel en dehors du runtime renvoie une erreur.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with` : exécutent un rappel une seule fois lors de la première livraison, la tâche restant rattachée au runtime courant.

Lorsque `SignalWatch` est détruit, seuls les descripteurs sont libérés ; la tâche d'écoute survit avec le runtime. Pour l'annuler, appelez son `abort`.

### Tampons fixes

`hio::fs` expose les lectures/écritures de tampons enregistrés déjà implémentées par le backend ; l'appelant n'a pas besoin de nommer les types `io_uring` :

- `fixed_buf` : indique si le pilote courant utilise des tampons enregistrés fixes ; `epoll`, `kqueue` et IOCP renvoient `false`, le bare-metal ne fournissant pas cette façade.
- `register_buf_li` / `unregister_buf_li` : enregistre une zone de mémoire contiguë comme tampon fixe ; pendant l'enregistrement, cette mémoire ne doit être ni libérée ni réallouée.

Après l'enregistrement, les `read_at` / `write_at` ordinaires basculent automatiquement sur `READ_FIXED` / `WRITE_FIXED` lorsque le tampon est entièrement contenu dans un emplacement enregistré ; les tampons situés en dehors continuent d'emprunter le chemin normal. Les transferts fixes portent toujours la propriété du tampon ; si le future est annulé, le pilote conserve le tampon jusqu'à l'achèvement, ce qui évite d'avoir besoin d'une interface supplémentaire à pointeurs bruts. La cause fréquente d'un échec d'enregistrement est la limite de mémoire verrouillée (locked-memory) du noyau ; dans ce cas, `fixed_buf` reste `true` et l'appelant doit décider s'il poursuit l'enregistrement selon la valeur de retour de `register_buf_li`. `unregister_buf_li` est `unsafe` : il faut attendre l'achèvement de tous les transferts fixes avant de désenregistrer.

### Multi-cœurs et entrées macro

`run_each` crée un `Runtime` attaché à chaque cœur, exécute symétriquement la même closure et collecte les résultats dans l'ordre des cœurs.

```rust
use hio_trait::Placement;

// 4 cœurs renvoient chacun leur propre indice.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` et `#[hio::test]` sont réexportés par [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) sous la feature `macro`. Par défaut, `mode = "master"` ; avec `mode = "each"`, chaque cœur exécute sa propre copie et la valeur du cœur 0 est renvoyée.

```rust
use std::io;

// Assemblage à la compilation d'une entrée mono-cœur.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Serveur HTTP

Avec la feature `srv` activée, `hio::srv` fixe `hio_srv` au pilote de la plateforme actuelle et fournit `Server::bind` et `with_ctrl_c` qui récupèrent implicitement le runtime courant :

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // L'adresse d'écoute est liée sur le cœur du runtime, et le verrou Ctrl+C est installé en conséquence.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener` : lient le cœur du runtime courant, un cœur réseau explicite ou un socket déjà en écoute.
- `with_ctrl_c` : installe une surveillance Ctrl+C / `SIGTERM` activée une seule fois par `serve`, équivalente à transmettre `ShutdownFlag::new()`.
- `as_inner` / `into_inner` : récupèrent le `hio_srv::Server` dont les paramètres de pilote sont explicites.
- `with_tls` et `serve_h3` sont respectivement introduits par les features `srv-tls` et `srv-h3`.

### Paliers matériel

`ProfilePreset` comporte `Balanced`, `Latency`, `Throughput` et `LowMemory`. `Runtime::profile` renvoie la profondeur de boucle réellement acceptée par le pilote, `poll_mode`, `napi`, `page_byte`, etc. ; les demandes refusées par le noyau apparaissent sous forme de valeurs de repli, sans que la valeur demandée soit érigée en fait.

### Réexportation des modules

Les modules `hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` et `hio::tty` exposent les types du crate correspondant selon les fonctionnalités activées. `hio::rt` fournit `Runtime`, `CoreCtx`, `run_each` ainsi que des alias statiques de plateforme (dont `PlatWake`) ; son sous-module `tuning` expose la configuration des groupes de planification, du préemption et de l'état des cœurs ; `hio::r#trait` fournit les contrats de périphérie tels que `DriverCfg`, `PollMode` et `SetupTier`. `hio::time` fournit `sleep`, `timeout`, `interval`, `TimerSlot` et la lecture de l'heure murale ; `hio::slab` réexporte en complément les listes chaînées intrusives, `WakerSlot`, `WeakHookList` et les files différées ; `hio::buf` réexporte en complément `ManagedBuf` et les primitives de copie par pooling ; `hio::sync` inclut les canaux de diffusion `watch` ; `hio::topo` fournit la détection de topologie, la liste des cœurs disponibles et le bindage de cœurs. `hio::tcp` fournit en outre `listen`, `listen_reused`, `connect` et `connect_host` ; `hio::idle` fournit, sous la fonctionnalité `idle`, `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` et `idle_set_on` ; `hio::dns` réexporte, sous la fonctionnalité `tcp`, `connect_happy` et `connect_happy_with` ; `hio::tls` réexporte `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` et `ktls_compiled` ; `hio::cert` agrège et réexporte, sous la fonctionnalité `cert`, `hio_cert` et `hio_cert_trait` ; `hio::signal` fournit en outre `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` et `watch_ctrl_c*`. Les accès au contexte thread ainsi que les crochets post-réveil sont disponibles de manière unifiée depuis la racine du crate : `current_driver`, `current_net_core`, `current_resolver` (et leurs formes `try_`) ainsi que `register_wake_hook` / `unregister_wake_hook`.

## Verrouillage par feature

| Feature    | Activation induite              | Nouvelles capacités                                  |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Par défaut       | `macro`, `epoll`, `uring`       | `Runtime`, alias de plateforme, points d'entrée macro et boucle d'événements par défaut            |
| `macro`    | aucun                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | aucun                           | primitives de synchronisation mono-cœur de `hio::sync` |
| `mesh`     | aucun                           | ordonnancement inter-cœurs de `hio::mesh`            |
| `chan`     | `hio_chan/rt`                   | canaux bloquants et asynchrones de `hio::chan`       |
| `net`      | backend `net`                   | socle socket de `hio::net`                            |
| `tcp`      | `net`                           | flux et écoute TCP de `hio::tcp`                      |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` : écoute groupée haute densité de connexions TCP inactives (sans surcharge sur le chemin normal) |
| `udp`      | `net`                           | datagrammes et envoi/réception par lots de `hio::udp` |
| `uds`      | `net`                           | sockets de domaine Unix de `hio::uds`                 |
| `dns`      | `net`, `udp`, `sync`           | résolveur de `hio::dns`                               |
| `fs`       | backend `fs`                    | fichiers asynchrones de `hio::fs`                     |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` : flux TLS en espace utilisateur                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | Contrat de cache et de chargement dynamique de certificats sur un seul cœur pour `hio::cert` |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Déchargement optionnel du TLS vers le noyau après la négociation                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | client HTTP de `hio::req`                             |
| `req-json` | `req`                           | Corps de requête JSON                                |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` : serveur HTTP                              |
| `srv-mw`   | `srv`                          | `hio::srv` : middleware HTTP universel                          |
| `srv-tls`  | `srv`, `tls`                   | Poignée de main TLS côté serveur                                      |
| `srv-h2`   | `srv`                           | Serveur HTTP/2                                        |
| `srv-h3`   | `srv-tls`, `udp`                | Serveur HTTP/3                                        |
| `srv-cert` | `srv-tls`, `cert`              | Serveur TLS résolvant dynamiquement les certificats selon le SNI |
| `signal`   | `hio_signal`, backend `signal`     | Flux de signaux de `hio::signal`                                 |
| `shm`      | `hio_queue`                     | Mémoire partagée `hio::shm`                                  |
| `watch`    | backend `watch`                 | surveillance de répertoires et de points de montage de `hio::watch` |
| `proc`     | backend `proc`                  | processus fils de `hio::proc`                         |
| `tty`      | backend `tty`                   | informations de terminal de `hio::tty`                |
| `ext`      | `hio_fs`                       | Fonctions utilitaires d'extension du système de fichiers `hio_fs::ext`                    |
| `bare`     | `hio_bare`                      | backend bare-metal                                     |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Inclut `srv-h2`/`srv-h3`/`srv-cert`, exclut `mock` et `bare` |

Sur `target_os = "none"`, les tranches `bare`, `net`, `fs`, `watch`, `proc`, `tty` et `shm` sont compilables ; le `Runtime` spécifique à l'hôte, ainsi que les composants de couche hôte tels que `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock`, sont indisponibles et ne peuvent pas être compilés une fois activés (`unresolved import` ou `std` manquant).
