# hio_ctrl_c

Terminalni interfejsi, igračka petlje ili render programsi obično ne mogu da izvrše `.await` usred kadra; kada proces primi `Ctrl+C`, ubija se direktno u toku izlaza, a stanje terminala se ne stiže vratiti.

`hio_ctrl_c` instalira jednokratni praćalnik signala za [hio](https://crates.io/crates/hio) runtime; beleži `Ctrl+C` (kao i `SIGTERM` na Unix-u) u lock-free latch koji se deli između jezgri, a poslovni kod samo aktivno upituje na kraju svakog kadra.

Preustret signala samo odlaže trenutak završavanja; ne guta zahtev za izlaz. Nakon detekcije signala, pozivač odlučuje da li da vrati terminal, sačuva napredak ili direktno izađe.

## Upotreba

Primer koda pogledati u [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Komanda za pokretanje: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Čeka Ctrl+C i izveštava o rezultatu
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

`watch()` mora da radi unutar hio runtime-a; vraća `false` kada trenutno nema runtime-a, u kom slučaju ponašanje operativnog sistema ostaje nepromenjeno.

### Upitivanje u petlji kadrova

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Nacrtaj jedan kadar, zatim proveri da li je primljen prekid
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` obavlja samo jedno acquire čitanje; ne alokira i ne uzima lock, pa se može pozvati na topom putu svaki kadar.

### Obaveštavanje između jezgri

`flag()` vraća osnovni `hio::signal::ShutdownFlag`; troškovanje kloniranja je jedno uvećanje brojača referenci, pa se može predati drugom izvršnom jezgru ili blokiranom niti za upitivanje.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Predaj flag jezgru koje treba da detektuje izlaz
  while !flag.hit() {
    // ...
  }
}
```

### Izvođenje jednog čišćenja pre izlaska

`watch_with` poziva closure pri prvom primanju signala; pogodan je za vraćanje terminala, flush na disk ili štampu statistike. Ponovljeni signali ga ne pokreću ponovo.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Vrati terminal, sačuvaj napredak
  }));
  // Glavna petlja
}
```

Kada je potrebno praćenje i Unix `SIGTERM`, koristi `watch_shutdown` ili `watch_shutdown_with`.

## Interfejs

### CtrlC

Klonabilan latch i ulaz za praćenje.

- `CtrlC::new()`: kreira neaktivni latch, ne instalira rukovaoc signala.
- `watch()`: instalira `Ctrl+C` praćenje u trenutnom hio runtime-u; vraća da li je instalacija uspešna.
- `watch_shutdown()`: dodatno prati Unix `SIGTERM`; na Windows-u prati samo `Ctrl+C`.
- `hit()`: da li je latch već postavljen signalom ili ručnim zahtevom.
- `set()`: ručno postavljanje; koristi se u testiranju, prilagođenim tasterima ili prosluđivanju drugih izvora izlaska.
- `flag()`: klonira osnovni `ShutdownFlag` za upitivanje sa drugih jezgri.

Svako pozivanje `watch` / `watch_shutdown` instalira nezavisni zadatak praćenja; zadatak pripada trenutnom runtime-u i ostaje tokom celog životnog veka runtime-a.

### watch_with i watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Instalira praćenje u trenutnom runtime-u i izvršava `on_signal` jednom pri prvom primanju signala. Closure se izvršava u zadatku signala i ne sme da blokira; za asinhrono čišćenje treba probuditi poslovni zadatak putem kanala.

Vraćanje `false` znači da trenutno nema hio runtime-a, praćenje nije instalirano.

## Odnos prema hio::signal

Latch direktno koristi `hio::signal::ShutdownFlag`; ne postoji drugi kanal ni lock:

- `CtrlC` je samo tanka omotačka oko `ShutdownFlag`; odgovara za pronalaženje trenutnog runtime drajvera pri `watch`-u.
- Signal backend, eliminisanje duplikata i buđenje između jezgri osigurava `hio::signal`; ovaj crate ne registruje nikakvo globalno stanje.
- Podržani su Unix i Windows; za ostale ciljeve javlja se greška u vreme kompilacije.
