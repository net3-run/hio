[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio runtime च्या कमी-स्मृती पाया स्तराची व्याख्या, एकल-कोर घटना-लूपसाठी तीन रचना प्रदान करते: आक्रमक प्रतीक्षा-साखळी, पृष्ठ-प्रबंधित प्रगतीधीन स्लॉट, तसेच कॅश वर्णनकृती-सज्जता-स्थितीची तक्ता.

पूर्णता-प्रकार प्रणाली-कलने परताव्यापूर्वी बुफर व प्लॅटफॉर्म रचना धरून ठेवतात, तरी प्रकरण आधी रद्द केले जाऊ शकते; शेड्युलरने FIFO क्रमाने वॅकर ड्रेन करणे गरजेचे असते आणि कर्नेलने एकदाच नोंदवलेल्या किनारा-घटना वापरकर्ता-पिटावर ठेवल्या जातात. तिन्ही रचना एकाच कोरच्या असून, थ्रेड-आंतर शेअर केलेल्या नाहीत.

## मूळ वैशिष्ट्ये

- आक्रमक प्रतीक्षा-साखळी: `LinkNode` 16 बाइट जागा घेते, पुढील/मागील पॉइंटर्स व स्थिर offset द्वारे ठेवले जाते; साखळी घटक स्वतःचे नसतात, `DrainGuard` सेन्टिनेलद्वारे पुनरावृत्ती-सुरक्षित FIFO ड्रेन करतो, callback सेन्टिनेलनंतर पुन्हा रांगेत टाकू शकतो.
- प्रगतीधीन स्लॉट: `InFlightSlot` खाली 64 बाइट, `SlotCtx` offset 0 वर, प्लॅटफॉर्म override रचना स्लॉट पत्ता कर्नेलला थेट देऊ शकते.
- वनाथ payload: रद्दीकरणवेळी 24 बाइटपर्यंतची आणि 8 बाइटपर्यंत alignment असलेली payload inline ठेवली जाते, उरलेली box करून ठेवली जाते; दोन्हीही पूर्णता आल्यावरच free होतात, destructor owner core वरच राहते.
- पृष्ठ slab: प्रत्येक पृष्ठ 4KB, 64 स्लॉट धारण करतो, दोन-स्तरीय `u64` bitmap प्रत्येक एकदा `trailing_zeros` वापरून मोकळ्या पृष्ठ व मोकळ्या स्लॉट शोधतात.
- स्वयंचलित पुनर्प्राप्ती: `PagedSlab::reclaim_idle` पूर्णांक EWMA वापरून सक्रिय स्लॉट अंदाज लावतो, फक्त पूर्ण mask असलेली पृष्ठेच release करते.
- ABA प्रतिबंध: पुनर्प्राप्तीत max generation चे monotonic वाढणारे `gen_floor` वाढवले जाते, नवीन पृष्ठे उच्च generation वरून सुरू होतात, उशीर झालेल्या पूर्णता re-used स्लॉटवर न मिरकल होतात.
- सज्जता cache: `ReadySlot` 48 बाइटपेक्षा जास्त नसते, `ReadyMask`, वाचता येणारी बाइट संख्या व read/write बाजूंचे वॅकर ठेवते; segment पुनर्प्राप्तीलाही सर्व स्लॉट रिकामे असणे आवश्यक.
- एक-समीकरण जिवंतपद तपासणी: स्लॉट generation ला 64-बिट शब्दाच्या खालच्या 32 बिटांत तसेच ठेवतो, सर्वात उच्च बिट free marker साठी राखून ठेवले आहे; `GEN_MAX` पेक्षा जास्त कीs आधीच reject केल्या जातात, एक समीकरणाने जिवंतपद ठरवले जाते, रिकामे स्लॉट, retired स्लॉट व रिकामी directory entries कोणत्याही कीशी जुळत नाहीत, उशीर घटना व बनावट कीs अंतर्गत येऊ शकत नाहीत.
- अलीकडील स्लॉट cache: अलीकडे delivery किंवा free झालेला स्लॉट त्याच्या पत्ता व कीसह तक्तात राहते, त्याची नोंदणी व अनोडिती directory वाचत नाही, bitmap ला हात लावत नाही; connection बंद होताना connection accept करताना गरम केलेला तोच cache line मिरकल होतो.
- बाह्य dependencies नाहीत: फक्त standard library व `hio_trait` च्या layout assertions वापरल्या जातात, lock, atomic किंवा cross-core shared type नाही.
- Compile-time layout: मुख्य रचना `assert_size!` व `assert_align!` द्वारे byte आकार व alignment ठेवले जाते.

## फाइल रचना

- `src/lib.rs`: module exports, public types सर्व crate root वरून import केल जातात.
- `src/list.rs`: `LinkNode`, `IntrusiveList` व `DrainGuard`.
- `src/slot.rs`: 64-बाइट `InFlightSlot`, generation कीs व orphan payload context.
- `src/paged.rs`: 4KB पृष्ठे, दोन-स्तरीय bitmap व पृष्ठ-स्तरीय पुनर्प्राप्ती.
- `src/ready.rs`: 48 बाइटमधील ready स्लॉट, segment directory व सज्जता cache.
- `examples/slab_basic.rs`: पूर्ण चालू demo.

## वापर व interface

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

पूर्ण demo [examples/slab_basic.rs](../../examples/slab_basic.rs) पहा.

## Interface

### आक्रमक linked list

`LinkTarget` embedded `LinkNode` ची byte offset `NODE_OFFSET` नोंदवते; किंमत साखळेत प्रवेश केल्यावर त्याचा स्थिर पत्ता ठेवावा लागतो, demo मध्ये `Box` + pin वापरून हे करतात.

`IntrusiveList<T>` घटक स्वतःचे नसते, फक्त node पॉइंटर्स बदलते.

- `new` / `is_empty`: रिकामी साखळी तयार करणे व रिकामपण तपासणे.
- `push_back` / `push_front`: शेवटी किंवा पुढच्या बाजूला रांगेत टाकणे, caller लक्ष्य स्थिर असून इतर साखळीत नसल्याची खात्री करून देते.
- `peek_front` / `peek_back`: पहिले/शेवटचे लक्ष्य साखळीतून काढा नये ते वाचणे.
- `pop_front` / `pop_back`: साखळीतून काढून लक्ष्य परत देणे.
- `remove`: निश्चित-वेळेत दिलेल्या लक्ष्य काढणे, साखळीत नसेल तर `false` परतते.
- `detach_all`: निश्चित-वेळेत संपूर्ण साखळी घेण्या, मूळ साखळी रिकामी होते.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: सेन्टिनेल साखळीच्या शेवटी ड्रेन सीमा नोंदवतो, फक्त सेन्टिनेलमधील घटक pop करता.

`DrainGuard::new` साखळीच्या शेवटी सेन्टिनेल लावते, `pop_next` सेन्टिनेलमधील घटक क्रमाने परत देते; guard नष्ट होताना सेन्टिनेल काढले जाते. ड्रेन कालावधीत callback फक्त `push_back` किंवा `remove` करू शकतो, नवीन घटक सेन्टिनेलनंतर पडतात, सध्याच्या फेरीला वाढवत नाहीत.

### प्रगतीधीन स्लॉट

`SlotState` म्हणजे `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` व `OrphanNotif`.

`InFlightSlot` स्थिर 64 बाइट, स्थिती व orphan flag एकाच बाइटमध्ये दाबलेले.

- `new`: दिलेल्या generation सह रिकामा स्लॉट तयार करणे.
- `arm`: स्लॉट रिकाम्यावरून `Submitted` मध्ये जातो, operation type व auxiliary flag नोंदवतो.
- `register_waker` / `complete` / `complete_notif`: वॅकर नोंदणी, पूर्णता प्रलागू करणे; दोन-फेरी operation आधी `PendingNotif` मध्ये प्रवेश करते, दुसरी फेरी पूर्ण होऊन जागृत होते.
- `take_result`: पूर्णता नंतर result code व completion flag घेणे.
- `abandon`: प्रकरण वळगले जाताना payload हस्तांतरित करणे; 24 बाइटपर्यंत व 8 बाइटपर्यंत alignment असलेली payload inline ठेवली जाते, उरलेली box करून ठेवली जाते, पूर्णता आल्यावरच destroy होते, `true` परतले तर स्लॉट तत्काळ free करता येतो.
- `abandon_keep_ctx`: कर्नेल context override रचना आधी धरून आहे तेव्हा फक्त स्थिती बदलते, payload लिहित नाही.
- `reset_free`: स्लॉट साफ करून generation पुढे नेणे; generation संपल्यास reusable नसल्याचे नोंदवणे.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: स्थिती, flag व generation वाचणे.
- `ctx_raw_ptr` / `raw_ctx_ptr`: context ची raw पत्ता घेणे; `gen_raw` / `is_free_raw` reference तयार न करता generation व free स्थिती वाचणे.

`SlotCtx` 32-बाइट union आहे, offset 0 स्लॉट पत्त्याशी जुळतो.

- `empty` / `is_inline`: रिकामा context तयार करणे, payload inline शक्य आहे का ते तपासणे.
- `raw_ptr`: प्लॅटफॉर्मला देण्यासाठी raw 32-बाइट view.
- `store_orphan` / `drop_orphan`: orphan payload लिहून destructor install करणे, किंवा owner core वर release करणे.

`SlotKey` `idx` व `r#gen` पासून बनलेला, `encode` / `decode` 64-बिट शब्द व कीमध्ये रूपांतर करतात. `CompleteAction` म्हणजे `None`, `Wake` व `ReleaseSlot`.

### पृष्ठ slab

`PagedSlab` 4KB पृष्ठांत 64 प्रगतीधीन स्लॉट प्रबंधित करते, `SLOT_PER_PAGE` प्रति-पृष्ठ स्लॉट संख्या, `Page` हे पृष्ठ layout प्रकार, compile-time 4096 बाइट व 4096 aligned असल्याची तपासणी.

- `new` / `with_min_keep_page`: तक्ता तयार करणे, किमान ठेवण्याची पृष्ठ संख्या ठरवणे.
- `alloc` / `free`: loaded स्लॉट allocate करून की परत देणे, किंवा कीने free करणे; generation संपलेले स्लॉट retire होतात, free bitmap मध्ये परत जातात नाहीत.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: कीने raw pointer, shared view किंवा exclusive view घेणे; अप्रचलित कीs `None` परतवतात.
- `reclaim_idle`: monotonic नॅनोसेकंद घड्याळ स्वीकारते, EWMA target नुसार पूर्ण रिकाम्या पृष्ठे release करून पृष्ठ संख्या परतवते.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: सक्रिय स्लॉट संख्या, सक्रिय पृष्ठ संख्या, व्यापलेली बाइट्स व नवीन पृष्ठाची generation सुरुवात.

### सज्जता तक्ता

`ReadyTable` 64-स्लॉट segment मध्ये वर्णनकृती स्थिती ठेवते, `READY_PER_SEG` प्रति-segment स्लॉट संख्या.

- `new` / `with_min_keep_seg`: तक्ता तयार करणे, किमान ठेवण्याची segment संख्या ठरवणे.
- `register` / `unregister`: वर्णनकृती नोंदवून `ReadyKey` परत देणे, किंवा कीने अनोडिट करून generation पुढे नेणे; अलीकडे free झालेला स्लॉट delivery साठी प्राधान्य, उरलेले lowest free slot घेतात.
- `mark_ready`: सज्जता bits व वाचता येणारी बाइट hint एकत्रीत करून, read/write बाजूंनी जागृत झालेले वॅकर परतवते.
- `take_rd_hint` / `peek_rd_hint`: वाचता येणारी बाइट hint घेणे किंवा वाचणे, अप्रचलित कीs `None` परतवतात.
- `poll_read` / `poll_write`: सज्ज असल्यास cached mask परतवते, नाहीतर सध्याचा वॅकर नोंदवून `Pending` परतवते; अप्रचलित कीs `Ready(None)` परतवतात.
- `clear_ready`: दिलेली सज्जता bits काढून टाकणे; वाचता येणारी bits साफ केल्यास बाइट hint देखील टाकले जाते.
- `reclaim_idle`: पूर्ण रिकाम्या segment release करून segment संख्या परतवते, retired स्लॉट असलेल्या segment ठेवल्या जातात.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: raw pointer व सक्रिय आकडेवारी.

`ReadyMask` ही बंद 4-बिट संच (`u8` मध्ये ठेवलेली) आहे, `EMPTY`, `READ`, `WRITE`, `EOF` व `ERR` ही स्थिर bits; `from_raw` अज्ञात bits टाकते, `raw`, `is_empty`, `has`, `has_any`, `union` व `without` bit operations प्रदान करतात, तसेच `BitOr`, `BitOrAssign` व `BitAnd` अंमलबजावणीत आहेत.

`ReadyKey` `idx` व `r#gen` पासून बनलेला, `encode` / `decode` 64-बिट शब्द व कीमध्ये रूपांतर करतात. Generation `GEN_MAX` (2³¹ − 1) वाटून जाऊ शकत नाही, मर्यादेला पोहोचलेले स्लॉट retire होतात व पुन्हा delivery होत नाहीत. `ReadySlot` `new`, `r#gen`, `rd_hint` व `ready_mask` प्रदान करते.
