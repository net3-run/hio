# hio_ctrl_c

Terminálne rozhrania, herné slučky alebo vykresľovacie programy zvyčajne nedokážu v strede snímky zavolať `.await`; proces pri prijatí `Ctrl+C` sa okamžite ukončí uprostred výstupu a stav terminálu sa nestihne obnoviť.

`hio_ctrl_c` nainštaluje jednorazový signálový listener pre [hio](https://crates.io/crates/hio) runtime, zaznamená `Ctrl+C` (a na Unixe aj `SIGTERM`) do bezuzávkového latchingu zdieľateľného naprieč jadrami; obchodný kód stačí po ukončení každej snímky aktivne opytovať.

Zachytenie signálu len oneskorí okamžik ukončenia, nezasiahne odchodovú žiadosť: po zistení signálu volajúci rozhodne o obnove terminálu, uložení priebehu alebo priamom ukončení.

## Použitie

Ukážkový kód pozrite v [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Príkaz na spustenie: `cargo run -p hio_ctrl_c --example watch`

```rust
//! čaká na Ctrl+C a hlási výsledok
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

`watch()` musí bežať v rámci hio runtime; návrat `false` znamená, že aktuálne runtime neexistuje, v takom prípade zostáva predvolené správanie OS nezmenené.

### Opýtanie v slučke snímok

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // vykreslí jednu snímku a potom skontroluje, či sa prijal prerušovací signál
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` vykoná len jedno acquire čítanie, nepriradzuje ani neuzamkava; môže sa volať v horúcej ceste každú snímku.

### Notifikácia naprieč jadrami

`flag()` vráta základné `hio::signal::ShutdownFlag`; náklady na klonovanie sú jedno zvýšenie referenčného počítadla a možno ho odovzdať inému vykonávacímu jadru alebo blokujúcemu vláknu na opytovanie.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // odovzdá flag inému jadru, ktoré musí vnímať ukončenie
  while !flag.hit() {
    // ...
  }
}
```

### Jednorazové upratovanie pred ukončením

`watch_with` zavolá záver pri prvom prijatí signálu; hodí sa na obnovu terminálu, zapisovanie na disk alebo vypíšanie štatistík. Opakované signály ho už nevyvolajú.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // obnoví terminál, uloží priebeh
  }));
  // hlavná slučka
}
```

Ak je potrebné súčasne sledovať aj Unix `SIGTERM`, použite `watch_shutdown` alebo `watch_shutdown_with`.

## Rozhranie

### CtrlC

Klonovateľné latching a vstupný bod pre sledovanie.

- `CtrlC::new()`: vytvorí neaktívne latching, nainštaluje žiadny signálový handler.
- `watch()`: nainštaluje listener pre `Ctrl+C` v aktuálnom hio runtime, vráta, či inštalácia prebehla úspešne.
- `watch_shutdown()`: navyše sleduje Unix `SIGTERM`; na Windows iba `Ctrl+C`.
- `hit()`: či bolo latching nastavené signálom alebo manuálnou žiadosťou.
- `set()`: manuálne nastavenie; použiteľné na testovanie, vlastné tlačidlá alebo prepis iných zdrojov ukončenia.
- `flag()`: sklonuje základné `ShutdownFlag`, pre opytovanie inými jadrami.

Každé volanie `watch` / `watch_shutdown` nainštaluje nezávislý sledovací úlohu; úloha patrí aktuálnemu runtime a pretrváva počas jeho životného cyklu.

### watch_with a watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Nainštaluje listener v aktuálnom runtime a pri prvom prijatí signálu vykoná `on_signal` raz. Záver beží v signálovej úlohe a nesmie blokovať; ak je potrebné asynchrónne upratovanie, obudzte obchodnú úlohu cez channel.

Návrat `false` znamená, že aktuálne neexistuje hio runtime a listener sa neinštaloval.

## Vzťah k hio::signal

Latching priamo využívajú `hio::signal::ShutdownFlag`, neexistuje druhý súbor kanálov ani zámkov:

- `CtrlC` je len tenká obálka nad `ShutdownFlag`, zodpovedá za nájdenie aktuálneho runtime drivera pri `watch`.
- Signálový backend, odstraňovanie duplicit a prebúdanie naprieč jadrami poskytuje `hio::signal`; tento crate neregistruje žiadny globálny stav.
- Podporuje sa Unix a Windows; iné cieľe vyvolajú chybu v čase kompilácie.
