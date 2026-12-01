[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Plattformübergreifende hio-Bibliothek für Prozess-Signal-Monitoring, Hot-Reload und Graceful Shutdown.

Unterschiedliche Betriebssysteme im untersten Layer stellen über `hio_trait::SignalDriver` ein einheitliches Signal-Contract bereit. Darauf aufbauend abstrahiert `hio_signal` die Plattformunterschiede und bietet einen persistenten Mehr-Signal-Stream, ein einmaliges asynchrones Warten, einen einheitlichen Service-Kontrollstrom `Control`, threadübergreifende, sperrfreie Reload- und Shutdown-Flags sowie synchron aktivierte Callback-Monitoring.

Reload und Shutdown sind auf der Contract-Ebene zwei disjunkte Signal-Sets: Unix verwendet `SIGHUP` für Reload, Windows verwendet Konsolenschließereignisse für Shutdown. Ein Daemon interpretiert daher ein geschlossenes Fenster nicht als Hot-Reload und einen Hang nicht als Shutdown.

Ein Aufruf von `watch_with`, `ShutdownFlag::watch` oder `ReloadFlag::watch` schließt die Registrierung der OS-Signalhandler synchron vor der Rückgabe ab. Selbst wenn ein Signal unmittelbar nach der Rückgabe eintrifft, stellt die Backend-Schicht es in der Handle-Warteschlange ein, sodass es in der Lücke vor der ersten asynchronen Aufgabenplanung nicht verloren geht.

## Design-Grundprinzipien

- Null platformabhängige Bedarfskompilierung: Das Paket enthält kein `#[cfg]`; der Code wird einheitlich gegen `SignalDriver` und `SignalSet` geschrieben.
- Kontinuierliches Warten ohne Signalverlust: `Signal` latcht abonnierte Signale über die gesamte Lebensdauer; zwischen zwei `recv`-Aufrufen eintreffende Ereignisse werden beim nächsten Warten sofort zurückgegeben.
- Einheitlicher Kontrollstrom: `Control` empfängt per `recv` gleichzeitig Reload- und Shutdown-Signale und leitet sie als `ControlEvent` aus der Signal-Kategorie ab; liegt ein Signal gleichzeitig in beiden Sets, wird es als Reload behandelt.
- Threadübergreifendes, sperrfreies Polling: `ShutdownFlag` verwendet einen einbytegroßen atomaren Zustand, um Shutdown-Status und konkrete `SignalKind` zu protokollieren; `ReloadFlag` nutzt monoton steigende Generationen, damit mehrere Threads jeweils einen eigenen Cursor für die Reload-Prüfung pflegen.
- Synchrones Aktivieren zur Race-Vermeidung: Das Öffnen der Backend-Überwachung erfolgt vor der Task-Derivation; ist der aktuelle Thread nicht im `hio_exec`-Executor, wird der Handle sofort freigegeben und `SignalError::NoRuntime` zurückgegeben.

## Dateistruktur

| Datei               | Inhalt                                                                              |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Paket-Übersicht und Export öffentlicher Symbole.                                   |
| `src/error.rs`      | `SignalError`-Fehlerdefinition und Konvertierung in `io::Error`.                   |
| `src/signal.rs`     | Persistenter Signal-Stream `Signal`, einmaliges asynchrones Warten und einheitlicher Kontrollstrom `Control`. |
| `src/flag.rs`       | Shutdown-Flag `ShutdownFlag`, Reload-Generation `ReloadFlag`, Task-Guard `SignalWatch` und Callback-Monitoring. |
| `examples/watch.rs` | Demo: Einheitlicher Kontrollstrom, Reload-Generation-Polling und Shutdown-Flag auf einem simulierten Backend. |

## Verwendung und Schnittstelle

```rust
//! Lädt den einheitlichen Service-Kontrollstrom auf einem deterministischen simulierten Backend: Ein einziger [`Control`]-Handle verteilt Reload- und Shutdown-Ereignisse,
//! [`ReloadFlag`] verfolgt die Reload-Generation threadübergreifend, [`ShutdownFlag`] protokolliert das Shutdown-Signal.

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

/// Timeout-Obergrenze für die Wartezeit des Polling-Threads auf das Reload-Signal.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Beide Flags sind geteilte atomare Zustände; Arbeits-Threads können mit unabhängigen Cursoren die Reload-Generation pollen, während der Executor die
  //  Listening-Handles weiterhält; die initiale Generation wird vor dem Thread-Start gelesen, damit eine spätere Thread-Erstellung das erste Reload nicht verpasst.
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

  // Ein einzelner Kontroll-Handle verarbeitet beide Signaltypen: Reload führt zu Weiterlaufen, Shutdown zum Beenden.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Die Signal-Registrierung wird vor dem ersten await synchron abgeschlossen; unmittelbar nach Rückgabe eintreffende Signale werden vom Backend gepuffert und gehen nicht verloren.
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

  // Signale einzeln injizieren und den Executor zwischen zwei Injektionen antreiben, damit jede Zustellung separat beobachtet wird.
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

Die Demo läuft auf einem deterministischen simulierten Backend; die Ausgabe hat die Form `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` ist die vom Polling-Thread beobachtete Generation; je länger gewartet wird, desto eher wird die zweite Reload-Generation sichtbar, daher ist der Wert entweder `Some(1)` oder `Some(2)`.

## Schnittstelle

### Persistenter Signal-Stream

`Signal<D>` stellt `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` und `close` bereit.

- `open` prüft strikt, dass das Set nicht leer und alle Signale vom aktuellen Backend unterstützt sind; andernfalls werden `SignalError::EmptySet` bzw. `SignalError::Unsupported` zurückgegeben.
- `open_supported` bildet den Durchschnitt des angeforderten Sets mit den Backend-Fähigkeiten; ist der Durchschnitt leer, wird `SignalError::Unsupported` zurückgegeben; `shutdown` entspricht `SignalSet::TERM`, `shutdown_all` entspricht `SignalSet::SHUTDOWN`, `reload` entspricht `SignalSet::RELOAD`.

### Einmaliges asynchrones Warten

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` und `reload` aktivieren den Handle während eines einzelnen `await`-Aufrufs und geben ihn beim Return oder bei Abbruch frei. `wait_any` validiert das Eingabeset strikt; die übrigen Komfort-Funktionen filtern automatisch auf den von der aktuellen Plattform unterstützten Teil.

### Einheitlicher Service-Kontrollstrom

`Control<D>` vereint ein Reload-Set und ein Shutdown-Set in einem einzelnen Listening-Handle.

- `open` verwendet die Standard-Kombination: `SignalSet::SHUTDOWN` für Shutdown, `SignalSet::RELOAD` für Reload.
- `with_set` akzeptiert zwei benutzerdefinierte Sets; ist die Vereinigung leer, wird `SignalError::EmptySet` zurückgegeben; unterstützt das Backend keines davon, wird `SignalError::Unsupported` zurückgegeben.
- `set` gibt das tatsächlich aktivierte Signal-Set zurück.
- `recv` wartet auf das nächste Ereignis und liefert `ControlEvent::Reload` oder `ControlEvent::Shutdown(SignalKind)` zurück. Liegt ein Signal im Schnitt beider Sets, wird es als `Reload` behandelt; benutzerdefinierte Sets sollten daher disjunkt bleiben, da andernfalls Shutdown-Signale zu Reload herabgestuft würden.
- Pro Handle darf gleichzeitig nur ein `recv` in Bearbeitung sein; der Driver-Contract registriert pro Handle genau einen Wächter.
- `close` gibt das Listening-Handle frei.

### Threadübergreifende Shutdown- und Reload-Flags

`ShutdownFlag` stellt `new`, `hit`, `kind`, `set`, `set_kind`, `reset` sowie an den aktuellen Executor gebundene `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` bereit.

`ReloadFlag` ist ein monotoner Generationenzähler mit `new`, `epoch`, `trigger`, `changed`, `watch` und `watch_set`. `changed(&mut seen)` aktualisiert den Cursor bei Generationswechsel und liefert `true` zurück; mehrere Threads mit jeweils eigenem Cursor können dieselbe Reload-Generation unabhängig voneinander beobachten, zwischen zwei Polls eintreffende Multiple-Reloads werden zu einer Beobachtung zusammengefasst, der Generationenwert geht jedoch nicht verloren.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` und `watch_control_with` liefern `SignalWatch` zurück. `watch_control_with` ruft über `ControlEvent`-Callbacks auf und ist äquivalent dazu, `Control` synchron zu öffnen und Ereignisse einzeln weiterzureichen. Beim Drop von `SignalWatch` wird die Task gelöst und das Monitoring bleibt aktiv; alternativ können `cancel`, `abort` oder `is_finished` zur aktiven Entfernungs- und Statusabfrage verwendet werden.

### Fehler

`SignalError` unterscheidet vier Zustände: `Io` leitet Systemfehler transparent weiter, `EmptySet` kennzeichnet ein leeres Signal-Set, `Unsupported` bedeutet, dass das Backend die angeforderten Signale nicht unterstützt, `NoRuntime` bedeutet, dass der aktuelle Thread sich nicht im `hio_exec`-Ausführungskontext befindet; es implementiert `From<SignalError> for io::Error`.
