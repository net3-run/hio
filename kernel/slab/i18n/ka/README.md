[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio-ის runtime-ის დაბალმეხსიერებიანი საბაზისო ფენა, რომელიც ერთბირთვიანი მოვლენათა ციკლისთვის გვაწვდის სამ სტრუქტურას: ინტრუზიულ ლოდინის ჯაჭვს, გვერდებრივად მართულ მიმდინარე სლოტებსა და ცხრილს, რომელიც ქეშირებს დესკრიპტორების მზადყოფნის მდგომარეობას.

დასრულებაზე დაფუძნებული სისტემური გამოძახებები დაბრუნებამდე ინარჩუნებს ბუფერებსა და პლატფორმის სტრუქტურებს, თუმცა ამოცანა შეიძლება მანამდე გაუქმდეს; დამგეგმავმა ასევე უნდა დაცალოს გამაღვიძებლები FIFO თანმიმდევრობით და ბირთვის მიერ მხოლოდ ერთხელ მოხსენებული კიდური მოვლენები მომხმარებლის მხარეს დატოვოს. სამივე სტრუქტურა მხოლოდ ერთ ბირთვს ეკუთვნის და ნაკადებს შორის არ იზიარება.

## მთავარი მახასიათებლები

- ინტრუზიული ლოდინის ჯაჭვი: `LinkNode` იკავებს 16 ბაიტს და განისაზღვრება წინა/უკანა მაჩვენებლებითა და ფიქსირებული ოფსეტით; სია არ ფლობს ელემენტებს, `DrainGuard` სენტინელის გამოყენებით ახორციელებს რეენტრანტულად უსაფრთხო FIFO დაცლას, ხოლო callback-ს შეუძლია სენტინელის შემდეგ რიგში დამატება გააგრძელოს.
- მიმდინარე სლოტი: `InFlightSlot` ზუსტად 64 ბაიტია, `SlotCtx` ოფსეტ 0-ზე მდებარეობს, პლატფორმის გადაფარვის სტრუქტურას კი სლოტის მისამართი უშუალოდ ბირთვისთვის გადაცემა შეუძლია.
- ობოლი payload: გაუქმებისას payload, რომლის ზომა არ აღემატება 24 ბაიტს და გასწორება — 8 ბაიტს, ინახება inline, დანარჩენი payload-ები იკრიბება ყუთში; ორივე მხოლოდ დასრულების მოსვლისას თავისუფლდება, დესტრუქტორი კი რჩება მფლობელ ბირთვზე.
- გვერდებრივი დაფა: თითოეული გვერდი 4KB-ია და იტევს 64 სლოტს; ორდონიანი `u64` ბიტმაპი თითო `trailing_zeros`-ის გამოყენებით პოულობს თავისუფალ გვერდსა და თავისუფალ სლოტს.
- ადაპტური გათავისუფლება: `PagedSlab::reclaim_idle` მთელი რიცხვის EWMA-ით აფასებს აქტიური სლოტების რაოდენობას და ათავისუფლებს მხოლოდ ისეთ გვერდებს, რომელთა მასკაც სრულად სავსეა.
- ABA-ს დაცვა: გათავისუფლებული გვერდის მაქსიმალური თაობის ნომერი ზრდის მონოტონურ `gen_floor`-ს, ახალი გვერდები იწყება უფრო მაღალი თაობის ნომრიდან, ხოლო დაგვიანებული დასრულება ვერ მოხვდება ხელახლა გამოყენებულ სლოტში.
- მზადყოფნის ქეში: `ReadySlot` არ აღემატება 48 ბაიტს, ინახავს `ReadyMask`-ს, წაკითხვადი ბაიტების რაოდენობას და წაკითხვისა და ჩაწერის ორივე მხარის გამაღვიძებლებს; სეგმენტის გათავისუფლება ასევე მოითხოვს სლოტების სრულად ცარიელობას.
- ერთი შედარებით სიცოცხლისუნარიანობის განსაზღვრა: სლოტი თაობის ნომერს უცვლელად ათავსებს 64-ბიტიანი სიტყვის დაბალ 32 ბიტში, ხოლო უმაღლესი ბიტი თავისუფალი დროშისთვის რჩება დათმობილი; `GEN_MAX`-ზე მეტი კლავიშები წინასწარ უარყოფილია, ერთი შედარებით განისაზღვრება სიცოცხლისუნარიანობა, თავისუფალი სლოტები, პენსიაზე გასული სლოტები და ცარიელი დირექტორიის ჩანაწერები არცერთ კლავიშს არ ემთხვევა, ამიტომ დაგვიანებული მოვლენები და გაყალბებული კლავიშები ვერ აღწევენ.
- უახლესი სლოტის ქეში: უახლესად გაცემული ან გათავისუფლებული სლოტი მისამართსა და კლავიშთან ერთად რჩება ცხრილში; მისი რეგისტრაცია და დერეგისტრაცია არ კითხულობს დირექტორიას და არ ეხება ბიტმაპს; კავშირის დახურვისას მოხვედრა ხდება ზუსტად იმ ქეშის ხაზზე, რომელიც კავშირის მიღებისას წინასწარ გახურდა.
- გარე დამოკიდებულებების გარეშე: გამოიყენება მხოლოდ სტანდარტული ბიბლიოთეკა და `hio_trait`-ის განლაგების დამადასტურებელი ასერტები, არ შემოდის ლოკები, ატომიკები ან ბირთვებს შორის საზიარო ტიპები.
- კომპილაციის დროს განლაგება: ძირითადი სტრუქტურების ბაიტური ზომა და გასწორება ფიქსირდება `assert_size!`-ითა და `assert_align!`-ით.

## ფაილების სტრუქტურა

- `src/lib.rs`: მოდულების ექსპორტი; საჯარო ტიპები იმპორტირდება crate-ის ძირიდან.
- `src/list.rs`: `LinkNode`, `IntrusiveList` და `DrainGuard`.
- `src/slot.rs`: 64-ბაიტიანი `InFlightSlot`, თაობის კლავიში და ობოლი payload-ის კონტექსტი.
- `src/paged.rs`: 4KB გვერდები, ორდონიანი ბიტმაპი და გვერდების დონეზე გათავისუფლება.
- `src/ready.rs`: 48 ბაიტში მოქცეული მზადყოფნის სლოტები, სეგმენტების დირექტორია და მზადყოფნის ქეში.
- `examples/slab_basic.rs`: სრულად გაშვებადი დემონსტრაცია.

## გამოყენება და ინტერფეისი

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

სრული დემონსტრაცია იხილეთ [examples/slab_basic.rs](../../examples/slab_basic.rs).

## ინტერფეისი

### ინტრუზიული დაკავშირებული სია

`LinkTarget` მიუთითებს ჩაშენებული `LinkNode`-ის ბაიტურ ოფსეტს `NODE_OFFSET`; მნიშვნელობა სიაში ჩართვის შემდეგ უნდა ინარჩუნებდეს ფიქსირებულ მისამართს; დემონსტრაციაში ეს მიიღწევა `Box`-ისა და pin-ის მეშვეობით.

`IntrusiveList<T>` არ ფლობს ელემენტებს და მხოლოდ კვანძების მაჩვენებლებს ცვლის.

- `new` / `is_empty`: ცარიელი სიის შექმნა და სიცარიელის შემოწმება.
- `push_back` / `push_front`: სიის კუდში ან თავში ჩასმა; გამომძახებელი უზრუნველყოფს, რომ სამიზნე ფიქსირებულია და არ არის ჩართული სხვა სიაში.
- `peek_front` / `peek_back`: პირველი და ბოლო სამიზნის წაკითხვა სიიდან მოხსნის გარეშე.
- `pop_front` / `pop_back`: სიიდან მოხსნა და სამიზნის დაბრუნება.
- `remove`: მითითებული სამიზნის მუდმივ დროში მოხსნა; თუ ის სიაში არ არის, აბრუნებს `false`-ს.
- `detach_all`: მთელი სიის მუდმივ დროში გატანა, ხოლო საწყისი სია ცარიელდება.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: სენტინელი სიის კუდში აღნიშნავს მიმდინარე დაცლის საზღვარს; ამოიღება მხოლოდ სენტინელამდე მყოფი ელემენტები.

`DrainGuard::new` სიის კუდზე ამაგრებს სენტინელს, `pop_next` თანმიმდევრულად აბრუნებს სენტინელამდე მყოფ ელემენტებს; guard-ის დესტრუქციისას სენტინელი მოიხსნება. დაცლის დროს callback-ს მხოლოდ `push_back` ან `remove` შეუძლია; ახალი ელემენტები სენტინელის შემდეგ ხვდებიან და ამ რაუნდს არ ახანგრძლივებენ.

### მიმდინარე სლოტები

`SlotState` არის `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` და `OrphanNotif`.

`InFlightSlot` ფიქსირებული 64 ბაიტია; მდგომარეობა და ობოლი დროშა ერთ ბაიტშია მოთავსებული.

- `new`: ქმნის მითითებული თაობის ნომრის თავისუფალ სლოტს.
- `arm`: სლოტი თავისუფალი მდგომარეობიდან გადადის `Submitted`-ში; იწერება ოპერაციის ტიპი და დამხმარე დროშები.
- `register_waker` / `complete` / `complete_notif`: გამაღვიძებლის რეგისტრაცია, დასრულების გამოყენება; ორფაზიანი ოპერაცია ჯერ გადადის `PendingNotif`-ში, ხოლო მეორე ფაზის დასრულების შემდეგ ხდება გამოღვიძება.
- `take_result`: დასრულების შემდეგ იღებს შედეგის კოდს და დასრულების დროშას.
- `abandon`: ამოცანის მიტოვებისას payload-ს გადასცემს; payload, რომლის ზომა არ აღემატება 24 ბაიტს და გასწორება — 8 ბაიტს, ინახება inline, დანარჩენი ყუთში; დესტრუქცია ხდება მხოლოდ დასრულების მოსვლისას; `true`-ის დაბრუნება ნიშნავს, რომ სლოტი შეიძლება დაუყოვნებლივ გათავისუფლდეს.
- `abandon_keep_ctx`: როცა ბირთვი ჯერ კიდევ ფლობს კონტექსტის გადაფარვის სტრუქტურას, იცვლება მხოლოდ მდგომარეობა და payload არ იწერება.
- `reset_free`: ასუფთავებს სლოტს და ზრდის თაობის ნომერს; თაობის ნომრის ამოწურვისას აცნობებს, რომ ხელახლა გამოყენება შეუძლებელია.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: მდგომარეობის, ნიშნებისა და თაობის ნომრის წაკითხვა.
- `ctx_raw_ptr` / `raw_ctx_ptr`: კონტექსტის ნედლი მისამართის მიღება; `gen_raw` / `is_free_raw` კითხულობს თაობის ნომერსა და თავისუფალი მდგომარეობას მითითების (reference) შექმნის გარეშე.

`SlotCtx` არის 32-ბაიტიანი union; ოფსეტ 0-ზე ის ემთხვევა სლოტის მისამართს.

- `empty` / `is_inline`: ცარიელი კონტექსტის შექმნა და იმის დადგენა, შეიძლება თუ არა payload-ის inline განთავსება.
- `raw_ptr`: პლატფორმისთვის გადასაცემი ნედლი 32-ბაიტიანი ხედი.
- `store_orphan` / `drop_orphan`: ობოლი payload-ის ჩაწერა და დესტრუქტორის დაყენება, ან მფლობელ ბირთვზე გათავისუფლება.

`SlotKey` შედგება `idx`-ისა და `r#gen`-ისგან; `encode` / `decode` გარდაქმნის 64-ბიტიან სიტყვასა და კლავიშს შორის. `CompleteAction` არის `None`, `Wake` და `ReleaseSlot`.

### გვერდებრივი დაფა

`PagedSlab` 4KB-იანი გვერდებით მართავს 64 მიმდინარე სლოტს; `SLOT_PER_PAGE` არის სლოტების რაოდენობა ერთ გვერდზე; `Page` არის გვერდის განლაგების ტიპი; კომპილაციის დროს ასერტით დადასტურებულია, რომ ის 4096 ბაიტია და 4096-ზეა გასწორებული.

- `new` / `with_min_keep_page`: ცხრილის შექმნა და მინიმუმ შესანარჩუნებელი გვერდების რაოდენობის დაყენება.
- `alloc` / `free`: გამოყოფს უკვე ჩატვირთულ სლოტს და აბრუნებს კლავიშს, ან კლავიშით ათავისუფლებს; თაობის ნომრის ამოწურვის სლოტები პენსიაზე გადიან და აღარ ბრუნდებიან თავისუფალ ბიტმაპში.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: კლავიშით იღებს ნედლ მაჩვენებელს, საზიარო ხედს ან ექსკლუზიურ ხედს; ვადაგასული კლავიშის შემთხვევაში აბრუნებს `None`-ს.
- `reclaim_idle`: იღებს მონოტონურ ნანოწამიან საათს, EWMA-ს სამიზნის მიხედვით ათავისუფლებს მთლიანად ცარიელ გვერდებს და აბრუნებს გვერდების რაოდენობას.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: აქტიური სლოტების რაოდენობა, აქტიური გვერდების რაოდენობა, დაკავებული ბაიტები და ახალი გვერდის თაობის ნომრის საწყისი.

### მზადყოფნის ცხრილი

`ReadyTable` დესკრიპტორების მდგომარეობას ინახავს 64 სლოტიან სეგმენტებად; `READY_PER_SEG` არის სლოტების რაოდენობა ერთ სეგმენტზე.

- `new` / `with_min_keep_seg`: ცხრილის შექმნა და მინიმუმ შესანარჩუნებელი სეგმენტების რაოდენობის დაყენება.
- `register` / `unregister`: დესკრიპტორის რეგისტრაცია და `ReadyKey`-ის დაბრუნება, ან კლავიშით დერეგისტრაცია და თაობის ნომრის წინსვლა; უახლესად გათავისუფლებული სლოტი პირველად გაიცემა, დანარჩენებისთვის კი აიღება ყველაზე დაბალი თავისუფალი სლოტი.
- `mark_ready`: აერთიანებს მზადყოფნის ბიტებსა და წაკითხვადი ბაიტების მინიშნებას, აბრუნებს წაკითხვისა და ჩაწერის ორივე მხარის გაღვიძებულ გამაღვიძებლებს.
- `take_rd_hint` / `peek_rd_hint`: წაკითხვადი ბაიტების მინიშნების აღება ან წაკითხვა; ვადაგასული კლავიშის შემთხვევაში აბრუნებს `None`-ს.
- `poll_read` / `poll_write`: თუ უკვე მზადაა, აბრუნებს ქეშირებულ მასკას, წინააღმდეგ შემთხვევაში არეგისტრირებს მიმდინარე გამაღვიძებელს და აბრუნებს `Pending`-ს; ვადაგასული კლავიშის შემთხვევაში აბრუნებს `Ready(None)`-ს.
- `clear_ready`: შლის მითითებულ მზადყოფნის ბიტს; წაკითხვადობის ბიტის გასუფთავებისას ერთდროულად იშლება ბაიტების მინიშნებაც.
- `reclaim_idle`: ათავისუფლებს მთლიანად ცარიელ სეგმენტებს და აბრუნებს სეგმენტების რაოდენობას; პენსიაზე გასული სლოტების შემცველი სეგმენტები ნარჩუნდება.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: ნედლი მაჩვენებელი და აქტივობის სტატისტიკა.

`ReadyMask` არის დახურული 4-ბიტიანი სიმრავლე (`u8`-ში შენახული), `EMPTY`, `READ`, `WRITE`, `EOF` და `ERR` ფიქსირებული ბიტებია; `from_raw` უგულებელყოფს უცნობ ბიტებს, ხოლო `raw`, `is_empty`, `has`, `has_any`, `union` და `without` უზრუნველყოფს ბიტურ ოპერაციებს; დამატებით დანერგილია `BitOr`, `BitOrAssign` და `BitAnd`.

`ReadyKey` შედგება `idx`-ისა და `r#gen`-ისგან; `encode` / `decode` გარდაქმნის 64-ბიტიან სიტყვასა და კლავიშს შორის. თაობის ნომერი არ აღემატება `GEN_MAX`-ს (2³¹ − 1); ჭერს მიღწეული სლოტები პენსიაზე გადიან და აღარ გაიცემა. `ReadySlot` უზრუნველყოფს `new`, `r#gen`, `rd_hint` და `ready_mask`.
