[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

Backend macOS du runtime hio, implémenté directement sur l'interface `kevent64` de `kqueue`, fournissant au cycle d'exécution mono-noyau la gestion de topologie et de qualité de service, le réveil inter-threads, la mise en cache de l'état de préparation des socket, le TCP, l'UDP, les socket de domaine Unix et un pool de fichiers lancé à la demande.

macOS ne dispose pas d'`eventfd`, et ne permet pas de soumissions asynchrones sur des socket. `hio_mac` utilise un descripteur `kqueue` pour porter le cycle ; la soumission, la récolte et le réveil convergent tous vers un même chemin ; les fichiers réguliers ne peuvent pas être pilotés par `kqueue` et sont délégués à un thread du pool de fichiers, lancé à la demande.

## Caractéristiques principales

- Boucle d'événements à descripteur unique : soumission, récolte et réveil partagent un même `kqueue` ; les modifications sont transmises au noyau par lots de 128 avec lecture des accusés `EV_ERROR`, et la taille maximale d'un lot d'événements est également de 128.
- Préparation sur front : au premier rattachement, `EVFILT_READ` et `EVFILT_WRITE` (`EV_CLEAR`) sont temporairement stockés, puis enregistrés par lot au tour suivant de `submit_wait` ; en régime établi, plus aucune modification n'est soumise pour l'envoi et la réception. Chaque socket est relié directement à un cache mono-noyau `Rc<SockReady>` ; le chemin chaud est sans verrou.
- Réveil inter-threads : `MacWake` détient le drapeau d'éveil partagé et le `EVFILT_USER` enregistré ; si la boucle cible est en cours d'exécution, seul le drapeau est modifié ; le noyau n'est sollicité via `NOTE_TRIGGER` que lorsque la boucle cible est endormie ou sur le point de s'endormir.
- Placement qualité de service : `MacTopo` analyse `hw.perflevel*` pour identifier les cœurs de performance et les cœurs efficaces ; lors du placement, la classe de qualité de service `pthread` est configurée et un indice d'affinité de cache Mach est ajouté.
- Pool de disque optionnel : `FsPool` est démarré à la première opération sur fichier ; le thread de travail est résident sur les noyaux de performance avec `QOS_CLASS_USER_INITIATED`, évitant les latences de réveil inter-cluster lors des rafales synchrones. Le noyau et le thread de travail communiquent via deux anneaux mono-producteur/mono-consommateur alignés sur 128 octets ; les slots d'anneau sont limités à une ligne de cache unique (`FsOp` ≤ 48 octets, `SubJob` et `DoneJob` ≤ 64 octets) ; les boîtes `OpenPath` et `IovSet` inactives sont recyclées dans le pool.
- Destruction synchrone : le `Drop` de `MacFile` et `MacSock` libère directement les descripteurs et les enregistrements de préparation via `file_drop` / `sock_drop` par défaut, sur le thread appelant, sans allouer de tâche, et sans dépendre du cycle d'exécution.
- Tranches de fonctionnalités orthogonales : `net`, `tcp`, `udp`, `uds`, `fs` sont chacune à leur propre porte ; les primitives correspondantes sont introduites à la demande.

## Portes de fonctionnalités

| Nom de la fonctionnalité | Activations conjointes | Capacités ajoutées |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Fonctionnalité vide par défaut | Aucune | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError` |
| `net`      | Aucune | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, table de sockets prêts |
| `tcp`      | `net`    | implémentation de `TcpDriver`, connexion via `connectx`, envoi/réception vectoriels, réception gérée selon `kevent64_s::data` |
| `udp`      | `net`    | implémentation de `UdpDriver`, envoi/réception par lots de 64 paquets, envoi/réception ECN, vérification de destination sur socket connecté |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (passage atomique de plusieurs descripteurs via `SCM_RIGHTS`) |
| `fs`       | Aucune | `MacFile`, `FsOp`, `FsPool`, jeu complet de fichiers asynchrones, `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | Aucune | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipes) et `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Aucune | `ShmDriver` et `MacShm` (`shm_open` + `mmap`) |
| `proc`     | Aucune | `ProcSpawnDriver` (héritage par liste blanche de `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty`      | Aucune | `TtyDriver` et `MacRawGuard` |
| `signal`   | Aucune | `SignalDriver` et `MacSignal` (`EVFILT_SIGNAL`) |

Lorsque `fs` et `tcp` sont activés simultanément, `MacDriver` implémente en outre `SendFileDriver`, transférant des intervalles de fichiers vers le socket via `sendfile` de Darwin.

## Organisation des fichiers

- `src/lib.rs` : organisation des modules, portes de fonctionnalités et exports publics à la racine du crate.
- `src/error.rs` : `MacError` et conversion vers `io::Error`.
- `src/topo.rs` : `MacTopo` (analyse de topologie et placement qualité de service), `MacClock`, `mono_now_ns`.
- `src/wake.rs` : drapeau d'éveil partagé et implémentation du réveil `EVFILT_USER` via `MacWake`.
- `src/kqueue.rs` : `MacPlatform`, `MacDriver`, `AuxDrain` et boucle d'événements `kevent64`.
- `src/net.rs` : `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, encodage d'adresses de socket et attente de prêtes.
- `src/tcp.rs` : `TcpDriver`, connexion via `connectx`, envoi/réception vectoriels, réception managée et `sendfile`.
- `src/udp.rs` : `UdpDriver`, `MsghdrX`, traitement par lots via `recvmsg_x`/`sendmsg_x` et repli paquet par paquet.
- `src/uds.rs` : `UdsDriver`, encodage d'adresses de domaine Unix et récupération des chemins obsolètes.
- `src/fs_pool.rs` : `FsPool`, anneaux mono-producteur mono-consommateur, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs` : `MacFile`, `FsDriver` et `SendFileDriver`.
- `examples/wake_cancel.rs` : démonstration du réveil inter-threads, du vidage auxiliaire, de la soumission tamponnée et de la réclamation des ressources inactives.

## Utilisation et interfaces

L'exemple complet et exécutable ci-dessous correspond à `examples/wake_cancel.rs` :

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Pilote de base et réveil inter-threads

- `MacPlatform` implémente `Platform` ; `probe_topo` renvoie `MacTopo` ; `new_driver` crée un `Rc<MacDriver>` lié au thread courant et un `MacWake` transmissible inter-threads. `MacDriver::new` est équivalent.
- `MacDriver` implémente `IoDriver` et fournit `flush_submit`, `submit_wait`, `reclaim_idle` et `local_wake`. `submit_wait(None)` attend jusqu'à achèvement, réveil ou signal ; `Some(d)` borne la durée d'attente ; un dépassement de `i32::MAX` secondes est tronqué.
- `MacDriver` expose également `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` et `register_aux_drain`. Avec `net` activé, `ready_live_cnt` et `ready_seg_cnt` sont disponibles ; avec `fs`, `fs_pool_started` et `fs_pool`.
- `AuxDrain::drain` renvoie le nombre d'entrées traitées au cours du cycle. `submit_wait` vide les sources enregistrées avant de s'endormir et après retour, si bien que les entrées poussées par le thread cœur n'attendent pas un minuteur, tandis que celles poussées par d'autres threads arrivent avec le réveil.
- `MacWake` implémente `RemoteWake` ; `wake` est appellable depuis n'importe quel thread. Après fermeture du handle, l'appel devient un no-op ; si la boucle cible est en cours d'exécution, seul le drapeau partagé est positionné, et `EVFILT_USER` n'est déclenché que si la cible est inactive.

### Détection de topologie et horloge

- `MacTopo` implémente `Topology` et lit `hw.nperflevels` ainsi que `hw.perflevel{level}.logicalcpu` et `hw.perflevel{level}.physicalcpu` ; le niveau zéro est marqué cœur de performance, les autres cœurs efficaces. En l'absence de cette arborescence, repli sur `hw.logicalcpu`, `hw.ncpu` et `hw.physicalcpu`.
- `pin_current` configure `QOS_CLASS_USER_INTERACTIVE` ou `QOS_CLASS_UTILITY` selon le type de cœur, et écrit l'indicateur d'affinité de cache via `thread_affinity_policy` ; `pin_verify` relit la politique d'affinité et, si le noyau ne supporte pas la consultation, utilise l'indicateur de qualité de service du thread courant.
- `MacClock` implémente `Clock` ; `now_ns` et `mono_now_ns` lisent tous deux `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Ce chronomètre est fourni par la commpage ; l'échantillonnage n'entre pas dans un appel système et reste monotone sur l'ensemble du cycle de vie du processus.
- Le module `platform` n'existe que dans les builds macOS ; `IS_NATIVE` est toujours vrai.

### Sockets et tampons génériques

Nécessite l'activation de la fonctionnalité `net`.

- `UnboundSock` encapsule un descripteur non encore rattaché à une boucle ; il implémente `AsRawFd` et `AsFd`, permet de consulter la famille de protocole et le type via `domain` et `sock_type`, et peut migrer par valeur entre cœurs.
- `MacSock` représente un socket adopté par la boucle ; il expose `raw_fd`, `domain`, `sock_type` et `AsRawFd`. Ce type n'est pas transmissible inter-threads ; à la destruction, il restitue le créneau de prêtes.
- `MacBufPool` fournit `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` et `mapped_byte_cnt` ; `MacManagedBuf` fournit `len`, `cap`, `is_empty`, `class`, `as_slice` et implémente `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` et `SetLen`.
- `MacDriver` implémente `NetDriver` et fournit `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ainsi que `sock_drop` par défaut. Les descripteurs nouvellement créés sont configurés de manière uniforme en non-bloquant, avec `FD_CLOEXEC` et `SO_NOSIGPIPE`, et les options de `SockCfg` sont appliquées : réutilisation d'adresse, `TCP_NODELAY`, tampons d'envoi et de réception, et `IPV6_V6ONLY`.
- L'encodage d'adresse écrit `sin_len` ou `sin6_len` ; au décodage, on vérifie d'abord que la longueur couvre la famille et le variant correspondant, puis on lit les champs.

### Transmission TCP et envoi de fichiers

- Avec `tcp` activé, `MacDriver` implémente `TcpDriver` : `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` et `tcp_shutdown`.
- `tcp_connect_with` privilégie `connectx` et envoie le premier paquet avec le SYN ; si le noyau refuse l'appel, repli sur `connect` classique suivi d'un envoi. À la fin de la connexion asynchrone, `SO_ERROR` distingue succès et refus.
- L'envoi/réception vectoriel utilise `readv` et `writev` ; jusqu'à 16 `iovec` sont placés sur la pile, au-delà ils sont déplacés sur le tas et limités par `IOV_MAX`. Sur Darwin, `tcp_send_zc` n'a pas de chemin zéro-copie et est équivalent à `tcp_send`.
- `tcp_recv_managed` lit l'indice de nombre d'octets porté par l'événement de prêtes ; au besoin, `FIONREAD` et un `MSG_PEEK` permettent de confirmer, puis le plus petit bloc du pool compatible est emprunté. Si l'indice est trompeur, le bloc est restitué et la boucle reprend son sommeil.
- Lorsque `fs` et `tcp` sont activés, `MacDriver::send_file_fd` et `SendFileDriver::send_file_raw` utilisent `sendfile` pour transférer des intervalles de fichiers. Le noyau signale le nombre d'octets déjà avancés même en cas de `EAGAIN` ou d'interruption par signal ; la boucle en déduit le déplacement de l'offset. Une demande de longueur nulle retourne directement avant l'appel.

### Traitement par lots UDP et ECN

Nécessite l'activation de la fonctionnalité `udp`.

- `MacDriver` implémente `UdpDriver`, couvrant la configuration synchrone (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), l'envoi/réception asynchrone par paquet unique et par lots (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ainsi que les chemins rapides non bloquants (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- La taille maximale d'un lot est de 64 datagrammes. `recvmsg_x` et `sendmsg_x` sont résolus via `dlsym(RTLD_DEFAULT, ...)` au premier usage et mis en cache par processus ; en l'absence du symbole ou en cas de retour `ENOSYS`, `ENOTSUP` ou `EOPNOTSUPP`, on replie paquet par paquet sur `recvmsg` et `sendmsg`. En build de débogage, définir `HIO_MAC_UDP_NO_MSG_X` force le chemin de repli.
- `MsghdrX` est déclaré selon `struct msghdr_x` de XNU ; des assertions à la compilation épinglent chaque offset de champ du `msghdr` public ainsi que la taille et l'alignement globaux sur cette structure.
- Côté réception, la catégorie de trafic de chaque paquet est lue via `IP_RECVTOS` ou `IPV6_RECVTCLASS` ; les deux bits de poids faible forment le code ECN. `set_tos_ecn` écrit dans `IP_TOS` et `IPV6_TCLASS` respectivement.
- Pour l'envoi par lot sur socket connecté, `getpeername` lit l'adresse du pair et chaque paquet est comparé ; en cas de non-correspondance, `EISCONN` est signalé, évitant que `sendmsg_x` n'ignore silencieusement l'adresse de destination sur le chemin rapide connecté.
- `set_gro` accepte la requête sans exécuter de regroupement ; `gso_max_seg` renvoie 1. `udp_send_gso` traite chaque segment comme un datagramme indépendant via l'appel par lot.

### Sockets de domaine Unix

Nécessite l'activation de la fonctionnalité `uds`.

- `MacDriver` implémente `UdsDriver` et fournit `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` et `uds_shutdown`.
- Le chemin doit être un chemin de système de fichiers non vide : un nom abstrait dont le premier octet est NUL est rejeté ; un NUL interne ou une longueur (chemin plus NUL final) excédant `sun_path` provoque également une erreur. Lors de l'encodage, `sun_len` est écrit et couvre la famille d'adresse, le chemin et le NUL final.
- En cas de `EADDRINUSE` sur `uds_bind`, une sonde datagramme tente de se connecter au chemin : seule une entrée obsolète qui reste un fichier socket et qui retourne `ECONNREFUSED` est supprimée avant de réessayer ; un écouteur actif, un fichier ordinaire, un répertoire ou un lien symbolique sont laissés tels quels.

### Opérations de fichiers et pool de disque

Nécessite l'activation de la fonctionnalité `fs`.

- `MacFile` fournit `raw_fd`, `AsRawFd` et `Debug`. Le descripteur est conservé dans un `Rc<OwnedFd>` ; les opérations en cours détiennent leur propre clone, et même après annulation du future et abandon du handle, c'est le dernier détenteur qui fermera le descripteur.
- `FsPool` est lancé à la demande par `MacDriver::fs_pool`. `submit` renvoie un `FsFuture` ; `submit_batch` renvoie un `Vec<FsFuture<R>>` dans l'ordre d'entrée, chaque sortie étant `(FsOutcome, R)` ; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` et `worker_qos` servent à l'observation.
- `FsOp` fournit `nop`, `callback` ainsi que les constructeurs non sûrs `read_at` et `write_at`, qui exigent que le côté appelant garantisse la vivacité du descripteur et du tampon. Si le future est abandonné prématurément, le drapeau d'annulation du créneau de l'anneau court-circuite l'opération ; la charge orpheline reste accostée sur le créneau et est libérée par le thread cœur lors du vidage des événements d'achèvement.
- Entre le thread cœur et les threads workers circulent deux anneaux mono-producteur mono-consommateur de 256 créneaux ; chaque index occupe sa propre ligne de cache de 128 octets. Avant de s'endormir (thread worker) et avant de taper la sonnette (thread cœur), on exécute une barrière `SeqCst` pour éviter qu'un réordonnancement store/load sur ARM64 ne fasse perdre le réveil. Le thread worker capture les panics de l'opération et publie une fin en erreur, empêchant la perte définitive du créneau de l'anneau.
- `MacDriver` implémente `FsDriver` : `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` par défaut, ainsi que `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin ne dispose pas de `O_DIRECT` ; `direct_supported` renvoie vrai et, à l'ouverture, `F_NOCACHE` désactive le cache de tampon unifié du descripteur — refuser cet attribut ferait échouer l'ouverture. `no_cache` n'essaie que de désactiver le cache. Les lectures et écritures ordinaires sont déléguées au thread worker respectivement via `pread` et `pwrite`, avec une longueur par appel plafonnée à `i32::MAX` ; un handle avec `O_APPEND` bascule sur `write`, car XNU abandonne la sémantique d'append sur `pwrite`.
- Pour `file_sync`, `SyncMode::Data` et `SyncMode::Barrier` passent par `F_BARRIERFSYNC`, et `SyncMode::Full` par `F_FULLFSYNC` ; si le volume ne supporte pas la commande correspondante, repli sur `fsync`. `fs_sync_dir` ouvre le répertoire avec `O_DIRECTORY` puis exécute `F_FULLFSYNC`.
- `file_alloc` réserve jusqu'à la fin cible via `F_PREALLOCATE` et `F_PEOFPOSMODE` : d'abord avec continuité exigée, puis en retirant la contrainte de continuité en cas d'échec. `file_advise` active ou désactive la prélecture séquentielle avec `F_RDAHEAD` ; `Advise::DontNeed` retourne directement.

### Build croisé non macOS

Sur des cibles non macOS, les modules pilote, réseau et fichier ne sont pas compilés ; seuls `MacError` et `From<MacError> for io::Error` sont exportés, et le module `platform` n'existe pas. Le workspace supérieur peut ainsi mener à bien la compilation et les vérifications multiplateformes sur Linux, Windows, etc.
