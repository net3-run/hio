# hio_ctrl_c

Terminalinterfaces, spilkredsløkker og renderingsprogrammer kan normalt ikke `.await` midt i en ramme; når processen modtager `Ctrl+C`, dræbes den midt i outputtet, og terminalens tilstand rekker ikke at genoprettes.

`hio_ctrl_c` installerer en engangssignalobserver på [hio](https://crates.io/crates/hio)-kørselstidspunktet og logger `Ctrl+C` (samt `SIGTERM` på Unix) i en låsfri flag, som kan deles mellem kernet, hvor forretningskoden blot skal poller aktivt efter hver ramme er færdig.

Signalinterception udskyder kun afsluttningstidspunktet; den swaller ikke exit-forespørgsler: efter at signalet er opfattet bestemmer kaldesiden om terminalen skal genoprettes, fremskrift skal gemmes eller processen skal afsluttes direkte.

## Brug

Demo-kode findes i [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Kommandolinje: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Vent på Ctrl+C og rapportér resultatet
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

`watch()` skal køre inden for hio-kørselstidspunktet; `false` returneres hvis der aktuelt ikke er et kørselstidspunkt, hvorefter operativsystemets standardadfærd forbliver uændret.

### Polling i rammesløjfen

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Render en ramme og tjér, om der er modtaget en afbrydelse
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` udfører kun en acquire-læsning, allokerer ikke og låser ikke, og kan kaldes i varm stikprøve hver ramme.

### Mellemkerne-notificering

`flag()` returnerer den underliggende `hio::signal::ShutdownFlag`, hvor kopieringsomkostning er en referencetæller, og den kan overdrages til andre udførende kerne eller blokérerende tråde for polling.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Overdrag flag til andre kerne, der skal være opmærksomme på afslutning
  while !flag.hit() {
    // ...
  }
}
```

### Eksekver oprydning én gang før afslutning

`watch_with` kalder closure ved første signalmottagelse, egnet til at genoprette terminal, skrive til disk eller udskrive statistik; gentagne signaler triggerer ikke igen.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Genopret terminal, gem fremskrift
  }));
  // Hovedsløjfe
}
```

Ved behov for at også observere Unix `SIGTERM`, skal `watch_shutdown` eller `watch_shutdown_with` bruges i stedet.

## Grænseflade

### CtrlC

Kopierbar flag og observeringsindgang.

- `CtrlC::new()`: opretter et inaktivt flag, installerer ikke signalhåndterer.
- `watch()`: installerer `Ctrl+C`-observer på det aktuelle hio-kørselstidspunkt og returnerer, om installationen lykkedes.
- `watch_shutdown()`: observerer yderligere Unix `SIGTERM`, mens der på Windows kun observeres `Ctrl+C`.
- `hit()`: om flaget er blevet sat af et signal eller en manuel forespørgsel.
- `set()`: manuel indstilling, kan bruges til test, tilpassede tastekombinationer eller videresending af andre afslutningskilder.
- `flag()`: kopierer den underliggende `ShutdownFlag`, tilgængelig for andre kerne at poller.

Hvert kald af `watch` / `watch_shutdown` installerer en uafhængig observeropgave, som tilhører det aktuelle kørselstidspunkt og bevares i kørselstidspunktets levetid.

### watch_with og watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Installerer en observer på det aktuelle kørselstidspunkt og eksekverer `on_signal` én gang ved første signalmottagelse. Closuren køres i signaltasken og kan ikke blokere; ved behov for asynkron oprydning skal en kanal bruges til at vække forretningsopgaven.

`false` returneres hvis der aktuelt ikke er et hio-kørselstidspunkt, og observéreren ikke er installeret.

## Relation til hio::signal

Flag genbruger direkte `hio::signal::ShutdownFlag` uden en anden kanal eller lås:

- `CtrlC` er blot et tyndt wrapper af `ShutdownFlag`, som ved `watch` finder det aktuelle kørselstidspunkts driver.
- Signalebaser, deduplikering og mellemkerne-vækning leveres af `hio::signal`; dette crate registrerer ingen global tilstand.
- Understøtter Unix og Windows; andre mål giver en kompileringsfejl.
