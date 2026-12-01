[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Haen sylfaenol cof-isel amser rhedeg hio, sy'n darparu tri strwythur ar gyfer dolen ddigwyddiadau un craidd: cadwyn aros ymwthiol, slotiau ar y gwaith a reolir gan dudalennau, a thabl sy'n cacheio cyflwr parodrwydd disgrifyddion.

Mae galwadau system math cwblhau yn dal byfferau a strwythurau platfform hyd nes iddynt ddychwelyd, ond gall tasg gael ei chanslo yn gynt; rhaid i'r trefnydd hefyd wagio'r deffrwyr yn y drefn gyntaf i mewn, gyntaf allan, a chadw'r digwyddiadau ymyl y mae'r cnewyllyn yn eu hadrodd unwaith yn unig ar ochr y defnyddiwr. Mae'r tri strwythur i gyd yn perthyn i un craidd yn unig, ac nid ydynt yn cael eu rhannu ar draws edafau.

## Nodweddion craidd

- Cadwyn aros ymwthiol: mae `LinkNode` yn cymryd 16 beit, wedi'i leoli gan bwyntwyr blaen/diôl a rhagosodiad sefydlog; nid yw'r rhestr gysylltiedig yn dal elfennau, mae `DrainGuard` yn defnyddio sentinel i gyflawni gwagio FIFO sy'n ddiogel rhag ailymyrraeth, a gall galwadau yn ôl barhau i ymuno â'r ciw ar ôl y sentinel.
- Slot ar y gwaith: mae `InFlightSlot` yn union 64 beit, mae `SlotCtx` ar offset 0, a gall strwythur gorchudd platfform drosglwyddo cyfeiriad y slot yn uniongyrchol i'r cnewyllyn.
- Llwyth amddifad: wrth ganslo, mae llwythi nad yw eu maint dros 24 beit ac nad yw eu haliniad dros 8 beit yn cael eu storio'n fewnol, a'r gweddill yn cael eu bocsio; dim ond pan fydd y cwblhad yn cyrraedd y cânt eu rhyddhau, ac mae'r distrywiwr yn dal ar y craidd perchennog.
- Bwrdd tudalennu: pob tudalen yn 4KB ac yn dal 64 slot; mae bitmap `u64` dwy lefel yn defnyddio `trailing_zeros` unwaith yr un i ddod o hyd i dudalen wag a slot gwag.
- Ailgylchu addasol: mae `PagedSlab::reclaim_idle` yn defnyddio EWMA cyfanrif i amcangyfrif nifer y slotiau byw, gan ryddhau dim ond tudalennau sydd â'u masg yn llawn.
- Atal ABA: mae cod mwyaf y dudalen a ailgylchwyd yn codi `gen_floor` monotonaidd; mae tudalennau newydd yn dechrau o god uwch, fel na fydd cwblhad hwyr yn taro slot a ailddefnyddiwyd.
- Cache parodrwydd: nid yw `ReadySlot` yn fwy na 48 beit, ac mae'n cadw `ReadyMask`, nifer y beit darllenadwy, a'r deffrwyr ar ochr darllen ac ochr ysgrifennu; mae adennill segment hefyd yn gofyn bod y slotiau i gyd yn wag.
- Prawf bywiol â chymhariaeth sengl: mae'r slot yn rhoi'r genhedlaeth yn union yn 32 did isaf gair 64 did, gan adael y did uchaf yn farc rhydd; gwrthodir allweddi sy'n fwy na `GEN_MAX` yn gyntaf, ac mae un gymhariaeth yn dangos a yw'r slot yn fyw; nid yw slotiau gweigion, slotiau wedi'u hymddeol, na chofnodion cyfeirlyfr gwag yn cyfateb i unrhyw allwedd, felly ni all digwyddiadau hwyr nac allweddi ffug ddod i mewn.
- Cache y slot diweddaraf: mae'r slot a ddosbarthwyd neu a ryddhawyd yn ddiweddar, ynghyd â'r cyfeiriad a'r allwedd, yn aros yn y tabl; nid yw ei gofrestru na'i ddadgofrestru yn darllen y cyfeirlyfr nac yn cyffwrdd â'r bitmap; wrth gau cysylltiad, yr union linell cache a gynheswyd wrth dderbyn y cysylltiad sy'n cael ei tharo.
- Dim dibyniaethau allanol: dim ond y llyfrgell safonol a honiadau cynllun `hio_trait` a ddefnyddir; nid yw'n cyflwyno clo, atomig na mathau a rennir ar draws creiddiau.
- Cynllun ar adeg cyfieithu: mae maint beit ac aliniad y strwythurau allweddol yn cael eu gosod gan `assert_size!` ac `assert_align!`.

## Cynllun ffeiliau

- `src/lib.rs`: allforion modiwl; mae'r holl fathau cyhoeddus yn cael eu mewnforio o wraidd y crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` a `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` 64 beit, allwedd genhedlaeth a chyd-destun llwyth amddifad.
- `src/paged.rs`: tudalennau 4KB, bitmap dwy lefel ac adennill ar lefel tudalen.
- `src/ready.rs`: slot parodrwydd hyd at 48 beit, cyfeirlyfr segment a cache parodrwydd.
- `examples/slab_basic.rs`: demo cwbl weithredadwy.

## Defnydd a rhyngwyneb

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

Am y demo llawn, gweler [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Rhyngwyneb

### Rhestr gysylltiedig ymwthiol

Mae `LinkTarget` yn nodi offset beit y `LinkNode` mewnosod, sef `NODE_OFFSET`; unwaith y bydd gwerth wedi'i gysylltu â'r rhestr, rhaid i'w gyfeiriad aros yn sefydlog, ac mae'r demo'n cyflawni hyn gyda `Box` ynghyd â phin.

Nid yw `IntrusiveList<T>` yn berchen ar elfennau; dim ond pwyntwyr y nodau y mae'n eu hailysgrifennu.

- `new` / `is_empty`: creu cadwyn wag a gwirio a yw'n wag.
- `push_back` / `push_front`: cysylltu yn y gynffon neu yn y pen; mae'r galwr yn sicrhau bod y targed yn sefydlog ac nad yw eisoes wedi'i gysylltu â rhestr arall.
- `peek_front` / `peek_back`: darllen y targed cyntaf neu'r un olaf heb ei ddatgysylltu o'r rhestr.
- `pop_front` / `pop_back`: datgysylltu o'r rhestr a dychwelyd y targed.
- `remove`: datgysylltu targed penodedig mewn amser cyson; os nad yw yn y rhestr, dychwelir `false`.
- `detach_all`: cymryd y gadwyn gyfan mewn amser cyson, gan wagio'r gadwyn wreiddiol.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: mae sentinel yn nodi ffin y gwagio presennol ar ddiwedd y gadwyn, a dim ond yr elfennau o flaen y sentinel a gaiff eu popio.

Mae `DrainGuard::new` yn crogi sentinel ar ddiwedd y gadwyn, ac mae `pop_next` yn dychwelyd yr elfennau o flaen y sentinel un ar ôl y llall; pan fydd y gwarchodwr yn cael ei ddistrywio, tynnir y sentinel. Yn ystod y gwagio, dim ond `push_back` neu `remove` a gaiff galwadau yn ôl eu defnyddio; bydd elfennau newydd yn disgyn ar ôl y sentinel ac ni fyddant yn ymestyn y rownd hon.

### Slotiau ar y gwaith

`SlotState` yw `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` ac `OrphanNotif`.

Mae `InFlightSlot` yn 64 beit sefydlog, gyda'r cyflwr a'r marc amddifad wedi'u gwasgu i'r un beit.

- `new`: creu slot gwag â chenhedlaeth benodedig.
- `arm`: mae'r slot yn symud o fod yn wag i `Submitted`, gan gofnodi math y gweithrediad a'r marc ategol.
- `register_waker` / `complete` / `complete_notif`: cofrestru deffrwr a chymhwyso'r cwblhad; mae gweithrediad dau gam yn mynd i `PendingNotif` yn gyntaf, ac yn deffro ar ôl i'r ail gam gwblhau.
- `take_result`: ar ôl cwblhau, tynnu'r cod canlyniad a'r marc cwblhau.
- `abandon`: trosglwyddo'r llwyth pan fydd y dasg yn cael ei gollwng; mae llwythi nad yw eu maint dros 24 beit ac nad yw eu haliniad dros 8 beit yn cael eu storio'n fewnol, a'r gweddill yn cael eu bocsio; dim ond pan fydd y cwblhad yn cyrraedd y cânt eu distrywio, ac mae dychwelyd `true` yn golygu y gellir rhyddhau'r slot ar unwaith.
- `abandon_keep_ctx`: pan fydd y cnewyllyn yn dal strwythur gorchudd y cyd-destun, newidir y cyflwr yn unig ac ni ysgrifennir y llwyth.
- `reset_free`: clirio'r slot a symud y genhedlaeth ymlaen; pan fydd y genhedlaeth wedi darfod, adroddir nad yw'r slot yn ailddefnyddiadwy.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: darllen cyflwr, marcwyr a'r genhedlaeth.
- `ctx_raw_ptr` / `raw_ctx_ptr`: cael cyfeiriad crai'r cyd-destun; mae `gen_raw` / `is_free_raw` yn darllen y genhedlaeth a'r cyflwr gwag heb ffurfio cyfeirnod.

Mae `SlotCtx` yn undeb 32 beit, ac mae offset 0 yn cyd-fynd â chyfeiriad y slot.

- `empty` / `is_inline`: creu cyd-destun gwag, a phenderfynu a ellir storio'r llwyth yn fewnol.
- `raw_ptr`: golwg crai 32 beit i'w rhoi i'r platfform.
- `store_orphan` / `drop_orphan`: ysgrifennu llwyth amddifad a gosod distrywiwr, neu ei ryddhau ar y craidd perchennog.

Mae `SlotKey` yn cynnwys `idx` a `r#gen`; mae `encode` / `decode` yn trosi rhwng gair 64 did ac allwedd. `CompleteAction` yw `None`, `Wake` a `ReleaseSlot`.

### Bwrdd tudalennu

Mae `PagedSlab` yn rheoli 64 slot ar y gwaith mewn tudalennau 4KB; `SLOT_PER_PAGE` yw nifer y slotiau fesul tudalen; `Page` yw'r math cynllun tudalen, gyda honiad adeg cyfieithu ei fod yn 4096 beit ac wedi'i alinio i 4096.

- `new` / `with_min_keep_page`: creu tabl a gosod y nifer lleiaf o dudalennau i'w cadw.
- `alloc` / `free`: dyrannu slot sydd wedi'i lwytho a dychwelyd allwedd, neu ryddhau drwy allwedd; mae slotiau sydd â'u cenhedlaeth wedi darfod yn ymddeol ac ni ddychwelant i'r bitmap gwag.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: cael pwyntydd crai, golwg a rennir neu olwg unigryw drwy allwedd; mae allweddau sydd wedi dod i ben yn dychwelyd `None`.
- `reclaim_idle`: derbyn cloc monotonaidd mewn nanosecennau, rhyddhau tudalennau cwbl wag yn ôl targed EWMA a dychwelyd nifer y tudalennau.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: nifer y slotiau byw, nifer y tudalennau byw, y beit a ddefnyddir, a man cychwyn cenhedlaeth tudalennau newydd.

### Tabl parodrwydd

Mae `ReadyTable` yn cadw cyflwr disgrifyddion mewn segmentau o 64 slot; `READY_PER_SEG` yw nifer y slotiau fesul segment.

- `new` / `with_min_keep_seg`: creu tabl a gosod y nifer lleiaf o segmentau i'w cadw.
- `register` / `unregister`: cofrestru disgrifydd a dychwelyd `ReadyKey`, neu ddadgofrestru drwy allwedd a chynyddu'r genhedlaeth; mae'r slot a ryddhawyd fwyaf diweddar yn cael ei ddosbarthu'n gyntaf, a'r gweddill yn cymryd y slot gwag isaf.
- `mark_ready`: cyfuno'r did parodrwydd a'r awgrym beit darllenadwy, a dychwelyd y deffrwyr a ddeffrwyd ar ochr darllen ac ochr ysgrifennu.
- `take_rd_hint` / `peek_rd_hint`: cymryd neu ddarllen yr awgrym beit darllenadwy; mae allweddau sydd wedi dod i ben yn dychwelyd `None`.
- `poll_read` / `poll_write`: os yw eisoes yn barod, dychwelir y masg cache; fel arall, cofrestru'r deffrwr presennol a dychwelyd `Pending`; mae allweddau sydd wedi dod i ben yn dychwelyd `Ready(None)`.
- `clear_ready`: tynnu'r did parodrwydd penodedig; wrth glirio'r did darllenadwy, taflir yr awgrym beit hefyd.
- `reclaim_idle`: rhyddhau segmentau cwbl wag a dychwelyd nifer y segmentau; cedwir segmentau sy'n cynnwys slotiau wedi'u hymddeol.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: pwyntydd crai ac ystadegau byw.

Mae `ReadyMask` yn set gaeëdig o 4 did (a storiwyd fel `u8`); mae `EMPTY`, `READ`, `WRITE`, `EOF` ac `ERR` yn didau sefydlog; mae `from_raw` yn taflu didau anhysbys, ac mae `raw`, `is_empty`, `has`, `has_any`, `union` a `without` yn darparu gweithrediadau did; hefyd gweithredir `BitOr`, `BitOrAssign` a `BitAnd`.

Mae `ReadyKey` yn cynnwys `idx` a `r#gen`; mae `encode` / `decode` yn trosi rhwng gair 64 did ac allwedd. Nid yw'r genhedlaeth yn fwy na `GEN_MAX` (2³¹ − 1); ar ôl i slot gyrraedd y brig, mae'n ymddeol ac ni chaiff ei ddanfon mwyach. Mae `ReadySlot` yn darparu `new`, `r#gen`, `rd_hint` a `ready_mask`.
