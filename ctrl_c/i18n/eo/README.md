# hio_ctrl_c

Terminalaj interfacoj, ludcirkuloj aŭ rendigaj programoj kutime ne povas `.await` meze de kadro; kiam procezo ricevas `Ctrl+C`, ĝi estas rekte forigita meze de eligo, kaj la terminala stato ne havas tempon por resanigi sin.

`hio_ctrl_c` instalas unufojan signalo-aŭskultilon por la [hio](https://crates.io/crates/hio) rulumtempo, skribante `Ctrl+C` (kaj `SIGTERM` de Unix) en senŝlosan lanceron, kiun oni povas dividi inter nukloj; la aplikokodo simple aktiv-aŭtomate polumas post ĉiu kadro.

Interceptar la signalon nur delongas la ĉesmomenton, ne glutas la forirpeticon: post detalo de la signalo, la vokanto decidas resanigi la terminalon, konservi progrezon aŭ rekte eliri.

## Uzado

Demonstran kodon vidu en [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Rulkomando: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Atendu Ctrl+C kaj raporu la rezultaton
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

`watch()` devas ruli interne de hio rulumtempo; `false` signifas ke nun ne ekzistas rulumtempo, kaj la defaŭta OS-koŝo restas senŝanĝa.

### Polumi en kadrocirklo

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Desegnu unu kadron, tiam kontrolu ĉu interrompo estis ricevita
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` faras nur unufojan acquire-legon, ne asignas, ne ŝlosas; ĝin oni povas voki ĉiukadre sur la varmvojo.

### Tra-nukla avizo

`flag()` returnas la suban `hio::signal::ShutdownFlag`; kopii kostas nur unu referencnombron, kaj la flagon oni povas transdoni al aliaj ekzekutaj nukloj aŭ blokaj fadenoj por polumi.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Donu la flagon al alia nuklo, kiu bezas senti la foriron
  while !flag.hit() {
    // ...
  }
}
```

### Ekzekti unufojan purigon antaŭ foriro

`watch_with` voku la fermitan funkcion je la unua signalo; taŭge por resanigi la terminalon, elŝudi la diskon aŭ stampi statistikon; ripetita signalo ne reaktivas ĝin.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Resanigu la terminalon, konservu progrezon
  }));
  // Ĉefa cirklo
}
```

Por ankaŭ aŭskulti Unix `SIGTERM`, uzu `watch_shutdown` aŭ `watch_shutdown_with`.

## Interfaco

### CtrlC

Kopiebla lanco kaj aŭskulta enirejo.

- `CtrlC::new()`: kreas liberan lanceron; ne instalas signal-traktilon.
- `watch()`: instalas `Ctrl+C`-aŭskultilon en la nuna hio rulumtempo; returnas ĉu la instalo sukcesis.
- `watch_shutdown()`: krom aŭskultas Unix `SIGTERM`; sur Windows nur aŭskultas `Ctrl+C`.
- `hit()`: ĉu la lanco jam estis aktivigita per signalo aŭ manpekto.
- `set()`: manaktivigi; uzebla por testoj, specialaj klavoj aŭ por transdoni aliajn foriromandojn.
- `flag()`: kopiu la suban `ShutdownFlag`, por polumado de aliaj nukloj.

Ĉiu voko de `watch` / `watch_shutdown` instalas sendependan aŭskultan taskon; la tasko apartenas al la nuna rulumtempo kaj restas dum ĝia daŭro.

### watch_with kaj watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Instalas aŭskultilon en la nuna rulumtempo kaj ekzektu `on_signal` unufoje je la unua signalo. La fermita funkcio rulas ene de la signal-tasko kaj ne blokas; por asinkrona purigo, veku la aplik-taskon per kanalo.

`false` signifas ke nun ne ekzistas hio rulumtempo; la aŭskultilo ne estis instalita.

## Rilato al hio::signal

La lanco reuzas `hio::signal::ShutdownFlag` rekte, sen dua kanalo aŭ ŝlosilo:

- `CtrlC` estas nur maldika enspegulo ĉirkaŭ `ShutdownFlag`, responde por trovi la rulumtemp-animon dum `watch`.
- La signal-bakofico, deduplikigo kaj tra-nukla vekado venas de `hio::signal`; ĉi tiu crate ne registras iun ajn globalan staton.
- Subtenas Unix kaj Windows; aliaj celplatformoj raportas eraron je kompiltempo.
