[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Arrann bhunait ìosal-chuimhneachaidh na hio-rèit, a bheir triùir structaran don chearcall-tachartais aon-chrois: slabhraidh feitheachd ionnsrachaidh, sleatan air a' bhealach le riaghladh dhuilleagan, agus càch-dhealbhadh staid-deiseil nan dealbhadairean.

Bhon a thig gairm siostain crìochnachaidh air ais, bidh i a' cumail air a' bhuifear is structaran fo-suidheachaidh; faodaidh tasg, ge-ta, a bhith air a chur às an toiseach. Feumaidh an t-eagrachadair drèanadh nan smachadairean deigh ann an òrdugh FIFU, agus tachartasan-oir a chruthaicheas a' chiùl aon uair a chumail air taobh a' chleachdaiche. Tha gach fear de na trì structaran a' buntainn do aon chrith a-mhàin, chan eil iad air an co-roinnidh eadar snàithleanan.

## Feartan cridhe

- Slabhraidh feitheachd ionnsrachaidh: bheir `LinkNode` 16 bhiotag, stèidhichte le comharran roimh is às dèidh is sgaoileadh stèillte; chan eil an t-slabhraidh a' cumail eileaman, bidh `DrainGuard` a' cleachdadh sentary airson drèanadh FIFU sàbhailte gu ath-ruaidh, agus faodaidh gluais air ais ceangal a dhèanamh às dèidh na sentary.
- Sleatan air a' bhealach: bidh `InFlightSlot` dìreach 64 bhiotag, tha `SlotCtx` aig sgaoileadh 0, agus faodaidh structar cuairt fo-suidheachaidh seachdainn seòladh an sleit gu dìreach don chiùl.
- Cèile naibeachd: nuair a thathar a' cur às, chumaidh iad cèilean nach eil nas motha na 24 bhiotag is co-thaobhadh nach eil nas motha na 8 bhiotag ann an dòigh inntinn, agus bogsaich iad a' chèile eile; thèid an dà chuid a sgaoileadh nuair a ruigeas an crìochnachadh a-mhàin, agus tha an sgrios a' fuireach air crith uallaich.
- Bann dhuilleagan: 4KB gach duilleag, 64 sleit gach duilleag; bidh gach bitmap dà-ùrlair `u64` a' cleachdadh aon `trailing_zeros` gus duilleag saor is sleit shaor a lorg.
- Glacadh gèillidh: bidh `PagedSlab::reclaim_idle` a' cleachdadh EWMA slàn gus àireamh nan sleatan gnìomhach a mheòrachadh, agus chan eil e a' sgaoileadh ach dhuilleagan le measan làn.
- Dìon ABA: bidh ginealach as motha nan dhuilleagan air an glacadh a' togail `gen_floor` monotoneach, bidh dhuilleagan ùra a' tòiseachadh bho ghinealach nas àirde, agus cha bhuail crìochnachadh seann sleitan air an ath-chleachd.
- Càch-deiseil: chan eil `ReadySlot` nas motha na 48 bhiotag, a' cumail `ReadyMask`, àireamh nan bhiotagan leughail is smachadairean-deigh air an dà thaobh leugh is sgrìobh; feumaidh glacadh earrannan cuideachd gun a bhith sleit saor.
- Dearbhadh-beatha aon-choimeas: cuiridh an sleit a ghinealach mar a tha anns na 32 bith as ìsle de fhacal 64-bith, ris an bith as àirde air a chumail mar chomharra-saor; thèid luchan os cionn `GEN_MAX` a dhiùltadh a' chiad, aon choimeas gu leòr gus beatha a dhearbhadh, chan eil sleitan saora, sleitan air an sgarbhaigeadh no earrannan fàna a' freagairt air luch sam bith, chan fhaighear tachartasan seann no luchan brònach a-steach.
- Càch-sleit mu dheireadh: am sleit mu dheireadh a chaidh a lìbhrigeadh no a sgaoileadh, còmhla ris an t-seòladh is an luch, a fuireach san t-èist; chan eil an t-aistearachd is an toirt air falbh a' leughadh an t-earrann no a' bualadh bitmaps; nuair a chaidh ceangal a dhùnadh, bhuail e gu dearb air an loidhne-càich a chaidh a theodhachadh nuair a ghabh an ceangal.
- Gun bheairt às-mhùthach: a' cleachdadh an leabharlann stannardach is dearbhadhan-cruna `hio_trait` a-mhàin, gun luagan, gun atomach no seòrsan co-roinneach eadar chridhean.
- Cruith aig ùine còdair: bheir `assert_size!` is `assert_align!` mheud-bhiotag is co-thaobhadh stèillte do structaran chudromach.

## Cruth faidhlichean

- `src/lib.rs`: sgaoileadh modalan, thèid a h-uile seòrsach fosgailte a thogail bho fhreumh a' chrate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` is `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` 64 bhiotag, luchan-ginealaich is cunntas cèile-naibeachd.
- `src/paged.rs`: dhuilleagan 4KB, bitmaps dà-ùrlair is glacadh aig ìre dhuilleag.
- `src/ready.rs`: sleitan-deiseil fo 48 bhiotag, earrannan is càch-deiseil.
- `examples/slab_basic.rs`: sealladh slàn a dh'fhaodas a rith.

## Cleachdadh is eadar-aghaidh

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

Faodar sealladh slàn fhaicinn aig [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Eadar-aghaidh

### Slabhraidh ceangail ionnsrachaidh

Bheir `LinkTarget` a shgaoileadh-bhiotag `NODE_OFFSET` air `LinkNode` a tha taobh a-staigh; aon uair 's gu bheil luach air a cheangal, feumaidh e an seòladh stèillte a chumail – bidh an t-sealladh a' cleachdadh `Box` is pin gus a choileadhs.

Chan eil `IntrusiveList<T>` a' cumail eileaman, ach a' sgrìobhadh comharran-nod a-mhàin.

- `new` / `is_empty`: cruthachadh slabhraidh fhalamh is dearbhadh fhalamh.
- `push_back` / `push_front`: ceangal aig an deireadh no aig an toiseach, bidh an gairmiche a' dèanamh cinnteach gu bheil am targaid stèillte is nach eil e ceangailte ri slabhraidh eile.
- `peek_front` / `peek_back`: leughadh targaid aig an toiseach no an deireadh gun a dhol a-mach às an t-slabhraidh.
- `pop_front` / `pop_back`: toirt a-mach às an t-slabhraidh is a tilleadh an targaid.
- `remove`: toirt air falbh an targaid shònraichte san àm stèillte, a' tilleadh `false` ma chaill e ceangal.
- `detach_all`: toirt air falbh an t-slabhraidh slàn san àm stèillte, bidh an t-slabhraidh thùail fhalamh.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: bidh an sentinel a' comharrachadh crìoch a' drèanaidh aig deireadh na slabhraidh, a' toirt a-mach eileamanan ro an sentinel a-mhàin.

Bidh `DrainGuard::new` a' ceangal sentinel aig deireadh na slabhraidh, bidh `pop_next` a' tilleadh eileamanan ro an sentinel ann an òrdugh; nuair a bhios an dìon air a sgrios, thèid an sentinel a thoirt air falbh. Feadhainn na drèanaidh, chan urrainn do ghluidsh air ais ach `push_back` no `remove` a dhèanamh, bidh eileamanan ùra a' fàgail às dèidh na sentinel, cha n-èiridh iad an turas seo a mhòdachadh.

### Sleatan air a' bhealach

Tha `SlotState` aig `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` is `OrphanNotif`.

Tha `InFlightSlot` stèillte aig 64 bhiotag, staid is comharra-naibeachd air an cuasach anns a' bhiotag aon.

- `new`: cruthachadh sleit shaor le ginealach shònraichte.
- `arm`: bho sheit shaor gu `Submitted`, a' toirt a-steach seòrsa gnìomha is comharra-còmhla.
- `register_waker` / `complete` / `complete_notif`: a' clàradh smachadair-deigh, a' cur crìochnachadh an sàs; bidh gnìomhan dà-ùrlair a' dol a-steach do `PendingNotif` an toiseach, an dèidh sin bidh an dàrna ùrlar a' cur às.
- `take_result`: às dèidh crìochnachaidh, a' togail cod-toraidh is comharra-crìochnachaidh.
- `abandon`: nuair a thèid tasg a chur an cèill, seachdainn na cèile; cèilean nach eil nas motha na 24 bhiotag is co-thaobhadh nach eil nas motha na 8 bhiotag air an cumail inntinn, an fheadhainn eile air an bogsach, chan eil sgrios ach nuair a ruigeas crìochnachadh, a' tilleadh `true` a ciallachadh gu bheil an sleit deiseil airson a sgaoileadh sa bhad.
- `abandon_keep_ctx`: nuair a tha an ciùl a' cumail structar-cuairt cunntas fhathast, atharraich staid a-mhàin, chan eil sgrìobhadh cèile.
- `reset_free`: glan an sleit is tog ginealach; nuair a bheir ginealach slàn deireadh, thoir aithris nach eil e rim faighinn airson ath-chleachd.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: leughadh staid, comharran is ginealach.
- `ctx_raw_ptr` / `raw_ctx_ptr`: faigh seòladh-amh a' chunntais; bidh `gen_raw` / `is_free_raw` a' leughadh ginealach is staid-saor gun iomradh a chruthachadh.

Tha `SlotCtx` na cho-thaobh 32 bhiotag, tha sgaoileadh 0 a' freagairt ri seòladh a' sleit.

- `empty` / `is_inline`: cruthachadh cunntas fhalamh, a' dearbhadh a bheil cèile rim chumail inntinn.
- `raw_ptr`: seachdainn sealladh-amh 32 bhiotag don fhò-suidheachadh.
- `store_orphan` / `drop_orphan`: sgrìobh cèile-naibeachd is cuir sgrios a-steach, no sgaoil air an crith-uallaich.

Tha `SlotKey` air a dhèanamh de `idx` is `r#gen`, bidh `encode` / `decode` a' tionndadh eadar facal 64-bith is luch. Tha `CompleteAction` aig `None`, `Wake` is `ReleaseSlot`.

### Bann dhuilleagan

Bidh `PagedSlab` a' riaghladh 64 sleit air a' bhealach ann an dhuilleagan 4KB, `SLOT_PER_PAGE` àireamh sleitan gach duilleag, `Page` seòrsa-cruith dhuilleag, dearbhte aig ùine còdair mar 4096 bhiotag le co-thaobhadh 4096.

- `new` / `with_min_keep_page`: cruthachadh an taib, is stèidheachadh an àireamh as ìsle de dh'ùghdarrasan ri chumail.
- `alloc` / `free`: sgaoileadh sleit air a ladan a' tilleadh luch, no sgaoileadh a rèir luch; sleitan le ginealach chaite air an sgarbhaigeadh, chan till iad ris an bitmap-shaor.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: aig luch faigh seòladh-amh, sealladh co-roinn no sealladh dreacha; bidh luch seann a' tilleadh `None`.
- `reclaim_idle`: a' gabhail a' chloc nanos monotoneach, a' sgaoileadh dhuilleagan làn-shaor a rèir targaid EWMA is a' tilleadh àireamh dhuilleagan.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: àireamh sleitan gnìomhach, àireamh dhuilleagan gnìomhach, bhiotagan ann an cleachdadh, is toiseach-ginealach dhuilleagan ùra.

### Càch-deiseil

Bidh `ReadyTable` a' cumail staid dealbhadairean ann an earrannan 64 sleit, `READY_PER_SEG` àireamh sleitan gach earrann.

- `new` / `with_min_keep_seg`: cruthachadh an taib, is stèidheachadh an àireamh as ìsle de earrannan ri chumail.
- `register` / `unregister`: a' clàradh dealbhadair a' tilleadh `ReadyKey`, no a' toirt air falbh a rèir luch a' togail ginealach; bidh am sleit saor mu dheireadh a' lìbhrigeadh an toiseach, bidh an fheadhainn eile a' gabhail a' chùis saor as ìsle.
- `mark_ready`: a' cur ris na bith-deiseil is comharra-bhiotagan leughail, a' tilleadh smachadairean-deigh a chaidh a dhèanamh beò air an dà thaobh leugh is sgrìobh.
- `take_rd_hint` / `peek_rd_hint`: tog no leugh comharra-bhiotagan leughail, bidh luch seann a' tilleadh `None`.
- `poll_read` / `poll_write`: ma tha deiseil, till measan-càich; ma tha, clàraich smachadair-deigh làithigh is till `Pending`; bidh luch seann a' tilleadh `Ready(None)`.
- `clear_ready`: toirt air falbh bith-deiseil shònraichte; nuair a thathar a' glanadh bith-leughail, thèid comharra-bhiotagan a sgaoileadh cuideachd.
- `reclaim_idle`: sgaoileadh earrannan fhalamh a' tilleadh àireamh earrannan, bidh earrannan le sleitan air an sgarbhaigeadh air an cumail.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: seòladh-amh is staitistig ghnìomhach.

Tha `ReadyMask` na chosgaidh dùinte 4-bhit (air a chumail mar `u8`), bidh `EMPTY`, `READ`, `WRITE`, `EOF` is `ERR` nan bith stèillte; bidh `from_raw` a' toirt air falbh bith neo-aithnichte, bidh `raw`, `is_empty`, `has`, `has_any`, `union` is `without` a' toirt obrachadh-bith, is bidh `BitOr`, `BitOrAssign` is `BitAnd` air an cur an sàs.

Tha `ReadyKey` air a dhèanamh de `idx` is `r#gen`, bidh `encode` / `decode` a' tionndadh eadar facal 64-bith is luch. Chan eil ginealach os cionn `GEN_MAX` (2³¹ − 1), bidh sleitan a' ruighinn an ìre as àirde air an sgarbhaigeadh is chan eil iad air an lìbhrigeadh tuilleadh. Bidh `ReadySlot` a' toirt `new`, `r#gen`, `rd_hint` is `ready_mask`.
