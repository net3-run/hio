# hio_ctrl_c

Lõputerminaalid, mängutsüklid või renderdusrakendused ei suuda tavaliselt kaadri keskel `.await`-i kasutada; kui protsessile saadetakse `Ctrl+C`, tapetakse see pooleldi väljundiga ja terminali olekut pole aega taastada.

`hio_ctrl_c` paigaldab [hio](https://crates.io/crates/hio) ajamile ühekordse signaalikuulaaja, mis salvestab `Ctrl+C` (ning Unixi `SIGTERM`) lukustuseta latch'is, mida saab jagada tuumade vahel; ärikuus piisab, kui iga kaadri lõpus pollida.

Signaali püüdmine liigutab lihtsalt lõpetamise hetke, ei neela väljumispalvet: signaali tuvastamisel otsustab kutseandja, kas taastada terminal, salvestada edasiminek või kohe väljuda.

## Kasutamine

Näidiskood leiab [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Käsurend: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Oota Ctrl+C-i ja raporteeri tulemus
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

`watch()` peab töötama hio ajami sees; `false` naasmine tähendab, et ajam puudub, ja sellel juhul jääb operatsissüsteemi vaikimiskäitumine muutmata.

### Pollimine kaadritsükli sees

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Tõmmista üks kaader ja kontrolli, kas katkestus on saadetud
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` teeb vaid ühe acquire-lugemise, ei allosuta ega luku, seega saab seda kutsuma kuumateel iga kaadri kohta.

### Tuumadevaheline teavitus

`flag()` naasutab aluskihi `hio::signal::ShutdownFlag`-i; kloonimise hind on üks viideteahtlemise määramine, ja seda saab edasi anda teistele teostustuumadele või blokeerivatele lõikadele pollimiseks.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Anna flag edasi teistele tuumadele, kes peavad väljumisest teada saama
  while !flag.hit() {
    // ...
  }
}
```

### Üksikordne puhastus enne väljumist

`watch_with` kutsub suletud funktsiooni esimesel signaali saamisel; sobiv terminali taastamiseks, ketta väljundiks või statistika trükimiseks; korduvad signaalid ei käivita uuesti.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Taasta terminal, salvesta edasiminek
  }));
  // Põhitsekl
}
```

Kui pead samaaegselt kuulama ka Unixi `SIGTERM`-i, kasuta `watch_shutdown`-i või `watch_shutdown_with`-i.

## Liides

### CtrlC

Klooneeritav latch ja kuulaaja sisselaskmine.

- `CtrlC::new()`: loob tühja latch'it, ei paigalda signaalitöötlusprogrammi.
- `watch()`: paigaldab `Ctrl+C`-i kuulaaja käesoleva hio ajami, naasutab, kas paigaldamine õnnestus.
- `watch_shutdown()`: kuulab lisaks ka Unixi `SIGTERM`-i; Windowsis kuulab ainult `Ctrl+C`-i.
- `hit()`: kas latch on seadistatud signaaliga või käsitsi palvega.
- `set()`: käsitsi seadistamine, saab kasutada testimisel, kohandatud klahvil või muude väljumisallikate edastamisel.
- `flag()`: kloonib aluskihi `ShutdownFlag`-i, et teised tuumad saaksid pollida.

Iga `watch` / `watch_shutdown` kutte paigaldab eraldi kuulaajatöö, mis kuulub käesolevale ajamile ja püsib ajama eluea vältel.

### watch_with ja watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Paigaldab kuulaaja käesolevale ajamile ja teostab `on_signal`-i ühel korral esimesel signaali saamisel. Suletud funktsioon töötab signaali töös ja ei tohi blokeeruda; asümboolse puhastuse vajadusel äranda äritöid kanali kaudu.

`false` naasmine tähendab, et hio ajam puudub ja kuulaajat pole paigaldatud.

## Seos hio::signal'iga

Latch kasutab otse `hio::signal::ShutdownFlag`-i, ei ole teist kanali ega lukku:

- `CtrlC` on ainult `ShutdownFlag`-i õhuke ümbrik, mis leiab `watch`-i ajal käesoleva ajamijuhi.
- Signaali tagakülg, dubleerimine ja tuumadevaheline äratus tulevad `hio::signal`-ist; see crate ei registreeri mingit globaalset olekut.
- Toetab Unixi ja Windowsi; teistel sihtmärkidel annab kompileerimise viga.
