[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Nízkomemóriová základná vrstva hio runtime. Poskytuje jednojadrovému event loopu tri štruktúry: invazívny čakací reťazec, stránkovane riadené in-flight sloty a tabuľa s cachovaným stavom hotovosti deskriptorov.

Completing system call drží buffer aj platformovú štruktúru až do momentu návratu, no úloha môže byť zrušená skôr; scheduler musí okrem toho vyprázdniť wakery v poradí FIFO a ponechať na userspace strane edge eventy, ktoré kernel hlási len raz. Všetky tri štruktúry patria výlučne jednému jadierku a medzi vláknami sa nezdieľajú.

## Kľúčové vlastnosti

- Invazívny čakací reťazec: `LinkNode` má 16 bajtov a umiestňuje sa pomocou predného a zadného ukazovateľa a pevného offsetu; reťazec neobsahuje prvky, `DrainGuard` realizuje reentrabilné bezpečné FIFO drain pomocou sentinelu, spätné volanie môže pokračovať v enqueuingu za sentinelom.
- In-flight slot: `InFlightSlot` má presne 64 bajtov, `SlotCtx` sa nachádza na offsete 0, platformová overlay štruktúra umožňuje odovzdať adresu slotu priamo kernelu.
- Orfanovaná záťaž: pri zrušení sa záťaž veľkosti do 24 bajtov a zarovnania do 8 bajtov ukladá inline, ostatné záťaže sa boxujú; oboje sa uvoľní až po príchode completionu, deštrukcia zostáva na jadierku vlastníka.
- Stránková tabuľa: každá stránka 4 KB poberá 64 slotov, dvojúrovňová `u64` bitmapa pomocou jedného `trailing_zeros` identifikuje voľnú stránku a voľný slot.
- Adaptívny reclaimer: `PagedSlab::reclaim_idle` odhaduje počet aktívnych slotov celočíselnou EWMA a uvoľňuje len stránky s plnou maskou.
- Ochrana pred ABA: maximálna generácia reclaimer stránok zdvíha monotónny `gen_floor`, nové stránky začínajú z vyššej generácie, opoždelený completion nenapadne reštartovaný slot.
- Cache hotovosti: `ReadySlot` má najviac 48 bajtov, ukladá `ReadyMask`, počet čitateľných bajtov a wakery po čítacej aj zapisovacej strane; reclaimer segmentu rovnako vyžaduje, aby boli všetky sloty prázdne.
- Single-comparison survival check: slot vloží generáciu bez zmeny do nižších 32 bitov 64-bitového slova, najvyšší bit slúži ako značka voľnosti; kľúče nad `GEN_MAX` sa odmietnu vopred, jediné porovnanie stačí na určenie, či je slot živý; voľné sloty, vyrazené sloty a prázdne položky directory nezhodujú sa s žiadnym kľúčom – ani opoždelené udalosti, ani falšované kľúče sa nedostanú.
- Cache posledného slotu: posledne doručený alebo uvoľnený slot spolu s adresou a kľúčom zostáva v tabuli, jeho registrácia a odhlásenie nečítajú directory a nedotýkajú sa bitmapy; pri uzatvorení spojenia presne trafí tú istú cache line, ktorá sa prehriala pri akceptovaní spojenia.
- Bez externých závislostí: používa len štandardnú knižnicu a layout asserty z `hio_trait`, nezavádza locky, atomy ani typy zdieľané medzi jadierkami.
- Kompilačný layout: kľúčové štruktúry majú pevnú veľkosť a zarovnanie bajtov prostredníctvom `assert_size!` a `assert_align!`.

## Rozloženie súborov

- `src/lib.rs`: export modulov, všetky verejné typy sa importujú z koreňa crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` a `DrainGuard`.
- `src/slot.rs`: 64-bajtový `InFlightSlot`, kľúč generácie a kontext orfanovanej záťaže.
- `src/paged.rs`: 4 KB stránky, dvojúrovňová bitmapa a stránkové reclaiming.
- `src/ready.rs`: ready slot do 48 bajtov, segmentová directory a cache hotovosti.
- `examples/slab_basic.rs`: kompletný spustiteľný príklad.

## Použitie a rozhranie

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

Kompletný príklad nájdete v [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Rozhranie

### Invazívny zoznam

`LinkTarget` deklaruje byteový offset `NODE_OFFSET` zabudovaného `LinkNode`; hodnota, ktorá raz vstúpi do zoznamu, musí zachovať pevnú adresu – príklad to dosahuje pomocou `Box` s pin.

`IntrusiveList<T>` neobsahuje prvky, len prepisuje ukazovatele uzlov.

- `new` / `is_empty`: vytvorenie prázdneho zoznamu a test, či je prázdny.
- `push_back` / `push_front`: vloženie na konci alebo na začiatku zoznamu; volajúci garantuje, že cieľ má pevnú adresu a nie je súčasťou iného zoznamu.
- `peek_front` / `peek_back`: prečítanie prvého alebo posledného cieľa bez odpojenia zo zoznamu.
- `pop_front` / `pop_back`: odpojenie zo zoznamu a vrátenie cieľa.
- `remove`: odobranie zadaného cieľa v konštantnom čase; ak cieľ nie je v zozname, vráti `false`.
- `detach_all`: prevzatie celého zoznamu v konštantnom čase, pôvodný zoznam sa vyprázdni.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinel na konci zoznamu označuje hranicu aktuálnej fázy drain; oddeľujú sa len prvky pred sentinelom.

`DrainGuard::new` pripevní sentinel na koniec zoznamu, `pop_next` po sebe vráti prvky pred sentinelom; pri deštrukcii guarda sa sentinel odstráni. Počas drain môže spätné volanie len `push_back` alebo `remove`; nové prvky sa umiestnia za sentinel a nepredlžujú aktuálnu fázu.

### In-flight slot

`SlotState` má hodnoty `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` a `OrphanNotif`.

`InFlightSlot` má fixných 64 bajtov; stav a orphan flag sú stlačené do jedného bajtu.

- `new`: vytvorenie voľného slotu s zadanou generáciou.
- `arm`: slot prejde z voľného stavu do `Submitted`, zaznamená sa typ operácie a pomocná značka.
- `register_waker` / `complete` / `complete_notif`: registrácia wakera, aplikácia completionu; dvojfázová operácia najprv prejde do `PendingNotif`, wakeup sa vykoná až po dokončení druhej fázy.
- `take_result`: po completionu sa odobere výsledný kód a flag completionu.
- `abandon`: pri zahodení úlohy sa prevezme záťaž; záťaž do 24 bajtov s zarovnaním do 8 bajtov sa uloží inline, ostatné sa boxujú, deštrukcia sa vykoná až po príchode completionu; vrátenie `true` označuje, že slot sa dá okamžite uvoľniť.
- `abandon_keep_ctx`: ak kernel stále drží kontextovú overlay štruktúru, zmení sa len stav, záťaž sa nepíše.
- `reset_free`: vyčistenie slotu a zdvihnutie generácie; pri vyčerpaní generácií sa nahlási, že slot nie je opäť použiteľný.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: čítanie stavu, značky a generácie.
- `ctx_raw_ptr` / `raw_ctx_ptr`: získanie raw adresy kontextu; `gen_raw` / `is_free_raw` vedia generáciu a stav voľnosti bez vytvorenia reference.

`SlotCtx` je 32-bajtový union, offset 0 zhoduje s adresou slotu.

- `empty` / `is_inline`: vytvorenie prázdneho kontextu, test, či sa dá záťaž uložiť inline.
- `raw_ptr`: raw 32-bajtový view pre platformu.
- `store_orphan` / `drop_orphan`: zápis orfanovanej záťaže s inštaláciou deštrukcie, alebo uvoľnenie na jadierku vlastníka.

`SlotKey` pozostáva z `idx` a `r#gen`, `encode` / `decode` konvertuje medzi 64-bitovým slovom a kľúčom. `CompleteAction` má hodnoty `None`, `Wake` a `ReleaseSlot`.

### Stránková tabuľa

`PagedSlab` riadi 64 in-flight slotov po stránkach 4 KB, `SLOT_PER_PAGE` udáva počet slotov na stránku, `Page` je typ layoutu stránky s kompoilačnou aserciou 4096 bajtov a zarovnaním 4096.

- `new` / `with_min_keep_page`: vytvorenie tabule a nastavenie minimálneho počtu zachovaných stránok.
- `alloc` / `free`: alokácia naloženého slotu s vrátením kľúča, alebo uvoľnenie podľa kľúča; slot s vyčerpanou generáciou sa vyraduje a sa už nevráti do voľnej bitmapy.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: získanie raw ukazovateľa, zdieľaného view alebo exklusívneho view podľa kľúča; expirovaný kľúč vráti `None`.
- `reclaim_idle`: berie monotónny nanosekundový čas, uvoľní úplne prázdne stránky podľa EWMA cieľa a vráti ich počet.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: počet aktívnych slotov, počet aktívnych stránok, obsadené bajty a východisková generácia nových stránok.

### Tabuľa hotovosti

`ReadyTable` ukladá stav deskriptorov v segmentoch po 64 slotov, `READY_PER_SEG` udáva počet slotov na segment.

- `new` / `with_min_keep_seg`: vytvorenie tabule a nastavenie minimálneho počtu zachovaných segmentov.
- `register` / `unregister`: registrácia deskriptora s vrátením `ReadyKey`, alebo odhlásenie podľa kľúča so zdvihnutím generácie; najneskôr uvoľnený slot sa predá prednostne, ostatné zaberajú najnižší voľný slot.
- `mark_ready`: zlúči ready flagy a hint o počte čitateľných bajtov, vráti prebudené wakery po čítacej aj zapisovacej strane.
- `take_rd_hint` / `peek_rd_hint`: odobratie alebo prečítanie hintu o čitateľných bajtoch; expirovaný kľúč vráti `None`.
- `poll_read` / `poll_write`: ak je hotové, vráti cache masku, inak zaregistruje aktuálny waker a vráti `Pending`; expirovaný kľúč vráti `Ready(None)`.
- `clear_ready`: odstráni zadané ready flagy; pri vyčistení read flagu sa zároveň zahodí hint o bajtoch.
- `reclaim_idle`: uvoľní úplne prázdne segmenty a vráti ich počet; segmenty obsahujúce vyrazené sloty sa zachovajú.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: raw ukazovateľ a aktívne štatistiky.

`ReadyMask` je uzavretá množina 4 bitov (uchovávaná ako `u8`), `EMPTY`, `READ`, `WRITE`, `EOF` a `ERR` sú fixné flagy; `from_raw` zahodí neznáme flagy, `raw`, `is_empty`, `has`, `has_any`, `union` a `without` poskytujú bitové operácie, navyše sú implementované `BitOr`, `BitOrAssign` a `BitAnd`.

`ReadyKey` pozostáva z `idx` a `r#gen`, `encode` / `decode` konvertuje medzi 64-bitovým slovom a kľúčom. Generácia neprekročí `GEN_MAX` (2³¹ − 1); sloty, ktoré dosiahnu limit, sa po vyradení už nepredávajú. `ReadySlot` ponúka `new`, `r#gen`, `rd_hint` a `ready_mask`.
