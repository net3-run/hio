# hio_ctrl_c

Terminalinterfaces, speletjissikli of weergesprogramme kan gewoonlik nie midraam `.await` nie; wanneer 'n proses `Ctrl+C` ontvang, word dit direk in die middel van die uitvoer beëindig, sonder tyd om die terminaaltoestand te herstel.

`hio_ctrl_c` installeer 'n eenmalige seinluister op die [hio](https://crates.io/crates/hio)-runtime en registreer `Ctrl+C` (soosook Unix `SIGTERM`) in 'n sluitingsvrye latch wat oor kerne gedeel kan word; toepassingkode vra eenvoudig na dit na elke raam.

Diesein afvang slegs versadig die beëindigingsmoment; dit versluk nie die uitlogversoeke nie: nadat die sein gedoen is, beslis die aanroeper of die terminaal herstel, vordering stoor of direk uitlog.

## Gebruik

Demokode is te vind in [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Uitvoerbefehl: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Wag vir Ctrl+C en rapporteer die resultaat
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

`watch()` moet binne 'n hio-runtime aangeroep word; `false` word teruggegee wanneer daar tans geen runtime bestaan, waartydie die bedryfstelsel se verstekgedrag ongewysig bly.

### Vrag in die raamsiklus

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Teken 'n raam, dan kyk of 'n onderbreek ontvang is
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` voer slegs een acquire-lees uit, sonder toewysing of sluiting, en kan op die hot-pad elke raam aangeroep word.

### Kruiskern-kennisgewing

`flag()` gee die onderliggende `hio::signal::ShutdownFlag` terug; die kloneerkoste is een verwysingstelling, en dit kan aan ander uitvoerkerns of blokkerende derwagters oorgedra word om te vra.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Gee die flag aan ander kerne wat afsluiting moet peil
  while !flag.hit() {
    // ...
  }
}
```

### Voer 'n eenmalige skoonmaak uit vóór afsluiting

`watch_with` roep die closure aan by die eerste sein; dit is geskik om die terminaal te herstel, na skyf te skryf of statistiek uit te druk; herhalende seine word nie weer geaktiveer nie.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Herstel die terminaal, stoor vordering
  }));
  // Hoofsiklus
}
```

Gebruik `watch_shutdown` of `watch_shutdown_with` wanneer Unix `SIGTERM` saam gemaal moet word.

## Koppelvlak

### CtrlC

'n Kloneerbare latch en luistering-ingang.

- `CtrlC::new()`: Skep 'n onswerende latch; installeer geen seinbewerker nie.
- `watch()`: Installeer 'n `Ctrl+C`-luister in die huidige hio-runtime; gee terug of die installasie sukses was.
- `watch_shutdown()`: Peil addisioneel Unix `SIGTERM`; op Windows word slegs `Ctrl+C` gemaal.
- `hit()`: Of die latch reeds deur 'n sein of handmatige versoeking geplaas is.
- `set()`: Plaas handmatig; kan gebruik word vir toetse, aangepaste sleutelknopsels of om ander afsluitembronne te vervoer.
- `flag()`: Kloon die onderliggende `ShutdownFlag` vir ander kerne om te vra.

Elke aanroep van `watch` / `watch_shutdown` installeer 'n onafhanklike luistertaak; die taak behoort aan die huidige runtime en bly vir die runtime se lewensduur.

### watch_with en watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Installeer 'n luister in die huidige runtime en voer `on_signal` een keer uit by die eerste sein. Die closure werk binne die seintak en mag nie blokkeer nie; as asimptetiese skoonmaak nodig is, wek die bedryfsaketak via 'n kanaal wakker.

`false` word teruggegee wanneer daar tans geen hio-runtime is; die luister is nie geïnstalleer nie.

## Verhouding met hio::signal

Die latch hergebruik direk `hio::signal::ShutdownFlag`; daar is nie 'n tweede stel kanale of sluitings nie:

- `CtrlC` is net 'n dun omslag om `ShutdownFlag`, verantwoordelik om tydens `watch` die huidige runtime-aanstoker te vind.
- Die seineind, ont-duplicering en kruiskern-aktivering word verskaf deur `hio::signal`; hierdie crate registreer nie enige globale toestand nie.
- Ondersteun Unix en Windows; ander doele dui 'n kompiltiemfout aan.
