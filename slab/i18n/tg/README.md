[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Қабати асосии дорои ҳофизаи кам барои вақти иҷрои hio се сохторро барои ҳалқаи ҳодисаҳои якҳастаӣ таъмин менамояд: занҷири интизории интрузивӣ, слотҳои дар ҷараёни иҷро бо идоракунии саҳифабандӣ ва ҷадвале, ки ҳолати омодагии дескрипторҳоро кэш мекунад.

Даъватҳои системавии асосёфта ба анҷомёбӣ буферҳо ва сохторҳои платформаро то бозгашт нигоҳ медоранд, вале вазифа метавонад пештар бекор карда шавад; банақшагир инчунин бояд бедоркунандаҳоро ба тартиби FIFO холӣ кунад ва ҳодисаҳои канореро, ки ядра танҳо як бор хабар медиҳад, дар тарафи корбар нигоҳ дорад. Ҳар се сохтор танҳо ба як ҳаста тааллуқ доранд ва байни риштаҳо мубодила намешаванд.

## Хусусиятҳои асосӣ

- Занҷири интизории интрузивӣ: `LinkNode` 16 байтро ишғол мекунад ва ҷойгиршавии он бо нишондиҳандаҳои пешину пасину ва ҷобаҷоии собит муайян мешавад; занҷир соҳиби унсурҳо нест, `DrainGuard` бо истифодаи ниғоҳбон холӣ кардани FIFO-и бехатар барои воридшавии такрориро амалӣ месозад ва коллбекҳо метавонанд унсурҳои навро баъд аз ниғоҳбон ба навбат илова кунанд.
- Слотҳои дар ҷараёни иҷро: `InFlightSlot` аниқан 64 байт дорад, `SlotCtx` дар ҷобаҷоии 0 ҷойгир аст ва сохтори рӯйпӯшии платформа метавонад суроғаи слотро мустақиман ба ядра диҳад.
- Борҳои ятим: ҳангоми бекоркунӣ борҳое, ки андозаашон аз 24 байт ва ҳамравияшон аз 8 байт зиёд нест, ба таври дохилӣ нигоҳ дошта мешаванд ва борҳои дигар дар қуттӣ ҷой дода мешаванд; ҳар ду танҳо ҳангоми расидани анҷом озод карда мешаванд ва нобудсозӣ ҳанӯз дар ҳастаи соҳиб боқӣ мемонад.
- Слэби саҳифабандишуда: ҳар саҳифа 4KB буда, 64 слот дорад ва битхаритаи дусатҳии `u64` дар ҳар сатҳ бо як иҷрои `trailing_zeros` саҳифаи холӣ ва слоти холиро меёбад.
- Барқарорсозии мутобиқшаванда: `PagedSlab::reclaim_idle` бо истифода аз EWMA-и ададҳои бутун шумораи слотҳои фаъолро тахмин мезанад ва танҳо саҳифаҳоро озод мекунад, ки ҳамаи битҳои ниқобашон пуранд.
- Пешгирии ABA: ҳадди аксари шумораи насл дар саҳифаи барқароршуда `gen_floor`-и монотониро баланд мебарад, саҳифаҳои нав аз шумораи насли баландтар оғоз меёбанд ва анҷоми деррасида ба слоти такроран истифодашаванда намеафтад.
- Кэши омодагӣ: `ReadySlot` аз 48 байт зиёд нест ва `ReadyMask`, шумораи байтҳои хонданӣ ва бедоркунандаҳои тарафи хондан ва навиштанро нигоҳ медорад; барқарорсозии сегмент низ холӣ будани ҳамаи слотҳоро талаб мекунад.
- Муайян кардани фаъол будан бо як муқоиса: слот шумораи наслро бидуни тағйир ба 32 бити пасти калимаи 64-бита мегузорад ва бити болоӣ барои нишонаи холӣ нигоҳ дошта мешавад; калидҳои аз `GEN_MAX` калонтар пешакӣ рад карда мешаванд ва фаъол будан бо як муқоиса муайян мешавад. Слоти холӣ, слоти аз кор баровардашуда ва сабти холии феҳрист ба ҳеҷ калид мувофиқат намекунанд, бинобар ин ҳодисаҳои деррасида ва калидҳои қалбакӣ ворид намешаванд.
- Кэши слотҳои охирин: слоте, ки охирин бор супорида ё озод шудааст, ҳамроҳ бо суроға ва калид дар ҷадвал боқӣ мемонад; сабт ва аз сабт баровардани он феҳристро намехонад ва ба битхарита даст намезанад; ҳангоми пӯшидани пайваст маҳз ҳамон сатри кэш мувофиқ меояд, ки ҳангоми қабули пайваст пешакӣ гарм карда шуда буд.
- Бе вобастагиҳои беруна: танҳо китобхонаи стандартӣ ва санҷишҳои тарҳбандии `hio_trait` истифода мешаванд; қуфлҳо, атомарҳо ва намудҳои мубодилашаванда байни ҳастаҳо ворид карда намешаванд.
- Тарҳбандӣ дар вақти компилятсия: андозаи байтӣ ва ҳамравии сохторҳои муҳим бо `assert_size!` ва `assert_align!` собит карда мешаванд.

## Ҷойгиршавии файлҳо

- `src/lib.rs`: содироти модулҳо, ҳамаи намудҳои оммавӣ аз решаи crate ворид карда мешаванд.
- `src/list.rs`: `LinkNode`, `IntrusiveList` ва `DrainGuard`.
- `src/slot.rs`: `InFlightSlot`-и 64-байта, калиди шумораи насл ва контексти борҳои ятим.
- `src/paged.rs`: саҳифаҳои 4KB, битхаритаи дусатҳӣ ва барқарорсозӣ дар сатҳи саҳифа.
- `src/ready.rs`: слотҳои омодагӣ дар ҳудуди 48 байт, феҳристи сегментҳо ва кэши омодагӣ.
- `examples/slab_basic.rs`: намоиши пурраи қобили иҷро.

## Истифода ва интерфейсҳо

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

Намоиши пурраро дар [examples/slab_basic.rs](../../examples/slab_basic.rs) бинед.

## Интерфейс

### Занҷири интрузивӣ

`LinkTarget` ҷобаҷоии байтии `NODE_OFFSET`-и `LinkNode`-и дохилшударо нишон медиҳад; арзиш пас аз пайваст шудан ба занҷир бояд суроғаи собитро нигоҳ дорад ва намоиш инро бо `Box` ва pin таъмин мекунад.

`IntrusiveList<T>` соҳиби унсурҳо нест ва танҳо нишондиҳандаҳои гиреҳҳоро тағйир медиҳад.

- `new` / `is_empty`: эҷоди занҷири холӣ ва санҷидани холӣ будани он.
- `push_back` / `push_front`: пайвастан ба охир ё аввали занҷир, даъваткунанда собит будани ҳадаф ва пайваст набудани он ба занҷири дигарро кафолат медиҳад.
- `peek_front` / `peek_back`: хондани ҳадафҳои аввал ва охир бе аз занҷир ҷудо кардани онҳо.
- `pop_front` / `pop_back`: аз занҷир ҷудо кардан ва баргардонидани ҳадаф.
- `remove`: ҷудо кардани ҳадафи муайян дар вақти доимӣ; агар он ба занҷир пайваст набошад, `false` бармегардонад.
- `detach_all`: гирифтани тамоми занҷир дар вақти доимӣ, занҷири аслӣ холӣ мешавад.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: ниғоҳбон дар охири занҷир марзи ин давраи холӣкуниро нишон медиҳад ва танҳо унсурҳои пеш аз ниғоҳбон бароварда мешаванд.

`DrainGuard::new` ниғоҳбонро ба охири занҷир мепайвандад ва `pop_next` унсурҳои пеш аз ниғоҳбонро пайдарпай бармегардонад; ҳангоми нобудсозии муҳофиз ниғоҳбон ҷудо карда мешавад. Ҳангоми холӣкунӣ коллбекҳо танҳо метавонанд `push_back` ё `remove`-ро даъват кунанд, унсурҳои нав баъд аз ниғоҳбон ҷой мегиранд ва ин давраро дароз намекунанд.

### Слотҳои дар ҷараёни иҷро

`SlotState` ҳолатҳои `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` ва `OrphanNotif` дорад.

`InFlightSlot` андозаи собити 64 байт дорад ва ҳолат ва нишонаи ятим дар ҳамон як байт фишурда шудаанд.

- `new`: эҷоди слоти холӣ бо шумораи насли муайяншуда.
- `arm`: слот аз ҳолати холӣ ба `Submitted` мегузарад ва намуди амалётию нишонаи ёрирасонро сабт мекунад.
- `register_waker` / `complete` / `complete_notif`: сабти бедоркунанда ва татбиқи анҷом; амалиёти думарҳила аввал ба `PendingNotif` мегузарад ва пас аз анҷоми марҳилаи дуюм бедоркунӣ сурат мегирад.
- `take_result`: гирифтани рамзи натиҷа ва нишонҳои анҷом пас аз анҷомёбӣ.
- `abandon`: ҳангоми аз байн бурдани вазифа борро месупорад; борҳое, ки андозаашон аз 24 байт ва ҳамравияшон аз 8 байт зиёд нест, ба таври дохилӣ нигоҳ дошта мешаванд ва боқимонда дар қуттӣ ҷой дода мешавад, нобудсозӣ танҳо пас аз расидани анҷом сурат мегирад ва баргардонидани `true` нишон медиҳад, ки слотро фавран озод кардан мумкин аст.
- `abandon_keep_ctx`: вақте ки ядра ҳанӯз сохтори рӯйпӯшии контекстро нигоҳ медорад, танҳо ҳолат тағйир меёбад ва бор навишта намешавад.
- `reset_free`: холӣ кардани слот ва пешбурдани шумораи насл; ҳангоми тамом шудани шумораи насл ноқобили такроран истифода буданро хабар медиҳад.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: хондани ҳолат, нишонҳо ва шумораи насл.
- `ctx_raw_ptr` / `raw_ctx_ptr`: гирифтани суроғаи хоми контекст; `gen_raw` / `is_free_raw` шумораи насл ва ҳолати холиро бидуни сохтани истинод мехонанд.

`SlotCtx` иттиҳодияи 32-байта аст ва ҷобаҷоии 0-и он бо суроғаи слот мутобиқат мекунад.

- `empty` / `is_inline`: эҷоди контексти холӣ ва муайян кардани имкони дохилӣ нигоҳ доштани бор.
- `raw_ptr`: намоиши хоми 32-байта барои супоридан ба платформа.
- `store_orphan` / `drop_orphan`: навиштани бори ятим ва насб кардани нобудсоз ё озод кардани он дар ҳастаи соҳиб.

`SlotKey` аз `idx` ва `r#gen` иборат аст ва `encode` / `decode` байни калимаи 64-бита ва калид табдилдиҳиро анҷом медиҳанд. `CompleteAction` арзишҳои `None`, `Wake` ва `ReleaseSlot` дорад.

### Слэби саҳифабандишуда

`PagedSlab` 64 слоти дар ҷараёни иҷроро дар саҳифаҳои 4KB идора мекунад, `SLOT_PER_PAGE` шумораи слотҳо дар як саҳифа аст ва `Page` намуди тарҳбандии саҳифа мебошад, ки дар вақти компилятсия андозааш 4096 байт ва ҳамравияш 4096 тасдиқ карда мешавад.

- `new` / `with_min_keep_page`: эҷоди ҷадвал ва муайян кардани ҳадди ақали саҳифаҳои нигоҳдошташаванда.
- `alloc` / `free`: ҷудо кардани слоти оғозёфтшуда ва баргардонидани калид ё озод кардан аз рӯи калид; слотҳои бо шумораи насли тамомшуда аз кор бароварда мешаванд ва дигар ба битхаритаи слотҳои холӣ барнамегарданд.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: гирифтани нишондиҳандаи хом, намоиши муштарак ё намоиши истисноӣ аз рӯи калид; калиди мӯҳлатгузашта `None` бармегардонад.
- `reclaim_idle`: вақти монотонӣро дар наносонияҳо мегирад, мутобиқи ҳадафи EWMA саҳифаҳои пурра холиро озод мекунад ва шумораи саҳифаҳоро бармегардонад.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: шумораи слотҳои фаъол, шумораи саҳифаҳои фаъол, байтҳои ишғолшуда ва нуқтаи оғози шумораи насл барои саҳифаҳои нав.

### Ҷадвали омодагӣ

`ReadyTable` ҳолати дескрипторҳоро дар сегментҳои 64-слота нигоҳ медорад ва `READY_PER_SEG` шумораи слотҳо дар як сегмент аст.

- `new` / `with_min_keep_seg`: эҷоди ҷадвал ва муайян кардани ҳадди ақали сегментҳои нигоҳдошташаванда.
- `register` / `unregister`: сабти дескриптор ва баргардонидани `ReadyKey` ё аз сабт баровардан аз рӯи калид ва пешбурдани шумораи насл; слоти охирин озодшуда аввал супорида мешавад ва дар дигар ҳолатҳо слоти холии бо индекси хурдтарин гирифта мешавад.
- `mark_ready`: битҳои омодагӣ ва ишораи шумораи байтҳои хонданиро муттаҳид мекунад ва бедоркунандаҳои бедоршударо дар тарафи хондан ва навиштан бармегардонад.
- `take_rd_hint` / `peek_rd_hint`: гирифтан ё хондани ишораи шумораи байтҳои хонданӣ, калиди мӯҳлатгузашта `None` бармегардонад.
- `poll_read` / `poll_write`: агар омода бошад, ниқоби кэшшударо бармегардонад, вагарна бедоркунандаи ҷориро сабт карда, `Pending` бармегардонад; калиди мӯҳлатгузашта `Ready(None)` бармегардонад.
- `clear_ready`: битҳои муайяншудаи омодагиро хориҷ мекунад; ҳангоми тоза кардани бити хонданӣ ишораи байтҳо низ партофта мешавад.
- `reclaim_idle`: сегментҳои пурра холиро озод карда, шумораи сегментҳоро бармегардонад ва сегментҳои дорои слотҳои аз кор баровардашуда нигоҳ дошта мешаванд.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: нишондиҳандаи хом ва омори фаъолият.

`ReadyMask` маҷмӯи бастаи 4-бита аст, ки дар `u8` нигоҳ дошта мешавад, ва `EMPTY`, `READ`, `WRITE`, `EOF` ва `ERR` битҳои собит мебошанд; `from_raw` битҳои номаълумро партофта, `raw`, `is_empty`, `has`, `has_any`, `union` ва `without` амалиёти битиро таъмин мекунанд, инчунин `BitOr`, `BitOrAssign` ва `BitAnd` амалӣ карда шудаанд.

`ReadyKey` аз `idx` ва `r#gen` иборат аст ва `encode` / `decode` байни калимаи 64-бита ва калид табдилдиҳиро анҷом медиҳанд. Шумораи насл аз `GEN_MAX` (2³¹ − 1) зиёд нест ва слотҳое, ки ба ҳадди аксар мерасанд, пас аз аз кор баровардан дигар супорида намешаванд. `ReadySlot` `new`, `r#gen`, `rd_hint` ва `ready_mask`-ро таъмин мекунад.
