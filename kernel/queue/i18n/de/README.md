# hio_queue

Sperrfreie Warteschlangen und prozessübergreifende Shared-Memory-Komponenten für die hio-Laufzeit. Bereitgestellt werden begrenzte Ringpuffer, Übergaben mit Kapazität 1, unbegrenzte segmentierte Warteschlangen, intrusive verkettete Listen sowie Ringpuffer und seitenbasierte Slabs auf Shared-Memory-Mappings. Auf der Aufweckseite stehen ein dreistufiges Flag, topologiebewusstes Backoff, prozessinternes Warten auf Adressen sowie prozessübergreifende Futex- und Wait-on-Address-Treiber zur Verfügung.

Die Warteschlangen verwenden ausschließlich atomare Operationen und Systemaufrufe der Plattform und keine globalen Sperren. Prozessinterne Ringpuffer, Ein-Slot- und segmentierte Warteschlangen werden einheitlich über die Schnittstelle `RawQueue` abgebildet, sodass Selektoren und Wartelogik den konkreten Warteschlangentyp nicht unterscheiden müssen.

## Benchmarks

${ ./bench.md }

## Zentrale Merkmale

- Isolierung von Cache-Zeilen: `CachePad` richtet Daten an der Cache-Zeilengröße der Zielarchitektur aus (128 Byte bei x86_64, aarch64, arm64ec und powerpc64). Produzenten- und Konsumentenzeiger liegen in unterschiedlichen Zeilen, wodurch False Sharing vermieden wird.
- Begrenzte Ringpuffer: Die Slot-Arrays von `SpscRing`, `MpscRing` und `MpmcRing` sind entsprechend der logischen Kapazität angelegt. Ticketnummern überspringen in jeder Runde die ungenutzten Positionen am Ende, und Produzenten lesen auf dem Schnellpfad keinen Konsumentenzeiger. `SpscRing` und `LazySpscRing` unterstützen stapelweises Einfügen und Entnehmen, `MpscRing` stapelweises Entnehmen; `LazySpscRing` alloziert vor dem ersten Schreibzugriff keinen Slot-Speicher.
- Übergabe über einen Slot: `OneSpsc` verwendet einen einzelnen Slot und ein atomares Statuswort, `OneMpsc` und `OneMpmc` zwei Slots und Ticketnummern. Die logische Kapazität ist fest auf 1 eingestellt, der Speicher ist inline angeordnet, und es wird kein Heap-Speicher alloziert.
- Segmentierte Warteschlangen: Die Kapazität von `SpscSeg`, `MpscSeg` und `MpmcSeg` ist unbegrenzt. SPSC- und MPSC-Blöcke umfassen 128 Slots, MPMC-Blöcke 63 Slots. Vollständig gelesene Blöcke wandern in einen Reservepool, sodass im stationären Zustand nicht wiederholt der Allokator aufgerufen wird. Jeder MPMC-Slot besitzt einen der Zustände `WRITE`, `READ` und `DESTROY`; der letzte Leser gibt den gesamten Block frei. Produzenten beanspruchen Ticketnummern per CAS. Der Produzent des letzten verfügbaren Slots installiert den Nachfolgeblock vor dem Schreiben des Werts, und Konsumenten entnehmen nur veröffentlichte Slots. Dadurch überspringt ein langsamer Produzent bei der Blocksuche keinen bereits freigegebenen Block. Für unbegrenzte MPMC gibt es außerdem `MpmcShardSeg` mit Aufteilung nach Produzenten-Threads: 16 unabhängige `MpmcSeg`-Lanes behalten jeweils das vollständige Freigabeprotokoll bei, sodass Produzenten und Konsumenten nicht mehr um dieselbe Ticketzeile konkurrieren. Konsumenten durchsuchen anhand der `used`-Bitmap nur tatsächlich genutzte Lanes. Shard-Lanes werden bei Bedarf installiert und zwischenspeichern jeweils nur 1 / 2 Reserveblöcke. Ein leerer Kanal mit `MpscShardSeg` / `MpmcShardSeg` belegt etwa 1,2 KB / 0,9 KB (`u64`-Nutzlast), ein `SegFifo` mit einer Lane etwa 2,0 KB / 1,4 KB. Ungenutzte Lanes allozieren keine Nachrichtenblöcke; bei jeder genutzten Lane werden die Lane-Struktur und der erste Block erst beim ersten Senden alloziert (bei `u64`: 512 Byte für die Lane-Struktur und 2072 / 1024 Byte für einen Block).
- Intrusives MPSC: `IntrusiveMpsc` bettet `MpscNode` in das jeweilige Anwendungsobjekt ein. Das Einfügen erfolgt mit einem einzigen `swap`; das Entnehmen liefert `PopRes::Item`, `PopRes::Empty` oder `PopRes::Busy`, und `drain_batch` verarbeitet Knoten stapelweise.
- Aufweck-Flag: `AwakeFlag` verwaltet die drei Zustände `IDLE`, `NOTIFIED` und `AWAKE`. `mark_notified` kehrt direkt zurück, wenn das Ziel bereits wach ist. Ist noch ein Aufwecken eines anderen Aufrufers unterwegs, wird zunächst auf den Abschluss seiner Inanspruchnahme gewartet. Wurde diese zurückgezogen, erfolgt eine erneute Inanspruchnahme mit Systemaufruf. `reset_to_idle` meldet ein mit dem Einschlafen konkurrierendes Aufwecken zurück und verhindert so verlorene Aufweckvorgänge.
- Einheitliches Sleep-Gate: `SleepGate` bündelt den Gate-Zustand, das Cache-Zeilen-Padding und die Paarung von `light_barrier` / `heavy_barrier` zur gemeinsamen Nutzung durch Selektoren, Laufzeitkern und UI-Schleifen. Die Zustände lauten `IDLE`, `ARMED`, `PENDING` und `SIGNALED`: Nach einer Inanspruchnahme verbleibt das Gate zunächst in `PENDING`; nur ein erfolgreiches Aufwecken setzt `SIGNALED`, bei einem Fehlschlag wird zu `ARMED` zurückgekehrt. Wer eine noch nicht abgeschlossene Inanspruchnahme sieht, wartet daher auf deren Abschluss, statt ein nicht zugestelltes Aufwecken als erfolgte Benachrichtigung zu behandeln. Bei einem fehlgeschlagenen Aufwecken zieht `AwakeFlag` das `NOTIFIED`-Bit zurück, damit ein Wiederholungsversuch nicht an der eigenen vorherigen Markierung scheitert.
- Einmalige Übergabe: `oneshot` veröffentlicht Wert und Aufwecksignal mit einem einzigen `fetch_or`, sodass der Empfänger beides mit einem einzigen Lesevorgang übernehmen kann. Blockierender und asynchroner Betrieb, Zeitüberschreitungen und Abbrüche werden unterstützt.
- Backoff und Parken: `Backoff` und `BackoffCfg` arbeiten mit zweistufigen Budgets für Spinning und Yielding. Die Standardwerte werden anhand der Architektur und der Anzahl verfügbarer CPUs gewählt; `set_cfg` kann die globale Konfiguration überschreiben. Das Modul `park` stellt die prozessinternen Operationen `wait`, `wait_timeout`, `wake_one` und `wake_all` sowie `Doorbell` für eine gepaarte asymmetrische Barriere bereit.
- Rohe Warteschlangenschnittstelle: `RawQueue` vereinheitlicht Einfügen, Entnehmen sowie Längen- und Kapazitätsabfragen. `RawSelectQueue` ruft mit `try_select` ein Token ab und verschiebt Elemente mit `read_token`; MPMC-Implementierungen belegen den Slot bereits in der Select-Phase.
- Der Layout-Fingerabdruck des Shared-Memory-Headers wird lokal mit FNV-1a berechnet; gemeinsam genutzte Ringpuffer und Slabs verwenden keine Hash-Bibliothek. `ihash` wird ausschließlich für den Cache der Wartetabelle benannter Semaphore unter Windows verwendet.
- Prozessübergreifendes Warten: `OsSharedPark` implementiert `SharedPark` aus [hio_trait](https://atomgit.com/net3/hio/blob/main/trait/src/shm.rs). macOS verwendet `os_sync_wait_on_address`, Linux `FUTEX_WAIT_BITSET` mit Fristen auf Basis einer monotonen Uhr. `ShmParkTable` und `ShmParkCtx` legen die Wartezähltabelle im gemeinsamen Mapping ab und rechnen Offsets anhand seiner Basisadresse um.
- Shared-Memory-Ringpuffer und -Slab: `ShmSpscRing` und `ShmMpscRing` stellen interne Zeiger als Byte-Offsets relativ zur Basisadresse des Mappings dar und können daher in verschiedenen Prozessen an unterschiedlichen virtuellen Adressen angehängt werden. `ShmPagedSlab` ermöglicht Snapshot-Lesevorgänge mithilfe fester Seiten, Bitmaps und eines generationenbasierten Seqlocks.

## Feature-Gating

| Feature | Zusätzlich aktiviert | Zusätzliche Fähigkeiten |
| --------- | --------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `default` | `std`、`shm` | Aktiviert beide folgenden Features |
| `std` | `hio_trait/std`、`thiserror?/std`、`libc`、`ihash`（nur Windows） | Prozessinternes Warten auf Adressen und Doorbells (`park`, `Doorbell`, `OsSharedPark`), einmalige Übergabe mit `Oneshot`, Konvertierung von `ShmError` in `std::io::Error` sowie Erkennung der Backoff-Konfiguration anhand der CPU-Anzahl; die Wartetabelle benannter Semaphore auf Windows-Zielen verwendet `ihash` |
| `shm` | Bindet `thiserror` ein | `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmError`, `ShmSlabHdr` sowie die Konstanten `TAG_LIVE` / `TAG_RETIRED` / `GEN_MAX` |

Ist `std` deaktiviert (`--no-default-features`), wird das gesamte Paket mit `#![no_std]` + `alloc` kompiliert: Prozessinterne Ringpuffer, Ein-Slot-Warteschlangen, segmentierte Warteschlangen, intrusives MPSC, `Backoff`, `AwakeFlag` sowie `ShmParkTable`/`ShmParkCtx` bleiben verfügbar. Die Yield-Phase des Backoffs wird durch `core::hint::spin_loop()` ersetzt, und Barrieren verwenden ausschließlich Hardware-`fence`-Operationen. `park`, `Doorbell`, `OsSharedPark` und die Konvertierung in `std::io::Error` entfallen. Wird zusätzlich `shm` deaktiviert, entfallen auch Shared-Memory-Ringpuffer, Shared-Memory-Slabs, `ShmError` und die Abhängigkeit von `thiserror`; der Abhängigkeitsbaum enthält dann weder `std` noch `libc` oder `windows-sys`.

## Dateiaufbau

Nur Implementierungen, die extern über ihren Pfad referenziert werden, behalten `pub mod` (`backoff`, `barrier`, `park`, `spin_stats`). Alle übrigen Module sind privat; öffentliche Elemente werden einheitlich flach aus dem Crate-Stamm reexportiert.

- `src/lib.rs`: Moduldeklarationen, Feature-Gating und öffentliche Exporte.
- `src/raw.rs`: Die Traits `RawQueue` und `RawSelectQueue`.
- `src/pad.rs`: Der an Cache-Zeilen ausgerichtete Wrapper `CachePad`.
- `src/lap.rs`: Ticketnummernberechnung und Slot-Abbildung für begrenzte Ringpuffer.
- `src/spsc_ring.rs`: Begrenzter SPSC-Ringpuffer und Variante mit verzögerter Allokation.
- `src/mpsc_ring.rs`: Begrenzter MPSC-Ringpuffer.
- `src/mpmc_ring.rs`: Begrenzter MPMC-Ringpuffer.
- `src/one.rs`: SPSC-, MPSC- und MPMC-Warteschlangen mit Kapazität 1.
- `src/seg_spsc.rs`: Unbegrenzte segmentierte SPSC-Warteschlange.
- `src/seg_mpsc.rs`: Unbegrenzte segmentierte MPSC-Warteschlange mit einer einzigen Ticketkette und globalem FIFO über alle Produzenten hinweg.
- `src/seg_shard.rs`: Gemeinsamer Lane-Mechanismus für aufgeteilte MPSC- und MPMC-Warteschlangen: Thread-Lane-Cache, Tabelle mit 16 Slots und verzögerter Installation, Konkurrenz bei der Erstinstallation, Wiederverwendung von Reserveblöcken, Bitmap-Scan und Zerstörung (`std`-Feature).
- `src/seg_mpsc_shard.rs`: Variante der unbegrenzten MPSC-Warteschlange mit Aufteilung nach Produzenten-Threads, 16 unabhängigen `MpscSeg`-Lanes, FIFO innerhalb eines Threads und ohne Reihenfolgengarantie zwischen Threads (`std`-Feature).
- `src/seg_mpmc.rs`: Unbegrenzte segmentierte MPMC-Warteschlange mit einer einzigen Ticketkette und globalem FIFO über alle Produzenten hinweg.
- `src/seg_mpmc_shard.rs`: Variante der unbegrenzten MPMC-Warteschlange mit Aufteilung nach Produzenten-Threads und 16 unabhängigen `MpmcSeg`-Lanes. Konsumenten durchsuchen alle Lanes; innerhalb eines Threads gilt FIFO, zwischen Threads gibt es keine Reihenfolgengarantie (`std`-Feature).
- `src/intrusive.rs`: Intrusive MPSC-Warteschlange und Knoten.
- `src/awake.rs`: Dreistufiges Aufweck-Flag.
- `src/sleep_gate.rs`: Das Sleep-Gate `SleepGate` einschließlich des Zustands `PENDING` für noch nicht abgeschlossene Inanspruchnahmen.
- `src/oneshot.rs`: Einmalige Übergabe eines einzelnen Werts mit `OneshotTx`, `OneshotRx` und `oneshot` (`std`-Feature).
- `src/backoff.rs`: Backoff durch Spinning und Yielding.
- `src/park.rs`: Prozessinternes Warten auf Adressen, Aufwecken und Doorbells (`std`-Feature).
- `src/barrier.rs`: Speicherbarrieren an Aufweckgrenzen. `light_barrier` / `heavy_barrier` bilden ein asymmetrisches Paar (unter Linux benötigt der Hot Path bei registriertem expedited `membarrier` keine Hardware-Fences; unter Windows werden `compiler_fence` und auf dem Cold Path `FlushProcessWriteBuffers` verwendet). `sc_fence` ist der einzelne harte Fence des symmetrischen SC-Protokolls. `light_barrier_free` meldet, ob die leichte Hälfte des nativen asymmetrischen Protokolls ohne Hardware-Fences auskommt (der Aufrufer wählt auf dieser Grundlage die passende Seite der beiden Protokolle).
- `src/park_shared.rs`: Prozessübergreifender `SharedPark`-Treiber (`std`-Feature) und gemeinsam genutzte Wartetabelle, die auch ohne `std` verfügbar ist.
- `src/shm_ring.rs`: SPSC- und MPSC-Ringpuffer im Shared Memory (`shm`-Feature).
- `src/shm_slab.rs`: Seitenbasierter Shared-Memory-Slab (`shm`-Feature).
- `src/error.rs`: `ShmError` (`shm`-Feature).

## Verwendung und Schnittstellen

Prozessinterne Ringpuffer, Ein-Slot- und segmentierte Warteschlangen implementieren sämtlich `hio_queue::RawQueue`. Nach dem Import des Traits werden `try_push` und `try_pop` verwendet. `LazySpscRing` implementiert nur `RawQueue`; die übrigen begrenzten Ringpuffer sowie Ein-Slot- und segmentierte Warteschlangen implementieren zusätzlich `RawSelectQueue` für den zweiphasigen Abruf durch Selektoren.

### Begrenzte Ringpuffer

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
ring.try_push(1_u32).unwrap();
assert_eq!(ring.try_pop(), Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(ring.push_batch(&mut src), 2);
```

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` und `MpmcRing::new(cap)` erzeugen Warteschlangen mit der logischen Kapazität `cap`.

`SpscRing` und `LazySpscRing` stellen `push_batch` und `pop_batch` bereit, `MpscRing` stellt `pop_batch` bereit. `LazySpscRing` alloziert das Slot-Array erst vor dem ersten Schreibzugriff; `is_allocated` meldet diesen Zustand.

`MpscRing` und `MpmcRing` veröffentlichen Elemente mit `Release`-Slot-Markierungen und verwenden eine asymmetrische Barriere (leichte Barriere auf Produzentenseite, schwere Barriere auf der parkenden Seite), die mit der Leerprüfung des Selektors gepaart ist. Die Konsumentenseite von `MpscRing` schreibt ausschließlich ihr eigenes Cache-Wort und führt kein CAS aus.

### Übergabe über einen Slot und segmentierte Warteschlangen

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
seg.push(2_u32);
assert_eq!(seg.try_pop(), Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` und `OneMpmc::new()` nehmen keine Kapazität entgegen. Die logische Kapazität ist fest auf 1 eingestellt; Zustand und Slot sind inline in der Struktur abgelegt.

`SpscSeg::new()`, `MpscSeg::new()` und `MpmcSeg::new()` erzeugen unbegrenzte Warteschlangen. `push` kann nicht fehlschlagen; `trim_spare` gibt Blöcke aus dem Reservepool frei und liefert deren Anzahl zurück. Die drei Warteschlangentypen halten jeweils 1, 8 beziehungsweise 4 Reserveblöcke.

### Intrusive Warteschlange

```rust
use core::ptr::NonNull;
use hio_queue::{IntrusiveMpsc, MpscNode, PopRes};

let queue = IntrusiveMpsc::new();
let mut node = MpscNode::new();
// SICHERHEIT: Der Knoten befindet sich in exklusivem Besitz, und seine Adresse bleibt bis zum Entfernen aus der Warteschlange gültig
unsafe { queue.push(NonNull::from(&mut node)) };
match unsafe { queue.try_pop() } {
  PopRes::Item(_) => {}
  PopRes::Empty => {}
  PopRes::Busy => {}
}
```

`IntrusiveMpsc::new` alloziert einen Stub-Knoten auf dem Heap. `push` verknüpft Knoten mit einem einzigen `swap`; `try_pop` liefert `PopRes::Busy`, wenn der Produzent die Verknüpfung noch nicht abgeschlossen hat. `drain_batch(limit, on_item)` führt bei `Busy` Spinning aus und liefert nach dem stapelweisen Entnehmen unter der Ein-Konsumenten-Bedingung die Anzahl zurück.

### Aufwecken, Backoff und Parken

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Sender: Gibt true zurück, wenn das Ziel wach ist; kein Systemaufruf erforderlich. Ist ein ausstehendes Aufwecken noch nicht abgeschlossen, führt er den Systemaufruf selbst aus
let already_awake = flag.mark_notified();
// Zielschleife: Veröffentlicht IDLE und gibt zurück, ob ein konkurrierendes Aufwecken vorliegt
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

`new` von `AwakeFlag` liefert den Zustand `AWAKE`; `set_awake` löscht ausstehende Benachrichtigungen, und `reset_to_idle` veröffentlicht vor dem Einschlafen `IDLE`. `mark_notified` zeichnet ein Aufwecken auf und meldet, ob diesmal ein Systemaufruf erforderlich ist: Bei einem wachen Ziel wird `true` zurückgegeben. Ist nur das `NOTIFIED`-Bit gesetzt, ist der Aufruf eines anderen Senders noch unterwegs; zunächst wird mit begrenztem Spinning und Yielding auf dessen Abschluss gewartet. Wechselt das Ziel zu `AWAKE`, gilt das Aufwecken als zugestellt. Wurde die Inanspruchnahme zurückgezogen, erfolgt eine erneute Inanspruchnahme und die Rückgabe von `false`; der Aufrufer führt dann den Systemaufruf aus.

`BackoffCfg::new(spin_limit, yield_limit)` legt die Budgets fest. `Backoff::new` verwendet die aktuelle globale Konfiguration, `with_cfg` eine explizite Konfiguration, `with_profile` übernimmt die aus `HardwareProfile` abgeleiteten Spinning- und Yielding-Tiefen, und `for_selector_wait` dient blockierenden Wartevorgängen von Selektoren. `spin`, `snooze` und `yield_now` schreiten in der Sequenz fort, `is_done` meldet erschöpfte Budgets, und `reset` beginnt von Neuem. `set_cfg` überschreibt die prozessweite Konfiguration, `active_cfg` liefert die wirksame Konfiguration.

`wait`, `wait_timeout`, `wake_one` und `wake_all` aus dem Modul `hio_queue::park` arbeiten auf `AtomicU32`. `Doorbell` stellt `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` und `park_until` bereit.

### Rohe Warteschlangenschnittstelle

`RawQueue` definiert `Item` und `IS_BOUNDED` und stellt folgende Methoden bereit:

- `unsafe try_push_ptr`: Verschiebt ein Element von einem Zeiger; bei Erfolg geht der Besitz auf die Warteschlange über.
- `try_push`, `try_push_one`: Fügen einen Wert ein und geben ihn bei einem Fehlschlag unverändert zurück. `try_push_one` prüft nur einmal: Ein voller Ringpuffer führt sofort zum Fehlschlag, ohne das kulante Spinning bei vollem Ringpuffer auszuführen, das blockierende Sender verwenden. Asynchrones Senden und `try_send` steuern ihr Wiederholungsbudget dadurch selbst.
- `try_pop`, `try_pop_final`, `try_pop_cached`: Entnehmen Elemente; die beiden letzteren dienen der erneuten Prüfung auf Warte- und Auswahlpfaden.
- `len`, `cap`, `is_empty`, `is_full`: Fragen Länge und Kapazität ab; bei unbegrenzten Warteschlangen liefert `cap` `None`.

`RawSelectQueue` ergänzt `Token` und `CLAIM_ON_SELECT` und stellt Folgendes bereit:

- `try_select`: Versucht, das nächste lesbare Element auszuwählen, und liefert ein Token zurück; bei `CLAIM_ON_SELECT` gleich `true` wird gleichzeitig der Slot belegt.
- `unsafe read_token`: Entfernt das Element anhand des Tokens.
- `unsafe drop_token`: Verwirft ein Token für einen belegten, aber nicht gelesenen Slot; bei `CLAIM_ON_SELECT` gleich `true` muss diese Methode aufgerufen werden.

Bei `MpmcRing`, `OneMpmc` und `MpmcSeg` ist `CLAIM_ON_SELECT` `true`, bei allen übrigen Implementierungen `false`.

`CachePad<T>` richtet einen Wert an einer Cache-Zeile aus, `CachePad::new` erzeugt den Wrapper, und `into_inner` extrahiert den enthaltenen Wert.

### Prozessübergreifendes Warten

`OsSharedPark` implementiert `wait_u32`, `wake_one` und `wake_all` aus `hio_trait::SharedPark`. macOS löst `os_sync_wait_on_address` über `dlsym` auf, Linux verwendet `FUTEX_WAIT_BITSET` mit Fristen auf Basis einer monotonen Uhr, und Miri verwendet eine prozessinterne Tabelle. Andere Systeme liefern `Unsupported`.

`ShmParkTable<BUCKET>` ist eine Wartezähltabelle am Anfang des gemeinsamen Bereichs und enthält `magic`, `region_hash` sowie `wait_cnt_li`; die Initialisierung erfolgt mit `init_in_place(region_hash)`. In jedem Bucket-Wort steht die rotierende Epoche in den oberen 16 Bits und der Wartezähler der aktuellen Epoche in den unteren 16 Bits. `waiter_epoch` und `waiter_count` lesen jeweils eine Hälfte, `pack_waiter(epoch, cnt)` packt die Werte entsprechend diesem Layout. Das prozessübergreifende Warten unter Windows rotiert anhand von `epoch & 15` über 16 benannte Semaphore, sodass sich unterschiedliche Adressen innerhalb desselben Buckets keine Aufwecksignale gegenseitig entziehen.

`ShmParkCtx { table, base_addr }` bindet die Wartetabelle und die Basisadresse des Mappings im aktuellen Prozess; `rel_offset` rechnet die Adresse eines atomaren Werts in einen Offset innerhalb des Mappings um.

### Shared-Memory-Ringpuffer und seitenbasierte Strukturen

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

Die Basisadresse des gemeinsamen Bereichs von `ShmSpscRing` und `ShmMpscRing` muss mindestens an 128 Byte ausgerichtet sein. `ShmRingHdr`, `ShmProducerLine` und `ShmConsumerLine` liegen jeweils an den Offsets 0, 128 und 256. Die Elementtypen beider Ringpuffer und von `ShmPagedSlab` müssen `Copy` implementieren.

Konstruktion und Anhängen:

- `required_byte_len(cap)` liefert die exakte Anzahl benötigter Bytes.
- `init_in_slice` initialisiert die Struktur innerhalb eines beschreibbaren Slices.
- `unsafe init_raw` initialisiert die Struktur über einen rohen Zeiger auf das Mapping.
- `unsafe attach_raw` und `unsafe attach_shm` hängen die Struktur an ein bereits initialisiertes Mapping an; `attach_shm` nimmt eine `hio_trait::ShmRegion` entgegen.

`ShmSpscRing` stellt `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` und `cap` bereit. `ShmMpscRing` stellt `try_push`, `try_pop`, `len`, `is_empty` und `cap` bereit.

Der SPSC-Ringpuffer isoliert Produzenten- und Konsumentenzustand und eignet sich für einen Ringpuffer pro PID eines Arbeitsprozesses. Der MPSC-Ringpuffer setzt voraus, dass sich die Produzenten gegenseitig vertrauen: Stürzt ein Produzent nach der Inanspruchnahme von `tail`, aber vor der Veröffentlichung von `slot.turn` ab, bleibt der Konsument an diesem unvollständigen Slot stehen.

`ShmPagedSlab` alloziert Slots in einem festen, vorab gemappten Bereich und stellt `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` und `for_each_live` bereit.

Slot-Zustände werden durch `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` und `TAG_RETIRED` markiert; sobald eine Generation `GEN_MAX` erreicht, wird sie endgültig außer Betrieb genommen. `ShmHandle` packt Seitennummer, Slot-Nummer und Generation und stellt `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` sowie `from_u64` bereit.

`ShmError` umfasst `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` und `SlabFull`. `ShmSlabHdr` und `ShmSlabSlot` sind die exportierten Strukturen für den Slab-Header beziehungsweise einen Slab-Slot.

## Benchmark-Details

${ ./bench/detail.md }
