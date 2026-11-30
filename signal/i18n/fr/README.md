[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Bibliothèque de hio pour l'écoute de signaux de processus, la recharge à chaud et l'arrêt propre, multiplateforme.

Au niveau inférieur, les différents systèmes d'exploitation fournissent un contrat de signaux unifié via `hio_trait::SignalDriver`. Au-dessus de ce niveau, `hio_signal` masque les différences de plateforme et offre des flux multi-signaux persistants, des attentes asynchrones one-shot, un flux de contrôle de service unifié `Control`, des drapeaux de recharge et d'arrêt sans verrouillage inter-threads, ainsi qu'une écoute de callback armée de manière synchrone.

Au niveau du contrat, la recharge et l'arrêt sont simplement deux ensembles de signaux mutuellement exclusifs : Unix utilise `SIGHUP` pour la recharge, Windows utilise l'événement de fermeture de la console pour l'arrêt. Un démon ne confond donc pas une fenêtre fermée avec une recharge à chaud, ni un signal de suspension avec un arrêt.

L'appel de `watch_with`, `ShutdownFlag::watch` ou `ReloadFlag::watch` achève l'enregistrement du gestionnaire de signaux du système d'exploitation de manière synchrone avant le retour. Si un signal arrive immédiatement après le retour, il est mis en file dans la file de la poignée par le backend et ne sera pas perdu pendant la fenêtre précédant le premier ordonnancement de la tâche asynchrone.

## Points de conception

- Compilation conditionnelle zéro plateforme : le paquet ne contient aucun `#[cfg]`, et est écrit uniformément en ciblant `SignalDriver` et `SignalSet`.
- Attente continue sans perte de signaux : `Signal` verrouille en permanence les signaux auxquels il est abonné durant sa durée de vie ; les événements arrivés entre deux appels `recv` sont retournés immédiatement à la prochaine attente.
- Flux de contrôle unifié : `Control` reçoit simultanément les signaux de recharge et d'arrêt avec un seul `recv`, et les résout en `ControlEvent` selon la catégorie du signal ; si un signal appartient aux deux ensembles, il est traité comme une recharge.
- Polling inter-threads sans verrouillage : `ShutdownFlag` utilise un état atomique d'un octet pour enregistrer l'arrêt et le `SignalKind` précis ; `ReloadFlag` utilise un compteur de génération strictement croissant permettant à plusieurs threads de maintenir chacun leur propre curseur pour détecter les recharges.
- Armement synchrone anti-rapport d'accès : l'ouverture de l'écoute backend précède le spawn de la tâche ; si le thread courant n'exécute pas l'exécuteur `hio_exec`, la poignée est libérée immédiatement et `SignalError::NoRuntime` est renvoyé.

## Organisation des fichiers

| Fichier             | Contenu                                                                             |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Aperçu au niveau paquet et export des symboles publics.                             |
| `src/error.rs`      | Définition de l'erreur `SignalError` et conversion vers `io::Error`.                |
| `src/signal.rs`     | Flux de signaux persistant `Signal`, attente asynchrone one-shot et flux de contrôle unifié `Control`. |
| `src/flag.rs`       | Drapeau d'arrêt `ShutdownFlag`, génération de recharge `ReloadFlag`, garde de tâche `SignalWatch` et écoute de callback. |
| `examples/watch.rs` | Démo exécutant le flux de contrôle unifié, le polling de génération de recharge et le drapeau d'arrêt sur un backend simulé. |

## Utilisation et interface

```rust
//! Exécute le flux de contrôle de service unifié sur un backend simulé déterministe : utilise une seule poignée [`Control`] pour acheminer les événements de recharge et d'arrêt,
//! suit la génération de recharge inter-threads via [`ReloadFlag`] et enregistre le signal d'arrêt avec [`ShutdownFlag`].

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// Délai maximal d'attente du thread de polling pour un signal de recharge.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Les deux drapeaux sont des états atomiques partagés ; les threads de travail peuvent poller la génération de recharge avec des curseurs indépendants, tandis que l'exécuteur conserve
  // les poignées d'écoute ; lire la génération initiale avant de démarrer les threads évite de manquer la première recharge si un thread démarre en retard.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // Une seule poignée de contrôle traite les deux types de signaux : à la recharge, on continue ; à l'arrêt, on sort.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // L'enregistrement des signaux est terminé de manière synchrone avant le premier await ; un signal arrivant immédiatement après le retour est mis en file par le backend et ne se perd pas.
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // Injecte les signaux un par un et fait avancer l'exécuteur entre deux injections pour que chaque livraison soit observée séparément.
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

La démo s'exécute sur un backend simulé déterministe et produit une sortie de la forme `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` est la génération observée par le thread de polling ; en attendant plus longtemps avant de voir la deuxième recharge, il peut s'agir de `Some(1)` ou `Some(2)`.

## Interface

### Flux de signaux persistant

`Signal<D>` fournit `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` et `close`.

- `open` vérifie strictement que l'ensemble est non vide et que tous les signaux sont pris en charge par le backend courant ; à défaut, il renvoie respectivement `SignalError::EmptySet` ou `SignalError::Unsupported`.
- `open_supported` calcule l'intersection entre l'ensemble demandé et les capacités du backend ; si l'intersection est vide, il renvoie `SignalError::Unsupported`. `shutdown` correspond à `SignalSet::TERM`, `shutdown_all` à `SignalSet::SHUTDOWN`, `reload` à `SignalSet::RELOAD`.

### Attente asynchrone one-shot

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` et `reload` arment la poignée pendant un unique `await` et la libèrent au retour ou à l'annulation. `wait_any` valide strictement l'ensemble en entrée ; les autres fonctions pratiques filtrent automatiquement vers le sous-ensemble pris en charge par la plateforme courante.

### Flux de contrôle de service unifié

`Control<D>` fusionne un ensemble de recharge et un ensemble d'arrêt dans une même poignée d'écoute.

- `open` utilise la combinaison par défaut : `SignalSet::SHUTDOWN` pour l'arrêt, `SignalSet::RELOAD` pour la recharge.
- `with_set` accepte deux ensembles personnalisés ; si l'union est vide, `SignalError::EmptySet` est renvoyé ; si le backend n'en prend aucun en charge, `SignalError::Unsupported` est renvoyé.
- `set` renvoie l'ensemble de signaux effectivement armé.
- `recv` attend le prochain événement et renvoie `ControlEvent::Reload` ou `ControlEvent::Shutdown(SignalKind)`. Si les ensembles ont une intersection, le signal concerné est traité comme une recharge ; les ensembles personnalisés doivent donc rester disjoints, sinon un signal d'arrêt serait rétrogradé en recharge.
- Une seule opération `recv` ne doit être en cours sur une même poignée ; le contrat d'exécution ne prévoit qu'un réveilleur par poignée.
- `close` libère la poignée d'écoute.

### Drapeaux d'arrêt et de recharge inter-threads

`ShutdownFlag` fournit `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, ainsi que `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` liés à l'exécuteur courant.

`ReloadFlag` est un compteur de génération monotone, offrant `new`, `epoch`, `trigger`, `changed`, `watch` et `watch_set`. `changed(&mut seen)` met à jour le curseur et renvoie `true` lorsque la génération avance ; chaque thread peut maintenir son propre curseur pour observer indépendamment la même recharge — plusieurs recharges arrivées entre deux pollings sont fusionnées en une seule observation, mais la valeur de génération n'est pas perdue.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` et `watch_control_with` renvoient un `SignalWatch`. `watch_control_with` déclenche un callback par `ControlEvent`, ce qui équivaut à ouvrir `Control` de manière synchrone puis à transmettre chaque événement. À sa destruction, `SignalWatch` détache la tâche tout en maintenant l'écoute active ; `cancel`, `abort` ou `is_finished` permettent de désarmer activement et de consulter l'état.

### Erreurs

`SignalError` distingue quatre états : `Io` transmet de manière transparente l'erreur système sous-jacente, `EmptySet` indique un ensemble de signaux vide, `Unsupported` indique que le backend ne prend pas en charge le signal demandé, `NoRuntime` indique que le thread courant ne dispose pas d'un contexte d'exécution `hio_exec` ; le trait `From<SignalError> for io::Error` est également implémenté.
