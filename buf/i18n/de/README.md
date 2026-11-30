[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Pufferfundamentsschicht der hio-Runtime; stellt für den Single-Core-Event-Loop alignierte Speicher, kompakte Ansichten, nicht-atomare lokale Owner, seitenalignierte Seitenblock-Pools sowie boxungsfreie Lese-/Schreib-Kombinatoren bereit.

Bei abgeschlossenen Lese-/Schreibaufrufen darf User-Space während des Kernel-Besitzes des Puffers keine exklusiven Zeiger zurückbehalten; nach Rückkehr wird der Puffer unverändert übergeben. `hio_buf` fixiert diese Constraints in Typen: Die Adresse bleibt über die gesamte Lebensdauer stabil, das Eigentum wird als Ganzes übergeben und neu aufgebaut, bei Fehlschlag oder Abbruch entgeht keine Allokation.

## Kernmerkmale

- Kein Alias bei Übergabe: Der Token hält den gesamten Block als Owner, während der Kernel ihn verwendet, besteht keine hängende Referenz.
- Stabile Adresse: Die Inline-Payload wird vor der Übergabe an den Kernel in einen Shared-Block gehoben, das Abnehmen des Tokens lässt Zeiger nicht ungültig werden.
- Kompakte Ansichten: Offsets werden in `u32` gespeichert, wiederholte Zuschneidungen verursachen keine weitere Allokation.
- Nicht-atomare Zählung: Innerhalb eines Single-Cores wird die Owner-Anzahl mit gewöhnlichen Ganzzahlen geführt, atomare Instruktionen entfallen.
- Pooled Zero-Copy: Freezing überträgt nur das Eigentum, der Block wird erst bei Freigabe der letzten Ansicht zurückgegeben.
- Idle-Reclaiming: Je nach aktivem Hochwasserpegel wird entschieden, ob die Abbildung gelöst oder persistente Seiten vor Ort verworfen werden.
- Bei Fehlschlag kein Pufferverlust: Der Kombinator gibt Fehler und Puffer gemeinsam zurück.
- Optionale `bytes`-Feature: Bietet Wrapper für `Bytes` und `BytesMut`.

## Dateistruktur

- `src/lib.rs`: Modul-Exports, alle öffentlichen Typen werden aus der Crate-Wurzel importiert.
- `src/error.rs`: `BufError` und die Umwandlung in `io::Error`.
- `src/sys.rs`: Private Systemaufrufe, Hugepage-Hints, Abbildung und Freigabe von Seitenblöcken, Verwerfen persistenter Seiten.
- `src/raw.rs`: `IoPair` sowie `ByteBuf` und `ByteBufMut` unter der optionalen `bytes`-Abhängigkeit.
- `src/aligned.rs`: `ALIGN_4K` und `AlignedBuf`.
- `src/slice.rs`: `Slice` sowie die Zuschneidungs-Extension-Traits `IoBufExt` und `IoBufMutExt` für die Lese- bzw. Schreibroute.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` sowie die Tokens `LocalRaw` und `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` und `CLASS_CNT`.
- `src/comb.rs`: Die vier Kombinator-Traits sowie `copy_managed` und `copy_managed_pooled`.
- `examples/buf_basic.rs`: Vollständige, ausführbare Demo.

## Verwendung und Schnittstelle

```rust
//! Walks the core of `hio_buf`: aligned storage and compact views, non-atomic
//! local owners, a page-aligned arena pool, and the rental stream combinators,
//! all driven by a tiny single-file executor over fragmented mock transports.

use std::{
  future::Future,
  io::{self, Error, ErrorKind},
  pin::pin,
  ptr::copy_nonoverlapping,
  slice::from_raw_parts,
  task::{Context, Poll, Waker},
};

use hio_buf::{
  ALIGN_4K, AlignedBuf, BufPool, IoBufExt, IoBufMutExt, IoPair, LocalBuf, LocalBufMut, PoolCfg,
  PooledBuf, ReadRentExt, SizeClass, WriteRentExt, copy_managed_pooled,
};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoSliceRaw,
  IoVecBuf, IoVecBufMut, SetLen,
};

/// Drives `fut` to completion on the current thread.
///
/// Every mock transport below finishes without waiting for a wake-up, so one
/// busy loop is enough.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmented source: one `read` hands out at most `frag` bytes.
struct FragRead {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragRead {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadRent for FragRead {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let take = (self.payload.len() - self.pos)
      .min(self.frag)
      .min(buf.buf_cap());
    let head = buf.as_uninit().as_mut_ptr().cast::<u8>();
    // SAFETY: `take` readable bytes start at `pos` inside the payload, and the
    // destination holds `buf_cap()` writable bytes.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: the copy above initialized exactly the first `take` bytes.
    unsafe { SetLen::set_len(&mut buf, take) };
    self.pos += take;
    (Ok(take), buf)
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (
      Err(Error::new(ErrorKind::Unsupported, "read_vec unused")),
      buf,
    )
  }
}

/// Fragmented sink: one `write` accepts at most `frag` bytes.
struct FragSink {
  out: Vec<u8>,
  frag: usize,
}

impl FragSink {
  fn new(frag: usize) -> Self {
    Self {
      out: Vec::new(),
      frag,
    }
  }
}

impl AsyncWriteRent for FragSink {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let take = buf.buf_len().min(self.frag);
    self.out.extend_from_slice(&buf.as_init()[..take]);
    (Ok(take), buf)
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut table = [IoSliceRaw::EMPTY; 2];
    let (raw, cnt) = buf.into_raw_vec(&mut table);
    let mut left = self.frag;
    let mut done = 0;
    for entry in &table[..cnt] {
      if left == 0 {
        break;
      }
      let take = entry.len.min(left);
      if take == 0 {
        continue;
      }
      // SAFETY: the split wrote one live entry per owned buffer, and `take`
      // stays inside that readable span.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` is the one un-restored token of this call.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Managed source: `fill_buf` lends a window of at most `frag` bytes.
struct FragReader {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragReader {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadManaged for FragReader {
  async fn fill_buf(&mut self) -> io::Result<&[u8]> {
    let end = (self.pos + self.frag).min(self.payload.len());
    Ok(&self.payload[self.pos..end])
  }

  fn consume(&mut self, amt: usize) {
    self.pos += amt;
  }
}

fn main() {
  // Aligned storage and compact views. `slice_mut` opens a writable window,
  // `read_exact` fills it, `into_inner` returns the owner, and `slice` then
  // reads the initialized prefix without a second allocation.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Two owned buffers become one scatter/gather vector for a single call.
  let head = aligned.slice(..7);
  let tail = LocalBuf::from_static(b" demo");
  let pair = IoPair::new(head, tail);
  let mut sink = FragSink::new(4);
  let (res, pair) = block_on(sink.write_vec_all(pair));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), b"aligned demo");
  let (head, tail) = pair.into_inner();
  assert_eq!(head.as_init(), b"aligned");
  assert_eq!(tail.as_slice(), b" demo");

  // Local owners. A frozen prefix and the frozen tail share one allocation,
  // slicing costs no copy, and the block is recovered once it is the sole
  // owner.
  let mut local = LocalBufMut::with_cap(64);
  local.put_slice(b"hello world");
  let head = local.split_to_frozen(5);
  let tail = local.freeze();
  assert_eq!(head.as_slice(), b"hello");
  assert_eq!(LocalBuf::slice(&tail, 1..).as_slice(), b"world");

  let mut seed = LocalBufMut::with_cap(64);
  seed.put_slice(b"reuse me: this payload outlives the inline slot");
  let frozen = seed.freeze();
  let view = LocalBuf::slice(&frozen, ..4);
  let frozen = frozen.try_into_mut().unwrap_err();
  drop(view);
  let mut again = frozen.try_into_mut().unwrap();
  again.clear();
  again.put_slice(b"rewritten");
  assert_eq!(again.as_slice(), b"rewritten");

  // Arena pool. One block of the smallest fitting class is filled by a
  // fragmented read and frozen without copying; the block returns when the
  // frozen view drops, and the idle arena is unmapped on the next trim.
  let pool = BufPool::with_cfg(PoolCfg::new().with_idle_tick_min(1));
  let block: PooledBuf = pool.alloc_for(2048).expect("a 2 KB block fits");
  assert_eq!(block.class(), SizeClass::K2);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  let mut stream = FragRead::new(b"pooled block", 3);
  let win = block.slice_mut(0..12);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let block = win.into_inner();
  let frozen = block.freeze();
  assert_eq!(frozen.as_slice(), b"pooled block");
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  drop(frozen);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 0);
  let reclaimed = pool.trim_idle_rss(1);
  assert_eq!(reclaimed, 1);
  assert_eq!(pool.live_arena_cnt(SizeClass::K2), 0);
  println!("pool reclaimed {reclaimed} idle arena");

  // Rental combinators. `read_exact` fills a fragmented source, `write_all`
  // drains a fragmented sink, and `copy_managed_pooled` moves a managed
  // reader's windows through one pooled block.
  let payload = b"fragmented rental transport";
  let mut src = FragRead::new(payload, 3);
  let (res, out) = block_on(src.read_exact(LocalBufMut::with_cap(payload.len())));
  res.unwrap();
  assert_eq!(out.as_slice(), payload);

  let mut sink = FragSink::new(4);
  let (res, back) = block_on(sink.write_all(out.freeze()));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(back.as_slice(), payload);

  let mut reader = FragReader::new(payload, 5);
  let mut sink = FragSink::new(4);
  let pool = BufPool::new();
  let total = block_on(copy_managed_pooled(&mut reader, &mut sink, &pool)).unwrap();
  assert_eq!(total, payload.len() as u64);
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(pool.live_block_cnt(SizeClass::K1), 0);
  println!("copied {total} byte through a pooled block");
}
```

Vollständige, ausführbare Demo unter [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Schnittstelle

### Alignierter Speicher

Die Startadresse von `AlignedBuf` ist an `ALIGN_4K` (4096 Bytes) ausgerichtet, der Struct-Layout beträgt 24 Bytes und dient dem direkten Lese-/Schreibzugriff; er beansprucht die Allokation exklusiv, ist über Threads verschiebbar, teilt aber keine schreibbaren Bytes.

- `try_with_cap` / `with_cap`: Allozieren `cap` Bytes, sichtbare Länge ist null; bei nicht darstellbarem Layout gibt ersteres `BufError::CapOverflow` zurück, letzteres panikt direkt.
- `with_zeroed`: Alloziert `cap` Bytes und initialisiert auf Null, sichtbare Länge entspricht der Kapazität.
- `from_slice`: Alloziert und kopiert `src`, sichtbare Länge entspricht der Slice-Länge.
- `cap` / `len` / `is_empty`: Kapazität, sichtbare Länge und Leereprüfung.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: Adresse des ersten Bytes und sichtbares Präfix.
- `clear` / `truncate` / `set_len`: Alle Bytes ausblenden, beschneiden, sichtbare Länge anpassen; `set_len` ist `unsafe`, bei Überschreitung der Kapazität wird auf die Kapazität geschnitten.
- `hint_hugepage`: Bittet den Kernel, die Allokation mit Hugepages abzubilden; `false` bedeutet nicht unterstützt, abgelehnt oder keine Bytes vorhanden.

Der leere Wert verwendet einen hängenden Zeiger auf Adresse `ALIGN_4K`, ein Slice mit Null-Länge bleibt gültig; `Deref`, `AsRef` und `AsMut` zeigen jeweils auf das sichtbare Präfix. Der `IoBuf`-Token enthält Adresse, Kapazität und Länge, `IoBufMut` übergibt zusätzlich die gesamte Kapazität an den Kernel.

### Kompakte Ansichten

`Slice<B>` speichert `start..end` über dem zugrunde liegenden Puffer, beide Offsets werden in `u32` gepackt, `Slice<Vec<u8>>` belegt genau 32 Bytes, erneutes Zuschneiden alloziert nicht.

- `Slice::new` / `new_mut`: Prüfen den Bereich anhand des initialisierten Präfixes bzw. der schreibbaren Kapazität; außerhalb des Bereichs wird `BufError::SliceOutOfBound` zurückgegeben, wenn das End-Offset nicht in `u32` passt, `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: Owner zurücknehmen oder leihen, die letzten beiden verlassen die Ansicht.
- `start` / `end` / `range`: Absolute Offsets der Ansicht im zugrunde liegenden Puffer.
- `sub_slice` / `sub_slice_mut` / `flatten`: Weiteres Zuschneiden oder Zusammenfassen zweier Ansichtsebenen zu einer.
- `IoBufExt::try_slice` / `slice`: Schneidet für jeden schreibgeschützten Puffer eine Ansicht, `slice` panikt bei Range-Overflow.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: Schneidet für jeden schreibbaren Puffer eine schreibbare Ansicht.

`Slice` implementiert `IoBuf`, `IoBufMut` und `SetLen`: Beim Zerlegen wird die zugrunde liegende Adresse auf den sichtbaren Startpunkt vorverlegt, der Token hält die gesamte Allokation, beim Wiederherstellen wird dieselbe Ansicht anhand des Tokens neu aufgebaut.

### Zweistufiger Vektor

`IoPair<A, B>` ist ein Tuple aus zwei Puffern, die Felder sind öffentlich, zwei Segmente werden in einem Aufruf übermittelt.

- `new` / `into_inner`: Einpacken und Zurücknehmen der beiden Owner.
- `IoVecBuf`: `vec_len` ist konstant 2, `total_len` ist die Summe der zwei initialisierten Längen, `into_raw_vec` schreibt höchstens zwei Einträge.
- `IoVecBufMut`: `total_cap` ist die Summe der zwei Kapazitäten, `into_raw_mut_vec` schreibt höchstens zwei schreibbare Einträge, `set_vec_len` füllt zuerst das erste Segment und alloziert dann das zweite.

Nach dem Zerlegen des ersten Puffers hält ein Guard den Token, panikt das Zerlegen des zweiten, stellt der Guard den ersten wieder her – weder Leck noch Doppel-Freigabe.

### Lokale Owner

`LocalBuf` und `LocalBufMut` gehören ausschließlich zu einem Kern, die Referenzzählung steckt in `Cell<u32>`, die Typen sind weder `Send` noch `Sync`.

`LocalBuf` kennt drei Speicherarten: Lasten von bis zu 23 Bytes (`INLINE_CAP`) werden im Wert selbst abgelegt; statische Lasten leihen `&'static [u8]`; größere Lasten werden in einen geteilten Block platziert. Geteilte Blöcke haben zwei Kopftypen: Normalblöcke legen die 16-Byte-`RcShared`-Kopffelder zusammen mit der Last in dieselbe Zuweisung ab, der getrennte Kopf `DetachedShared` wird separat zugewiesen und verweist auf einen rohen Block exakter Größe. Nur `LocalBuf` implementiert `Clone`: Inline-Lasten werden Byte für Byte kopiert, statische Lasten werden geteilt, bei geteilten Blöcken wird der Zähler inkrementiert.

- `new` / `from_static`: Leerer Wert alloziert nicht, statische Payload wird nicht kopiert.
- `copy_from_slice`: Kopiert die Last in einen Inline-Wert oder einen normalen geteilten Block.
- `from_vec`: Lasten bis `INLINE_CAP` werden inline kopiert; größere Lasten übernehmen direkt die Heap-Zuweisung des `Vec` ohne Kopieren oder Neuverteilen; leere Vektoren werden wie eine normale Kopie behandelt und selbstständig freigegeben.
- `len` / `is_empty` / `as_slice`: Sichtbare Bytes.
- `slice`: Inline-Payload wird als neuer Inline-Wert kopiert; statische und Shared-Blöcke werden ohne Kopie geteilt, beim Shared-Block wird zuerst inkrementiert und dann der Zeiger vorverlegt.
- `split_to` / `split_off`: Teilt die sichtbaren Bytes an der angegebenen Position in zwei; der Shared-Block erhält nur eine Referenz mehr und der Zeiger wird verschoben, Inline-Payload wird in-place kopiert.
- `try_into_mut`: Gelingt nur, wenn die Last ein normaler geteilter Block oder ein getrennter Kopfblock mit `ref_cnt == 1` ist; Inline, statisch, mit noch anderen Besitzern sowie gepoolte Blöcke werden unverändert zurückgegeben. Getrennte Kopfblöcke werden gleichzeitig vom Kopf abgekoppelt und an der ursprünglichen Basisadresse mit der ursprünglichen Kapazität als kopffreier schreibbarer Puffer wiederhergestellt. Bei Erfolg ist bei `len > 0` von `ptr` bis zum Blockende beschreibbar, bei `len == 0` wird der Präfix direkt freigegeben.

`IoBuf::into_raw` bei `LocalBuf` hebt nicht-leere Inline-Payload zunächst in einen Shared-Block, das Abnehmen des Tokens lässt die an den Kernel übergebene Adresse nicht ungültig werden; leere Inline-Payload liefert eine hängende Adresse mit Länge null. Der Token `LocalRaw` hält den Originalwert vollständig, `from_raw` nimmt ihn direkt zurück.

`LocalBufMut` hat keinen Inline-Pfad und implementiert kein `Clone`: `with_cap` weist bei `cap > 0` direkt genau `cap` Bytes als kopffreien rohen Block zu, ohne jeglichen Kopf, sodass eine 4-KiB-Anforderung exakt die 4-KiB-Größenklasse des Zuweisers trifft; bei `cap == 0` wird wie bei `new` nicht zugewiesen. Exklusives Destruieren gibt den rohen Block direkt frei.

- `len` / `cap` / `is_empty` / `remaining_mut`: Sichtbare Länge, Kapazität, Leereprüfung und verbleibend schreibbar.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: Lese-/Schreibzugriff und Längenanpassung der sichtbaren Bytes, `set_len` ist `unsafe`.
- `clear`: Versteckt alle Bytes und bucht bei exklusivem Besitz den am Blockanfang freigewordenen Präfix in die Kapazität zurück; getrennte Kopfblöcke werden gleichzeitig vom Kopf abgekoppelt und in den kopffreien Zustand zurückversetzt.
- `reserve`: Bei ausreichender verbleibender Kapazität wird nicht zugewiesen; als exklusiver Besitzer mit hinreichender Gesamtkapazität wird der Präfix zum Blockanfang verschoben und der freigewordene Präfix freigegeben; andernfalls wird ein neuer roher Block zugewiesen, dessen Kapazität den Maximumwert aus `len + additional`, `GROW_MIN` (64) und dem doppelten alten Kapazitätswert annimmt, woraufhin der Präfix kopiert wird.
- `put_slice` / `put_u8`: Stellt zuerst Platz sicher, dann wird angehängt.
- `split_to_frozen` / `freeze`: Die ersten `at` Bytes bzw. der gesamte Abschnitt werden in einen schreibgeschützten `LocalBuf` eingefroren, der denselben Block mit dem mutablen Wert teilt und dessen Bereiche sich nicht überlappen; kopffreie Blöcke erhalten beim ersten Teilen einen getrennten Kopf, `freeze` wechselt bei Lasten bis `INLINE_CAP` zum Inline-Kopieren und gibt den rohen Block frei.

`LocalMutRaw` ist der an den Kernel übergebene Token; `into_raw` bei `LocalBufMut` übergibt das sichtbare Präfix, `into_raw_mut` übergibt die gesamte Kapazität.

### Seitenblock-Pool

`SizeClass` ist eine fünfstufige Blockgrößen-Klassifizierung, `CLASS_CNT` beträgt 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` beträgt jeweils 1, 2, 4, 16 und 64 KB.
- `block_per_arena`: Die ersten drei Stufen enthalten je 64 Blöcke pro Arena, `K16` umfasst 32 Blöcke, `K64` umfasst 16 Blöcke.
- `arena_byte_len`: Blockgröße mal Blockanzahl, stets ein Vielfaches von 4 KB.
- `for_size`: Die kleinste Stufe, die die Größe aufnimmt; null oder über 64 KB liefern `None`.

`PoolCfg` beschreibt die Reclaim-Strategie; `new` behält standardmäßig keine Arenen, Reclaiming erfolgt erst nach zwei aufeinanderfolgenden Idle-Ticks.

- `with_min_keep_arena` / `min_keep_arena`: Mindestanzahl an Arenen, die je Stufe im Idle-Zustand beibehalten wird.
- `with_idle_tick_min` / `idle_tick_min`: Anzahl aufeinanderfolgender Idle-Ticks, bevor Reclaiming gestattet ist.

`BufPool` hält innerhalb eines Kerns fünf Stufen von Seitenblockbereichen, wobei jeder Bereich direkt vom Kernel gemappt wird und der Blockstatus in eine `u64`-Bitmaske gepackt ist: Die Verfügbarkeitsbits der ersten 64 Seitenblockbereiche liegen inline im Bucket, weitere werden in eine Ergänzungsbittmaske ausgelagert. Zuweisung und Freigabe sind inline-Hot-Pfade; bei der Freigabe wird nur dann das Verfügbarkeitsbit gesetzt, wenn ein Seitenblockbereich von vollständig belegt auf freie Blöcke wechselt, in allen anderen Fällen bleibt die Bittmaske unangetastet. Der Bucket-Zustand befindet sich in einer `UnsafeCell`, wobei jede Operation innerhalb desselben Aufrufs genau einmal ein exklusives Borrowing übernimmt und es sofort beendet – weder entstehen Borrowing-Konflikte noch werden `RefCell`-Laufzeitprüfungen fällig; `handle_cnt` ist als erstes Strukturfeld positioniert, teilt die erste Cache-Zeile mit der `Rc`-Zählung und dem Heißfeld des ersten Buckets; der Freigabepfad liest es zuerst und entscheidet anschließend, ob der Leerzustand angefasst wird.

- `new` / `with_cfg` / `cfg`: Pool anlegen und Strategie lesen bzw. setzen.
- `alloc` / `alloc_for`: Ein Block der angegebenen Stufe bzw. der minimal passenden Größe wird ausgeliehen; Letzterer liefert bei null und überdimensionierten Größen `None`.
- `trim_idle_rss`: Nimmt eine monotone Nanosekunden-Messung entgegen, schätzt den Hochwasserpegel per ganzzahligem exponentiell gewichtetem gleitendem Mittel, löst die Abbildung idle Arenen oder verwirft persistente Seiten vor Ort und liefert die rezyklierte Anzahl.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: Aktive Blöcke, abgebildete Arenen und abgebildete Bytes.
- Clonen erhöht nur die Handle-Anzahl; wird der letzte Handle freigegeben, so werden vollständig idle Arenen sofort abgemappt, aktive Arenen werden bei Rückgabe des letzten Blocks selbstständig freigegeben.
- Implementiert `ReclaimHook`, `on_reclaim` leitet an `trim_idle_rss` weiter.

`PooledBuf` ist ein ausgeliehener schreibbarer Block; Destruktion, Freezing oder Token-Freigabe geben den Block an die Arena zurück.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: Sichtbare Länge, Blockgröße, Stufe und Längenanpassung.
- `as_slice` / `as_mut_slice` / `set_len`: Sichtbare Bytes und `unsafe`-Längenanpassung.
- `freeze`: Einfriert die sichtbaren Bytes in einen `LocalBuf`, der Kopf wird durch einen Blockkopf mit benutzerdefiniertem Free-Callback ersetzt; selbst wenn alle Pool-Handles freigegeben sind, gibt die Destruktion der letzten Ansicht den Block an die korrekte Arena zurück, ein leerer Wert wird direkt zurückgegeben.
- Implementiert `IoBuf`, `IoBufMut` und `SetLen`; der Token `PooledRaw` hält den gesamten Block.

### Kombinatoren

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` und `WriteAtRentExt` werden für alle entsprechenden Ströme automatisch implementiert und liefern native `impl Future`-Ergebnisse ohne Boxing.

- `read_exact`: Füllt `0..buf_cap()`; der erste Durchgang übergibt den Puffer direkt an den Stream ohne `Slice`-Verhüllung, bei Vollladung wird sofort zurückgegeben, erst Teil-Lesen oder `Interrupted` leiten in die Fortsetzungsschleife; null Kapazität liefert direkt Erfolg, mehr als `u32::MAX` wird vor der Übergabe abgelehnt; ein vorzeitiges Quellenende meldet `UnexpectedEof`, das Verkleinern des Puffers durch den Stream meldet `InvalidData`.
- `write_all`: Schreibt den gesamten initialisierten Präfix; der erste Durchgang übergibt den Puffer ebenfalls direkt, bei einmaligem Vollschreiben wird sofort zurückgegeben; akzeptiert der Empfänger keine einzigen Bytes, wird `WriteZero` gemeldet.
- `write_vec_all`: Schreibt den gesamten Vektor gemäß `total_len`; nach Teil-Schreibvorgängen blendet der interne Cursor die akzeptierten Bytes aus, die nächste Runde setzt an der korrekten Position fort.
- `read_exact_at`: Liest per `&self` fortlaufend ab der Position `off`, das Offset rückt mit dem Fortschritt vor; überschreitet die Offset-Addition `u64`, wird `BufError::OffsetOverflow` gemeldet.
- `write_all_at`: Schreibt per `&mut self` exklusiv an der Position, verhindert Schreib-Interleaving am selben Handle.

Bei Fehlern in den einzelnen Methoden wird der Puffer zusammen mit dem Fehler zurückgegeben.

### Gemanagtes Kopieren

`copy_managed` und `copy_managed_pooled` schreiben das jeweils vom gemanagten Lese-Reader geliehene Fenster in den Schreib-Endpunkt; das Fenster wird zunächst in einen Staging-Puffer kopiert, dann per `consume` inaktiviert, erst danach wird der Schreibvorgang übermittelt, sodass der Schreibende den Ringpuffer des Lesers nicht entlehnt.

- `copy_managed`: In der ersten Runde wird ein fester 64-KB-kopffreier `LocalBufMut`-Puffer als Zwischenspeicher zugewiesen, in jeder weiteren Runde wird nach `clear` `put_slice` ausgeführt.
- `copy_managed_pooled`: Die erste Runde holt aus dem Pool den minimalen Block, der das Fenster aufnimmt; wächst das Fenster, wird höchstens bis `K64` aufgestiegen, über allen Stufen wird `InvalidInput` gemeldet; der Staging-Block stammt aus dem Pool und wird bei Fehlschlag oder Abbruch direkt zurückgegeben.
- Beide liefern die Gesamtzahl der vom Schreib-Endpunkt akzeptierten Bytes; überschreitet die Zählung `u64`, wird `InvalidData` gemeldet.

Der Unterschied besteht nur in der Staging-Quelle: ersteres erstellt einen eigenen Heap-Block, letztere rezykliert einen Pool-Block.

### Optionale Bytes-Handles

Ist die optionale `bytes`-Abhängigkeit aktiviert, kapselt `ByteBuf` den unveränderlichen `Bytes`-Wert, `ByteBufMut` kapselt `BytesMut`; beide sind `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner` sowie bidirektionale Umwandlung mit `Bytes`; implementiert `IoBuf`, der Token ist der `Bytes`-Wert selbst.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; implementiert `IoBuf`, `IoBufMut` und `SetLen`, die schreibbare Adresse erstreckt sich über die gesamte Kapazität.

### Fehler

`BufError` besitzt drei Varianten: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` und `OffsetOverflow { off, delta }`; die Umwandlung in `io::Error` wird einheitlich auf `InvalidInput` abgebildet.
