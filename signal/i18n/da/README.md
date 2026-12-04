[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

hios bibliotek til platformuafhængig overvågning af processsignaler, hot reload og kontrolleret nedlukning.

De forskellige underliggende operativsystemer tilbyder en ensartet signalkontrakt eksternt via `hio_trait::SignalDriver`. Oven på dette abstraherer `hio_signal` platformforskellene væk og tilbyder vedvarende multisignalstrømme, asynkron engangsventning, den ensartede tjenestekontrolstrøm `Control`, låsefri genindlæsnings- og nedlukningsflag på tværs af tråde samt callback-overvågning, der armeres synkront.

Genindlæsning og nedlukning er allerede på kontraktniveau to gensidigt udelukkende signalmængder: Unix bruger `SIGHUP` til genindlæsning, mens Windows bruger konsollukkebegivenheden til nedlukning. En daemon vil derfor hverken fejlfortolke lukning af et vindue som hot reload eller et hangup som nedlukning.

Kald til `watch_with`, `ShutdownFlag::watch` eller `ReloadFlag::watch` registrerer synkront operativsystemets signalhåndtering, før de returnerer. Selv hvis et signal ankommer umiddelbart efter retur, sætter backenden det i håndtagets kø, så det ikke går tabt i perioden, før den asynkrone opgave planlægges første gang.

## Designprincipper

- Ingen platformsspecifik betinget kompilering: Pakken indeholder ikke `#[cfg]` og er gennemgående skrevet op imod `SignalDriver` og `SignalSet`.
- Kontinuerlig ventning uden tabte signaler: `Signal` fastholder løbende abonnerede signaler gennem hele sin levetid, og hændelser, der ankommer mellem to `recv`-kald, returneres straks ved næste ventning.
- Ensartet kontrolstrøm: `Control` modtager både genindlæsnings- og nedlukningssignaler med ét `recv`-kald og opløser dem til `ControlEvent` efter signalkategori; hvis det samme signal tilhører begge mængder, behandles det som en genindlæsning.
- Låsefri polling på tværs af tråde: `ShutdownFlag` bruger en atomisk tilstand på én byte til at registrere, om der er sket nedlukning, samt den konkrete `SignalKind`, mens `ReloadFlag` bruger en monotont stigende generation, så flere tråde hver kan vedligeholde en markør og kontrollere genindlæsninger.
- Synkron armering forebygger race conditions: Backendovervågningen åbnes, før opgaven startes; hvis den aktuelle tråd ikke kører `hio_exec`-eksekveringsmotoren, frigives håndtaget straks, og `SignalError::NoRuntime` returneres.

## Filstruktur

| Fil | Indhold |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs` | Oversigt over pakken og eksport af offentlige symboler. |
| `src/error.rs` | `SignalError`-fejldefinition og konvertering til `io::Error`. |
| `src/signal.rs` | Den vedvarende signalstrøm `Signal`, asynkron engangsventning og den ensartede kontrolstrøm `Control`. |
| `src/flag.rs` | Nedlukningsflaget `ShutdownFlag`, genindlæsningsgenerationen `ReloadFlag`, opgavevagten `SignalWatch` og callback-overvågning. |
| `examples/watch.rs` | Demonstration af den ensartede kontrolstrøm, polling af genindlæsningsgenerationer og nedlukningsflaget på en simuleret backend. |

## Brug og grænseflader

```rust
//! Kør den ensartede tjenestekontrolstrøm på en deterministisk simuleret backend: brug ét enkelt [`Control`]-håndtag til at fordele genindlæsnings- og nedlukningshændelser,
//! brug [`ReloadFlag`] til at spore genindlæsningsgenerationer på tværs af tråde, og brug [`ShutdownFlag`] til at registrere nedlukningssignaler.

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

/// Maksimal timeout for pollingtråden, mens den venter på et genindlæsningssignal.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Begge flag er delt atomisk tilstand, så arbejdstråde kan polle genindlæsningsgenerationer med uafhængige markører, mens eksekveringsmotoren fortsat besidder
  // overvågningshåndtaget; læs den indledende generation, før tråden startes, så den første genindlæsning ikke går tabt, hvis tråden starter sent.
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

  // Ét kontrolhåndtag håndterer begge signaltyper: Ved genindlæsning fortsætter kørslen, og ved nedlukning afsluttes den.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Signalregistreringen fuldføres synkront før det første await, og signaler, der ankommer umiddelbart efter retur, sættes i kø af backenden i stedet for at gå tabt.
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

  // Injicér signalerne ét ad gangen, og kør eksekveringsmotoren mellem hver injektion for at sikre, at hver levering observeres separat.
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

Demonstrationen kører på en deterministisk simuleret backend og producerer output i stil med `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` er den generation, pollingtråden observerede; det kræver længere ventetid at se den anden genindlæsning, så værdien kan være `Some(1)` eller `Some(2)`.

## Grænseflader

### Vedvarende signalstrømme

`Signal<D>` tilbyder `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` og `close`.

- `open` kontrollerer strengt, at mængden ikke er tom, og at alle signaler understøttes af den aktuelle backend; ellers returneres henholdsvis `SignalError::EmptySet` eller `SignalError::Unsupported`.
- `open_supported` danner fællesmængden mellem den ønskede mængde og backendens muligheder og returnerer `SignalError::Unsupported`, hvis fællesmængden er tom; `shutdown` svarer til `SignalSet::TERM`, `shutdown_all` svarer til `SignalSet::SHUTDOWN`, og `reload` svarer til `SignalSet::RELOAD`.

### Asynkron engangsventning

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` og `reload` armerer håndtaget i løbet af én enkelt `await` og frigiver det ved retur eller annullering. `wait_any` validerer inputmængden strengt, mens de øvrige hjælpefunktioner automatisk filtrerer den til den delmængde, der understøttes på den aktuelle platform.

### Ensartet tjenestekontrolstrøm

`Control<D>` samler en genindlæsningsmængde og en nedlukningsmængde i samme overvågningshåndtag.

- `open` bruger standardkombinationen: `SignalSet::SHUTDOWN` til nedlukning og `SignalSet::RELOAD` til genindlæsning.
- `with_set` accepterer to brugerdefinerede mængder; hvis foreningsmængden er tom, returneres `SignalError::EmptySet`, og hvis backenden slet ikke understøtter nogen af signalerne, returneres `SignalError::Unsupported`.
- `set` returnerer den signalmængde, der faktisk er armeret.
- `recv` venter på næste hændelse og returnerer `ControlEvent::Reload` eller `ControlEvent::Shutdown(SignalKind)`. Hvis et signal ligger i mængdernes fællesmængde, behandles det som `Reload`; brugerdefinerede mængder bør derfor være disjunkte, da et nedlukningssignal ellers nedgraderes til en genindlæsning.
- Der bør kun være ét `recv`-kald undervejs ad gangen for samme håndtag, for driverkontrakten registrerer kun én waker pr. håndtag.
- `close` frigiver overvågningshåndtaget.

### Flag til nedlukning og genindlæsning på tværs af tråde

`ShutdownFlag` tilbyder `new`, `hit`, `kind`, `set`, `set_kind`, `reset` samt `watch`, `watch_ctrl_c`, `watch_shutdown` og `watch_shutdown_all`, som er bundet til den aktuelle eksekveringsmotor.

`ReloadFlag` er en monoton generationstæller og tilbyder `new`, `epoch`, `trigger`, `changed`, `watch` og `watch_set`. `changed(&mut seen)` opdaterer markøren og returnerer `true`, når generationen er avanceret; flere tråde kan hver have deres egen markør og dermed uafhængigt observere samme genindlæsning. Flere genindlæsninger, der ankommer mellem to pollinger, samles til én observation, men generationsværdien går ikke tabt.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` og `watch_control_with` returnerer `SignalWatch`. `watch_control_with` laver callback efter `ControlEvent` og svarer til at åbne `Control` synkront og derefter videresende hver hændelse. Når `SignalWatch` destrueres, frakobles opgaven, mens overvågningen forbliver aktiv. Aktiv desarmering og statuskontrol kan desuden udføres ved at kalde `cancel`, `abort` eller `is_finished`.

### Fejl

`SignalError` skelner mellem fire tilstande: `Io` videresender transparent den underliggende systemfejl, `EmptySet` angiver en tom signalmængde, `Unsupported` angiver, at backenden ikke understøtter de ønskede signaler, og `NoRuntime` angiver, at den aktuelle tråd ikke er gået ind i `hio_exec`-eksekveringskonteksten. Desuden implementeres `From<SignalError> for io::Error`.
