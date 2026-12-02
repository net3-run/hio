# hio_ctrl_c

Terminalo sąsajos, žaidimo ciklai ar atvaizdavimo programos dažniausiai negali naudoti `.await` kadro viduryje; procesas, gavęs `Ctrl+C`, yra tiesiog sustabdomas viduryje, o terminalo būsena nespėja būti atstatyta.

`hio_ctrl_c` [hio](https://crates.io/crates/hio) runtime įdiegia vienkartinį signalo stebėtoją, kuris `Ctrl+C` (bei Unix `SIGTERM`) užrašo į tarp šerdų bendrinamą be užrakto užraktą; verslo kodas tiesiog aktyviai užklausia po kiekvieno kadro pabaigos.

Signalų blokavimas tik vėlina užbaigimo momentą, bet neperkvalo išeities prašymo: signalą aptikus šaukiantysis pats sprendžia, ar atstatyti terminalą, išsaugoti progresą ar tiesiog išeiti.

## Naudojimas

Demonstracinis kodas – [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Paleidimo komanda: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Laukti `Ctrl+C` ir pranešti apie rezultatą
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

`watch()` turi būti vykdoma hio runtime viduje; grąžinama `false` reiškia, kad runtime šiuo metu nėra, o OS numatytoji elgsenė lieka nepakeista.

### Užklausa kadro cikle

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Piešti vieną kadą, tada patikrinti, ar gautas nutraukimas
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` atlieka tik vieną acquire skaitymą, naskaito atminties, neįtraukia užrakto – tinka šaukti kas kadra karštajame kelyje.

### Tarp šerdų pranešimas

`flag()` grąžina pagrindinį `hio::signal::ShutdownFlag`; klonavimo kaina – vienas nuorodų skaičiaus didinimas, jį galima perduoti kitimoms atlikimo šerdims ar blokuojantiems viengyvims užklausoje.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Perduoti `flag` kitoms šerdims, kurios turi reaguoti į išeitį
  while !flag.hit() {
    // ...
  }
}
```

### Vieno kartos valymas prieš išeitį

`watch_with` pirmą kartą gavus signalą iškviečia uždarymą, tinka terminalo atstatymui, disko užrašymui ar statistikos spausdinimui; kartotiniai signalai daugiau nei kartą neiššaukia.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Atstatyti terminalą, išsaugoti progresą
  }));
  // Pagrindinis ciklas
}
```

Kai reikia vienu metu stebėti Unix `SIGTERM`, naudokite `watch_shutdown` ar `watch_shutdown_with`.

## Interfeisas

### CtrlC

Klonuojamas užraktas ir stebėtojo įėjimo taškas.

- `CtrlC::new()`: sukuria tuštą užraktą, signalo tvarkytojas nediégiamas.
- `watch()`: esamame hio runtime įdiegia `Ctrl+C` stebėtoją, grąžina, ar diegimas pavyko.
- `watch_shutdown()`: papildomai stebi Unix `SIGTERM`, Windows stebi tik `Ctrl+C`.
- `hit()`: ar užraktas jau buvo nustatytas signalu arba rankiniu prašymu.
- `set()`: rankinis nustatymas, tinka testavimui, pritaikytos mygtukai ar kiti išeities šaltiniai.
- `flag()`: suklonuoti pagrindinį `ShutdownFlag`, kad kitos šerdys galėtų jį užklausti.

Kiekvienas `watch` / `watch_shutdown` iškvietimas įdiegia nepriklausomą stebėtojo užduotį; užduotis priklauso esamam runtime ir išlieka visą runtime gyvavimo ciklą.

### watch_with ir watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Esame runtime įdiegia stebėtoją, pirmą kartą gavus signalą vieną kartą išvykdo `on_signal`. Uždarymas vykdomas signalo užduotyje, negali blokuoti; asinchroniniam valymui reikia per kanalą pabudinti verslo užduotį.

Grąžinama `false` reiškia, kad hio runtime nėra, stebėtojas nediégiamas.

## Santykis su `hio::signal`

Užraktas tiesiogiai naudoja `hio::signal::ShutdownFlag`, antros kanalų ar užrakto sistemos nėra:

- `CtrlC` – tik plonas `ShutdownFlag` apvalymas, atsakingas už esamo runtime vairuotojo paiešką `watch` metu.
- Signalų galinė dalis, deduplikacija ir tarp šerdų pabudinimas – `hio::signal` užtikrina; šis crate neįregistruoja jokių globalių būsenų.
- Palaikomas Unix ir Windows; kitiems tikslams kompiliavimo metu klaida.
