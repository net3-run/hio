# hio_epoll

Backend Linux basé sur la disponibilité pour le runtime hio. Il porte une boucle d'événements mono-cœur sur un unique descripteur `epoll` et fournit le réveil inter-threads, la topologie et l'horloge, la gestion de disponibilité des sockets, TCP, UDP, sockets de domaine Unix, opérations fichiers, écoute de signaux et envoi via `sendfile`.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) peut utiliser directement ce crate, ou, en mode automatique, rebasculer vers lui lorsque le noyau ne prend pas en charge `io_uring` (inférieur à 5.1 par exemple) ou que les permissions de conteneur sont restreintes. Les deux partagent le même ensemble de types publics et le contrat de pilote [hio_trait](https://docs.rs/hio_trait) ; les protocoles de niveau supérieur n'ont pas à connaître le backend réel.

`epoll` ne peut pas piloter les fichiers réguliers ; les appels impliquant le disque sont délégués à un pool de threads partagé, démarré à la demande, et les événements d'achèvement reviennent à la boucle d'événements via le réveil.

## Caractéristiques principales

- Boucle d'événements mono-descripteur : `epoll_create1` crée la boucle, `epoll_pwait2` récolte la disponibilité avec un délai en nanosecondes (sur les anciens noyaux, repli sur `epoll_wait` en arrondissant à la milliseconde supérieure), au maximum 128 événements par cycle, 32 emplacements conservés après réclamation au repos.
- Déclenchement par front : à l'adoption du socket, un unique enregistrement d'intérêt de lecture `EPOLLIN | EPOLLET | EPOLLRDHUP` est effectué ; le front de lecture ne signale que les transitions d'état réelles. `HIO_EPOLL_ET=0` permet de basculer en déclenchement par niveau à la création de la boucle. `EPOLLOUT` reste en déclenchement par niveau et n'est armé que lorsqu'un émetteur est en attente, afin d'éviter qu'un état quasi-toujours « writable » empêche la boucle de s'endormir. Pour chaque socket, le masque d'intérêt enregistré par le noyau est conservé et `EPOLL_CTL_MOD` n'est émis que lorsque le masque change ; en cas d'échec de modification, les bits de disponibilité en cache sont effacés et l'erreur est reportée au prochain appel d'attente, jamais interprétée comme disponibilité.
- Garde de cache de disponibilité côté lecture : une lecture inférieure à la capacité du tampon prouve que le socket est vidé, `RD_READY` / `RD_ASSUMED` sont immédiatement effacés et la réception suivante s'arrête à `epoll_pwait2` ; une lecture remplissant la fenêtre entière conserve les bits de cache, le noyau en front ne re-signale pas le même état de lisibilité et ces bits permettent à la réception suivante de pénétrer directement dans le noyau sans rester bloquée indéfiniment. Un résultat de zéro octet (demi-fermeture du pair) conserve également les bits de cache, et les lectures ultérieures continuent de retourner 0 directement. La documentation du module spécifie cette invariante « vidange jusqu'à `EAGAIN` ou conservation pleine fenêtre ».
- Cache de disponibilité et validation par génération : les poignées encapsulent le `Sock` du moteur partagé [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs), détiennent directement `Rc<SockReady>` ; le chemin chaud lit les bits de cache sans emprunter le pilote ni consulter de table. `SockReadyTable` vérifie la génération de `ReadyKey` pour chaque emplacement ; un événement du noyau en retard ne peut pas toucher un emplacement libéré ou réutilisé.
- Isolation de la demi-fermeture et des erreurs périmées : `EPOLLRDHUP` est enregistré comme `RD_EOF`, indiquant uniquement la fermeture du côté écriture par le pair, sans réveiller les attendus d'écriture ; à la rencontre de `WouldBlock`, les bits de cache et le `RD_ERR` périmé sont effacés, et toute erreur encore présente est signalée par le prochain `EPOLLERR`.
- Envoi sans signal : tous les chemins `send` portent `MSG_NOSIGNAL`, une réinitialisation du pair est renvoyée sous forme d'erreur, sans émettre `SIGPIPE`.
- Interrogation des sockets : lorsque `DriverCfg.net_busy_poll_us` est non nul, les sockets adoptés (y compris `sock_from_std_tcp` / `sock_from_std_udp`) reçoivent `SO_BUSY_POLL` en une seule passe, et `SO_INCOMING_CPU` est défini sur le cœur du thread appelant, afin de conserver l'interruption logicielle de réception sur ce même cœur. Si le noyau ne prend pas en charge ou refuse l'une de ces options, le chemin d'interruption par défaut est conservé et l'adoption réussit quand même.
- Réveil inter-threads : `EpollWake` est constitué d'un `eventfd` et d'un `AwakeFlag` partagé. Tant que la boucle cible est active, seul le drapeau est positionné ; l'écriture du compteur n'intervient que juste avant la mise en veille. Après la fermeture de la boucle, le réveil est une opération nulle.
- Cycle propre sans emprunt : l'état d'armement des signaux est mis en cache dans `EpollDriver` ; en l'absence d'écoute, le cycle entier ignore l'emprunt de l'état de signaux. Les quatre files de libération différée thread-locales sont d'abord testées pour le vide ; sur un cycle vide, aucune dégradation en référence faible ni emprunt de file n'est effectué.
- Réutilisation de table d'emplacements par génération : les emplacements d'écoute de répertoires / processus / descripteurs bruts et de surveillance des montages sont gérés par `GenSlab` de [hio_slab](https://docs.rs/hio_slab), localisés en O(1) par index et génération ; un événement du noyau en retard ne peut pas toucher un emplacement libéré ou réutilisé.
- Réutilisation du socle partagé : [hio_posix](https://docs.rs/hio_posix) fournit le pool de threads fichiers et les utilitaires socket, [hio_linux_sys](https://docs.rs/hio_linux_sys) fournit la topologie, l'horloge, le moteur de signaux, le balayage de répertoires par lot, la création de processus, la mémoire partagée, l'écoute de fichiers et la sonde de descripteurs bruts ; les deux backends Linux partagent la même implémentation.
- Zéro copie au niveau du noyau : lorsque `fs` et `tcp` sont activés conjointement, `SendFileDriver` est implémenté, acheminant les intervalles de fichier vers le socket orienté flux via `libc::sendfile`, 1 Mio au maximum par appel ; quand le tampon d'envoi est plein, la transmission reprend sur la disponibilité d'écriture.
- Destruction synchrone : le `Drop` de `EpollSock` désenregistre l'intérêt, restitue l'emplacement, ferme le descripteur et réveille les tâches en attente, de manière sûre vis-à-vis de l'annulation sur le thread appelant ; `EpollFile` partage le descripteur via `Rc<OwnedFd>`, chaque opération en cours détient un cloné, et le dernier détenteur le ferme. Les niveaux supérieurs abandonnent simplement les poignées via `sock_drop` / `file_drop` par défaut, sans distribution de tâches.
- Tranches de fonctionnalités orthogonales : `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` sont chacune pilotées par une option, introduisant les primitives correspondantes à la demande ; les cibles non Linux restent compilables.

## Garde de fonctionnalités

| Nom de la fonctionnalité | Activation associée | Capacités ajoutées                                                                                          |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Fonctionnalité par défaut vide | Aucune | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, état de disponibilité des sockets et `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | implémentation de `TcpDriver`, envoi/réception vectorisé, réception gérée par blocs loués selon des classes de taille adaptatives                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | implémentation de `UdpDriver`, envoi/réception par lots de 64 paquets, ECN (envoi/réception) et envoi segmenté                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | implémentation de `UdsDriver`, sockets de chemin et d'espace de noms abstrait                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, moteur partagé [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs)                              |
| `ktls`     | `hio_linux_sys/ktls` | avec `tcp` activé, `EpollSock` implémente `AsKtlsFd` : `ktls_supported` signale le résultat de la sonde, `install_ktls` installe les clés d'envoi/réception via `install_ktls_stream` |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, le gestionnaire de signal est `LinuxSignal` de hio_linux_sys                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` et `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` et `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` et `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, surveillance de répertoires, attente de sortie de processus, attente sur des descripteurs bruts et surveillance de la table de montage `EpollMountWatch`            |

Lorsque `fs` et `tcp` sont activés simultanément, `EpollDriver` implémente en outre `SendFileDriver`.

## Organisation des fichiers

- `src/lib.rs` : organisation des modules, gardes de fonctionnalités et exports publics racine du crate.
- `src/epoll/` : `EpollPlatform`, `EpollDriver`, boucle d'événements `epoll`, état partagé de disponibilité `ReactorInner`, vidage auxiliaire et file de différations `hio_slab::DeferQueue` (changements d'intérêt en écriture, libération de sockets/écouteurs).
- `src/wake.rs` : `EpollWake` composé de `eventfd` et `AwakeFlag`.
- `src/net.rs` : `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, implémentation de `ReactorHost`, transfert de `NetDriver` / `NetStdDriver` vers le moteur partagé, et garde de cache de disponibilité côté lecture (`note_stream_read`).
- `src/tcp.rs` : transfert de `TcpDriver` et envoi vectoriel `MSG_NOSIGNAL` de `StreamVecHost`.
- `src/udp.rs` : transfert de `UdpDriver` et repli paquet par paquet de `UdpBatchHost`.
- `src/uds.rs` : transfert de `UdsDriver` ; l'encodage des chemins et de l'espace de noms abstrait est assuré par le moteur partagé.
- `src/fs.rs` : poignée opaque `EpollFile`, liaison `FsBlockHost` et transfert de `FsDriver` ; les opérations génériques sont fournies par `hio_fsblock::op`.
- `src/fs_ext.rs` : `FsExtDriver`, lecture/écriture vectorielle, verrouillage d'intervalle, liens et horodatage.
- `src/fs_bulk.rs` : délègue le balayage de répertoires par lot et la consultation d'informations de volume de hio_linux_sys au pool de disque.
- `src/signal.rs` : `SignalDriver`, rattaché à la table d'enregistrement de signaux de niveau processus de hio_linux_sys.
- `src/watch.rs` : `WatchDriver` et table de jetons d'emplacements basée sur `GenSlab` ; attente de répertoires, de fin de processus et de descripteurs bruts.
- `src/mount.rs` : surveillance de la table de montages `EpollMountWatch` et table d'attente d'emplacements basée sur `GenSlab`.
- `src/proc.rs` : `ProcSpawnDriver`, lié à l'implémentation de création de processus de hio_linux_sys.
- `src/shm.rs` : `ShmDriver` et `EpollShm`.
- `src/splice.rs` : `SendFileDriver`, transfert d'intervales de fichiers via `libc::sendfile`.
- `src/net_ext.rs` : réglage des sockets et export de poignées natives de `NetExtDriver`.
- `src/uds_pass.rs` : passage multi-descripteurs, `MAX_PASS_FD` et utilitaires d'envoi/réception fournis par le moteur partagé.
- `src/tty.rs` : mode brut du terminal et lecture/écriture de la taille.
- `tests/unit/` : `net.rs`, `mount.rs`, `watch.rs` et `epoll.rs` couvrent le pilotage par disponibilité, les tables de slots et les files de différations ; les tests intégrés sont situés à la racine de `tests/`.
- La topologie et l'horloge sont fournies par hio_linux_sys, ce crate ne les ré-exporte pas.

## Utilisation et interfaces

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Un autre thread peut cloner EpollWake puis appeler wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Pilote de base et réveil inter-threads

- `EpollPlatform` implémente `Platform` : `probe_topo` renvoie `LinuxTopo` de hio_linux_sys, `new_driver` crée un `Rc<EpollDriver>` lié au thread courant et un `EpollWake` clonable inter-threads. `EpollDriver::new` est privée, la construction passe par cet unique point d'entrée.
- `EpollDriver` implémente `IoDriver` : `flush_submit` (le modèle de disponibilité n'a pas de file de soumission, renvoie le nombre de livraisons de signaux verrouillées ce cycle), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (renvoie le descripteur `epoll`) et `local_wake`.
- `EpollDriver::cfg()` renvoie le `DriverCfg` de construction ; `register_aux_drain` enregistre un crochet de vidange auxiliaire en référence faible ; avec `fs` activé, `fs_pool_started` et `fs_pool` rapportent et démarrent respectivement le pool de disque de cette boucle.
- `EpollWake` implémente `RemoteWake`, `wake` peut être appelé depuis n'importe quel thread. La poignée est générée par `new_driver`, les clonés partagent le même `eventfd` ; après fermeture de la boucle, l'appel devient une opération nulle.
- `hio_posix::aux::AuxDrain::drain` renvoie le nombre d'entrées traitées ce cycle. `submit_wait` vide une fois les sources enregistrées avant la mise en veille et une fois au retour ; les entrées poussées par les threads principaux n'ont pas à attendre le minuteur.

### Topologie et horloge

- `LinuxTopo` de hio_linux_sys implémente `Topology`, lit les CPU logiques autorisés et fournit `pin_current` et `pin_verify` pour la fixation sur cœur.
- `LinuxClock` de hio_linux_sys implémente `Clock`, `now_ns` lit l'horloge monotone ; `mono_now_ns` renvoie l'horodatage en nanosecondes de la même horloge.
- `platform::IS_NATIVE` indique si la construction actuelle cible la plateforme Linux.

### Sockets et tampons

Nécessite la fonctionnalité `net`.

- `UnboundSock` encapsule un descripteur non encore rattaché à une boucle, implémente `AsRawFd` et `AsFd`, permet de consulter la famille et le type de protocole via `domain` et `sock_type`, et se déplace par valeur vers le cœur cible.
- `EpollSock` est un socket adopté par la boucle, offrant `raw_fd`, `domain`, `sock_type` et `AsRawFd`. Ce type n'est pas clonable inter-threads ; après fermeture, `raw_fd` renvoie `-1`.
- `EpollBufPool` et `EpollManagedBuf` sont respectivement des alias de types de `ManagedBufPool` et `ManagedBuf` dans [hio_buf](https://docs.rs/hio_buf), partageant la même implémentation que les autres backends.
- `EpollDriver` implémente `NetDriver` : `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` et `sock_drop` par défaut ; implémente également `NetStdDriver`, offrant `sock_from_std_tcp` et `sock_from_std_udp`.
- Les nouveaux descripteurs sont uniformément configurés en non-bloquant avec `FD_CLOEXEC`, et les options telles que la réutilisation d'adresse, les tampons d'envoi/réception et `IPV6_V6ONLY` sont appliquées selon `SockCfg`.

### TCP et envoi de fichiers

Nécessite la fonctionnalité `tcp`.

- `EpollDriver` implémente `TcpDriver` : `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` et `tcp_shutdown`.
- `tcp_connect_with` achève d'abord la connexion normale puis envoie le premier paquet ; la connexion asynchrone utilise la disponibilité d'écriture comme signal et distingue succès et refus via `SO_ERROR`.
- `tcp_recv_managed` ne s'appuie que sur la disponibilité de lecture fournie par le noyau et loue des blocs du pool selon une classe de taille adaptative de 3 bits par socket (K1/K2/K4/K16/K64, initiale K4) : montée d'un niveau lorsque la capacité du bloc est atteinte, décrue après lectures courtes consécutives, `EAGAIN` maintient le niveau. Le chemin chaud n'appelle plus `FIONREAD` ni ne nécessite de `MSG_PEEK` pour vérifier les fronts périmés ; `FIONREAD` n'est conservé que comme interface de consultation publique `NetExtDriver::sock_fionread`.
- La réception vectorielle utilise `readv`, l'envoi vectoriel utilise `sendmsg` avec `MSG_NOSIGNAL` ; jusqu'à 16 `iovec` sont placés sur la pile, au-delà ils sont transférés sur le tas et limités par `UIO_MAXIOV`. `tcp_send_zc` n'a pas de chemin zéro copie sous `epoll`, il est identique à `tcp_send`.
- Lorsque `fs` et `tcp` sont activés conjointement, `SendFileDriver::send_file_raw` transfère les intervalles de fichier via `sendfile` ; une erreur est renvoyée si le décalage dépasse la plage représentable en `i64`, la longueur est tronquée à l'intervalle représentable restant, et une demande de longueur nulle renvoie immédiatement.
- Avec `ktls` activé, l'implémentation de `AsKtlsFd` de `EpollSock` rapporte le résultat mis en cache de `probe_kernel_tls` via `ktls_supported`, et `install_ktls` installe les clés d'envoi/réception via `install_ktls_stream` après refus des gestionnaires non orientés flux ; sans cette fonctionnalité, `AsKtlsFd` est une implémentation vide et le drapeau de capacité est faux.

### Transport UDP

Nécessite la fonctionnalité `udp`.

- `EpollDriver` implémente `UdpDriver` : configuration synchrone `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok` ; envoi/réception asynchrone `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso` ; chemins rapides non bloquants `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- La limite par lot est de 64 datagrammes. L'envoi/réception par lot privilégie un appel unique `recvmmsg` / `sendmmsg` pour le lot entier, avec repli sur `recvmsg` / `sendmsg` paquet par paquet si le noyau ne le prend pas en charge.
- `set_gro` active `UDP_GRO` ; `gso_max_seg` sonde le support de `UDP_SEGMENT` par une configuration essai et renvoie la charge maximale par famille d'adresses (IPv4 65507, IPv6 65487), renvoyant 1 si la sonde ou le rétablissement échoue ; `udp_send_gso` fusionne jusqu'à 64 segments dans un appel `sendmsg` unique avec `UDP_SEGMENT`.
- L'adresse de destination d'un socket connecté est vérifiée via le pair mis en cache lors de l'adoption et de `udp_connect` ; l'envoi par lot n'appelle pas `getpeername` à chaque lot ; en cas de non-correspondance, l'envoi est refusé avec `EISCONN`.

### Sockets de domaine Unix

Nécessite la fonctionnalité `uds`.

- `EpollDriver` implémente `UdsDriver` : `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` et `uds_shutdown`, supportant les chemins du système de fichiers et les noms abstraits dont le premier octet est NUL.
- `uds_bind`, en cas de `EADDRINUSE`, sonde d'abord le chemin ; seules les entrées obsolètes encore fichiers socket avec un refus de connexion sont supprimées puis réessayées, les écoutants actifs et les fichiers ordinaires restent intacts.

### Opérations fichiers

Nécessite la fonctionnalité `fs`.

- `EpollFile` fournit `raw_fd`, `AsRawFd` et `Debug`. Après fermeture, `raw_fd` renvoie `-1`.
- `EpollDriver` implémente `FsDriver` : `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` par défaut, ainsi que `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` prend en charge `O_DIRECT` et l'indice de désactivation de cache ; la lecture/écriture positionnée utilise `pread` et `pwrite` sans déplacer le pointeur de fichier partagé ; `SyncMode::Data` et `Barrier` de `file_sync` passent par `fdatasync`, `Full` par `fsync`.
- `EpollDriver` implémente `FsExtDriver` : `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` et `fs_set_time`.

### Signaux

Nécessite la fonctionnalité `signal`.

- `EpollDriver` implémente `SignalDriver`, `Cap::signal` est `POSIX_SUPPORTED`, et fournit `signal_open`, `signal_next` et `signal_close` ; la poignée de signal est `hio_linux_sys::signal::LinuxSignal`, partageant le même enregistrement et le même gestionnaire de signaux de niveau processus que le backend `io_uring`.
- L'état d'armement est mis en cache dans le pilote ; `signal_open` le positionne, `signal_close` et la fermeture de la boucle le rafraîchissent selon l'état réel ; un cycle sans écoute n'emprunte pas l'état de signaux.

### Construction multiplateforme

Sous les cibles non Linux, le corps du crate est vide : les types pilote, réseau, fichiers et signaux n'existent pas. Les espaces de travail supérieurs peuvent ainsi effectuer une compilation et une vérification multiplateformes sous macOS, Windows, etc.
