[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Een cross-platform bibliotheek voor proces signaalmonitoring, hot reload en elegante shutdown binnen hio.

Verschillende besturingssystemen bieden via `hio_trait::SignalDriver` op het onderliggende niveau een uniforme signaalcontract. Daarbovenop maskeert `hio_signal` de platformverschillen en biedt persistente multi-signaalstromen, eenmalige asynchrone wachtfuncties, een geïntegreerde servicecontrolestroom `Control`, thread-onafhankelijke lockvrije herlaad- en shutdownvlaggen, alsof synchroon geactiveerde callback-monitoring.

Herladen en opschakelen zijn op het contractniveau twee mekaar uitsluitende signaalgroepen: Unix gebruikt `SIGHUP` voor herladen, Windows gebruikt een console-sluitingsevent voor opschakelen. Een daemon interpreteert daardoor het sluiten van een venster niet per ongeluk als hot reload, noch een hangup als opschakelen.

Het aanroepen van `watch_with`, `ShutdownFlag::watch` of `ReloadFlag::watch` voltooit de registratie van de besturingsstelsel-signaalbewerker synchroon vóór de retour. Als een signaal direct na de retour aankomt, wordt het door de backend in de handle-queue geplaatst en gaat het niet verloren in de vensterperiode vóór de eerste planning van de asynchrone taak.

## Ontwerpprincipes

- Geen platform-bijvoorwaardecompileercode: het pakket bevat geen `#[cfg]`, en is uniform geschreven voor `SignalDriver` en `SignalSet`.
- Continue wachtfunctie zonder signaalverlies: `Signal` latched continu aangesloten signalen gedurende zijn levensduur; events die aankomen tussen twee `recv`-aanroepen worden onmiddellijk teruggegeven bij de volgende wachtacties.
- Geïntegreerde controlestroom: `Control` ontvangt zowel herlaad- als opschakelsignalen met één `recv` en parest ze per signaalcategorie als `ControlEvent`; wanneer hetzelfde signaal in beide sets valt, wordt het als herladen behandeld.
- Thread-onafhankelijk polling zonder locks: `ShutdownFlag` gebruikt een enkel-byt atoomstatus om te registreren of er opgeschakeld is en welk `SignalKind`; `ReloadFlag` gebruikt een monotoon stijgende generatie zodat meerdere threads elk een eigen cursor onderhouden om herladen te controleren.
- Synchroon activeren om races te voorkomen: het openen van de backend-monitoring gebeurt vóór taakeenpassing; als de huidige thread de `hio_exec`-executor niet draait, wordt de handle direct vrijgegeven en `SignalError::NoRuntime` teruggegeven.

## Bestandsstructuur

| Bestand             | Inhoud                                                                              |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Pakkniveau-overzicht en export van openbare symbolen.                              |
| `src/error.rs`      | Definitie van `SignalError` en conversie naar `io::Error`.                        |
| `src/signal.rs`     | Persistente signaalstroom `Signal`, eenmalige asynchrone wachtfunctie en geïntegreerde controlestroom `Control`. |
| `src/flag.rs`       | Shutdownvlag `ShutdownFlag`, herlaadgeneratie `ReloadFlag`, taakbewaker `SignalWatch` en callback-monitoring. |
| `examples/watch.rs` | Demonstratie van geïntegreerde controlestroom, herlaadgeneratie-polling en shutdownvlag op een gesimuleerde backend. |

## Gebruik en interface

```rust
//! Drijft een geïntegreerde servicecontrolestroom op een deterministische gesimuleerde backend: met één [`Control`]-handle herlaad- en opschakelings-events distribueren,
//! [`ReloadFlag`] gebruiken om herlaadgeneraties thread-onafhankelijk te traceren, en [`ShutdownFlag`] om opschakelsignalen te registreren.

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

/// Timeout-begrenzing voor de polling-thread die op een herlaadsignaal wacht.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Beide vlaggen zijn gedeelde atoomstatussen; werksthreads kunnen met onafhankelijke cursors op de herlaadgeneratie pollen terwijl de executor de
  // monitoring-handles behoudt; lees de initiële generatie vóór het starten van de thread om te voorkomen dat de eerste herladen gemist wordt bij een late threadstart.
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

  // Eén controlehandle behandelt beide signaaltypes tegelijk: bij herladen blijft draaien, bij opschakelen afsluiten.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Signaalregistratie wordt synchroon voltooid vóór de eerste await; signalen die direct na de retour aankomen, worden door de backend in de wachtrij geplaatst en gaan niet verloren.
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

  // Signaal voor signaal injecteren en de executor tussen twee injecties aansturen, zodat elke aflevering individueel waargenomen wordt.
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

De demonstratie draait op een deterministische gesimuleerde backend, met output van de vorm `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` is de generatie die de polling-thread waarneemt; langer wachten toont pas de tweede herladen, dus het kan `Some(1)` of `Some(2)` zijn.

## Interface

### Persistente signaalstroom

`Signal<D>` biedt `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` en `close`.

- `open` valideert strikt dat de set niet leeg is en dat alle signalen door de huidige backend ondersteund worden; anders wordt respectievelijk `SignalError::EmptySet` of `SignalError::Unsupported` teruggegeven.
- `open_supported` berekent de snijding tussen de aangevraagde set en de backendmogelijkheden; bij een lege snijding wordt `SignalError::Unsupported` teruggegeven. `shutdown` komt overeen met `SignalSet::TERM`, `shutdown_all` met `SignalSet::SHUTDOWN`, en `reload` met `SignalSet::RELOAD`.

### Eenmalige asynchrone wachtfunctie

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` en `reload` activeren de handle tijdens een enkele `await` en release deze bij retour of annulering. `wait_any` valideert de invoer-set strikt; de overige handige functies filteren automatisch naar het subset dat door het huidige platform ondersteund wordt.

### Geïntegreerde servicecontrolestroom

`Control<D>` merge een herlaadset en een opschakelingsset in dezelfde monitoring-handle.

- `open` gebruikt de standaardcombinatie: `SignalSet::SHUTDOWN` voor opschakelen, `SignalSet::RELOAD` voor herladen.
- `with_set` accepteert twee aangepaste sets; een lege vereening geeft `SignalError::EmptySet` terug, en als de backend geen enkele ondersteunt geeft het `SignalError::Unsupported`.
- `set` geeft de daadwerkelijk geactiveerde signaalgroep terug.
- `recv` wacht op het volgende event en geeft `ControlEvent::Reload` of `ControlEvent::Shutdown(SignalKind)` terug. Bij een snijding tussen de sets wordt het signaal als `Reload` behandeld; aangepaste sets moeten daarom disjunct blijven, anders worden opschakelsignalen gedowngraded naar herladen.
- Per handle mag er slechts één `recv` tegelijk in verloop zijn; het driver-contract registreert per handle slechts één wakeup.
- `close` vrijgeeft de monitoring-handle.

### Thread-onafhankelijke shutdown- en herlaadvlaggen

`ShutdownFlag` biedt `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, alsof `watch`, `watch_ctrl_c`, `watch_shutdown` en `watch_shutdown_all` die aan de huidige executor gekoppeld zijn.

`ReloadFlag` is een monotoon generatieteller en biedt `new`, `epoch`, `trigger`, `changed`, `watch` en `watch_set`. `changed(&mut seen)` bijwerkt de cursor en geeft `true` terug wanneer de generatie vooruit gaat; meerdere threads die elk een eigen cursor hebben, kunnen hetzelfde herladen onafhankelijk waarnemen. Meerdere herlades die tussen twee polling-ronden aankomen, worden samengevoegd tot één waarneming, maar de generatiewaarden gaan niet verloren.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` en `watch_control_with` geven `SignalWatch` terug. `watch_control_with` roept per `ControlEvent` de callback aan, wat equivalent is met `Control` synchroon openen en events één voor één doorsturen. Bij destructie van `SignalWatch` wordt de taak gedetacheerd en blijft de monitoring actief; ook `cancel`, `abort` of `is_finished` kunnen aangeroepen worden om proactief de activering te intrekken of de status te raadplegen.

### Fouten

`SignalError` onderscheidt vier statustypes: `Io` forward transparant onderliggende systeemfouten, `EmptySet` staat voor een lege signaalgroep, `Unsupported` staat voor signalen die de backend niet ondersteunt, en `NoRuntime` staat voor het feit dat de huidige thread niet in de `hio_exec`-uitvoeringscontext is; er is een `From<SignalError> for io::Error` implementatie.
