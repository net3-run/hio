[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Слой низкой памяти рантайма hio, обеспечивающий три структуры для одноядерного event loop: инвазивный список ожидания, странично управляемые слоты в полёте и таблица, кэширующая состояние готовности дескрипторов.

Completion-style syscalls удерживают буферы и платформенные структуры до момента возврата, при этом задача может быть отменена раньше; планировщику также нужно опорожнять waker'ы в порядке FIFO и оставлять пользовательской стороне событийные фронты, которые ядро сообщает лишь раз. Все три структуры принадлежат одному ядру и не разделяются между потоками.

## Ключевые особенности

- Инвазивный список ожидания: `LinkNode` занимает 16 байт и адресуется указателями prev/next и фиксированным смещением; сам список не владеет элементами. `DrainGuard` с помощью sentinel-ноды реализует реентерабельный FIFO-дренаж — в колбэках можно продолжать добавлять элементы после sentinel.
- Слоты в полёте: `InFlightSlot` ровно 64 байта, `SlotCtx` размещён по смещению 0; структура перекрытия платформы может передать адрес слота непосредственно ядру.
- Осиротевшие нагрузки: при отмене нагрузки размером ≤ 24 байт и выравниванием ≤ 8 байт хранятся инлайново, остальные упаковываются в heap; обе категории освобождаются только по прибытии завершения, деструктор остаётся на ядре-владельце.
- Страничная доска: страница — 4 КБ и 64 слота; двухуровневая `u64`-битовая карта находит свободную страницу и свободный слот по одному вызову `trailing_zeros` на каждом уровне.
- Адаптивная рекалэмация: `PagedSlab::reclaim_idle` оценивает число активных слотов через целочисленный EWMA и освобождает только страницы с полностью заполненной маской.
- Защита от ABA: максимум кодов по освобождённым страницам поднимает монотонный `gen_floor`; новые страницы стартуют с более высокого кода, поэтому опоздавшие завершения не попадут в переиспользованный слот.
- Кэш готовности: `ReadySlot` не превышает 48 байт, хранит `ReadyMask`, число читаемых байт и waker'ы для сторон чтения и записи; рекалэмация сегмента также требует, чтобы все позиции были свободны.
- Определение живости за одно сравнение: позиция хранит код без изменений в младших 32 битах 64-битного слова, старший бит зарезервирован под признак свободы; ключи, превышающие `GEN_MAX`, отбраковываются заранее, и одного сравнения достаточно, чтобы определить, жив ли слот. Свободные, отставшие (retired) и пустые каталоги не совпадают ни с каким ключом — ни опоздавших событий, ни поддельных ключей не пропустят.
- Кэш последних позиций: недавно доставленная или освобождённая позиция вместе с адресом и ключом остаётся в таблице; её регистрация и снятие не читают каталог и не затрагивают битовую карту. При закрытии соединения попадает ровно в ту строку кэша, которая была прогрета при принятии соединения.
- Без внешних зависимостей: используются только стандартная библиотека и layout-assertions из `hio_trait`; блокировки, атомарные типы и межъядерные разделяемые типы не вводят.
- Layout на этапе компиляции: ключевые структуры фиксируются по размеру и выравниванию через `assert_size!` и `assert_align!`.

## Размещение файлов

- `src/lib.rs`: экспорт модулей; все публичные типы импортируются из корня crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` и `DrainGuard`.
- `src/slot.rs`: 64-байтовый `InFlightSlot`, ключи кодов (generation keys) и контекст осиротевших нагрузок.
- `src/paged.rs`: страницы по 4 КБ, двухуровневая битовая карта и рекалэмация на уровне страниц.
- `src/ready.rs`: слот готовности не более 48 байт, каталог сегментов и кэш готовности.
- `examples/slab_basic.rs`: полнофункциональный рабочий пример.

## Использование и интерфейс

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

Полное демо см. [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Интерфейс

### Инвазивный список

`LinkTarget` указывает байтовое смещение `NODE_OFFSET` встроенного `LinkNode`; после встраивания в список значение должно сохранять фиксированный адрес — в примере это достигается через `Box` и pin.

`IntrusiveList<T>` не владеет элементами и лишь переписывает указатели узлов.

- `new` / `is_empty`: создание пустого списка и проверка на пустоту.
- `push_back` / `push_front`: вставка в конец или в начало; вызывающая сторона гарантирует, что целевой объект зафиксирован по адресу и не встроен в другой список.
- `peek_front` / `peek_back`: чтение целевых объектов из первых/последних без извлечения из списка.
- `pop_front` / `pop_back`: извлечение из списка с возвратом целевого объекта.
- `remove`: извлечение указанного целевого объекта за константное время; если объект не в списке, возвращает `false`.
- `detach_all`: изъятие всего списка за константное время; исходный список становится пустым.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinel в конце списка задаёт границу текущей дренажной итерации; вытаскиваются только элементы, стоящие перед sentinel.

`DrainGuard::new` вешает sentinel в конец списка; `pop_next` последовательно возвращает элементы до sentinel. При деструкции гард снимает sentinel. Во время дренажа колбэки могут только `push_back` или `remove`; новые элементы попадают после sentinel и не продлевают текущий проход.

### Слоты в полёте

`SlotState` включает `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` и `OrphanNotif`.

`InFlightSlot` жёстко 64 байта; состояние и флаг осиротевшей нагрузки упакованы в один байт.

- `new`: создание свободного слота с заданным кодом (generation).
- `arm`: слот переходит из свободного в `Submitted`, записываются тип операции и вспомогательный флаг.
- `register_waker` / `complete` / `complete_notif`: регистрация waker'а, применение завершения; двухфазная операция сначала переходит в `PendingNotif`, пробуждение наступает после завершения второй фазы.
- `take_result`: извлечение кода результата и флага завершения после его наступления.
- `abandon`: передача нагрузки при отмене задачи; нагрузки ≤ 24 байт с выравниванием ≤ 8 байт хранятся инлайново, остальные упаковываются в heap; деструктор вызывается только по прибытии завершения. Возврат `true` означает, что слот можно освободить сразу.
- `abandon_keep_ctx`: если ядро ещё держит структуру перекрытия контекста, меняется только состояние — нагрузка не записывается.
- `reset_free`: очистка слота и продвижение кода; при исчерпании кодов сообщается о невозможности повторного использования.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: чтение состояния, флага и кода.
- `ctx_raw_ptr` / `raw_ctx_ptr`: получение сырого адреса контекста; `gen_raw` / `is_free_raw` читают код и состояние свободы без создания ссылки.

`SlotCtx` — 32-байтовое union, смещение 0 совпадает с адресом слота.

- `empty` / `is_inline`: создание пустого контекста и проверка, можно ли хранить нагрузку инлайново.
- `raw_ptr`: сырой 32-байтовый view, передаваемый платформе.
- `store_orphan` / `drop_orphan`: запись осиротевшей нагрузки с установкой деструктора либо освобождение на ядре-владельце.

`SlotKey` состоит из `idx` и `r#gen`; `encode` / `decode` преобразуют между 64-битным словом и ключом. `CompleteAction` — это `None`, `Wake` и `ReleaseSlot`.

### Страничная доска

`PagedSlab` управляет 64 слотами в полёте страницами по 4 КБ; `SLOT_PER_PAGE` — число слотов на страницу, `Page` — тип layout страницы, компиляционно зафиксированный как 4096 байт с выравниванием 4096.

- `new` / `with_min_keep_page`: создание таблицы и задание минимального числа сохраняемых страниц.
- `alloc` / `free`: выделение загруженного слота с возвратом ключа или освобождение по ключу; слоты с исчерпанными кодами выводятся из эксплуатации и не возвращаются в битовую карту свободных.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: получение по ключу сырого указателя, разделяемого или исключительного view; устаревший ключ возвращает `None`.
- `reclaim_idle`: принимает монотонный наносекундный таймер, по цели EWMA освобождает полностью пустые страницы и возвращает их количество.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: число активных слотов, число активных страниц, занимаемые байты и начальный код для новых страниц.

### Таблица готовности

`ReadyTable` хранит состояние дескрипторов сегментами по 64 слота; `READY_PER_SEG` — число слотов на сегмент.

- `new` / `with_min_keep_seg`: создание таблицы и задание минимального числа сохраняемых сегментов.
- `register` / `unregister`: регистрация дескриптора с возвратом `ReadyKey` либо снятие по ключу с продвижением кода; недавно освобождённая позиция выдаётся в первую очередь, остальные — самая низкоиндексная свободная.
- `mark_ready`: объединение битов готовности и подсказки о количестве читаемых байт; возвращает waker'ы, пробуждённые с обеих сторон (чтение/запись).
- `take_rd_hint` / `peek_rd_hint`: извлечение или чтение подсказки о читаемых байтах; устаревший ключ возвращает `None`.
- `poll_read` / `poll_write`: если готово — возвращает кэшированную маску, иначе регистрирует текущий waker и возвращает `Pending`; устаревший ключ возвращает `Ready(None)`.
- `clear_ready`: сброс указанной позиции готовности; при сбросе читаемого бита подсказка о байтах также сбрасывается.
- `reclaim_idle`: освобождение полностью пустых сегментов с возвратом их количества; сегменты, содержащие отставшие слоты, сохраняются.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: сырой указатель и статистика активности.

`ReadyMask` — замкнутый набор из 4 бит (хранится в `u8`); `EMPTY`, `READ`, `WRITE`, `EOF` и `ERR` — фиксированные биты; `from_raw` отбрасывает неизвестные биты; `raw`, `is_empty`, `has`, `has_any`, `union` и `without` предоставляют побитовые операции; также реализованы `BitOr`, `BitOrAssign` и `BitAnd`.

`ReadyKey` состоит из `idx` и `r#gen`; `encode` / `decode` преобразуют между 64-битным словом и ключом. Код не превышает `GEN_MAX` (2³¹ − 1); позиции, достигшие предела кода, выводятся из эксплуатации и больше не выдаются. `ReadySlot` предоставляет `new`, `r#gen`, `rd_hint` и `ready_mask`.
