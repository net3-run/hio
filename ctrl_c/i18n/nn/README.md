# hio_ctrl_c

Terminalar, spelslukkar eller renderingprogram kan ikkje vanlegvis bruke `.await` midt i ei ramme. Når prosessen mottar `Ctrl+C`, blir han dregen rett ut midt i utskrifta, og terminaltilstanden rekk ikkje å bli gjenoppretta.

`hio_ctrl_c` installerer éin gong signallyttar for [hio](https://crates.io/crates/hio)-runtime og registrerer `Ctrl+C` (og `SIGTERM` på Unix) i ein låsfri latch som kan delast mellom kjernar; forretningskoden poller berre aktivt etter kvar ramme.

Å fange signalet ber seyrar avslutninga; avstengjingskravet blir ikkje sletta. Etter at signalet er detektert, er det kallar som avgjer om ein skal gjenopprette terminalen, lagre fremskritt eller berre avslutte.

## Bruk

Viskods finnast i [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Køyringskommando: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Vent på Ctrl+C og rapporter resultatet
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

`watch()` må køyrast inne i hio-runtime; returer `false` tyder at det ikkje er ein runtime no, og standardatferda i operativsystemet er uendra.

### Polling i rammeslukken

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Teikn ei ramme, så sjå om ein bruddsignal er mottatt
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` gjer berre ein acquire-les, allokerer ingenting og tek ingen lås, så han kan kallast kvar ramme på den varma vegen.

### Kjering mellom kjernar

`flag()` returer underlaget `hio::signal::ShutdownFlag`; kloningkostnad er ein referansetal, så han kan leverast vidare til andre utføringarkjernar eller blokkerande trådar for polling.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Overlever flagg til andre kjernar som skal kjenne til avstenging
  while !flag.hit() {
    // ...
  }
}
```

### Ein engangsrydding før avslutting

`watch_with` kallar lukka når signalet først blir mottatt; eigna for å gjenopprette terminalen, skrive ut til disk eller rapportere statistikk. Doble signal triggar ikkje på nytt.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Gjenopprett terminalen, lagre fremskritt
  }));
  // Hovudløkke
}
```

Når ein også skal lytte til Unix `SIGTERM`, bruk `watch_shutdown` eller `watch_shutdown_with`.

## Interface

### CtrlC

Klonebar latch og lyttarinngang.

- `CtrlC::new()`: Opprettar ein tom latch utan å installere signalhanterar.
- `watch()`: Installerer `Ctrl+C`-lyttar i gjeldande hio-runtime; returer om installasjon heldt.
- `watch_shutdown()`: Lyttar i tillegg til Unix `SIGTERM`; på Windows berre `Ctrl+C`.
- `hit()`: Om latchen er sett av signal eller manuell førespurnad.
- `set()`: Sett manuell, kan brukast til testing, eigne tastar eller å vidareføre andre avstengjingskjelder.
- `flag()`: Kloner underlagande `ShutdownFlag`, for at andre kjernar skal kunna pollere.

Kvar gang `watch` / `watch_shutdown` blir kalla, blir ein eigan lyttaroppdrag installert. Oppdraget tilhøyrer gjeldande runtime og held for livet til runtimeen.

### watch_with og watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Installerer lyttar i gjeldande runtime og kjører `on_signal` éin gong når signalet først blir mottatt. Lukka køyrast i signaloppdraget og må ikkje blokkere; for asynkron rydding skal ein vekje forretningsoppdraget via ein kanal.

Returer `false` tyder at det ikkje er ein hio-runtime no; lyttaren er ikkje installert.

## Samanhang med hio::signal

Latchen gjenbrukar `hio::signal::ShutdownFlag` direkte; det finst ikkje eit andre kanal- eller låssistema:

- `CtrlC` er berre ein tynn omslag av `ShutdownFlag`, og er ansvarleg for å finne gjeldande runtime-styring ved `watch`.
- Signalbakgrunn, dedubling og kjering mellom kjernar er levert av `hio::signal`; dette crate-et registrerer inga global tilstand.
- Støttar Unix og Windows; andre mål gjev kompilefeil.
