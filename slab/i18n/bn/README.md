[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio রানটাইমের নিম্ন-মেমরি বেস লেয়ার, যা সিংগেল-কর ইভেন্ট লুপের জন্য তিনটি স্ট্রাকচার সরবরাহ করে: অনুপ্রবেশশীল ওয়েট চেইন, পেজ-প্রয়োজনীয় ইন-ফ্লাইট স্ল็อট, এবং ডেস্ক্রিপটরের রেডি-অবস্থা ক্যাশ করার একটি টেবিল।

কমপ্লিটিশন-সংক্রান্ত সিস্টেম কোল ফেরানোর আগে বফার ও প্ল্যাটফর্ম স্ট্রাকচার ধরে রাখে, কিন্তু টাস্ক আগেই ক্যান্সেল হতে পারে; স্কেডুলারকে আগে আসা আগে পাওয়া (FIFO) ক্রমে ওয়েকার ড্রেন করতে হয়, এবং কেনল কেবল একবার রিপোর্ট করা সীমান্ত ইভেন্ট ব্যবহারকারী পার্শ্বে রাখতে হয়। তিনটি স্ট্রাকচারই কেবল একটি করের অন্তর্গত, ড্রেসের মধ্যে ভাগ করা হয় না।

## কেন্দ্রীয় বৈশিষ্ট্য

- অনুপ্রবেশশীল ওয়েট চেইন: `LinkNode` ১৬ বাইট জুড়ে, সামনে-পেছনের পয়েন্টার ও স্থির অফসেট দ্বারা নির্ণিত; লিংকেড লিস্ট অঙ্গ ধরে রাখে না, `DrainGuard` সেন্টিনেল ব্যবহার করে পুনরাবৃত্তি-নিরাপদ FIFO ড্রেনিং বাস্তবায়ন করে, কলব্যাক সেন্টিনেলের পরেও আবার এনকুইউ করতে পারে।
- ইন-ফ্লাইট স্ল็อট: `InFlightSlot` ঠিক ৬৪ বাইট, `SlotCtx` অফসেট ০-তে অবস্থিত, প্ল্যাটফর্ম অবরিং স্ট্রাকচার স্ল็อট অ্যাড্রেসটি সরাসরি কেনলের কাছে দিতে পারে।
- অর্ফান পেলো: ক্যান্সেলের সময় আকার ২৪ বাইটের বেশি না এবং অ্যালাইনমেন্ট ৮ বাইটের বেশি না বাড়া পেলো ইনলাইনে রাখা হয়, অবশিষ্ট পেলো বক্সড করা হয়; উভয়ই কমপ্লিটিশন আসা মাত্রই মুক্ত করা হয়, ডিস্ট্রাক্টর এখনও মালিক করে থাকে।
- পেজ করা স্ল্যাব: প্রতিটি পেজ 4KB, ৬৪টি স্ল็อট ধরে, দুই-স্তরের `u64` বিটম্যাপ প্রত্যেকটি একবার `trailing_zeros` ব্যবহার করে খালি পেজ ও খালি স্ল็อট খোঁজে।
- অ্যাডাপটিভ পুনরুদ্ধার: `PagedSlab::reclaim_idle` ইন্টিজার EWMA ব্যবহার করে সক্রিয় স্ল็อটের সংখ্যা অনুমান করে, শুধু যেসব পাতার মাস্ক সম্পূর্ণ উহুন তাদের মুক্ত করে।
- ABA রোধ: পুনরুদ্ধারকৃত পাতার সর্বোচ্চ জন্মান্ত মোনোটনিক `gen_floor` উন্নত করে, নতুন পাতা ঊর্ধ্বতন জন্মান্ত থেকে শুরু করে, বিলম্বিত কমপ্লিটিশন পুনর্ব্যবহারযোগ্য স্ল็อট ধরতে পারে না।
- রেডি ক্যাশ: `ReadySlot` ৪৮ বাইটের বেশি নয়, সংরক্ষণ করে `ReadyMask`、খোলা যায় এমন বাইট সংখ্যা এবং রিড, রাইট উভয় পার্শ্বের ওয়েকার; সেগমেন্ট পুনরুদ্ধারও স্ল็อট সম্পূর্ণ খালি থাকা আবশ্যক করে।
- একবার তুলনায় অস্তিত্ব নির্ণয়: স্ল็อট জন্মান্ত অপরিবর্তিত ৬৪-বিট শব্দের নিচের ৩২ বিটে রাখে, সর্বোচ্চ বিট খালি চিহ্ন হিসেবে রেখে; `GEN_MAX` অতিক্রম করা কী আগে থেকেই প্রত্যাখ্যান করা হয়, একটি তুলনায়ই অস্তিত্ব নির্ধারণ করা যায়, খালি স্ল็อট, বিলোপপ্রাপ্ত স্ল็อট ও খালি ডিরেক্টরি পদ কোনো কী হিসেবেই মেলে না, বিলম্বিত ইভেন্ট ও জাল কী ভেতর আসতে পারে না।
- সর্বনিকটত স্ল็อট ক্যাশ: সম্প্রতি প্রদান বা মুক্ত করা স্ল็อটটি অ্যাড্রেস ও কী সহ টেবিলের মধ্যে থেকে যায়, এর রেজিস্ট্রেশন ও নিবন্ধন হটা ডিরেক্টরি না পড়ে, বিটম্যাপ না ছুঁতে; কানেকশন বন্ধ করার সময় যে ক্যাশ লাইন হিট হয়, সেটি ঠিক কানেকশন গ্রহণের সময় ওয়ার্ম করা ক্যাশ লাইন।
- কোনো বাইনারি নির্ভরতা নেই: শুধু স্ট্যান্ডার্ড লাইব্রেরি ও `hio_trait`-এর লেআוץ অ্যাসার্শন ব্যবহার করে, লক, অ্যাটমিক বা কর অতিক্রম ভাগ করা টাইপ আনা হয় না।
- কম্পাইল-সময় লেআוץ: গুরুত্বপূর্ণ স্ট্রাকচার `assert_size!` ও `assert_align!` দ্বারা বাইট আকার ও অ্যালাইনমেন্ট স্থির করা হয়।

## ফাইল লেআוץ

- `src/lib.rs`: মডিউল এক্সপোর্ট, পাবলিক টাইপগুলি সকলেই crate রিড থেকে ইম্পোর্ট করা হয়।
- `src/list.rs`: `LinkNode`、`IntrusiveList` ও `DrainGuard`।
- `src/slot.rs`: ৬৪ বাইটের `InFlightSlot`、জন্মান্ত কী ও অর্ফান পেলো কন্টেক্স্ট।
- `src/paged.rs`: 4KB পেজ, দুই-স্তরের বিটম্যাপ ও পেজ-স্তরের পুনরুদ্ধার।
- `src/ready.rs`: ৪৮ বাইটের মধ্যে রেডি স্ল็อট, সেগমেন্ট ডিরেক্টরি ও রেডি ক্যাশ।
- `examples/slab_basic.rs`: পূর্ণ চালানোযোগ্য ডেমো।

## ব্যবহার ও ইন্টাফেস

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

পূর্ণ ডেমো দেখুন [examples/slab_basic.rs](../../examples/slab_basic.rs)।

## ইন্টাফেস

### অনুপ্রবেশশীল লিংকেড লিস্ট

`LinkTarget` এমবেড করা `LinkNode`-এর বাইট অফসেট `NODE_OFFSET` নির্দেশ করে; একবার একটি মান চেইনে পড়লে সেটি স্থির অ্যাড্রেস ধরে রাখা আবশ্যক, ডেমো `Box` ও pin ব্যবহার করে এটি করে।

`IntrusiveList<T>` অঙ্গের মালিকানা রাখে না, শুধু নোড পয়েন্টার পরিবর্তন করে।

- `new` / `is_empty`: খালি চেইন তৈরি ও খালিত্ব যাচাই।
- `push_back` / `push_front`: পাঁজরে বা মাথায় চেইনে পড়া, কলার নিশ্চিত করে যে টার্গেট স্থির এবং অন্য কোনো চেইনে পড়া নেই।
- `peek_front` / `peek_back`: চেইন না ছিঁড়ে সর্বপ্রথম ও সর্বশেষ টার্গেট পড়া।
- `pop_front` / `pop_back`: চেইন থেকে তুলে টার্গেট ফেরানো।
- `remove`: স্থির সময়ে নির্দিষ্ট টার্গেট অপসারণ, চেইনে না থাকলে `false` ফেরায়।
- `detach_all`: স্থির সময়ে পুরো চেইন তুলে নেওয়া, মূল চেইন খালি করা হয়।
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: সেন্টিনেল চেইনের পাঁজরে এ দফার ড্রেন সীমা চিহ্নিত করে, শুধু সেন্টিনেলের আগের অঙ্গ তুলে নেয়।

`DrainGuard::new` চেইনের পাঁজরে সেন্টিনেল সংযুক্ত করে, `pop_next` ক্রমানুসারে সেন্টিনেলের আগের অঙ্গ ফেরায়; গার্ড ডিস্ট্রাক্ট হলে সেন্টিনেল অপসারণ করে। ড্রেনিং-কালে কলব্যাক শুধু `push_back` বা `remove` করতে পারে, নতুন অঙ্গ সেন্টিনেলের পরে পড়ে, এ দফা বাড়ে না।

### ইন-ফ্লাইট স্ল็อট

`SlotState` হলো `Free`、`Submitted`、`Waiting`、`PendingNotif`、`Completed`、`Orphan` ও `OrphanNotif`।

`InFlightSlot` স্থির ৬৪ বাইট, অবস্থা ও অর্ফান চিহ্ন একই বাইটে সংক্ষেপে রাখা হয়।

- `new`: নির্দিষ্ট জন্মান্তের খালি স্ল็อট তৈরি করা।
- `arm`: স্ল็อট খালি থেকে `Submitted` অবস্থায় প্রবেশ করে, অপারেশন টাইপ ও সহায়ক চিহ্ন রেকর্ড করে।
- `register_waker` / `complete` / `complete_notif`: ওয়েকার রেজিস্ট্রেশন, কমপ্লিটিশন প্রয়োগ; দুই-স্তরের অপারেশন প্রথমে `PendingNotif`-তে প্রবেশ করে, দ্বিতীয় স্তরের কমপ্লিটিশন তারপর ওয়েক করে।
- `take_result`: কমপ্লিটিশন হবার পর রিজাল্ট কোড ও কমপ্লিটিশন চিহ্ন বের করে।
- `abandon`: টাস্ক ফেল দেওয়া হলে পেলো হস্তান্তর; আকার ২৪ বাইটের বেশি না এবং অ্যালাইনমেন্ট ৮ বাইটের বেশি না বাড়া পেলো ইনলাইনে রাখা হয়, অবশিষ্ট বক্সড করা হয়, কমপ্লিটিশন আসা মাত্রই ডিস্ট্রাক্ট করা হয়, `true` ফেরানোর অর্থ হলো স্ল็อটটি তাৎক্ষণিকভাবে মুক্ত করা যায়।
- `abandon_keep_ctx`: কেনল কন্টেক্স্ট অবরিং স্ট্রাকচার ধরে রাখাকালীন শুধু অবস্থা পরিবর্তন, পেলো লেখা হয় না।
- `reset_free`: স্ল็อট খালি করে জন্মান্ত এগিয়ে নেওয়া; জন্মান্ত ফুরিয়ে গেলে পুনর্ব্যবহারযোগ্য না বলে রিপোর্ট করে।
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: অবস্থা, চিহ্ন ও জন্মান্ত পড়া।
- `ctx_raw_ptr` / `raw_ctx_ptr`: কন্টেক্স্টের রিদম অ্যাড্রেস পাওয়া; `gen_raw` / `is_free_raw` রিফারেন্স তৈরি না করে জন্মান্ত ও খালি অবস্থা পড়ে।

`SlotCtx` একটি ৩২-বাইট ইউনিয়ন, অফসেট ০ স্ল็อট অ্যাড্রেসের সাথে মিলে যায়।

- `empty` / `is_inline`: খালি কন্টেক্স্ট তৈরি, পেলো ইনলাইন করা যায় কি না নির্ণয়।
- `raw_ptr`: প্ল্যাটফর্মের কাছে দেওয়া রিদম ৩২-বাইট ভিউ।
- `store_orphan` / `drop_orphan`: অর্ফান পেলো লেখা ও ডিস্ট্রাক্টর স্থাপন, অথবা মালিক করে মুক্ত করা।

`SlotKey` দ্বারা `idx` ও `r#gen` গঠিত, `encode` / `decode` ৬৪-বিট শব্দ ও কীর মধ্যে রূপান্তর করে। `CompleteAction` হলো `None`、`Wake` ও `ReleaseSlot`।

### পেজ করা স্ল্যাব

`PagedSlab` 4KB পেজ দিয়ে ৬৪টি ইন-ফ্লাইট স্ল็อট পরিচালনা করে, `SLOT_PER_PAGE` হলো প্রতি পেজ স্ল็อট সংখ্যা, `Page` হলো পেজ লেআוץ টাইপ, কম্পাইল-সময়ে ৪০৯৬ বাইট ও 4096 অ্যালাইনমেন্ট অ্যাসার্ট করা হয়।

- `new` / `with_min_keep_page`: টেবিল তৈরি, এবং অবশ্য ধরে রাখার ন্যূনতম পেজ সংখ্যা নির্ধারণ।
- `alloc` / `free`: লোড করা স্ল็อট বরাদ্দ করে কী ফেরানো, অথবা কী দিয়ে মুক্ত করা; জন্মান্ত ফুরিয়ে যাওয়া স্ল็อট বিলোপপ্রাপ্ত হয়, আর খালি বিটম্যাপে ফিরে যায় না।
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: কী দিয়ে রিদম পয়েন্টার, শেয়ার্ড ভিউ বা এক্সক্লুসিভ ভিউ পাওয়া; প্রায়শিত কী `None` ফেরায়।
- `reclaim_idle`: মোনোটনিক ন্যানোসেকেন্ড ক্লক গ্রহণ করে, EWMA লক্ষ্য অনুসারে সম্পূর্ণ খালি পাতা মুক্ত করে এবং পেজ সংখ্যা ফেরায়।
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: সক্রিয় স্ল็อট সংখ্যা, সক্রিয় পেজ সংখ্যা, অধিকৃত বাইট ও নতুন পেজের জন্মান্ত শুরু।

### রেডি টেবিল

`ReadyTable` ৬৪-স্ল็อট সেগমেন্ট দিয়ে ডেস্ক্রিপটর অবস্থা সংরক্ষণ করে, `READY_PER_SEG` হলো প্রতি সেগমেন্ট স্ল็อট সংখ্যা।

- `new` / `with_min_keep_seg`: টেবিল তৈরি, এবং অবশ্য ধরে রাখার ন্যূনতম সেগমেন্ট সংখ্যা নির্ধারণ।
- `register` / `unregister`: ডেস্ক্রিপটর রেজিস্ট্র করে `ReadyKey` ফেরানো, অথবা কী দিয়ে নিবন্ধন হটিয়ে জন্মান্ত এগিয়ে নেওয়া; সর্বনিকটত মুক্ত স্ল็อট অগ্রাধিকার পায় প্রদানে, অবশিষ্ট ঘটনায় সর্বনিম্ন খালি স্ল็อট নেওয়া হয়।
- `mark_ready`: রেডি বিট ও খোলা যায় এমন বাইট সূচনা সংযোগ করে, রিড, রাইট উভয় পার্শ্বে ওয়েক করা ওয়েকার ফেরায়।
- `take_rd_hint` / `peek_rd_hint`: খোলা যায় এমন বাইট সূচনা তুলে নেওয়া বা পড়া, প্রায়শিত কী `None` ফেরায়।
- `poll_read` / `poll_write`: রেডি হলে ক্যাশ করা মাস্ক ফেরায়, না হলে বর্তমান ওয়েকার রেজিস্ট্র করে `Pending` ফেরায়; প্রায়শিত কী `Ready(None)` ফেরায়।
- `clear_ready`: নির্দিষ্ট রেডি বিট অপসারণ; রিডেবল বিট মুক্ত করলে বাইট সূচনাও উগড় দেওয়া হয়।
- `reclaim_idle`: সম্পূর্ণ খালি সেগমেন্ট মুক্ত করে সেগমেন্ট সংখ্যা ফেরায়, বিলোপপ্রাপ্ত স্ল็อট থাকা সেগমেন্ট ধরে রাখা হয়।
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: রিদম পয়েন্টার ও সক্রিয় পরিসংখ্যান।

`ReadyMask` একটি ঔপ্যাদ ৪-বিট সেট (`u8` হিসেবে সংরক্ষণ করা), `EMPTY`、`READ`、`WRITE`、`EOF` ও `ERR` স্থির বিট; `from_raw` অজানা বিট উগড় দেয়, `raw`、`is_empty`、`has`、`has_any`、`union` ও `without` বিট অপারেশন সরবরাহ করে, একই সাথে `BitOr`、`BitOrAssign` ও `BitAnd` বাস্তবায়ন করে।

`ReadyKey` দ্বারা `idx` ও `r#gen` গঠিত, `encode` / `decode` ৬৪-বিট শব্দ ও কীর মধ্যে রূপান্তর করে। জন্মান্ত `GEN_MAX` (2³¹ − 1) অতিক্রম করে না, উচ্চতা পাড়া যাওয়া স্ল็อট বিলোপপ্রাপ্ত হয়ে আর প্রদান করা হয় না। `ReadySlot` `new`、`r#gen`、`rd_hint` ও `ready_mask` সরবরাহ করে।
