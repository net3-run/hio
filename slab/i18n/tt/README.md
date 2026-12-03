[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio эшләү вакытының түбән хәтерле нигез катламы бер төшле вакыйга циклы өчен өч структура тәкъдим итә: интрузив көтү чылбыры, битләп идарә ителүче эшләүдәге слотлар һәм дескрипторларның әзерлек халәтен кэшлаучы таблица.

Тәмамлау төрендәге системалы чакырулар кайтканчы буферларны һәм платформа структураларын тотып тора, әмма бурыч алданрак юкка чыгарылырга мөмкин; планлаштыручы шулай ук уятучыларны беренче кергән — беренче чыккан тәртибендә бушатырга һәм ядрә бер тапкыр гына хәбәр иткән кырый вакыйгаларын кулланучы ягында калдырырга тиеш. Өч структура да бары бер төшкә генә карый, җепләр арасында уртаклашылмый.

## Төп үзенчәлекләр

- Интрузив көтү чылбыры: `LinkNode` 16 байт алы; алгы һәм арткы күрсәткечләр һәм даими күчү белән билгеләнә; чылбыр элементларны тотмый, `DrainGuard` сентинел кулланып кабат керүгә куркынычсыз FIFO бушатуны гамәлгә ашыра, callback сентинелдан соң да чиратка керә ала.
- Эшләүдәге слот: `InFlightSlot` төгәл 64 байт; `SlotCtx` 0 күчүендә урнашкан; платформаның каплау структурасы слот адресын турыдан-туры ядрәгә бирә ала.
- Ятим йөк: юкка чыгару вакытында зурлыгы 24 байттан артмаган һәм туралануы 8 байттан артмаган йөк эчкә саклана, калган йөкләр бокска салына; икесе дә тәмамлау килгәндә генә азат ителә, деструктор хуҗа төштә кала.
- Битләү тактасы: һәр бит 4КБ, 64 слотны сыйдыра; ике баскычлы `u64` биткартасы буш битне һәм буш слотны табу өчен берәр тапкыр `trailing_zeros` куллана.
- Җайлашучан җыю: `PagedSlab::reclaim_idle` бөтен санлы EWMA белән актив слотлар санын бәяли, бары тик маскасы тулысынча тулган битләрне генә азат итә.
- ABA'дан саклау: җыелган битнең иң зур генерациясе монотон `gen_floor`'ны күтәрә; яңа битләр югарырак генерациядән башлана, соңга калган тәмамлау кабат кулланылган слотка эләкми.
- Әзерлек кэшы: `ReadySlot` 48 байттан артмый, `ReadyMask`, укырга мөмкин байтлар санын һәм уку-язу ике ягының уятучыларын саклый; сегментны җыю да шулай ук слотларның тулысынча буш булуын таләп итә.
- Бер чагыштыруда яшәүне билгеләү: слот генерацияне үзгәртмичә 64 битлы сүзнең түбән 32 битына куя, иң югары бит бушлык билгесе өчен калдырыла; `GEN_MAX`'тан зур ачкычлар алдан кире кагыла, бер чагыштыру яшәвен билгели; буш слотлар, отставкадагы слотлар һәм буш каталог язмалары бернинди ачкычка да туры килми, соңга калган вакыйгалар һәм ясалма ачкычлар керә алмый.
- Соңгы слотлар кэшы: соңгы тапшырылган яки азат ителгән слот адрес һәм ачкыч белән бергә таблицада кала; аны теркәү һәм теркәүдән чыгару каталогны укымый, биткартага тими; тоташуны япканда нәкъ менә тоташуны кабул иткәндә җылытылган кэш юлына эләгә.
- Тышкы бәйлелекләр юк: бары тик стандарт китапханә һәм `hio_trait`'ның урнашу раслауларын гына куллана, йозак, атом яки төшләр арасында уртак тип кертми.
- Төзү вакытындагы урнашу: төп структураларның байт зурлыгы һәм туралануы `assert_size!` һәм `assert_align!` белән ныгытыла.

## Файллар урнашуы

- `src/lib.rs`: модульләрне экспортлау; ачык типлар барысы да crate тамырыннан кертелә.
- `src/list.rs`: `LinkNode`, `IntrusiveList` һәм `DrainGuard`.
- `src/slot.rs`: 64 байтлы `InFlightSlot`, генерация ачкычы һәм ятим йөк контексты.
- `src/paged.rs`: 4КБ битләр, ике баскычлы биткарта һәм бит дәрәҗәсендә җыю.
- `src/ready.rs`: 48 байт эчендәге әзерлек слотлары, сегмент каталогы һәм әзерлек кэшы.
- `examples/slab_basic.rs`: тулы эшли торган демонстрация.

## Куллану һәм интерфейс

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

Тулы демонстрацияне [examples/slab_basic.rs](../../examples/slab_basic.rs) файлыннан карагыз.

## Интерфейс

### Интрузив чылбыр

`LinkTarget` эченә кертелгән `LinkNode`'ның `NODE_OFFSET` байт күчүен күрсәтә; кыйммәт чылбырга кергәч, даими адресны сакларга тиеш; демонстрациядә бу `Box` һәм pin ярдәмендә эшләнә.

`IntrusiveList<T>` элементларны милкендә тотмый, бары тик төен күрсәткечләрен үзгәртә.

- `new` / `is_empty`: буш чылбыр төзү һәм бушлыкны тикшерү.
- `push_back` / `push_front`: чылбырның ахырына яки башына кертү; чакыручы максатның даими һәм башка чылбырларга кертелмәгән булуын гарантияли.
- `peek_front` / `peek_back`: баш һәм ахыр максатларын чылбырдан алмыйча укый.
- `pop_front` / `pop_back`: чылбырдан алып, максатны кайтара.
- `remove`: даими вакытта күрсәтелгән максатны алып ташлый; ул чылбырга кермәгән булса, `false` кайтара.
- `detach_all`: даими вакытта бөтен чылбырны аерып ала, баштагы чылбыр бушарлана.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: сентинел чылбыр ахырында бу бушату раундының чиген билгели; бары тик сентинелдан алда урнашкан элементларны гына чыгара.

`DrainGuard::new` чылбыр ахырына сентинел элә; `pop_next` сентинел алдындагы элементларны чиратлап кайтара; сакчы деструкторланганда сентинел алына. Бушату вакытында callback бары тик `push_back` яки `remove` гына башкара ала; яңа элементлар сентинелдан соң урнаша, бу раундны озайтмый.

### Эшләүдәге слот

`SlotState` болар: `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` һәм `OrphanNotif`.

`InFlightSlot` 64 байтка ныгытылган; халәт һәм ятимлек билгесе бер байтка төелгән.

- `new`: күрсәтелгән генерацияле буш слот төзи.
- `arm`: слот буш халәттән `Submitted`'ка күчә, операция төрен һәм ярдәмче билгеләрне терки.
- `register_waker` / `complete` / `complete_notif`: уятучыны теркәү, тәмамлауны куллану; ике өлешле операция башта `PendingNotif`'ка күчә, икенче өлеш тәмамлангач кына уята.
- `take_result`: тәмамланганнан соң нәтиҗә кодын һәм тәмамлау билгесен ала.
- `abandon`: бурыч ташланганда йөкне тапшыра; зурлыгы 24 байттан артмаган һәм туралануы 8 байттан артмаган йөк эчкә саклана, калган йөкләр бокска салына, тәмамлау килгәч кенә деструкторлана; `true` кайтару слотны шунда ук азат итеп булуын белдерә.
- `abandon_keep_ctx`: ядрә контекстның каплау структурасын әле тотканда бары тик халәтне үзгәртә, йөкне язмый.
- `reset_free`: слотны чистарта һәм генерацияне арттыра; генерация беткәндә кабат кулланып булмый дип хәбәр итә.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: халәтне, билгеләрне һәм генерацияне укый.
- `ctx_raw_ptr` / `raw_ctx_ptr`: контекстның чимал адресын ала; `gen_raw` / `is_free_raw` сылтама ясамыйча генерацияне һәм буш халәтен укый.

`SlotCtx` — 32 байтлы берлек; аның 0 күчүе слот адресы белән туры килә.

- `empty` / `is_inline`: буш контекст төзи, йөкнең эчкә сакланырга мөмкинлеген билгели.
- `raw_ptr`: платформага тапшырыла торган чимал 32 байтлы күренеш.
- `store_orphan` / `drop_orphan`: ятим йөкне язып, деструктор урнаштыра, яисә хуҗа төштә азат итә.

`SlotKey` `idx` һәм `r#gen`'нан тора; `encode` / `decode` 64 битлы сүз һәм ачкыч арасында әйләндерә. `CompleteAction` болар: `None`, `Wake` һәм `ReleaseSlot`.

### Битләү тактасы

`PagedSlab` 64 эшләүдәге слотны 4КБ битләр белән идарә итә; `SLOT_PER_PAGE` — бер биткә слот саны; `Page` — бит урнашу тибы; төзү вакытында ул 4096 байт һәм 4096'га тураланган дип раслана.

- `new` / `with_min_keep_page`: таблица төзи һәм кимендә сакланырга тиешле бит санын билгели.
- `alloc` / `free`: урнаштырылган слотны бүлеп ала һәм ачкыч кайтара, яки ачкыч буенча азат итә; генерациясе беткән слот отставкага китә һәм буш биткартага кире әйләнми.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: ачкыч буенча чимал күрсәткеч, уртак күренеш яки эксклюзив күренеш ала; искергән ачкыч `None` кайтара.
- `reclaim_idle`: монотон наносекунд сәгатьне кабул итә, EWMA максаты буенча тулысынча буш битләрне азат итә һәм бит санын кайтара.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: актив слотлар саны, актив битләр саны, биләнгән байтлар һәм яңа битләрнең генерация башы.

### Әзерлек таблицасы

`ReadyTable` дескрипторлар халәтен 64 слотлы сегментларда саклый; `READY_PER_SEG` — бер сегменттагы слот саны.

- `new` / `with_min_keep_seg`: таблица төзи һәм кимендә сакланырга тиешле сегмент санын билгели.
- `register` / `unregister`: дескрипторны терки һәм `ReadyKey` кайтара, яки ачкыч буенча теркәүдән чыгара һәм генерацияне арттыра; иң соң азат ителгән слотлар беренче чиратта тапшырыла, калганнары иң түбән буш слотны ала.
- `mark_ready`: әзерлек битләрен һәм укырга мөмкин байтлар күрсәткечен берләштерә, уку һәм язу якларыннан уятылган уятучыларны кайтара.
- `take_rd_hint` / `peek_rd_hint`: укырга мөмкин байтлар күрсәткечен ала яки укый; искергән ачкыч `None` кайтара.
- `poll_read` / `poll_write`: әзер булса, кэш маскасын кайтара; юкса, агымдагы уятучыны терки һәм `Pending` кайтара; искергән ачкыч `Ready(None)` кайтара.
- `clear_ready`: күрсәтелгән әзерлек битын алып ташлый; уку битын чистартканда байтлар күрсәткече дә ташлана.
- `reclaim_idle`: тулысынча буш сегментларны азат итә һәм сегментлар санын кайтара; отставкадагы слотлары булган сегментлар сакланып кала.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: чимал күрсәткеч һәм актив статистика.

`ReadyMask` — ябык 4 битлы күплек (`u8`'да саклана), `EMPTY`, `READ`, `WRITE`, `EOF` һәм `ERR` — ныгытылган битләр; `from_raw` билгесез битләрне ташлый; `raw`, `is_empty`, `has`, `has_any`, `union` һәм `without` бит операцияләрен тәкъдим итә; өстәвенә `BitOr`, `BitOrAssign` һәм `BitAnd` гамәлгә ашырылган.

`ReadyKey` `idx` һәм `r#gen`'нан тора; `encode` / `decode` 64 битлы сүз һәм ачкыч арасында әйләндерә. Генерация `GEN_MAX`'тан (2³¹ − 1) артмый; чиккә җиткән слот отставкага киткәч, бүтән тапшырылмый. `ReadySlot` `new`, `r#gen`, `rd_hint` һәм `ready_mask`'ны тәкъдим итә.
