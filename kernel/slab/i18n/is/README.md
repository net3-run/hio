[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Lágminnis undirstöðulag fyrir hio-keyrsluumhverfið, sem veitir atburðarlykkju á einum kjarna þrjár gerðir gagna: árígandi biðlista, síðustýrðar raufar fyrir aðgerðir í gangi og töflu sem geymir skyndiminni fyrir tilbúnaðarstöðu lýsanda.

Kerfiskall sem byggja á fullnaði halda biðminnum og vettvangsgerðum þar til þau skila, en verkefni geta áður verið felld niður; áætlunarkerfið verður einnig að tæma vekjara í fyrst-inn-fyrst-út röð og halda brúnaratburðum, sem kjarninn tilkynnir aðeins einu sinni, á notandahlið. Allar þrjár gerðirnar tilheyra aðeins einum kjarna og eru ekki deildar á milli þráða.

## Helstu eiginleikar

- Árígandi biðlisti: `LinkNode` er 16 bæti og staðsett með fram- og bakvísumpöttum og föstum hliðrun; listinn á ekki stökin, `DrainGuard` notar varðstak til að tryggja endurkvæmniörugga FIFO-tæmingu og svarföll geta haldið áfram að biðraða stökum á eftir varðstakinum.
- Raufar fyrir aðgerðir í gangi: `InFlightSlot` er nákvæmlega 64 bæti, `SlotCtx` er við hliðrun 0 og yfirbyggingargerð vettvangsins getur afhent kjarnanum vistfang raufarinnar beint.
- Yfirgefin nyttihald: við niðurlag eru nyttihald sem eru að mestu 24 bæti og hafa að mestu 8 bæta jöfnun geymd beint í raufinni, en önnur nyttihald eru kassuð; báðar gerðirnar eru fyrst frelsaðar þegar fullnaður kemur og eyðifallið keyrist áfram á eigandakjarnanum.
- Síðuborð: hver síða er 4KB og rúmar 64 raufar; tveggja stiga `u64`-bitakort nota hvort um sig eitt `trailing_zeros`-kall til að finna auða síðu og auða rauf.
- Aðlaganleg endurheimt: `PagedSlab::reclaim_idle` notar heiltölu-EWMA til að áætla fjölda virkra raufa og gefur aðeins upp síður þar sem bitmaskið er alveg fullt.
- Vörn gegn ABA: hæsta kynslóðargildi endurheimttrar síðu hækkar einhliða `gen_floor`, nýjar síður byrja á hærra gildi og of seinn fullnaður hittir ekki á endurnotaða rauf.
- Skyndiminni tilbúnaðar: `ReadySlot` er að hámarki 48 bæti og geymir `ReadyMask`, fjölda læsilegra bæta og vekjara lestrar- og skrifhliða; endurheimt búta krefst einnig að allar raufirnar séu auðar.
- Ákvörðun um hvort rauf sé í gildi með einum samanburði: raufin setur kynslóðargildið óbreytt í neðri 32 bita 64-bita orðs og hæsti bitinn er frátekinn sem auðmerki; lyklum yfir `GEN_MAX` er fyrst hafnað og einn samanburður nægir til að ákvarða hvort rauf sé í gildi. Auðar raufir, úr rekstri teknar raufir og auðar færslur í skrá passa ekki við neinn lykil, svo hvorki of seinkaðir atburðir né falsaðir lyklar komast inn.
- Skyndiminni nýlegra raufa: síðast afhenta eða frelsuða raufin er geymd í töflunni ásamt vistfangi og lykli; skráning og afskráning hennar lesa ekki skráarskrána né snerta bitakortin. Þegar tengingu er lokað er smellurinn á einmitt þeirri skyndiminnislínu sem hituð var upp við móttöku tengingarinnar.
- Engar ytri háðar einingar: aðeins staðalsafnið og útfærsluprófanir `hio_trait` eru notaðar; engar læsingar, atómísk gildi né gerðir sem deilt er á milli kjarna eru teknar inn.
- Minnisskipulag við þýðingu: `assert_size!` og `assert_align!` festa bætastærð og jöfnun mikilvægra gerða.

## Skjalaskipulag

- `src/lib.rs`: einingaútflutningar; allar opinberar gerðir eru fluttar inn frá rót cratesins.
- `src/list.rs`: `LinkNode`, `IntrusiveList` og `DrainGuard`.
- `src/slot.rs`: 64 bæta `InFlightSlot`, kynslóðarlykill og samhengi yfirgefinna nyttihalda.
- `src/paged.rs`: 4KB síður, tveggja stiga bitakort og endurheimt á síðustigi.
- `src/ready.rs`: tilbúnaðarrauf innan 48 bæta, bútaskrá og skyndiminni tilbúnaðar.
- `examples/slab_basic.rs`: fullkomin keyranleg kynning.

## Notkun og viðmót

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

Sjá fullkomna kynningu í [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Viðmót

### Árígandi listi

`LinkTarget` tilgreinir bætahliðrun `NODE_OFFSET` fyrir innbyggða `LinkNode`; þegar gildi hefur verið sett í listann verður það að halda föstu vistfangi, sem kynningin tryggir með `Box` og pin-festingu.

`IntrusiveList<T>` á ekki stökin, heldur breytir aðeins vísum hnúta.

- `new` / `is_empty`: búa til auðan lista og athuga hvort hann sé auður.
- `push_back` / `push_front`: setja stak aftast eða fremst í listann; kallandi tryggir að áfangastakið sé fast og ekki tengt við annan lista.
- `peek_front` / `peek_back`: lesa fyrsta og síðasta áfangastak án þess að taka það úr listanum.
- `pop_front` / `pop_back`: taka stak úr listanum og skila áfangastakinu.
- `remove`: fjarlægja tilgreint áfangastak á föstum tíma; skilar `false` ef það er ekki í listanum.
- `detach_all`: taka allan listann á föstum tíma; upprunalegi listinn er tæmdur.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: varðstak aftast í listanum markar mörk núverandi tæmingarumferðar og aðeins stök fyrir framan varðstakið eru tekin út.

`DrainGuard::new` festir varðstak aftast á listann og `pop_next` skilar í röð stökum fyrir framan varðstakið; varðstakið er fjarlægt þegar vörðinum er eytt. Meðan á tæmingu stendur mega svarföll aðeins nota `push_back` eða `remove`; ný stök lenda á eftir varðstakinum og lengja ekki núverandi umferð.

### Raufar fyrir aðgerðir í gangi

`SlotState` er `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` og `OrphanNotif`.

`InFlightSlot` er alltaf 64 bæti og stöðu- og yfirgefinsmerki eru pressuð saman í sama bæti.

- `new`: búa til auða rauf með tilgreindri kynslóð.
- `arm`: raufin fer úr `Free` yfir í `Submitted` og tegund aðgerðar og aukamerki eru skráð.
- `register_waker` / `complete` / `complete_notif`: skrá vekjara og beita fullnaði; tvíþætt aðgerð fer fyrst í `PendingNotif` og við fullnað seinni áfanga er vakið.
- `take_result`: sækja niðurstöðukóða og fullnaðarmerki eftir fullnað.
- `abandon`: færa nyttihald yfir þegar verkefninu er eytt; nyttihald sem eru að mestu 24 bæti og hafa að mestu 8 bæta jöfnun eru geymd beint í raufinni, en restin er kassuð. Eyðifallið keyrist ekki fyrr en fullnaður kemur og `true` er skilað til að gefa til kynna að rauf megi strax gefa upp.
- `abandon_keep_ctx`: breytir aðeins stöðu og skrifar ekki nyttihald þegar kjarninn heldur enn um yfirbyggingargerð samhengisins.
- `reset_free`: tæma rauf og færa kynslóð fram; þegar kynslóðirnar eru búnar er tilkynnt að raufin sé óendurvinnanleg.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: lesa stöðu, merki og kynslóð.
- `ctx_raw_ptr` / `raw_ctx_ptr`: sækja hrátt vistfang samhengis; `gen_raw` / `is_free_raw` lesa kynslóð og auðstöðu án þess að mynda tilvísun.

`SlotCtx` er 32 bæta sammengi með hliðrun 0 sem fellur saman við vistfang raufarinnar.

- `empty` / `is_inline`: búa til autt samhengi og ákvarða hvort nyttihald megi geyma beint í raufinni.
- `raw_ptr`: hrá 32 bæta sýn sem afhent er vettvanginum.
- `store_orphan` / `drop_orphan`: skrifa yfirgefin nyttihald og setja eyðifall upp, eða eyða þeim á eigandakjarnanum.

`SlotKey` samanstendur af `idx` og `r#gen` og `encode` / `decode` umbreyta á milli 64-bita orðs og lykils. `CompleteAction` er `None`, `Wake` og `ReleaseSlot`.

### Síðuborð

`PagedSlab` stýrir 64 raufum fyrir aðgerðir í gangi með 4KB síðum, `SLOT_PER_PAGE` er fjöldi raufa á hverri síðu og `Page` er gerð síðuskipulags. Fullyrðingar við þýðingu staðfesta 4096 bæta stærð og 4096 bæta jöfnun.

- `new` / `with_min_keep_page`: búa til töflu og stilla lágmarksfjölda síðna sem halda á.
- `alloc` / `free`: úthluta tilbúinni rauf og skila lykli, eða gefa rauf upp eftir lykli; rauf sem kynslóðirnar eru búnar í fer á eftirlaun og fer ekki aftur í bitakort auðra raufa.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: sækja hráan vísir, sameiginlega sýn eða einkaréttarsýn eftir lykli; úreltur lykill skilar `None`.
- `reclaim_idle`: tekur á móti einhliða nanósekúnduklukku, gefur upp alveg auðar síður samkvæmt EWMA-markmiði og skilar fjölda síðna.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: fjöldi virkra raufa, fjöldi virkra síðna, bæti í notkun og upphafsgildi kynslóðar fyrir nýjar síður.

### Tilbúnaðartafla

`ReadyTable` geymir stöðu lýsanda í bútum með 64 raufum og `READY_PER_SEG` er fjöldi raufa í hverjum bút.

- `new` / `with_min_keep_seg`: búa til töflu og stilla lágmarksfjölda búta sem halda á.
- `register` / `unregister`: skrá lýsanda og skila `ReadyKey`, eða afskrá eftir lykli og færa kynslóð fram; nýlega frelsuð rauf er afhent fyrst, annars er lægsta auða raufin tekin.
- `mark_ready`: sameina tilbúnaðarbita og vísbendingu um læsileg bæti og skila þeim vekjurum sem vakið var á lestrar- og skrifhliðum.
- `take_rd_hint` / `peek_rd_hint`: taka eða lesa vísbendingu um læsileg bæti; úreltur lykill skilar `None`.
- `poll_read` / `poll_write`: ef tilbúið er er skyndiminni bitmaskanum skilað, annars er núverandi vekjari skráður og `Pending` skilað; úreltur lykill skilar `Ready(None)`.
- `clear_ready`: fjarlægja tilgreinda tilbúnaðarbita; þegar læsilegabitinn er hreinsaður er bætavísbendingunni einnig fargað.
- `reclaim_idle`: gefa upp alveg auða búta og skila bútafjölda; bútar með úr rekstri teknum raufum eru haldnir.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: hráir vísar og tölfræði um virkt innihald.

`ReadyMask` er lokað 4 bita mengi (geymt sem `u8`), þar sem `EMPTY`, `READ`, `WRITE`, `EOF` og `ERR` eru fastir bitar; `from_raw` fleygir óþekktum bitum, `raw`, `is_empty`, `has`, `has_any`, `union` og `without` bjóða bitaaðgerðir og einnig eru `BitOr`, `BitOrAssign` og `BitAnd` útfærð.

`ReadyKey` samanstendur af `idx` og `r#gen` og `encode` / `decode` umbreyta á milli 64-bita orðs og lykils. Kynslóðargildið er ekki hærra en `GEN_MAX` (2³¹ − 1) og rauf sem nær hámarki fer á eftirlaun og er ekki afhent aftur. `ReadySlot` býður upp á `new`, `r#gen`, `rd_hint` og `ready_mask`.
