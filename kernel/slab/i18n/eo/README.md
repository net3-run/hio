[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Fundamenta malalta-memoria tavolo de la hio-rutino, kiu por la unukerna eventa ciklo provizas tri strukturojn: invazian atendliston, paĝigite administratajn envojajn lukojn, kaj tabelon, kiu kaŝas la prestatan staton de priskribiloj.

Kompletaj sistemo-vokoj tenas siajn buferojn kaj platformajn strukturojn ĝis reveno, sed taskoj povas esti nuligitaj antaŭe; la dissendilo devas ankaŭ elverŝi vekilojn laŭ FIFO-ordo kaj lasi la rando-eventojn, kiujn la kerno raporti nur foje, en la uzanta flanko. Ĉiuj tri strukturoj apartenas al nur unu krudo kaj ne dividatas inter gangoj.

## Kernaj trajtoj

- Invazia atendlisto: `LinkNode` okupas 16 bajtojn, lokata per antaŭaj kaj malantaŭaj indikiloj kaj fiksa devalo; la listo ne posedas la elementojn, kaj `DrainGuard` uzas sentinilon por rekure-sekura FIFO elverŝo – reenvokoj povas daŭre enlisti post la sentinilo.
- Envojaj lukoj: `InFlightSlot` estas ĝuste 64 bajtoj, `SlotCtx` situas je devalo 0, kaj la platforma kovranta strukturo povas direktigi la luko-adreson rekte al la kerno.
- Orfa ŝarĝaĵo: je nuligo, ŝarĝaĵoj kies grando ne superas 24 bajtojn kaj kies kongruo ne superas 8 bajtojn estas entegritaj; la restaj estas kastigitaj. Ambaŭ estas liberigitaj nur kiam la kompleto alvenas; destruo restas en la poseda krudo.
- Paĝigita tabulo: ĉiu paĝo enhavas 4KB, lokoj por 64 lukoj; duaj niveloj de `u64` bitojaroj, ĉiu uzas unu `trailing_zeros` por trovi malplenan paĝon kaj malplenan lukon.
- Adapta repreno: `PagedSlab::reclaim_idle` taksas la aktivan lukonombraĵon per enta EWMA kaj eldonas nur plene maskitajn paĝojn.
- ABA-prevenado: la maksimuma kodo de reprenata paĝo levas la monotaĵan `gen_floor`; novaj paĝoj komencas pli alte, kaj malfruintaj kompletoj ne trovas reuzitan lukon.
- Presta kaŝmemoro: `ReadySlot` ne superas 48 bajtojn, konservante `ReadyMask`, legeblan bajtonombraĵon kaj vekilojn de la lega kaj skriba flanko; segmenta repreno ankaŭ postulas ke ĉiuj lukoj estu malplenaj.
- Unukompara vivaĵo-judiko: luko metas la kodon senŝanĝe en la malsupajn 32 bitojn de la 64-bita vorto, kun la plej alta bito kiel malplena-marko; ŝlosiloj super `GEN_MAX` estas antaŭe rifuzitaj – unu komparo sufiĉas por decidi vivalon, kaj malplenaj lukoj, retiritaj lukoj kaj malplenaj katalogarangĝoj ne kongruas kun ajna ŝlosilo; malfruintaj eventoj kaj falsitaj ŝlosiloj ne eniras.
- Plej proksima luko-kaŝmemoro: la laste liverita aŭ liberigita luko kun sia adreso kaj ŝlosilo restas en la tabelo; ĝia registrado kaj malregistrado ne legas la katalogon kaj ne tuŝas la bitojaron; je konekta fermado, trafas precize tiun kaŝmemorlinion, kiun la konekta akcepto antaŭvarmigas.
- Neniuj eksteraj dependecoj: nur la norma biblioteko kaj la disponej-afirmoj de `hio_trait` estas uzataj; neniuj ŝlosiloj, atomaj aŭ interkrudaj dividataj tipoj estas alportataj.
- Kompiltempa disponejo: ŝlosilaj strukturoj estas fiksigitaj laŭ bajtgando kaj kongruo per `assert_size!` kaj `assert_align!`.

## Dosier-dispoziĝo

- `src/lib.rs`: modula elsendo; publikaj tipoj estas ĉiuj importataj de la krado-rako.
- `src/list.rs`: `LinkNode`, `IntrusiveList` kaj `DrainGuard`.
- `src/slot.rs`: 64-bajta `InFlightSlot`, kodo-ŝlosiloj kaj orfaŭ-kontekstoj.
- `src/paged.rs`: 4KB paĝoj, duaj niveloj de bitojaroj kaj paĝ-nivela repreno.
- `src/ready.rs`: lukoj ĝis 48 bajtoj, segmenta katalogo kaj presta kaŝmemoro.
- `examples/slab_basic.rs`: kompleta funkcianta demonstrado.

## Uzado kaj interajco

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

Kompleta demonstrado troviĝas en [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Interaĵo

### Invazia listo

`LinkTarget` indikas la bajtan devalon `NODE_OFFSET` de la entegrita `LinkNode`; la valoro, kiam enlistita, devas konservi fiksan adreson – la demonstrado faras tion per `Box` plus pinglado.

`IntrusiveList<T>` ne posedas elementojn; ĝi nur re-skrivas nodo-indikilojn.

- `new` / `is_empty`: krei malplenan liston kaj testi malplenon.
- `push_back` / `push_front`: enlisti ĉe la malsupra aŭ supra fino; la vokanta asertas ke la celo estas fiksada kaj ne enlistita en alia listo.
- `peek_front` / `peek_back`: legi la unuan kaj lastan celon sen ellistigo.
- `pop_front` / `pop_back`: ellisti kaj revenigi la celon.
- `remove`: konstanta-tempa forigo de specita celo; se ne enlistita, revenigi `false`.
- `detach_all`: konstanta-tempa preno de la tuta listo; la originala iĝas malplena.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinilo ĉe la list-fino markas la limon de la nuna elverŝo; nur elementoj antaŭ la sentinilo estas eltiritaj.

`DrainGuard::new` metas sentinilon ĉe la list-fino; `pop_next` sekve revenigas elementojn antaŭ la sentinilo; je gard-detruo la sentinilo estas forigita. Dum la elverŝo, reenvokoj nur povas `push_back` aŭ `remove`; novaj elementoj falas post la sentinilo kaj ne plilongas la roton.

### Envojaj lukoj

`SlotState` estas `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` kaj `OrphanNotif`.

`InFlightSlot` estas fikse 64 bajtoj; stato kaj orfa-marksitelo estas premataj en la sama bajto.

- `new`: krei malplenan lukon kun specita kodo.
- `arm`: luko pasas de malplena al `Submitted`, registante operac-tipon kaj help-marksitelon.
- `register_waker` / `complete` / `complete_notif`: regi vekilon, apliki kompleton; du-faza operaco unue eniras `PendingNotif`, kaj la dua fazo vekas post kompleto.
- `take_result`: post kompleto, preni la rezulton-kodaĵon kaj la komplet-marksitelon.
- `abandon`: je taska forlaso, transdoni la ŝarĝaĵon; ŝarĝaĵoj kies grando ne superas 24 bajtojn kaj kies kongruo ne superas 8 bajtojn estas entegritaj, la restaj estas kastigitaj; destruo okazas nur je kompleto-alveno, kaj `true` revenas se la luko tuj libereblas.
- `abandon_keep_ctx`: kiam la kerno ankoraŭ tenas la kontekst-kovrantan strukturon, ŝanĝi nur la staton, ne skribi la ŝarĝaĵon.
- `reset_free`: purigi la lukon kaj antaŭenigi la kodon; ĉe kodo-elpreno, raporti ne-reuzeblecon.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: legi staton, marksitelojn kaj kodon.
- `ctx_raw_ptr` / `raw_ctx_ptr`: preni la krudan adreson de la konteksto; `gen_raw` / `is_free_raw` legas kodon kaj malplenan staton sen referenco-formado.

`SlotCtx` estas 32-bajta unio; devalo 0 kongruas kun la luko-adreso.

- `empty` / `is_inline`: krei malplenan kontekston, testi ĉu ŝarĝaĵo povas esti entegrita.
- `raw_ptr`: kruda 32-bajta vidpo al la platformo.
- `store_orphan` / `drop_orphan`: skribi orfan ŝarĝaĵon kaj instali destruon, aŭ eldoni en la poseda krudo.

`SlotKey` konsistas el `idx` kaj `r#gen`; `encode` / `decode` konvertas inter 64-bita vorto kaj ŝlosilo. `CompleteAction` estas `None`, `Wake` kaj `ReleaseSlot`.

### Paĝigita tabulo

`PagedSlab` administras 64 envojajn lukojn per 4KB paĝoj; `SLOT_PER_PAGE` estas la luko-nombro per paĝo; `Page` estas la paĝ-disponeja tipo, kompiltempa-afirmita kiel 4096 bajtoj kun kongruo 4096.

- `new` / `with_min_keep_page`: krei la tablon kaj fiksi la minimuman konservitan paĝonombraĵon.
- `alloc` / `free`: doni ŝarĝitan lukon kaj revenigi ŝlosilon, aŭ liberigi laŭ ŝlosilo; lukoj kun elprenita kodo retiriĝas kaj ne plu revenas al la malplena bitojaro.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: preni krudan indikilon, dividatan viden aŭ posedan viden laŭ ŝlosilo; malvalidaj ŝlosiloj revenigas `None`.
- `reclaim_idle`: akcepti monota nanosekundan horloĝon, eldoni plene malplenajn paĝojn laŭ EWMA-celo kaj revenigi la paĝonombraĵon.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: aktivaj lukoj, aktivaj paĝoj, okupitaj bajtoj kaj nova-paĝa kod-enco.

### Presta tabelo

`ReadyTable` konservas priskribilan staton en 64-lukaj segmentoj; `READY_PER_SEG` estas la luko-nombro per segmento.

- `new` / `with_min_keep_seg`: krei la tablon kaj fiksi la minimuman konservitan segmentonombraĵon.
- `register` / `unregister`: regi priskribilon kaj revenigi `ReadyKey`, aŭ malregi laŭ ŝlosilo kaj antaŭenigi kodon; la laste liberigita luko estas unue liverita, la restaj prenas la plej malaltan malplenan lukon.
- `mark_ready`: kombini prestajn bitojn kaj legeblan bajtonindikon, revenigante vekilojn vekitajn de la lega kaj skriba flanko.
- `take_rd_hint` / `peek_rd_hint`: preni aŭ legi la legeblan bajtonindikon; malvalidaj ŝlosiloj revenigas `None`.
- `poll_read` / `poll_write`: se presta, revenigi la kaŝmemor-maskejnon; alie regi la nunan vekilon kaj revenigi `Pending`; malvalidaj ŝlosiloj revenigas `Ready(None)`.
- `clear_ready`: fori specifan prestan biton; ĉe forigo de la legebla bito, ankaŭ forigi la bajtonindikon.
- `reclaim_idle`: eldoni plene malplenajn segmentojn kaj revenigi la segmentonombraĵon; segmentoj kun retiritaj lukoj estas konservataj.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: kruda indikilo kaj aktivaj statistikoj.

`ReadyMask` estas fermita 4-bita aĵaro (stokita kiel `u8`); `EMPTY`, `READ`, `WRITE`, `EOF` kaj `ERR` estas fikse bitoj; `from_raw` forigas nekonatajn bitojn; `raw`, `is_empty`, `has`, `has_any`, `union` kaj `without` provizas bitajn operojn; ankaŭ `BitOr`, `BitOrAssign` kaj `BitAnd` estas implementitaj.

`ReadyKey` konsistas el `idx` kaj `r#gen`; `encode` / `decode` konvertas inter 64-bita vorto kaj ŝlosilo. Kodo ne superas `GEN_MAX` (2³¹ − 1); lukoj ĉe la pinto post retiro ne plu liveriĝas. `ReadySlot` provizas `new`, `r#gen`, `rd_hint` kaj `ready_mask`.
