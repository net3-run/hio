# hio_ctrl_c

Terminalgränssnitt, spelloopar eller renderingsprogram kan normalt inte `.await` mitt i en ram. När processen mottar `Ctrl+C` dölms den direkt mitt i utmatningen, och terminaltillståndet hinner inte återställas.

`hio_ctrl_c` installerar en engångssignaltillsynare för [hio](https://crates.io/crates/hio)-runtiden och loggar `Ctrl+C` (samt `SIGTERM` på Unix) i en låslös latch som kan delas mellan kärnor. Affärskoden pollar aktivt efter varje ram.

Att interceptera signalen skjuter bara på avslutningstidpunkten och sväljer inte avslutsbegäran: när signalen detekteras bestämmer anroparen om terminalen ska återställas, framsteg sparas eller om processen ska avslutas direkt.

## Användning

Demonstrationskoden finns i [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Kommando för körning: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Väntar på Ctrl+C och rapporterar resultatet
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

`watch()` måste köras inom hio-runtiden. Att `false` returneras indikerar att ingen runtime finns i nuläget, då operativsystemets standardbeteende förblir oförändrat.

### Polla i ramloopen

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Rita en ram, kontrollera sedan om avbrott mottagits
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` utför en acquire-läsning, allokera inte, låser inte, och kan anropas varje ram på heta vägen.

### Notification mellan kärnor

`flag()` returnerar den underliggande `hio::signal::ShutdownFlag`. Klonkostnaden är en referensräkningsökning, och den kan skickas till andra exekveringskärnor eller blockerande trådar för polling.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Överlämna flaggan till andra kärnor som behöver känna av avslut
  while !flag.hit() {
    // ...
  }
}
```

### Exekvera en enstaka städning före avslut

`watch_with` anropar closure vid första signalmottagandet, lämpat för att återställa terminalen, flusha eller skriva statistik; upprepade signaler triggas inte på nytt.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Återställ terminalen, spara framsteg
  }));
  // Huvudloop
}
```

Vid behov av att samtidigt lyssna på Unix `SIGTERM`, använd `watch_shutdown` eller `watch_shutdown_with`.

## Gränssnitt

### CtrlC

Klonbar latch och lyssningsingång.

- `CtrlC::new()`: Skapar en tom latch, installerar ingen signallämpare.
- `watch()`: Installerar en `Ctrl+C`-tillsynare i nuvarande hio-runtime, returnerar om installation lyckades.
- `watch_shutdown()`: Lyssnar dessutom på Unix `SIGTERM`, på Windows lyssnar det endast på `Ctrl+C`.
- `hit()`: Om latch har satts av en signal eller manuell begäran.
- `set()`: Manuell sättning, används för test, anpassade tangenter eller vidarebefordring av andra avslutskällor.
- `flag()`: Klona den underliggande `ShutdownFlag`, för polling från andra kärnor.

Varje anrop av `watch` / `watch_shutdown` installerar en oberoende lyssnareuppgift. Uppgiften tillhör nuvarande runtime och kvarstår under livedomen.

### watch_with och watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Installerar en lyssnare i nuvarande runtime och exekverar `on_signal` en gång vid första signalmottagandet. Closures körs i signaluppgiften, får inte blockera; vid behov av asynkron städning bör man väcka affärsuppgiften via en kanal.

Att `false` returneras innebär att ingen hio-runtime finns i nuläget, och lyssnaren har inte installerats.

## Relation till hio::signal

Latchen återanvänder direkt `hio::signal::ShutdownFlag`, utan en andra kanal eller lås:

- `CtrlC` är bara en tunn kapsling av `ShutdownFlag` som ansvarar för att lokalisera nuvarande runtime-driver vid `watch`.
- Signalbackend, deduplicering och interkärnväckning tillhandahålls av `hio::signal`; denna crate registrerar inget globalt tillstånd.
- Stödjer Unix och Windows; andra mål ger fel vid kompileringstid.
