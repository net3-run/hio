# hio_ctrl_c

Skjátermsviðmót, leiklykkjur eða myndgerðarforrit geta venjulega ekki notað `.await` mitt í ramma; þegar ferli fær `Ctrl+C` er því drepið beint mitt í úttakinu og staða skjátermsins nær ekki að endurheimtast í tíma.

`hio_ctrl_c` setur upp eittskipta merkihlustun fyrir [hio](https://crates.io/crates/hio) keyrsluvél, skráir `Ctrl+C` (og `SIGTERM` í Unix) í lokalaust stöðgæti sem deilt getur milli kjarna, og atvinnukóði getur spurt um það eftir hvern rása.

Grípa atburðin frekar lokaðan tíma, en gleypti ekki útskrifarkreft: þegar merki er greint, ákvarðar kalli hvort endurheimta málflutningskjarna, vista árangr eða hætta beint.

## Notkun

Sýnikóði í [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Keyrsluskipun: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Biðja eftir Ctrl+C og tilkynna niðurstöðu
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

`watch()` verður að keyra innan hio keyrsluvélar; skila `false` þegar engin keyrsluvél er til staðar, þá heldur rekningarkerfið sjálfgefnum hegðunum.

### Sýna í rásahring

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Teikna einn rás, þá skoða hvort afbrot var tekin
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` gerir aðeins einn upptökulest, eiginlega engin úthlutun eða læsing, getur haldast í heita leið á hverjum rás.

### Krosskjaratilkennd

`flag()` skilar undirliggjandi `hio::signal::ShutdownFlag`; klonkostur er ein vísitölutals, getur gefin til annars keyrslukjarna eða blokkþráðu til að sýna.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Gefa flag til annars kjarna sem þarf að greiða útskrif
  while !flag.hit() {
    // ...
  }
}
```

### Hreinsa einu skipti áður en loki

`watch_with` köllar fallfjallið þegar fyrsta merki kemur, hentar til að endurheimta málflutningskjarna, rita á disk eða prenta tölur; endurtekin merki ekki hvatta aftur.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Endurheimta málflutningskjarna, vista árangr
  }));
  // Aðalhringur
}
```

Þegar að þurfa að hlusta á Unix `SIGTERM` samtímis, nota `watch_shutdown` eða `watch_shutdown_with`.

## Gagnvísun

### CtrlC

Klonunargagnlegt stöðgæti og hlustun ífari.

- `CtrlC::new()`: stofna laust stöðgæti, setja ekki upp merkihöndul.
- `watch()`: setja upp `Ctrl+C` hlustun í núverandi hio keyrsluvél, skila hvort settist upp.
- `watch_shutdown()`: að auki hlusta á Unix `SIGTERM`, á Windows aðeins `Ctrl+C`.
- `hit()`: hvort stöðgæti var sett af merki eða höndunni.
- `set()`: setja höndunni, getur notað í prufum, eiginlega lyklum eða framselja aðra útskriftafæri.
- `flag()`: klóna undirliggjandi `ShutdownFlag`, fyrir að sýna í öðrum kjörnum.

Hver `watch` / `watch_shutdown` köllun setur upp sjálfstæð hlustun verkefni, verkefni tilheyrir núverandi keyrsluvél, og heldur innan keyrsluvélar lífsáætlunar.

### watch_with og watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Setja upp hlustun í núverandi keyrsluvél, og framkvæma `on_signal` einu skipti þegar fyrsta merki kemur. Fallfjall keyrir í merki verkefni, getur ekki blokkast; þegar að þörf að ósamvirkri hreinsun, rétt á atvinnutjón með göngunni.

Skila `false` þegar engin hio keyrsluvél er, hlustun ekki sett upp.

## Samband við hio::signal

Stöðgæti endurnýtir beint `hio::signal::ShutdownFlag`, engin önnur göngun eða læsing:

- `CtrlC` er aðeins þunt pakkni um `ShutdownFlag`, ábyrgur að finna núverandi keyrsluvél keyrslugreini í `watch` tíma.
- Merki bakendi, tvöfaldun og millikjarna vakna veitt af `hio::signal`; þessi crate skráir engin alger ástand.
- Styður Unix og Windows; aðrir markmið geta villu í samsetningartíma.
