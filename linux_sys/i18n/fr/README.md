# hio_linux_sys

Couche de primitives système exclusives à Linux pour le runtime hio, partagée entre le backend de complétion `io_uring` et le backend de disponibilité `epoll` : détection topologique, horloge monotone, TLS noyau, balayage de répertoires par lots, dérivation de processus, mémoire partagée anonyme, moteur de signaux, ainsi que surveillance de fichiers et de processus basée sur `inotify` et `pidfd`.

Les deux backends Linux ont des mécanismes de complétion différents, mais les appels système sous-jacents sont quasi identiques. Ces primitives sont regroupées en un seul endroit ; les backends ne conservent que la boucle d'événements et le binding du contrat, les différences de noyau étant exprimées via `cfg` et les portes fonctionnelles.

## Caractéristiques principales

- Lecture topologique en un seul passe : `probe_cpu_li` ne lit que le masque d'affinité signalé par le noyau et les attributs sysfs, les restrictions de cpuset de conteneur et de `taskset` s'appliquent naturellement ; les cœurs gros/petits, les nœuds NUMA et les groupes SMT de cœurs homologues sont analysés d'un bloc, `LinuxTopo` et `LinuxClock` implémentent directement `Topology` et `Clock`.
- Séparation de l'ancrage cœur et de l'horloge : `pin_current` configure le masque d'affinité et la politique mémoire, `confine_current` restreint le thread à un ensemble de CPU tout en préservant la flexibilité de planification, `pin_verify` vérifie que le thread courant n'est lié qu'aux CPU cibles, `mono_now_ns` lit `CLOCK_MONOTONIC` en nanosecondes.
- Le TLS noyau reflète l'ABI du noyau à l'identique : `TlsCryptoInfo` et les trois structures de clés de enregistrement sont disposées octet par octet selon `linux/tls.h`, la taille, l'alignement et les décalages sont vérifiés par des assertions en phase de compilation, les octets des clés sont mis à zéro par une écriture volatile lors de la destruction. `probe_kernel_tls` met en cache le résultat d'une sonde au niveau du processus ; une fois l'installation de la clé réussie, il tente d'activer `TLS_TX_ZEROCOPY_RO` (5.19+) et `TLS_RX_EXPECT_NO_PAD` (6.0+), un refus d'un noyau plus ancien n'affecte pas l'installation.
- Moteur de signaux au niveau processus : le gestionnaire `sigaction` n'incrémente qu'un compteur de génération sans verrou et écrit dans le descripteur de réveil enregistré ; `LinuxSignalState` verrouille la livraison par génération dans les bits en attente, l'installation `0 -> 1` et la restauration `1 -> 0` partagent un même traitement de processus.
- Balayage de répertoire en un seul passe : `read_dir_bulk` itère sur `getdents64` via un descripteur de répertoire, chaque entrée est complétée en métadonnées via `statx` sur le même descripteur, avec repli sur `fstatat` pour les anciens noyaux ; `volume_info` détermine l'espace et le pliage casse-insensible via `statfs` et `FS_IOC_GETFLAGS`.
- Dérivation de processus sans condition de course : la résolution de chemin, la fusion d'environnement, l'encodage des arguments, la validation des descripteurs hérités et le branchement des flux standards sont effectués avant le `fork` ; le processus enfant n'invoque que des appels système sûrs en contexte de signal asynchrone, un échec d'`execve` est remonté via un tube d'erreur close-on-exec et le processus enfant est récupéré.
- Mémoire partagée anonyme scellée : `shm_create` alloue via `memfd_create` et scelle avec `F_SEAL_SHRINK`, évitant les conflits de nommage dans `/dev/shm` et les résidus de crash ; `shm_from_raw` vérifie la validité du descripteur avant de prendre la main sur la propriété.
- Surveillance par descripteur unique : `LinuxDirWatch` ne retient qu'un descripteur `inotify` non bloquant et un identifiant de watch noyau, les noms d'événements sont interprétés en octets bruts ; `open_pidfd` et `reap_pidfd` attendent la fin du processus enfant via `pidfd`, avec repli sur `waitpid` pour les anciens noyaux.

## Portes fonctionnelles

| Nom de fonctionnalité  | Activation liée         | Capacité ajoutée                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Fonctionnalité vide par défaut | Aucune              | `LinuxSysError`, module `topo` (topologie, ancrage cœur, horloge monotone)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Aucune             | Fonctionnalité vide ; les constantes `SOL_TLS`, `TCP_ULP`, `TLS_*`, les structures de clés de enregistrement et `install_ktls_key` sont toujours compilées sous Linux |
| `proc`    | Aucune             | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Aucune             | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` et `POSIX_SUPPORTED` réexporté                                |
| `watch`   | Aucune             | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Pour les cibles non Linux, seul le module d'erreur et `LinuxSysError` sont compilés, tous les autres modules sont exclus par `cfg`, la crate se construit toujours normalement, facilitant la vérification par tranches sur l'ensemble de l'espace de travail.

## Organisation des fichiers

- `src/lib.rs` : organisation des modules et portes fonctionnelles.
- `src/error.rs` : `LinuxSysError` et conversion vers `IoError`.
- `src/topo.rs` : masque d'affinité, analyse des cœurs gros/petits et NUMA via sysfs, ancrage cœur, `parse_cpu_list`, CPU courant, `LinuxTopo`, `LinuxClock` et `mono_now_ns`.
- `src/eventfd.rs` : création et vidage du compteur de réveil partagé par les deux backends Linux.
- `src/volume.rs` : géométrie de blocs du volume et détection de pliage casse-insensible, partagée entre le balayage de répertoires par lots et les instantanés de montage.
- `src/ktls.rs` : constantes TLS noyau, structures de clés de enregistrement, `probe_kernel_tls` et `install_ktls_key` (toujours compilées sous Linux, la fonctionnalité `ktls` reste vide pour maintenir l'orthogonalité du graphe de dépendances).
- `src/signal.rs` : gestionnaire `sigaction`, emplacements de descripteurs de réveil, registre au niveau processus et poignées de signaux (fonctionnalité `signal`).
- `src/fs_bulk.rs` : balayage par lots via `getdents64` et métadonnées `statx` (fonctionnalité `fs`).
- `src/proc.rs` : dérivation `fork`/`execve` sans condition de course, liste blanche de descripteurs et livraison de signaux (fonctionnalité `proc`).
- `src/shm.rs` : allocation, importation et mapping de mémoire partagée scellée via `memfd` (fonctionnalité `shm`).
- `src/watch.rs` : surveillance de répertoires avec `inotify`, attente de fin de processus avec `pidfd` et masque de scrutation des descripteurs bruts (fonctionnalité `watch`) ; `drive_dir_watch`, `wait_proc_exit` et `wait_raw_fd` regroupent les seules différences restantes de flux d’attente entre les deux backends Linux.
- `src/mount.rs` : instantané de `/proc/self/mountinfo`, différentiel trié et surveillance des montages (fonctionnalité `watch`).

## Utilisation et interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // N'extrait que les cœurs logiques autorisés par le masque d'affinité du noyau ; les restrictions de cpuset de conteneur et de taskset s'appliquent naturellement.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Ancrage du thread courant, avec vérification en lecture retour.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Horloge monotone en nanosecondes, origine arbitraire, ne peut être comparée qu'aux lectures de la même horloge.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologie et horloge

`probe_cpu_li` renvoie les cœurs logiques autorisés ; `LinuxTopo` et `LinuxClock` implémentent respectivement `Topology` et `Clock`. `pin_current` ancre le thread, `confine_current` le restreint à un ensemble de cœurs en préservant la flexibilité de planification, `pin_verify` effectue la vérification en lecture retour.

### TLS noyau

`TlsCryptoInfo` et les clés de enregistrement émission/réception suivent la disposition de `linux/tls.h`, `probe_kernel_tls` met en cache le résultat d'une sonde unique, `install_ktls_key` installe la clé sur la socket.

### Surveillance de répertoires et de processus

`LinuxDirWatch::open` crée la surveillance `inotify`, `drain_event_li` interprète les événements en octets bruts ; `open_pidfd` et `reap_pidfd` attendent la fin du processus enfant, avec repli sur `waitpid` pour les anciens noyaux.

### Mémoire partagée

`shm_create` alloue via `memfd_create` et scelle avec `F_SEAL_SHRINK`, `shm_from_raw` valide le descripteur avant de prendre la main sur la propriété.
