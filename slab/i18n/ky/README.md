[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio иштео мезгилиндеги тайыз эс тутум терендеги тузум, бир ядролук окуя циклине уч тузумду сунуштайт: интрузивдик күтуу чынжыр, барактар менен башкаруучу жолдогу слот, жана сүрөттөмө даярдык абалын кэштеген таблица.

Толуктоочу системдик чакырык кайтарууга чейин буфер жана платформа тузумун кармап турса да, иш алда канча токтотулушу мүмкүн; шейлөөчү ошондой эле бирин келип бирин чыгуу тартибинде ойлотуучуларды жумушлатып, ядро бир гана жолу отчет бергә чет-бурч окуяларын колдонуучу жетинде калтырат. Уч тузум бир ядрого гана таандык, потоктор аркылуу бөлүшүлбөйт.

## Негизги өзгөчөлүктөр

- Интрузивдик күтуу чынжыр: `LinkNode` 16 баланын ээлейт, алды-арткы шилтеме жана бекитилген четтөө менен жайгаштырылат; чынжыр элементтерди ээлбейт, `DrainGuard` сенен менен кайра кирүүгө коопсуз бирин келип бирин чыгуу жумушун ишке ашырат, кайтаруу сененден кийин дагы кезектен кире алат.
- Жолдогу слот: `InFlightSlot` так 64 баланын ээлейт, `SlotCtx` четтөө 0 сында жайгашат, платформа жабык тузум слот дарегин түз ядрого тапшыра алат.
- Жалгыз жүк: токтотууда өлчүмү 24 баланын чегинде жана туташтыруу 8 баланын чегинде болгон жүк сырттан сакталат, калган жүктер кутучада сакталаат; экөө тези толуктоо келгенде гана бошотулат, жок кылуу дагы эле дурус ядродо калаат.
- Барак тактасы: ар бир барак 4KB, 64 слотту батырат, эки даражалуу `u64` бит-тактасы ар бирине бир жолу `trailing_zeros` колдонуп бош барак менен бош слотту табат.
- Өзүн-өзү калыбына келтирүү: `PagedSlab::reclaim_idle` сандуу EWMA менен иштеп жаткан слот санын баалайт, жашыруу белгиси толук барактарды гана бошотот.
- ABA дан коргоо: калыбына келтирилген барактын эң чоң коду бир жактуу `gen_floor` деңгээлин жогорулатат, жаңы барак жогорураак код менен башталат, кечигип келген толуктоо кайталанма слотту табайт.
- Даярдык кэш: `ReadySlot` 48 баланын чегинде, `ReadyMask`, окуга боло турган баалардын санын жана окуу, жазуу тарабындагы ойлотуучуларды сактайт; бөлүктү калыбына келтирүү ошондой эле слоттордун толугу менен бош болушуну талап кылат.
- бир салыштыруу менен тирүү экендигин аныктоо: слот кодду 64-биттик сөздүн төмөнкү 32 битине өзүнчө жайгаштырат, жогорку бит бош белги үчүн калтырылат; `GEN_MAX` дан ашкан баскыч алдыдан кайтарылат, бир салыштыруу менен тирүүбү же жокпу аныкталат, бош слот, кайтып кеткен слот жана бош катар саптары эч кандай баскычка туура келбейт, кечигип келген окуя жана жалган баскыч кирип келбейт.
- Жакындаган слот кэш: жакында тапшырылган же бошотулган слот дареги жана баскычы менен тактада калаат, анын каттоо жана каттоодон чыгаруу катар же бит-тактаны окубайт; байланышты жабоодо туура келгени — байланышты кабыл алууда алдын ала даярдалган ошол кэш сап.
- Сырткы таянч жок: стандарттык библиотека жана `hio_trait` жайгаштырылышын текшерүүнү гана колдонот, куулап, атомдук же ядролор аркылуу бөлүшүлүүчү типтерди киргизбейт.
- Кодуу мезгилиндеги жайгаштырылыш: негизги тузумдар `assert_size!` жана `assert_align!` менен баланын өлчүмүн жана туташтырууну бекитет.

## Файл жайгаштырылышы

- `src/lib.rs`: модульдү чыгаруу, ачык типтер кrate негизинен киргизилирет.
- `src/list.rs`: `LinkNode`, `IntrusiveList` жана `DrainGuard`.
- `src/slot.rs`: 64 баланын `InFlightSlot`, коддук баскыч жана жалгыз жүк контексти.
- `src/paged.rs`: 4KB барак, эки даражалуу бит-такта жана барак деңгээлиндеги калыбына келтирүү.
- `src/ready.rs`: 48 баланын чегиндеги даяр слот, бөлүк катары жана даярдык кэш.
- `examples/slab_basic.rs`: толук иштей турган көрсөтмө.

## Колдонуу жана интерфейс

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

Толук көрсөтмө [examples/slab_basic.rs](../../examples/slab_basic.rs) да көрүнөт.

## Интерфейс

### Интрузивдик чынжыр

`LinkTarget` ичке `LinkNode` ду камтыган баланын четтөөсү `NODE_OFFSET` көрсөтөт; маани чынжырга киргенден кийин бекем даректе калыш керек, көрсөтмө `Box` менен pin аркылуу ишке ашырылат.

`IntrusiveList<T>` элементтерди ээлбейт, гана түйүн шилтемелерин өзгөртөт.

- `new` / `is_empty`: бош чынжыр түзүү жана бош экендигин текшерүү.
- `push_back` / `push_front`: аягында же алдында чынжырга киргизуу, чакыруучу максатты бекем жана башка чынжырга кирбегендигин кепилдик берет.
- `peek_front` / `peek_back`: чынжырдан албай гана алдындагы жана аяктагы максатты окуу.
- `pop_front` / `pop_back`: чынжырдан алуу жана максатты кайтаруу.
- `remove`: көрсөтүлгөн максатты дайымы убакытта чынжырдан алуу, чынжырга кирбегенде `false` кайтарат.
- `detach_all`: дайымы убакытта толук чынжырды алуу, бул чынжыр бошотулат.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: сенен чынжыр аягында бул айлампанын жумуш чегини белгилеп, сененден мурунку элементтерди гана алуу.

`DrainGuard::new` чынжыр аягына сенен коет, `pop_next` сененден мурунку элементтерди кезек-кезек менен кайтарат; кирпи жок кылынганда сенен алынып салынат. Жумуш мезгилинде кайтаруу үчүн `push_back` же `remove` гана колдонулат, жаңы элемент сененден кийин калат, бул айлампаны созбойт.

### Жолдогу слот

`SlotState` `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` жана `OrphanNotif` болуп турат.

`InFlightSlot` 64 баланын өлчүмү бекитилген, абал жана жалгыз белги бир баланын ичинде жыйынтыкталат.

- `new`: көрсөтүлгөн код менен бош слот түзүү.
- `arm`: слот бош абалдан `Submitted` абалына кирип, операция түрү жана жардамчы белги катталат.
- `register_waker` / `complete` / `complete_notif`: ойлотуучуну каттоо, толуктоону колдонуу; эки бөлүмдүү операция биринчиден `PendingNotif` абалына кирет, экинчи бөлүм толукталганда гана ойлотот.
- `take_result`: толуктоо келгенде натыйжа коду жана толуктоо белгисин алуу.
- `abandon`: иш таштандык кылынганда жүк тапшырылат; өлчүмү 24 баланын чегинде жана туташтыруу 8 баланын чегинде болгон жүк сырттан сакталат, калган жүктер кутучада сакталаат, толуктоо келгенде гана жок кылынат, `true` кайтаруу слот ошол замат бошотулсу керек дегенди билдирет.
- `abandon_keep_ctx`: ядро дагы эле контекст жабык тузумун кармап турса, гана абалды өзгөртүп, жүк жазбайт.
- `reset_free`: слотту бошотуп, кодду алдыга жылдыруу; код түгөнгөндө кайталап пайдаланууга болбостук билдирет.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: абал, белги жана кодду окуу.
- `ctx_raw_ptr` / `raw_ctx_ptr`: контексттин баштапкы дарегин алуу; `gen_raw` / `is_free_raw` шилтеме түзбөй гана код жана бош абалды окуу.

`SlotCtx` 32 баланын бирлешими, четтөө 0 слот дареги менен дал келет.

- `empty` / `is_inline`: бош контекст түзүү, жүк сырттан сакталбашы же сакталышы мүмкүнбү же жокпу аныктоо.
- `raw_ptr`: платформага тапшырыла турган баштапкы 32 баланын көрүнүшү.
- `store_orphan` / `drop_orphan`: жалгыз жүктү жазып жана жок кылуу орнотуу, же дурус ядродо бошотуу.

`SlotKey` `idx` жана `r#gen` ден турат, `encode` / `decode` 64-биттик сөз менен баскычты бири-бирине айландырууну ишке ашырат. `CompleteAction` `None`, `Wake` жана `ReleaseSlot` болуп турат.

### Барак тактасы

`PagedSlab` 64 жолдогу слотту 4KB барак менен башкарат, `SLOT_PER_PAGE` ар бир баракта калышы керек болгон слот саны, `Page` барак жайгаштырылышынын типтери, кодуу мезгилиндеги текшерүү 4096 баланын өлчүмү жана 4096 туташтырууну көрсөтөт.

- `new` / `with_min_keep_page`: такта түзүү жана кеминде сакталуучу барак санын бекитүү.
- `alloc` / `free`: курулган слотту бөлүп жана баскыч кайтаруу, же баскыч боюнча бошотуу; коду түгөнгөн слот кайтып кетет, бош бит-тактага кайра кирбейт.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: баскыч боюнча баштапкы шилтеме, бөлүшүлгөн көрүнүш же жалгыз көрүнүш алуу; эскирген баскыч `None` кайтарат.
- `reclaim_idle`: бир жактуу наносекунд саатын кабыл алуу, EWMA максатына ылайык толугу менен бош барактарды бошотуп жана барак санын кайтаруу.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: иштеп жаткан слот саны, иштеп жаткан барак саны, ээленген баалардын саны жана жаңы барак коду башталышы.

### Даярдык тактасы

`ReadyTable` 64 слотту камтыган бөлүк менен сүрөттөмө абалды сактайт, `READY_PER_SEG` ар бир бөлүктөгү слот саны.

- `new` / `with_min_keep_seg`: такта түзүү жана кеминде сакталуучу бөлүк санын бекитүү.
- `register` / `unregister`: сүрөттөмө каттап жана `ReadyKey` кайтаруу, же баскыч боюнча каттоодон чыгарып жана кодду алдыга жылдыруу; жакында бошотулган слот алдынкы болуп тапшырылат, калганы эң төмөн бош слотту алат.
- `mark_ready`: даярдык бит жана окуса боло турган баалардын белгисин бириктирип, окуу жана жазуу тарабында ойлоткон ойлотуучуларды кайтаруу.
- `take_rd_hint` / `peek_rd_hint`: окуса боло турган баалардын белгисин алуу же окуу, эскирген баскыч `None` кайтарат.
- `poll_read` / `poll_write`: даяр болсо кэш жашыруу белгисин кайтаруу, болбосо азыркы ойлотуучуну каттап жана `Pending` кайтаруу; эскирген баскыч `Ready(None)` кайтарат.
- `clear_ready`: көрсөтүлгөн даярдык битин алуу; окуш битини тазалаганда бир эле учурда баалардын белгиси жок кылынат.
- `reclaim_idle`: толугу менен бош бөлүктөрдү бошотуп жана бөлүк санын кайтаруу, кайтып кеткен слотту камтыган бөлүк сакталынат.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: баштапкы шилтеме жана иштеп жаткан статистика.

`ReadyMask` 4-биттик жабык топ (`u8` менен сактала тут), `EMPTY`, `READ`, `WRITE`, `EOF` жана `ERR` бекитилген бит; `from_raw` белгисиз биттерди жок кылат, `raw`, `is_empty`, `has`, `has_any`, `union` жана `without` бит операцияларын сунуштайт, ошондой эле `BitOr`, `BitOrAssign` жана `BitAnd` ишке ашырылат.

`ReadyKey` `idx` жана `r#gen` ден турат, `encode` / `decode` 64-биттик сөз менен баскычты бири-бирине айландырууну ишке ашырат. Код `GEN_MAX` (2³¹ − 1) дан ашпайт, жогоруса жеткен слот кайтып кеткенден кийин кайра тапшырылбайт. `ReadySlot` `new`, `r#gen`, `rd_hint` жана `ready_mask` сунуштайт.
