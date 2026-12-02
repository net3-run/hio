# hio_ctrl_c

Pääteikkunat, pelisilmukat tai renderöintiohjelmat eivät yleensä voi suorittaa `.await`-odotusta kehyksen keskellä. Kun prosessi saa `Ctrl+C`:n, se tappaa prosessin välittömästi kesken tulostuksen, eikä pääteikkunatilaa ehditä palauttaa.

`hio_ctrl_c` asettaa [hio](https://crates.io/crates/hio)-ajonaikaympäristölle kertaluonteisen signaalikuuntelun, joka kirjaa `Ctrl+C`:n (sekä Unixin `SIGTERM`-signaalin) lukittomaan, ytimien välillä jaettavaan latchiin. Liiketoiminnan koodi voi kysyä arvoa aktiivisesti jokaisen kehyksen jälkeen.

Signaalikuuntelu viivästyttää ainoastaan lopettamisen hetkeä eikä nielaise lopetuspyyntöä: signaalin havaittuaan kutsuva puoli päättää, palautetaanko pääteikkunatila, tallennetaanko eteneminen vai lopetetaanko suoraan.

## Käyttö

Esimerkikoodi: [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Ajo-ohje: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Odotetaan Ctrl+C:ta ja raportoidaan tulos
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

`watch()` täytyy ajaa hio-ajonaikaympäristössä. Palauttaa `false`, jos ajonaikaympäristöä ei ole, jolloin käyttöjärjestelmän oletustoiminta säilyy.

### Pyöräytys kehysilmukassa

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Piirretään yksi kehys ja tarkistetaan, onko saanut keskeytysmerkin
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` suorittaa vain yhden acquire-luun, ei allokoitaa eikä lukita, ja se voidaan kutsua kuumalla polulla jokaisella kehyksellä.

### Ytimien välinen ilmoitus

`flag()` palauttaa alimman tason `hio::signal::ShutdownFlag`:in. Kloonauksen kustannus on viitetilaluvun päivittäminen, ja se voidaan siirtää muille suoritusydille tai estäville lannoille pyöräytettäväksi.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Siirretään flag muille ydille, jotka tarvitsevat lopettamisen havaitsemisen
  while !flag.hit() {
    // ...
  }
}
```

### Siivous kerran lopettaa ennen

`watch_with` kutsuu suljetun funktion, kun signaali havaitaan ensimmäistä kertaa. Soveltuu pääteikkunatilanteen palauttamiseen, levyn tyhjennykseen tai tilastojen tulostamiseen; toistuvat signaalit eivät laukaise sitä uudelleen.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Palautetaan pääteikkunatila, tallennetaan eteneminen
  }));
  // Pääilmukka
}
```

Kun Unixin `SIGTERM`:iäkin täytyy kuunnella, käytetään `watch_shutdown`ia tai `watch_shutdown_with`iä.

## Rajapinnat

### CtrlC

Kloonoitava latch ja kuuntelutapa.

- `CtrlC::new()`: luo vapaan latchin, ei asenna signaalinkäsittelijää.
- `watch()`: asettaa `Ctrl+C`-kuuntelun nykyiseen hio-ajonaikaympäristöön, palauttaa onnistuiko asennus.
- `watch_shutdown()`: kuuntelee lisäksi Unixin `SIGTERM`:iä; Windowsissa kuuntelee vain `Ctrl+C`iä.
- `hit()`: onko latchia asetettu signaalilla tai manuaalisella pyynnöllä.
- `set()`: asettaa luvulla, soveltuu testaukseen, omiin painikkeisiin tai muiden lopetuslähteiden siirtämiseen.
- `flag()`: kloonaa alimman tason `ShutdownFlag`:in muille ydille pyöräytettäväksi.

Jokainen `watch` / `watch_shutdown`-kutsu asettaa itsenäisen kuuntelutehtävän, joka kuuluu nykyiseen ajonaikaympäristöön ja pysyy sen elinkaaren aikana.

### watch_with ja watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Asettaa kuuntelun nykyiseen ajonaikaympäristöön ja suorittaa `on_signal`-funktion kerran, kun signaali havaitaan ensimmäistä kertaa. Suljettu funktio ajetaan signaalitehtävässä eikä saa estää; asynkronista siivoa varten liiketoimintatehtävä on herättävä kanavan kautta.

Palauttaa `false`, jos hio-ajonaikaympäristöä ei ole, jolloin kuuntelua ei asenneta.

## Suhde hio::signal-moduuliin

Latch käyttää suoraan `hio::signal::ShutdownFlag`iä, ei toista kanavaa eikä lukkoa:

- `CtrlC` on ohut kääre `ShutdownFlag`:in ympärille ja vastaa nykyisen ajonaikaympäristön ohjauksen löytämisestä `watch`-hetkellä.
- Signaalitakuu, deduplicaatio ja ytimien välinen herättäminen tulee `hio::signal`:sta; tämä crate ei rekisteröi minkäänlaista globaalia tilaa.
- Tukee Unixia ja Windowsia; muille kohteille käännösvirhe.
