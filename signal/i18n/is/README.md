[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Þverskiptur stoðbókahópur hio fyrir hlutamerkja hlutadrætti, heita endurhlögun og gráslíka stöðvun.

Undirliggjandi stýrikerfi veita samstillt merkjaviðleit í gegnum `hio_trait::SignalDriver`. Á þessu efri lagi fleygir `hio_signal` undirstöðumismun og veir stöðugan fjölmerkjastraum, einu ferðar óhamlaðan bíð, samstillt þjónustustýringarslag `Control`, lauslausa endurhlögun- og stöðvunarmerki yfir thræði, sem og samstillt ramma með afturkalli hlutadrætti.

Endurhlaðning og stöðvun eru á viðleitlagi tveir gagnstæðir merkjamenigi: Unix notar `SIGHUP` fyrir endurhlögun, Windows notar konsólslúðuratákn fyrir stöðvun. Gæsluhlutiinn skilur því ekki lokaðan glugga sem heita endurhlögun, né glógu sem stöðvun.

Kall á `watch_with`, `ShutdownFlag::watch` eða `ReloadFlag::watch` klárar samstillta skráningu merkjaumfestis stýrikerfis áður en skil kemur. Merki sem kemur strax eftir skil verður einnig raðað í haldrað af undirstöðum og tapast ekki á tíma þar sem óhamlaður hlutur er áður en fyrsta stýring.

## Efnisatriði hönnunar

- Engin undirstöðbundin skilyrðisleg þýðing: pakkinn inniheldur engin `#[cfg]`, allir kóði er ritað samstillt fyrir `SignalDriver` og `SignalSet`.
- Samskiptabíð tapar engum mörkum: `Signal` lokið heldur á skráðum mörkum innan líftíma síns; atburðir sem koma á milli tveggja `recv` kalla verða strax skilaðir við næstu bíð.
- Samstillt stýringarslag: `Control` notar eina `recv` til að móttaka bæði endurhlaðningu og stöðvunarkerfi samtíma, túlkað eftir merkjagrein sem `ControlEvent`; þegar sami merkur fellur í bæði mengi er tekin fram sem endurhlaðning.
- Lauslausa hvatning milli thræða: `ShutdownFlag` notar einn byltja atómaröð til að skrá hvort stöðvun og hvaða `SignalKind`, `ReloadFlag` notar vaxandi kynslóð til að leyfa mörgum thræðum að halda eigin vísun til að athuga endurhlögun.
- Samstillt ramma kemur í veg fyrir keppni: opnun undirstöðum hlutadrættar gerst áður en hlutur er myndaður; ef núverandi þráð er ekki keyra `hio_exec` framkvæmdari, er haldurinn strax sleppt og `SignalError::NoRuntime` skilað.

## Skráauppdráttur

| Skrá                | Innihald                                                                              |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Pakkavís yfirlit og opnar táknútganga.                                                |
| `src/error.rs`      | `SignalError` villuskilgreining og `io::Error` umbreyting.                            |
| `src/signal.rs`     | Stöðugur merkjastreyt `Signal`, einu ferðar óhamlaðin bíð og samstillt stýringarslag `Control`. |
| `src/flag.rs`       | Stöðvunarmerki `ShutdownFlag`, endurhlögunargrein `ReloadFlag`, hlutavarð `SignalWatch` og afturkalli hlutadrætti. |
| `examples/watch.rs` | Sýning á samstilltu stýringarslagi, endurhlögunargreinahvatningu og stöðvunarmerkum á hermaðri undirstöð. |

## Notkun og viðmót

```rust
//! Keyra samstillt þjónustustýringarslag á ákveðinni hermaðri undirstöð: nota eitt [`Control`] hald til að senda endurhlögunar- og stöðvunaratburði,
//! nota [`ReloadFlag`] til að fara eftir endurhlögunargrein milli thræða, [`ShutdownFlag`] til að skrá stöðvunarkerfi.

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

/// Hámarks tímaöryggi fyrir hvatningsþráð sem bíður eftir endurhlögunarkerfi.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Bæði merkin eru deild atómaröð; vinnuþráðir geta notað óháða vísun til að hvata endurhlögunargrein, framkvæmdari heldur áfram að halda
  // hlutadrættahald; lesa upphafsgrein áður en þráðir eru keyrðir til að forðast að glata fyrstu endurhlögun þegar þráðir keyra seint.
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

  // Eitt stýrihald meðhöndlar tvo tegundir merkja samtíma: við endurhlögun heldur keyrslunni áfram, við stöðvun lokar forritinu.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Merkjaskráning klárust samstillt fyrir fyrstu bíð; merki sem koma strax eftir skil eru raðað af undirstöðum og tapast ekki.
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

  // Setja inn merki eitt í einu og drífa framkvæmdari á milli tveggja innsenda, til að tryggja að hvert boð sé sértæklega athugað.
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

Sýningin keyr á ákveðinni hermaðri undirstöð, úttak sýnir `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` er kynslóðin sem hvatningsþráðurinn sá; lengri bíð myndi sýna seinni endurhlögun, svo gæti verið `Some(1)` eða `Some(2)`.

## Viðmót

### Stöðugur merkjastreyt

`Signal<D>` veir `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` og `close`.

- `open` álykur strauðlega að mengið sé ekki tómt og allir merki séu studd af núverandi undirstöð, annars skilað `SignalError::EmptySet` eða `SignalError::Unsupported`.
- `open_supported` skurðar beiðnar mengi við undirstöðugildi; þegar skurðurinn er tómur er skilað `SignalError::Unsupported`. `shutdown` svarar til `SignalSet::TERM`, `shutdown_all` svarar til `SignalSet::SHUTDOWN`, `reload` svarar til `SignalSet::RELOAD`.

### Einu ferðar óhamlaðin bíð

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` og `reload` ramma hald á einni `await` og sleppa við skil eða afbrot. `wait_any` álykur inntaksmengið strauðlega; aðrar auðveldunarförðar skilja sjálfkrafa undirmengi studd af núverandi undirstöð.

### Samstillt þjónustustýringarslag

`Control<D>` sameinar eina endurhlögunarmengi og eina stöðvunarmengi í sama hlutadrættahald.

- `open` notar sjálfgefina samsæt: `SignalSet::SHUTDOWN` fyrir stöðvun, `SignalSet::RELOAD` fyrir endurhlögun.
- `with_set` tekur við tveimur sérsniðnum mengum; samfjölkun tómur skilar `SignalError::EmptySet`, undirstöð stóð engum skilar `SignalError::Unsupported`.
- `set` skilar þeim morkmengi sem raunverulega var rammand.
- `recv` bíður eftir næsta atburði og skilar `ControlEvent::Reload` eða `ControlEvent::Shutdown(SignalKind)`. Þegar mengi skurðast er merkið tekið sem `Reload`, svo sérsniðin mengi eiga að vera ómótstöðug; annars myndi stöðvunarkerfi vera minnt niður í endurhlögun.
- Sama hald eigi að hafa aðeins eitt `recv` í ferli samtíma; viðleit skráir aðeins einn vakaþjónustumað á hvert hald.
- `close` sleppur hlutadrættahaldi.

### Stöðvunar- og endurhlögunarmerki milli thræða

`ShutdownFlag` veir `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, ásamt tengdu núverandi framkvæmdari: `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all`.

`ReloadFlag` er vaxandi kynslóðatali, veir `new`, `epoch`, `trigger`, `changed`, `watch` og `watch_set`. `changed(&mut seen)` uppfærir vísun og skilar `true` þegar kynslóðin gengur framar; margir þráðir með eigin vísun geta sjálfstætt sértakið sömu endurhlögun, margar endurhlögun á milli tveggja hvatninga sameinast í eina athugun, en kynslóðargildi tapast ekki.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` og `watch_control_with` skila `SignalWatch`. `watch_control_with` kallar á afturkall eftir `ControlEvent`, jafngilt því að opna `Control` samstillt og senda atburðum á eftir atburði. `SignalWatch` losar hlut og heldur hlutadrætti gildum við niðurstöðu; einnig er hægt að kalla `cancel`, `abort` eða `is_finished` til að hætta virkni og spyrja stöðu.

### Villur

`SignalError` greinir fjóra stöður: `Io` sendir gegnsæjan undirliggjandi kerfismistök, `EmptySet` merkir tómt morkmengi, `Unsupported` merkir að undirstöð stóð ekki beiðnar merki, `NoRuntime` merkir að núverandi þráð hafi ekki farið inn í `hio_exec` framkvæmdarumferð, og innleiðir `From<SignalError> for io::Error`.
