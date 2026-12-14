[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio runtime’ining kam xotira iste’mol qiladigan bazaviy qatlami bir yadroli hodisalar sikli uchun uchta tuzilmani taqdim etadi: intruziv kutish zanjiri, sahifalar bo‘yicha boshqariladigan jarayondagi slotlar va diskriptorlarning tayyorlik holatini keshlaydigan jadval.

Yakunlanish turidagi tizim chaqiruvlari qaytguncha buferlar va platforma tuzilmalarini ushlab turadi, vazifa esa undan oldin bekor qilinishi mumkin; rejalashtiruvchi, shuningdek, uyg‘otuvchilarni FIFO tartibida bo‘shatishi va OS yadrosi faqat bir marta xabar qiladigan chekka hodisalarni foydalanuvchi tomonida saqlab qolishi kerak. Uchala tuzilma ham faqat bitta protsessor yadrosiga tegishli bo‘lib, oqimlararo ulashilmaydi.

## Asosiy xususiyatlar

- Intruziv kutish zanjiri: `LinkNode` 16 bayt egallaydi va oldingi/keyingi ko‘rsatkichlar hamda qat’iy ofset orqali joylashuvi aniqlanadi; bog‘langan ro‘yxat elementlarga egalik qilmaydi, `DrainGuard` sentinel yordamida qayta kirishga xavfsiz FIFO bo‘shatishni amalga oshiradi, callback’lar esa sentinel’dan keyin ham navbatga qo‘shishda davom etishi mumkin.
- Jarayondagi slot: `InFlightSlot` aynan 64 bayt, `SlotCtx` 0-ofsetda joylashgan, platformaning qoplama tuzilmasi slot manzilini to‘g‘ridan-to‘g‘ri OS yadrosiga topshirishi mumkin.
- Orphan yuklari: bekor qilinganda hajmi 24 baytdan va tekislanishi 8 baytdan oshmaydigan yuklar inline saqlanadi, qolganlari boksga solinadi; ikkalasi ham faqat yakunlanish kelganda bo‘shatiladi, destruktor esa egalik qiluvchi protsessor yadrosida bajariladi.
- Sahifalangan slab: har bir sahifa 4 KB bo‘lib, 64 ta slotni sig‘diradi, ikki darajali `u64` bit xaritalarining har biri bo‘sh sahifa va bo‘sh slotni topish uchun bir martadan `trailing_zeros`dan foydalanadi.
- Moslashuvchan qaytarish: `PagedSlab::reclaim_idle` faol slotlar sonini butun sonli EWMA yordamida baholaydi va faqat niqobi to‘liq to‘lgan sahifalarni bo‘shatadi.
- ABA’dan himoya: qaytarilayotgan sahifalarning maksimal generatsiya qiymati monoton `gen_floor`ni oshiradi, yangi sahifalar yuqoriroq generatsiya qiymatidan boshlanadi, kechikkan yakunlanishlar qayta ishlatilgan slotga tushmaydi.
- Tayyorlik keshi: `ReadySlot` 48 baytdan oshmaydi, `ReadyMask`, o‘qish mumkin bo‘lgan baytlar soni hamda o‘qish va yozish tomonlarining uyg‘otuvchilarini saqlaydi; segmentni qaytarish uchun ham barcha slotlarning bo‘sh bo‘lishi talab etiladi.
- Bitta taqqoslash orqali faollikni tekshirish: slot generatsiya qiymatini o‘zgartirmasdan 64 bitli so‘zning pastki 32 bitiga joylaydi, eng yuqori bit esa bo‘shlik belgisi uchun ajratiladi; `GEN_MAX`dan katta kalitlar oldindan rad etiladi, bitta taqqoslash slotning faol yoki faol emasligini aniqlash uchun yetadi, bo‘sh slotlar, foydalanishdan chiqarilgan slotlar va bo‘sh katalog yozuvlari hech qanday kalitga mos kelmaydi, kechikkan hodisalar ham, qalbaki kalitlar ham kira olmaydi.
- So‘nggi slotlar keshi: eng yaqinda topshirilgan yoki bo‘shatilgan slot manzili va kaliti bilan jadvalda saqlanadi, uni ro‘yxatdan o‘tkazish va chiqarish katalogni o‘qimaydi hamda bit xaritaga tegmaydi; ulanish yopilganda aynan ulanish qabul qilinganda oldindan qizdirilgan kesh satriga mos keladi.
- Tashqi bog‘liqliklarsiz: faqat standart kutubxona va `hio_trait`ning maket bo‘yicha assertlaridan foydalanadi, qulf, atomik yoki yadrolararo ulashiladigan turlar kiritilmaydi.
- Kompilyatsiya vaqtida belgilanadigan maket: muhim tuzilmalarning bayt hajmi va tekislanishi `assert_size!` hamda `assert_align!` bilan qat’iy belgilanadi.

## Fayl tuzilishi

- `src/lib.rs`: modul eksportlari, ommaviy turlarning barchasi crate ildizidan import qilinadi.
- `src/list.rs`: `LinkNode`, `IntrusiveList` va `DrainGuard`.
- `src/slot.rs`: 64 baytli `InFlightSlot`, generatsiya kaliti va orphan yuk konteksti.
- `src/paged.rs`: 4 KB sahifalar, ikki darajali bit xarita va sahifa darajasidagi qaytarish.
- `src/ready.rs`: 48 baytgacha bo‘lgan tayyorlik slotlari, segment katalogi va tayyorlik keshi.
- `examples/slab_basic.rs`: to‘liq ishlaydigan demo.

## Foydalanish va interfeys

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

To‘liq demo [examples/slab_basic.rs](../../examples/slab_basic.rs) faylida keltirilgan.

## Interfeys

### Intruziv bog‘langan ro‘yxat

`LinkTarget` ichiga joylashtirilgan `LinkNode`ning `NODE_OFFSET` bayt ofsetini bildiradi; qiymat ro‘yxatga qo‘shilgach, uning manzili o‘zgarmas bo‘lishi shart, demoda bu `Box` va pin orqali ta’minlanadi.

`IntrusiveList<T>` elementlarga egalik qilmaydi, faqat tugun ko‘rsatkichlarini o‘zgartiradi.

- `new` / `is_empty`: bo‘sh ro‘yxat yaratadi va uning bo‘shligini tekshiradi.
- `push_back` / `push_front`: ro‘yxatning oxiriga yoki boshiga qo‘shadi, chaqiruvchi tomon maqsadning mahkamlanganini va boshqa ro‘yxatga kiritilmaganini kafolatlaydi.
- `peek_front` / `peek_back`: boshidagi va oxiridagi maqsadni ro‘yxatdan ajratmasdan o‘qiydi.
- `pop_front` / `pop_back`: ro‘yxatdan ajratadi va maqsadni qaytaradi.
- `remove`: belgilangan maqsadni konstanta vaqtda ajratadi, ro‘yxatga kiritilmagan bo‘lsa `false` qaytaradi.
- `detach_all`: butun ro‘yxatni konstanta vaqtda olib qo‘yadi, asl ro‘yxat bo‘shatiladi.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinel ro‘yxat oxirida joriy bo‘shatish aylanishining chegarasini belgilaydi, faqat sentinel’dan oldingi elementlar chiqariladi.

`DrainGuard::new` ro‘yxat oxiriga sentinel qo‘shadi, `pop_next` sentinel’dan oldingi elementlarni ketma-ket qaytaradi; guard destruktorida sentinel olib tashlanadi. Bo‘shatish davomida callback’lar faqat `push_back` yoki `remove`ni chaqirishi mumkin, yangi elementlar sentinel’dan keyin joylashadi va joriy aylanishni uzaytirmaydi.

### Jarayondagi slotlar

`SlotState` `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` va `OrphanNotif` qiymatlaridan iborat.

`InFlightSlot` qat’iy 64 bayt bo‘lib, holat va orphan belgisi bir baytga sig‘dirilgan.

- `new`: belgilangan generatsiya qiymatiga ega bo‘sh slot yaratadi.
- `arm`: slot bo‘sh holatdan `Submitted` holatiga o‘tadi, operatsiya turi va yordamchi belgilarni yozadi.
- `register_waker` / `complete` / `complete_notif`: uyg‘otuvchini ro‘yxatdan o‘tkazadi va yakunlanishni qo‘llaydi; ikki bosqichli operatsiya avval `PendingNotif` holatiga o‘tadi, ikkinchi bosqich yakunlangach uyg‘otiladi.
- `take_result`: yakunlangach natija kodi va yakunlanish bayroqlarini oladi.
- `abandon`: vazifa tashlab yuborilganda yukni topshiradi; hajmi 24 baytdan va tekislanishi 8 baytdan oshmaydigan yuklar inline saqlanadi, qolganlari boksga solinadi, destruksiya faqat yakunlanish kelganda bajariladi, `true` qaytishi slotni darhol bo‘shatish mumkinligini bildiradi.
- `abandon_keep_ctx`: OS yadrosi hali kontekst qoplama tuzilmasini ushlab turgan bo‘lsa, faqat holatni o‘zgartiradi, yuk yozilmaydi.
- `reset_free`: slotni tozalaydi va generatsiya qiymatini oshiradi; generatsiya qiymatlari tugaganda slotni qayta ishlatib bo‘lmasligini xabar qiladi.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: holat, belgilar va generatsiya qiymatini o‘qiydi.
- `ctx_raw_ptr` / `raw_ctx_ptr`: kontekstning xom manzilini oladi; `gen_raw` / `is_free_raw` referensiya hosil qilmasdan generatsiya qiymati va bo‘sh holatni o‘qiydi.

`SlotCtx` 32 baytli union bo‘lib, 0-ofseti slot manzili bilan ustma-ust tushadi.

- `empty` / `is_inline`: bo‘sh kontekst yaratadi va yukni inline joylashtirish mumkinligini aniqlaydi.
- `raw_ptr`: platformaga topshiriladigan xom 32 baytli ko‘rinish.
- `store_orphan` / `drop_orphan`: orphan yukni yozadi va destruktorni o‘rnatadi yoki uni egalik qiluvchi protsessor yadrosida bo‘shatadi.

`SlotKey` `idx` va `r#gen`dan tashkil topgan, `encode` / `decode` 64 bitli so‘z va kalit orasida o‘giradi. `CompleteAction` `None`, `Wake` va `ReleaseSlot` qiymatlaridan iborat.

### Sahifalangan slab

`PagedSlab` har biri 64 ta jarayondagi slotga ega 4 KB sahifalar orqali boshqaradi, `SLOT_PER_PAGE` har bir sahifadagi slotlar soni, `Page` esa sahifa maketi turi bo‘lib, kompilyatsiya vaqtida uning hajmi 4096 bayt va tekislanishi 4096 ekanligi assert qilinadi.

- `new` / `with_min_keep_page`: jadval yaratadi va saqlab qolinadigan minimal sahifalar sonini belgilaydi.
- `alloc` / `free`: tayyorlangan slot ajratib kalit qaytaradi yoki uni kalit bo‘yicha bo‘shatadi; generatsiya qiymatlari tugagan slot foydalanishdan chiqariladi va bo‘sh bit xaritaga qaytmaydi.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: kalit bo‘yicha xom ko‘rsatkich, ulashilgan yoki eksklyuziv ko‘rinishni oladi; eskirgan kalit `None` qaytaradi.
- `reclaim_idle`: monoton nanosekund soatini qabul qiladi, EWMA maqsadiga ko‘ra butunlay bo‘sh sahifalarni bo‘shatadi va ularning sonini qaytaradi.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: faol slotlar soni, faol sahifalar soni, band baytlar va yangi sahifa generatsiyasining boshlanish nuqtasi.

### Tayyorlik jadvali

`ReadyTable` diskriptor holatini 64 slotli segmentlarda saqlaydi, `READY_PER_SEG` har bir segmentdagi slotlar sonidir.

- `new` / `with_min_keep_seg`: jadval yaratadi va saqlab qolinadigan minimal segmentlar sonini belgilaydi.
- `register` / `unregister`: diskriptorni ro‘yxatdan o‘tkazib `ReadyKey` qaytaradi yoki kalit bo‘yicha ro‘yxatdan chiqarib generatsiya qiymatini oshiradi; eng yaqinda bo‘shatilgan slot birinchi bo‘lib beriladi, qolgan hollarda eng kichik bo‘sh slot olinadi.
- `mark_ready`: tayyorlik bitlari va o‘qish mumkin bo‘lgan baytlar ko‘rsatmasini birlashtiradi, o‘qish va yozish tomonlarida uyg‘otilgan uyg‘otuvchilarni qaytaradi.
- `take_rd_hint` / `peek_rd_hint`: o‘qish mumkin bo‘lgan baytlar ko‘rsatmasini oladi yoki o‘qiydi, eskirgan kalit `None` qaytaradi.
- `poll_read` / `poll_write`: tayyor bo‘lsa keshlangan niqobni qaytaradi, aks holda joriy uyg‘otuvchini ro‘yxatdan o‘tkazib `Pending` qaytaradi; eskirgan kalit `Ready(None)` qaytaradi.
- `clear_ready`: ko‘rsatilgan tayyorlik bitini olib tashlaydi; o‘qish mumkinligi biti tozalanganda bayt ko‘rsatmasi ham tashlab yuboriladi.
- `reclaim_idle`: butunlay bo‘sh segmentlarni bo‘shatadi va ularning sonini qaytaradi, foydalanishdan chiqarilgan slotlari bor segmentlar saqlanadi.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: xom ko‘rsatkich va faollik statistikasi.

`ReadyMask` yopiq 4 bitlik to‘plamdir (`u8`da saqlanadi), `EMPTY`, `READ`, `WRITE`, `EOF` va `ERR` qat’iy bitlardir; `from_raw` noma’lum bitlarni tashlab yuboradi, `raw`, `is_empty`, `has`, `has_any`, `union` va `without` bit amallarini taqdim etadi, shuningdek `BitOr`, `BitOrAssign` va `BitAnd` amalga oshiriladi.

`ReadyKey` `idx` va `r#gen`dan tashkil topgan, `encode` / `decode` 64 bitli so‘z va kalit orasida o‘giradi. Generatsiya qiymati `GEN_MAX`dan (2³¹ − 1) oshmaydi, chegaraga yetgan slot foydalanishdan chiqarilgach qayta berilmaydi. `ReadySlot` `new`, `r#gen`, `rd_hint` va `ready_mask`ni taqdim etadi.
