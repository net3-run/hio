[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Базовий шар середовища виконання hio з низьким споживанням пам’яті надає для одноядерного циклу подій три структури: інтрузивний ланцюг очікування, сторінково керовані слоти в обробці та таблицю, що кешує стан готовності дескрипторів.

Системні виклики на основі завершення утримують буфер і платформні структури до повернення, але завдання може бути скасоване раніше; планувальник також має вичерпувати пробуджувачі в порядку FIFO і залишати на боці користувача крайові події, про які ядро повідомляє лише один раз. Усі три структури належать лише одному ядру й не є спільними між потоками.

## Ключові особливості

- Інтрузивний ланцюг очікування: `LinkNode` займає 16 байтів і визначається покажчиками назад/вперед та фіксованим зсувом; список не володіє елементами, а `DrainGuard` використовує сторожовий вузол для FIFO-вичерпування, безпечного щодо повторного входу; зворотні виклики можуть продовжувати додавати елементи в чергу після сторожового вузла.
- Слоти в обробці: `InFlightSlot` має рівно 64 байти, `SlotCtx` розташований за зсувом 0, а платформна структура-накладка може передавати адресу слота безпосередньо ядру.
- Осиротіле навантаження: під час скасування навантаження розміром не більше 24 байтів і з вирівнюванням не більше 8 байтів зберігається вбудовано, решта пакується в Box; і те, й інше звільняється лише після надходження завершення, а деструктор усе ще виконується на ядрі-власнику.
- Сторінкова панель: кожна сторінка має 4 КБ і вміщує 64 слоти; у дворівневій бітовій карті `u64` кожен рівень одним `trailing_zeros` знаходить вільну сторінку та вільний слот.
- Адаптивне звільнення: `PagedSlab::reclaim_idle` цілочисельним EWMA оцінює кількість активних слотів і звільняє лише сторінки, маска яких повністю заповнена.
- Захист від ABA: максимальна генерація звільненої сторінки підвищує монотонний `gen_floor`, нові сторінки починаються з вищої генерації, і запізніле завершення не влучить у повторно використаний слот.
- Кеш готовності: `ReadySlot` не перевищує 48 байтів і зберігає `ReadyMask`, кількість доступних для читання байтів та пробуджувачі для читання й запису; звільнення сегмента так само вимагає повністю порожніх слотів.
- Перевірка живучості одним порівнянням: слот розміщує генерацію без змін у молодших 32 бітах 64-бітного слова, а найстарший біт лишає як позначку вільного стану; ключі, що перевищують `GEN_MAX`, відхиляються заздалегідь, одного порівняння достатньо, щоб визначити живучість; вільні слоти, виведені з експлуатації слоти та порожні записи каталогу не збігаються з жодним ключем, тож запізнілі події та підроблені ключі не проходять.
- Кеш останнього слота: останній виданий або звільнений слот разом з адресою та ключем залишається в таблиці; його реєстрація та скасування реєстрації не читають каталог і не торкаються бітової карти; під час закриття з’єднання влучання припадає саме на той рядок кешу, що був прогрітий під час приймання з’єднання.
- Без зовнішніх залежностей: використовуються лише стандартна бібліотека та твердження про розкладку з `hio_trait`; не вводяться блокування, атомарні примітиви чи типи, спільні між ядрами.
- Розкладка на етапі компіляції: розмір у байтах і вирівнювання ключових структур фіксуються за допомогою `assert_size!` та `assert_align!`.

## Розташування файлів

- `src/lib.rs`: експорт модулів; публічні типи імпортуються з кореня крейта.
- `src/list.rs`: `LinkNode`, `IntrusiveList` і `DrainGuard`.
- `src/slot.rs`: 64-байтовий `InFlightSlot`, ключ генерації та контекст осиротілого навантаження.
- `src/paged.rs`: сторінки по 4 КБ, дворівнева бітова карта та звільнення на рівні сторінок.
- `src/ready.rs`: слоти готовності до 48 байтів, каталог сегментів і кеш готовності.
- `examples/slab_basic.rs`: повний робочий приклад.

## Використання та інтерфейс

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

Повний приклад див. у [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Інтерфейс

### Інтрузивний список

`LinkTarget` указує зсув у байтах `NODE_OFFSET` для вбудованого `LinkNode`; щойно значення додано до списку, воно повинно зберігати фіксовану адресу; у прикладі це досягається через `Box` із закріпленням (pin).

`IntrusiveList<T>` не володіє елементами, а лише перезаписує покажчики вузлів.

- `new` / `is_empty`: створення порожнього списку й перевірка на порожнечу.
- `push_back` / `push_front`: додавання в кінець або на початок; викликач гарантує, що цільова адреса зафіксована й елемент не входить до іншого списку.
- `peek_front` / `peek_back`: читання першої та останньої цілі без вилучення зі списку.
- `pop_front` / `pop_back`: вилучення зі списку й повернення цілі.
- `remove`: вилучення заданої цілі за сталий час; якщо ціль не в списку, повертається `false`.
- `detach_all`: вилучення всього списку за сталий час; початковий список стає порожнім.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: сторожовий вузол у кінці списку позначає межу цього проходу вичерпування; повертаються лише елементи перед ним.

`DrainGuard::new` прикріплює сторожовий вузол у кінці списку; `pop_next` по черзі повертає елементи перед ним; під час деструкції `DrainGuard` сторожовий вузол знімається. Під час вичерпування зворотні виклики можуть виконувати лише `push_back` або `remove`; нові елементи потрапляють після сторожового вузла й не продовжують поточний прохід.

### Слоти в обробці

`SlotState` має значення `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` і `OrphanNotif`.

`InFlightSlot` має фіксований розмір 64 байти; стан і позначка осиротіння упаковані в один байт.

- `new`: створює вільний слот із заданою генерацією.
- `arm`: слот переходить із вільного стану в `Submitted`, записуючи тип операції та допоміжну позначку.
- `register_waker` / `complete` / `complete_notif`: реєстрація пробуджувача, застосування завершення; у двофазній операції спочатку виконується перехід у `PendingNotif`, а після другої фази завершення відбувається пробудження.
- `take_result`: після завершення отримує код результату й позначку завершення.
- `abandon`: під час відкидання завдання передає навантаження; навантаження розміром не більше 24 байтів і з вирівнюванням не більше 8 байтів зберігається вбудовано, решта пакується в Box; деструкція відбувається лише після надходження завершення; повертає `true`, якщо слот можна негайно звільнити.
- `abandon_keep_ctx`: коли ядро все ще утримує структуру-накладку контексту, змінюється лише стан, а навантаження не записується.
- `reset_free`: очищає слот і просуває генерацію; коли генерацію вичерпано, повідомляє, що слот непридатний для повторного використання.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: читають стан, позначки та генерацію.
- `ctx_raw_ptr` / `raw_ctx_ptr`: отримують сиру адресу контексту; `gen_raw` / `is_free_raw` читають генерацію та стан вільного слота без створення посилань.

`SlotCtx` — 32-байтовий union, його зсув 0 збігається з адресою слота.

- `empty` / `is_inline`: створення порожнього контексту та перевірка, чи навантаження можна зберігати вбудовано.
- `raw_ptr`: сире 32-байтове подання, яке передається платформі.
- `store_orphan` / `drop_orphan`: записує осиротіле навантаження та встановлює деструктор, або звільняє його на ядрі-власнику.

`SlotKey` складається з `idx` і `r#gen`; `encode` / `decode` перетворюють між 64-бітним словом і ключем. `CompleteAction` має значення `None`, `Wake` і `ReleaseSlot`.

### Сторінкова панель

`PagedSlab` керує 64 слотами в обробці через сторінки по 4 КБ; `SLOT_PER_PAGE` — кількість слотів на сторінку; `Page` — тип розкладки сторінки, який на етапі компіляції перевіряється на розмір 4096 байтів і вирівнювання 4096.

- `new` / `with_min_keep_page`: створення таблиці та задання мінімальної кількості сторінок, що зберігаються.
- `alloc` / `free`: виділення вже завантаженого слота з поверненням ключа або звільнення за ключем; слоти з вичерпаною генерацією виводяться з експлуатації й більше не повертаються до бітової карти вільних слотів.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: за ключем отримують сирий покажчик, спільне або ексклюзивне подання; для застарілого ключа повертається `None`.
- `reclaim_idle`: приймає монотонний годинник у наносекундах, звільняє повністю порожні сторінки відповідно до цілі EWMA й повертає кількість сторінок.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: кількість активних слотів, кількість активних сторінок, зайняті байти та початкова генерація нових сторінок.

### Таблиця готовності

`ReadyTable` зберігає стан дескрипторів у сегментах по 64 слоти; `READY_PER_SEG` — кількість слотів на сегмент.

- `new` / `with_min_keep_seg`: створення таблиці та задання мінімальної кількості сегментів, що зберігаються.
- `register` / `unregister`: реєструє дескриптор і повертає `ReadyKey` або скасовує реєстрацію за ключем і просуває генерацію; найостанніше звільнений слот видається першим, інакше береться найнижчий вільний слот.
- `mark_ready`: об’єднує біти готовності з підказкою про кількість байтів, доступних для читання, і повертає пробуджувачі, які було розбуджено для читання та запису.
- `take_rd_hint` / `peek_rd_hint`: забирає або читає підказку про кількість байтів, доступних для читання; для застарілого ключа повертається `None`.
- `poll_read` / `poll_write`: якщо вже готово, повертає кешовану маску, інакше реєструє поточний пробуджувач і повертає `Pending`; для застарілого ключа повертається `Ready(None)`.
- `clear_ready`: знімає вказаний біт готовності; під час очищення біта готовності до читання також відкидається підказка про байти.
- `reclaim_idle`: звільняє повністю порожні сегменти й повертає кількість сегментів; сегменти з виведеними з експлуатації слотами зберігаються.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: сирий покажчик і статистика активності.

`ReadyMask` — закрита множина з 4 бітів (зберігається в `u8`), де `EMPTY`, `READ`, `WRITE`, `EOF` і `ERR` є фіксованими бітами; `from_raw` відкидає невідомі біти, а `raw`, `is_empty`, `has`, `has_any`, `union` і `without` надають побітові операції; додатково реалізовано `BitOr`, `BitOrAssign` і `BitAnd`.

`ReadyKey` складається з `idx` і `r#gen`; `encode` / `decode` перетворюють між 64-бітним словом і ключем. Генерація не перевищує `GEN_MAX` (2³¹ − 1); слоти, що досягли межі, після виведення з експлуатації більше не видаються. `ReadySlot` надає `new`, `r#gen`, `rd_hint` і `ready_mask`.
