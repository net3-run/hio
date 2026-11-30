[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio ரன்டையின் தாழ்ந்த நினைவக அடிப்படை அடுக்கு; ஒரு-கோர் நிகழ்வு வளையத்திற்கு மூன்று கட்டமைப்புகளை வழங்குகிறது: நுழைவுக் காத்திருப்பு பட்டியல், பக்க-மேலாண்மையுள்ள இன்-ஃப்லைட் ஸ்ளாட்டுகள், மற்றும் விளக்கி தயார்நிலை நிலையை கேஷ் செய்யும் அட்டவணை.

முடிவு-வகை அமைப்பு அழைப்புகள் திரும்புவதற்கு முன் பாஃபர்களுக்கும் தொகுப்பு கட்டமைப்புகளுக்கும் கட்டிப் பிடிக்கின்றன; ஆனால் பணி முன்னரே ரத்து செய்யப்படலாம். ஸ்கீஜூலர் FIFO வரிசையில் விழிப்பூட்டிகளைத் தூணியும், கர்னல் ஒருமுறை மட்டுமே அறிவிக்கும் விளிம்பு நிகழ்வுகளை பயனர் பக்கத்தில் வைப்பதும் வேண்டும். இம்மூன்று கட்டமைப்புகளும் ஒரு கோருக்கு மட்டுமே சேர்ந்தவை; முடி-தொகுப்புகளிடையே பகிரப்படாதவை.

## முக்கிய அம்சங்கள்

- நுழைவுக் காத்திருப்பு பட்டியல்: `LinkNode` 16 பைட், முன்-பின் குறிப்பான்கள் மற்றும் நிலையான நகர்வு மூலம் தன் இடத்தைத் தீர்மானிக்கும்; பட்டியல் உருவகங்களை வைத்திருக்காது, `DrainGuard` சென்டெல் மூலம் மீள்நுழைவு-பாதுகாப்பான FIFO தூணியலைச் செயல்படுத்துகிறது, அமைவுகள் சென்டெல்லின் பின்னரும் அடுத்த அடுக்கில் இடம்பெறலாம்.
- இன்-ஃப்லைட் ஸ்ளாட்: `InFlightSlot` உறுதியாக 64 பைட், `SlotCtx` நகர்வு 0-இல் அமைந்துள்ளது; தொகுப்பு மேலூட்டி கட்டமைப்புகள் ஸ்ளாட் முகவரியை நேரடியாக கர்னுக்கு அளிக்கலாம்.
- மகேசிரி பதிவு: ரத்து செய்யும்போது அளவு 24 பைட்-தையும் அளவீடு 8 பைட்-தையும் விட அதிகமல்லாத பதிவுகள் ஒன்றிணைப்பில் வைக்கப்படுகின்றன; மற்ற பதிவுகள் பெட்டியில் வைக்கப்படுகின்றன; இருவகையுமும் முடிவு அடைந்தால் மட்டுமே விடுவிக்கப்படுகின்றன, அழிவுகள் சொந்தம் கோரில் மட்டுமே வைக்கப்படுகின்றன.
- பக்க பலகை: ஒவ்வொரு பக்கமும் 4KB, 64 ஸ்ளாட்டுகளை அடையும்; இருநிலை `u64` பிட்ட-மேப் ஒவ்வொருதோறும் ஒரு `trailing_zeros` அழைப்பைப் பயன்படுத்தி காலி பக்கம் மற்றும் காலி ஸ்ளாட்டைக் கண்டறிகிறது.
- தன்முறை மீட்பு: `PagedSlab::reclaim_idle` முழு எண் EWMA மூலம் செயலில் உள்ள ஸ்ளாட் எண்ணிக்கையை மதிப்பிடுகிறது; மூலம் முழுமையான பக்கங்களை மட்டுமே விடுவிக்கிறது.
- ABA தடுப்பு: மீட்கப்பட்ட பக்கங்களின் அதிகபட்ச தலைமொழி ஒரு-நோக்கிய `gen_floor`-ஐ உயர்த்துகிறது; புதிய பக்கங்கள் அதிகமான தலைமொழியிலிருந்து தொடங்குகின்றன; தாமதமான முடிவுகள் மீண்டும் பயன்படுத்தப்படும் ஸ்ளாட்டுகளைத் தட்டுவதில்லை.
- தயார் கேஷ்: `ReadySlot` 48 பைட்-தை விட அதிகமல்ல, `ReadyMask`, படிக்கக்கூடிய பைட் எண்ணிக்கை மற்றும் படி-எழுது இருபுற விழிப்பூட்டிகளை சேமிக்கிறது; பிரிவு மீட்பவும் ஸ்ளாட்டுகள் அனைத்தும் காலியாக இருப்பதைக் கோருகிறது.
- ஒற்றை ஒப்பீட்டு உயிர் உறுதிப்படுத்தல்: ஸ்ளாட் தலைமொழியை அப்படியே 64-பிட் வார்த்தையின் தாழ்ந்த 32 பிட்டுகளில் வைக்கிறது; உச்ச பிட் காலி குறியாக ஒதுக்கப்பட்டுள்ளது; `GEN_MAX`-ஐ விட அதிகமான விசைகள் முதலில் நிராகரிக்கப்படுகின்றன; ஒரே ஒரு ஒப்பீடு உயிர்நிலையை உறுதிப்படுத்துகிறது; காலி ஸ்ளாட்டுகள், பensiஓன ஸ்ளாட்டுகள் மற்றும் காலி வரவு உருப்படிகள் எந்த விசையுடனும் பொருந்தாது; தாமத நிகழ்வுகளும் தவறு விசைகளும் உள்ளே வர இயலாது.
- சமீப ஸ்ளாட் கேஷ்: சமீபத்தில் வழங்கப்பட்ட அல்லது விடுவிக்கப்பட்ட ஸ்ளாட் அதன் முகவரி மற்றும் விசையுடன் அட்டவணையில் தங்குகிறது; அதன் பதிவு மற்றும் நீக்குவது வரவையும் படிக்காது, பிட்ட-மேப்பைத் தொடாது; தொடர்பு முடிக்கும்போது தாக்குவது, தொடர்பு ஏற்கும்போது சூடாக்கப்பட்ட அந்தக் கேஷ் வரி தான்.
- வெளிப்புறச் சார்புகள் இல்லை: திட்ட நூல்வளம் மற்றும் `hio_trait` வடிவமைப்பு உறுதிப்படுத்தல்களை மட்டுமே பயன்படுத்துகிறது; பூட்டுகள், அணு அல்லது கோர்-தாண்டி பகிரப்பட்ட வகைகளை நுழையவில்லை.
- தொகுப்பு-நேர வடிவமைப்பு: முக்கியமான கட்டமைப்புகளின் பைட் அளவு மற்றும் அளவீடு `assert_size!` மற்றும் `assert_align!` மூலம் நிலைநிறுத்தப்படுகிறது.

## கோப்பு வடிவமைப்பு

- `src/lib.rs`: மூலக ஏற்றுகள்; திறந்த வகைகள் அனைத்தும் crate மூலத்திலிருந்து இறக்குவரம்.
- `src/list.rs`: `LinkNode`, `IntrusiveList` மற்றும் `DrainGuard`.
- `src/slot.rs`: 64 பைட் `InFlightSlot`, தலைமொழி விசை மற்றும் மகேசிரி பதிவு சூழல்.
- `src/paged.rs`: 4KB பக்கங்கள், இருநிலை பிட்ட-மேப் மற்றும் பக்க-நிலை மீட்பு.
- `src/ready.rs`: 48 பைட்-தையும் விட அதிகமல்லாத தயார் ஸ்ளாட், பிரிவு வரவு மற்றும் தயார் கேஷ்.
- `examples/slab_basic.rs`: முழுமையான இயக்கக்கூடிய விளக்கம்.

## பயன்பாடு மற்றும் இடைமுகம்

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

முழு விளக்கத்தை [examples/slab_basic.rs](../../examples/slab_basic.rs) பார்.

## இடைமுகம்

### நுழைவு பட்டியல்

`LinkTarget` அமைப்பான `LinkNode`-இன் பைட் நகர்வு `NODE_OFFSET`-ஐ குறிக்கிறது; மதிப்பு பட்டியலில் இணைந்தவுடன் நிலையான முகவரியை வைத்திருக்க வேண்டும்; விளக்கம் `Box` மற்றும் pin மூலம் இதைச் செய்கிறது.

`IntrusiveList<T>` உருவகங்களை வைத்திருக்காது; குறிப்பு-சுட்டிகளை மட்டுமே மாற்றுகிறது.

- `new` / `is_empty`: காலி பட்டியலை உருவாக்குதல் மற்றும் காலி பரிசோதனை.
- `push_back` / `push_front`: பின் அல்லது முன் பட்டியலில் இணைத்தல்; அழைப்பாளர் நோக்கமானது நிலையானது மற்றும் மற்ற பட்டியல்களில் இணைக்கப்படாதது என்று உறுதிப்படுத்த வேண்டும்.
- `peek_front` / `peek_back`: பட்டியலில் இருந்து நீக்காமல் முதல்/கடைசி நோக்கத்தை வாசித்தல்.
- `pop_front` / `pop_back`: பட்டியலில் இருந்து நீக்கி நோக்கத்தை மீட்டமைத்தல்.
- `remove`: குறிப்பிட்ட நோக்கத்தை நிலையான நேரத்தில் அகற்றல்; பட்டியலில் இல்லையெனில் `false` மீட்டமை.
- `detach_all`: நிலையான நேரத்தில் முழு பட்டியலை எடுத்தல்; மூல பட்டியல் காலியாகிறது.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: சென்டெல் பட்டியல் முடியில் இந்தத் தூணி எல்லைக்குக் குறிப்பிடுகிறது; சென்டெல்லுக்கு முன் உள்ள உருவகங்களை மட்டுமே தூணி.

`DrainGuard::new` பட்டியல் முடியில் சென்டெல் தொங்கவிடுகிறது; `pop_next` சென்டெல்லுக்கு முன் உள்ள உருவகங்களை தொடர்ச்சியாக மீட்டமைக்கிறது; காப்பு அழிக்கப்படும்போது சென்டெல் அகற்றப்படுகிறது. தூணி உருப்பயன்பாட்டு அமைவுகள் `push_back` அல்லது `remove` மட்டுமே செய்யலாம்; புதிய உருவகங்கள் சென்டெல் பின்னே அமையும், இந்தத் தூணியலை நீட்டிப்பதில்லை.

### இன்-ஃப்லைட் ஸ்ளாட்

`SlotState` `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` மற்றும் `OrphanNotif` ஆகும்.

`InFlightSlot` நிலையான 64 பைட்; நிலை மற்றும் மகேசிரி குறியீடு ஒரே ஒரு பைட்-இல் அழுத்தப்பட்டுள்ளது.

- `new`: குறிப்பிட்ட தலைமொழியுடன் காலி ஸ்ளாட்டை உருவாக்கு.
- `arm`: ஸ்ளாட் காலியிலிருந்து `Submitted`-க்கு நகரும்; சலுகை வகை மற்றும் ஆதரவு குறியீட்டை பதிவு செய்கிறது.
- `register_waker` / `complete` / `complete_notif`: விழிப்பூட்டியை பதிவு செய்தல், முடிவை எண்ணப்படல்; இரு-பகுதி சலுகைகள் முதலில் `PendingNotif`-க்கு நுழைகின்றன, இரண்டாவது பகுதி முடிவில் விழிக்கப்படுகிறது.
- `take_result`: முடிவுக்குப் பிறகு முடிவு குறியீடு மற்றும் முடிவு குறியீட்டை எடு.
- `abandon`: பணி தள்ளப்படும்போது பதிவை ஒப்படை; அளவு 24 பைட்-தையும் அளவீடு 8 பைட்-தையும் விட அதிகமல்லாத பதிவுகள் ஒன்றிணைப்பில் வைக்கப்படுகின்றன, மற்றவை பெட்டியில் வைக்கப்படுகின்றன; முடிவு அடைந்தால் மட்டுமே அழிக்கப்படுகிறது; `true` மீட்டமைத்தால் ஸ்ளாட் உடனே விடுவிக்கலாம்.
- `abandon_keep_ctx`: கர்னல் சூழல் மேலூட்டி கட்டமைப்பை இன்னும் வைத்திருக்கும்போது நிலையையே மாற்றுகிறது; பதிவை எழுதுவதில்லை.
- `reset_free`: ஸ்ளாட்டை காலி செய்தும் தலைமொழியை முன்னேற்றவும்; தலைமொழி எல்லை அடைந்தால் மீண்டும் பயன்படுத்த முடியாது என்பது அறிவிக்கப்படுகிறது.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: நிலை, குறியீடு மற்றும் தலைமொழியை வாசிக்க.
- `ctx_raw_ptr` / `raw_ctx_ptr`: சூழல் மூல முகவரியை எடு; `gen_raw` / `is_free_raw` குறிப்பு உருவாக்காமல் தலைமொழியையும் காலி நிலையையும் படிக்க.

`SlotCtx` 32 பைட் யூனியன்; நகர்வு 0 ஸ்ளாட் முகவரியுடன் ஒத்திருக்கிறது.

- `empty` / `is_inline`: காலி சூழலை உருவாக்குதல்; பதிவு ஒன்றிணைப்பில் வைக்கலாமா என்பதைப் பரிசோதித்தல்.
- `raw_ptr`: தொகுப்பிற்கு அளிக்கப்படும் மூல 32-பைட் விவரம்.
- `store_orphan` / `drop_orphan`: மகேசிரி பதிவை எழுதவும் அழிவியை நிறுவவும்; அல்லது சொந்தம் கோரில் விடுவி.

`SlotKey` `idx` மற்றும் `r#gen` ஆகியவற்றால் ஆகும்; `encode` / `decode` 64-பிட் வார்த்தை மற்றும் விசைக்கு இடையே மாற்றுகிறது. `CompleteAction` `None`, `Wake` மற்றும் `ReleaseSlot` ஆகும்.

### பக்க பலகை

`PagedSlab` 4KB பக்கங்களால் 64 இன்-ஃப்லைட் ஸ்ளாட்டுகளை மேலாண்மை செய்கிறது; `SLOT_PER_PAGE` ஒவ்வொரு பக்கத்திலும் ஸ்ளாட் எண்ணிக்கை; `Page` பக்க வடிவமைப்பு வகை; தொகுப்பு-நேர உறுதிப்படுத்தல் 4096 பைட் மற்றும் 4096 அளவீடு என்று இருக்க வேண்டும்.

- `new` / `with_min_keep_page`: அட்டவணையை உருவாக்குதல்; மற்றும் குறைந்தபட்சமாக வைத்திருக்க வேண்டிய பக்க எண்ணிக்கையை அமைத்தல்.
- `alloc` / `free`: நிரலான ஸ்ளாட்டை ஒதுக்கி விசையை மீட்டமைத்தல்; அல்லது விசை அடிப்படையில் விடுவித்தல்; தலைமொழி எல்லை அடைந்த ஸ்ளாட்டுகள் பensiஓன செய்யப்படுகின்றன; காலி பிட்ட-மேப்பில் மீண்டும் திரும்பாது.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: விசை அடிப்படையில் மூல குறிப்பான், பகிர்ந்த விவரம் அல்லது தனித்த விவரம்; வயதாகிய விசைகள் `None` மீட்டமை.
- `reclaim_idle`: ஒரு-நோக்கிய நானோசெக்கண்ட் கடிகாரத்தை ஏற்கிறது; EWMA குறிப்பை அடிப்படையாகக் கொண்டு முழுமையான பக்கங்களை விடுவிக்கிறது மற்றும் பக்க எண்ணிக்கையை மீட்டமைக்கிறது.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: செயலில் உள்ள ஸ்ளாட் எண்ணிக்கை, செயலில் உள்ள பக்க எண்ணிக்கை, பயன்படுத்தப்பட்ட பைட்டுகள் மற்றும் புதிய பக்க தலைமொழி தொடக்கம்.

### தயார் அட்டவணை

`ReadyTable` 64 ஸ்ளாட் பிரிவுகளால் விளக்கி நிலையை சேமிக்கிறது; `READY_PER_SEG` ஒவ்வொரு பிரிவிலும் ஸ்ளாட் எண்ணிக்கை.

- `new` / `with_min_keep_seg`: அட்டவணையை உருவாக்குதல்; மற்றும் குறைந்தபட்சமாக வைத்திருக்க வேண்டிய பிரிவு எண்ணிக்கையை அமைத்தல்.
- `register` / `unregister`: விளக்கியை பதிவு செய்தும் `ReadyKey` மீட்டமைத்தல்; அல்லது விசை அடிப்படையில் நீக்கி தலைமொழியை முன்னேற்றவும்; சமீபத்தில் விடுவிக்கப்பட்ட ஸ்ளாட் முதலில் வழங்கப்படுகிறது; மற்றவை தாழ்ந்த காலி ஸ்ளாட்டை எடுக்கின்றன.
- `mark_ready`: தயார் பிட்கள் மற்றும் படிக்கக்கூடிய பைட் குறிப்பை இணைக்கிறது; படி-எழுது இருபுற விழிக்கப்பட்ட விழிப்பூட்டிகளை மீட்டமைக்கிறது.
- `take_rd_hint` / `peek_rd_hint`: படிக்கக்கூடிய பைட் குறிப்பை எடுப்பது அல்லது வாசிப்பது; வயதாகிய விசைகள் `None` மீட்டமை.
- `poll_read` / `poll_write`: தயார்நிலையில் இருந்தால் கேஷ் பிட்ட-மேப் மீட்டமை; அல்லையல்ல எனில் தற்போதைய விழிப்பூட்டியை பதிவு செய்தும் `Pending` மீட்டமை; வயதாகிய விசைகள் `Ready(None)` மீட்டமை.
- `clear_ready`: குறிப்பிட்ட தயார் பிட்களை அகற்று; படிக்கக்கூடிய பிட்களை அழிக்கும்போது பைட் குறிப்பையும் நிராகரிக்கவும்.
- `reclaim_idle`: முழுமையான பிரிவுகளை விடுவிக்கி பிரிவு எண்ணிக்கையை மீட்டமைக்கிறது; பensiஓன ஸ்ளாட்டுள்ள பிரிவுகள் வைக்கப்படுகின்றன.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: மூல குறிப்பான் மற்றும் செயல்பாடு புள்ளியியல்.

`ReadyMask` மூடிய 4-பிட் தொகுப்பு (`u8`-இல் சேமிக்கப்பட்டது); `EMPTY`, `READ`, `WRITE`, `EOF` மற்றும் `ERR` நிலையான பிட்கள்; `from_raw` தெரியாத பிட்களை நிராகரிக்கிறது; `raw`, `is_empty`, `has`, `has_any`, `union` மற்றும் `without` பிட் கணக்குகளை வழங்குகின்றன; மேலும் `BitOr`, `BitOrAssign` மற்றும் `BitAnd` செயல்படுத்தப்பட்டுள்ளன.

`ReadyKey` `idx` மற்றும் `r#gen` ஆகியவற்றால் ஆகும்; `encode` / `decode` 64-பிட் வார்த்தை மற்றும் விசைக்கு இடையே மாற்றுகிறது. தலைமொழி `GEN_MAX` (2³¹ − 1)-ஐ விட அதிகமல்ல; எல்லை அடைந்த ஸ்ளாட்டுகள் பensiஓன பிறகு மீண்டும் வழங்கப்படாது. `ReadySlot` `new`, `r#gen`, `rd_hint` மற்றும் `ready_mask` வழங்குகிறது.
