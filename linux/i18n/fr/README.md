[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Backend Linux du runtime hio, implémenté directement sur les interfaces noyau brutes d'`io_uring`, fournissant à la boucle d'exécution mono-cœur la détection topologique, le réveil hybride, les slots de fichiers fixés, le TCP, le TLS noyau, le lot UDP et l'agrégation de segmentation, les sockets de domaine UNIX et les primitives asynchrones de fichiers.

Les requêtes noyau de type complétion conservent les buffers et les états de descripteurs jusqu'à leur retour, tandis que les threads système classiques n'appartiennent à aucun anneau. `hio_linux` fixe l'instance d'anneau, les slots en vol et le pool de buffers sur un unique cœur de travail, ne partageant inter-threads que le handle de réveil `LinuxWake` ; le réveil privilégie le drapeau atomique partagé, et un cœur de travail du même processus peut injecter directement les événements de complétion via l'anneau de messages.

## Caractéristiques principales

- Interfaces noyau sans encapsulation : les éléments de file de soumission, de file de complétion et l'en-tête partagé de l'anneau sont mappés octet par octet selon l'ABI du noyau, validés par des assertions de taille et de décalage en temps de compilation, sans passer par de bibliothèque d'encapsulation tierce.
- Négociation progressive des fonctionnalités : l'initialisation de l'anneau rétrograde les drapeaux `EINVAL` selon le niveau de support de la version du noyau ; la sonde des opcodes et l'enregistrement des descripteurs d'anneau sont activés en mode best-effort et repliés sur le chemin générique en cas d'absence.
- Réveil inter-cœurs hybride : `LinuxWake` détient le drapeau d'éveil, un `eventfd` et le descripteur de l'anneau cible ; lorsque le cœur cible n'est pas en veille, aucun appel système n'est déclenché ; entre cœurs de travail, l'envoi par `IORING_OP_MSG_RING` en zéro-handle est privilégié, les threads classiques repliant sur `eventfd`.
- Annulation asynchrone et récupération des orphelins : lorsque `OpFuture` est abandonné dans son état en vol, la propriété du buffer est transférée au contexte du slot et une annulation asynchrone est mise en file ; le buffer, le bloc emprunté au buffer-ring ou le descripteur de réception en cours est libéré après le retour en différé du noyau.
- Attente de soumission unique : le réveil par polling et la soumission tamponnée entrent dans le noyau via un même `submit_and_wait(1, ...)` ; le tour d'attente ne supporte plus de surcoût d'appel système pour la soumission.
- Réutilisation des tampons temporaires : l'ouverture en court chemin et les opérations de dispersion-réunion de petite taille partagent le `ScratchPool` interne au pilote ; le tampon de chemin et la table `iovec` sont réutilisés tour après tour, le recyclage étant throtteulé selon la limite de rétention en cas d'inactivité.
- Recherche de slot unique : un événement de complétement utilise un seul `get_checked_mut` pour valider la génération et acquérir le slot simultanément ; les compléments libérés ou expirés sont directement jetés, sans recherche répétée dans la table.
- Destruction synchrone : `LinuxFile` et `LinuxSock` partagent un `Rc<OwnedFd>` unique ; chaque opération en cours détient un clone ; `Drop` libère en toute sécurité (insensible à l'annulation) via `file_drop` / `sock_drop` par défaut sur le thread appelant, sans mettre de tâche en file d'attente.
- Récupération conditionnelle en cas d'inactivité : `has_dirty_reclaim` n'est positionné à vrai que lorsqu'une page récupérable apparaît dans la slab, qu'un hook de récupération est enregistré, ou que le tampon tamponné dépasse la limite de rétention ; la boucle de veille peut donc bloquer indéfiniment sans tourner à vide.
- Tranches de fonctionnalités orthogonales : `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` sont chacune activées par un gate de compilation indépendant ; les cibles non Linux restent compilables et n'exportent que `LinuxError`.

## Gates de fonctionnalités

| Fonctionnalité                   | Fonctionnalités associées | Capacités ajoutées                                                                                                                                |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Fonctionnalité par défaut (vide) | Aucune                    | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                              |
| `net`                            | Aucune                    | Table de slots de fichiers fixés (sparse), `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                          |
| `tcp`                            | `net`                     | Implémentation de `TcpDriver`, réception gérée par buffer-ring (avec re-supplément en cas de `ENOBUFS`) et repli en écriture zéro-copie `SEND_ZC` |
| `ktls`                           | Aucune (nécessite `tcp`)  | Installation de clés `SOL_TLS` / `TCP_ULP` et `AsKtlsFd`                                                                                          |
| `udp`                            | `net`                     | Implémentation de `UdpDriver`, envoi/réception par lots de 64 paquets, agrégation de segmentation GSO/GRO et chemin rapide non bloquant en rafale |
| `uds`                            | `net`                     | Implémentation de `UdsDriver`, connexion et envoi/réception asynchrones sur sockets `AF_UNIX` (chemin et abstrait)                                |
| `fs`                             | Aucune                    | `LinuxFile`, `FsDriver` avec lecture/écriture positionnée, `O_DIRECT`, `fsync`/`fdatasync`, préallocation et gestion de répertoires               |

Lorsque `fs` et `tcp` sont simultanément activés, `LinuxDriver` implémente en plus `SendFileDriver`, effectuant le transfert zéro-copie fichier-vers-socket via `splice` au travers d'un pool de pipes.

## Organisation des fichiers

- `src/lib.rs` : organisation des modules, gates de fonctionnalités et exports publics à la racine du crate.
- `src/error.rs` : `LinuxError` et conversion vers `io::Error`.
- `src/topo.rs` : analyse topologique par `LinuxTopo` (conforme aux quotas cgroup/cpuset) et `LinuxClock`.
- `src/uring/abi.rs` : structures noyau `io_uring`, constantes, `op_code` et encapsulation des appels système.
- `src/uring/ring.rs` : cartographie mémoire de l'anneau, avancement des curseurs de soumission et de complétion.
- `src/uring/mod.rs` : implémentation de la boucle d'événements de `LinuxPlatform` et `LinuxDriver`.
- `src/wake.rs` : implémentation du réveil par drapeau atomique, `eventfd` et anneau de messages via `LinuxWake`.
- `src/cancel.rs` : machine à états d'annulation et de récupération pour `UringOp` et `OpFuture`, primitives de délai.
- `src/net.rs` : slots de fichiers fixés (sparse), `LinuxSock`, `UnboundSock`, `LinuxBufPool` et `NetDriver`.
- `src/bufring.rs` : buffer-ring `PbufRing` enregistré au noyau et récupération des slots.
- `src/tcp.rs` : `TcpDriver`, envoi/réception vectoriels et connexion `MSG_FASTOPEN`.
- `src/tcp_zc.rs` : réception gérée, auto-réparation du buffer-ring en cas de `ENOBUFS` et envoi zéro-copie `SEND_ZC`.
- `src/ktls.rs` : structures de clés `SOL_TLS` et `install_ktls_key`.
- `src/udp.rs` : `UdpDriver`, encodage/décodage des messages de contrôle GSO/GRO et repli automatique sur noyaux non compatibles.
- `src/uds.rs` : `UdsDriver` et récupération des descripteurs de réception des connexions orphelines.
- `src/fs.rs` : `LinuxFile` et `FsDriver` avec l'ensemble des primitives asynchrones de fichiers, de répertoires et de synchronisation.
- `src/splice.rs` : gestion par pool de pipes et `SendFileDriver`.
- `examples/wake_cancel.rs` : démonstration du réveil inter-threads, de l'opération nulle asynchrone et de la restitution de buffer en cas de délai.

## Utilisation et interfaces

L'exemple complet et exécutable ci-dessous correspond à `examples/wake_cancel.rs` :

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Pilote de base et réveil inter-cœurs

- `LinuxPlatform` implémente `Platform` ; `new_driver` crée un `Rc<LinuxDriver>` lié au thread courant ainsi qu'un `LinuxWake` transmissible inter-threads.
- `LinuxDriver` implémente `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) et fournit `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` ainsi que des méthodes d'observation d'état (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` implémente `RemoteWake` ; `wake` est destiné aux threads classiques, tandis que `wake_from_core` privilégie l'injection directe par l'anneau de messages lorsque le thread appelant détient le pilote.
- `op_code` expose les constantes d'opcodes `io_uring` utilisées par les sondes internes.

### Détection topologique et horloge

- `LinuxTopo` implémente `Topology` ; il lit les CPU système, les nœuds NUMA, les groupes hyperthreaded et les restrictions cpuset/cgroup, et fournit le rattachement par affinité de cœur.
- `LinuxClock` implémente `Clock` ; `mono_now_ns` renvoie un horodatage monotone en nanosecondes.
- `platform::IS_NATIVE` indique si la compilation courante cible la plateforme Linux.

### Sockets génériques et table de fichiers fixés

Nécessite l'activation de la fonctionnalité `net`.

- `UnboundSock` encapsule un descripteur de socket bas niveau non rattaché à un anneau `io_uring` donné (implémente `AsRawFd` et `AsFd` ; `domain` / `sock_type` donnent respectivement la famille de protocole et le type) ; il peut être migré vers un cœur cible via `sock_adopt`.
- `LinuxSock` porte un index optionnel de slot de fichier fixé (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`) ; à la destruction de la propriété, le slot est automatiquement désenregistré et le descripteur fermé.
- `LinuxBufPool` et `LinuxManagedBuf` fournissent des buffers de réception gérés par arène de pages ; la prise en charge de l'enregistrement du buffer-ring au noyau est fournie (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implémente `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, le `sock_drop` par défaut) et fournit l'observation de la table de fichiers fixe et l'interface de polling (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### Transport TCP et chiffrement noyau

- Une fois `tcp` activée, `LinuxDriver` implémente `TcpDriver`, couvrant `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (connexion TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` et `tcp_shutdown`.
- Lorsque `tcp` et `ktls` sont activés conjointement, `install_ktls_key`, les constantes `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` et les structures de la famille `TlsCryptoInfo` sont exportés ; `LinuxSock` met à disposition `AsKtlsFd` pour injecter les clés d'envoi/réception au noyau.

### UDP en lot et agrégation de segmentation

Nécessite l'activation de la fonctionnalité `udp`.

- `LinuxDriver` implémente `UdpDriver`, incluant la configuration synchrone (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), l'envoi/réception asynchrones par paquet unitaire et par lot (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ainsi que les chemins rapides non bloquants (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- La taille maximale par lot est de 64 datagrammes ; la charge maximale par paquet GSO converge vers 65 507 octets (IPv4) / 65 487 octets (IPv6 natif) selon la famille de protocole (`gso_max_seg` renvoie 1 si la sonde échoue ou en mode dégradé) ; si le noyau ne prend pas en charge `UDP_SEGMENT` ou renvoie une erreur de dépassement, le paquet est automatiquement scindé ou l'envoi bascule sur le chemin `sendmmsg`.

### Sockets de domaine UNIX

Nécessite l'activation de la fonctionnalité `uds`.

- `LinuxDriver` implémente `UdsDriver`, offrant `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` et `uds_shutdown`, avec prise en charge des sockets par chemin et par espace de noms abstrait.

### Opérations de fichiers et envoi zéro-copie

- Avec le feature `fs` activé, `LinuxFile` est exporté (`raw_fd` et `AsRawFd`) ; `LinuxDriver` implémente `FsDriver` et offre la détection de `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` et `SyncMode::Barrier` passent par `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, le `file_drop` par défaut, ainsi que `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Lorsque `fs` et `tcp` sont activés conjointement, `LinuxDriver` implémente `SendFileDriver::send_file_raw`, met en cache au sein du cœur une paire de pipes et transfère asynchronement des plages de fichier vers un socket de flux via `splice`.

### Compilation croisée non Linux

Sur les cibles non Linux, les types de pilote, de réseau et de fichier ne sont pas exportés ; seuls `LinuxError` et `From<LinuxError> for io::Error` sont conservés, garantissant que l'espace de travail supérieur peut effectuer la compilation et la vérification multiplateformes sous macOS, Windows, etc.
