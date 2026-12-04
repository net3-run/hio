# hio_ctrl_c

Terminala saskarnes, spēļu cikli vai attēlošanas programmas parasti nespēj izpildīt `.await` kadra vidū; kad process saņem `Ctrl+C`, to tieši nogalina izvadīšanas vidū, un terminala stāvoklis nepaspēj tikt atjaunots.

`hio_ctrl_c` instalē vienreizēju signāla uzraudzību [hio](https://crates.io/crates/hio) izpildes videi, reģistrējot `Ctrl+C` (un Unix `SIGTERM`) bezslēdzenes latch, ko var koplietot starp kodiem; biznesa kods vienkārši to novērtē katra kadra beigās.

Signāla noķeršana tikai aizkavē izbeigšanās brīdi, bet nepārtver izejas pieprasījumu: signāla noteikšanas brīdī izsauces veicējs lemet, vai atjaunot terminali, saglabāt progresu vai tieši izejt.

## Lietošana

Demonstrācijas kods skatāms [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Pārpalaišanas komanda: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Gaida Ctrl+C un ziņo par rezultātu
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

`watch()` ir izpildāms tikai hio izpildes vidē; `false` atgriešana nozīmē, ka pašlaik nav izpildes vides, un operētājsistēmas noklusējuma uzvedība paliek nemainīga.

### Novērtēšana kadru ciklā

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Attēlo vienu kadru, pēc tam pārbauda, vai saņemts pārtraukums
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` veic tikai vienu acquire lasīšanu, neizveido pieskaitījumus un nelieto slēdzenes; to var izsaukt karajā ceļā katrā kadra.

### Paziņojumi starp kodiem

`flag()` atgriež apakšējā līmeņa `hio::signal::ShutdownFlag`; klonēšanas izmaksas ir viena atsauces skaitītāja inkrementēšana, to var nodot citiem izpildes kodiem vai bloķējošām pavedieniem novērtēšanai.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Nodod flag citiem kodiem, kuriem jāsaņem izejas pāreja
  while !flag.hit() {
    // ...
  }
}
```

### Attīrīšanas izpilde pirms izejas

`watch_with` izsauc aizverēto funkciju, kad signāls tiek saņemts pirmo reizi; piemērots terminala atgriešanai, datu ierakstīšanai diskā vai statistikas izvadīšanai; atkārtoti signāli netiek atkārtoti izsaukti.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Atgriež terminali, saglabāj progresu
  }));
  // Galvenais cikls
}
```

Ja ir jāuzrauga arī Unix `SIGTERM`, lietojiet `watch_shutdown` vai `watch_shutdown_with`.

## Interfeiss

### CtrlC

Klonojams latch un uzraudzības ieejas punkti.

- `CtrlC::new()`: izveido tukšu latch, neinstalē signāla apstrādātāju.
- `watch()`: instalē `Ctrl+C` uzraudzību pašreizējā hio izpildes vidē, atgriež, vai instalēšana tika veikta veiksmīgi.
- `watch_shutdown()`: papildus uzrauga Unix `SIGTERM`; Windows sistēmā uzrauga tikai `Ctrl+C`.
- `hit()`: vai latch ir iestatīts ar signālu vai manuālu pieprasījumu.
- `set()`: manuāla iestatīšana; lietojams testēšanā, pielāgotās taustiņu kombinācijās vai citu izejas avotu pārsūtīšanā.
- `flag()`: klonē apakšējā līmeņa `ShutdownFlag`, lai citi kodi varētu to novērtēt.

Katra `watch` / `watch_shutdown` izsaukums instalē neatkarīgu uzraudzības uzdevumu, kas pieder pašreizējai izpildes videi un tiek uzturēts izpildes vides dzīves cikla laikā.

### watch_with un watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Instalē uzraudzību pašreizējā izpildes vidē un izpilda `on_signal` pirmo reizi, kad tiek saņemts signāls. Aizverotā funkcija darbojas signāla uzdevumā un nedrīkst bloķēt; ja nepieciešama asinhrona attīrīšana, izmantojiet kanālu, lai pamodinātu biznesa uzdevumu.

`false` atgriešana nozīmē, ka pašlaik nav hio izpildes vides un uzraudzība nav instalēta.

## Attiecības ar hio::signal

Latch tieši atkārto `hio::signal::ShutdownFlag`, nav otra kanāla vai slēdzenes kopa:

- `CtrlC` ir tikai plāns apvalks ap `ShutdownFlag`, kas atbild par pašreizējās izpildes vides vadītāja atrašanos `watch` laikā.
- Signāla aizmugure, dublikātu noņemšana un starp kodu pamodināšanu nodrošina `hio::signal`; šis crate neatlasa nekādu globālu stāvokli.
- Atbalstītas Unix un Windows; citi mērķi rada kļūdu kompilācijas laikā.
