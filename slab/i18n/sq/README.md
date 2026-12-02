[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Shtresa bazë me memorie të ulët e runtime-it hio, e cila ofron tri struktura për ciklin e ngjarjeve me një bërthamë: zinxhirin intrusiv të pritjes, slotet në fluturim të menaxhuara me faqe, dhe tabelën që ruan në cache gjendjen e gatshmërisë së përshkruesve.

Thirrjet e sistemit të bazuara në përfundim mbajnë buferat dhe strukturat e platformës deri në kthim, ndërsa detyrat mund të anulohen më parë; planifikuesi duhet gjithashtu të zbrazë zgjuesit sipas rendit FIFO dhe t'i mbajë në anën e përdoruesit ngjarjet e skajit që kernel-i raporton vetëm një herë. Të tria strukturat i përkasin vetëm një bërthame dhe nuk ndahen ndërmjet fijeve.

## Karakteristikat kryesore

- Zinxhiri intrusiv i pritjes: `LinkNode` zë 16 bajt dhe pozicionohet nga treguesit përpara/prapa plus një offset fiks; lista nuk i zotëron elementet, `DrainGuard` përdor një sentinel për të realizuar zbrazje FIFO të sigurt ndaj rihyrjes, dhe callback-at mund të vazhdojnë të futen në radhë pas sentinelit.
- Slotet në fluturim: `InFlightSlot` është saktësisht 64 bajt, `SlotCtx` ndodhet në offset 0, dhe struktura e mbivendosjes së platformës mund t'i dorëzojë kernelit drejtpërdrejt adresën e slotit.
- Ngarkesat jetime: me rastin e anulimit, ngarkesat me madhësi deri në 24 bajt dhe rreshtim deri në 8 bajt ruhen inline, ndërsa ngarkesat e tjera vendosen në box; të dyja lirohen vetëm kur arrin përfundimi, ndërsa shkatërrimi mbetet në bërthamën pronare.
- Pllaka faqore: çdo faqe ka 4KB dhe mban 64 slote; bitmepat dykahësh `u64` përdorin secili një herë `trailing_zeros` për të gjetur faqen e lirë dhe slotin e lirë.
- Rikuperimi adaptativ: `PagedSlab::reclaim_idle` përdor EWMA me numra të plotë për të vlerësuar numrin e sloteve aktive dhe liron vetëm faqet, maska e të cilave është plotësisht e mbushur.
- Parandalimi i ABA: gjenerata maksimale e faqeve të rikuperuara rrit `gen_floor`-in monoton; faqet e reja nisin nga një gjeneratë më e lartë dhe përfundimet e vonuara nuk ndeshen me slote të ripërdorura.
- Cache-i i gatshmërisë: `ReadySlot` nuk kalon 48 bajt dhe ruan `ReadyMask`, numrin e bajteve të lexueshëm si dhe zgjuesit për anën e leximit dhe të shkrimit; rikuperimi i segmenteve gjithashtu kërkon që slotet të jenë plotësisht bosh.
- Verifikimi i jetësisë me një krahasim të vetëm: sloti vendos gjeneratën siç është në 32 bitët e poshtëm të një fjale 64-bitëshe, ndërsa biti më i lartë rezervohet si shënues i gjendjes bosh; çelësat që tejkalojnë `GEN_MAX` refuzohen paraprakisht dhe me një krahasim të vetëm përcaktohet nëse është i gjallë; slotet e lira, slotet e pensionuara dhe hyrjet bosh të drejtorisë nuk përputhen me asnjë çelës, kështu që ngjarjet me vonesë dhe çelësat e falsifikuar nuk mund të hyjnë.
- Cache-i i sloteve më të fundit: sloti i dorëzuar ose i liruar së fundmi, bashkë me adresën dhe çelësin, mbetet në tabelë; regjistrimi dhe çregjistrimi i tij nuk lexojnë drejtorinë dhe nuk prekin bitmepin; kur mbyllet një lidhje, përputhet pikërisht ai rresht i cache-së që u parangroh kur u pranua lidhja.
- Pa varësi të jashtme: përdoret vetëm biblioteka standarde dhe pohimet e layout-it të `hio_trait`; nuk futen bllokime, atome ose tipe të ndara ndërmjet bërthamave.
- Layout në kohën e përpilimit: strukturat kyçe fiksohen për madhësi në bajt dhe rreshtim nga `assert_size!` dhe `assert_align!`.

## Organizimi i skedarëve

- `src/lib.rs`: eksportet e modulit; të gjitha tipet publike importohen nga rrënja e crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` dhe `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` 64-bajtësh, çelësi i gjeneratës dhe konteksti i ngarkesës jetime.
- `src/paged.rs`: faqe 4KB, bitmep dykahësh dhe rikuperim në nivel faqeje.
- `src/ready.rs`: slot gatshmërie deri në 48 bajt, drejtoria e segmenteve dhe cache-i i gatshmërisë.
- `examples/slab_basic.rs`: demonstrim i plotë i ekzekutueshëm.

## Përdorimi dhe ndërfaqja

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

Për demonstrimin e plotë shihni [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Ndërfaqja

### Lista intrusive e lidhur

`LinkTarget` specifikon offset-in në bajt `NODE_OFFSET` të `LinkNode`-it të inkorporuar; pasi një vlerë futet në listë, ajo duhet të mbajë një adresë fikse; demonstrimi e arrin këtë me `Box` plus pin.

`IntrusiveList<T>` nuk i zotëron elementet, por vetëm rishkruan treguesit e nyjeve.

- `new` / `is_empty`: krijon një listë bosh dhe kontrollon nëse është bosh.
- `push_back` / `push_front`: futen në listë në fund ose në krye; thirrësi garanton që objektivi është i fiksuar dhe nuk është futur në asnjë listë tjetër.
- `peek_front` / `peek_back`: lexojnë objektivin e parë ose të fundit pa e hequr nga lista.
- `pop_front` / `pop_back`: heqin objektivin nga lista dhe e kthejnë atë.
- `remove`: heq objektivin e specifikuar në kohë konstante; kthen `false` nëse nuk është në listë.
- `detach_all`: merr të gjithë listën në kohë konstante dhe e zbraz listën origjinale.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentineli shënon në fund të listës kufirin e këtij raundi të zbrazjes; vetëm elementet përpara sentinelit nxirren.

`DrainGuard::new` var një sentinel në fund të listës dhe `pop_next` kthen me radhë elementet përpara sentinelit; kur guard-i shkatërrohet, sentineli hiqet. Gjatë zbrazjes, callback-at mund të bëjnë vetëm `push_back` ose `remove`, elementet e reja bien pas sentinelit dhe nuk e zgjasin këtë raund.

### Slotet në fluturim

`SlotState` është `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` dhe `OrphanNotif`.

`InFlightSlot` është fiks 64 bajt, dhe gjendja me shenjën e jetimit janë të paketuara në të njëjtin bajt.

- `new`: krijon një slot të lirë me gjeneratën e specifikuar.
- `arm`: sloti kalon nga i lirë në `Submitted`, duke regjistruar llojin e operacionit dhe shenjat ndihmëse.
- `register_waker` / `complete` / `complete_notif`: regjistrojnë zgjuesin dhe aplikojnë përfundimin; operacionet dypjesëshe kalojnë fillimisht në `PendingNotif` dhe zgjimi bëhet vetëm pasi përfundon pjesa e dytë.
- `take_result`: pas përfundimit merr kodin e rezultatit dhe shenjën e përfundimit.
- `abandon`: kur detyra hidhet poshtë, transferon ngarkesën; ngarkesat me madhësi deri në 24 bajt dhe rreshtim deri në 8 bajt ruhen inline, të tjerat vendosen në box dhe shkatërrohen vetëm kur arrin përfundimi; kthimi i `true` tregon se sloti mund të lirohet menjëherë.
- `abandon_keep_ctx`: kur kernel-i vazhdon të mbajë strukturën mbuluese të kontekstit, ndryshohet vetëm gjendja dhe nuk shkruhet ngarkesa.
- `reset_free`: pastron slotin dhe përparon gjeneratën; kur gjenerata shterohet, raporton se nuk mund të ripërdoret.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: lexojnë gjendjen, shenjat dhe gjeneratën.
- `ctx_raw_ptr` / `raw_ctx_ptr`: marrin adresën e papërpunuar të kontekstit; `gen_raw` / `is_free_raw` lexojnë gjeneratën dhe gjendjen bosh pa krijuar referenca.

`SlotCtx` është një union 32-bajtësh, offset 0 i të cilit përkon me adresën e slotit.

- `empty` / `is_inline`: krijojnë një kontekst bosh dhe përcaktojnë nëse ngarkesa mund të ruhet inline.
- `raw_ptr`: pamja e papërpunuar 32-bajtëshe që i dorëzohet platformës.
- `store_orphan` / `drop_orphan`: shkruajnë ngarkesën jetime dhe instalojnë shkatërruesin, ose e lirojnë në bërthamën pronare.

`SlotKey` përbëhet nga `idx` dhe `r#gen`; `encode` / `decode` konvertojnë midis fjalës 64-bitëshe dhe çelësit. `CompleteAction` është `None`, `Wake` dhe `ReleaseSlot`.

### Pllaka faqore

`PagedSlab` menaxhon 64 slote në fluturim me faqe 4KB; `SLOT_PER_PAGE` është numri i sloteve për faqe; `Page` është lloji i layout-it të faqes, me pretendim në kohën e përpilimit për 4096 bajt dhe rreshtim 4096.

- `new` / `with_min_keep_page`: krijojnë tabelën dhe përcaktojnë numrin minimal të faqeve që mbahen.
- `alloc` / `free`: alokojnë një slot të ngarkuar dhe kthejnë çelësin, ose lirojnë sipas çelësit; slotet me gjeneratë të shterur pensionohen dhe nuk rikthehen më në bitmepin e lirë.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: marrin treguesin e papërpunuar, pamjen e ndarë ose pamjen ekskluzive sipas çelësit; çelësat e skaduar kthejnë `None`.
- `reclaim_idle`: pranon një orë monotonike në nanosekonda, liron faqet plotësisht bosh sipas objektivit EWMA dhe kthen numrin e faqeve.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: numri i sloteve aktive, numri i faqeve aktive, bajtët e zënë dhe pika fillestare e gjeneratës për faqet e reja.

### Tabela e gatshmërisë

`ReadyTable` ruan gjendjen e përshkruesve në segmente me 64 slote; `READY_PER_SEG` është numri i sloteve për segment.

- `new` / `with_min_keep_seg`: krijojnë tabelën dhe përcaktojnë numrin minimal të segmenteve që mbahen.
- `register` / `unregister`: regjistrojnë një përshkrues dhe kthejnë `ReadyKey`, ose çregjistrojnë sipas çelësit dhe përparojnë gjeneratën; slotet e liruara së fundmi dorëzohen me përparësi, ndërsa për të tjerat merret sloti bosh më i ulët.
- `mark_ready`: bashkon bitët e gatshmërisë me sugjerimin e bajteve të lexueshëm dhe kthen zgjuesit e zgjuar në anën e leximit dhe të shkrimit.
- `take_rd_hint` / `peek_rd_hint`: marrin ose lexojnë sugjerimin e bajteve të lexueshëm; çelësat e skaduar kthejnë `None`.
- `poll_read` / `poll_write`: nëse është tashmë i gatshëm, kthejnë maskën e cache-uar, përndryshe regjistrojnë zgjuesin aktual dhe kthejnë `Pending`; çelësat e skaduar kthejnë `Ready(None)`.
- `clear_ready`: heq bitin e specifikuar të gatshmërisë; kur pastrohet biti i lexueshëm, hidhet edhe sugjerimi i bajteve.
- `reclaim_idle`: liron segmentet plotësisht bosh dhe kthen numrin e segmenteve; segmentet që përmbajnë slote të pensionuara mbahen.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: treguesi i papërpunuar dhe statistikat e elementeve aktive.

`ReadyMask` është një grup i mbyllur 4-bitësh (i ruajtur si `u8`), ku `EMPTY`, `READ`, `WRITE`, `EOF` dhe `ERR` janë bitë fiks; `from_raw` hedh poshtë bitët e panjohur, ndërsa `raw`, `is_empty`, `has`, `has_any`, `union` dhe `without` ofrojnë operacione bitësh; implementohen gjithashtu `BitOr`, `BitOrAssign` dhe `BitAnd`.

`ReadyKey` përbëhet nga `idx` dhe `r#gen`; `encode` / `decode` konvertojnë midis fjalës 64-bitëshe dhe çelësit. Gjenerata nuk e kalon `GEN_MAX` (2³¹ − 1); slotet që arrijnë në kufi pensionohen dhe nuk dorëzohen më. `ReadySlot` ofron `new`, `r#gen`, `rd_hint` dhe `ready_mask`.
