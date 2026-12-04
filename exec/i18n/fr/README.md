# hio_exec

Le noyau de planification mono-cœur de hio. Un thread du système d'exploitation monopolise un cœur d'exécution ; les tâches, la file de prêt, la roue temporelle et le pool de blocage lui appartiennent exclusivement. Le chemin critique de planification n'emploie ni verrou ni instruction atomique.

Il offre trois services aux couches supérieures : créer et réveiller des tâches, réveiller des tâches selon une échéance, et déléguer les appels bloquants à des threads hors-cœur. Les événements d'achèvement sont injectés par le pilote de l'appelant ; le même noyau peut ainsi tourner sous un pilote de plateforme réel comme sous un backend de test déterministe en mémoire pure.

## Évaluation des performances

${ ./bench.md }

## Caractéristiques principales

- Comptage de référence biaisé : l'en-tête de tâche de 56 octets utilise un compteur simple dans le thread propriétaire ; seuls les réveilleurs clonés inter-cœurs passent par le comptage distant. Réveil local, clonage et libération sont de simples lectures/écritures.
- Slots de tâches paginés : cinq classes de taille de 128 à 2048 octets, alignées sur 16 octets, découpées à partir de pages de 16 Ko. Chaque cœur met en cache les blocs libres ; le chemin critique de création et d'achèvement n'émet pas d'instruction atomique, et l'adresse reste stable pendant la durée de vie de la tâche. Lorsque tous les blocs d'une page entière sont restitués, la page est rendue directement à l'allocationnaire global. Une classe de taille inutilisée pendant un battement 1 Hz complet voit également ses blocs en cache retournés à la page, si bien qu'un cœur au repos ne retient pas la mémoire indûment. Les futures dont l'alignement excède 16 octets basculent vers une allocation indépendante sur le tas.
- Réveil de racine sans atomique : le réveilleur de la future racine de `block_on` place son compteur de référence et son bit de réveil dans des unités ordinaires du thread propriétaire ; les réveils locaux, les clonages et les libérations n'émettent aucune instruction atomique. Seuls les réveilleurs clonés vers un autre thread passent en référence forte et notifient la boucle via un champ atomique. Le réveil inter-cœurs s'émet par un slot de crochet sans verrou, éliminant le verrouillage par réveil. Au signal d'arrêt, on attend d'abord l'achèvement des signaux inter-cœurs en cours, puis on convertit les références locales restantes en compteurs de références fortes ; le dernier thread à libérer un réveilleur en retard le réclame.
- Boucle d'entrée unique : l'exécuteur ne fait qu'une seule entrée de contexte par tour ; les billets de réveil, l'avancement temporel et l'exécution des tâches partagent le même état d'entrée. Un tour sans minuteur échantillonne paresseusement l'horloge de récupération tous les 64 tours ; les boucles au repos ou purement locales n'appellent plus l'horloge à chaque tour.
- Épines adaptatives pilotées par réveil distant : le budget d'attente ne se réinitialise à `SHORT_SPIN_CNT` que lorsqu'un billet a véritablement fait un aller-retour inter-cœurs ou que la future racine a observé un réveil distant ; à chaque épine, l'absence de travail divise le budget par deux. Une boucle I/O mono-cœur pure effectue donc zéro épine avant l'attente noyau, et peut saisir le réveil suivant immédiatement après une rafale d'un producteur distant.
- Tâches sans référence : une tâche dérivée via le contexte du cœur n'enregistre que le numéro de contexte, le pointeur de boîte de réception et la génération ; la création et la libération économisent chacune un incrément du compteur de référence. Les billets inter-cœurs atterrissent directement dans cette boîte de réception, sans balayage de l'annuaire global. La boîte de réception est réutilisée par génération ; les billets expirés sont retournés à l'émetteur, de sorte qu'un réveilleur en retard n'écrit pas dans un nouveau contexte.
- File prête à allocation nulle : un anneau fixe de 2 Ko réside en L1, complété par un slot de dernier réveil et une liste intrusive de débordement réutilisant les champs de l'en-tête de tâche. Une fois le pic passé, la file retrouve son empreinte fixe.
- Minuterie en temps constant : une roue temporelle à bitmaps sur quatre niveaux, 64 slots, occupe 4 Ko au total. Le prochain délai se détermine en une seule passe par rotation du bitmap et comptage des zéros de fin ; les slots vides sont tous sautés. `with_tick_ns` permet de régler la graduation à 250 µs ou 500 µs ; la disposition à quatre niveaux de 64 slots et l'empreinte de 4 Ko restent inchangées, mais la durée représentable sur la roue entière se réduit proportionnellement. Les délais inférieurs à une graduation passent par une voie rapide en nanosecondes exactes ; tant que le délai n'est pas expiré, la liste chaînée reste intacte. Lors d'un saut de cascade, la liste d'expiration est redistribuée par lots, en maintenant le FIFO au sein d'un même slot. L'annulation par lots ne recalcule qu'une fois, après l'enlèvement de la valeur minimale courante, évitant un re-balayage élément par élément.
- Planification pondérée par groupes : les groupes de planification auxiliaires sont arbitrés par la durée d'exécution virtuelle minimale pondérée. La conversion de part utilise désormais un inverse en virgule fixe précalculé : une multiplication-accumulation et un décalage à droite suffisent pour la facturation, éliminant la division entière. La facturation échantillonne l'horloge monotone toutes les 8 tâches et impute par tâche la moyenne du lot, ce qui préserve la rétroaction de part tout en réduisant les appels d'horloge. Un cœur n'ayant jamais utilisé de groupe auxiliaire saute entièrement la réinitialisation au repos.
- Récupération de mémoire au repos : un crochet de récupération à 1 Hz avance avec la boucle, permettant à la table de slots, au pool de tampons ou au pilote de restituer la mémoire physique inoccupée sans tâche périodique dédiée. Le crochet réside dans une table de slots dense avec génération ; l'enregistrement et le contrôle de vivacité sont en temps constant. La capture du battement réutilise le même tampon, plus aucune allocation en régime stationnaire. Les classes de taille libres de la table de slots de tâches sont aussi suspendues à ce battement ; le temps de la prochaine récupération n'est inclus dans la limite d'attente que si des blocs en cache existent effectivement.
- Pool de blocage à démarrage paresseux : le premier thread de travail n'est créé qu'au premier blocage ; après le délai d'inactivité, le thread sort de lui-même. Un cœur n'ayant pas utilisé le blocage ne laisse aucun thread résiduel. Le résultat est renvoyé via un canal monovalent sans verrou ; le côté attente pollue sans verrou, et l'annulation comme la fermeture du pool se résolvent en erreurs explicites.
- Fermeture ordonnée : l'exécuteur ferme d'abord le réveil racine, annule les tâches actives, vide la roue à minuterie, rejoint les threads de travail, puis libère le pilote en dernier. Un réveil tardif ne trouvera que des signaux déjà fermés.
- `no_std` + `alloc` en double voie : la fonctionnalité par défaut `std` fournit l'horloge système, le pool de threads de blocage et la conversion des erreurs de la bibliothèque standard. Avec les fonctionnalités par défaut désactivées, le noyau de planification, la roue temporelle et la boîte de réception de billets se compilent intégralement ; l'état local est porté par une interface de slot unifiée. Sur plateforme bare-metal, `register_bare_tls_hook` enregistre un rappel « numéro du cœur courant + pointeur de slot par cœur » ; en l'absence d'enregistrement, le slot statique intégré du cœur 0 sert de repli.

## Organisation des fichiers

| Fichier                 | Contenu                                                                                                     |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Vue d'ensemble du paquet et exportation des interfaces publiques.                                           |
| `src/task/`             | En-têtes de tâches, comptage de référence biaisé, machines à états et poignées de tâches brutes.       |
| `src/slab.rs`           | Cache par cœur de slots de tâches par classe de taille, découpage par pages de 16 Ko et récupération au niveau page.  |
| `src/tls.rs`            | Slot unifié d'état local par cœur, localité de thread hôte et rappel de slot bare-metal.   |
| `src/cold_mutex.rs`     | Exclusion de chemin froid : `Mutex` hôte ou spinlock mono-octet en bare-metal.      |
| `src/portable.rs`       | Convergence de la panique, terminaison en cas de dépassement du compteur de référence et repli de cession.             |
| `src/waker.rs`          | Table de réveil à double passe, réveilleurs empruntés et boîte de réception inter-cœurs pour tickets.       |
| `src/queue/`            | Anneau de prêt, liste chaînée de débordement, budgets coopératifs et contextes de cœurs.             |
| `src/timer/`            | Roue à temps, primitives de sommeil et d'expiration, planification périodique et crochets de réclamation.       |
| `src/blocking.rs`       | Pool de threads de blocage à création à la demande et sortie au repos (`std` uniquement).       |
| `src/exec/`             | Boucle de l'exécuteur, horloge système et séquence d'arrêt.                   |
| `src/join.rs`           | Poignées de jointure de tâches et extensions de résultat.                                                   |
| `src/comb.rs`           | `join`, `try_join`, `select` et `Either` sans allocation. |
| `src/error.rs`          | Causes d'échec de tâche.                                                                                    |
| `examples/exec_loop.rs` | Démo complète : tâches dérivées, cession, minuterie, blocage et nettoyage à la fermeture.                   |

## Utilisation et interfaces

```rust
//! Pilote un `Executor` sur un backend mock déterministe : dérivation de tâches,
//! cession coopérative, attente de sleep, interval et timeout, offload d'une
//! closure bloquante, montage d'un crochet de récupération 1 Hz, et démonstration
//! de l'annulation des tâches en arrière-plan lors de la destruction de l'exécuteur.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Comptabilise le nombre de battements de récupération reçus.
struct TickHook {
  /// Nombre de battements reçus.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Positionne un indicateur lorsque la future qui le détient est abandonnée.
struct DropProbe {
  /// Indicateur partagé avec le thread principal.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Valeur collectée pour la démonstration.
struct Summary {
  /// Sortie de la tâche dérivée, lue via `JoinResultExt`.
  joined: u32,
  /// Sortie d'une tâche dérivée via l'entrée libre.
  nested: u32,
  /// Sortie de la closure bloquante offloadée.
  offloaded: u32,
  /// Nombre de battements de récupération reçus pendant le sommeil de la future racine.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // La tâche dérivée cède trois fois avant de produire sa valeur.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // L'entrée libre pointe vers le contexte dans lequel le thread entre.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // La closure bloquante s'exécute hors cœur et renvoie le résultat via la boucle.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Un battement par cycle, fourni par la même roue temporelle de 4 Ko.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Le sleep interne dépasse le délai d'expiration ; la course dépasse donc d'abord le timeout.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // La tâche annulée signale l'annulation plutôt qu'une valeur de retour.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Une fois l'horloge simulée franchie d'un intervalle, le crochet 1 Hz se déclenche.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // La tâche en arrière-plan est en attente ici ; l'abandon de l'exécuteur l'annule.
    // La sonde est capturée par la future ; même une tâche non polluée l'abandonnera donc.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

Voir la démo complète dans `examples/exec_loop.rs`, exécutée sur un backend de test déterministe.

## Interfaces

### Exécuteur

`Executor<D, C = SystemClock>` est un alias de `ExecutorWithClock<D, C>` sous `std`, associant un contexte de cœur à un pilote ; en bare-metal, l'absence d'horloge système impose à `Executor<D, C>` de préciser explicitement le type d'horloge. Une seule structure générique porte les deux variantes, et l'ordre de boucle et de fermeture n'est écrit qu'une fois.

- `new`, `with_driver_clock`, `with_clock` : construction respectivement avec l'horloge système, l'horloge du pilote lui-même ou n'importe quelle horloge ; `new` n'est disponible que sous `std`.
- `driver`, `ctx`, `local_wake`, `enter` : récupérer le pilote, le contexte de cœur, la poignée de réveil en boucle, ou entrer dans le contexte.
- `spawn`, `spawn_blocking`, `set_blocking_cfg` : dérivation de tâche, soumission d'une closure bloquante, et configuration du pool avant sa création ; les deux derniers n'existent que sous `std`.
- `set_poll_budget`, `poll_budget` : installation ou lecture du budget de polling ; `PollBudget` distingue le budget de tâches coopératives et le budget de busy-polling en espace utilisateur. `from_mode` mappe `PollMode::BusyPoll` vers une fenêtre de spin n'excédant pas 50 µs ; les autres stratégies d'attente conservent le budget d'interruption.
- `register_reclaim`, `unregister_reclaim` : ajouter ou retirer un hook de récupération à 1 Hz.
- `block_on` : pilote la future racine. Chaque tour commence par purger les billets inter-cœurs, avancer la roue temporelle et le battement de récupération, puis exécuter un cycle de budget coopératif. Le chemin rapide mono-cœur entre directement dans le tour suivant si la file locale, les billets en attente ou le réveil de racine contient encore du travail ; l'attente ne se déclenche que lorsque les trois sont vides. Sans minuteur et avec `has_dirty_reclaim()` du pilote faux, on passe `None` pour un blocage infini ; sinon l'attente est bornée par le délai d'expiration le plus proche. Le test de file locale vide ne lit que le compteur de longueur, sans balayage de l'anneau de prêt. Un tour où la roue temporelle a ni délai ni crochet de récupération et le pilote est non sale saute la lecture d'horloge ; la valeur reste à sa dernière position d'avancement. Les délais relatifs et battements périodiques montés ensuite rafraîchissent d'abord cette valeur via l'horloge avant de la résoudre en temps absolu. La réentrance dans la future pilotant elle-même lève directement une erreur.
- Implémente `Clock` et `LocalSpawn` ; la destruction ferme les signaux, annule les tâches, rejoint les threads de travail puis libère le pilote, dans un ordre fixe.

`SystemClock` prend `Instant` comme origine ; la lecture est en nanos monotones, excluant le temps de veille du système. Disponible uniquement sous `std`. En bare-metal, l'appelant fournit son propre `Clock` via `with_clock`.

### Contexte de cœur et tâches

`CoreContext` détient la file de tâches prêtes, la table des tâches actives, la roue à minuterie, la boîte de réception inter-cœurs et le pool de blocage.

- `new`, `with_now_ns` : création depuis zéro ou à partir d'une lecture donnée.
- `enter` : entre dans le contexte jusqu'à la destruction de la garde ; `spawn` dérive une tâche.
- `drive_budget`, `drive_until_idle`, `drain_remote` : exécuter un tour de budget coopératif, courir jusqu'à l'inactivité, ou ne traiter que les tickets distants.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor` : avancement et interrogation de la frise temporelle ; `next_deadline_ns` lit une mise en cache actualisée à chaque montage, retrait et avancement, sans emprunter la roue temporelle pour la requête.
- `next_slab_reclaim_ns` : prochain battement 1 Hz de récupération des slots de tâches au repos, renvoyé uniquement si des blocs en cache existent.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `ready`, `wake_sink`, `shutdown_active` ; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` n'existent que sous `std`.

`ReadyQueue` est une file de prêt sans allocation, accessible via `CoreContext::ready` ; elle est construite à partir de `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` et une interrogation de longueur. `drive_budget` renvoie `DriveStat { polled, has_more }`. La forme fixe est décrite par les constantes `L1_RING_CAP`, `LIFO_STREAK_MAX` et `COOP_BUDGET`.

`spawn_local` et `try_spawn_local` dérivent une tâche vers le contexte actuellement entré ; `yield_now` cède une fois et délègue le réordonnancement à l'extrémité FIFO. `RawTask` fournit la planification, l'annulation, le réveil et l'association au niveau tâche. `TaskSched` est le contrat de planificateur porté par la tâche ; `TaskHdr` est l'en-tête de tâche de 56 octets fixes ; `current_owner_id` renvoie l'identifiant de propriétaire du thread courant.

La tâche de jonction attendant `JoinHandle<T>` est insérée à l'extrémité FIFO par notification d'achèvement plutôt qu'au slot de réveil le plus récent : les tâches du même niveau venant d'achever se terminent généralement dans le même tour, et exécuter d'abord le côté jonction ne ferait que le bloquer à nouveau. `JoinHandle<T>` implémente `Future<Output = ExecResult<T>>` ; sous `std`, cet alias est `io::Result<T>`, en bare-metal il s'agit de `hio_trait::IoResult<T>` indépendant de l'allocation. Les méthodes `is_finished`, `cancel`, `detach` et `abort` sont fournies. `JoinResultExt` expose `exec_error`, `is_cancelled`, `is_panicked` et `unwrap_or_cancel` sur le résultat, permettant de traiter différemment l'annulation et la panique.

### Minuterie

`TimerWheel` est une roue temporelle à bitmaps sur quatre niveaux. `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` couvrent le montage, le retrait, l'avancement et la requête. `SLOT_CNT`, `WHEEL_SPAN` et `NS_PER_TICK` décrivent les slots fixes et la graduation par défaut ; `tick_ns` et `span_ns` rapportent la graduation active et la durée maximale représentable. `WHEEL_SPAN` est toujours exprimé en graduations (2²⁴ battements), d'où `span_ns = WHEEL_SPAN × tick_ns` : par défaut 1 ms ≈ 4,7 h, 250 µs ≈ 70 min, 125 µs ≈ 35 min.

`sleep` et `sleep_until` renvoient un `Sleep` intégrant un `TimerNode` par valeur, sans allocation ; le nœud est initialisé in situ au premier polling. Un `Timeout` dont la future interne est déjà prête et qui n'est jamais pollué n'écrit que la description du délai d'expiration sans construire le nœud ; `node` renvoie `None` avant son premier polling. `timeout` et `timeout_at` renvoient `Timeout<F>`, un dépassement signalant `Elapsed` ; `interval` renvoie `Interval`, et `tick` avance par cycle en sautant les battements accumulés. `Deadline` accepte un `Instant` (uniquement `std`) ou une valeur en nanos.

`register_reclaim`, `try_register_reclaim` et `unregister_reclaim` gèrent les hooks de réclamation à 1 Hz qui entrent dans le contexte, avec une période de `RECLAIM_INTERVAL_NS` ; l'enregistrement retourne un `ReclaimId` doté d'une génération ; `TimerStat { fired, reclaimed }` rapporte le nombre de nœuds déclenchés et le nombre de hooks exécutés lors d'un tick.

`WeakReclaim<T>` dégrade `Rc<T>` en référence faible avant l'enregistrement ; le battement de réclamation n'allonge pas la durée de vie du propriétaire : chaque battement ne tente la promotion qu'une seule fois, si le propriétaire est libéré, l'opération est un no-op, `is_alive` et `has_reclaim` renvoient tous deux `false`, et la boucle en veille s'immobilise indéfiniment en conséquence. `new` encapsule le propriétaire, `is_alive` vérifie directement sa vivacité.

### Pool de blocage

Le pool de blocage est entièrement sous la fonctionnalité `std`. `BlockingPool` ne crée son premier thread de travail qu'au premier `spawn` ; un thread inactif au-delà de `idle_timeout` se termine de lui-même.

- `new(cfg)` et `with_wake(cfg, wake)` : créent le pool selon la configuration ; le second est accompagné d'une source de réveil de boucle.
- `spawn` : soumet le clôturant et renvoie `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown` : consulter les compteurs ou fermer le pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }` : plafond par défaut `DEFAULT_MAX_THREAD`, inactivité par défaut `DEFAULT_IDLE_TIMEOUT` ; `worker_init` est un crochet exécuté une fois par thread de travail avant sa première tâche, par défaut un no-op. La plateforme peut l'utiliser pour lier à un cœur efficace énergétiquement ou configurer la QoS en arrière-plan.
- `BlockingHandle` implémente `Future<Output = io::Result<R>>` et offre `is_finished`, `cancel` et `abort` ; le fait de supprimer la poignée annule la tâche.
- `spawn_blocking` et `try_spawn_blocking` : soumettent un clôturant au contexte courant.

### Réveil inter-cœurs et erreurs

`WakeDrainQueue` est la boîte aux lettres de tickets côté thread propriétaire ; `set_remote_wake` installe la source de réveil de boucle ; `WakeReturn` est le gestionnaire de producteur remis au thread distant.

La boîte de réception de chaque contexte de cœur est inscrite au registre fragmenté par thread propriétaire et identifiant de contexte ; la poignée de producteur n'est résolue par identifiant qu'au retour des tickets. L'inscription n'est retirée qu'à la fermeture de la boîte ; un ticket tardif est libré sur place par l'émetteur.

`ExecError` distingue l'annulation de tâche, la panique de tâche, l'absence d'exécuteur et un exécuteur déjà fermé. Sous `std`, il se convertit en `std::io::Error` ; en bare-metal, en `hio_trait::IoError`, la cause précise étant encodée dans le champ de code système brut. `JoinResultExt` permet ainsi toujours de distinguer annulation et panique. `TaskWakeRef` reste un pointeur de 8 octets sans atomique, `TaskHdr` reste de 56 octets ; les deux sont verrouillés par `assert_size!` à la compilation.

## Détails de l'évaluation des performances

${ ./bench/detail.md }
