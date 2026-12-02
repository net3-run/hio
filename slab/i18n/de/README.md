[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Die Low-Memory-Fundamentsschicht der hio-Laufzeitumgebung, die dem Single-Core-Event-Loop drei Strukturen bereitstellt: eine intrusiv Wartekette, seitenbasiert verwaltete In-Flight-Slots sowie eine Tabelle zum Caching des Bereitschaftsstatus von Deskriptoren.

Completion-basierte Systemaufrufe halten Puffer und Plattformstrukturen bis zur Rückgabe, während der Task zuvor abgebrochen werden kann; der Scheduler muss Waker zusätzlich in FIFO-Reihenfolge leeren und Kantenereignisse, die der Kernel nur einmal meldet, auf der Nutzerseite belassen. Alle drei Strukturen gehören ausschließlich zu einem einzigen Kern und werden nicht threadübergreifend geteilt.

## Kernmerkmale

- Intrusive Wartekette: `LinkNode` belegt 16 Byte und wird über Vorwärts-/Rückwärtszeiger sowie einen festen Offset adressiert; die Liste hält keine Elemente, `DrainGuard` realisiert eine reentrysichere FIFO-Leerung per Sentinel – Callbacks können weiterhin nach dem Sentinel einreihen.
- In-Flight-Slot: `InFlightSlot` ist exakt 64 Byte groß, `SlotCtx` liegt bei Offset 0; die Plattform-Overlay-Struktur kann die Slot-Adresse direkt an den Kernel übergeben.
- Orphan-Payload: Bei Abbruch werden Payloads mit einer Größe von maximal 24 Byte und einer Ausrichtung von maximal 8 Byte inline gespeichert, alle übrigen in eine Box verpackt; beide werden erst beim Eintreffen der Completion freigegeben – der Abriss bleibt auf dem Owner-Kern.
- Paged-Slab: Jede Seite umfasst 4 KB und fasst 64 Slots; eine zweistufige `u64`-Bitmap findet leere Seite und leeren Slot jeweils mit einem einzigen `trailing_zeros`-Aufruf.
- Adaptive Reclaim: `PagedSlab::reclaim_idle` schätzt die aktive Slot-Zahl per Integer-EWMA und gibt nur Seiten frei, deren Maske vollständig besetzt ist.
- ABA-Schutz: Das Maximum der Generationen revidierter Seiten hebt den monoton wachsenden `gen_floor` an; neue Seiten beginnen mit einer höheren Generation, sodass verspätete Completions keine wiederverwendeten Slots treffen.
- Ready-Cache: `ReadySlot` ist maximal 48 Byte groß und speichert `ReadyMask`, die Anzahl lesbarer Bytes sowie Waker für Lese- und Schreibseite; die Segment-Reclaim setzt ebenfalls voraus, dass alle Slots frei sind.
- Einfacher Vergleich zur Liveness-Prüfung: Der Slot platziert die Generation unverändert in die unteren 32 Bit eines 64-Bit-Worts, das höchste Bit bleibt als Frei-Marker; Keys über `GEN_MAX` werden vorab verworfen – ein einziger Vergleich genügt zur Liveness-Entscheidung. Freie Slots, ausgemusterte Slots und leere Verzeichniseinträge matchen zu keinem Key; verspätete Ereignisse und gefälschte Keys dringen nicht ein.
- Recent-Slot-Cache: Der zuletzt übergebene oder freigegebene Slot bleibt zusammen mit Adresse und Key in der Tabelle; sein Register und Unregister lesen weder das Verzeichnis noch die Bitmap. Beim Schließen der Verbindung wird exakt jene Cache-Line getroffen, die beim Akzeptieren der Verbindung vorgewärmt wurde.
- Keine externen Abhängigkeiten: Es werden ausschließlich die Standardbibliothek und die Layout-Assertions von `hio_trait` verwendet – keine Locks, Atomics oder kernübergreifend geteilte Typen.
- Layout zur Kompilierzeit: Schlüsselstrukturen sind über `assert_size!` und `assert_align!` in Bytegröße und Ausrichtung fixiert.

## Dateistruktur

- `src/lib.rs`: Modulus-Exporte; alle öffentlichen Typen werden aus dem Crate-Wurzelverzeichnis importiert.
- `src/list.rs`: `LinkNode`, `IntrusiveList` und `DrainGuard`.
- `src/slot.rs`: 64-Byte-`InFlightSlot`, Generations-Keys und Orphan-Payload-Kontext.
- `src/paged.rs`: 4-KB-Seiten, zweistufige Bitmap und seitenbasierte Reclaim.
- `src/ready.rs`: Ready-Slots bis 48 Byte, Segmentverzeichnis und Ready-Cache.
- `examples/slab_basic.rs`: Vollständige, lauffähige Demo.

## Verwendung und Schnittstellen

```rust
//! Exercises the three building blocks of `hio_slab`: an intrusive waiter
//! chain, a paged in-flight slab and an edge-triggered readiness table.

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  READY_PER_SEG, ReadyMask, ReadyTable, SLOT_PER_PAGE, SlotState,
};

/// Payload larger than the 24-byte inline orphan cap and `!Send` through `Rc`.
struct OrphanFrame {
  tag: u64,
  pad: [u8; 24],
  dropped: Rc<Cell<bool>>,
}

impl OrphanFrame {
  fn new(dropped: Rc<Cell<bool>>) -> Self {
    Self {
      tag: 7,
      pad: [0; 24],
      dropped,
    }
  }
}

impl Drop for OrphanFrame {
  fn drop(&mut self) {
    self.dropped.set(self.tag == 7 && self.pad[0] == 0);
  }
}

/// One waiter embedding a link node at a fixed offset.
struct Waiter {
  node: LinkNode,
  id: u32,
}

impl Waiter {
  fn new(id: u32) -> Self {
    Self {
      node: LinkNode::new(),
      id,
    }
  }
}

// SAFETY: `node` keeps this byte offset for the whole life of a `Waiter`, and
// every linked waiter is held in a pinned `Box`, so it never moves.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Intrusive chain: pinned waiters push at the tail, the guard drains them in
  // FIFO order, and its drop unlinks the sentinel.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: the boxed waiter stays pinned for the whole drain and is linked
    // into this chain only once.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: the sentinel is pinned for the guard lifetime, starts unlinked, and
  // the list is never borrowed while the guard drops.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: the popped waiter is still owned by `waiter_li`, which outlives the
    // loop and keeps it pinned.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // In-flight slot: the standalone slot shows `arm`; the paged slab hands out a
  // generation-guarded key and reclaims a fully free page.
  let mut arm_slot = InFlightSlot::new(0);
  arm_slot.arm(7, 3);
  assert_eq!(arm_slot.state(), SlotState::Submitted);
  assert_eq!(arm_slot.kind(), 7);
  assert_eq!(arm_slot.aux(), 3);

  let waker = Waker::noop();
  let mut slab = PagedSlab::new();
  let key = slab.alloc(9, 1);
  if let Some(slot) = slab.get_checked_mut(key) {
    slot.register_waker(waker);
    assert!(matches!(
      slot.complete(42, 0, false),
      CompleteAction::Wake(_)
    ));
    assert_eq!(slot.take_result(), Some((42, 0)));
  }
  assert!(slab.free(key));
  println!("slab slot: idx={} gen={}", key.idx, key.r#gen);

  // A dropped future hands over a payload larger than the inline buffer. The
  // slot boxes it and releases it only when the kernel completion arrives.
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    assert!(!slot.abandon(orphan));
    assert!(!orphan_dropped.get());
    assert!(slot.has_orphan_ctx());
    assert!(matches!(
      slot.complete(0, 0, false),
      CompleteAction::ReleaseSlot
    ));
  }
  assert!(orphan_dropped.get());
  assert!(slab.free(key));
  println!("orphan release deferred to completion");

  let mut key_li = Vec::new();
  for _ in 0..=SLOT_PER_PAGE {
    key_li.push(slab.alloc(3, 0));
  }
  assert_eq!(slab.live_page_cnt(), 2);
  for key in key_li {
    assert!(slab.free(key));
  }
  assert_eq!(slab.live_slot_cnt(), 0);
  let reclaimed = slab.reclaim_idle(1_000_000_000);
  assert_eq!(reclaimed, 1);
  assert_eq!(slab.live_page_cnt(), 1);
  assert_eq!(slab.alloc_byte_cnt(), 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );

  // Readiness table: an edge-triggered backend reports readiness once, so the
  // slot caches the mask and the readable byte hint until the caller clears it.
  let mut ready = ReadyTable::new();
  let key = ready.register();
  let mut cx = Context::from_waker(waker);
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  let (rd_waker, wr_waker) = ready.mark_ready(key, ReadyMask::READ, Some(256));
  assert!(rd_waker.is_some());
  assert!(wr_waker.is_none());
  assert_eq!(ready.take_rd_hint(key), Some(256));
  assert_eq!(ready.peek_rd_hint(key), Some(0));
  assert!(matches!(
    ready.poll_read(key, &mut cx),
    Poll::Ready(Some(mask)) if mask.has(ReadyMask::READ)
  ));
  assert!(ready.clear_ready(key, ReadyMask::READ));
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  assert!(ready.unregister(key));
  assert_eq!(ready.take_rd_hint(key), None);
  println!("readiness key retired cleanly");

  let mut key_li = Vec::new();
  for _ in 0..=READY_PER_SEG {
    key_li.push(ready.register());
  }
  assert_eq!(ready.live_seg_cnt(), 2);
  for key in key_li {
    assert!(ready.unregister(key));
  }
  assert_eq!(ready.reclaim_idle(), 1);
  assert_eq!(ready.live_seg_cnt(), 1);
  println!("ready segments live: {}", ready.live_seg_cnt());
}
```

Vollständige Demo: [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Schnittstellen

### Intrusive Liste

`LinkTarget` gibt den Byte-Offset `NODE_OFFSET` des eingebetteten `LinkNode` an; ein Wert muss nach der Einreihung eine feste Adresse behalten – in der Demo wird das über `Box` plus Pinning erreicht.

`IntrusiveList<T>` besitzt keine Elemente, sondern verändert ausschließlich Knoten-Zeiger.

- `new` / `is_empty`: Leere Liste erstellen bzw. Leere-Prüfung.
- `push_back` / `push_front`: Am Listenende bzw. am Listenanfang einreihen; der Aufrufer garantiert, dass das Ziel fix ist und nicht in einer anderen Liste verankert.
- `peek_front` / `peek_back`: Erstes bzw. letztes Element lesen, ohne es zu entfernen.
- `pop_front` / `pop_back`: Element entfernen und zurückgeben.
- `remove`: Bestimmtes Element in konstanter Zeit entfernen; liefert `false`, wenn das Element nicht in der Liste ist.
- `detach_all`: Die gesamte Liste in konstanter Zeit abnehmen; die ursprüngliche Liste wird geleert.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: Ein Sentinel markiert am Listenende die Abgrenzung der aktuellen Drain-Runde; es werden nur Elemente vor dem Sentinel ausgegeben.

`DrainGuard::new` hängt einen Sentinel ans Listenende; `pop_next` liefert die Elemente vor dem Sentinel nacheinander. Beim Aufräumen des Guards wird der Sentinel entfernt. Während des Drains dürfen Callbacks nur `push_back` oder `remove` aufrufen – neue Elemente landen nach dem Sentinel und verlängern die aktuelle Runde nicht.

### In-Flight-Slots

`SlotState`: `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` und `OrphanNotif`.

`InFlightSlot` ist fest 64 Byte; Status und Orphan-Flag werden in ein Byte gepackt.

- `new`: Erzeugt einen freien Slot mit der angegebenen Generation.
- `arm`: Slot wechselt vom freien Zustand in `Submitted`; Operationstyp und Auxiliary-Flag werden aufgezeichnet.
- `register_waker` / `complete` / `complete_notif`: Waker registrieren, Completion anwenden; bei zweistufigen Operationen wird zuerst `PendingNotif` erreicht, erst die Vollendung des zweiten Schritts löst die Weckung aus.
- `take_result`: Nach der Completion den Result-Code und den Completion-Flag abrufen.
- `abandon`: Übernimmt den Payload, wenn der Task verworfen wird; Payloads mit ≤ 24 Byte Größe und ≤ 8 Byte Ausrichtung werden inline gespeichert, alle übrigen in eine Box verpackt. Beide werden erst beim Eintreffen der Completion freigegeben – `true` signalisiert, dass der Slot sofort freigegeben werden kann.
- `abandon_keep_ctx`: Solange der Kernel die Kontext-Overlay-Struktur noch hält, wird nur der Status geändert – der Payload wird nicht beschrieben.
- `reset_free`: Slot leeren und Generation fortschreiben; bei Erschöpfung der Generation wird Nicht-wiederverwendbarkeit gemeldet.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: Status, Flags und Generation abrufen.
- `ctx_raw_ptr` / `raw_ctx_ptr`: Raw-Adresse des Kontexts beziehen; `gen_raw` / `is_free_raw` lesen Generation und Frei-Status ohne Referenz zu erzeugen.

`SlotCtx` ist eine 32-Byte-Union; Offset 0 deckt sich mit der Slot-Adresse.

- `empty` / `is_inline`: Leer-Kontext erzeugen bzw. prüfen, ob der Payload inline gespeichert werden kann.
- `raw_ptr`: Rohe 32-Byte-Ansicht für die Plattform übergeben.
- `store_orphan` / `drop_orphan`: Orphan-Payload schreiben und Destructor installieren, bzw. auf dem Owner-Kern freigeben.

`SlotKey` besteht aus `idx` und `r#gen`; `encode` / `decode` wandelt zwischen 64-Bit-Wort und Key um. `CompleteAction`: `None`, `Wake` und `ReleaseSlot`.

### Paged-Slab

`PagedSlab` verwaltet 64 In-Flight-Slots in 4-KB-Seiten; `SLOT_PER_PAGE` gibt die Slot-Anzahl pro Seite an. `Page` ist der Seitenlayout-Typ, per Kompilierzeit-Assertion 4096 Byte groß und 4096-Byte-ausgerichtet.

- `new` / `with_min_keep_page`: Tabelle erzeugen und die Mindestzahl der beizubehaltenden Seiten festlegen.
- `alloc` / `free`: Beladenen Slot zuweisen und Key zurückgeben bzw. per Key freigeben; Slots mit erschöpfter Generation werden ausgemustert und kehren nicht mehr in die Free-Bitmap zurück.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: Per Key Raw-Pointer, Shared-View bzw. Exclusive-View beziehen; abgelaufene Keys liefern `None`.
- `reclaim_idle`: Erhält einen monotonen Nanosekunden-Zeitstempel, gibt gemäß EWMA-Ziel vollständig leere Seiten frei und liefert die Anzahl zurück.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: Aktive Slots, aktive Seiten, belegte Bytes und Start-Generation für neue Seiten.

### Ready-Tabelle

`ReadyTable` speichert Descriptor-Status in Segmenten à 64 Slots; `READY_PER_SEG` gibt die Slot-Anzahl pro Segment an.

- `new` / `with_min_keep_seg`: Tabelle erzeugen und die Mindestzahl der beizubehaltenden Segmente festlegen.
- `register` / `unregister`: Descriptor registrieren und `ReadyKey` zurückgeben bzw. per Key abmelden und Generation fortschreiben; zuletzt freigegebene Slots werden bevorzugt zugewiesen, ansonsten wird der niedrigste freie Slot genommen.
- `mark_ready`: Ready-Bits und lesbare-Bytes-Hinweis zusammenführen; liefert die auf Lese- und Schreibseite geweckten Waker.
- `take_rd_hint` / `peek_rd_hint`: Lesbare-Bytes-Hinweis abnehmen bzw. lesen; abgelaufene Keys liefern `None`.
- `poll_read` / `poll_write`: Bei Bereitschaft die gecachte Maske zurückgeben, andernfalls den aktuellen Waker registrieren und `Pending` liefern; abgelaufene Keys geben `Ready(None)` zurück.
- `clear_ready`: Angegebene Ready-Bits entfernen; beim Löschen des Read-Bits wird auch der Bytes-Hinweis verworfen.
- `reclaim_idle`: Vollständig leere Segmente freigeben und die Anzahl zurückgeben; Segmente mit ausgemusterten Slots bleiben erhalten.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: Raw-Pointer und Aktivitäts-Statistiken.

`ReadyMask` ist eine geschlossene 4-Bit-Menge (als `u8` gespeichert); `EMPTY`, `READ`, `WRITE`, `EOF` und `ERR` sind fixierte Bits. `from_raw` verwirft unbekannte Bits; `raw`, `is_empty`, `has`, `has_any`, `union` und `without` stellen Bitoperationen bereit; zusätzlich sind `BitOr`, `BitOrAssign` und `BitAnd` implementiert.

`ReadyKey` besteht aus `idx` und `r#gen`; `encode` / `decode` wandelt zwischen 64-Bit-Wort und Key um. Die Generation überschreitet `GEN_MAX` (2³¹ − 1) nicht; ausgemusterte Slots an der Grenze werden nicht mehr zugewiesen. `ReadySlot` bietet `new`, `r#gen`, `rd_hint` und `ready_mask`.
