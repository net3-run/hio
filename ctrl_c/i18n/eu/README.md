# hio_ctrl_c

Terminal interfaizeak, jokaldi-zikloak edo renderizazio-erak ezin dute normalean `.await` egin koadro baten erdian, eta prozesuak `Ctrl+C` jasotzean zuzenean hiltzen da irteeraren erdian, terminalaren egoera berreskuratzeko denbora ez delarik.

`hio_ctrl_c` [hio](https://crates.io/crates/hio) exekuzio-unako seinale-entzun behin-eko bat ezartzen du, `Ctrl+C` (eta Unix-en `SIGTERM`) nukleo artean parteka daitekeen blokeorik gabeko harrapaketa-gailuan idazteko, eta kodeak koadro bakoitzaren amaieran aktiboki polatu dezake.

Seinalea atxikitzak amaitzeko unea atzeratzen du soilik, ez du irtenbide-eskaria irena: seinalea detektatzean deituak berak terminala berreskuratzea, aurrerapena gordetzea edo zuzenean irtena erabakitzen du.

## Erabiltzeari

Adibide-kodea [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs) ikus daiteke.

Exekuzio-agindua: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Itxaron Ctrl+C-rako eta emaitza jakarri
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

`watch()` hio exekuzio-unan exekutatzea beharrezkoa da; `false` itzultzean ez dago exekuzio-unu orok, eta OSen lehenetsitako portaera aldatu gabe geratzen da.

### Koadro-zikloan polaketa

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Marraztu koadro bat, eta gero ikusi inputu-ekintzarik jasota den
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` soilik acquire irakurketa bat egiten du, ez du banatzerik ez blokeorik, eta bero-bidean koadro bakoitzean deitu daiteke.

### Nukleo arteko jakinarazpena

`flag()` oinarrizko `hio::signal::ShutdownFlag` itzultzen du; klonaren kostua erreferentzia-zenbaketa bat da, eta beste exekuzio-nukleoetara edo blokeatutako hutsune-ekitaldietara pasa daiteke polatzeko.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Pasatu flag-a irtenbide-kekin sentikorrak dituzten beste nukleoetara
  while !flag.hit() {
    // ...
  }
}
```

### Irten aurreko garbiketa behin-eko exekuzioa

`watch_with` lehen seinalea jasotzean itxura deitzen du, terminala berreskuratzeko, diska-ordurik edo estatistika inprimatzeko egokia; seinale errepikatuek ez dute berriro abiarazten.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Berreskuratu terminala, gordetu aurrerapena
  }));
  // Ziklo nagusia
}
```

Unix-en `SIGTERM` ere entzuten badu nahi badu, `watch_shutdown` edo `watch_shutdown_with` erabili.

## Interfazea

### CtrlC

Klonatutako harrapaketa-gailua eta entzun sarrera.

- `CtrlC::new()`: hutsune harrapaketa-gailu bat sortzen du, seinale-prozesatzailea ezartzen ez dena.
- `watch()`: uneko hio exekuzio-unan `Ctrl+C` entzuna ezartzen du, ezarpena arrakastatsua izan zen esan nahi du.
- `watch_shutdown()`: Unix-en `SIGTERM` ere entzuten du; Windows-en `Ctrl+C` soilik entzuten du.
- `hit()`: harrapaketa-gailua seinale edo eskaria bidez kokatuta dagoen esan nahi du.
- `set()`: esku artean kokatzen du, probak, teklatu pertsonalizatuak edo irtenbide-kekin beste iturri batzuk ahalbidetzen duena.
- `flag()`: oinarrizko `ShutdownFlag` klonatzen du, beste nukleoek polatzeaz gain.

`watch` / `watch_shutdown` deitu bakoitzean seinale-entzun bereizi bat ezartzen da, uneko exekuzio-unaren bizitza-zikloan mantenduz.

### watch_with eta watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Uneko exekuzio-unan entzuna ezartzen du, eta lehen seinalea jasotzean `on_signal` behin exekutatzen du. Itxura seinale-entzunean exekutatzen da, ezin da blokeatu; garbiketa asinkronoak behar badira, kanalek bideratzen dira entzuta-ekitaldietara.

`false` itzultzean ez dago hio exekuzio-unu orok, eta entzuna ez da ezartzen.

## hio::signal-rekin erlazioa

Harrapaketa-gailuak zuzenean `hio::signal::ShutdownFlag` erabiltzen du, ez dago kanal edo blokeo bigarrik:

- `CtrlC` `ShutdownFlag`-ren irabazi-estaltzailea da soilik, `watch` deitzeko uneko exekuzio-unaren gidatzailea bilatzen duena.
- Seinale oinarria, de-irudikatzea eta nukleo arteko esnaldiak `hio::signal`-k ematen ditu; crate honek ez du estatuko globalik erregistratzen.
- Unix eta Windows babesten dira; beste helburuak konpilazio-unean akatsa ematen dute.
