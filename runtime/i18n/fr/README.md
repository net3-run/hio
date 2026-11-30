# hio

Facade de runtime asynchrone par thread par cœur. L'application ne dépend que de ce seul crate ; le backend plateforme est sélectionné statiquement à la compilation : io_uring ou epoll sur Linux, kqueue sur macOS, IOCP sur Windows, et la boucle de complétion fournie par la carte en environnement nu.

Chaque couche est activée à la demande : réseau (TCP/UDP/UDS), fichiers, DNS, TLS, client HTTP, signaux, minuteries, planification inter-cœurs et canaux. Aucun vol de travail global, aucun état partagé entre cœurs ; chaque cœur possède son propre pilote, son pool de tampons et sa file de tâches, et la coordination inter-cœurs se fait uniquement par messages et réveils.

## Caractéristiques clés

- Dépendance unique : l'application n'écrit que `use hio::...` ; les backends et les paquets de domaine sont assemblés statiquement par feature, le choix de plateforme ne pèse pas sur chaque appel.
- Exclusivité par cœur : un `Runtime` pilote un cœur, les tâches n'exigent pas `Send` ; pilote, pool de tampons et files ne traversent aucun thread.
- Aliases plateforme statiques : `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` sont liés au système cible à la compilation ; le code applicatif est monomorphisé en conséquence.
- Paliers matériel : `RuntimeBuilder` déduit la profondeur de boucle, le mode d'attente et le plafond du pool bloquant selon les préréglages et la détection matérielle ; `Runtime::profile` rapporte les valeurs réellement en vigueur.
- Entrées bimodales : `Runtime::block_on` pilote manuellement ; `#[hio::main]` et `#[hio::test]` assemblent à la compilation une entrée mono-cœur ou symétrique multi-cœurs.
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
- `spawn` / `spawn_in` : insère une tâche `!Send` dans le groupe de planification du cœur local et renvoie un `JoinHandle` attendable.
- `spawn_blocking` : confie une closure bloquante au pool de threads de travail à démarrage paresseux du cœur local.
- `set_group_share` / `group_share` : ajuster la part équitable du groupe de planification.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state` : lire le pilote, les capacités, le palier et le handle de réveil du cœur local.
- `current_driver` / `try_current_driver` : récupérer le pilote du cœur courant depuis l'intérieur du runtime.

### Multi-cœurs et entrées macro

`run_each` crée un `Runtime` attaché à chaque cœur, exécute symétriquement la même closure et collecte les résultats dans l'ordre des cœurs.

```rust
use hio_trait::Placement;

// 4 cœurs renvoient chacun leur propre indice.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` et `#[hio::test]` sont réexportés par [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) sous la feature `macro`. Par défaut `mode = "master"` ; avec `mode = "each"`, chaque cœur exécute une instance et la valeur du cœur 0 est retournée.

```rust
use std::io;

// Assemblage à la compilation d'une entrée mono-cœur.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Paliers matériel

`ProfilePreset` comporte `Balanced`, `Latency`, `Throughput` et `LowMemory`. `Runtime::profile` renvoie la profondeur de boucle réellement acceptée par le pilote, `poll_mode`, `napi`, `page_byte`, etc. ; les demandes refusées par le noyau apparaissent sous forme de valeurs de repli, sans que la valeur demandée soit érigée en fait.

### Réexportation des modules

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` et `hio::tty` exposent, selon la feature, les types du crate correspondant. `hio::time` fournit `sleep`, `timeout` et `interval` ; `hio::topo` fournit la détection topologique, la liste des cœurs disponibles et l'attachement à un cœur.

## Verrouillage par feature

| Feature    | Activation induite              | Nouvelles capacités                                  |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Par défaut | `macro`                         | `Runtime`, aliases plateforme et entrées macro       |
| `macro`    | Aucune                          | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Aucune                          | Primitives synchrones mono-cœur de `hio::sync`        |
| `mesh`     | Aucune                          | Planification inter-cœurs de `hio::mesh`             |
| `chan`     | `hio_chan/rt`                   | Canaux bloquants et asynchrones de `hio::chan`       |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Backend `net`                   | Socle socket de `hio::net`                           |
| `tcp`      | `net`                           | Flux TCP et écouteurs de `hio::tcp`                  |
| `udp`      | `net`                           | Datagrammes et envoi/réception en lot de `hio::udp`  |
| `uds`      | `net`                           | Sockets de domaine Unix de `hio::uds`                |
| `dns`      | `net`, `udp`, `sync`            | Résolveur de `hio::dns`                              |
| `fs`       | Backend `fs`                    | Fichiers asynchrones de `hio::fs`                    |
| `tls`      | `hio_tls/ktls`                  | Flux TLS de `hio::tls`                               |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | Client HTTP de `hio::req`                            |
| `req-json` | `req`                           | Corps de requête JSON                                |
| `signal`   | `hio_signal`                    | Flux de signaux de `hio::signal`                     |
| `shm`      | `chan`                          | Mémoire partagée de `hio::shm`                       |
| `watch`    | Backend `watch`                 | Surveillance de répertoires et de montages de `hio::watch` |
| `proc`     | Backend `proc`                  | Sous-processus de `hio::proc`                        |
| `tty`      | Backend `tty`                   | Informations terminales de `hio::tty`                |
| `ext`      | Extensions `fs`, `net`         | Options étendues pour fichiers et sockets            |
| `pass`     | `uds`                           | Passage de descripteurs de domaine Unix              |
| `bare`     | `hio_bare`                      | Backend nu                                           |
| `full`     | Toutes                         | Assemblage complet                                   |

Sous `target_os = "none"`, seules les tranches `bare`, `net`, `fs` et `watch` sont autorisées : `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` et `mock`, spécifiques à l'hôte, ne sont pas disponibles en environnement nu ; leur activation déclenche un `compile_error!` avec un diagnostic explicite.
