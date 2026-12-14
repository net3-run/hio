[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Базов слой с ниско потребление на памет за време на изпълнение на hio, който предоставя три структури за едноядрения цикъл на събитията: интрузивен списък за изчакване, управлявани на страници слотове за операции в ход и таблица, кешираща състоянието на готовност на дескрипторите.

Системните извиквания, базирани на завършване, задържат буферите и платформените структури до връщането си, но задачата може да бъде отменена по-рано; планировчикът трябва също да източва обектите за събуждане в ред FIFO и да задържа в потребителското пространство събитията по фронт, които ядрото отчита само веднъж. И трите структури принадлежат само на едно процесорно ядро и не се споделят между нишки.

## Основни характеристики

- Интрузивен списък за изчакване: `LinkNode` заема 16 байта и се намира чрез указатели напред и назад и фиксирано отместване; списъкът не притежава елементите, а `DrainGuard` използва страж за източване в ред FIFO, безопасно при повторно влизане, като обратните извиквания могат да продължат да добавят елементи в опашката след стража.
- Слотове за операции в ход: `InFlightSlot` е точно 64 байта, `SlotCtx` се намира на отместване 0, а платформената припокриваща структура може да предаде адреса на слота директно на ядрото.
- Осиротял полезен товар: при отмяна полезен товар с размер най-много 24 байта и подравняване най-много 8 байта се съхранява инлайн, а останалият се опакова в отделно заделен обект; и двата вида се освобождават едва при постъпване на завършването, а деструктирането остава на процесорното ядро-собственик.
- Странициран slab: всяка страница е 4KB и побира 64 слота, а двете нива на битови карти от `u64` намират свободна страница и свободен слот с по едно извикване на `trailing_zeros`.
- Адаптивно освобождаване: `PagedSlab::reclaim_idle` използва целочислена EWMA, за да оцени броя на активните слотове, и освобождава само страници с изцяло пълна маска.
- Защита от ABA: максималното поколение на освободените страници повишава монотонно `gen_floor`, новите страници започват от по-високо поколение, а закъснелите завършвания не попадат в повторно използван слот.
- Кеш за готовност: `ReadySlot` е най-много 48 байта и съхранява `ReadyMask`, броя на четимите байтове и обектите за събуждане от страните за четене и писане; освобождаването на сегмент също изисква всички слотове да са празни.
- Проверка за валидност с едно сравнение: слотът поставя поколението непроменено в младшите 32 бита на 64-битовата дума, а най-старшият бит е запазен за флаг за свободен слот; ключовете над `GEN_MAX` се отхвърлят предварително, а с едно сравнение се определя дали слотът е валиден — свободните слотове, пенсионираните слотове и празните записи в директорията не съвпадат с никой ключ, така че закъснели събития и фалшифицирани ключове не могат да проникнат.
- Кеш на последния слот: последно предоставеният или освободен слот остава в таблицата заедно с адреса и ключа си, а регистрирането и дерегистрирането му не четат директорията и не докосват битовите карти; при затваряне на връзката се попада точно в кеш реда, предварително загрят при приемането на връзката.
- Без външни зависимости: използват се само стандартната библиотека и асерциите за разположение от `hio_trait`, без заключвания, атомарни променливи или типове, споделяни между процесорни ядра.
- Разположение по време на компилация: `assert_size!` и `assert_align!` фиксират размера в байтове и подравняването на ключовите структури.

## Структура на файловете

- `src/lib.rs`: експортиране на модули, публичните типове се импортират от корена на crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` и `DrainGuard`.
- `src/slot.rs`: 64-байтов `InFlightSlot`, ключове с поколение и контекст на осиротялия полезен товар.
- `src/paged.rs`: 4KB страници, двунивна битова карта и освобождаване на ниво страница.
- `src/ready.rs`: слотове за готовност до 48 байта, директория на сегментите и кеш за готовност.
- `examples/slab_basic.rs`: пълна изпълнима демонстрация.

## Използване и интерфейси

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

Пълната демонстрация е в [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Интерфейси

### Интрузивен списък

`LinkTarget` указва байтовото отместване `NODE_OFFSET` на вградения `LinkNode`; след като стойността влезе в списъка, тя трябва да запази фиксиран адрес, което в демонстрацията се постига с `Box` и фиксиране (pin).

`IntrusiveList<T>` не притежава елементите, а само променя указателите на възлите.

- `new` / `is_empty`: създаване на празен списък и проверка дали е празен.
- `push_back` / `push_front`: добавят в края или началото на списъка, като извикващият гарантира, че целта е фиксирана и не е включена в друг списък.
- `peek_front` / `peek_back`: четат първата и последната цел, без да ги премахват от списъка.
- `pop_front` / `pop_back`: премахват от списъка и връщат целта.
- `remove`: премахва зададена цел за константно време и връща `false`, ако тя не е в списъка.
- `detach_all`: отнема целия списък за константно време, а изходният списък се изпразва.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: стражът в края на списъка отбелязва границата на текущия цикъл на източване и се изваждат само елементите преди него.

`DrainGuard::new` поставя страж в края на списъка, а `pop_next` последователно връща елементите преди стража; при унищожаване на предпазителя стражът се премахва. По време на източването обратните извиквания могат само да извикват `push_back` или `remove`; новите елементи попадат след стража и не удължават текущия цикъл.

### Слотове за операции в ход

`SlotState` приема стойностите `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` и `OrphanNotif`.

`InFlightSlot` има фиксиран размер 64 байта, а състоянието и флагът за осиротяване са опаковани в един и същи байт.

- `new`: създава свободен слот със зададено поколение.
- `arm`: слотът преминава от свободен в `Submitted` и записва типа на операцията и спомагателния флаг.
- `register_waker` / `complete` / `complete_notif`: регистрират обект за събуждане и прилагат завършване; двуетапните операции първо влизат в `PendingNotif`, а събуждането става след завършване на втората фаза.
- `take_result`: след завършване изважда кода на резултата и флаговете за завършване.
- `abandon`: прехвърля полезния товар при отхвърляне на задачата; полезен товар с размер най-много 24 байта и подравняване най-много 8 байта се съхранява инлайн, а останалият се опакова в отделно заделен обект, като деструктирането става едва при постъпване на завършването; връщането на `true` означава, че слотът може да бъде освободен веднага.
- `abandon_keep_ctx`: когато ядрото все още държи припокриващата структура на контекста, променя само състоянието, без да записва полезен товар.
- `reset_free`: изчиства слота и увеличава поколението; при изчерпване на поколението докладва, че слотът не може да се използва повторно.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: четат състоянието, флаговете и поколението.
- `ctx_raw_ptr` / `raw_ctx_ptr`: получават суровия адрес на контекста; `gen_raw` / `is_free_raw` четат поколението и състоянието на свободен слот, без да създават референция.

`SlotCtx` е 32-байтово обединение, чието отместване 0 съвпада с адреса на слота.

- `empty` / `is_inline`: създават празен контекст и проверяват дали полезният товар може да се съхранява инлайн.
- `raw_ptr`: суров 32-байтов изглед, предаван на платформата.
- `store_orphan` / `drop_orphan`: записват осиротялия полезен товар и инсталират деструктор или го освобождават на процесорното ядро-собственик.

`SlotKey` се състои от `idx` и `r#gen`, а `encode` / `decode` преобразуват между 64-битова дума и ключ. `CompleteAction` приема стойностите `None`, `Wake` и `ReleaseSlot`.

### Странициран slab

`PagedSlab` управлява 64 слота за операции в ход в 4KB страници, `SLOT_PER_PAGE` е броят слотове на страница, а `Page` е типът на разположението на страницата; асерции по време на компилация гарантират 4096 байта и подравняване 4096.

- `new` / `with_min_keep_page`: създават таблица и задават минималния брой страници, които да се запазват.
- `alloc` / `free`: заделят подготвен слот и връщат ключ или освобождават по ключ; слотовете с изчерпано поколение се пенсионират и не се връщат в битовата карта на свободните.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: получават суров указател, споделен изглед или изключителен изглед по ключ; при остарял ключ връщат `None`.
- `reclaim_idle`: приема монотонен часовник в наносекунди, освобождава напълно празни страници според целта от EWMA и връща броя им.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: брой активни слотове, брой активни страници, заети байтове и начално поколение за нови страници.

### Таблица за готовност

`ReadyTable` съхранява състоянието на дескрипторите в сегменти по 64 слота, а `READY_PER_SEG` е броят слотове на сегмент.

- `new` / `with_min_keep_seg`: създават таблица и задават минималния брой сегменти, които да се запазват.
- `register` / `unregister`: регистрират дескриптор и връщат `ReadyKey` или дерегистрират по ключ и увеличават поколението; последно освободеният слот се предоставя с приоритет, а в останалите случаи се избира свободният слот с най-малък индекс.
- `mark_ready`: обединява битовете за готовност и подсказката за четими байтове и връща събудените обекти за събуждане от страните за четене и писане.
- `take_rd_hint` / `peek_rd_hint`: изваждат или четат подсказката за четими байтове, а при остарял ключ връщат `None`.
- `poll_read` / `poll_write`: ако вече е готово, връщат кешираната маска, в противен случай регистрират текущия обект за събуждане и връщат `Pending`; при остарял ключ връщат `Ready(None)`.
- `clear_ready`: премахва зададените битове за готовност; при изчистване на бита за четимост подсказката за байтовете също се отхвърля.
- `reclaim_idle`: освобождава напълно празни сегменти и връща броя им, като сегментите с пенсионирани слотове се запазват.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: суров указател и статистика на активните елементи.

`ReadyMask` е затворено 4-битово множество (съхранено като `u8`), а `EMPTY`, `READ`, `WRITE`, `EOF` и `ERR` са фиксирани битове; `from_raw` отхвърля неизвестните битове, а `raw`, `is_empty`, `has`, `has_any`, `union` и `without` предоставят битови операции; реализирани са също `BitOr`, `BitOrAssign` и `BitAnd`.

`ReadyKey` се състои от `idx` и `r#gen`, а `encode` / `decode` преобразуват между 64-битова дума и ключ. Поколението не надвишава `GEN_MAX` (2³¹ − 1), а слот, достигнал максимума, се пенсионира и повече не се предоставя. `ReadySlot` предоставя `new`, `r#gen`, `rd_hint` и `ready_mask`.
