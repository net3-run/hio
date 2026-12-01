# hio_ctrl_c

Terminalni vmesniki, igerine zanke ali predstavitveni programi navadno ne morejo v sredini kadra uporabiti `.await`; ko proces prejme `Ctrl+C`, ga je ustava v sredini izpisa, preden se lahko obnovi stanje terminala.

`hio_ctrl_c` v [hio](https://crates.io/crates/hio) okolju namesti enkratni poslušnik signala, ki `Ctrl+C` (in Unix `SIGTERM`) zapiše v brezključkovni zaklep, ki ga je mogoče deliti med jedri; poslovna koda po zaključku vsakega kadra samo aktivno vprašuje.

Presejanje signala le odloži čas končanja, ne požre pa zahtevke za izstop: po zaznavi signala klicatelj sam odloči, ali bo obnovil terminal, shranil napredek ali neposredno končal.

## Uporaba

Razširitveno kodo najdete v [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Ukaz za zažig: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Čaka na Ctrl+C in poroči o rezultatu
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

`watch()` mora delovati znotraj hio okolja; vrnitev `false` pomeni, da trenutno ni okolja, pri čemer se privzeto vedenje operacijskega sistema ne spremeni.

### Vpraševanje v zanki kadrov

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Nariši en kader, nato preveri, ali je prejet prekin
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` izvede samo eno branje acquire; ne dodeljuje ni blokira, zato ga je mogoče klicati na vroči poti vsak kader.

### Obveščanje med jedri

`flag()` vrne temeljno `hio::signal::ShutdownFlag`; strošek kloniranja je en število referenc, zato ga je mogoče predati drugim izvedbenim jedrom ali blokirajočim nitim za vpraševanje.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Predaj flag drugemu jedru, ki mora zaznati izstop
  while !flag.hit() {
    // ...
  }
}
```

### Enkratno čiščenje pred izstopom

`watch_with` pokliče zaprto funkcijo ob prvem prejetem signalu; primerno za obnovo terminala, praznjenje medpomnilnika na disk ali izpis statistik; ponovljeni signali se ponovno ne sprožijo.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Obnovi terminal, shrani napredek
  }));
  // Glavna zanka
}
```

Če je treba hkrati poslušati Unix `SIGTERM`, uporabite raje `watch_shutdown` ali `watch_shutdown_with`.

## Vmesnik

### CtrlC

Klonljiv zaklep in vhodna točka za poslušanje.

- `CtrlC::new()`: ustvari neaktiven zaklep; ne namesti signalskega predelnika.
- `watch()`: namesti poslušalca `Ctrl+C` v trenutnem hio okolju; vrne, ali je namestitev uspela.
- `watch_shutdown()`: dodatno posluša Unix `SIGTERM`; v Windowsu posluša samo `Ctrl+C`.
- `hit()`: ali je bil zaklep postavljen s signalom ali ročno zahtevko.
- `set()`: ročno postavi zaklep; primerno za teste, prilagojene tipke ali posredovanje drugih virov izstopa.
- `flag()`: klonira temeljno `ShutdownFlag` za vpraševanje drugih jedri.

Vsak klic `watch` / `watch_shutdown` namesti neodvisno nalogo za poslušanje; naloga pripada trenutnemu okolju in se ohranja v celotnem življenjskem ciklu okolja.

### watch_with in watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

V trenutnem okolju namesti poslušalca in ob prvem signalu enkrat izvaja `on_signal`. Zaprta funkcija teče v signalski nalogi in se ne sme blokirati; če je asinhrono čiščenje potrebno, poslovno nalogo prebudite prek kanala.

Vrnitev `false` pomeni, da trenutno ni hio okolja; poslušalec ni bil nameščen.

## Razmerje do hio::signal

Zaklep neposredno ponovno uporablja `hio::signal::ShutdownFlag`; ni drugega kanala ali ključavnice:

- `CtrlC` je samo tanek ovitek okoli `ShutdownFlag`, odgovoren za iskanje gonilnika trenutnega okolja med klicem `watch`.
- Signalsko ozadje, odvajanje dvojnikov in budenje med jedri zagotavlja `hio::signal`; ta crate ne registrira nobenega globalnega stanja.
- Podpira Unix in Windows; pri drugih ciljih pride do napake ob preverjanju.
