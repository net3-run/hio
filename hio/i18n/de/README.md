# hio

Die asynchrone Runtime-Fassade pro Kern/Thread. Anwendungen hängen nur von diesem einen Crate ab; der Plattform-Backend wird zur Compilezeit statisch festgelegt: Linux nutzt io_uring oder epoll, macOS nutzt kqueue, Windows nutzt IOCP, Bare-Metal nutzt den vom Board bereitgestellten Completion-Ring.

Ebenen werden bedarfsgesteuert aktiviert: Netzwerk (TCP/UDP/UDS), Dateien, DNS, TLS, HTTP-Client, Signale, Timer, Cross-Core-Scheduling und Kanäle. Kein globales Work-Stealing, kein über Kerne hinweg geteilter Zustand; jeder Kern besitzt seinen eigenen Treiber, Pufferpool und Aufgabenqueue, die Cross-Core-Zusammenarbeit erfolgt ausschließlich über Nachrichten und Wake-ups.

## Kernmerkmale

- Einzelne Abhängigkeit: Die Anwendung schreibt lediglich `use hio::...`, Backends und Domain-Pakete werden statisch über Features zusammengebaut, die Plattformausswahl erfolgt nicht bei jedem Aufruf.
- Kern-exklusiv: Eine `Runtime` treibt einen Kern, Tasks verlangen kein `Send`; Treiber, Pufferpool und Queues überschreiten keine Threads.
- Statische Plattform-Aliase: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` werden zur Compilezeit an das Zielsystem gebunden; Geschäftskode wird entsprechend monomorphisiert.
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
- `spawn` / `spawn_in`: `!Send`-Tasks in die Scheduling-Gruppe des lokalen Kerns einreihen; gibt ein abwartbares `JoinHandle` zurück.
- `spawn_blocking`: Blocking-Closures an den lazily startenden Worker-Thread-Pool des lokalen Kerns übergeben.
- `set_group_share` / `group_share`: Fairen Anteil der Scheduling-Gruppe anpassen.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: Treiber, Fähigkeiten, Profil und Wake-Handles des lokalen Kerns auslesen.
- `current_driver` / `try_current_driver`: Den Driver des aktuellen Kerns innerhalb der Runtime abrufen.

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

### Hardware-Profile

`ProfilePreset` umfasst `Balanced`, `Latency`, `Throughput` und `LowMemory`. `Runtime::profile` liefert die tatsächlich akzeptierte Ringtiefe, `poll_mode`, `napi`, `page_byte` usw. des Treibers; vom Kernel abgelehnte Anfragen erscheinen als Fallback-Werte, der angeforderte Wert wird nicht als Faktum angegeben.

### Modul-Weiterexporte

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` und `hio::tty` stellen gemäß Feature die Typen der jeweiligen Crate bereit. `hio::time` bietet `sleep`, `timeout` und `interval`; `hio::topo` bietet Topologie-Erkennung, Liste der verfügbaren Kerne und Kernbindung.

## Feature-Gating

| Feature    | Mitaktiviert                   | Neue Fähigkeit                                       |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Standard     | `macro`                         | `Runtime`, Plattform-Aliase und Makro-Einstiegspunkte |
| `macro`    | keine                         | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | keine                         | `hio::sync` Single-Core-Synchronisationsprimitiven   |
| `mesh`     | keine                         | `hio::mesh` Cross-Core-Scheduling                     |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blockierende und asynchrone Kanäle        |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Backend `net`                  | `hio::net` Socket-Basis                              |
| `tcp`      | `net`                           | `hio::tcp` TCP-Streams und Listener                  |
| `udp`      | `net`                           | `hio::udp` Datagramme und Stapel-Sende/Empfang       |
| `uds`      | `net`                           | `hio::uds` Unix-Domain-Sockets                        |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` Resolver                                    |
| `fs`       | Backend `fs`                   | `hio::fs` asynchrone Dateien                          |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS-Streams                                |
| `req`      | `tcp`, `dns`, `tls`, `fs`     | `hio::req` HTTP-Client                                |
| `req-json`   | `req`                           | JSON-Anforderungskörper                              |
| `signal`   | `hio_signal`                    | `hio::signal` Signal-Streams                          |
| `shm`      | `chan`                          | `hio::shm` Shared Memory                              |
| `watch`    | Backend `watch`                | `hio::watch` Verzeichnis- und Mount-Beobachtung       |
| `proc`     | Backend `proc`                 | `hio::proc` Kindprozesse                              |
| `tty`      | Backend `tty`                  | `hio::tty` Terminal-Informationen                     |
| `ext`        | `fs`, `net`-Erweiterungen      | Erweiterte Datei- und Socket-Optionen                |
| `pass`       | `uds`                           | Unix-Domain-Deskriptorübergabe                       |
| `bare`     | `hio_bare`                      | Bare-Metal-Backend                                    |
| `full`       | Alle                            | Vollständige Assemblierung                           |

`target_os = "none"` erlaubt nur die Slices `bare`, `net`, `fs` und `watch`: Die host-spezifischen `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` und `mock` sind auf Bare-Metal nicht verfügbar; bei Aktivierung liefert `compile_error!` eine eindeutige Diagnose.
