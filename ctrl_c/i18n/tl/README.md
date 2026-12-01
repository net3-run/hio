# hio_ctrl_c

Karaniwang hindi makapag-`.await` ang mga terminal interface, game loop, o rendering program sa gitna ng frame; kapag tinanggap ng proseso ang `Ctrl+C`, kinukuwanta agad ito sa gitna ng output, at hindi na ma-restore ang estado ng terminal.

Nag-a-install ang `hio_ctrl_c` ng one-time signal listener para sa [hio](https://crates.io/crates/hio) runtime, na nirekord ang `Ctrl+C` (at `SIGTERM` sa Unix) sa isang lock-free latch na ma-share sa iba't ibang core; simpleng mag-poll lang ang business code pagkatapos ng bawat frame.

Ang pag-intercept ng signal ay nagpapaatras lamang ng oras ng termination; hindi ito kinakain ang exit request: pagkatapos ma-detect ang signal, ang caller ang nagdedecide kung mag-restore ng terminal, mag-save ng progress, o direktang mag-exit.

## Paggamit

Makita ang demo code sa [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Utos ng pagtaas: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Maghintay ng Ctrl+C at ulat ng resulta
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

Dapat tumakbo ang `watch()` sa loob ng hio runtime; ang pagpapaalam ng `false` ay nangangahulugang walang runtime sa kasalukuyan, at ang default na gawain ng operating system ay nananatiling hindi nababago.

### Pag-poll sa loop ng frame

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Gumuhit ng isang frame, pagkatapos tingnan kung may tinanggap na interrupt
    if sig.hit() {
      break;
    }
  }
}
```

Isang acquire read lamang ginagawa ng `hit()`, walang allocation, walang lock; maaaring tumawag nito sa bawat frame sa hot path.

### Pag-notify sa ibang core

Bumabalik ang `flag()` ng `hio::signal::ShutdownFlag` sa baba; ang halaga ng clone ay isang reference count, at maaaring ipasa sa ibang execution core o blocking thread para sa pag-poll.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Ipasa ang flag sa ibang core na kailangan ng pag-alam ng pag-exit
  while !flag.hit() {
    // ...
  }
}
```

### Isang beses na pag-linis bago ang pag-exit

Tumatawag ang `watch_with` ng closure sa unang tinanggap na signal; angkop ito para sa pag-restore ng terminal, pag-flush ng disk, o pag-imprint ng statistics. Ang paulit-ulit na signal ay hindi muli madaus.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // I-restore ang terminal, i-save ang progress
  }));
  // Pangunahing loop
}
```

Kung kailangan ring pantayin ang Unix `SIGTERM`, gumamit ng `watch_shutdown` o `watch_shutdown_with`.

## Interpyis

### CtrlC

Cloneable latch at entry point ng listener.

- `CtrlC::new()`: Lumilikha ng idle latch, walang signal handler na naa-install.
- `watch()`: Nag-a-install ng `Ctrl+C` listener sa kasalukuyang hio runtime; bumabalik kung tagumpay ang pag-install.
- `watch_shutdown()`: Dagdag na pantaan ang Unix `SIGTERM`; sa Windows, pantaan lamang ang `Ctrl+C`.
- `hit()`: Kung naka-set na ang latch mula sa signal o manual request.
- `set()`: Manual na pag-set; maaari gamitin sa pagsusubok, custom na key, o pagpapa-forward ng ibang exit source.
- `flag()`: Kopyahin ang `ShutdownFlag` sa baba para sa pag-poll ng ibang core.

Bawat tawag sa `watch` / `watch_shutdown` ay nag-a-install ng sariling listen task; ang task ay pagkakatawa sa kasalukuyang runtime at nananatili sa buong lifecycle nito.

### watch_with at watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Nag-a-install ng listener sa kasalukuyang runtime at nag-e-execute ng `on_signal` sa unang tinanggap na signal. Ang closure ay tumatakbo sa loob ng signal task, hindi maaaring mag-block; kung kailangan ng asynchronous na pag-linis, gamitin ang channel para magbangon ng business task.

Ang pagpapaalam ng `false` ay nangangahulugang walang hio runtime sa kasalukuyan, at hindi naa-install ang listener.

## Ugnayan sa hio::signal

Direktang ginagamit ng latch ang `hio::signal::ShutdownFlag`; walang ikalawang set ng channel o lock:

- Ang `CtrlC` ay manipis na wrapper lamang sa `ShutdownFlag`, na responsibilidad nito ang paghahanap ng current runtime driver noong `watch`.
- Ang signal backend, deduplication, at cross-core wake-up ay binibigyang-handa ng `hio::signal`; ang crate na ito ay hindi nagre-register ng anumang global state.
- Sinusuportahan ang Unix at Windows; ang ibang target ay may error sa compile time.
