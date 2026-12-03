# hio_posix

Die POSIX-Gemeinschaftsgrundlage des hio-Runtimes, die die gemeinsamen Unix-Fähigkeiten der Linux- und macOS-Backends bündelt: Systemaufruf-Wiederholung, Socket-Adressen und -Optionen, Unix-Domain-Sockets, Dateisystemaufrufe und Signal-Mapping. Linux-spezifische Topologie-Erkennung, Signal-Engine, Batch-Verzeichnis-Scans, Prozessableitung und Dateibeobachtung werden von [hio_linux_sys](https://docs.rs/hio_linux_sys) bereitgestellt; der portable Teil der Shared-Memory-Mappings und der Kindprozess-Umgebungs-Codierung verbleibt hier; der blockierende Dateipool und der generische Dateivertrag werden von [hio_fsblock](https://docs.rs/hio_fsblock) bereitgestellt.

Die Bereitschaftsschleifen der beiden System-Backends unterscheiden sich, doch die zugrundeliegenden Systemaufrufe sind nahezu identisch. Diese Code an einer Stelle zu bündeln, damit die Backends nur ihre jeweiligen Abschlussmechanismen beibehalten und die Kernel-Adaptierungsunterschiede in `cfg`-Branches zentral ausgedrückt werden.

## Kernmerkmale

- Einmaliges Encodieren von Socket-Adressen: `SockAddrBuf` unterstützt sowohl die Adressen fester Länge von Linux als auch den `sin_len`-Präfix von Darwin; bind, connect, accept und Namensabfragen teilen sich denselben Puffer.
- Beseitigung von drei Unix-Domain-Socket-Kopien: `SockAddrUn`, `bind_fd` und `reclaim_stale` verarbeiten Dateipfade, den abstrakten Linux-Namensraum und die Erkennung verwaister Sockets zentral.
- Vereinheitlichtes Signal-Mapping: Die Konvertierung zwischen POSIX-Signalnummern und `SignalKind` wird nur einmal gepflegt. Die `sigaction`-Handler, Wake-Up-Deskriptor-Slots und die prozessweite Registry von Linux werden von hio_linux_sys bereitgestellt; macOS `kqueue` behält seinen eigenen Installations- und Übertragungsmechanismus.
- Portabler Shared Memory: `PosixShm` vereinheitlicht `MAP_SHARED`-Mappings, Längenvalidierung der Backing-Objekte, Deskriptor-Übernahme und -Freigabe; die Erstellungsmethode wird weiterhin von den jeweiligen Backends bereitgestellt.
- Kindprozess-Grundlage: `encode_env_pair` / `build_envp` schließen die Umgebungs-Codierung vor fork oder `posix_spawn` ab; `proc_kill` sendet Standard-Signale einheitlich.
- Schwache Hook-Registry: `AuxList` verwendet die `WeakHookList` von [hio_slab](https://docs.rs/hio_slab) zur Speicherung von Drain-Hooks; jede Runde werden die überlebenden Hooks in `Rc` aufgewertet und dem Aufrufer übergeben; Callbacks werden nach Beendigung der Borrowing ausgeführt und sind reentrant-zyklisch, tote Hooks werden im selben Drain-Lauf entfernt.

## Feature-Gates

| Feature-Name       | Mitaktiviert | Neue Fähigkeiten                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Leeres Standard-Feature   | Nein       | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | Nein       | `SockAddrBuf`, `sock_name`, Integer-Socket-Optionen, Nonblock-Konfiguration, Listenhilfsfunktionen und explizite `sock_fionread` |
| `tcp`        | `net`    | `iov_dst` und `class_for_hint`                                              |
| `udp`        | `net`    | Datagramm-Verkehrsklasse-Empfangsoption                                                     |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | Nein       | POSIX-Hilfsfunktionen für Öffnen/Synchronisieren/Vorreservieren/Vorschlagen/Bereichslocks/Links                                |
| `signal`     | Nein       | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | Nein       | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | Nein       | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Bei Nicht-Unix-Zielen wird kein Modul kompiliert; die Crate lässt sich weiterhin normal bauen, was Workspace-Slice-Checks erleichtert.

## Dateiaufbau

- `src/lib.rs`: Modulorganisation und Feature-Gates.
- `src/err.rs`: Fehlerfang, Signal-Interruption-Wiederholung und Konstruieren ungültiger Argumente.
- `src/aux.rs`: Auxiliary-Completion-Hook-Registry `AuxList` (basierend auf `hio_slab::WeakHookList`) und Recycling der Wake-Up-Liste.
- `src/guard.rs`: Rohdeskriptor-Hilfsfunktionen `check_raw_fd` und `set_cloexec`.
- `src/net.rs`: Socket-Adressen, Namensabfragen, Integer-Optionen und Send-/Empfangsgrößenklassen.
- `src/uds.rs`: Unix-Domain-Socket-Adressen, Öffnen, Binden und Recycling verwaister Dateien.
- `src/fs.rs`: POSIX-Hilfsfunktionen für Datei- und Verzeichnis-Systemaufrufe.
- `src/signal.rs`: POSIX-Signalnummer- und Signalarten-Mapping, für alle Backends und hio_linux_sys gemeinsam.
- `src/shm.rs`: `MAP_SHARED`-Mappings und Shared-Memory-Deskriptor-Übernahme.
- `src/proc.rs`: Kindprozess-Umgebungs-Codierung und Signal-Sendung.

## Verwendung und Schnittstellen

Die folgenden Beispiele erfordern das `net`-Feature:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // IPv4- und IPv6-Adressen in einem encodiert; bind, connect und accept teilen denselben Puffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Systemaufrufe, die durch Signale unterbrochen werden, werden wiederholt; andere Fehler werden unverändert zurückgegeben.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Geschlossene Deskriptoren werden abgewiesen, um -1 nicht an den Kernel zu übergeben.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socket-Adressen

`SockAddrBuf` fasst sowohl die Adressen fester Länge von Linux als auch den `sin_len`-Präfix von Darwin; `from_addr`, `as_ptr`, `addr_len` und `to_addr` decken bind, connect, accept und Namensabfragen ab.

### Systemaufruf-Wiederholung

`retry_eintr` führt das Closure bei `EINTR`-Rückgabe erneut aus; `retry_eintr_size` behandelt Systemaufrufe, die `isize` zurückgeben; andere Fehler werden sofort als `IoError` zurückgegeben; `interrupted` und `would_block` dienen zur Unterscheidung von Wiederholung und Bereitschaft.

### Deskriptor-Hilfsfunktionen

`check_raw_fd` weist geschlossene Deskriptoren vor der Übergabe an den Kernel ab; `set_cloexec` markiert Deskriptoren als beim Schließen zu beenden.

### Schwache Hook-Registry

`AuxList` registriert Drain-Hooks mit `Weak<dyn AuxDrain>`; `register` fügt hinzu, `reclaim_idle` entfernt tote Einträge nach Kapazität und `has_idle_capacity` dient der Ereignisschleife zur Prüfung, ob ein Drain erforderlich ist.
