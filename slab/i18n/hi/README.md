[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio रनटाइम की कम-मेमोरी आधारभूत परत, सिंगल-कोर इवेंट लूप के लिए तीन संरचनाएँ प्रदान करती है: इन्ट्रूसिव प्रतीक्षा श्रृंखला, पेज-प्रबंधित इन-फ़्लाइट स्लॉट, और डिस्क्रिप्टर तैयार स्थिति का कैश रखने वाली तालिका।

कम्प्लीशन-आधारित सिस्टम कॉल लौटने से पहले बफ़र और प्लेटफ़ॉर्म संरचना पकड़े रहते हैं, जबकि टास्क पहले रद्द हो सकता है; शेड्यूलर को FIFO क्रम में वेकर्स भी खाली करने होते हैं, और कर्नेल द्वारा केवल एक बार रिपोर्ट किए गए एज इवेंट्स को यूज़र साइड पर रखना होता है। तीनों संरचनाएँ केवल एक कोर की होती हैं, थ्रेड्स के बीच साझा नहीं होतीं।

## मुख्य विशेषताएँ

- इन्ट्रूसिव प्रतीक्षा श्रृंखला: `LinkNode` 16 बाइट लेता है, आगे/पीछे के पॉइंटर और निश्चित ऑफ़सेट से स्थित होता है; सूची तत्वों का स्वामी नहीं होती, `DrainGuard` सेंटिनल के साथ रीएंट्रेंट-सुरक्षित FIFO ड्रेन लागू करता है; कॉलबैक सेंटिनल के बाद भी कतार में जुड़ सकते हैं।
- इन-फ़्लाइट स्लॉट: `InFlightSlot` ठीक 64 बाइट है, `SlotCtx` ऑफ़सेट 0 पर स्थित है, प्लेटफ़ॉर्म ओवरले संरचना स्लॉट पता सीधे कर्नेल को दे सकती है।
- अनाथ पेलोड: रद्दीकरण के समय 24 बाइट से अधिक न होने वाले और संरेखण 8 बाइट से अधिक न होने वाले पेलोड इनलाइन संग्रहीत होते हैं, शेष पेलोड बॉक्स किए जाते हैं; दोनों पूर्णता आने पर ही मुक्त होते हैं, डिस्ट्रक्शन अभी भी स्वामी कोर पर रहता है।
- पेज स्लैब: प्रत्येक पेज 4KB, 64 स्लॉट रखता है; दो-स्तरीय `u64` बिटमैप खाली पेज और खाली स्लॉट ढूँढने के लिए एक-एक बार `trailing_zeros` का उपयोग करता है।
- अनुकूली पुनःप्राप्ति: `PagedSlab::reclaim_idle` पूर्णांक EWMA से सक्रिय स्लॉटों की संख्या का अनुमान लगाता है और केवल पूर्ण मास्क वाले पेज मुक्त करता है।
- ABA रोकथाम: पुनःप्राप्त पेज का अधिकतम जनरेशन मोनोटोनिक `gen_floor` को बढ़ाता है, नए पेज उच्चतर जनरेशन से शुरू होते हैं, देर से आने वाली पूर्णता पुनःउपयोग किए गए स्लॉट से नहीं टकराती।
- तैयार कैश: `ReadySlot` 48 बाइट से अधिक नहीं होता, `ReadyMask`, पढ़ने योग्य बाइट संख्या, और पढ़ने/लिखने दोनों पक्षों के वेकर सहेजता है; सेगमेंट पुनःप्राप्ति के लिए भी सभी स्लॉट खाली होना आवश्यक है।
- एकल तुलना में जीवितता निर्धारण: स्लॉट जनरेशन को ज्यों का त्यों 64-बिट शब्द के निम्न 32 बिट में रखता है, सर्वोच्च बिट खाली चिह्न के लिए रहता है; `GEN_MAX` से अधिक कुंजियाँ पहले ही अस्वीकृत हो जाती हैं, एक तुलना से ही जीवित है या नहीं यह तय हो जाता है; खाली स्लॉट, सेवानिवृत्त स्लॉट और रिक्त डायरेक्टरी प्रविष्टियाँ किसी भी कुंजी से मेल नहीं खातीं, देर से आने वाली घटनाएँ और नकली कुंजियाँ अंदर नहीं आ सकतीं।
- नवीनतम स्लॉट कैश: हाल में दिया गया या मुक्त किया गया स्लॉट, पता और कुंजी सहित तालिका में रहता है; इसका पंजीकरण और अपंजीकरण न डायरेक्टरी पढ़ता है, न बिटमैप छूता है; कनेक्शन बंद करते समय ठीक वही कैश पंक्ति हिट होती है जो कनेक्शन स्वीकार करते समय प्रीहेट की गई थी।
- कोई बाहरी निर्भरता नहीं: केवल मानक लाइब्रेरी और `hio_trait` के लेआउट असेर्शन का उपयोग, कोई लॉक, एटॉमिक या क्रॉस-कोर साझा प्रकार नहीं जोड़ा जाता।
- कम्पाइल-टाइम लेआउट: महत्वपूर्ण संरचनाएँ `assert_size!` और `assert_align!` द्वारा बाइट आकार और संरेखण पर स्थिर की जाती हैं।

## फ़ाइल लेआउट

- `src/lib.rs`: मॉड्यूल निर्यात; सार्वजनिक प्रकार क्रेट रूट से आयात किए जाते हैं।
- `src/list.rs`: `LinkNode`, `IntrusiveList` और `DrainGuard`।
- `src/slot.rs`: 64-बाइट `InFlightSlot`, जनरेशन कुंजी और अनाथ पेलोड संदर्भ।
- `src/paged.rs`: 4KB पेज, दो-स्तरीय बिटमैप और पेज-स्तरीय पुनःप्राप्ति।
- `src/ready.rs`: 48 बाइट के भीतर तैयार स्लॉट, सेगमेंट डायरेक्टरी और तैयार कैश।
- `examples/slab_basic.rs`: पूर्ण चलने योग्य डेमो।

## उपयोग और इंटरफ़ेस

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

पूर्ण डेमो देखें [examples/slab_basic.rs](../../examples/slab_basic.rs)।

## इंटरफ़ेस

### इन्ट्रूसिव लिंक्ड सूची

`LinkTarget` एम्बेडेड `LinkNode` का बाइट ऑफ़सेट `NODE_OFFSET` बताता है; कोई मान एक बार सूची में शामिल होने पर स्थिर पता बनाए रखना चाहिए, डेमो में यह `Box` के साथ pin द्वारा किया गया है।

`IntrusiveList<T>` तत्वों का स्वामी नहीं होता, केवल नोड पॉइंटर बदलता है।

- `new` / `is_empty`: खाली सूची बनाना और खालीपन जाँचना।
- `push_back` / `push_front`: पीछे या आगे सूची में जोड़ना; कॉलर सुनिश्चित करता है कि लक्ष्य स्थिर है और किसी अन्य सूची में जुड़ा नहीं है।
- `peek_front` / `peek_back`: सूची से हटाए बिना आगे/पीछे के लक्ष्य पढ़ना।
- `pop_front` / `pop_back`: सूची से हटाकर लक्ष्य लौटाना।
- `remove`: स्थिर समय में निर्दिष्ट लक्ष्य हटाना; सूची में न हो तो `false` लौटाता है।
- `detach_all`: स्थिर समय में पूरी सूची ले लेना, मूल सूची खाली हो जाती है।
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: सेंटिनल सूची के अंत में इस दौर की ड्रेन सीमा चिह्नित करता है, केवल सेंटिनल से पहले के तत्व पॉप किए जाते हैं।

`DrainGuard::new` सूची के अंत में सेंटिनल लगाता है, `pop_next` सेंटिनल से पहले के तत्वों को क्रम से लौटाता है; गार्ड के डिस्ट्रक्ट होने पर सेंटिनल हटा दिया जाता है। ड्रेन के दौरान कॉलबैक केवल `push_back` या `remove` कर सकते हैं; नए तत्व सेंटिनल के बाद जाते हैं और इस दौर को बढ़ाते नहीं।

### इन-फ़्लाइट स्लॉट

`SlotState` ये हैं: `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` और `OrphanNotif`।

`InFlightSlot` निश्चित 64 बाइट का है, स्थिति और अनाथ चिह्न एक ही बाइट में संपीड़ित हैं।

- `new`: निर्दिष्ट जनरेशन वाला खाली स्लॉट बनाता है।
- `arm`: स्लॉट खाली से `Submitted` में जाता है, संचालन प्रकार और सहायक चिह्न दर्ज करता है।
- `register_waker` / `complete` / `complete_notif`: वेकर पंजीकृत करना, पूर्णता लागू करना; दो-चरणीय संचालन पहले `PendingNotif` में जाता है, दूसरा चरण पूरा होने पर वेक करता है।
- `take_result`: पूर्णता के बाद परिणाम कोड और पूर्णता ध्वज निकालता है।
- `abandon`: टास्क के छोड़े जाने पर पेलोड सौंपता है; 24 बाइट से अधिक न होने वाले और संरेखण 8 बाइट से अधिक न होने वाले पेलोड इनलाइन रखे जाते हैं, शेष बॉक्स किए जाते हैं, पूर्णता आने पर ही डिस्ट्रक्ट होते हैं; `true` लौटाना बताता है कि स्लॉट तुरंत मुक्त किया जा सकता है।
- `abandon_keep_ctx`: जब कर्नेल अभी भी संदर्भ ओवरले संरचना रखता है, तब केवल स्थिति बदलता है, पेलोड नहीं लिखता।
- `reset_free`: स्लॉट साफ़ करता है और जनरेशन आगे बढ़ाता है; जनरेशन समाप्त होने पर पुनः उपयोग अयोग्य होने की सूचना देता है।
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: स्थिति, चिह्न और जनरेशन पढ़ते हैं।
- `ctx_raw_ptr` / `raw_ctx_ptr`: संदर्भ का कच्चा पता प्राप्त करते हैं; `gen_raw` / `is_free_raw` संदर्भ बनाए बिना जनरेशन और खाली स्थिति पढ़ते हैं।

`SlotCtx` 32-बाइट यूनियन है, ऑफ़सेट 0 स्लॉट पते के साथ मेल खाता है।

- `empty` / `is_inline`: खाली संदर्भ बनाता है, जाँचता है कि पेलोड इनलाइन हो सकता है या नहीं।
- `raw_ptr`: प्लेटफ़ॉर्म को दिया जाने वाला कच्चा 32-बाइट दृश्य।
- `store_orphan` / `drop_orphan`: अनाथ पेलोड लिखकर डिस्ट्रक्टर स्थापित करता है, या स्वामी कोर पर मुक्त करता है।

`SlotKey` में `idx` और `r#gen` होते हैं, `encode` / `decode` 64-बिट शब्द और कुंजी के बीच रूपांतरण करते हैं। `CompleteAction` के मान `None`, `Wake` और `ReleaseSlot` हैं।

### पेज स्लैब

`PagedSlab` 4KB पेजों में 64 इन-फ़्लाइट स्लॉट प्रबंधित करता है, `SLOT_PER_PAGE` प्रति पेज स्लॉट संख्या है, `Page` पेज लेआउट प्रकार है, कम्पाइल-टाइम पर इसे 4096 बाइट और 4096 संरेखित होने का असेर्ट किया गया है।

- `new` / `with_min_keep_page`: तालिका बनाते हैं और कम-से-कम रखने योग्य पेज संख्या निर्धारित करते हैं।
- `alloc` / `free`: लोडेड स्लॉट आवंटित कर कुंजी लौटाता है, या कुंजी के आधार पर मुक्त करता है; जनरेशन समाप्त हो चुके स्लॉट सेवानिवृत्त हो जाते हैं और खाली बिटमैप में नहीं लौटते।
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: कुंजी से कच्चा पॉइंटर, साझा दृश्य या विशिष्ट दृश्य प्राप्त करते हैं; समाप्त कुंजी `None` लौटाती है।
- `reclaim_idle`: मोनोटोनिक नैनोसेकंड घड़ी लेता है, EWMA लक्ष्य के अनुसार पूरी तरह खाली पेज मुक्त करता है और पेज संख्या लौटाता है।
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: सक्रिय स्लॉट संख्या, सक्रिय पेज संख्या, आवंटित बाइट और नए पेजों के जनरेशन की शुरुआत।

### तैयार तालिका

`ReadyTable` डिस्क्रिप्टर स्थिति को 64 स्लॉट वाले सेगमेंट में सहेजता है, `READY_PER_SEG` प्रति सेगमेंट स्लॉट संख्या है।

- `new` / `with_min_keep_seg`: तालिका बनाते हैं और कम-से-कम रखने योग्य सेगमेंट संख्या निर्धारित करते हैं।
- `register` / `unregister`: डिस्क्रिप्टर पंजीकृत कर `ReadyKey` लौटाते हैं, या कुंजी से अपंजीकृत कर जनरेशन आगे बढ़ाते हैं; हाल में मुक्त किया गया स्लॉट पहले दिया जाता है, शेष में सबसे निचला खाली स्लॉट लिया जाता है।
- `mark_ready`: तैयार बिट और पढ़ने योग्य बाइट संकेत विलीन करता है, पढ़ने और लिखने दोनों पक्षों के जगाए गए वेकर लौटाता है।
- `take_rd_hint` / `peek_rd_hint`: पढ़ने योग्य बाइट संकेत निकालते या पढ़ते हैं; समाप्त कुंजी `None` लौटाती है।
- `poll_read` / `poll_write`: पहले से तैयार हो तो कैश मास्क लौटाते हैं, अन्यथा वर्तमान वेकर पंजीकृत कर `Pending` लौटाते हैं; समाप्त कुंजी `Ready(None)` लौटाती है।
- `clear_ready`: निर्दिष्ट तैयार बिट हटाता है; पढ़ने योग्य बिट साफ़ करते समय बाइट संकेत भी छोड़ देता है।
- `reclaim_idle`: पूरी तरह खाली सेगमेंट मुक्त करता है और सेगमेंट संख्या लौटाता है; सेवानिवृत्त स्लॉट वाले सेगमेंट रखे जाते हैं।
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: कच्चा पॉइंटर और सक्रिय आँकड़े।

`ReadyMask` एक बंद 4-बिट समुच्चय है (`u8` में संग्रहीत), `EMPTY`, `READ`, `WRITE`, `EOF` और `ERR` निश्चित बिट हैं; `from_raw` अज्ञात बिट छोड़ देता है, `raw`, `is_empty`, `has`, `has_any`, `union` और `without` बिट संक्रियाएँ प्रदान करते हैं, साथ ही `BitOr`, `BitOrAssign` और `BitAnd` लागू किए गए हैं।

`ReadyKey` में `idx` और `r#gen` होते हैं, `encode` / `decode` 64-बिट शब्द और कुंजी के बीच रूपांतरण करते हैं। जनरेशन `GEN_MAX` (2³¹ − 1) से अधिक नहीं होता; सीमा तक पहुँच चुके स्लॉट सेवानिवृत्त होने के बाद और नहीं दिए जाते। `ReadySlot` `new`, `r#gen`, `rd_hint` और `ready_mask` प्रदान करता है।
