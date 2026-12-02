# hio_bare

Das Bare-Metal- und Unikernel-Backend von hio. Es ersetzt Betriebssystemaufrufe durch einen vom Board-Code bereitgestellten `BarePlatHook`: monotone Uhr, `sevl`/`wfe`-Kurzwartung, `wfi`-Langschlaf und zwischenkernige Unterbrechungen sowie zwei Vollstandsringe für Blockgeräte und Netzwerkkarten. Domänenfähigkeiten wie Volumenaufzählung, Mount-Monitoring, Shared Memory, Task-Isolierung, Konsole und Signale werden über einsteckbare Domänen-Hooks angebunden, ohne alle Geräte in dasselbe Interface zu zwängen.

Der Treiber hängt nur von `core` und `alloc` ab und lässt sich direkt unter `target_os = "none"` kompilieren. Die Einreichung bleibt beim Loop-Thread: Die Laufzeit holt Deskriptoren aus der Submit-Queue und programmiert die Geräte; nach Gerätefertigung wird `BareDoneItem` in den Fertigstellungsring des Hooks zurückgeschrieben. Der Hook führt ausschließlich keine Allokation und keine blockierenden Sperren auf der Interrupt-Seite aus. Domänenhooks werden synchron auf dem Owner-Kern ausgeführt, dürfen kurzzeitig Platinenebene-Sperren halten, aber nicht blockieren oder schlafen.

## Kernmerkmale

- Zwei Submit-Ringe und zwei Fertigstellungsringe: Blockgeräte- und Netzwerk-Anfragen werden getrennt eingereiht; die Platinenebene holt Deskriptoren je Queue ab, und die Interrupt-Seite schreibt Fertigstellungen nach Slot-Key zurück.
- Wachsende Slot-Tabelle nach Bedarf: Der Treiber reserviert beim Start keine Slots; die Kapazität wächst bei der ersten Schreiboperation seitenweise bis zur `sq_cap`-Obergrenze. Die Slot-Adresse bleibt über den gesamten Deskriptor-Lebenszyklus stabil.
- Generation-Counter gegen Wiederverwendung: Bei der Slot-Freigabe wird der Generation-Counter inkrementiert. Späte Fertigstellungen nach Aufgabe-Abbruch werden aufgrund nicht übereinstimmender Generation-Counter als veraltet markiert und treffen nicht auf wiederverwendete Slots.
- Wakeup ohne Verlust: Vor dem Schlafen werden Wakeup-Generation und Fertigstellungscount im selben kritischen Abschnitt geprüft. Kurzwaits nutzen `sevl`/`wfe`, Langwaits nutzen `wfi` plus Kern-zu-Kern-Interrupt.
- Orthogonale Features: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` sind jeweils unabhängig; standardmäßig sind alle deaktiviert und können beliebig kombiniert für `aarch64-unknown-none` und `x86_64-unknown-none` kompiliert werden.
- Austauschbare Domänen-Hooks: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` werden über `BareDriver::set_*_hook` eingehängt; fehlt ein Hook, geben die entsprechenden Funktionen `Unsupported` zurück, und `cap()` deaktiviert die jeweilige Fähigkeit.
- Handle-Besitzprüfung: Mount-Watch- und Signal-Watch-Handles tragen einen Owner-Identifier; werden sie einem anderen Treiber übergeben, wird `InvalidInput` zurückgegeben, sodass keine unbeabsichtigte Änderung fremder Slots stattfindet.
- Keine Standard-Bibliotheksabhängigkeit: Die internen Fehlerimplementierungen der Treiber schreiben `Display` von Hand und wandeln in `hio_trait::IoError` um, wobei die ursprünglichen Statuscodes des Geräts erhalten bleiben; Domänen-Hooks geben direkt `IoResult` zurück, und die öffentliche Schnittstelle blendet interne Fehler-Enumerations aus.

## Dateistruktur

| Datei                    | Inhalt                                                               |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Modul-Exporte und öffentliche Schnittstelle.                         |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` und der portierbare `BareNullHook`.   |
| `src/driver.rs`          | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake` und Slot-Tabelle.|
| `src/future.rs`          | Wartende Operationen: Status, fester Resultat-Puffer, Lese- und Schreibpuffer.|
| `src/error.rs`           | Interne Fehlerklassifikation und Dekodierung des Fertigstellungsstatus.|
| `src/event_queue.rs`     | Gemeinsame Ereignis-Queue für Mounts, Verzeichnisse und Konsole.     |
| `src/op.rs`              | Deskriptor-Befehlskürzel, Optionsbits und Fertigstellungsflaggen.    |
| `src/fs.rs`              | `FsDriver`-Implementierung und `BareFile`.                           |
| `src/fs_bulk.rs`         | `FsBulkDirDriver`-Implementierung: Batch-Verzeichnisse und Volume-Infos.|
| `src/net.rs`             | `NetDriver`-Implementierung, `BareSock`, `BareUnboundSock` und `BareBufPool`.|
| `src/watch.rs`           | `WatchDriver`-Implementierung, `BareDirWatch` und Verzeichnis-Ereignis-Queue.|
| `src/mount.rs`           | `MountWatchDriver`-Implementierung, `BareMountWatch` und Hotplug-Ereignis-Queue.|
| `src/shm.rs`             | `ShmDriver`-Implementierung und `BareShmRegion`.                     |
| `src/proc.rs`            | `ProcSpawnDriver`-Implementierung und Exit-Status-Abfrage.           |
| `src/tty.rs`             | `TtyDriver`-Implementierung, `BareRawGuard` und Konsole-Ereignis-Queue.|
| `src/signal.rs`          | `SignalDriver`-Implementierung, `BareSignal` und Interrupt-Bitmap-Zustellung.|
| `tests/bare_sim.rs`      | Deterministische Simulation: Fertigstellungs-Injektion, Kern-zu-Kern-Interrupts, Timeouts und Abbruch.|
| `tests/bare_ext_sim.rs`  | Domänenhook-Simulation: Volume-Enumeration, Mounts, Shared Pages, Prozesse, Konsole und Signale.|

## Verwendung und Schnittstelle

Die Platinenebene implementiert zuerst den Hook und übergibt dann den Treiber an den Loop-Thread:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Platinenebenen-Hook-Gerüst: Jede Methode liest oder steuert die entsprechende Hardware.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Platinen-Timer lesen
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // sev auslösen
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Wakeup-Generation erneut prüfen, dann wfi oder hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Kern-zu-Kern-Interrupt auslösen
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Ausstehende Block-Fertigstellungen nach out_li verschieben
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Ausstehende Netzwerk-Fertigstellungen nach out_li verschieben
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Der Loop-Thread flushet zuerst die gestuften Deskriptoren, programmiert damit die Geräte und wartet dann auf Fertigstellung oder Cross-Core-Wakeup.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Blockgerät mit item_li[..n] programmieren.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` akzeptiert `Arc<dyn BarePlatHook>`; die Platinenebene kann denselben Hook-Handle für Interrupt-Injektion behalten, während der Loop-Thread weiterhin `Rc<BareDriver>` hält.

### Treiber

- `new` / `new_on`: Erzeugt Treiber und Wakeup-Handle gemäß `DriverCfg`; die Anzahl logischer Processor beträgt standardmäßig null.
- `with_shared_hook`: Erzeugt den Treiber mit einem geteilten Hook, damit die Platinenebene einen Interrupt-Einstiegspunkt beibehalten kann.
- `now_ns`: Liest die monotone Platinen-Uhr und erfüllt zugleich `Clock`.
- `flush_submit`: Verschiebt gestufter Deskriptoren in die abrufbare Submit-Queue; ist `submit_all` falsch, werden pro Durchgang höchstens 32 Einträge verschoben.
- `drain_blk_submit_li` / `drain_net_submit_li`: Holt Deskriptoren je Geräteklasse ab und gibt die Anzahl der geschriebenen Einträge zurück.
- `submit_wait`: Reicht zunächst ein und leert anschließend beide Fertigstellungsringe; ohne Fertigstellung wird je nach Timeout in einen Kurzwait oder `wfi` übergegangen, bei Weckung durch Kern-zu-Kern-Interrupt wird null zurückgegeben.
- `live_slot_cnt` / `stale_cnt` / `reaped_cnt` / `stage_cnt` / `submit_cnt`: Zähler für aktive Slots, veraltete Fertigstellungen, geernte Fertigstellungen, gestufter Deskriptoren und ausstehende Deskriptoren.
- `local_wake`: Gibt das `BareWake` zurück, das auf diesen Loop verweist.

### Plattform und Topologie

- `BarePlatform<H>` implementiert `Platform`: `probe_topo` liefert ein Single-Core-`BareTopo`, `new_driver` konstruiert den Hook mit `H::default()`; Platinen, die Laufzeitparameter benötigen, nutzen `BareDriver::new_on` direkt.
- `BareTopo::with_core_cnt` konstruiert homogene Performance-Kerne; `with_cpu_li` akzeptiert die platineneigene Processor-Tabelle; `pin_current` erfasst den aktuellen Kern, `pin_verify` verifiziert den Eintrag.
- `BareWake` implementiert `RemoteWake`: `wake` inkrementiert die Wakeup-Generation und löst einen Kern-zu-Kern-Interrupt aus; `wake_from_core` verwendet `sev`, wenn der Quellkern der Owner-Kern ist.

### Dateisystem

Ist `fs` aktiviert, wird `FsDriver` implementiert; der Handle-Typ ist `BareFile`, und `Cap::direct_io` ist wahr.

- Öffnen, Lesen, Schreiben, Synchronisieren, Längenanpassen, Vorzuweisen, Access-Hints und Schließen laufen über die Block-Submit-Queue; Puffer und Pfade werden bis zur Fertigstellung von der Aufgabe gehalten.
- `file_stat` und `fs_stat` kopieren das vom Gerät zurückgeschriebene `FileStat` aus dem Slot-Resultat-Puffer; der Ergebnis-Puffer ist fix 128 Byte.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` und `fs_sync_dir` schreiben nur den Status zurück.
- `fs_read_dir` gibt `Unsupported` zurück: Verzeichnis-Einträge enthalten variable Dateinamen, die sich mit dem fixen Deskriptor-ABI nicht darstellen lassen; die Platine benötigt ein eigenes Eintragsformat.

### Netzwerk

Ist `net` aktiviert, wird `NetDriver` implementiert.

- `sock_open` vergibt eine Socket-Nummer und stellt einen Steuer-Deskriptor in die Netzwerk-Submit-Queue; die Optionsbits finden sich im `op`-Modul; `sock_adopt` wandelt einen ungebundenen Handle in einen loop-eigenen `BareSock` um.
- `buf_pool_new` liefert ein `BareBufPool` und protokolliert Chunk-Anzahl und Bytes pro Chunk; null Chunk-Anzahl oder null Bytes pro Chunk wird abgelehnt. `ManagedBuf` ist `Vec<u8>`.
- `sock_close` läuft über den Netzwerk-Fertigstellungsring; nach Abschluss wird der Handle zurückgegeben.

### Beobachtung

Ist `watch` aktiviert, wird `WatchDriver` implementiert.

- `dir_watch_open` speichert Pfad und Filter-Bits; ein leeres Filter wird abgelehnt. Wenn die Platine im Loop-Thread eine Verzeichnisänderung erfasst, ruft sie `inject_dir_event`; der Treiber lacht das Ereignis und weckt die zugehörige Aufgabe.
- Beim Destruieren des Watch-Handles werden eigene Ereignisse und Warteure bereinigt; ohne explizites `dir_watch_close` bleibt nichts zurück.
- `dir_watch_next` holt alle Ereignisse dieses Watch in einem Schritt; bei Aufgabe-Abbruch werden nur Warteure bereinigt, Ereignisse bleiben erhalten.
- `dir_watch_close` ist idempotent; nach dem Schließen werden Ereignisse verworfen, spätere Waits geben `Closed` zurück.
- `proc_wait_exit` und `raw_fd_wait` laufen über den Netzwerk-Fertigstellungsring und decodieren jeweils Exit-Status bzw. Readiness-Flag; sind `proc` aktiviert und ein Hook eingehängt, fragt `proc_wait_exit` zuerst `BareProcHook::wait_exit`; gibt der Hook `Unsupported` zurück, wird auf den Fertigstellungsring zurückgefallen.

### Domänenhooks

Alle Domänen-Hooks werden als `&'static dyn` im Driver gespeichert und über `set_*_hook` eingehängt. Nicht eingehängte Hooks lassen die entsprechenden Aufrufe `Unsupported` zurückgeben; `IoDriver::cap()` setzt das entsprechende Bit auf null; die `CAP`-Konstanten spiegeln weiterhin die Kompilierzeit-Features wider.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` und `volume_info` unterstützen `FsBulkDirDriver`; `mount_list` liefert den initialen Snapshot für Mount-Beobachtung. Verzeichnis-Einträge werden von der platinenebenen Read-Only-Volumenebene direkt erzeugt, ohne über Block-Deskriptoren.
- `MountWatchDriver` (`watch`): `mount_watch_open` befüllt bei der ersten Öffnung den Snapshot per Hook; die Platine meldet Hotplug über `inject_mount_event`, der Treiber aktualisiert den Snapshot und weckt wartende Aufgaben. Übersteigt der Rückstau eines Watch 8 Einträge, wird er zu einem `Overflow` zusammengefasst; der Aufrufer sollte `mount_list` erneut lesen. Der Handle trägt einen Owner-Identifier; Übergabe an einen anderen Treiber ergibt `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` liefert Base-Adresse der Direktabmapping und physischen Handle aus dem reservierten Phys-Pool; der Treiber prüft Alignment und Länge, beim Destruieren von `BareShmRegion` wird das Kontingent über `shm_free` zurückgegeben. Standard-Alignment 4 KiB, `shm_create_aligned` unterstützt bis 16 KiB; `shm_from_raw` übernimmt über `shm_adopt` bereits übertragene Regionen, default gibt `Unsupported` zurück.
- `BareProcHook` (`proc`): `spawn` liefert pid und Standard-Stream-Pipe-Handles; `signal` stellt `ProcSignal` zu; `wait_exit` meldet `ProcExitStatus`; `proc_wait_status` exponiert die Exit-Status-Abfrage.
- `BareConsoleHook` (`tty`): `info` liefert `TtyInfo`; `set_raw` gibt den vor dem Umschalten aktiven Raw-Modus zurück. Beim Destruieren von `BareRawGuard` wird dieser Zustand exakt wiederhergestellt, Nesting ist sicher. Die Platine meldet Tastendrücke, Abort-Taste oder Window-Resizing über `inject_tty_event`; `tty_next_event` weckt wartende Aufgaben.
- `BareSignalHook` (`signal`): Die Interrupt-Routine setzt lediglich Bits in einer atomaren Bitmap; `take_pending` leert sie auf dem Loop-Kern. Der Treiber lacht jedes Signal in die Watch, die es angefordert hat, und weckt die Aufgabe; wiederholte Signale werden zusammengefasst. `inject_signal`/`inject_signal_set` ermöglicht dem Loop-Thread direkte Zustellung. Watch-Handles werden ebenfalls auf den Owner geprüft; externe Handles ergeben `InvalidInput`.

## Deskriptor-ABI

`BareSubmitItem` ist ein 12-feldriger Deskriptor mit `#[repr(C)]` (einschließlich des expliziten `_pad`-Füllfelds); `slot_key` null bedeutet reine Kontrolle ohne Fertigstellungs-Rückgabe. Das `op`-Modul definiert stabile Operationcodes:

- Dateioperationen 1 bis 16, Netzwerkoperationen 32 und 33, Watch-Operationen 48 und 49.
- `flag` trägt Öffnungs-Optionen, Sync-Level, Access-Hints oder Readiness-Richtung; `handle` ist Datei-, Socket-, Watch- oder Prozess-Handle; `off`, `arg0`, `arg1` tragen Offset und zusätzliche Skalare; `addr` und `len` beschreiben den Input, `out_addr` und `out_len` den fixen Output.

`BareDoneItem` ist ein `#[repr(C)]`-16-Byte-Record: `slot_key` verweist auf den Slot, `res` ist Byte-Anzahl, Handle oder negativer Status; `flag` ist Readiness- oder Exit-Flag. Negative Status werden auf `IoError` abgebildet, der Originalcode bleibt erhalten.

