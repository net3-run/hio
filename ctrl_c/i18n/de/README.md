# hio_ctrl_c

TUIs, Game-Loops oder Rendering-Programme können in der Regel nicht mitten in einer Frame `.await` aufrufen; wenn der Prozess `Ctrl+C` empfängt, wird er mitten in der Ausgabe direkt abgetötet, bevor der Terminalzustand wiederhergestellt werden kann.

`hio_ctrl_c` installiert einen einmaligen Signal-Listener für die [hio](https://crates.io/crates/hio)-Laufzeitumgebung und schreibt `Ctrl+C` (sowie `SIGTERM` unter Unix) in einen sperrenfreien, über Kerne teilbaren Latch; der Anwendungskodig kann nach jedem Frame einfach aktiv abfragen.

Das Abfangen des Signals verschiebt nur den Zeitpunkt der Beendigung, schluckt aber keine Exit-Anfrage: Nach Erkennung des Signals entscheidet der Aufrufer, ob der Terminalzustand wiederhergestellt, der Fortschritt gespeichert oder direkt beendet wird.

## Verwendung

Democode siehe [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Befehl ausführen: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Auf Ctrl+C warten und das Ergebnis melden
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

`watch()` muss innerhalb der hio-Laufzeitumgebung aufgerufen werden; ein Rückgabewert von `false` bedeutet, dass aktuell keine Laufzeitumgebung vorhanden ist – das Standardverhalten des Betriebssystems bleibt dann unverändert.

### Abfragen im Frame-Loop

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Eine Frame zeichnen und dann prüfen, ob eine Unterbrechung eingegangen ist
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` führt nur einen einzigen acquire-Lesezugriff aus – keine Allokation, kein Lock – und kann im Hot Path pro Frame aufgerufen werden.

### Benachrichtigung über Kernzugriff

`flag()` liefert das zugrunde liegende `hio::signal::ShutdownFlag`; die Klonkosten entsprechen einer Referenzzahl-Erhöhung. Es kann an andere Ausführungskerne oder blockierende Threads zur Abfrage übergeben werden.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Das Flag an Kerne übergeben, die die Beendigung wahrnehmen müssen
  while !flag.hit() {
    // ...
  }
}
```

### Aufräumen vor der Beendigung

`watch_with` ruft den Closure beim ersten Signalempfang auf – ideal zum Wiederherstellen des Terminals, zum Fluschen auf Platte oder zum Anzeigen von Statistiken; wiederholte Signale lösen ihn nicht erneut aus.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Terminal wiederherstellen, Fortschritt speichern
  }));
  // Hauptschleife
}
```

Wenn zusätzlich `SIGTERM` unter Unix überwacht werden soll, stattdessen `watch_shutdown` bzw. `watch_shutdown_with` verwenden.

## Schnittstelle

### CtrlC

Klonbarer Latch und Listener-Einstiegspunkt.

- `CtrlC::new()`: Erzeugt einen idle Latch, installiert keinen Signalhandler.
- `watch()`: Installiert den `Ctrl+C`-Listener in der aktuellen hio-Laufzeitumgebung und gibt an, ob die Installation erfolgreich war.
- `watch_shutdown()`: Überwacht zusätzlich `SIGTERM` unter Unix; unter Windows wird nur `Ctrl+C` überwacht.
- `hit()`: Ob der Latch durch ein Signal oder eine manuelle Anfrage gesetzt wurde.
- `set()`: Manuelles Setzen; für Tests, benutzerdefinierte Tasten oder das Weiterleiten anderer Exit-Quellen verwendbar.
- `flag()`: Klont das zugrunde liegende `ShutdownFlag` für die Abfrage durch andere Kerne.

Jeder Aufruf von `watch` bzw. `watch_shutdown` installiert eine eigenständige Listener-Aufgabe; diese gehört zur aktuellen Laufzeitumgebung und bleibt deren gesamten Lebenszyklus bestehen.

### watch_with und watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Installiert den Listener in der aktuellen Laufzeitumgebung und führt `on_signal` beim ersten Signalempfang einmalig aus. Der Closure läuft in der Signal-Aufgabe und darf nicht blockieren; für asynchrones Aufräumen sollte der Anwendungsauftrag über einen Channel geweckt werden.

Ein Rückgabewert von `false` bedeutet, dass aktuell keine hio-Laufzeitumgebung vorhanden ist und der Listener nicht installiert wurde.

## Verhältnis zu hio::signal

Der Latch wiederverwendet das `hio::signal::ShutdownFlag` direkt – es gibt keine zweite Channel- oder Lock-Schicht:

- `CtrlC` ist lediglich eine dünne Hülle um `ShutdownFlag` und ist dafür zuständig, beim `watch`-Aufruf den aktuellen Laufzeit-Treiber zu finden.
- Signal-Backend, Deduplizierung und Wecken über Kerne werden von `hio::signal` bereitgestellt; dieses Crate registriert keinerlei globalen Zustand.
- Unterstützt Unix und Windows; andere Zielsysteme führen zu einem Compiler-Fehler.
