# hio_ctrl_c

Mae rhyngwyneb terfynol, dolen gamed neu raglenni rhwymo'n aml ddim yn gallu `.await` yn hanner ffram; pan dderbyn proses `Ctrl+C`, caiff ei ladd yn uniongyrchol yn hanner allbwn, heb amser i statws y terfynol adfer.

Mae `hio_ctrl_c` yn gosod gwyliwr signal unwaith ar gyfer y weithredfa [hio](https://crates.io/crates/hio), gan nodi `Ctrl+C` (a `SIGTERM` ar Unix) mewn lacheb heb loch a all ei rhannu rhwng craiau; mae cod busnes yn unig angen pwlzio'n weithredol ar ddiwedd pob ffram.

Mae darostwng y signal yn oedi amser gorffen yn unig; nid yw'n llongi cais gadael: ar darganf y signal, mae'r alwwr yn penderfynu pa un adfer y terfynol, cadw cynnydd neu adael yn uniongyrchol.

## Defnydd

Gweler cod arddangosion yn [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Gormod gweithredol: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Aros am Ctrl+C ac adrodd y canlyniad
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

Rhaid i `watch()` weithredu o fewn weithredfa hio; mae dychwelyd `false` yn golygu nad oes gweithredfa ar hyn, ac mae gweithrediad wrth sefyllfa yr OS yn aros heb newid.

### Pwlzio mewn dolen ffram

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Llawndiro ffram, yna gwirio a roddwyd tarfod
    if sig.hit() {
      break;
    }
  }
}
```

Mae `hit()` yn gwneud darlliw acquire unwaith yn unig; dim dosbarthu, dim lochi; gellir ei alw ar y llwybr poeth bob ffram.

### Hysbysiad rhynggryn

Mae `flag()` yn dychwelyd `hio::signal::ShutdownFlag` isgynnil; cost clonio yw nifer gychwain un; gellir ei roi i gryn gweithredol eraill neu fegan gwahardd ar gyfer pwlzio.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Rhoi'r flag i gryn eraill sydd angen teimlo gadael
  while !flag.hit() {
    // ...
  }
}
```

### Gweithredu glanhach unwaith cyn gadael

Mae `watch_with` yn galw'r cau ar y signal cyntaf; addas i adfer y terfynol, glanhau y disg neu argraffu istatysteg; ni chynhyrchir signalau ailadroddus eto.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Adfer y terfynol, cadw cynnydd
  }));
  // Dolen bennaeth
}
```

Pan fo angen golygu Unix `SIGTERM` hefyd, defnyddiwch `watch_shutdown` neu `watch_shutdown_with` yn lle hynny.

## Rhyngwyneb

### CtrlC

Lacheb a gellir ei chlonio a phwynt mynediad gwyliwr.

- `CtrlC::new()`: creu lacheb wrthsefyldu, nid gosod gweithredwr signal.
- `watch()`: gosod gwyliwr `Ctrl+C` ar y weithredfa hio cyfredol; yn dychwelyd a oedd y gosodiad yn llwyddiannus.
- `watch_shutdown()`: golygu `SIGTERM` Unix ychwanegol; ar Windows dim ond `Ctrl+C` yn cael ei wneud gwyli.
- `hit()`: a osodwyd y lacheb gan signal neu ofyniad llaw.
- `set()`: gosod yn llaw; yn gallu cael ei ddefnyddio ar gyfer profi, bysy eraill neu drosglwyddo ffynonellau gadael eraill.
- `flag()`: clonio `ShutdownFlag` isgynnil, ar gyfer cryn eraill i'w wneud pwlzio.

Mae pob alw i `watch` / `watch_shutdown` yn gosod tasg gwylio annibynnol; mae'r tasg yn perthyn i'r weithredfa gyfredol ac yn aros yn y gwyliwr trwy gydad y weithredfa.

### watch_with a watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Gosod gwyliwr ar y weithredfa gyfredol, ac yn gweithred `on_signal` unwaith ar y signal cyntaf. Mae'r cau yn rhedeg yn y tasg signal ac nid yw'n gallu gwrthsefyll; pan fo angen glanhau asincron, dyledd wach tasg gweithredol drwy ffordd.

Mae dychwelyd `false` yn golygu nad oes gweithredfa hio ar hyn; nid yw'r gwyliwr wedi'i osod.

## Perthynas â hio::signal

Mae'r lacheb yn ailddefnyddio `hio::signal::ShutdownFlag` yn uniongyrchol; dim ail set o ffordd neu lochi:

- Mae `CtrlC` dim ond gwrthsefyll tyn `ShutdownFlag`, yn gyfrifol am ganfod gyrrwr y weithredfa gyfredol wrth `watch`.
- Mae cefndir signal, dadleoli ac wach rhynggryn yn cael eu darparu gan `hio::signal`; nid yw'r crate hon yn cofrestru unrhyw statws cyffredinol.
- Cefnoga Unix a Windows; targed eraill yn cynhyrchu gwall cyfnod cyfansoddi.
