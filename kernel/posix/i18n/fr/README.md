# hio_posix

Socle POSIX commun du runtime hio, regroupant les capacités Unix génériques partagées par les backends Linux et macOS : retentation des appels système, adresses et options de socket, sockets de domaine Unix, appels système de fichiers et mappage des signaux. La détection topologique propre à Linux, le moteur de signaux, le balayage par lots de répertoires, le spawn de processus et la surveillance de fichiers sont assurés par [hio_linux_sys](https://docs.rs/hio_linux_sys) ; la partie portable du mappage mémoire partagée et de l'encodage de l'environnement des sous-processus reste ici ; le pool de fichiers bloquants et le contrat de fichiers générique sont assurés par [hio_fsblock](https://docs.rs/hio_fsblock).

Les boucles de prêt des deux backends diffèrent, mais les appels système sous-jacents sont quasi identiques. En regroupant ce code en un seul point, chaque backend ne conserve que son propre mécanisme de complétion ; les écarts d'adaptation au noyau sont rendus de façon centralisée par des branches `cfg`.

## Fonctionnalités clés

- Encodage d'adresses de socket en une seule passe : `SockAddrBuf` gère à la fois les adresses à taille fixe de Linux et le préfixe `sin_len` de Darwin ; bind, connect, accept et les requêtes de nom partagent le même tampon.
- Suppression des trois dupliqués de socket de domaine Unix : `SockAddrUn`, `bind_fd` et `reclaim_stale` traitent de manière unifiée les chemins de fichier, l'espace de noms abstrait Linux et la détection des sockets orphelins.
- Mappage unifié des signaux : la conversion entre numéros POSIX et `SignalKind` n'est maintenue qu'en un seul point. Le gestionnaire `sigaction` de Linux, les emplacements de descripteur d'éveil et le registre de niveau processus sont portés par hio_linux_sys ; le `kqueue` de macOS conserve ses propres mécanismes d'installation et de propagation.
- Mémoire partagée portable : `PosixShm` unifie le mappage `MAP_SHARED`, la vérification de la longueur de l'objet sous-jacent, la récupération et la libération des descripteurs ; la manière de créer reste à la charge de chaque backend.
- Socle des sous-processus : `encode_env_pair` / `build_envp` finalisent l'encodage de l'environnement avant un `fork` ou un `posix_spawn` ; `proc_kill` envoie de manière unifiée les signaux standard.
- Registre de hooks faibles : `AuxList` exploite `WeakHookList` de [hio_slab](https://docs.rs/hio_slab) pour stocker les hooks de vidange ; à chaque cycle, les hooks vivants sont promus en `Rc` et remis à l'appelant ; les callbacks s'exécutent une fois l'emprunt terminé, en pouvant réentrera dans la boucle ; les hooks morts sont élagués lors de la même vidange.

## Gating des fonctionnalités

| Nom de la fonctionnalité | Activation conjointe | Capacité ajoutée                                                        |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Fonctionnalité par défaut (vide) | Aucune | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | Aucune | `SockAddrBuf`, `sock_name`, options de socket entières, configuration non bloquante, auxiliaire de listen et `sock_fionread` explicite |
| `tcp`        | `net`    | `iov_dst` et `class_for_hint`                                              |
| `udp`        | `net`    | Option de réception de classe de trafic de datagramme                     |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | Aucune | Auxiliaires POSIX d'ouverture / synchronisation / préallocation / conseil / verrou par intervalle / liaison |
| `signal`     | Aucune | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | Aucune | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | Aucune | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Les cibles non Unix ne compilent aucun module ; le crate reste buildable normalement, ce qui facilite le contrôle par tranches de l'ensemble de l'espace de travail.

## Structure des fichiers

- `src/lib.rs` : organisation des modules et gating des fonctionnalités.
- `src/err.rs` : capture d'erreurs, nouvelle tentative en cas d'interruption par signal et construction de paramètres invalides.
- `src/aux.rs` : registre de hooks de complétion auxiliaire `AuxList` (basé sur `hio_slab::WeakHookList`) et réclamation de la liste d'activation.
- `src/guard.rs` : auxiliaires de descripteur brut `check_raw_fd` et `set_cloexec`.
- `src/net.rs` : adresses de socket, requêtes de nom, options entières et classification des tailles d'entrée/sortie.
- `src/uds.rs` : adresses de socket de domaine Unix, ouverture, liaison et réclamation des fichiers résiduels.
- `src/fs.rs` : auxiliaires d'appels système POSIX pour fichiers et répertoires.
- `src/signal.rs` : mappage entre numéros de signaux POSIX et types de signaux, partagé par les backends et hio_linux_sys.
- `src/shm.rs` : mappage `MAP_SHARED` et récupération des descripteurs de mémoire partagée.
- `src/proc.rs` : encodage de l'environnement des sous-processus et transmission de signaux.

## Utilisation et interfaces

Les exemples suivants nécessitent l'activation de la fonctionnalité `net` :

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Encodage d'adresses IPv4 et IPv6 en une seule passe ; bind, connect et accept partagent le même tampon.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Un appel système interrompu par un signal est retenté ; toute autre erreur est renvoyée telle quelle.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Rejet des descripteurs déjà fermés pour éviter de passer -1 au noyau.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adresses de socket

`SockAddrBuf` accueille à la fois les adresses à longueur fixe de Linux et le préfixe `sin_len` de Darwin ; `from_addr`, `as_ptr`, `addr_len` et `to_addr` couvrent bind, connect, accept et les requêtes de nom.

### Nouvelle tentative des appels système

`retry_eintr` relance le closure lorsqu'une `EINTR` est renvoyée ; `retry_eintr_size` traite les appels système retournant un `isize` ; toute autre erreur est immédiatement renvoyée sous forme d'`IoError` ; `interrupted` et `would_block` permettent de distinguer une nouvelle tentative d'un état de prêt.

### Auxiliaires de descripteurs

`check_raw_fd` rejette les descripteurs déjà fermés avant de les passer au noyau ; `set_cloexec` marque le descripteur en tant que close-on-exec.

### Registre de hooks faibles

`AuxList` enregistre les hooks de drainage via `Weak<dyn AuxDrain>` ; `register` ajoute, `reclaim_idle` élimine les entrées mortes selon la capacité, et `has_idle_capacity` permet à la boucle d'événements de déterminer si un drainage est nécessaire.
