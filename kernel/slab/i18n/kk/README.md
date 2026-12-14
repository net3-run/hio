[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio рантаймының төмен жадты негізгі қабаты, біртұтас ядролы оқиға цикліне үш құрылым береді: интрузивті күту тізбегі, беттік басқарылатын in-flight слоттар және дескриптор дайындық күйін кешеді кесте.

Аяқталатын жүйе шайындары қайтарылғанға дейін буферлер мен платформалық құрылымдарды ұстайды, бірақ тапсырма оған дейін бағылуы мүмкін; диспетчер оятушыларды FIFO тәртібімен босатуы керек, ядро тек бір рет хабарлайтын шетті оқиғаларды қолданушы жағында қалдырады. Үш құрылымның бәрі бір ядроға ғана тиесілі, жиектер арасында бөліспейді.

## Негізгі ерекшеліктер

- Интрузивті күту тізбегі: `LinkNode` 16 байт алады, алдыңғы және артқы көрсеткіштер мен тұрақты ығысу арқылы орналасады; тізбе элементтерді ұстамайды, `DrainGuard` жолдаушы арқылы қайта кіру қауіпсіз FIFO босатылуды жүзеге асырады, қайтпас көрсеткіш жолдаушыдан кейін тізбекке қосуны жалғастыра алады.
- In-flight слоттар: `InFlightSlot` дәл 64 байт, `SlotCtx` ығысу 0-де орналасқан, платформалық өrtу құрылымы слот мекенжайын ядроға тікелей бере алады.
- Жетім жүктеме: бағу кезінде өлшемі 24 байттан аспайтын және реттелуі 8 байттан аспайтын жүктемелер ішкі сақталады, қалғаны жәшікке салынады; екеуі де аяқталу жеткенде ғана босатылады, жойылу әлі ие ядросында қалады.
- Беттік тақтай: әр бет 4KB, 64 слотқа сыйады, екі деңгейлі `u64` биттік карталар әрқайсысы бір рет `trailing_zeros` арқылы бос бет пен бос слотты табады.
- Бейімделгіш қайтарып алу: `PagedSlab::reclaim_idle` бүтін санды EWMA арқылы белсенді слот санын бағалайды, тек маскасы толық толған беттерді босатады.
- ABA-дан қорғау: қайтарылған беттердің максималды коды монотонды `gen_floor`-ды көтереді, жаңа беттер жоғары кодан бастайды, кеш жеткен аяқталу қайта пайдаланылған слотқа сәйкес келмейді.
- Дайындық кеші: `ReadySlot` 48 байттан аспайды, `ReadyMask`, оқуға арналған байт саны және оқу, жазу жақтарының оятушыларын сақтайды; сегмент қайтарып алу да слоттардың бәрінің бос болуын талап етеді.
- Бір реттік салыстыру арқылы өмір сүруді анықтау: слот кодты 64 битті сөздің төменгі 32 битіне қозғалмай салады, ең жоғарғы бит бос белгі ретінде қалдырылады; `GEN_MAX`-тан асқан кілттер алдын ала қабылданбастан бас тартылады, бір салыстырумен өмір сүргенін анықтауға болады, бос слот, шеттетілген слот пен бос мұрағат жазбасы ешбір кілтпен сәйкес келмейді, кеш оқиғалар мен жалған кілттер іске қосылмайды.
- Соның слот кеші: соңғы берілген немесе босатылған слот мекенжайы мен кілтімен бірге кестеде қалады, оның тіркелуі мен жойылуы мұрағатты оқымайды, биттік картаға тимейді; қосылым жабылғанда саяқталатын осы қабылдау кезінде жылытылған сол кеш жолы.
- Сыртқы тәуелділіксіз: тек стандартты кітапхана мен `hio_trait` құрылым анықтамаларын қолданады, құлыптар, атомдық немесе ядролар арасындағы бекіткіш типтер енгізбейді.
- Компиляция кезіндегі құрылым: негізгі құрылымдар `assert_size!` мен `assert_align!` арқылы байт өлшемі мен реттелуі бекітіледі.

## Файлдар құрылымы

- `src/lib.rs`: модуль экспорты, ашық типтердің бәрі crate түбірінен импортталады.
- `src/list.rs`: `LinkNode`, `IntrusiveList` және `DrainGuard`.
- `src/slot.rs`: 64 байт `InFlightSlot`, код кілттері және жетім жүктеме контексттері.
- `src/paged.rs`: 4KB беттер, екі деңгейлі биттік карталар және беттік қайтарып алу.
- `src/ready.rs`: 48 байттан аспайтын дайын слоттар, сегмент мұрағаты және дайындық кеші.
- `examples/slab_basic.rs`: толық орындалатын демонстрация.

## Қолдану және интерфейс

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

Толық демонстрацияны [examples/slab_basic.rs](../../examples/slab_basic.rs) көріңіз.

## Интерфейс

### Интрузивті тізбегі

`LinkTarget` ішкі `LinkNode` байт ығысуы `NODE_OFFSET`-ты көрсетеді; мәні тізбекке кірген соң тұрақты мекенжайды сақтауы керек, демонстрация `Box` пен pin арқылы жасайды.

`IntrusiveList<T>` элементтерді иемденбейді, тек торап көрсеткіштерін өзгертеді.

- `new` / `is_empty`: бос тізбе жасау және бос болуын тексеру.
- `push_back` / `push_front`: соңында немесе басына тізбектеу, шақырушы мақсат тұрақты және басқа тізбекке еніп тұрмағанын қамтамасыз етеді.
- `peek_front` / `peek_back`: басы мен соңындағы мақсаттарды тізбеден алып тастамай оқу.
- `pop_front` / `pop_back`: тізбеден алып тастап мақсатты қайтару.
- `remove`: тұрақты уақытта белгілі мақсатты алып тастау, тізбекке еніп тұрмаса `false` қайтарады.
- `detach_all`: тұрақты уақытта бүкіл тізбеді алу, бастапқы тізбе босалады.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: жолдаушы тізбенің соңында бұғын босату шекарасын белгілейді, жолдаушыдан бұрынғы элементтерді ғана шығарады.

`DrainGuard::new` тізбенің соңына жолдаушы іледі, `pop_next` жолдаушыдан бұрынғы элементтерді ретімен қайтарады; қорғаныш жойылғанда жолдаушы алынып тасталады. Босату кезінде қайтпас көрсеткіш тек `push_back` немесе `remove` істей алады, жаңа элементтер жолдаушыдан кейін орналасады, бұғынды созымайды.

### In-flight слоттар

`SlotState` - `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` және `OrphanNotif`.

`InFlightSlot` тұрақты 64 байт, күй және жетім белгісі бір байтта қысылады.

- `new`: белгіленген кодты бос слот жасау.
- `arm`: слот бос күйден `Submitted` күйіне өтеді, операция түрі және көмекші белгі жазылады.
- `register_waker` / `complete` / `complete_notif`: оятушы тіркеу, аяқталуды қолдану; екі сатылы операция алдымен `PendingNotif` күйіне өтеді, екінші сегмент аяқталған соң оятады.
- `take_result`: аяқталғаннан кейін нәтиже коды мен аяқталу белгісін алу.
- `abandon`: тапсырма тасталғанда жүктемені тапсыру; өлшемі 24 байттан аспайтын және реттелуі 8 байттан аспайтын жүктемелер ішкі сақталады, қалғаны жәшікке салынады, аяқталу жеткенде жойылады, `true` қайтару слотты бірден босатуға болатынын білдіреді.
- `abandon_keep_ctx`: ядро әлі контекст өrtу құрылымын ұстап тұрғанда тек күйді өзгертеді, жүктеме жазбайды.
- `reset_free`: слотты тазалап кодты жылжыту; код таусылғанда қайта пайдалану мүмкін еместігін хабарлайды.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: күй, белгі және кодты оқу.
- `ctx_raw_ptr` / `raw_ctx_ptr`: контексттің бастапқы мекенжайын алу; `gen_raw` / `is_free_raw` сілтеме құрмай код пен бос күйді оқиды.

`SlotCtx` 32 байтты біріктірілген тип, ығысу 0 слот мекенжайымен сәйкес келеді.

- `empty` / `is_inline`: бос контекст жасау, жүктемені ішкі сақтауға боламын анықтау.
- `raw_ptr`: платформалық қолданысқа арналған бастапқы 32 байтты көрініс.
- `store_orphan` / `drop_orphan`: жетім жүктемені жазып жойылуды орнату, немесе ие ядросында босату.

`SlotKey` `idx` және `r#gen`-нен құралады, `encode` / `decode` 64 битті сөз бен кілт арасында ауыстырады. `CompleteAction` - `None`, `Wake` және `ReleaseSlot`.

### Беттік тақтай

`PagedSlab` 4KB беттер арқылы 64 in-flight слотты басқарады, `SLOT_PER_PAGE` әр беттегі слот саны, `Page` бет құрылым типі, компиляция кезінде 4096 байт және 4096 реттелуі анықтамасы.

- `new` / `with_min_keep_page`: кесте жасау және кемінде сақталатын бет санын белгілеу.
- `alloc` / `free`: жүктелген слотты бөліп кілт қайтару, немесе кілт бойынша босату; код таусылған слот шеттетіледі, бос биттік картаға қайта оралмайды.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: кілт бойынша бастапқы көрсеткіш, ортақ көрініс немесе дара көрініс алу; мерзімі өткен кілт `None` қайтарады.
- `reclaim_idle`: монотонды наносекундтық сағатты қабылдайды, EWMA мақсаты бойынша толық бос беттерді босатып бет санын қайтарады.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: белсенді слот саны, белсенді бет саны, аялдаған байттар және жаңа беттер коды бастамасы.

### Дайындық кестесі

`ReadyTable` 64 слотты сегменттер арқылы дескриптор күйін сақтайды, `READY_PER_SEG` әр сегменттегі слот саны.

- `new` / `with_min_keep_seg`: кесте жасау және кемінде сақталатын сегмент санын белгілеу.
- `register` / `unregister`: дескриптор тіркеу және `ReadyKey` қайтару, немесе кілт бойынша жойып кодты жылжыту; соңғы босатылған слоттар басым беріліп тапсырылады, қалғаны ең төмен бос слот алады.
- `mark_ready`: дайындық биттері мен оқуға арналған байттар келісімін біріктіру, оқу мен жазу жақтарында оятылған оятушыларды қайтару.
- `take_rd_hint` / `peek_rd_hint`: оқуға арналған байттар келісімін алу немесе оқу, мерзімі өткен кілт `None` қайтарады.
- `poll_read` / `poll_write`: дайын болса кеш маскасын қайтарады, әйтпесе ағымдағы оятушыны тіркеп `Pending` қайтарады; мерзімі өткен кілт `Ready(None)` қайтарады.
- `clear_ready`: белгіленген дайындық биттерін жойу; оқуға арналған бит жойылғанда байт келісімі бір мезетте тасталады.
- `reclaim_idle`: толық бос сегменттерді босатып сегмент санын қайтару, шеттетілген слоттары бар сегменттер сақталады.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: бастапқы көрсеткіш және белсенді статистика.

`ReadyMask` жабық 4 битті жиына (`u8`-де сақталады), `EMPTY`, `READ`, `WRITE`, `EOF` және `ERR` тұрақты биттер; `from_raw` белгісіз биттерді тастайды, `raw`, `is_empty`, `has`, `has_any`, `union` және `without` биттік амалдарды қамтамасыз етеді, сонымен қатар `BitOr`, `BitOrAssign` және `BitAnd` іске асырылған.

`ReadyKey` `idx` және `r#gen`-нен құралады, `encode` / `decode` 64 битті сөз бен кілт арасында ауыстырады. Код `GEN_MAX` (2³¹ − 1)-ден аспайды, максимумға жеткен слот шеттетілген соң тапсырылмайды. `ReadySlot` `new`, `r#gen`, `rd_hint` және `ready_mask` ұсынады.
