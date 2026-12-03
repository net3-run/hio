# hio_ctrl_c

Terminálová rozhraní, herní smyčky nebo vykreslovací programy obvykle nemohou v prostředku snímku použít `.await`, proces, který přijme `Ctrl+C`, je uprostřed výstupu přímo zabit a stav terminálu nestihne obnovit.

`hio_ctrl_c` pro běhové prostředí [hio](https://crates.io/crates/hio) nainstaluje jednorázového naslouchače signálů, který `Ctrl+C` (a na Unixu i `SIGTERM`) zaznamená do bezuzamkového přepínače sdíleného napříč jádry; aplikační kód ho stačí po každém snímku zkontrolovat.

Zachycení signálu pouze odloží okamžik ukončení, požadavek na ukončení se nezahoďuje: po detekci signálu rozhoduje volající, zda terminál obnoví, průběh uloží nebo se bezprostředně ukončí.

## Použití

Ukázkový kód viz [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Příkaz pro spuštění: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Čeká na Ctrl+C a nahlásí výsledek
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

`watch()` musí běžet v běhovém prostředí hio; návratová hodnota `false` znamená, že aktuální běhové prostředí neexistuje, v tomto případě se zachová výchozí chování operačního systému.

### Dotazování ve smyčce snímků

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Vykreslí jeden snímek a pak zkontroluje, zda nebylo přijato přerušení
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` provede pouze jedno čtení s akvizicí, nealokuje a neuzamčuje, lze ho volat každý snímek v kritické cestě.

### Oznámení napříč jádry

`flag()` vrací základní `hio::signal::ShutdownFlag`; klonování stojí jedno navýšení referenčního po­čtu a výsledek lze předat jiným prováděcím jádrům nebo blokujícím vlákům pro dotazování.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Předá flag jádru, které potřebuje vědět o ukončení
  while !flag.hit() {
    // ...
  }
}
```

### Jednorázové uklidění před ukončením

`watch_with` zavolá uzavřenou funkci při prvním přijetí signálu, vhodné pro obnovení terminálu, zápis na disk nebo tisk statistik; opakované signály ji nevyvolají znovu.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Obnoví terminál, uloží průběh
  }));
  // Hlavní smyčka
}
```

Pokud je třeba současně naslouchat i Unix `SIGTERM`, použijte místo toho `watch_shutdown` nebo `watch_shutdown_with`.

## Rozhraní

### CtrlC

Klonovatelný přepínač a vstupní body pro naslouchání.

- `CtrlC::new()`: vytvoří nečinný přepínač, nainstaluje žádného naslouchače signálů.
- `watch()`: nainstaluje naslouchače `Ctrl+C` v aktuálním běhovém prostředí hio, vrací, zda instalace proběhla úspěšně.
- `watch_shutdown()`: navíc naslouchá i Unix `SIGTERM`; na Windows naslouchá pouze `Ctrl+C`.
- `hit()`: zda byl přepínač nastaven signálem nebo ručním požadavkem.
- `set()`: ruční nastavení přepínače, vhodné pro testování, vlastní klávesové zkratky nebo přeposílání jiných zdrojů ukončení.
- `flag()`: zduplikuje základní `ShutdownFlag` pro dotazování z jiných jader.

Každé volání `watch` / `watch_shutdown` nainstaluje nezávislou úlohu naslouchání; úloha náleží aktuálnímu běhovému prostředí a perzistuje po celou jeho dobu trvání.

### watch_with a watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Nainstaluje naslouchání v aktuálním běhovém prostředí a při prvním signálu provede `on_signal` jednou. Uzavřená funkce běží v úloze signálu a nesmí blokovat; pro asynchronní uklidění je třeba aplikační úlohu probudit přes kanál.

Návratová hodnota `false` znamená, že aktuální běhové prostředí hio neexistuje a naslouchání nebylo nainstalováno.

## Vztah k hio::signal

Přepínač přímo využívá `hio::signal::ShutdownFlag`, žádný druhý kanál ani uzamčení:

- `CtrlC` je pouze tenká obálka kolem `ShutdownFlag`, zodpovědná za nalezení aktuálního řidiče běhového prostředí při volání `watch`.
- Backend signálů, odstraňování duplicit a probužování napříč jádry poskytuje `hio::signal`; tento crate neregistruje žádný globální stav.
- Podporuje Unix i Windows; ostatní cíle vyvolají chybu v době kompilace.
