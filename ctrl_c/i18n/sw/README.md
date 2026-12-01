# hio_ctrl_c

Interfeesi ya terminali, mzunguko wa mchezo au programu ya rendering kwa kawaida haziwezi `.await` katikati ya fremu; mchakato unapopokea `Ctrl+C`, unashushwa papo hapo kati ya matokeo, na hali ya terminali haitoshi muda kurejeshwa.

`hio_ctrl_c` huweka msikilizaji wa ishara mmoja tu kwa runtime ya [hio](https://crates.io/crates/hio), na inarekodi `Ctrl+C` (pamoja na `SIGTERM` ya Unix) katika kizindio kisicho na kizituo kinachoweza kushirikiwa kati ya vichwa; kodi ya biashara inaweza tu kufanya ukaguzi wa mzunguko baada ya fremu kila inapomalizika.

Kukamata ishara kunasogeleza muda wa kumaliza tu, hakiiba ombi la kurudi: baada ya kutambua ishara, mtumiaji ndiye anayeamua kurejesha terminali, kuhifadhi maendeleo au kurudi moja kwa moja.

## Matumizi

Kodi ya mifano inapatikana katika [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Amri ya uendeshaji: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Subiri Ctrl+C na ripoti matokeo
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

`watch()` lazima iwekwe kwenye runtime ya hio; kurudi `false` linamaanisha hakuna runtime kwa sasa, na tabia chache ya mfumo wa operesheni inabaki kama ilivyo.

### Ukaguzi wa Mzunguko Katika Mzunguko wa Fremu

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Tolea fremu moja, kisha angalia kama ishara ya kusoza imewekwa
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` inafanya sote kusoma moja la acquire, haiundishi, haichuki kizituo, inaweza kutumika kila fremu katika njia ya joto.

### Taarifa Kati ya Vichwa

`flag()` inarudi `hio::signal::ShutdownFlag` ya chini; gharama ya kukopi ni hesabu ya marejeleo moja tu, inaweza kupewa vichwa vingine vinavyotengeneza au mipaka inayosimama kufanya ukaguzi.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Pata flag kwa vichwa vingine vinavyohitaji kutambua kurudi
  while !flag.hit() {
    // ...
  }
}
```

### Safisha Mmoja Kabla ya Kurudi

`watch_with` inakagua kufungia mara ya kwanza ishara inapopokelewa, inafua kurejesha terminali, kuondoa data kwenye diski au kutoa takwimu; ishara za ripita hazisogele tena.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Rejesha terminali, hifadhi maendeleo
  }));
  // Mzunguko mkuu
}
```

Unapotaka kufuatilia `SIGTERM` ya Unix pamoja, tumia `watch_shutdown` au `watch_shutdown_with`.

## Kiolesura

### CtrlC

Kizindio kinachoweza kuzikopiwa na mlango wa msikilizaji.

- `CtrlC::new()`: itengeneze kizindio uliopo, usiweke mtetevi wa ishara.
- `watch()`: uweke msikilizaji wa `Ctrl+C` kwenye runtime ya hio ya sasa, rudi kama uwekaji umeondoka.
- `watch_shutdown()`: uweke pia msikilizaji wa `SIGTERM` ya Unix, Windows inasikiliza `Ctrl+C` tu.
- `hit()`: kizindio kimeandikishwa kwa ishara au ombi la mkono?
- `set()`: weka mkono, inaweza kutumika kwa uchujaji, toli za kikamari au kueneza vyanzo vingine vya kurudi.
- `flag()`: kope chini `ShutdownFlag`, kwa vichwa vingine kufanya ukaguzi.

Kila ukita `watch` / `watch_shutdown` huweka msikilizaji mstari mmoja; kazi inasikiri runtime ya sasa na inabaki katika mzunguko wa runtime.

### watch_with na watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Uweke msikilizaji kwenye runtime ya sasa, na ugute `on_signal` mara moja ishara inapopokelewa kwa mara ya kwanza. Kufungia linatumika katika kazi ya ishara, halikusimamishi; ukichukua sakafu ya usafirishaji, unapaswa kuumiza kazi ya biashara kupitia mchanganyiko.

Kurudi `false` linamaanisha hakuna runtime ya hio, msikilizaji hauweki.

## Uhusiano na hio::signal

Kizindio kinatumia tena `hio::signal::ShutdownFlag` moja kwa moja, hakuna mchanganyiko wa pili au kizituo:

- `CtrlC` ni tu uingizi mdogo wa `ShutdownFlag`, inayodhibiti kugundua driver ya runtime ya sasa wakati wa `watch`.
- Ntango ya ishara, ukokotoaji wa usafirishaji na kuumiza vichwa vingine zinatolewa na `hio::signal`; crate hii hairekodi hali ya chini yoyote.
- Inaruhusu Unix na Windows; lengo lingine linapiga kosa wakati wa usindikaji.
