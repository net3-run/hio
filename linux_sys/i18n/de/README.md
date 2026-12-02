# hio_linux_sys

Die Linux-spezifische System-Primitive-Basis der hio-Laufzeitumgebung, gemeinsam genutzt von einem `io_uring`-Kompletions-Backend und einem `epoll`-Bereitschafts-Backend: Topologie-Erkennung, Monotone Uhr, Kernel-TLS, Batch-Verzeichnis-Scan, Prozess-Ableitung, anonymer Shared Memory, Signal-Engine sowie datei- und prozessorientiertes Monitoring auf Basis von `inotify` und `pidfd`.

Die beiden Linux-Backends unterscheiden sich in ihren Abarbeitungsmechanismen, die darunterliegenden Systemaufrufe sind jedoch nahezu identisch. Diese Primitives werden an zentraler Stelle gebündelt; die Backends behalten nur den Event-Loop und die Vertragssicherung, Kernel-Unterschiede werden durch `cfg` und Feature-Gates ausgedrückt.

## Kernmerkmale

- Topologie in einem Durchlauf: `probe_cpu_li` liest ausschließlich die vom Kernel gemeldeten Affinitätsmasken und sysfs-Eigenschaften; Container-Cpuset- und `taskset`-Beschränkungen greifen naturgemäß. Große/klere Kerne, NUMA-Knoten und SMT-Gleichkerngruppen werden gemeinsam geparst; `LinuxTopo` und `LinuxClock` implementieren `Topology` und `Clock` direkt.
- Affinität und Uhr entkoppelt: `pin_current` setzt Affinitätsmaske und Speicherstrategie, `confine_current` beschränkt den Thread auf eine CPU-Gruppe mit Beibehaltung der Scheduling-Varianz, `pin_verify` prüft, ob der aktuelle Thread ausschließlich an die Ziel-CPUen gebunden ist, `mono_now_ns` liest `CLOCK_MONOTONIC` in Nanosekunden.
- Kernel-TLS wird 1:1 auf die Kernel-ABI abgebildet: `TlsCryptoInfo` und die drei Record-Key-Strukturen folgen der Byte-für-Byte-Layout von `linux/tls.h`; Größe, Ausrichtung und Offsets werden durch Compile-Time-Assertions validiert, Schlüsselbytes werden beim Aufräumen per volatile-Write auf Null gesetzt. `probe_kernel_tls` cached das Erkennungsergebnis prozessintern einmalig; nach erfolgreichem Schlüssel-Installieren werden `TLS_TX_ZEROCOPY_RO` (5.19+) und `TLS_RX_EXPECT_NO_PAD` (6.0+) best-effort aktiviert – eine Ablehnung durch ältere Kerne beeinträchtigt die Installation nicht.
- Prozessweite Signal-Engine: Der `sigaction`-Handler inkrementiert lediglich den lock-freien Generationszähler und schreibt in den registrierten Wake-Descriptor; `LinuxSignalState` latched die Zustellung je Generation auf ein Pending-Bit; das Installieren (`0 -> 1`) und das Wiederherstellen (`1 -> 0`) teilen sich eine gemeinsame Prozess-Handling-Instanz.
- Einmaliger Verzeichnis-Scan: `read_dir_bulk` iteriert `getdents64` auf einem einzelnen Verzeichnis-Descriptor; jedes Eintrag wird auf demselben Descriptor per `statx` mit Metadaten angereichert, ältere Kerne fallen auf `fstatat` zurück; `volume_info` ermittelt Freiplatz und Case-Folding per `statfs` und `FS_IOC_GETFLAGS`.
- Race-freie Prozessableitung: Pfadsuche, Umgebungsmerge, Parameterkodierung, Validierung ererbter Descriptoren und die Verdrahtung der Standardströme erfolgen vor dem `fork`; der Kindprozess verwendet ausschließlich asynchron signalsychoere Systemaufrufe, ein `execve`-Fehler wird über einen close-on-exec-Fehler-Channel zurückgemeldet und der Kindprozess wird geerbt (reaped).
- Versiegelter anonymer Shared Memory: `shm_create` alloziert per `memfd_create` und versiegelt mit `F_SEAL_SHRINK`, wodurch Namenskonflikte unter `/dev/shm` und Resten nach Abstürzen vermieden werden; `shm_from_raw` prüft vor der Übernahme der Ownership die Gültigkeit des Descriptors.
- Single-Descriptor-Beobachtung: `LinuxDirWatch` hält nur einen nicht blockierenden `inotify`-Descriptor und eine Kernel-Watch-Bezeichnung; Eventnamen werden als Rohbytes geparst; `open_pidfd` und `reap_pidfd` warten per `pidfd` auf den Kindprozess-Exit, ältere Kerne fallen auf `waitpid` zurück.

## Feature-Gates

| Feature-Name | Mitaktivierung | Neu eingeführte Funktionen |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Default-Empty-Feature | Keine | `LinuxSysError`, `topo`-Modul (Topologie, CPU-Affinität, Monotone Uhr) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls` | Keine | Leeres Feature; `SOL_TLS`, `TCP_ULP`, `TLS_*`-Konstanten, Record-Key-Strukturen und `install_ktls_key` werden auf Linux immer kompiliert |
| `proc` | Keine | `proc_spawn`, `proc_kill` |
| `shm` | Keine | `LinuxShm`, `shm_create`, `unsafe shm_from_raw` |
| `signal` | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` und der re-exportierte `POSIX_SUPPORTED` |
| `watch` | Keine | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Für Nicht-Linux-Ziele werden nur das Fehlermodul und `LinuxSysError` kompiliert; alle übrigen Module werden über `cfg` ausgeschlossen. Der Crate-Build funktioniert weiterhin und erleichtert Workspace-Slice-Checks.

## Dateistruktur

- `src/lib.rs`: Modulorganisation und Feature-Gates.
- `src/error.rs`: `LinuxSysError` und die Konvertierung nach `IoError`.
- `src/topo.rs`: Affinitätsmasken, sysfs-Grain/NUMA-Parsing, CPU-Affinität, `parse_cpu_list`, aktuelle CPU, `LinuxTopo`, `LinuxClock` und `mono_now_ns`.
- `src/eventfd.rs`: Erzeugung und Drain des Wake-Counters, der von beiden Linux-Backends geteilt wird.
- `src/volume.rs`: Volume-Block-Geometrie und Case-Folding-Erkennung, geteilt zwischen Batch-Verzeichnis-Scan und Mount-Snapshots.
- `src/ktls.rs`: Kernel-TLS-Konstanten, Record-Key-Strukturen, `probe_kernel_tls` und `install_ktls_key` (werden auf Linux immer kompiliert; das `ktls`-Feature bleibt leer, um die Abhängigkeits-Dag orthogonal zu halten).
- `src/signal.rs`: `sigaction`-Handler, Wake-Descriptor-Slots, prozessweite Registry und Signal-Handles (`signal`-Feature).
- `src/fs_bulk.rs`: `getdents64`-Batch-Scan und `statx`-Metadaten (`fs`-Feature).
- `src/proc.rs`: race-freie `fork`/`execve`-Ableitung, Descriptor-Whitelist und Signal-Zustellung (`proc`-Feature).
- `src/shm.rs`: Zuweisung, Import und Mapping von `memfd`-versiegeltem Shared Memory (`shm`-Feature).
- `src/watch.rs`: `inotify`-Verzeichnisüberwachung, `pidfd`-Warten auf Prozessbeendigung und Poll-Maske für rohe Dateideskriptoren (Feature `watch`); `drive_dir_watch`, `wait_proc_exit` und `wait_raw_fd` bündeln die letzten verbleibenden Unterschiede im Warteablauf der beiden Linux-Backends.
- `src/mount.rs`: `/proc/self/mountinfo`-Snapshot, sortierter Diff und Mount-Beobachtung (`watch`-Feature).

## Verwendung und Schnittstellen

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Liefert ausschließlich logische Kerne, die durch die Kernel-Affinitätsmaske erlaubt sind; Container-Cpuset und taskset greifen naturgemäß.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Bindet den aktuellen Thread und validiert per Rücklese.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotone Nanosekunden-Uhr, Ursprung beliebig, ausschließlich mit Lesewerten derselben Uhr vergleichbar.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologie und Uhr

`probe_cpu_li` liefert die erlaubten logischen Kerne; `LinuxTopo` und `LinuxClock` implementieren `Topology` bzw. `Clock`. `pin_current` bindet den Thread, `confine_current` beschränkt ihn auf eine Kerngruppe mit Beibehaltung der Scheduling-Varianz, `pin_verify` validiert per Rücklese.

### Kernel-TLS

`TlsCryptoInfo` sowie TX/RX-Record-Keys folgen dem `linux/tls.h`-Layout; `probe_kernel_tls` cached das Erkennungsergebnis einmalig, `install_ktls_key` installiert den Schlüssel auf dem Socket.

### Verzeichnis- und Prozess-Beobachtung

`LinuxDirWatch::open` erstellt den `inotify`-Watcher, `drain_event_li` parst Events als Rohbytes; `open_pidfd` und `reap_pidfd` warten auf den Kindprozess-Exit, ältere Kerne fallen auf `waitpid` zurück.

### Shared Memory

`shm_create` alloziert per `memfd_create` und versiegelt mit `F_SEAL_SHRINK`; `shm_from_raw` validiert die Gültigkeit des Descriptors vor der Übernahme.
