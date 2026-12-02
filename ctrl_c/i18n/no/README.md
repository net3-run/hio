# hio_ctrl_c

Terminalgrensesnitt, spillløkker eller renderingsprogrammer kan vanligvis ikke `.await` midt i en ramme. Når prosessen mottar `Ctrl+C` blir den drept midt i utskriften, og terminaltilstanden riker ikke gjenopprettes.

`hio_ctrl_c` installerer en engangs signallytter for [hio](https://crates.io/crates/hio)-runtime og registrerer `Ctrl+C` (samt `SIGTERM` på Unix) i en låsfri latching som kan deles mellom kjerner. Forretningskoden behøver bare å pollere aktivt ved slutten av hver ramme.

Signalfangst utsetter bare avslutningstidspunktet; den svelger ikke avslutningsforespørselen. Når signalet er oppdaget, bestemmer kalleren om terminalen skal gjenopprettes, fremskrittet skal lagres eller programmet skal avsluttes direkte.

## Bruk

Eksempelkoden finnes i [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Kjørekommando: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Venter på Ctrl+C og rapporterer resultatet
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

`watch()` må kjøres innenfor en hio-runtime. En returverdi på `false` indikerer at det ikke finnes noen runtime, og da beholdes operativsystemets standardatferd uendret.

### Polling i rammesløyfe

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Tegne én ramme, deretter sjekke om avbrott er mottatt
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` utfører bare én acquire-lesing, allokerer ikke og bruker ingen lås; kan kalles i hver ramme på varm sti.

### Kjernetverv

`flag()` returnerer den underliggende `hio::signal::ShutdownFlag`. Kloningskostnaden er én referanseantalloperasjon og kan overleveres til andre utførelseskjerner eller blokkerende tråder for polling.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Overlever flag til andre kjerner som trenger å oppfatte avslutting
  while !flag.hit() {
    // ...
  }
}
```

### Engangsrydding før avslutting

`watch_with` kaller lukkingsfunksjonen ved første signalopptak. Passer for å gjenopprette terminalen, skrive til disk eller skrive ut statistikk. Gjente signaler triger ikke på nytt.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Gjenopprette terminalen, lagre fremskritt
  }));
  // Hovedløkke
}
```

For å samtidig lytte til Unix `SIGTERM`, bruk i stedet `watch_shutdown` eller `watch_shutdown_with`.

## Grensesnitt

### CtrlC

Klonbare latching og lytting inngangspunkt.

- `CtrlC::new()`: Oppretter en tom latching, installerer ingen signalløkke.
- `watch()`: Installerer `Ctrl+C`-lytter i gjeldende hio-runtime og returnerer om installasjonen var vellykket.
- `watch_shutdown()`: Lytter også til Unix `SIGTERM`. På Windows lyses bare `Ctrl+C`.
- `hit()`: Om latchingen har blitt satt av et signal eller en manuell forespørsel.
- `set()`: Manuelt sette, kan brukes til testing, egendefinerte taster eller videresending av andre avslutningskilder.
- `flag()`: Klone den underliggende `ShutdownFlag` for polling av andre kjerner.

Hvert kall til `watch` / `watch_shutdown` installerer et uavhengig lyttingoppdrag. Oppdraget tilhører gjeldende runtime og beholdes i runtimeens levetid.

### watch_with og watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Installerer lytting i gjeldende runtime og kjører `on_signal` en gang ved første signal. Lukkingsfunksjonen kjøres i signaltasken og kan ikke blokkere; ved asynkron rydding bør man vekke forretningsoppgaven via en kanal.

Returnerer `false` hvis det ikke finnes hio-runtime, og lyttingen da ikke er installert.

## Relasjon til hio::signal

Latchingen gjenbruker direkte `hio::signal::ShutdownFlag`. Det finnes ingen andre kanaler eller lås:

- `CtrlC` er bare et tynt omslag rundt `ShutdownFlag` og tar hånd om å finne gjeldende runtime-driver ved `watch`.
- Signalbackend, fjernduplisering og kjernetverv levers av `hio::signal`. Dette crate registrerer ingen global tilstand.
- Støtter Unix og Windows. Andre mål gir kompileringsfeil.
