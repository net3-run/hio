[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Batayang layer ng hio runtime na mababa ang memorya, na nagbibigay ng tatlong istruktura para sa single-core na event loop: intrusive na wait chain, mga in-flight slot na pinamamahalaan nang pahina-pahina, at talahanayang nag-cache ng readiness state ng mga descriptor.

Hawak ng mga completion-type na system call ang mga buffer at istruktura ng platform hanggang sa pagbabalik nito, ngunit maaaring kanselahin muna ang task; kailangan ding alisin ng scheduler ang mga waker ayon sa pagkakasunud-sunod na first-in, first-out, at panatilihin sa user side ang mga edge event na minsan lamang iniulat ng kernel. Ang tatlong istruktura ay pag-aari lamang ng isang core at hindi ibinabahagi sa iba't ibang thread.

## Pangunahing Tampok

- Intrusive na wait chain: 16 byte ang `LinkNode`, at matatagpuan ito sa pamamagitan ng mga pointer paharap at pabalik at ng fixed offset; hindi pag-aari ng listahan ang mga elemento. Gumagamit ang `DrainGuard` ng sentinel para sa reentrancy-safe na first-in, first-out na pag-drain, at maaaring magpatuloy ang mga callback sa pag-queue pagkatapos ng sentinel.
- In-flight slot: eksaktong 64 byte ang `InFlightSlot`, nasa offset 0 ang `SlotCtx`, at maaaring direktang ibigay ng overlay structure ng platform ang address ng slot sa kernel.
- Orphan payload: sa pagkansela, inline na iniimbak ang mga payload na hindi hihigit sa 24 byte ang laki at hindi hihigit sa 8 byte ang alignment, habang naka-box ang iba pang payload; parehong inilalabas lamang ang mga ito kapag dumating ang completion, at nananatili pa rin sa may-aring core ang destruction.
- Paged slab: 4KB ang bawat pahina at naglalaman ito ng 64 slot; gumagamit ang bawat antas ng two-level na `u64` bitmap ng isang `trailing_zeros` upang mahanap ang bakanteng pahina at bakanteng slot.
- Adaptive na pag-reclaim: ginagamit ng `PagedSlab::reclaim_idle` ang integer EWMA upang tantyahin ang bilang ng aktibong slot, at mga pahina lamang na ganap na puno ang mask ang pinakakawalan nito.
- Pag-iwas sa ABA: itinataas ng pinakamataas na gen ng na-reclaim na pahina ang monotonic na `gen_floor`, nagsisimula ang bagong pahina mula sa mas mataas na gen, at hindi tatamaan ng huling completion ang muling ginamit na slot.
- Ready cache: hindi hihigit sa 48 byte ang `ReadySlot`, na nag-iimbak ng `ReadyMask`, bilang ng nababasang byte, at mga waker sa panig ng pagbasa at pagsulat; kailangan ding ganap na walang laman ang lahat ng slot para ma-reclaim ang segment.
- Pagtukoy ng liveness sa isang paghahambing: inilalagay ng slot ang gen nang walang pagbabago sa mababang 32 bit ng 64-bit na salita, at inilalaan ang pinakamataas na bit bilang free marker; tinatanggihan muna ang mga key na lampas sa `GEN_MAX`, at natutukoy sa isang paghahambing kung buhay pa ito. Hindi tumutugma ang bakanteng slot, retiradong slot, at walang lamang directory entry sa anumang key, kaya hindi makapapasok ang mga huling event at pekeng key.
- Cache ng pinakahuling slot: nananatili sa talahanayan ang pinakahuling naibigay o pinalayang slot kasama ang address at key nito; hindi binabasa ng pagpaparehistro at pag-urong nito ang direktoryo at hindi rin hinahawakan ang bitmap. Kapag isinara ang koneksyon, ang tinatamaan ay mismong cache line na pina-init noong tinanggap ang koneksyon.
- Walang panlabas na dependency: ginagamit lamang ang standard library at mga layout assertion ng `hio_trait`, nang hindi nagpapakilala ng lock, atomic, o shared type na tumatawid sa mga core.
- Layout sa compile time: itinatakda ng `assert_size!` at `assert_align!` ang laki sa byte at alignment ng mahahalagang istruktura.

## Ayos ng mga File

- `src/lib.rs`: mga export ng module; lahat ng pampublikong type ay ini-import mula sa crate root.
- `src/list.rs`: `LinkNode`, `IntrusiveList`, at `DrainGuard`.
- `src/slot.rs`: 64-byte na `InFlightSlot`, mga gen key, at orphan payload context.
- `src/paged.rs`: mga 4KB na pahina, two-level na bitmap, at page-level na pag-reclaim.
- `src/ready.rs`: mga ready slot na hanggang 48 byte, segment directory, at ready cache.
- `examples/slab_basic.rs`: kumpleto at mapapatakbong demo.

## Paggamit at Interface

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

Para sa kumpletong demo, tingnan ang [examples/slab_basic.rs](../../examples/slab_basic.rs)。

## Interface

### Intrusive na Listahan

Tinutukoy ng `LinkTarget` ang byte offset na `NODE_OFFSET` ng naka-embed na `LinkNode`; kapag na-link na ang value, kailangang manatiling nakapirmi ang address nito, na ginagawa sa demo gamit ang `Box` at pin.

Hindi pag-aari ng `IntrusiveList<T>` ang mga elemento; binabago lamang nito ang mga pointer ng node.

- `new` / `is_empty`: lumikha ng walang lamang listahan at suriin kung walang laman ito.
- `push_back` / `push_front`: i-link sa dulo o sa simula; tinitiyak ng caller na nakapirmi ang target at hindi ito naka-link sa ibang listahan.
- `peek_front` / `peek_back`: basahin ang unang at huling target nang hindi inaalis sa listahan.
- `pop_front` / `pop_back`: alisin sa listahan at ibalik ang target.
- `remove`: alisin ang tinukoy na target sa constant time; nagbabalik ng `false` kapag hindi ito naka-link.
- `detach_all`: kunin ang buong listahan sa constant time, at lilinisin ang orihinal na listahan.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: minarkahan ng sentinel sa dulo ng listahan ang hangganan ng kasalukuyang pag-drain, at mga elemento lamang bago ang sentinel ang pina-pop.

Naglalagay ang `DrainGuard::new` ng sentinel sa dulo ng listahan, at sunud-sunod na ibinabalik ng `pop_next` ang mga elemento bago ang sentinel; inaalis ang sentinel kapag na-destruct ang guard. Sa panahon ng pag-drain, maaari lamang mag-`push_back` o mag-`remove` ang mga callback; nalalagay ang mga bagong elemento pagkatapos ng sentinel at hindi pinahahaba ang kasalukuyang round.

### In-flight Slot

Ang `SlotState` ay `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan`, at `OrphanNotif`.

Fiksadong 64 byte ang `InFlightSlot`, at pinagsasama sa iisang byte ang state at orphan flag.

- `new`: lumikha ng bakanteng slot na may tinukoy na gen.
- `arm`: lumilipat ang slot mula sa free papunta sa `Submitted`, at itinatala ang uri ng operasyon at mga auxiliary flag.
- `register_waker` / `complete` / `complete_notif`: magrehistro ng waker at ilapat ang completion; pumapasok muna ang two-stage na operasyon sa `PendingNotif`, at gigising lamang matapos makumpleto ang ikalawang yugto.
- `take_result`: kunin ang result code at completion flag pagkatapos makumpleto.
- `abandon`: inililipat ang payload kapag itinapon ang task; inline na iniimbak ang mga payload na hindi hihigit sa 24 byte ang laki at hindi hihigit sa 8 byte ang alignment, habang naka-box ang iba. Nade-destruct lamang ang mga ito kapag dumating ang completion, at ang pagbabalik ng `true` ay nangangahulugang maaaring agad palayain ang slot.
- `abandon_keep_ctx`: kapag hawak pa rin ng kernel ang context overlay structure, binabago lamang ang state at hindi isinusulat ang payload.
- `reset_free`: linisin ang slot at isulong ang gen; kapag naubos na ang gen, iniuulat na hindi na ito maaaring gamitin muli.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: basahin ang state, mga flag, at gen.
- `ctx_raw_ptr` / `raw_ctx_ptr`: kunin ang raw address ng context; binabasa ng `gen_raw` / `is_free_raw` ang gen at free state nang hindi bumubuo ng reference.

Ang `SlotCtx` ay 32-byte na union, at tumutugma ang offset 0 nito sa address ng slot.

- `empty` / `is_inline`: lumikha ng walang lamang context at tukuyin kung maaaring ilagay nang inline ang payload.
- `raw_ptr`: raw 32-byte na view na ibinibigay sa platform.
- `store_orphan` / `drop_orphan`: isulat ang orphan payload at i-install ang destructor, o palayain ito sa may-aring core.

Binubuo ang `SlotKey` ng `idx` at `r#gen`, at nagko-convert ang `encode` / `decode` sa pagitan ng 64-bit na salita at key. Ang `CompleteAction` ay `None`, `Wake`, at `ReleaseSlot`.

### Paged Slab

Pinamamahalaan ng `PagedSlab` ang 64 in-flight slot gamit ang mga 4KB na pahina, ang `SLOT_PER_PAGE` ay bilang ng slot bawat pahina, at ang `Page` ay uri ng page layout na may compile-time na assertion na 4096 byte ang laki at 4096 ang alignment.

- `new` / `with_min_keep_page`: lumikha ng talahanayan at itakda ang pinakamababang bilang ng pahinang pananatilihin.
- `alloc` / `free`: maglaan ng naka-load na slot at ibalik ang key, o palayain ayon sa key; nire-retire ang mga slot na naubusan ng gen at hindi na ibinabalik sa free bitmap.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: kunin ayon sa key ang raw pointer, shared view, o exclusive view; nagbabalik ng `None` ang lipas nang key.
- `reclaim_idle`: tumatanggap ng monotonic na nanosecond clock, nagpapalaya ng mga ganap na walang lamang pahina ayon sa EWMA target, at nagbabalik ng bilang ng pahina.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: bilang ng aktibong slot, bilang ng aktibong pahina, mga byte na ginagamit, at panimulang gen para sa bagong pahina.

### Ready Table

Sine-save ng `ReadyTable` ang mga descriptor state gamit ang mga segment na may 64 slot, at ang `READY_PER_SEG` ay bilang ng slot bawat segment.

- `new` / `with_min_keep_seg`: lumikha ng talahanayan at itakda ang pinakamababang bilang ng segment na pananatilihin.
- `register` / `unregister`: magrehistro ng descriptor at ibalik ang `ReadyKey`, o mag-unregister ayon sa key at isulong ang gen; inuunang ibinibigay ang pinakahuling pinalayang slot, at ang pinakamababang bakanteng slot ang ginagamit sa iba pang kaso.
- `mark_ready`: pagsamahin ang mga readiness bit at readable byte hint, at ibalik ang mga ginising na waker sa panig ng pagbasa at pagsulat.
- `take_rd_hint` / `peek_rd_hint`: kunin o basahin ang readable byte hint; nagbabalik ng `None` ang lipas nang key.
- `poll_read` / `poll_write`: kung ready na, ibalik ang naka-cache na mask; kung hindi, irehistro ang kasalukuyang waker at ibalik ang `Pending`. Nagbabalik ng `Ready(None)` ang lipas nang key.
- `clear_ready`: alisin ang tinukoy na readiness bit; kapag inalis ang readable bit, itatapon din ang byte hint.
- `reclaim_idle`: palayain ang mga ganap na walang lamang segment at ibalik ang bilang ng segment; pinananatili ang mga segment na may retiradong slot.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: raw pointer at mga istatistika ng aktibidad.

Ang `ReadyMask` ay saradong 4-bit na set (na iniimbak bilang `u8`), at ang `EMPTY`, `READ`, `WRITE`, `EOF`, at `ERR` ay mga fixed bit; itinatapon ng `from_raw` ang mga hindi kilalang bit, nagbibigay ang `raw`, `is_empty`, `has`, `has_any`, `union`, at `without` ng mga bitwise operation, at ipinapatupad din ang `BitOr`, `BitOrAssign`, at `BitAnd`.

Binubuo ang `ReadyKey` ng `idx` at `r#gen`, at nagko-convert ang `encode` / `decode` sa pagitan ng 64-bit na salita at key. Hindi lalampas ang gen sa `GEN_MAX` (2³¹ − 1), at hindi na ibinibigay muli ang mga slot na umabot sa hangganan pagkatapos nitong ma-retire. Nagbibigay ang `ReadySlot` ng `new`, `r#gen`, `rd_hint`, at `ready_mask`.
