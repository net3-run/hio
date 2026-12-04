# hio_ctrl_c

Interfaqet terminale, cikle lojërash ose programe renderimi zakonisht nuk mund të bëjnë `.await` mes një kadri; kur procesi merr `Ctrl+C`, ai ndalohej menjëherë në mes të daljes dhe gjendja e terminalit nuk ka kohë të rikthehet.

`hio_ctrl_c` vendos një dëgjues të përkohshëm pasigjesh për kohëzgjatjen [hio](https://crates.io/crates/hio), duke regjistruar `Ctrl+C` (si dhe `SIGTERM` në Unix) në një lëshim pa bllokim të ndarur midis bërësve; kodi i aplikacionit thjesht e kontrollon aktivisht pas çdo kadri.

Ndryshimi i pasigjes vetëm e vonon kohën e ndalimit, nuk e thith kërkesën për dalje: pas zbulimit të pasigjes, e thirrësi vendos të rikthejë terminalin, të ruajë progresin ose të dalë drejtpërdrejt.

## Përdorimi

Kodi shpjegues shihet në [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Urdha e ekzekutimit: `cargo run -p hio_ctrl_c --example watch`

```rust
//! ! Pres Ctrl+C dhe raporton rezultatin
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

`watch()` duhet të ekzekutohet brenda kohëzgjatjes hio; kthimi `false` tregon se nuk ka kohëzgjatje aktuale, dhe në atë rast sjellja e parazgjedhur e sistemit operativ mbetet e pandryshuar.

### Kontrollimi në ciklin e kadrave

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Vizhon një kadr, pastaj konton nëse është marrë ndërprerje
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` bën vetëm një lexim acquire, nuk bën caktim kujtese dhe nuk bllokon, mund të thërrhet çdo kadr në rrugën e nxehtë.

### Njoftimi midis bërësve

`flag()` kthen `hio::signal::ShutdownFlag` bazën; kostoja e klonimit është një numërues referimesh, mund t'i jetë dorëzuar bërësve tjerë ekzekutues ose threads bllokues për kontroll.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Jini flag të bërësve tjerë që kanë nevojë të vërejnë daljen
  while !flag.hit() {
    // ...
  }
}
```

### Ekzekutimi i pastrimit një herë para daljes

`watch_with` thërrret mbylljen kur merr pasigjen për herë të parë, i përshtatshëm për rikthimin e terminalit, shkrimin në disk ose shtypjen e statistikat; pasigjet e përsëritura nuk e rikthejnë atë.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Rikthe terminalin, ruaj progresin
  }));
  // Cikli kryesor
}
```

Kur kërkohet të merrhet njëkohësisht `SIGTERM` i Unix, përdorni `watch_shutdown` ose `watch_shutdown_with`.

## Interfasi

### CtrlC

Lëshim i klonueshëm dhe hyrja e dëgjimit.

- `CtrlC::new()`: krijon një lëshim bosh, nuk vendos përpunues pasigjesh.
- `watch()`: vendos dëgjimin e `Ctrl+C` në kohëzgjatjen aktuale hio, kthen nëse vendosja ka qenë e suksesshme.
- `watch_shutdown()`: dëgjon shtesë `SIGTERM` të Unix, në Windows dëgjon vetëm `Ctrl+C`.
- `hit()`: nëse lëshimi është vendosur nga një pasigje ose një kërkesë manuale.
- `set()`: vendosje manuale, mund të përdoret për testim, shtypje të personalizuara ose parëzimin e burimeve të tjera të daljes.
- `flag()`: klonon `ShutdownFlag` bazën, për t'u kontrolluar nga bërësit e tjerë.

Çdo thirrje e `watch` / `watch_shutdown` vendos një detyrë dëgjimi të pavarur; detyra i përket kohëzgjatjes aktuale dhe mbahet gjatë jetëvepërjetimit të kohëzgjatjes.

### watch_with dhe watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Vendos dëgjimin në kohëzgjatjen aktuale dhe ekzekuton `on_signal` një herë kur merr pasigjen për herë të parë. Mbyllja ekzekutohet në detyrën e pasigjes, nuk mund të bllokojë; kur kërkohet pastrim i vetëdijshëm, duhet të zgjoj detyrën e aplikacionit përmes një kanali.

Kthimi `false` tregon se nuk ka kohëzgjatje hio aktuale, dëgjimi nuk u vendos.

## Marrëdhënia me hio::signal

Lëshimi ripërdor direkt `hio::signal::ShutdownFlag`, nuk ka një sistem të dytë kanalesh ose kllavash:

- `CtrlC` është thjesht një mbështjellje e hollë mbi `ShutdownFlag`, e përgjegjshme për gjetjen e drivereve të kohëzgjatjes aktuale gjatë `watch`.
- Fondi i pasigjeve, heqja e dublikatave dhe zgjimi midis bërësve ofrohen nga `hio::signal`; ky crate nuk regjistron asnjë gjendje globale.
- Mbështet Unix dhe Windows; objektivat e tjera japin gabim në kohën e kompilimit.
