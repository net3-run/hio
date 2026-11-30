[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Noyau de planification mono-cœur de hio. Un thread du système d'exploitation monopolise un cœur d'exécution ; tâches, file prête, roue à minuterie et pool de blocage appartiennent tous à ce thread. Le chemin critique de la planification n'emploie ni verrous, ni instructions atomiques.

Il offre trois services aux couches supérieures : créer et réveiller des tâches, réveiller des tâches selon une échéance, et déléguer les appels bloquants à des threads hors-cœur. Les événements d'achèvement sont injectés par le pilote de l'appelant ; le même noyau peut ainsi tourner sous un pilote de plateforme réel comme sous un backend de test déterministe en mémoire pure.

## Caractéristiques principales

- Comptage de référence biaisé : l'en-tête de tâche de 56 octets utilise un compteur simple dans le thread propriétaire ; seuls les réveilleurs clonés inter-cœurs passent par le comptage distant. Réveil local, clonage et libération sont de simples lectures/écritures.
- Les tâches ne détiennent pas de référence : une tâche issue du contexte de cœur n'enregistre que le thread propriétaire et l'identifiant de contexte, économisant un incrément et un décrément de comptage. La boîte de réception n'est résolue par identifiant qu'au retour des tickets.
- File prête à allocation nulle : un anneau fixe de 2 Ko réside en L1, complété par un slot de dernier réveil et une liste intrusive de débordement réutilisant les champs de l'en-tête de tâche. Une fois le pic passé, la file retrouve son empreinte fixe.
- Minuterie en temps constant : quatre niveaux de roues à minuterie bitmap de 64 slots, 4 Ko au total. La prochaine échéance se déduit en une seule passe par rotation de bitmap et comptage des zéros de fin ; les slots vides sont tous ignorés.
- Récupération de mémoire inerte : des hooks de récupération à 1 Hz avancent avec la boucle ; tables de slots, pools de tampons ou pilotes peuvent ainsi restituer la mémoire physique libre, sans tâche de minuterie dédiée.
- Pool de blocage à démarrage différé : le premier thread de travail n'est créé qu'à la première tâche bloquante ; les threads se terminent d'eux-mêmes après le délai d'inactivité. Les cœurs qui n'exploitent pas le blocage ne laissent aucun thread résiduel.
- Fermeture ordonnée : l'exécuteur ferme d'abord le réveil racine, annule les tâches actives, vide la roue à minuterie, rejoint les threads de travail, puis libère le pilote en dernier. Un réveil tardif ne trouvera que des signaux déjà fermés.

## Organisation des fichiers

| Fichier                 | Contenu                                                                                                     |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Vue d'ensemble du paquet et exportation des interfaces publiques.                                           |
| `src/task.rs`           | En-tête de tâche, comptage de référence biaisé, machine à états et poignées brutes de tâche.                |
| `src/waker.rs`          | Table de réveil à double passe, réveilleurs empruntés et boîte de réception inter-cœurs pour tickets.       |
| `src/queue.rs`          | Anneau de tâches prêtes, liste de débordement, budget coopératif et contexte de cœur.                       |
| `src/timer.rs`          | Roue à minuterie, primitives de sommeil et d'expiration, temporisation périodique et hooks de récupération. |
| `src/blocking.rs`       | Pool de threads de blocage créé à la demande, auto-extinction en inactivité.                                |
| `src/exec.rs`           | Boucle de l'exécuteur, horloge système et séquence de fermeture.                                            |
| `src/join.rs`           | Poignées de jointure de tâches et extensions de résultat.                                                   |
| `src/error.rs`          | Causes d'échec de tâche.                                                                                    |
| `examples/exec_loop.rs` | Démo complète : tâches dérivées, cession, minuterie, blocage et nettoyage à la fermeture.                   |

## Utilisation et interfaces

```rust
//! Drives one `Executor` on the deterministic mock backend: spawns tasks,
//! yields cooperatively, waits on a sleep, an interval and a timeout, offloads
//! a blocking closure, arms the 1 Hz reclaim hook and shows that a background
//! task is cancelled when the executor drops.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Counts the reclaim ticks it receives.
struct TickHook {
  /// Number of offered ticks.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Sets a flag when the future holding it is dropped.
struct DropProbe {
  /// Flag shared with the main thread.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Values collected by the demonstration.
struct Summary {
  /// Output of a spawned task, read through `JoinResultExt`.
  joined: u32,
  /// Output of a task spawned through the free entry point.
  nested: u32,
  /// Output of the offloaded blocking closure.
  offloaded: u32,
  /// Reclaim ticks received while the root future slept.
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
    // A spawned task yields three times before it produces a value.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // The free entry point targets the context entered on this thread.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // A blocking closure runs off core and reports back through the loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // One tick per period, served by the same 4 KB wheel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // The inner sleep outlives the deadline, so the race expires first.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // A cancelled task reports the cancellation instead of a value.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // The 1 Hz hook fires once the simulated clock passes one interval.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // A background task stays parked here; dropping the executor cancels it.
    // The probe is captured by the future, so an unpolled task still drops it.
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

`Executor<D, C = SystemClock>` associe un contexte de cœur à un pilote.

- `new`, `with_driver_clock`, `with_clock` : construction respectivement avec l'horloge système, l'horloge propre au pilote ou une horloge arbitraire.
- `driver`, `ctx`, `local_wake`, `enter` : récupérer le pilote, le contexte de cœur, la poignée de réveil en boucle, ou entrer dans le contexte.
- `spawn`, `spawn_blocking`, `set_blocking_cfg` : dériver une tâche, soumettre un clôturant bloquant, configurer le pool avant sa création.
- `register_reclaim`, `unregister_reclaim` : ajouter ou retirer un hook de récupération à 1 Hz.
- `block_on` : pilote le future racine. Chaque tour commence par vider les billets inter-cœurs, fait avancer la roue temporelle et le tick de réclamation, puis exécute un cycle de budget coopératif ; le chemin rapide mono-cœur entre directement dans le tour suivant si la file locale, les billets en attente ou le réveil racine comportent encore du travail, et n'attend que si les trois sont vides. Sans temporisation et lorsque `has_dirty_reclaim()` du pilote est faux, on passe `None` pour un blocage infini ; sinon, on effectue une attente bornée selon l'échéance la plus proche. Le test de vide de la file locale ne lit que le compteur de longueur, sans parcourir l'anneau de prêts. La réentrée dans un future piloté par soi-même provoque une erreur immédiate.
- Implémente `Clock` et `LocalSpawn` ; la destruction ferme les signaux, annule les tâches, rejoint les threads de travail puis libère le pilote, dans un ordre fixe.

`SystemClock` prend `Instant` comme origine ; ses lectures sont en nanosecondes monotones, excluant les périodes de veille du système.

### Contexte de cœur et tâches

`CoreContext` détient la file de tâches prêtes, la table des tâches actives, la roue à minuterie, la boîte de réception inter-cœurs et le pool de blocage.

- `new`, `with_now_ns` : création depuis zéro ou à partir d'une lecture donnée.
- `enter` : entre dans le contexte jusqu'à la destruction de la garde ; `spawn` dérive une tâche.
- `drive_budget`, `drive_until_idle`, `drain_remote` : exécuter un tour de budget coopératif, courir jusqu'à l'inactivité, ou ne traiter que les tickets distants.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor` : avancer et interroger la frise temporelle.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` est la file prête à allocation nulle, offrant `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` et une interrogation de longueur ; `drive_budget` renvoie `DriveStat { polled, has_more }`. L'empreinte fixe est décrite par les constantes `L1_RING_CAP`, `LIFO_STREAK_MAX` et `COOP_BUDGET`.

`spawn_local` et `try_spawn_local` dérivent une tâche dans le contexte courant, `yield_now` cède une fois et renvoie la réinsertion au bout FIFO. `RawTask` et `LocalWakeHandle` fournissent planification, annulation, réveil et jointure au niveau tâche ; `TaskSched` est le contrat de planificateur porté par la tâche, `TaskHdr` est l'en-tête de tâche fixe de 56 octets, `current_owner_id` renvoie l'identifiant propriétaire du thread courant.

`JoinHandle<T>` implémente `Future<Output = io::Result<T>>` et offre `is_finished`, `cancel`, `detach` et `abort`. `JoinResultExt` fournit sur le résultat `exec_error`, `is_cancelled`, `is_panicked` et `unwrap_or_cancel`, permettant de distinguer et traiter séparément l'annulation et la panique.

### Minuterie

`TimerWheel` est une roue à minuterie bitmap à quatre niveaux ; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration` et `next_deadline_ns` couvrent l'armement, le désarmement, l'avancement et l'interrogation. `TOTAL_SLOT`, `WHEEL_SPAN` et `NS_PER_TICK` décrivent son pas fixe.

`sleep` et `sleep_until` renvoient un `Sleep` englobant un `TimerNode`, sans allouer de mémoire ; `timeout` et `timeout_at` renvoient `Timeout<F>`, signalant `Elapsed` en cas d'expiration ; `interval` renvoie `Interval`, et `tick` avance à chaque période en ignorant les battements accumulés. `Deadline` accepte un `Instant` ou une lecture en nanosecondes.

`register_reclaim`, `try_register_reclaim` et `unregister_reclaim` gèrent les hooks de récupération à 1 Hz dans le contexte, période `RECLAIM_INTERVAL_NS` ; `TimerStat { fired, reclaimed }` rapporte le nombre de nœuds déclenchés et le nombre de hooks exécutés lors d'un avancement.

### Pool de blocage

`BlockingPool` ne crée son premier thread de travail qu'au premier `spawn` ; les threads inactifs au-delà de `idle_timeout` se terminent d'eux-mêmes.

- `new`, `with_wake` : création sans source de réveil en boucle ou avec.
- `spawn` : soumet le clôturant et renvoie `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown` : consulter les compteurs ou fermer le pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size }` : plafond par défaut `DEFAULT_MAX_THREAD`, inactivité par défaut `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` implémente `Future<Output = io::Result<R>>` et offre `is_finished`, `cancel` et `abort` ; le fait de supprimer la poignée annule la tâche.
- `spawn_blocking` et `try_spawn_blocking` : soumettent un clôturant au contexte courant.

### Réveil inter-cœurs et erreurs

`WakeDrainQueue` est la boîte de réception côté thread propriétaire ; `set_remote_wake` installe la source de réveil en boucle ; `WakeReturn` est la poignée de producteur remise au thread distant ; `WakerRef` est un réveilleur emprunté qui n'augmente pas le comptage.

La boîte de réception de chaque contexte de cœur est inscrite au registre fragmenté par thread propriétaire et identifiant de contexte ; la poignée de producteur n'est résolue par identifiant qu'au retour des tickets. L'inscription n'est retirée qu'à la fermeture de la boîte ; un ticket tardif est libré sur place par l'émetteur.

`ExecError` distingue l'annulation de tâche, la panique de tâche, l'absence d'exécuteur et l'exécuteur déjà fermé, et est convertible en `std::io::Error`.
