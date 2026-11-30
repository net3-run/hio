[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio-runtimens lågminnesgrundlager tillhandahåller tre strukturer för en enkelkärnig händelseloop: en intrusiv väntkedja, sidhanterade pågående slots och en tabell som cachar beskrivares ready-tillstånd.

Completion-baserade systemanrop håller bufferten och plattformsstrukturerna ända till retur, men uppgiften kan ändå avbrytas först; schemaläggaren måste dessutom tömma wakers i FIFO-ordning och lämna edge-händelser som kärnan rapporterar endast en gång kvar på användarsidan. Alla tre strukturerna tillhör en enda CPU-kärna och delas inte mellan trådar.

## Huvudfunktioner

- Intrusiv väntkedja: `LinkNode` upptar 16 byte och lokaliseras av framåt-/bakåtpekare och en fast offset; listan äger inga element, `DrainGuard` använder en sentinel för att åstadkomma en reentrant-säker FIFO-tömning, och återanrop kan fortsätta att köas efter sentineln.
- Pågående slot: `InFlightSlot` är exakt 64 byte, `SlotCtx` ligger vid offset 0, och plattformens överlagringsstruktur kan ge slotadressen direkt till kärnan.
- Orphan-payload: Vid avbokning lagras payloads med storlek upp till 24 byte och justering upp till 8 byte inline; övriga payloads boxas. Båda frigörs först när completion anländer, och destruktion sker fortfarande på ägarkärnan.
- Sidhanterad slab: varje sida är 4 KB och rymmer 64 slots; två nivåer av `u64`-bitmappar använder en `trailing_zeros` var för att hitta en tom sida och en tom slot.
- Adaptiv återvinning: `PagedSlab::reclaim_idle` uppskattar antalet aktiva slots med en heltals-EWMA och frigör endast sidor vars mask är helt fylld.
- ABA-skydd: den högsta generationen för återvunna sidor höjer den monotona `gen_floor`, nya sidor börjar på högre generationer, och sena completions träffar inte en återanvänd slot.
- Ready-cache: `ReadySlot` är högst 48 byte och lagrar `ReadyMask`, antalet läsbara byte samt wakers för läs- och skrivsidan; segmentåtervinning kräver på samma sätt att alla slots är tomma.
- Liveness-kontroll med en enda jämförelse: en slot lägger generationen oförändrad i de låga 32 bitarna av ett 64-bitarsord, och den högsta biten reserveras som ledig markering; nycklar som överstiger `GEN_MAX` avvisas först, och en enda jämförelse avgör om den är levande. Lediga slots, pensionerade slots och tomma katalogposter matchar ingen nyckel, så sena händelser och förfalskade nycklar kan inte komma in.
- Cache för senaste slot: den senast levererade eller frigjorda sloten finns kvar i tabellen tillsammans med adress och nyckel; dess registrering och avregistrering läser inte katalogen och rör inte bitmappen; när en anslutning stängs träffas exakt den cacherad som värmdes upp när anslutningen accepterades.
- Inga externa beroenden: använder endast standardbiblioteket och `hio_trait`-layoutassertioner, och inför inga lås, atomics eller typer som delas mellan kärnor.
- Kompileringstidslayout: kritiska strukturer låser byte-storlekar och justering med `assert_size!` och `assert_align!`.

## Fillayout

- `src/lib.rs`: modulexporter; offentliga typer importeras alla från crate-roten.
- `src/list.rs`: `LinkNode`, `IntrusiveList` och `DrainGuard`.
- `src/slot.rs`: 64-byte `InFlightSlot`, generationsnyckel och orphan-payload-kontext.
- `src/paged.rs`: 4 KB-sidor, tvånivåbitmapp och sidåtervinning.
- `src/ready.rs`: ready-slots inom 48 byte, segmentkatalog och ready-cache.
- `examples/slab_basic.rs`: komplett körbart exempel.

## Användning och gränssnitt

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

Ett komplett exempel finns i [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Gränssnitt

### Intrusiv länkad lista

`LinkTarget` anger byteoffset `NODE_OFFSET` för den inbäddade `LinkNode`; när ett värde väl har lagts i listan måste det behålla en fast adress, och demonstrationen gör detta med `Box` plus pinning.

`IntrusiveList<T>` äger inte elementen utan skriver bara om nodpekarna.

- `new` / `is_empty`: skapar en tom lista och kontrollerar tomhet.
- `push_back` / `push_front`: lägger in i slutet eller början av listan; anroparen garanterar att målet är fixerat och inte länkat i någon annan lista.
- `peek_front` / `peek_back`: läser första/sista målet utan att ta bort det från listan.
- `pop_front` / `pop_back`: tar bort från listan och returnerar målet.
- `remove`: tar bort ett angivet mål i konstant tid; returnerar `false` om det inte finns i listan.
- `detach_all`: tar loss hela listan i konstant tid och tömmer den ursprungliga listan.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentineln markerar i listans ände gränsen för den aktuella tömningsomgången, och endast element före sentineln poppas.

`DrainGuard::new` hänger en sentinel i listans ände, och `pop_next` returnerar elementen före sentineln i tur och ordning; när vakten destrueras tas sentineln bort. Under tömningen får återanrop endast göra `push_back` eller `remove`; nya element hamnar efter sentineln och förlänger inte den aktuella omgången.

### Pågående slots

`SlotState` är `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` och `OrphanNotif`.

`InFlightSlot` är fast 64 byte; status och orphan-markering packas i samma byte.

- `new`: skapar en ledig slot med angiven generation.
- `arm`: sloten går från ledig till `Submitted` och registrerar operationstyp och aux-markering.
- `register_waker` / `complete` / `complete_notif`: registrerar en waker och tillämpar completion; tvåstegsoperationer går först till `PendingNotif` och väcker först när andra steget är klart.
- `take_result`: efter completion hämtas resultatkod och completion-flagga.
- `abandon`: när en uppgift kastas överlämnas payloaden; payloads med storlek upp till 24 byte och justering upp till 8 byte lagras inline, övriga boxas, och de destrueras först när completion anländer. Returnerar `true` om sloten kan frigöras omedelbart.
- `abandon_keep_ctx`: när kärnan fortfarande håller kontextens överlagringsstruktur ändras endast status; payloaden skrivs inte.
- `reset_free`: rensar sloten och avancerar generationen; när generationen är uttömd rapporteras att den inte kan återanvändas.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: läser status, flaggor och generation.
- `ctx_raw_ptr` / `raw_ctx_ptr`: hämtar kontextens råadress; `gen_raw` / `is_free_raw` läser generation och ledig status utan att bilda en referens.

`SlotCtx` är en 32-byte union; dess offset 0 sammanfaller med slotens adress.

- `empty` / `is_inline`: skapar en tom kontext och avgör om payloaden kan lagras inline.
- `raw_ptr`: en rå 32-byte-vy som lämnas till plattformen.
- `store_orphan` / `drop_orphan`: skriver en orphan-payload och installerar en destruktor, eller frigör på ägarkärnan.

`SlotKey` består av `idx` och `r#gen`; `encode` / `decode` konverterar mellan 64-bitarsord och nycklar. `CompleteAction` är `None`, `Wake` och `ReleaseSlot`.

### Sidhanterad slab

`PagedSlab` hanterar 64 pågående slots i 4 KB-sidor; `SLOT_PER_PAGE` är antalet slots per sida, `Page` är sidlayouttypen, och kompileringstidsassertioner säkerställer 4096 byte samt 4096-byte-justering.

- `new` / `with_min_keep_page`: skapar tabellen och anger minsta antal sidor som ska behållas.
- `alloc` / `free`: allokerar en inläst slot och returnerar nyckeln, eller frigör via nyckel; slots med uttömd generation pensioneras och återgår inte till den lediga bitmappen.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: hämtar råpekare, delad vy eller exklusiv vy via nyckel; en inaktuell nyckel returnerar `None`.
- `reclaim_idle`: tar emot en monoton nanosekundsklocka, frigör helt tomma sidor enligt EWMA-målet och returnerar antalet sidor.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: antal aktiva slots, antal aktiva sidor, upptagna byte och startgeneration för nya sidor.

### Ready-tabell

`ReadyTable` lagrar beskrivarstatus i segment med 64 slots; `READY_PER_SEG` är antalet slots per segment.

- `new` / `with_min_keep_seg`: skapar tabellen och anger minsta antal segment som ska behållas.
- `register` / `unregister`: registrerar en beskrivare och returnerar `ReadyKey`, eller avregistrerar via nyckel och avancerar generationen; den senast frigjorda sloten levereras först, resten tar den lägsta lediga sloten.
- `mark_ready`: slår samman ready-bitar och hint om läsbara byte och returnerar de wakers som väckts på läs- och skrivsidan.
- `take_rd_hint` / `peek_rd_hint`: tar bort eller läser hinten om läsbara byte; en inaktuell nyckel returnerar `None`.
- `poll_read` / `poll_write`: om den redan är ready returneras den cachade masken, annars registreras den aktuella wakern och `Pending` returneras; en inaktuell nyckel returnerar `Ready(None)`.
- `clear_ready`: tar bort angiven ready-bit; när den läsbara biten rensas kastas även byte-hintet.
- `reclaim_idle`: frigör helt tomma segment och returnerar antalet segment; segment som innehåller pensionerade slots behålls.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: råpekare och aktiv statistik.

`ReadyMask` är en sluten 4-bitars mängd (lagrad som `u8`), där `EMPTY`, `READ`, `WRITE`, `EOF` och `ERR` är fasta bitar; `from_raw` kastar okända bitar, `raw`, `is_empty`, `has`, `has_any`, `union` och `without` tillhandahåller bitoperationer, och dessutom implementeras `BitOr`, `BitOrAssign` samt `BitAnd`.

`ReadyKey` består av `idx` och `r#gen`; `encode` / `decode` konverterar mellan 64-bitarsord och nycklar. Generationen får inte överstiga `GEN_MAX` (2³¹ − 1); slots som når taket pensioneras och levereras inte längre. `ReadySlot` tillhandahåller `new`, `r#gen`, `rd_hint` och `ready_mask`.
