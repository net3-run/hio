# hio_ctrl_c

Les interfaces terminal, les boucles de jeu ou les programmes de rendu ne peuvent généralement pas effectuer un `.await` en pleine frame ; lorsque le processus reçoit un `Ctrl+C`, il est tué net en cours de sortie, sans laisser le temps de rétablir l'état du terminal.

`hio_ctrl_c` installe une écoute de signal unique pour le runtime [hio](https://crates.io/crates/hio), enregistreant `Ctrl+C` (ainsi que `SIGTERM` sous Unix) dans un latch sans verrou partageable entre cœurs ; le code applicatif n'a qu'à effectuer un polling volontaire en fin de chaque frame.

L'interception du signal ne fait que différer le moment de l'arrêt, sans avaler la demande de sortie : une fois le signal détecté, c'est l'appelant qui décide de restaurer le terminal, de sauvegarder la progression ou de quitter directement.

## Utilisation

Le code de démonstration se trouve dans [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Commande d'exécution : `cargo run -p hio_ctrl_c --example watch`

```rust
//! En attente de Ctrl+C et rapporte le résultat
//!
//! cargo run -p hio_ctrl_c --example watch

use std::time::Duration;

use hio::time::sleep;
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch(), "requires a running hio runtime");

  println!("Press Ctrl+C to exit");
  while !sig.hit() {
    sleep(Duration::from_millis(100)).await;
  }
  println!("Interrupted");
}
```

`watch()` doit s'exécuter au sein du runtime hio ; un retour de `false` signifie qu'aucun runtime n'est actif, auquel cas le comportement par défaut du système d'exploitation demeure inchangé.

### Polling dans la boucle de frames

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Dessine une frame, puis vérifie si une interruption a été reçue
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` ne réalise qu'une lecture acquire, sans allocation ni verrouillage ; il peut être appelé à chaque frame sur le chemin critique.

### Notification inter-cœurs

`flag()` retourne le `hio::signal::ShutdownFlag` sous-jacent ; le coût d'un clone est un simple incrément de référence, et il peut être confié à d'autres cœurs d'exécution ou à des threads bloquants pour le polling.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Transmet le flag à d'autres cœurs qui doivent détecter la sortie
  while !flag.hit() {
    // ...
  }
}
```

### Exécuter un nettoyage unique avant la sortie

`watch_with` invoque le closure à la première réception du signal, idéal pour restaurer le terminal, écrire sur disque ou afficher des statistiques ; les signaux répétés ne déclenchent pas un nouvel appel.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Restaure le terminal, sauvegarde la progression
  }));
  // Boucle principale
}
```

Si vous devez également écouter le `SIGTERM` sous Unix, utilisez plutôt `watch_shutdown` ou `watch_shutdown_with`.

## Interface

### CtrlC

Latch clonable et point d'entrée de l'écoute.

- `CtrlC::new()` : crée un latch inactif, sans installer de gestionnaire de signal.
- `watch()` : installe l'écoute `Ctrl+C` dans le runtime hio courant et renvoie un booléen indiquant si l'installation a réussi.
- `watch_shutdown()` : écoute en plus le `SIGTERM` sous Unix ; sous Windows, seule l'écoute `Ctrl+C` est active.
- `hit()` : indique si le latch a été armé par un signal ou une demande manuelle.
- `set()` : arme manuellement le latch, utile pour les tests, les touches personnalisées ou le relais d'autres sources de sortie.
- `flag()` : clone le `ShutdownFlag` sous-jacent, à destination du polling par d'autres cœurs.

Chaque appel à `watch` / `watch_shutdown` installe une tâche d'écoute indépendante, rattachée au runtime courant et maintenue durant tout le cycle de vie de ce runtime.

### watch_with et watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Installe l'écoute dans le runtime courant et exécute `on_signal` une seule fois à la première réception du signal. Le closure s'exécute dans la tâche de signal et ne doit pas bloquer ; pour un nettoyage asynchrone, il convient de réveiller la tâche applicative via un canal.

Un retour de `false` indique qu'aucun runtime hio n'est actif et que l'écoute n'a pas été installée.

## Relation avec hio::signal

Le latch réutilise directement `hio::signal::ShutdownFlag` ; il n'existe ni second canal ni second verrou :

- `CtrlC` n'est qu'un mince encapsulage de `ShutdownFlag`, chargé de localiser le driver du runtime courant lors de l'appel à `watch`.
- Le backend de signaux, la déduplication et la réveil inter-cœurs sont fournis par `hio::signal` ; ce crate n'enregistre aucun état global.
- Prend en charge Unix et Windows ; les autres cibles génèrent une erreur à la compilation.
