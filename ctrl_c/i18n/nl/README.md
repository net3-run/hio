# hio_ctrl_c

Terminalinterfaces, game-loops of renderprogramma's kunnen doorgaans niet halverwege een frame `.await`. Als het proces `Ctrl+C` ontvangt, wordt het halverwege de uitvoer onmiddellijk afgebroken en is er geen tijd meer om de terminaltoestand te herstellen.

`hio_ctrl_c` installeert een eenmalige signaalwaak voor de [hio](https://crates.io/crates/hio)-runtime en registreert `Ctrl+C` (en `SIGTERM` op Unix) in een vergrendelvrij slot dat over kernen kan worden gedeeld; applicatiecode pollt actief na afloop van elke frame.

Het doorgronden van het signaal vertraagt slechts het afsluitingstip; het sluit een afsluitverzoek niet af: nadat het signaal is gedetecteerd, beslist de aanroeper of de terminal wordt hersteld, de voortgang wordt opgeslagen of er direct wordt afgebroken.

## Gebruik

Zie de voorbeeldcode in [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Uitvoercommando: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Wacht op Ctrl+C en meldt het resultaat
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

`watch()` moet binnen de hio-runtime worden uitgevoerd. Een terugkeerwaarde van `false` betekent dat er momenteel geen runtime actief is; in dat geval blijft het standaardgedrag van het besturingssysteem ongewijzigd.

### Pollen in de frame-loop

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Teken een frame en controleer of er een onderbreking is ontvangen
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` voert slechts één acquire-lezing uit, doneert geen geheugen en vergrendelt niet; het kan per frame in de hotpath worden aangeroepen.

### Melding over kernen

`flag()` retourneert de onderliggende `hio::signal::ShutdownFlag`. De kloonsom is één referentietelling; dit kan aan andere uitvoeringskernen of blokkerende threads worden overgedragen voor polling.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Draai de flag door naar andere kernen die afsluiting moeten detecteren
  while !flag.hit() {
    // ...
  }
}
```

### Eénmalige opruiming vóór afsluiting

`watch_with` roept de closure aan bij het eerste signaal, wat geschikt is om de terminal te herstellen, de schijf te flushen of statistieken te printen; herhaalde signalen triggeren de closure niet opnieuw.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Terminal herstellen, voortgang opslaan
  }));
  // Hoofdsl
}
```

Wilt u ook naar Unix `SIGTERM` luisteren, dan gebruikt u `watch_shutdown` of `watch_shutdown_with`.

## Interface

### CtrlC

Kloonbaar slot en ingangspunt voor signaalbewaking.

- `CtrlC::new()`: Maakt een vrij slot aan zonder een signaalhandler te installeren.
- `watch()`: Installeert een `Ctrl+C`-waak in de huidige hio-runtime en geeft aan of de installatie is geslaagd.
- `watch_shutdown()`: Luistert additioneel naar Unix `SIGTERM`; op Windows wordt alleen naar `Ctrl+C` geluisterd.
- `hit()`: Geeft aan of het slot al door een signaal of handmatig verzoek is gezet.
- `set()`: Handmatig zetten van het slot; kan worden gebruikt voor testen, aangepaste toetsen of het doorsturen van andere afsluitbronnen.
- `flag()`: Kloon de onderliggende `ShutdownFlag` voor polling door andere kernen.

Elke aanroep van `watch` / `watch_shutdown` installeert een onafhankelijke waaktaak. De taak hoort bij de huidige runtime en blijft actief gedurende de levensduur van de runtime.

### watch_with en watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Installeert een waak in de huidige runtime en voert `on_signal` één keer uit bij het eerste signaal. De closure wordt in de signaaltaak uitgevoerd en mag niet blokkeren; voor asynchrone opruiming dient de applicatetaak via een kanaal te worden gewekt.

Een terugkeerwaarde van `false` betekent dat er momenteel geen hio-runtime actief is en de waak niet is geïnstalleerd.

## Relatie met hio::signal

Het slot hergebruikt de `hio::signal::ShutdownFlag` rechtstreeks; er is geen tweede set kanalen of vergrendelingen:

- `CtrlC` is slechts een dunne wrapper rond `ShutdownFlag` en zorgt er bij `watch` voor dat de runtime-driver van de huidige runtime wordt gevonden.
- De signaalbackend, deduplicatie en kruiskernwekking worden verstrekt door `hio::signal`; deze crate registreert geen enkele globale toestand.
- Ondersteunt Unix en Windows; andere targets geven een compileertijd-fout.
