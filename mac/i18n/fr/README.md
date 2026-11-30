# hio_mac

Backend macOS du runtime hio, implémenté directement sur l'interface `kevent64` de `kqueue`, offrant à la boucle d'exécution mono-cœur la gestion de topologie et de qualité de service, le réveil inter-thread, le cache de disponibilité des sockets, le TCP, l'UDP, les sockets de domaine Unix et un pool de fichiers activé à la demande.

macOS ne dispose pas de `eventfd` et ne permet pas de soumissions asynchrones sur les sockets. `hio_mac` fait porter la boucle sur un unique descripteur `kqueue` ; soumission, récolte et réveil convergent vers le même chemin ; les fichiers ordinaires, ne pouvant être pilotés par `kqueue`, sont confiés au thread du pool de fichiers activé à la demande.

## Caractéristiques principales

- Boucle d'événements à descripteur unique : soumission, récolte et réveil partagent un même `kqueue` ; les modifications sont transmises au noyau par lots de 128 avec lecture des accusés `EV_ERROR`, et la taille maximale d'un lot d'événements est également de 128.
- Prêt à front : à l'adoption initiale, `EVFILT_READ` et `EVFILT_WRITE` (`EV_CLEAR`) sont mis en attente puis soumis en lot à la prochaine `submit_wait` pour l'enregistrement ; en régime permanent, aucune modification n'est plus soumise. L'habillage des poignées partage le `hio_reactor::Sock` du moteur, rattaché directement au cache mono-cœur `Rc<SockReady>`, sans verrou sur le chemin chaud. Après une soumission réussie, `set_registered(true)` est écrit directement sur le préfixe consommé, sans décodage de `udata` ni consultation de table ; le surcoût de marquage des filtres appariés est indépendant de la longueur de la modification. Le préfixe consommé avance par le curseur `change_head`, sans déplacement de la queue. Si le préfixe est tronqué en milieu de paire, cette paire reste en attente et seuls les éléments consommés sont soustraits ; la libération d'un socket ne marque que sa modification d'un tombeau et retire les éléments en attente correspondants, la queue étant compressée en une passe à la soumission suivante, sans réindexation socket par socket.
- Libération différée par partition : lors de la fermeture d'une boucle dont un descripteur est emprunté, les éléments de libération sont regroupés par boucle d'appartenance et mis en file ; à chaque tour, seule la partition de la boucle courante est prélevée, les libérations en attente des autres boucles ne participent pas au balayage, et les partitions des boucles disparues sont libérées de manière centralisée par le thread courant avant la complétion du noyau.
- Adaptation de la page de base et de l'alignement : le tampon de lot de `getattrlistbulk` est arrondi par multiples de `hio_buf::page_byte()` ; les informations de volume retombent sur la page de base lorsque `statfs` ne signale pas de taille de bloc ; les intervalles `F_PREALLOCATE` sont arrondis vers l'extérieur selon `hio_buf::io_align()` (page de base ≥ 4 KiB), cessant de traiter 4 KiB comme taille de page sur Apple Silicon.
- Réveil inter-threads : `MacWake` détient le drapeau d'éveil partagé et le `EVFILT_USER` enregistré ; si la boucle cible est en cours d'exécution, seul le drapeau est modifié ; le noyau n'est sollicité via `NOTE_TRIGGER` que lorsque la boucle cible est endormie ou sur le point de s'endormir.
- Placement de qualité de service : `MacTopo` décode les cœurs de performance et d'efficacité depuis `hw.perflevel*`, configure la classe de qualité de service `pthread` au placement et y adjoint un indice d'affinité de cache Mach ; la boucle d'événements prend `QOS_CLASS_USER_INTERACTIVE`, les threads de travail bloquants peuvent prendre `QOS_CLASS_UTILITY` via `background_worker_init`, et en cas de refus du noyau seule la classe héritée est conservée ; la classe du worker du pool disque est détectée par `hio_fsblock` lui-même.
- Pool disque optionnel : `hio_fsblock::FsPool` démarre à la première opération fichier ; les threads de travail résident sur les cœurs de performance en `QOS_CLASS_USER_INITIATED`, évitant de payer la latence de réveil inter-groupe lors d'un pic synchrone ; le cœur et les threads de travail communiquent par deux anneaux SPSC alignés sur 128 octets, les slots limités à une ligne de cache (`FsOp` ≤ 48 octets, `SubJob` et `DoneJob` ≤ 64 octets), les boîtes `OpenPath` et `IovSet` inactives sont retournées au pool pour réutilisation.
- Destruction synchrone : le `Drop` de `MacFile` et `MacSock` libère directement les descripteurs et les enregistrements de préparation via `file_drop` / `sock_drop` par défaut, sur le thread appelant, sans allouer de tâche, et sans dépendre du cycle d'exécution.
- Tranches de fonctionnalités orthogonales : `net`, `tcp`, `udp`, `uds`, `fs` sont chacune à leur propre porte ; les primitives correspondantes sont introduites à la demande.

## Portes de fonctionnalités

| Nom de la fonctionnalité | Activations conjointes | Capacités ajoutées |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Caractéristiques vides par défaut | Aucune       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | Aucune       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, table de disponibilité partagée de `hio_reactor`                    |
| `tcp`      | `net`    | implémentation de `TcpDriver`, connexion via `connectx`, envoi/réception vectoriels, réception gérée selon `kevent64_s::data` |
| `udp`      | `net`    | implémentation de `UdpDriver`, envoi/réception par lots de 64 paquets, envoi/réception ECN, vérification de destination sur socket connecté |
| `uds`      | `net`    | `UdsDriver`, `UdsHandlePassDriver` (passage atomique de plusieurs descripteurs via `SCM_RIGHTS`) |
| `fs`       | Aucune       | `MacFile`, `FsOp`/`FsPool` de `hio_fsblock`, l'ensemble des opérations fichiers asynchrones avec `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | Aucune | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipes) et `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Aucune | `ShmDriver` et `MacShm` (`shm_open` + `mmap`) |
| `proc`     | Aucune | `ProcSpawnDriver` (héritage par liste blanche de `posix_spawnp`, `Suspend`/`Resume`/`Kill`) |
| `tty`      | Aucune | `TtyDriver` et `MacRawGuard` |
| `signal`   | Aucune | `SignalDriver` et `MacSignal` (`EVFILT_SIGNAL`) |

Lorsque `fs` et `tcp` sont activés simultanément, `MacDriver` implémente en outre `SendFileDriver`, transférant des intervalles de fichiers vers le socket via `sendfile` de Darwin.

## Organisation des fichiers

- `src/lib.rs` : organisation des modules, portes de fonctionnalités et exports publics à la racine du crate.
- `src/tune.rs` : dérivations pures indépendantes de la plateforme : mappage des classes de qualité de service, arrondi des délais d'attente à la granularité, arrondi des intervalles `io_align` et repli de détection, testable sur un hôte non Darwin.
- `src/topo.rs` : `MacTopo` – analyse de topologie et placement de qualité de service, détection de la page de base et de la faible consommation, `MacClock`, `mono_now_ns`.
- `src/wake.rs` : drapeau d'éveil partagé et implémentation du réveil `EVFILT_USER` via `MacWake`.
- `src/kqueue.rs` : `MacPlatform`, `MacDriver` et boucle d'événements `kevent64`, état de disponibilité partagé `ReactorInner` ; la liste d'attente utilise le curseur `change_head` et les marqueurs tombeau pour éliminer les déplacements socket par socket, l'enregistrement de drainage auxiliaire réutilise `hio_posix::aux`.
- `src/watch.rs` : implémentation `WatchDriver` pour l'observation de répertoires, de fin de processus et de descripteurs nus ; la table de slots réutilise `hio_slab::GenSlab`, les jetons d'observation conservent le marqueur watch sur les bits de poids forts.
- `src/net.rs` : `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, implémentation de `ReactorHost`, ainsi que la transmission de `NetDriver` / `NetStdDriver` vers le moteur partagé.
- `src/tcp.rs` : transmission `TcpDriver`, établissement de connexion `connectx`, envoi par diffusion `sendfile` et `writev` de `StreamVecHost`.
- `src/udp.rs` : transmission `UdpDriver` et lotisation `recvmsg_x`/`sendmsg_x` de `UdpBatchHost` avec repli paquet par paquet.
- `src/uds.rs` : transmission `UdsDriver` ; adresses de domaine Unix, bindage et réclamation de chemins obsolètes fournis par le moteur partagé et `hio_posix::uds`.
- `src/fs.rs` : poignée `MacFile` opaque, liaison `FsBlockHost`, transmission de `FsDriver` et `SendFileDriver` ; `file_alloc` arrondit les intervalles à `io_align` avant de les confier au pool disque, le pool disque et les opérations fichiers génériques proviennent de `hio_fsblock`, les utilitaires fichiers POSIX de `hio_posix`.
- `src/fs_bulk.rs` : balayage par lots et lecture d'informations de volume via `getattrlistbulk` de `FsBulkDirDriver` ; le tampon de lot est arrondi par multiples de la page de base.
- `src/mount.rs` : instantané et fusion de diff de la table de montage via `EVFILT_FS` + `getfsstat` (réutilisation de `hio_trait::diff_mount_li`, les variations de reste et de capacité totale ne sont pas comptées comme remontage) ; les slots de poignées réutilisent `hio_slab::GenSlab`, en l'absence de taille de bloc de volume, repli sur `hio_buf::page_byte()`.
- `examples/wake_cancel.rs` : démonstration du réveil inter-threads, du vidage auxiliaire, de la soumission tamponnée et de la réclamation des ressources inactives.

## Utilisation et interfaces

L'exemple complet et exécutable ci-dessous correspond à `examples/wake_cancel.rs` :

```rust
//! Réveil inter-thread, drainage auxiliaire et soumission en attente sur une boucle d'événements macOS unique.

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

  /// Durée autorisée pour l'envoi du côté émetteur.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Intervalle entre deux réveils de l'émetteur.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Plafond de courte attente pour terminer la démonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Nombre d'entrées poussées par le producteur à chaque réveil.
  const ITEM_CNT: usize = 3;

  /// Sources auxiliaires vidées par la boucle avant et après chaque attente.
  struct DrainHook {
    /// Nombre d'entrées poussées par le producteur mais non encore libérées par la boucle.
    pending: Arc<AtomicUsize>,
    /// Nombre d'entrées libérées par ce hook pendant le cycle de vie de la boucle.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Lance la démonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS ne permet pas de fixer un identifiant de thread ; au placement, on demande à la place la classe de qualité de service du cœur choisi,
    // et y adjoint un indice d'affinité de cache Mach.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // La boucle ne tient qu'une référence faible ; la source gère elle-même son cycle de vie.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Un thread OS ordinaire ne détient pas la boucle ; il n'augmente donc que le compteur de réveil,
    // et pousse du travail pour le drainage auxiliaire.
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
    // Un réveil arrivant avant le retour de la boucle à l'état inactif ne fait que transformer le tour suivant en un
    // balayage non bloquant sans événement noyau ; l'émetteur réveille donc en continu jusqu'à récolter un véritable événement de réveil.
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

    // Le build de base ne met en attente aucune modification noyau, le flush ne soumet donc rien.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Une attente bornée, même sans achèvement, revient à l'expiration du minuteur.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // La réclamation inactif libère les tampons laissés par un pic de drainage.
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

- `MacPlatform` implémente `Platform`, `probe_topo` renvoie `MacTopo`, `new_driver` crée un `Rc<MacDriver>` lié au thread courant et un `MacWake` transmissible inter-thread, et tente de passer le thread courant en `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` est équivalent ; `new_with_tick` reçoit directement la granularité d'attente.
- `MacDriver` implémente `IoDriver`, fournit `flush_submit`, `submit_wait`, `reclaim_idle` et `local_wake`. `submit_wait(None)` attend l'achèvement, le réveil ou un signal, `Some(d)` borne la durée d'attente ; une granularité installée arrondit au-dessus les attentes non nulles, une granularité absente ou une attente nulle conserve la durée d'origine, un dépassement de `i32::MAX` secondes est tronqué.
- `MacDriver` expose en outre `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` et `register_aux_drain`. Avec `net` activé : `ready_live_cnt`, `ready_seg_cnt` ; avec `fs` : `fs_pool_started` et `fs_pool`.
- `AuxDrain::drain` renvoie le nombre d'entrées traitées au cours du cycle. `submit_wait` vide les sources enregistrées avant de s'endormir et après retour, si bien que les entrées poussées par le thread cœur n'attendent pas un minuteur, tandis que celles poussées par d'autres threads arrivent avec le réveil.
- `MacWake` implémente `RemoteWake` ; `wake` est appellable depuis n'importe quel thread. Après fermeture du handle, l'appel devient un no-op ; si la boucle cible est en cours d'exécution, seul le drapeau partagé est positionné, et `EVFILT_USER` n'est déclenché que si la cible est inactive.

### Détection de topologie et horloge

- `MacTopo` implémente `Topology` et lit `hw.nperflevels` ainsi que `hw.perflevel{level}.logicalcpu` et `hw.perflevel{level}.physicalcpu` ; le niveau zéro est marqué cœur de performance, les autres cœurs efficaces. En l'absence de cette arborescence, repli sur `hw.logicalcpu`, `hw.ncpu` et `hw.physicalcpu`.
- `pin_current` configure `QOS_CLASS_USER_INTERACTIVE` ou `QOS_CLASS_UTILITY` selon le type de cœur, et écrit l'indicateur d'affinité de cache via `thread_affinity_policy` ; `pin_verify` relit la politique d'affinité et, si le noyau ne supporte pas la consultation, utilise l'indicateur de qualité de service du thread courant.
- `probe_page_byte` lit en priorité `hw.pagesize`, repli sur `hio_buf::page_byte()`, puis 4 KiB ; `probe_low_power` ne lit que `HIO_LOW_POWER`, absent ou égal à `0` → `false`, un échec de détection n'active pas le busy-polling.
- `profile_env` combine page de base, faible consommation et préréglage en `ProfileEnv` ; macOS n'a ni NUMA ni cgroup, les deux restent désactivés.
- `background_worker_init` peut être passé directement à `hio_exec::BlockingCfg::with_worker_init` ; à la création, `MacDriver` utilise le même primitive pour passer le thread courant en classe interactive. Les deux utilisent `pthread_set_qos_class_np` sur le thread courant, en cas d'échec seule la classe héritée est conservée.
- `MacClock` implémente `Clock` ; `now_ns` et `mono_now_ns` lisent tous deux `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Ce chronomètre est fourni par la commpage ; l'échantillonnage n'entre pas dans un appel système et reste monotone sur l'ensemble du cycle de vie du processus.
- Le module `platform` n'existe que dans les builds macOS ; `IS_NATIVE` est toujours vrai.

### Paliers d'adaptation matérielle

- La taille de page suit `hw.pagesize`, `io_align` prend `max(4 KiB, page_byte)` ; les pages de 16 KiB d'Apple Silicon contraignent donc à la fois les tampons d'E/S directs et les intervalles de préallocation.
- La boucle d'événements conserve par défaut l'attente exacte de l'appelant ; avec `new_with_tick` et une granularité non nulle, un délai borné est arrondi au-dessus de cette granularité, un délai nul ne fait qu'un balayage non bloquant.
- Les cœurs P/E sont déterminés par `hw.perflevel*`, en l'absence de ceux-ci tous sont traités comme cœurs de performance ; la boucle d'événements prend la classe interactive, les threads bloquants peuvent installer la classe utilitaire, le réglage peut échouer sans risque à chaud, les threads déjà liés à un cœur conservent leur classe de cœur.
- La faible consommation est déclarée par le lanceur via `HIO_LOW_POWER` (non vide et ≠ `0` → activée) ; une fois positionnée, le runtime force `Interrupt` et désactive NAPI, le backend macOS ne devine pas l'état de la batterie.

### Sockets et tampons génériques

Nécessite l'activation de la fonctionnalité `net`.

- `UnboundSock` encapsule un descripteur non encore rattaché à une boucle ; il implémente `AsRawFd` et `AsFd`, permet de consulter la famille de protocole et le type via `domain` et `sock_type`, et peut migrer par valeur entre cœurs.
- `MacSock` représente un socket adopté par la boucle ; il expose `raw_fd`, `domain`, `sock_type` et `AsRawFd`. Ce type n'est pas transmissible inter-threads ; à la destruction, il restitue le créneau de prêtes.
- `MacBufPool` et `MacManagedBuf` sont des alias respectivement de `hio_buf::ManagedBufPool` et `ManagedBuf`, partagés avec les autres backends. Le pool expose `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` et `mapped_byte_cnt` ; le tampon expose `len`, `cap`, `is_empty`, `class`, `as_slice` et implémente `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` et `SetLen`.
- `MacDriver` implémente `NetDriver` et fournit `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ainsi que `sock_drop` par défaut. Les descripteurs nouvellement créés sont configurés de manière uniforme en non-bloquant, avec `FD_CLOEXEC` et `SO_NOSIGPIPE`, et les options de `SockCfg` sont appliquées : réutilisation d'adresse, `TCP_NODELAY`, tampons d'envoi et de réception, et `IPV6_V6ONLY`.
- L'encodage d'adresse écrit `sin_len` ou `sin6_len` ; au décodage, on vérifie d'abord que la longueur couvre la famille et le variant correspondant, puis on lit les champs.

### Transmission TCP et envoi de fichiers

- Avec `tcp` activé, `MacDriver` implémente `TcpDriver` : `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` et `tcp_shutdown`.
- `tcp_connect_with` privilégie `connectx` et envoie le premier paquet avec le SYN ; si le noyau refuse l'appel, repli sur `connect` classique suivi d'un envoi. À la fin de la connexion asynchrone, `SO_ERROR` distingue succès et refus.
- L'envoi/réception vectoriel utilise `readv` et `writev` ; jusqu'à 16 `iovec` sont placés sur la pile, au-delà ils sont déplacés sur le tas et limités par `IOV_MAX`. Sur Darwin, `tcp_send_zc` n'a pas de chemin zéro-copie et est équivalent à `tcp_send`.
- `tcp_recv_managed` lit l'indice de nombre d'octets porté par l'événement de prêtes ; au besoin, `FIONREAD` et un `MSG_PEEK` permettent de confirmer, puis le plus petit bloc du pool compatible est emprunté. Si l'indice est trompeur, le bloc est restitué et la boucle reprend son sommeil.
- Avec `fs` et `tcp` activés simultanément, `MacDriver::send_file_fd` et `SendFileDriver::send_file_raw` utilisent `sendfile` pour transférer les intervalles de fichier. Le noyau signale les octets déjà avancés même en `EAGAIN` ou interruption par signal, la boucle en déduit l'avancée de l'offset ; une demande de longueur nulle retourne avant l'appel, un socket non orienté flux renvoie `InvalidInput`.

### Traitement par lots UDP et ECN

Nécessite l'activation de la fonctionnalité `udp`.

- `MacDriver` implémente `UdpDriver`, couvrant la configuration synchrone (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), l'envoi/réception asynchrone par paquet unique et par lots (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ainsi que les chemins rapides non bloquants (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Le plafond de lot est de 64 datagrammes. `recvmsg_x` et `sendmsg_x` sont résolus via `dlsym(RTLD_DEFAULT, ...)` à la première utilisation et mis en cache par processus ; symbole absent ou renvoi `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` → repli paquet par paquet sur `recvmsg` et `sendmsg`. En configuration debug, définir `HIO_MAC_UDP_NO_MSG_X` force le chemin de repli, la variable est lue une fois par processus.
- `udp_send_connected` et `try_send_connected` omettent l'adresse de destination sur un socket connecté, évitant à XNU de rejeter l'adresse explicite par `EISCONN`.
- `MsghdrX` est déclaré selon `struct msghdr_x` de XNU ; des assertions à la compilation épinglent chaque offset de champ du `msghdr` public ainsi que la taille et l'alignement globaux sur cette structure.
- Côté réception, la catégorie de trafic de chaque paquet est lue via `IP_RECVTOS` ou `IPV6_RECVTCLASS` ; les deux bits de poids faible forment le code ECN. `set_tos_ecn` écrit dans `IP_TOS` et `IPV6_TCLASS` respectivement.
- Pour l'envoi par lot sur socket connecté, `getpeername` lit l'adresse du pair et chaque paquet est comparé ; en cas de non-correspondance, `EISCONN` est signalé, évitant que `sendmsg_x` n'ignore silencieusement l'adresse de destination sur le chemin rapide connecté.
- `set_gro` accepte la requête sans exécuter de regroupement ; `gso_max_seg` renvoie 1. `udp_send_gso` traite chaque segment comme un datagramme indépendant via l'appel par lot.

### Sockets de domaine Unix

Nécessite l'activation de la fonctionnalité `uds`.

- `MacDriver` implémente `UdsDriver` et fournit `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` et `uds_shutdown`.
- Le chemin doit être un chemin de système de fichiers non vide : un nom abstrait dont le premier octet est NUL est rejeté ; un NUL interne ou une longueur (chemin plus NUL final) excédant `sun_path` provoque également une erreur. Lors de l'encodage, `sun_len` est écrit et couvre la famille d'adresse, le chemin et le NUL final.
- En cas de `EADDRINUSE` sur `uds_bind`, une sonde datagramme tente de se connecter au chemin : seule une entrée obsolète qui reste un fichier socket et qui retourne `ECONNREFUSED` est supprimée avant de réessayer ; un écouteur actif, un fichier ordinaire, un répertoire ou un lien symbolique sont laissés tels quels.

### Libération différée des poignées de garde

- Les poignées des gardes de répertoires et de montage qui se détruisent pendant que l'état de la boucle est emprunté confient leur slot et leur descripteur à une file différée thread-locale, fermée au prochain `submit_wait` ; le descripteur reste ouvert jusqu'à l'achèvement du `EV_DELETE`, évitant qu'une nouvelle garde ne réutilise le même symbole de descripteur supprimé.
- File de libération de sockets vide → on saute la dégradation de référence faible et la comparaison de propriétaire, les tours inactifs ne paient plus ce surcoût.

### Opérations de fichiers et pool de disque

Nécessite l'activation de la fonctionnalité `fs`.

- `MacFile` fournit `raw_fd`, `AsRawFd` et `Debug`. Le descripteur est conservé dans un `Rc<OwnedFd>` ; les opérations en cours détiennent leur propre clone, et même après annulation du future et abandon du handle, c'est le dernier détenteur qui fermera le descripteur.
- `hio_fsblock::FsPool` est activé à la demande par `MacDriver::fs_pool`. `submit` renvoie `FsFuture`, `submit_batch` renvoie un `Vec<FsFuture<R>>` ordonné selon l'entrée, les sorties étant toutes `(FsOutcome, R)` ; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` et `worker_qos` servent l'observation.
- `FsOp` fournit `nop`, `callback` ainsi que les constructeurs non sûrs `read_at` et `write_at`, qui exigent que le côté appelant garantisse la vivacité du descripteur et du tampon. Si le future est abandonné prématurément, le drapeau d'annulation du créneau de l'anneau court-circuite l'opération ; la charge orpheline reste accostée sur le créneau et est libérée par le thread cœur lors du vidage des événements d'achèvement.
- Entre le thread cœur et les threads workers circulent deux anneaux mono-producteur mono-consommateur de 256 créneaux ; chaque index occupe sa propre ligne de cache de 128 octets. Avant de s'endormir (thread worker) et avant de taper la sonnette (thread cœur), on exécute une barrière `SeqCst` pour éviter qu'un réordonnancement store/load sur ARM64 ne fasse perdre le réveil. Le thread worker capture les panics de l'opération et publie une fin en erreur, empêchant la perte définitive du créneau de l'anneau.
- `MacDriver` implémente `FsDriver` : `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` par défaut, ainsi que `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin n'a pas `O_DIRECT`, `Cap::direct_io` est vrai ; à l'ouverture, on désactive le cache unifié par `F_NOCACHE` sur ce descripteur, refuser cet indice ferait échouer l'ouverture ; `no_cache` ne fait que tenter de désactiver le cache. Les lectures et écritures ordinaires sont confiées au thread de travail respectivement via `pread` et `pwrite`, longueur unitaire plafonnée à `i32::MAX` ; une poignée avec `O_APPEND` bascule sur `write`, car XNU abandonne la sémantique d'append sur `pwrite`.
- Pour `file_sync`, `SyncMode::Data` et `SyncMode::Barrier` passent par `F_BARRIERFSYNC`, et `SyncMode::Full` par `F_FULLFSYNC` ; si le volume ne supporte pas la commande correspondante, repli sur `fsync`. `fs_sync_dir` ouvre le répertoire avec `O_DIRECTORY` puis exécute `F_FULLFSYNC`.
- `file_alloc` arrondit d'abord `[off, off + len)` à `io_align` vers l'extérieur, puis réserve via `F_PREALLOCATE` et `F_PEOFPOSMODE` jusqu'à la fin cible, en demandant d'abord la contiguïté, puis en retentant sans contiguïté en cas d'échec ; si l'arrondi dépasse `i64::MAX`, l'intervalle d'origine est conservé pour tranchage par vérification de portée, une demande déjà hors bornes renvoie une entrée invalide, sans retour arrière.
- Un descripteur ouvert via `F_NOCACHE` ne transite pas par le cache unifié, les tampons de lecture/écriture et les intervalles de fichier doivent tomber sur les bordures `io_align` ; le côté tampon est garanti par `hio_buf::AlignedBuf`, `file_advise` commute la prélecture séquentielle via `F_RDAHEAD`, `Advise::DontNeed` renvoie directement.

### Build croisé non macOS

Sur les cibles non macOS, les modules pilote, réseau et fichiers ne sont pas compilés, le module `platform` n'existe pas non plus, le crate ne conserve qu'un module racine vide. L'espace de travail supérieur peut ainsi accomplir la compilation et les vérifications cross-platform sous Linux, Windows, etc.
