[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Krosplatformová knihovna na sledovanie signálov procesu, prehiavanie a elegantné ukončenie pre hio.

Rôzne operačné systémy v podložnej vrstve poskytujú jednotnú signálovú zmluvu cez `hio_trait::SignalDriver`. Na jej základe `hio_signal` maskuje rozdiely platforiem a ponúka perzistentné viacsignálové prúdy, jednorazové asynchrónne čakanie, jednotný tok riadenia služby `Control`, bezuzamkovacie medzi-vlákenné vlajky pre prehiavanie a ukončenie, ako aj synchronne zbrojené kallbackové sledovanie.

Prehiavanie a ukončenie na vrste zmluvy sú dve navzájom výhradné množiny signálov: Unix používa `SIGHUP` na prehiavanie, Windows používa udalosť zatvorenia konzoly na ukončenie. Démon tak nenechá zavretie okna vyhodnotiť ako prehiavanie, ani odpojenie ako ukončenie.

Volanie `watch_with`, `ShutdownFlag::watch` alebo `ReloadFlag::watch` synchronne dokončí registráciu signálových procesorov operačného systému pred návratom. Ak signál príde okamžite po návrate, backend ho zaradí do fronty handle, takže sa nestratí v medzere pred prvim plánovaním asynchrónnej úlohy.

## Kľúčové dizajnové body

- Nula platformovo podmieneného kompilovania: balíček neobsahuje `#[cfg]`, všeobecne písané pre `SignalDriver` a `SignalSet`.
- Neprerušované čakanie bez straty signálov: `Signal` počas životného cyklu neustále latching odberané signály; udalosti, ktoré prídu v medzere medzi dvomi `recv`, sa okamžite vrátia pri ďalšom čakaní.
- Jednotný tok riadenia: `Control` jedným `recv` prijíma zároveň signály prehiavania aj ukončenia a dekoduje ich podľa kategórie signálu do `ControlEvent`; ak ten istý signál patrí do oboch množín, spracuje sa ako prehiavanie.
- Bezuzamkovanie medzi-vlákenny polling: `ShutdownFlag` jednobajtovým atomickým stavom zaznamenáva, či došlo k ukončeniu a konkrétne `SignalKind`; `ReloadFlag` monotónne rastúcimi generáciami umožňuje viacerým vláknám udržiavať vlastné kurzory na kontrolu prehiavania.
- Synchronné zbrojenie proti závodnému stavu: otvorenie backendového počúvania predchádza odvodeniu úlohy; ak aktuálne vlákno nepobeží na `hio_exec` výkonníkovi, handle sa okamžite uvoľní a vráti sa `SignalError::NoRuntime`.

## Rozloženie súborov

| Súbor | Obsah |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs` | Prehľad balíčka a export verejných symbolov. |
| `src/error.rs` | Definícia chyby `SignalError` a konverzia do `io::Error`. |
| `src/signal.rs` | Perzistentný signálový prúd `Signal`, jednorazové asynchrónne čakanie a jednotný tok riadenia `Control`. |
| `src/flag.rs` | Vlajka ukončenia `ShutdownFlag`, generácia prehiavania `ReloadFlag`, strážca úlohy `SignalWatch` a kallbackové sledovanie. |
| `examples/watch.rs` | Demo jednotného toku riadenia, pollingu generácie prehiavania a vlajky ukončenia na simulovanom backendi. |

## Použitie a rozhranie

```rust
//! Spúšťa jednotný tok riadenia služby na deterministickom simulovanom backendi: jedným handle [`Control`] distribuuje udalosti prehiavania a ukončenia,
//! [`ReloadFlag`] sleduje generácie prehiavania medzi vláknami, [`ShutdownFlag`] zaznamenáva signály ukončenia.

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// Časový limit na čakanie pollujúceho vlákna na signál prehiavania.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Obe vlajky sú zdieľaný atomický stav; pracovné vlákno môže pollovať generáciu prehiavania nezávislým kurzorom, výkonník pokračuje v držaní
  // počúvacieho handle; pred spustením vlákna sa prečíta počiatočná generácia, aby sa pri oneskorenom spustení vlákna nezmeškalo prvé prehiavanie.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // Jeden riadiaci handle spracuje oboj typ signálov: po prejme prehiavania pokračuje, po prejme ukončenia ukončí.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Registrácia signálov sa synchronne dokončí pred prvim await; signál, ktorý príde okamžite po návrate, zaradí backend do fronty a nestratí sa.
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // Signály sa injektujú po jednom a medzi dvomi injekciami sa poháňa výkonník, čo zabezpečí, že každý odovzdanie sa pozoruje samostatne.
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

Demo beží na deterministickom simulovanom backendi, výstup má tvar `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` je generácia pozorovaná pollujúcim vlákom; dlhšie čakanie zobrazí druhé prehiavanie, takže môže byť `Some(1)` alebo `Some(2)`.

## Rozhranie

### Perzistentný signálový prúd

`Signal<D>` ponúka `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` a `close`.

- `open` prísne overuje, že množina nie je prázdna a všetky signály podporuje aktuálny backend; inak vráti `SignalError::EmptySet` alebo `SignalError::Unsupported`.
- `open_supported` vypočíta prienik požadovanej množiny a schopností backendu; ak je prienik prázdny, vráti `SignalError::Unsupported`; `shutdown` zodpovedá `SignalSet::TERM`, `shutdown_all` zodpovedá `SignalSet::SHUTDOWN`, `reload` zodpovedá `SignalSet::RELOAD`.

### Jednorazové asynchrónne čakanie

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` a `reload` počas jedného `await` zbrojú handle a pri návrate alebo zrušení ho uvoľnia. `wait_any` prísne overuje vstupnú množinu, ostatné užitočné funkcie automaticky filtroujú na podmnožinu podporovanú aktuálnou platformou.

### Jednotný tok riadenia služby

`Control<D>` zlúči množinu prehiavania a množinu ukončenia do jedného počúvacieho handle.

- `open` používa predvolenú kombináciu: `SignalSet::SHUTDOWN` pre ukončenie, `SignalSet::RELOAD` pre prehiavanie.
- `with_set` prijíma dve vlastné množiny; ak je zjednotenie prázdne, vráti `SignalError::EmptySet`; ak backend nepodporuje ani jeden, vráti `SignalError::Unsupported`.
- `set` vráti skutočne zbrojenú množinu signálov.
- `recv` čaká na ďalšiu udalosť a vráti `ControlEvent::Reload` alebo `ControlEvent::Shutdown(SignalKind)`. Ak sa množiny prekrývajú, daný signál sa spracuje ako `Reload`, preto vlastné množiny by mali byť disjunkčné, inak sa signál ukončenia zníži na prehiavanie.
- Na jednom handle by mal byť súčasne v behu len jeden `recv`; zmluva výkonníka na každý handle registruje len jeden budič.
- `close` uvoľní počúvaci handle.

### Medzivilkenné vlajky ukončenia a prehiavania

`ShutdownFlag` ponúka `new`, `hit`, `kind`, `set`, `set_kind`, `reset` a viazané na aktuálny výkonník `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all`.

`ReloadFlag` je monotónny generičný počítadlo, ponúka `new`, `epoch`, `trigger`, `changed`, `watch` a `watch_set`. `changed(&mut seen)` pri posune generácie aktualizuje kurzor a vráti `true`; viaceré vlákna si držia vlastné kurzory a nezávisle pozorujú rovnaké prehiavanie, viaceré prehiavania prichádzajúce medzi dvomi pollujúcimi sa zlúčia do jedného pozorovania, ale hodnota generácie sa nestratí.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` a `watch_control_with` vráti `SignalWatch`. `watch_control_with` kallbackuje podľa `ControlEvent`, ekvivalentné synchronnému otvoreniu `Control` a ďalšiemu forwardovaniu po udalosti. `SignalWatch` pri deštrukcii oddelí úlohu a udrží počúvanie platné; tiež možno volať `cancel`, `abort` alebo `is_finished` na proaktívne zrušenie a dopyt po stave.

### Chyby

`SignalError` rozlišuje štyri stavy: `Io` priehľadne forwarduje chýbu spodnej vrstvy systému, `EmptySet` označuje prázdnu signálovú množinu, `Unsupported` označuje, že backend nepodporuje požadovaný signál, `NoRuntime` označuje, že aktuálne vlákno nie je v kontexte výkonníka `hio_exec`, a implementuje `From<SignalError> for io::Error`.
