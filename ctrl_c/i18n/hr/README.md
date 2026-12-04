# hio_ctrl_c

Korisnička sučelja terminala, igračke petlje ili render programi obično ne mogu izvršiti `.await` u sredini framea; kada proces primi `Ctrl+C`, bit će neposredno ubijen usred ispisivanja, a stanje terminala neće biti vremena vratiti.

`hio_ctrl_c` instalira jednokratni poslužitelj signala u [hio](https://crates.io/crates/hio) runtimeu, bilježeći `Ctrl+C` (kao i `SIGTERM` na Unixu) u bezlokansko brdo koje se može dijeliti između jezgri; poslovna koda samo aktivno opterećuje nakon svakog framea.

Preuzimanje signala samo odgađa trenutak završavanja, ne guta zahtjev za izlaz: nakon otkrivanja signala pozivač odlučuje hoće li vratiti terminal, spremiti napredak ili izravno izaći.

## Korištenje

Primjer kodi vidi [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Pokretačka naredba: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Čeka Ctrl+C i javlja rezultat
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

`watch()` mora raditi unutar hio runtimea; vraća `false` ako trenutno nema runtimea, u kojem se slučaju zadano ponašanje operativnog sustava ne mijenja.

### Opterećivanje u petlji frameova

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Iscrta frame, zatim provjerava je li primljen prekid
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` obavlja samo jedno acquire čitanje, ne alokira niti zaključava, pa se može pozvati u svakom frameu u toploj stazi.

### Obavještanje između jezgri

`flag()` vraća temeljni `hio::signal::ShutdownFlag`; trošak kloniranja je jedno referentno brojanje, a može se predati drugoj jezgri izvođenja ili blokiranju nitu za opterećivanje.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Predaj flag drugoj jezgri koja treba opaziti izlaz
  while !flag.hit() {
    // ...
  }
}
```

### Jednokratno čišćenje prije izlaza

`watch_with` poziva closure kod prvog primljene signala, idealno za vraćanje terminala, pisanje na disk ili ispis statistike; ponovljeni signali se ne pokreću ponovno.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Vraćanje terminala, spremanje napretka
  }));
  // Glavna petlja
}
```

Kada je potrebno istovremeno pratiti i Unix `SIGTERM`, koristite `watch_shutdown` ili `watch_shutdown_with`.

## Sučelje

### CtrlC

Klonabilno brdo i ulazna točka za poslužitelj signala.

- `CtrlC::new()`: stvara slobodno brdo, ne instalira poslužitelj signala.
- `watch()`: instalira poslužitelj `Ctrl+C` u trenutnom hio runtimeu i vraća uspjeh instalacije.
- `watch_shutdown()`: dodatno prati Unix `SIGTERM`; na Windowsu prati samo `Ctrl+C`.
- `hit()`: je li brdo već postavljeno signalom ili ručnim zahtjevom.
- `set()`: ručno postavljanje, pogodno za testiranje, prilagođene tipke ili proslijeđivanje drugih izvora izlaza.
- `flag()`: klonira temeljni `ShutdownFlag` za opterećivanje s drugih jezgri.

Svaki poziv `watch` / `watch_shutdown` instalira nezavisnu poslužiteljsku zadaću, koja pripada trenutnom runtimeu i ostaje aktivna tijekom životnog vijeka runtimea.

### watch_with i watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Instalira poslužitelj u trenutnom runtimeu i izvršava `on_signal` jednom kod prvog signala. Closure se izvršava u signalnoj zadaći i ne smije blokirati; za asinkrono čišćenje koristite kanal za buđenje poslovne zadaće.

Vraćanje `false` znači da trenutno nema hio runtimea i da poslužitelj nije instaliran.

## Odnos prema hio::signal

Brdo izravno ponovno koristi `hio::signal::ShutdownFlag`, bez drugog sustava kanala ili zaključavača:

- `CtrlC` je samo tanka omotača oko `ShutdownFlag`, zadužena za pronalaženje trenutnog runtime pokretača pri `watch`.
- Signalno pozadinsko jezgro, deduplikacija i buđenje između jezgri osigurava `hio::signal`; ovaj crate ne registrira niti jedno globalno stanje.
- Podržava Unix i Windows; za druge ciljeve javlja se pogreška u vrijeme kompilacije.
