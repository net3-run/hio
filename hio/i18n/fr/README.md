# hio

Facade de runtime asynchrone par thread par cœur. L'application ne dépend que de ce seul crate ; le backend plateforme est sélectionné statiquement à la compilation : io_uring ou epoll sur Linux, kqueue sur macOS, IOCP sur Windows, et la boucle de complétion fournie par la carte en environnement nu.

Chaque couche est activée à la demande : réseau (TCP/UDP/UDS), fichiers, DNS, TLS, client HTTP, signaux, minuteries, planification inter-cœurs et canaux. Aucun vol de travail global, aucun état partagé entre cœurs ; chaque cœur possède son propre pilote, son pool de tampons et sa file de tâches, et la coordination inter-cœurs se fait uniquement par messages et réveils.

## Caractéristiques clés

- Dépendance unique : l'application n'écrit que `use hio::...` ; les backends et paquets de domaine sont assemblés statiquement par les features, et le choix de plateforme n'est pas délégué à chaque appel.
- Exclusivité par cœur : un `Runtime` pilote un cœur, les tâches n'exigent pas `Send` ; pilote, pool de tampons et files ne traversent aucun thread.
- Aliases plateforme statiques : `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` sont liés au système cible à la compilation ; le code applicatif est monomorphisé en conséquence.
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

### Paliers matériel

`ProfilePreset` comporte `Balanced`, `Latency`, `Throughput` et `LowMemory`. `Runtime::profile` renvoie la profondeur de boucle réellement acceptée par le pilote, `poll_mode`, `napi`, `page_byte`, etc. ; les demandes refusées par le noyau apparaissent sous forme de valeurs de repli, sans que la valeur demandée soit érigée en fait.

### Réexportation des modules

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` et `hio::tty` exposent les types du crate correspondant selon la feature. `hio::time` fournit `sleep`, `timeout` et `interval` ; `hio::topo` fournit la détection de topologie, la liste des cœurs disponibles et le binding de cœurs.

## Verrouillage par feature

| Feature    | Activation induite              | Nouvelles capacités                                  |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Par défaut | `macro`                         | `Runtime`, aliases plateforme et entrées macro       |
| `macro`    | aucun                           | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | aucun                           | primitives de synchronisation mono-cœur de `hio::sync` |
| `mesh`     | aucun                           | ordonnancement inter-cœurs de `hio::mesh`            |
| `chan`     | `hio_chan/rt`                   | canaux bloquants et asynchrones de `hio::chan`       |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                               |
| `net`      | backend `net`                   | socle socket de `hio::net`                            |
| `tcp`      | `net`                           | flux et écoute TCP de `hio::tcp`                      |
| `udp`      | `net`                           | datagrammes et envoi/réception par lots de `hio::udp` |
| `uds`      | `net`                           | sockets de domaine Unix de `hio::uds`                 |
| `dns`      | `net`, `udp`, `sync`           | résolveur de `hio::dns`                               |
| `fs`       | backend `fs`                    | fichiers asynchrones de `hio::fs`                     |
| `tls`      | `hio_tls/ktls`                  | flux TLS de `hio::tls`                                |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | client HTTP de `hio::req`                             |
| `req-json` | `req`                           | Corps de requête JSON                                |
| `signal`   | `hio_signal`                    | flux de signaux de `hio::signal`                      |
| `shm`      | `chan`                          | mémoire partagée de `hio::shm`                        |
| `watch`    | backend `watch`                 | surveillance de répertoires et de points de montage de `hio::watch` |
| `proc`     | backend `proc`                  | processus fils de `hio::proc`                         |
| `tty`      | backend `tty`                   | informations de terminal de `hio::tty`                |
| `ext`      | Extensions `fs`, `net`         | Options étendues pour fichiers et sockets            |
| `pass`     | `uds`                           | Passage de descripteurs de domaine Unix              |
| `bare`     | `hio_bare`                      | backend bare-metal                                     |
| `full`     | Toutes                         | Assemblage complet                                   |

Sous `target_os = "none"`, seules les tranches `bare`, `net`, `fs` et `watch` sont autorisées : `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` et `mock`, spécifiques à l'hôte, ne sont pas disponibles en environnement nu ; leur activation déclenche un `compile_error!` avec un diagnostic explicite.
