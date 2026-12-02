# hio_ctrl_c

Interfețele de terminal, buclele de joc sau programele de randare de obicei nu pot executa `.await` în mijlocul unui cadru; când un proces primește `Ctrl+C`, este ucis în mijlocul ieșirii și starea terminalului nu apucă să fie restaurată.

`hio_ctrl_c` instalează un ascultător de semnale unic pentru runtime-ul [hio](https://crates.io/crates/hio), înregistrând `Ctrl+C` (și `SIGTERM` pe Unix) într-un latch fără blocare partajat între nuclee; codul de aplicație efectuează poll activ la sfârșitul fiecărui cadru.

Interceptarea semnalului amână doar momentul terminării, nu anulează cererea de ieșire: după detectarea semnalului, apelantul decide să restaureze terminalul, să salveze progresul sau să iasă direct.

## Utilizare

Codul demo se găsește în [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Comanda de rulare: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Așteaptă Ctrl+C și raportează rezultatul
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

`watch()` trebuie să ruleze în runtime-ul hio; returnează `false` dacă nu există un runtime curent, caz în care comportamentul implicit al sistemului de operare rămâne neschimbat.

### Poll în bucla de cadre

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Desenează un cadru, apoi verifică dacă s-a primit o întrerupere
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` efectuează o singură lectură de tip acquire, nu alocares și nu blochează; poate fi apelată în fiecare cadru pe traseul fierbinte.

### Notificare între nuclee

`flag()` returnează `hio::signal::ShutdownFlag` subiacent; costul clonării este o singură incrementare a numărului de referințe și poate fi înmânat altor nuclee de execuție sau firelor de blocare pentru poll.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Înmânează flag-ului altor nuclee care trebuie să fie conșiente de ieșire
  while !flag.hit() {
    // ...
  }
}
```

### Execută o curățare o singură dată înainte de ieșire

`watch_with` apelează closure-ul la prima primire a semnalului; potrivit pentru restaurarea terminalului, scrierea pe disc sau afișarea statisticilor; semnalele repetate nu reîncheie.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Restaurează terminalul, salvează progresul
  }));
  // Bucla principală
}
```

Pentru a asculta și `SIGTERM` pe Unix, folosiți în schimb `watch_shutdown` sau `watch_shutdown_with`.

## Interfață

### CtrlC

Latch clonabil și puncte de intrare pentru ascultare.

- `CtrlC::new()`: creează un latch idle, nu instalează handleri de semnale.
- `watch()`: instalează un ascultător pentru `Ctrl+C` în runtime-ul hio curent; returnează dacă instalarea a reușit.
- `watch_shutdown()`: ascultă în plus `SIGTERM` pe Unix; pe Windows ascultă doar `Ctrl+C`.
- `hit()`: indică dacă latch-ul a fost setat de un semnal sau o cerere manuală.
- `set()`: setare manuală, utilizabilă pentru testare, taste personalizate sau forward către alte surse de ieșire.
- `flag()`: clonează `ShutdownFlag` subiacent, pentru poll de către alte nuclee.

Fiecare apel `watch` / `watch_shutdown` instalează o task de ascultare independentă; taskul aparține runtime-ului curent și persistă pe durata ciclului de viață al runtime-ului.

### watch_with și watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Instalează un ascultător în runtime-ul curent și execută o singură dată `on_signal` la prima primire a semnalului. Closure-ul rulează în taskul de semnale și nu poate bloca; pentru curățare asincronă, treziți taskul de aplicație printr-un canal.

Returnează `false` dacă nu există un runtime hio curent; ascultătorul nu a fost instalat.

## Relația cu hio::signal

Latch-ul reutilizează direct `hio::signal::ShutdownFlag`, fără un al doilea canal sau lock:

- `CtrlC` este doar un wrapper subțire peste `ShutdownFlag`, responsabil cu găsirea driver-ului de runtime curent la `watch`.
- Backend-ul de semnale, deduplicarea și trezirea între nuclee sunt furnizate de `hio::signal`; acest crate nu înregistrează nicio stare globală.
- Suportă Unix și Windows; alte ținte produc eroare la compilare.
