[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Bibliotek for krysplattform overvåking av prosesssignaler, varm omstart og myk avstansning for hio.

Underliggende operativsystemer tilbyr et felles signalkontrakt via `hio_trait::SignalDriver`. Derover skjuler `hio_signal` plattformforskjeller og tilbyr vedvarende flersignalstrømmer, engangsasynkront vent, felles tjenestekontrollflyt `Control`, låsfrie omstart- og avstansningsflagg mellom tråder, samt synkront aktiverte callback-lyttere.

Omstart og avstansning er på kontraktlaget to gjensidig utelukkende signalsett: Unix bruker `SIGHUP` for omstart, Windows bruker konsollstenging for avstansning. Daemoner vil derfor ikke feiltolke en vindustenging som varm omstart, og ikke feiltolke et henging som avstansning.

Kallet av `watch_with`, `ShutdownFlag::watch` eller `ReloadFlag::watch` fullfører synkron registrering av operativsystemets signalhåndterer før det returneres. Et signal som ankommer umiddelbart etter returnering vil også bli køst i hendelen av backenden og tap ikke i vinduet før den første asynkrone oppgaven leveres.

## Designprinsipper

- null plattform-kondisjonell kompilerings: pakken inneholder ingen `#[cfg]`; alt er skrevet mot `SignalDriver` og `SignalSet`.
- Kontinuerlig venting uten signal tap: `Signal` låser fast abonnerede signaler i hele levetiden; hendelser som ankommer mellom to `recv`-kall returneres umiddelbart ved neste venting.
- Felles kontrollflyt: `Control` mottar omstarts- og avstansningssignaler med én `recv` og tolker dem som `ControlEvent` etter signaltype. Når samme signal faller i begge sett, behandles det som omstart.
- Låsfri polling mellom tråder: `ShutdownFlag` bruker en enkeltbayers atomar tilstand for å spore om avstansning har skjedd og hvilken `SignalKind`, mens `ReloadFlag` bruker monotont økende generasjoner slik at flere tråder kan vedlikeholde egne pekere for å sjekke omstart.
- Synkron aktivering mot rasstilstander: lyttingen i backenden åpnes før oppgaveneivering. Hvis den nåværende tråden ikke kjører `hio_exec`-kjører, frigis hendelen umiddelbart og `SignalError::NoRuntime` returneres.

## Filstruktur

| Fil                | Innhold                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Pakkenivåoversikt og eksport av offentlige symboler.                                                            |
| `src/error.rs`      | Definisjon av `SignalError` og konvertering til `io::Error`.                                         |
| `src/signal.rs`     | Vedvarende signalstrøm `Signal`, engangsasynkront vent og felles kontrollflyt `Control`.                         |
| `src/flag.rs`       | Avstansningsflagg `ShutdownFlag`, omstartsgenerasjoner `ReloadFlag`, oppgavevern `SignalWatch` og callback-lytting. |
| `examples/watch.rs` | Demo som kjører felles kontrollflyt, polling av omstartsgenerasjoner og avstansningsflagg på en simuleringsbackend.                          |

## Bruk og API

```rust
//! Kjør felles tjenestekontrollflyt på en deterministisk simuleringsbackend: bruk én [`Control`] hende for å distribuere omstarts- og avstansningshendelser,
//! bruk [`ReloadFlag`] for å spore omstartsgenerasjoner mellom tråder og [`ShutdownFlag`] for å registrere avstansningssignaler.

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

/// Tidsavbrudd for hvor lenge pollingsråden venter på omstartssignal.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Begge flaggene er delt atomar tilstand; arbeidsråder kan poll omstartsgenerasjoner med uavhengige pekere, mens kjører holder
  // lyttehendelen. Les den initiale generasjonen før tråden starter for å unngå å overse den første omstarten hvis tråden starter sent.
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

  // Én kontrollhnde håndterer begge signaltyper samtidig: ved omstart fortsetter kjøringen, ved avstansning avsluttes.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Signalregistreringen fullføres synkront før første await; signaler som ankommer umiddelbart etter returnering køes i backenden og tap ikke.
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

  // Injiser signaler én etter én og kjør kjøberen mellom inject for å sikre at hver leveranse observeres for seg selv.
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

Demoen kjører på en deterministisk simuleringsbackend og gir utdata i formen `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` er generasjonen som pollingsråden observerer; det kreves lengre ventetid før den andre omstarten serkes, så verdien kan være `Some(1)` eller `Some(2)`.

## API

### Vedvarende signalstrøm

`Signal<D>` tilbyr `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` og `close`.

- `open` validerer strengt at settet ikke er tom og at alle signaler støttes av den nåværende backenden, ellers returneres henholdsvis `SignalError::EmptySet` eller `SignalError::Unsupported`.
- `open_supported` beregner skjøningsmengden mellom forespurte sett og backendens muligheter; hvis skjøningsmengden er tom returneres `SignalError::Unsupported`. `shutdown` tilsvarer `SignalSet::TERM`, `shutdown_all` tilsvarer `SignalSet::SHUTDOWN`, og `reload` tilsvarer `SignalSet::RELOAD`.

### Engangsasynkront vent

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` og `reload` aktiverer hendelen under én `await` og frigir den ved returnering eller avlysning. `wait_any` validerer inngangssettet strengt, mens de øvrige praktiske funksjonene automatisk filtrerer til det delsettet som støttes på den nåværende plattformen.

### Felles tjenestekontrollflyt

`Control<D>` slår sammen et omstartssett og et avstansningssett i samme lyttehnde.

- `open` bruker standardkombinasjonen: `SignalSet::SHUTDOWN` for avstansning, `SignalSet::RELOAD` for omstart.
- `with_set` godtar to egendefinerte sett; hvis unionen er tom returneres `SignalError::EmptySet`, og hvis backenden ikke støtter noen av dem returneres `SignalError::Unsupported`.
- `set` returnerer det faktisk aktiverte signalsettet.
- `recv` venter på neste hendelse og returnerer `ControlEvent::Reload` eller `ControlEvent::Shutdown(SignalKind)`. Når settene har felles signaler, behandles signalet som `Reload`; derfor bør egendefinerte sett forblå uoverlappende, ellers nedgraderes avstansningssignaler til omstart.
- Bare én `recv` skal være i gang samtidig per hende; driverkontraktet registrerer bare én vekker per hende.
- `close` frigir lyttehnden.

### Mellomtråds avstansnings- og omstartsflagg

`ShutdownFlag` tilbyr `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, samt `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` som binder til den nåværende kjører.

`ReloadFlag` er en monotont økende generasjonsteller og tilbyr `new`, `epoch`, `trigger`, `changed`, `watch` og `watch_set`. `changed(&mut seen)` oppdaterer pekeren og returnerer `true` når generasjonen går fremover; flere tråder med hver sin peker kan uavhengig observere samme omstart, mens flere omstarter som ankommer mellom to pollinger slås sammen til én observasjon, men generasjonstallet går ikke tapt.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` og `watch_control_with` returnerer `SignalWatch`. `watch_control_with` kaller tilbake per `ControlEvent` og er ekvivalent med å synkront åpne `Control` og deretter videresende hendelsene én etter én. Ved destruksjon separeres `SignalWatch` fra oppgaven mens lyttingen forblir aktiv; man kan også kalle `cancel`, `abort` eller `is_finished` for å aktivt trekke tilbake og avlese status.

### Feil

`SignalError` skiller på fire kategorier: `Io` videresender underliggende systemfeil transparent, `EmptySet` indikerer et tomt signalsett, `Unsupported` indikerer at backenden ikke støtter det forespurte signalet, og `NoRuntime` indikerer at den nåværende tråden ikke har gått inn i `hio_exec`-kjørekonteksten. Det implementeres også `From<SignalError> for io::Error`.
