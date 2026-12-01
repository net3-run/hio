# hio_ctrl_c

Terminálfelületek, játékciklusok vagy renderelő programok általában nem tudnak `.await`-olni a keret közepén, ha a folyamat `Ctrl+C`-t kap, a kimenet közepén közvetlenül leállítják, a terminális állapot visszaállítására pedig nincs idő.

A(z) `hio_ctrl_c` egyetlen egyszeri jelelőt telepít a [hio](https://crates.io/crates/hio) futási környezetbe, és a `Ctrl+C`-t (valamint az Unix `SIGTERM`-et) egy magok között megosztható, zárlátlan lincsbe íratja; az üzleti kód elegendő, ha minden keret végén aktívan megkérdezi (polling).

A jel átvétele csak a leállás időpontját késlelteti, az kérés törlése nem történik meg: a jel észlelése után a hívó dönt el, hogy visszaállítja-e a terminált, ment-e a folyamatot, vagy azonnal kilép.

## Használat

Mintakód a [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs) fájlban található.

Futtatási parancs: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Várja a Ctrl+C-t és jelentse az eredményt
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

A(z) `watch()`-nak egy hio futási környezetben kell futnia; `false` esetén azt jelzi, hogy jelenleg nincs futási környezet, ilyenkor az operációs rendszer alapértelmezett viselkedése változatlan marad.

### Lekerdezés a keretciklusban

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Rajzoljunk egy keretet, majd ellenőrizzük, hogy érkezett-e megszakítás
    if sig.hit() {
      break;
    }
  }
}
```

A(z) `hit()` egyetlen acquire olvasást hajt végre, nem allokujeál és nem zárol, így a forró úton minden keretben hívható.

### Magok közötti értesítés

A(z) `flag()` a belső `hio::signal::ShutdownFlag`-ot adja vissza; a klónozás ára egy hivatkozásszámláló-increment, az így kapott példányt más végrehajtó magok vagy blokkoló szálak is lekerdezhetik.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Adja át a flag-ot annak a másik magnak, amelynek érzékelnie kell a leállást
  while !flag.hit() {
    // ...
  }
}
```

### Egyszeri takarítás a leállás előtt

A(z) `watch_with` az első jel esetén hívja meg a bezáró függvényt, megfelelő a terminál visszaállításához, a lemezen íráshoz vagy statisztikák kiírásához; az ismétlődő jelek nem indítják újra.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Terminál visszaállítása, folyamat mentése
  }));
  // Főciklus
}
```

Ha az Unix `SIGTERM`-et is figyelni kell, használja a `watch_shutdown`-t vagy a `watch_shutdown_with`-t.

## Interfész

### CtrlC

Klónolható lincs és figyelő belépési pont.

- `CtrlC::new()`: Inaktív lincet hoz létre, jelekkezelőt nem telepít.
- `watch()`: A jelenlegi hio futási környezetbe telepít `Ctrl+C` figyelőt, és azt adja vissza, hogy sikeresen telepített-e.
- `watch_shutdown()`: Az Unix `SIGTERM`-et is figyeli; Windows alatt csak a `Ctrl+C`-t.
- `hit()`: Megmutatja, hogy a lincet jel vagy kézi kérés állította-e be.
- `set()`: Kézi beállítás; tesztekhez, egyedi billentyűhöz vagy más leállási forrás továbbításához használható.
- `flag()`: A belső `ShutdownFlag` klónját adja vissza, hogy más magok lekerdezhessék.

Minden `watch` / `watch_shutdown` hívás egy önálló figyelőfeladatot telepít, amely a jelenlegi futási környezethez tartozik, és a futási környezet élettartama alatt fennmarad.

### watch_with és watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

A jelenlegi futási környezetbe telepít figyelőt, és az első jel érkezésekor egyszer kivitelezi az `on_signal`-t. A bezáró függvény a jelefélben fut, nem blokkolhat; aszinkron takarítás esetén csatornán ébressze fel az üzleti feladatot.

`false` esetén azt jelzi, hogy jelenleg nincs hio futási környezet, a figyelő nem telepítetett.

## Kapcsolata a hio::signal-modullal

A lincs közvetlenül újrhasználja a `hio::signal::ShutdownFlag`-et, második csatorna- vagy zárszett nem létezik:

- A(z) `CtrlC` pusztán vékony burkolata a `ShutdownFlag`-nek, felelősérté a `watch` hívásakor a jelenlegi futási környezet vezérlőjének megkereséért.
- A jelháttér, a duplikációszűrés és a magok közötti felébresztés a `hio::signal` biztosítja; ez a crate nem regisztrál semmilyen globális állapotot.
- Unix és Windows támogatott; más célcél esetén fordítási időbeli hiba jelentkezik.
