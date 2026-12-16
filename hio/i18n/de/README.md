# hio

Fassade einer asynchronen Runtime mit einem Thread pro Kern. Die Anwendung hängt nur von genau diesem einen Crate ab; die Plattform-Backends werden zur Kompilierungszeit statisch ausgewählt: Linux verwendet io_uring oder epoll, macOS kqueue, Windows IOCP und Bare-Metal den vom Board bereitgestellten Completion-Ring.

Paketname und Bibliotheksname sind beide `hio`. Verdrahtungssymbole wie Scheduling-Gruppen, Kanaltyp-Tags und kTLS-Konvertierungen sind mit `#[doc(hidden)]` markiert; Backend-Verträge wie `DriverCfg` und `PollMode` werden nun über `hio::r#trait` exponiert; die öffentliche Oberfläche richtet sich nach den folgenden Modulen.

Ebenen werden bedarfsgesteuert aktiviert: Netzwerk (TCP/UDP/UDS), Dateien, DNS, TLS, HTTP-Client, Signale, Timer, Cross-Core-Scheduling und Kanäle. Kein globales Work-Stealing, kein über Kerne hinweg geteilter Zustand; jeder Kern besitzt seinen eigenen Treiber, Pufferpool und Aufgabenqueue, die Cross-Core-Zusammenarbeit erfolgt ausschließlich über Nachrichten und Wake-ups.

## Kernmerkmale

- Einzelne Abhängigkeit: Die Anwendung schreibt lediglich `use hio::...`, Backends und Domain-Pakete werden statisch über Features zusammengebaut, die Plattformausswahl erfolgt nicht bei jedem Aufruf.
- Kern-exklusiv: Eine `Runtime` treibt einen Kern, Tasks verlangen kein `Send`; Treiber, Pufferpool und Queues überschreiten keine Threads.
- Statische Plattform-Aliase: `PlatPlatform`, `PlatDriver` und `PlatTopo` werden zur Kompilierungszeit an das Zielsystem gebunden; Anwendungscode wird darauf monomorphisiert. `PlatWake` ist das von `local_wake` zurückgegebene Wake-Handle.
- Hardware-Profile: `RuntimeBuilder` leitet Ringtiefe, Warte-Modus und Obergrenze des Blocking-Pools aus Presets und Hardware-Erkennung ab; `Runtime::profile` berichtet die tatsächlich wirksamen Werte.
- Zweimodiger Einstiegspunkt: `Runtime::block_on` manuell gesteuert, `#[hio::main]` und `#[hio::test]` bauen zur Kompilierzeit einen Single-Core- oder SMP-Einstiegspunkt zusammen.
- Orthogonale Features: Netzwerk, Dateien, DNS, TLS, HTTP, Signale, Kanäle und Cross-Core-Grid sind jeweils separat geschaltet; nicht aktivierte Ebenen treten nicht in den Abhängigkeitsgraphen ein.
- Bare-Metal-Fassade: Unter `target_os = "none"` wird mit `#![no_std]` + `alloc` kompiliert; Domänentypen bleiben erhalten, der host-spezifische `Runtime` wird entfernt.

## Verwendung und Schnittstellen

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Single-Core-Runtime erstellen, Event-Loop an den aktuellen Thread binden.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Tasks benötigen kein Send, können Einzel-Thread-Zustände wie Rc und RefCell kapseln.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Single-Core-Runtime

`Runtime::new` wird mit Standardkonfiguration erstellt; für die Angabe von Backend, Profil oder Kern-Pinning wird `RuntimeBuilder` verwendet.

- `RuntimeBuilder::new`: Standardmäßig `Backend::Auto`, `ProfilePreset::Balanced`, kein Kern-Pinning.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` und `Iocp`; wird ein für die aktuelle Plattform nicht unterstützter Loop angegeben, gibt `build` `Unsupported` zurück.
- `preset` / `profile`: Profil auswählen oder ein abgeleitetes `HardwareProfile` direkt einsetzen.
- `pin_cpu` / `pin_li` / `numa_local`: Einzelnen logischen Kern, eine Kerngruppe oder das nächstgelegene NUMA-Knoten pinnen.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: Zeitrad-Skala und Ring-Geometrie.
- `build`: `Runtime` erstellen; vom Kernel abgelehnte Polling- oder Registrierungsvorgänge werden zurückgefallen und von `profile` zutreffend gemeldet.

`Runtime` bietet:

- `block_on`: Future im aktuellen Thread antreiben; während des Eintrags wird der aktive Driver-Kontext installiert.
- `spawn` / `spawn_in`: Reiht `!Send`-Tasks in die Scheduling-Gruppe des aktuellen Kerns ein und gibt einen awaitbaren `JoinHandle` zurück; Scheduling-Gruppen und Quota-Tuning-Komponenten werden aus `hio::rt::tuning` bezogen.
- `spawn_blocking`: Blocking-Closures an den lazily startenden Worker-Thread-Pool des lokalen Kerns übergeben.
- `set_group_share` / `group_share`: Fairen Anteil der Scheduling-Gruppe anpassen.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: Treiber, Fähigkeiten, Profil und Wake-Handles des lokalen Kerns auslesen.
- `current_driver` / `try_current_driver`: Den Driver des aktuellen Kerns innerhalb der Runtime abrufen.

### Signale und Ctrl+C

`hio::signal` stellt Signalströme, einmaliges Warten, Neuladen und Beendigungs-Latches bereit sowie einen implizit an die aktuelle Laufzeitumgebung gebundenen Ctrl+C-Einstiegspunkt. `ShutdownFlag` protokolliert Ctrl+C (`watch_ctrl_c_shutdown` umfasst zusätzlich `SIGTERM` unter Unix) in einem über Kerne hinweg teilbaren Latch; Frameschleifen, die nicht warten können, müssen lediglich zwischen den einzelnen Frames `hit` abfragen.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Aufruf außerhalb der Laufzeitumgebung gibt einen Fehler zurück und wird nicht mehr zu `false` gefaltet.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Terminal wiederherstellen, Zusammenfassung ausgeben und dann beenden.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: Latch erzeugen, abfragen, Signalart lesen sowie manuell setzen und zurücksetzen.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: Lauschen auf der aktuellen Laufzeitumgebung jeweils auf Ctrl+C bzw. Beendigungssignale, die Zustellung im vorhandenen Latch vermerken und einen Backend-`SignalWatch` zurückgeben; Aufruf außerhalb der Laufzeitumgebung gibt einen Fehler zurück.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: Führt bei der ersten Zustellung einmal einen Callback aus; die Aufgabe verbleibt weiterhin bei der aktuellen Laufzeitumgebung.

Beim Verwerfen von `SignalWatch` wird lediglich der Handle aufgehoben; die Überwachungsaufgabe bleibt so lange bestehen, wie die Laufzeitumgebung aktiv ist. Zur Abbruchsteuerung wird `abort` aufgerufen.

### Feste Puffer

`hio::fs` exponiert die bereits vom Backend implementierten Lese-/Schreiboperationen für registrierte Puffer; Aufrufer müssen keine `io_uring`-Typen benennen:

- `fixed_buf`: Gibt an, ob der aktuelle Treiber feste registrierte Puffer verwendet; `epoll`, `kqueue` und IOCP geben `false` zurück, Bare-Metal stellt diese Fassadengruppe nicht bereit.
- `register_buf_li` / `unregister_buf_li`: Registriert einen zusammenhängenden Speicherbereich als festen Puffer; während der Registrierung darf dieser Speicher weder freigegeben noch neu allokiert werden.

Nach der Registrierung wechseln gewöhnliche `read_at` / `write_at`-Aufrufe automatisch zu `READ_FIXED` / `WRITE_FIXED`, wenn der Puffer vollständig in einen registrierten Slot fällt; Puffer, die außerhalb liegen, verwenden weiterhin den normalen Pfad. Feste Übertragungen halten weiterhin die Ownership des Puffers; wird das Future abgebrochen, behält der Treiber den Puffer bis zum Abschluss, daher ist keine zusätzliche Raw-Pointer-Schnittstelle erforderlich. Eine häufige Ursache für Registrierungsfehler ist das locked-memory-Limit des Kernels; in diesem Fall bleibt `fixed_buf` `true`, und der Aufrufer sollte anhand des Rückgabewerts von `register_buf_li` entscheiden, ob er mit der Registrierung fortfährt. `unregister_buf_li` ist `unsafe`: Die Deregistrierung darf erst erfolgen, wenn alle festen Übertragungen abgeschlossen sind.

### Multi-Core und Makro-Einstiegspunkte

`run_each` erzeugt für jeden Kern eine gebundene `Runtime`, führt dieselbe Closure symmetrisch aus und sammelt die Ergebnisse schließlich in Kernreihenfolge.

```rust
use hio_trait::Placement;

// 4 Kerne geben jeweils ihren eigenen Index zurück.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` und `#[hio::test]` werden von [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) unter dem `macro`-Feature wiederausgeliefert. Standardmäßig `mode = "master"`; bei `mode = "each"` läuft auf jedem Kern eine eigene Instanz, der Wert des Kerns 0 wird zurückgegeben.

```rust
use std::io;

// Single-Core-Einstiegspunkt zur Compilezeit assemblieren.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP-Server

Bei Aktivierung des Merkmals `srv` bindet `hio::srv` `hio_srv` an den Treiber der aktuellen Plattform und stellt `Server::bind` sowie `with_ctrl_c` bereit, die implizit die aktuelle Laufzeitumgebung verwenden:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Die zu lauschende Adresse wird am Kern der Laufzeitumgebung gebunden; der Ctrl+C-Latch wird entsprechend installiert.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: Bindung an den Kern der aktuellen Laufzeitumgebung, einen expliziten Netzwerkkern oder einen bereits lauschenden Socket.
- `with_ctrl_c`: Installiert eine ausschließlich von `serve` einmal aktivierte Überwachung von Ctrl+C / `SIGTERM`; entspricht der Übergabe von `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: Rückgabe des explizit parametrisierten `hio_srv::Server`.
- `with_tls` und `serve_h3` werden jeweils durch die Merkmale `srv-tls` bzw. `srv-h3` eingeführt.

### Hardware-Profile

`ProfilePreset` umfasst `Balanced`, `Latency`, `Throughput` und `LowMemory`. `Runtime::profile` liefert die tatsächlich akzeptierte Ringtiefe, `poll_mode`, `napi`, `page_byte` usw. des Treibers; vom Kernel abgelehnte Anfragen erscheinen als Fallback-Werte, der angeforderte Wert wird nicht als Faktum angegeben.

### Modul-Weiterexporte

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` und `hio::tty` exponieren die Typen des jeweiligen Crate gemäß Feature. `hio::rt` stellt `Runtime`, `CoreCtx`, `run_each` sowie statische Plattform-Aliase (inkl. `PlatWake`) bereit; sein `tuning`-Untermodul exponiert Scheduling-Gruppen, Preemption und Kernzustand-Feineinstellungen. `hio::r#trait` stellt Backend-Verträge wie `DriverCfg`, `PollMode` und `SetupTier` bereit. `hio::time` stellt `sleep`, `timeout`, `interval`, `TimerSlot` sowie Wall-Clock-Lesen bereit; `hio::slab` ergänzt Re-Exports von invasiven Listen, `WakerSlot`, `WeakHookList` und verzögerten Queues; `hio::buf` ergänzt Re-Exports von `ManagedBuf` und gepoolten Kopier-Primitiven; `hio::sync` enthält `watch`-Broadcast-Kanäle; `hio::topo` bietet Topologie-Erkennung, verfügbare Kernlisten und Kernbindung. `hio::tcp` stellt zusätzlich `listen`, `listen_reused`, `connect` und `connect_host` bereit; `hio::idle` bietet unter dem `idle`-Feature `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` und `idle_set_on`; `hio::dns` re-exportiert unter dem `tcp`-Feature `connect_happy` und `connect_happy_with`; `hio::tls` re-exportiert `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` und `ktls_compiled`; `hio::cert` aggregiert unter dem `cert`-Feature Re-Exports von `hio_cert` und `hio_cert_trait`; `hio::signal` stellt zusätzlich `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` und `watch_ctrl_c*` bereit. Thread-Kontext-Accessoren und Wake-Hooks werden einheitlich aus der Crate-Wurzel bereitgestellt: `current_driver`, `current_net_core`, `current_resolver` (sowie deren `try_`-Varianten) und `register_wake_hook` / `unregister_wake_hook`.

## Feature-Gating

| Feature    | Mitaktiviert                   | Neue Fähigkeit                                       |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Standard       | `macro`, `epoll`, `uring`       | `Runtime`, Plattform-Aliase, Makro-Einstiegspunkte und Standard-Event-Loop            |
| `macro`    | keine                         | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | keine                         | `hio::sync` Single-Core-Synchronisationsprimitiven   |
| `mesh`     | keine                         | `hio::mesh` Cross-Core-Scheduling                     |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blockierende und asynchrone Kanäle        |
| `net`      | Backend `net`                  | `hio::net` Socket-Basis                              |
| `tcp`      | `net`                           | `hio::tcp` TCP-Streams und Listener                  |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle`: Stapelweise Überwachung inaktiver TCP-Verbindungen mit hoher Dichte (kein Overhead im regulären Hotpath) |
| `udp`      | `net`                           | `hio::udp` Datagramme und Stapel-Sende/Empfang       |
| `uds`      | `net`                           | `hio::uds` Unix-Domain-Sockets                        |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` Resolver                                    |
| `fs`       | Backend `fs`                   | `hio::fs` asynchrone Dateien                          |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls`: TLS-Streams im Userland                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | Single-Core dynamischer Zertifikats-Cache und Ladevertrag in `hio::cert`               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Optionaler Kernel-TLS-Offload nach dem Handshake                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`     | `hio::req` HTTP-Client                                |
| `req-json`   | `req`                           | JSON-Anforderungskörper                              |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv`: HTTP-Server                              |
| `srv-mw`   | `srv`                          | `hio::srv`: Allgemeines HTTP-Middleware                          |
| `srv-tls`  | `srv`, `tls`                   | TLS-Handshake des Servers                              |
| `srv-h2`   | `srv`                           | HTTP/2-Server                                          |
| `srv-h3`   | `srv-tls`, `udp`                | HTTP/3-Server                                          |
| `srv-cert` | `srv-tls`, `cert`              | TLS-Server mit dynamischer Zertifikatsauflösung nach SNI                      |
| `signal`   | `hio_signal`, Backend `signal`     | `hio::signal` Signal-Streams                                 |
| `shm`      | `hio_queue`                     | `hio::shm`-Shared Memory                               |
| `watch`    | Backend `watch`                | `hio::watch` Verzeichnis- und Mount-Beobachtung       |
| `proc`     | Backend `proc`                 | `hio::proc` Kindprozesse                              |
| `tty`      | Backend `tty`                  | `hio::tty` Terminal-Informationen                     |
| `ext`      | `hio_fs`                       | `hio_fs::ext` – Bequemlichkeitssfunktionen für Dateisystemerweiterungen |
| `bare`     | `hio_bare`                      | Bare-Metal-Backend                                    |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Enthält `srv-h2`/`srv-h3`/`srv-cert`, ohne `mock` und `bare` |

Bei `target_os = "none"` lassen sich die Slices `bare`, `net`, `fs`, `watch`, `proc`, `tty` und `shm` kompilieren; der host-spezifische `Runtime` sowie `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` u. a. sind auf der Host-Ebene nicht verfügbar – nach Aktivierung tritt ein Kompilierungsfehler auf (`unresolved import` oder fehlende `std`).
