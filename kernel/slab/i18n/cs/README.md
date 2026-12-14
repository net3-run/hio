[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Nízkopaměťová základní vrstva běhového prostředí hio poskytuje pro jednojádrovou smyčku událostí tři struktury: intruzivní čekací řetěz, stránkově spravované in-flight sloty a tabulku pro cachování stavu připravenosti deskriptorů.

Systémová volání s dokončením drží buffer a platformní strukturu až do návratu, zatímco úloha může být zrušena dříve; plánovač musí také vyprázdnit wakery v pořadí FIFO a události typu edge, které jádro ohlásí pouze jednou, ponechat na straně uživatele. Všechny tři struktury patří vždy jedinému jádru a nesdílejí se mezi vlákny.

## Hlavní vlastnosti

- Intruzivní čekací řetěz: `LinkNode` zabírá 16 bajtů a je určen předním a zadním ukazatelem a pevným offsetem; seznam nevlastní prvky, `DrainGuard` pomocí sentinelu zajišťuje reentrantně bezpečné vyprázdnění FIFO a callback může po sentinelu dál vkládat do fronty.
- In-flight slot: `InFlightSlot` má přesně 64 bajtů, `SlotCtx` je na offsetu 0 a platformní překryvná struktura může jádru předat adresu slotu přímo.
- Osiřelý payload: při zrušení se payload o velikosti nejvýše 24 bajtů a zarovnání nejvýše 8 bajtů ukládá inline, ostatní payloady se boxují; oba se uvolní až při příchodu dokončení a destrukce zůstává na vlastnickém jádru.
- Stránkový slab: každá stránka má 4KB a pojme 64 slotů, dvouúrovňová bitmapa `u64` najde volnou stránku a volný slot jedním použitím `trailing_zeros`.
- Adaptivní recyklace: `PagedSlab::reclaim_idle` odhaduje počet aktivních slotů celočíselným EWMA a uvolňuje pouze stránky s plnou maskou.
- Ochrana proti ABA: maximální generace recyklované stránky zvyšuje monotónní `gen_floor`, nové stránky začínají na vyšší generaci a opožděné dokončení netrefí znovu použitý slot.
- Cache připravenosti: `ReadySlot` nemá více než 48 bajtů a uchovává `ReadyMask`, počet čitelných bajtů a wakery pro čtení i zápis; recyklace segmentu rovněž vyžaduje, aby všechny sloty byly prázdné.
- Určení živosti jediným porovnáním: slot uloží generaci beze změny do spodních 32 bitů 64bitového slova, nejvyšší bit zůstává jako značka volnosti; klíče přesahující `GEN_MAX` se odmítnou předem, živost se určí jediným porovnáním, volné sloty, vyřazené sloty a prázdné položky adresáře neodpovídají žádnému klíči, takže neprojdou opožděné události ani podvržené klíče.
- Cache nejnovějšího slotu: nejnověji přidělený nebo uvolněný slot zůstává v tabulce spolu s adresou a klíčem; jeho registrace a odregistrace nečte adresář ani nesahá na bitmapu; při zavírání spojení se trefí právě ten řádek cache, který byl zahřátý při přijetí spojení.
- Bez externích závislostí: používá pouze standardní knihovnu a layoutové aserce z `hio_trait`, nezavádí zámky, atomické typy ani typy sdílené mezi jádry.
- Layout v době překladu: klíčové struktury mají pevně danou velikost v bajtech a zarovnání pomocí `assert_size!` a `assert_align!`.

## Rozvržení souborů

- `src/lib.rs`: exporty modulů; veřejné typy se importují z kořene crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` a `DrainGuard`.
- `src/slot.rs`: 64bajtový `InFlightSlot`, generační klíč a kontext osiřelého payloadu.
- `src/paged.rs`: 4KB stránky, dvouúrovňová bitmapa a recyklace na úrovni stránek.
- `src/ready.rs`: ready sloty do 48 bajtů, adresář segmentů a cache připravenosti.
- `examples/slab_basic.rs`: kompletní spustitelná ukázka.

## Použití a rozhraní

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

Kompletní ukázku najdete v [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Rozhraní

### Intruzivní spojový seznam

`LinkTarget` udává bajtový offset `NODE_OFFSET` vloženého `LinkNode`; jakmile je hodnota zařazena do seznamu, musí zůstat na pevné adrese, čehož ukázka dosahuje pomocí `Box` a pin.

`IntrusiveList<T>` nevlastní prvky, přepisuje pouze ukazatele v uzlech.

- `new` / `is_empty`: vytvoření prázdného seznamu a test prázdnosti.
- `push_back` / `push_front`: zařazení na konec nebo na začátek; volající zaručuje, že cíl je pevně umístěn a není zařazen v jiném seznamu.
- `peek_front` / `peek_back`: přečtení prvního nebo posledního cíle bez vyjmutí ze seznamu.
- `pop_front` / `pop_back`: vyjmutí ze seznamu a vrácení cíle.
- `remove`: vyjme zadaný cíl v konstantním čase; pokud není zařazen, vrací `false`.
- `detach_all`: v konstantním čase odebere celý seznam a původní seznam vyprázdní.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinel na konci seznamu označuje hranici aktuálního vyprázdnění a vysouvají se pouze prvky před sentinelem.

`DrainGuard::new` připevní na konec seznamu sentinel, `pop_next` postupně vrací prvky před sentinelem; při destrukci guardu se sentinel odstraní. Během vyprázdnění mohou zpětné callbacky pouze `push_back` nebo `remove`; nové prvky se zařadí za sentinel a neprodlužují aktuální kolo.

### In-flight sloty

`SlotState` nabývá hodnot `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` a `OrphanNotif`.

`InFlightSlot` má pevně 64 bajtů, stav a značka osiřelosti jsou stlačeny do stejného bajtu.

- `new`: vytvoří volný slot se zadanou generací.
- `arm`: slot přejde z volného stavu do `Submitted`, zaznamená typ operace a pomocnou značku.
- `register_waker` / `complete` / `complete_notif`: registrace wakeru a aplikace dokončení; dvoufázová operace nejprve vstoupí do `PendingNotif`, druhá fáze dokončení probudí.
- `take_result`: po dokončení převezme výsledkový kód a příznak dokončení.
- `abandon`: při zahození úlohy předá payload; payload o velikosti nejvýše 24 bajtů a zarovnání nejvýše 8 bajtů se ukládá inline, ostatní se boxují, destruují se až při příchodu dokončení; návrat `true` znamená, že slot lze okamžitě uvolnit.
- `abandon_keep_ctx`: když jádro stále drží kontextovou překryvnou strukturu, změní se pouze stav, payload se nezapisuje.
- `reset_free`: vyprázdní slot a posune generaci; při vyčerpání generace ohlásí, že slot nelze znovu použít.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: čte stav, značky a generaci.
- `ctx_raw_ptr` / `raw_ctx_ptr`: získají surovou adresu kontextu; `gen_raw` / `is_free_raw` čtou generaci a stav volnosti bez vytvoření reference.

`SlotCtx` je 32bajtový union, na offsetu 0 odpovídá adrese slotu.

- `empty` / `is_inline`: vytvoří prázdný kontext, určí, zda payload může být inline.
- `raw_ptr`: surový 32bajtový pohled předávaný platformě.
- `store_orphan` / `drop_orphan`: zapíše osiřelý payload a nainstaluje destruktor, nebo jej uvolní na vlastnickém jádru.

`SlotKey` se skládá z `idx` a `r#gen`; `encode` / `decode` převádějí mezi 64bitovým slovem a klíčem. `CompleteAction` je `None`, `Wake` a `ReleaseSlot`.

### Stránkový slab

`PagedSlab` spravuje 64 in-flight slotů v 4KB stránkách, `SLOT_PER_PAGE` udává počet slotů na stránku, `Page` je typ rozvržení stránky s asercí při překladu na 4096 bajtů a zarovnání 4096.

- `new` / `with_min_keep_page`: vytvoří tabulku a nastaví minimální počet ponechaných stránek.
- `alloc` / `free`: přidělí načtený slot a vrátí klíč, nebo uvolní podle klíče; sloty s vyčerpanou generací se vyřadí a už se nevracejí do bitmapy volných slotů.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: podle klíče získají surový ukazatel, sdílený nebo výhradní pohled; u prošlého klíče vrací `None`.
- `reclaim_idle`: přijímá monotónní hodiny v nanosekundách, podle cíle EWMA uvolňuje zcela prázdné stránky a vrací počet stránek.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: počet aktivních slotů, počet aktivních stránek, obsazené bajty a výchozí generace nových stránek.

### Tabulka připravenosti

`ReadyTable` ukládá stav deskriptorů v segmentech po 64 slotech, `READY_PER_SEG` udává počet slotů na segment.

- `new` / `with_min_keep_seg`: vytvoří tabulku a nastaví minimální počet ponechaných segmentů.
- `register` / `unregister`: zaregistruje deskriptor a vrátí `ReadyKey`, nebo jej podle klíče odregistruje a posune generaci; nejnověji uvolněný slot se přiděluje přednostně, jinak se bere nejnižší volný slot.
- `mark_ready`: zmerguje ready bity a nápovědu o počtu čitelných bajtů, vrátí wakery probuzené na straně čtení i zápisu.
- `take_rd_hint` / `peek_rd_hint`: odebere nebo přečte nápovědu o počtu čitelných bajtů; u prošlého klíče vrací `None`.
- `poll_read` / `poll_write`: pokud je připraveno, vrátí cachovanou masku, jinak zaregistruje aktuální waker a vrátí `Pending`; u prošlého klíče vrátí `Ready(None)`.
- `clear_ready`: odstraní zadaný ready bit; při vymazání bitu čitelnosti zároveň zahodí nápovědu o počtu bajtů.
- `reclaim_idle`: uvolní zcela prázdné segmenty a vrátí počet segmentů; segmenty obsahující vyřazené sloty zůstávají.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: surový ukazatel a statistiky aktivity.

`ReadyMask` je uzavřená množina 4 bitů (ukládaná jako `u8`), `EMPTY`, `READ`, `WRITE`, `EOF` a `ERR` jsou pevné bity; `from_raw` zahazuje neznámé bity, `raw`, `is_empty`, `has`, `has_any`, `union` a `without` poskytují bitové operace; dále implementuje `BitOr`, `BitOrAssign` a `BitAnd`.

`ReadyKey` se skládá z `idx` a `r#gen`; `encode` / `decode` převádějí mezi 64bitovým slovem a klíčem. Generace nepřekročí `GEN_MAX` (2³¹ − 1); slot, který dosáhne stropu, se po vyřazení už nepřiděluje. `ReadySlot` poskytuje `new`, `r#gen`, `rd_hint` a `ready_mask`.
