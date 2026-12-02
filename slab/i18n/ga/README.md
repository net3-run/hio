[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Ciseal bunchúiseach ísealchuimhne reachtime hio, a sholáthraíonn trí struchtúr do lúb imeachta aonchroí: slabhra feithimh ionrach, slotaí i bhfeidhm arna mbainistíocht le leathanaigh, agus tábla a thaisceann staideanna réidhe tuairisceoirí.

Coinníonn glaonna córais de chineál comhlánaithe maoláin agus struchtúir ardáin go dtí go bhfilleann siad, ach d'fhéadfaí an tasc a chealú ar dtús; ní mór don sceidealóir freisin na dúisitheoirí a fholmhú in ord FIFO, agus na himeachtaí imill a thuairiscíonn an eithne uair amháin a choinneáil ar thaobh an úsáideora. Ní bhaineann na trí struchtúr ach le croí amháin, agus ní roinntear iad thar snáitheanna.

## Príomhghnéithe

- Slabhra feithimh ionrach: `LinkNode` 16 bheart, suite le pointeoirí roimhe agus ina dhiaidh agus fritháireamh seasta; ní shealbhaíonn an liosta nasctha na heilimintí, úsáideann `DrainGuard` faire chun folmhú FIFO atá sábháilte ó athiontráil a chur i bhfeidhm, agus is féidir le haisghairm leanúint de bheith ag cur sa scuaine i ndiaidh an fhaire.
- Slota i bhfeidhm: `InFlightSlot` 64 bheart go díreach, tá `SlotCtx` ag fritháireamh 0, agus is féidir le struchtúr forleagain ardáin seoladh an tslota a thabhairt go díreach don eithne.
- Pálasta dílleachta: ag cealú, stóráiltear go hinlíne pálastaí nach sáraíonn 24 bheart agus nach sáraíonn a n-ailíniú 8 mbeart; cuirtear an chuid eile de na pálastaí i mboscaí; ní scaoiltear ceachtar acu ach nuair a thagann an comhlánú, agus fanann an scrios ar an gcroí úinéara.
- Leac leathanach: 4KB in aghaidh an leathanaigh, 64 slota ina gceann; aimsíonn mapa giotán `u64` dhá leibhéal leathánach folamh agus slota folamh le `trailing_zeros` amháin an ceann.
- Aisghabháil oiriúnaitheach: úsáideann `PagedSlab::reclaim_idle` EWMA slánuimhir chun meastachán a dhéanamh ar líon na slotaí gníomhacha, agus ní scaoiltear ach leathanaigh a bhfuil a masc lán go hiomlán.
- Frith-ABA: ardaíonn an ghiniúint is mó de leathanaigh aisghabhála an `gen_floor` monatóineach, tosaíonn leathanaigh nua ó ghiniúint níos airde, agus ní bhuailfidh comhlánú déanach slota athúsáidte.
- Taisce réidhe: ní sháraíonn `ReadySlot` 48 bheart; stórálann sé `ReadyMask`, líon na mbeart inléite, agus na dúisitheoirí ar an dá thaobh léimh agus scríofa; éilíonn aisghabháil deighleog freisin go mbeadh na slotaí go hiomlán folamh.
- Cinneadh beatha le comparáid amháin: cuireann an slota an ghiniúint mar atá sí sna 32 ghiotán íochtaracha d'fhocal 64 giotán, agus fágtar an giotán is airde mar mharcáil shaor; diúltaítear do eochracha atá os cionn `GEN_MAX` roimh ré, agus is le comparáid amháin a chinntear an bhfuil siad beo; ní mheaitseálann slotaí saora, slotaí scortha ná iontrálacha eolaire folamh aon eochair, agus ní féidir le himeachtaí déanacha ná eochracha bréagacha teacht isteach.
- Taisce an tslota is déanaí: fanann an slota is déanaí a seachadadh nó a scaoileadh, mar aon lena sheoladh agus lena eochair, sa tábla; ní léann a chlárú ná a dhíchlárú an t-eolaire, ní bhaineann sé leis an mapa giotán; nuair a dhúntar nasc, is é go díreach an líne taisce a réamhthéitear agus an nasc á ghlacadh a bhuailtear.
- Gan spleáchas seachtrach: ní úsáidtear ach an leabharlann chaighdeánach agus dearbhuithe leagtha `hio_trait`, ní thugtar isteach glais, adamh ná cineálacha comhroinnte traschroí.
- Leagan amach ag am tiomsaithe: socraítear méid beart agus ailíniú na struchtúr ríthábhachtach le `assert_size!` agus `assert_align!`.

## Leagan Amach na gComhad

- `src/lib.rs`: easpórtálacha modúl; allmhairítear na cineálacha poiblí go léir ó fhréamh an chráta.
- `src/list.rs`: `LinkNode`, `IntrusiveList` agus `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` 64 bheart, eochair ghiniúna agus comhthéacs pálasta dílleachta.
- `src/paged.rs`: leathanaigh 4KB, mapa giotán déchéimeach agus aisghabháil ar leibhéal leathanach.
- `src/ready.rs`: slotaí réidhe faoi bhun 48 bheart, eolaire deighleog agus taisce réidhe.
- `examples/slab_basic.rs`: taispeántas iomlán inrite.

## Úsáid agus Comhéadan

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

Tá an taispeántas iomlán le feiceáil i [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Comhéadan

### Liosta Ionrach

Sonnaíonn `LinkTarget` an fritháireamh beart `NODE_OFFSET` de `LinkNode` leabaithe; a luaithe a chuirtear luach isteach sa liosta caithfidh sé fanacht ag seoladh seasta, agus déantar é seo sa taispeántas le `Box` móide pin.

Ní shealbhaíonn `IntrusiveList<T>` na heilimintí, ní athscríobhann sé ach na pointeoirí nóid.

- `new` / `is_empty`: cruthaíonn sé slabhra folamh agus seiceálann folamh.
- `push_back` / `push_front`: cuireann siad isteach ag an deireadh nó ag an tosach, cinntíonn an glaonnaí go bhfuil an sprioc seasta agus nach bhfuil sé nasctha le slabhra eile.
- `peek_front` / `peek_back`: léann siad an sprioc ag an tosach agus ag an deireadh gan í a bhaint den slabhra.
- `pop_front` / `pop_back`: baineann siad den slabhra agus filleann siad an sprioc.
- `remove`: baineann sé an sprioc ainmnithe in am tairiseach, filleann sé `false` mura bhfuil sé nasctha.
- `detach_all`: tógann sé an slabhra iomlán in am tairiseach, agus glantar an slabhra bunaidh.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: marcálann an faire teorainn an bhabhta fholmhaithe seo ag deireadh an tslabhra; ní thógtar amach ach na heilimintí roimh an bhfaire.

Cuireann `DrainGuard::new` faire ag deireadh an tslabhra, filleann `pop_next` na heilimintí roimh an bhfaire ceann i ndiaidh a chéile; baineann scrios an gharda an faire. Le linn an fholmhaithe ní féidir leis an aisghairm ach `push_back` nó `remove` a dhéanamh; tagann eilimintí nua i ndiaidh an fhaire, agus ní chuireann siad síneadh leis an mbabhta seo.

### Slotaí i bhFeidhm

Is iad `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` agus `OrphanNotif` na luachanna atá ag `SlotState`.

Tá `InFlightSlot` seasta ag 64 bheart, agus tá an staid agus an marc dílleachta pacáilte isteach sa bheart céanna.

- `new`: cruthaíonn sé slota saor le giniúint ainmnithe.
- `arm`: téann an slota ó shaor go `Submitted`, déanann sé an cineál oibríochta agus marcanna coimhdeacha a thaifead.
- `register_waker` / `complete` / `complete_notif`: cláraíonn siad dúisitheoir, cuireann siad comhlánú i bhfeidhm; téann oibríocht dhá chéim go `PendingNotif` ar dtús, agus dúisítear í nuair a chríochnaíonn an dara céim.
- `take_result`: tar éis an chomhlánaithe, tógann sé an cód toraidh agus an marc comhlánaithe amach.
- `abandon`: nuair a chaitear an tasc amach, aistrítear an t-ualach; stóráiltear go hinlíne ualach nach sáraíonn 24 bheart agus a bhfuil a ailíniú faoi bhun 8 mbeart, cuirtear an chuid eile de na hualaí i mbosca, ní scriostar é go dtí go dtagann an comhlánú, agus ciallaíonn `true` gur féidir an slota a scaoileadh láithreach.
- `abandon_keep_ctx`: nuair a bhíonn struchtúr forleagain an chomhthéacs fós ag an eithne, ní athraítear ach an staid, ní scríobhtar an t-ualach.
- `reset_free`: glanann sé an slota agus cuireann sé an ghiniúint chun cinn; nuair a ídítear an ghiniúint, tuairiscítear nach féidir é a athúsáid.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: léann siad an staid, na marcanna agus an ghiniúint.
- `ctx_raw_ptr` / `raw_ctx_ptr`: faigheann siad seoladh amh an chomhthéacs; léann `gen_raw` / `is_free_raw` an ghiniúint agus an staid shaor gan tagairt a chruthú.

Is aontas 32 bheart é `SlotCtx`, agus tagann fritháireamh 0 le seoladh an tslota.

- `empty` / `is_inline`: cruthaíonn sé comhthéacs folamh, agus socraíonn sé an féidir an t-ualach a stóráil go hinlíne.
- `raw_ptr`: an radharc amh 32 bheart a thugtar don ardán.
- `store_orphan` / `drop_orphan`: scríobhann siad ualach dílleachta agus suiteálann siad scrios, nó scaoileann siad ar an gcroí úinéara é.

Tá `SlotKey` comhdhéanta de `idx` agus `r#gen`; tiontaíonn `encode` / `decode` idir focal 64 giotán agus eochair. Is iad `None`, `Wake` agus `ReleaseSlot` na luachanna atá ag `CompleteAction`.

### Leac Leathanach

Bainistíonn `PagedSlab` 64 slota i bhfeidhm le leathanaigh 4KB; is é `SLOT_PER_PAGE` líon na slotaí in aghaidh an leathanaigh, is é `Page` an cineál leagtha leathanaigh, agus dearbhaítear ag am tiomsaithe go bhfuil sé 4096 bheart agus ailínithe le 4096.

- `new` / `with_min_keep_page`: cruthaíonn sé an tábla agus socraíonn sé an t-íoslíon leathanach atá le coinneáil.
- `alloc` / `free`: leithdháileann sé slota atá lódáilte agus filleann sé an eochair, nó scaoileann sé de réir na heochrach; téann slotaí a bhfuil a nginiúint ídithe ar scor, agus ní thagann siad ar ais chuig an mapa giotán saor níos mó.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: faigheann siad amhphointeoir, radharc roinnte nó radharc eisiach de réir eochrach; filleann eochracha as dáta `None`.
- `reclaim_idle`: glacann sé le clog monatóineach nanasoicind, scaoileann sé leathanaigh atá go hiomlán folamh de réir sprice EWMA agus filleann sé líon na leathanach.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: líon na slotaí gníomhacha, líon na leathanach gníomhach, bearta atá á n-úsáid agus tús ghiniúint na leathanach nua.

### Tábla Réidhe

Stórálann `ReadyTable` staideanna tuairisceoirí i ndeighleoga 64 slota; is é `READY_PER_SEG` líon na slotaí in aghaidh an deighleog.

- `new` / `with_min_keep_seg`: cruthaíonn sé an tábla agus socraíonn sé an t-íoslíon deighleog atá le coinneáil.
- `register` / `unregister`: cláraíonn sé tuairisceoir agus filleann sé `ReadyKey`, nó díchláraíonn sé de réir eochrach agus cuireann sé an ghiniúint chun cinn; seachadtar an slota is déanaí a scaoileadh ar dtús, agus tógtar an slota saor is ísle do na cinn eile.
- `mark_ready`: comhcheanglaíonn sé giotáin réidhe agus leideanna beart inléite, agus filleann sé na dúisitheoirí a dúisíodh ar an dá thaobh léimh agus scríofa.
- `take_rd_hint` / `peek_rd_hint`: tógann sé nó léann sé leid na mbeart inléite; filleann eochracha as dáta `None`.
- `poll_read` / `poll_write`: má tá sé réidh cheana féin, filleann sé an mhasc thaiscthe, murach sin cláraíonn sé an dúisitheoir reatha agus filleann sé `Pending`; filleann eochracha as dáta `Ready(None)`.
- `clear_ready`: baineann sé an giotán réidhe ainmnithe; nuair a ghlantar an giotán inléite, caitear an leid beart amach freisin.
- `reclaim_idle`: scaoileann sé deighleoga atá go hiomlán folamh agus filleann sé líon na ndeighleog; coinnítear deighleoga a bhfuil slotaí scortha iontu.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: amhphointeoir agus staitisticí gníomhacha.

Is tacar iata 4 ghiotán é `ReadyMask` (stóráilte mar `u8`), is giotáin sheasta iad `EMPTY`, `READ`, `WRITE`, `EOF` agus `ERR`; caitheann `from_raw` amach giotáin anaithnide, soláthraíonn `raw`, `is_empty`, `has`, `has_any`, `union` agus `without` oibríochtaí giotán, agus cuirtear `BitOr`, `BitOrAssign` agus `BitAnd` i bhfeidhm freisin.

Tá `ReadyKey` comhdhéanta de `idx` agus `r#gen`; tiontaíonn `encode` / `decode` idir focal 64 giotán agus eochair. Ní sháraíonn an ghiniúint `GEN_MAX` (2³¹ − 1), agus tar éis don slota an barr a shroichint téann sé ar scor agus ní sheachadtar níos mó é. Soláthraíonn `ReadySlot` `new`, `r#gen`, `rd_hint` agus `ready_mask`.
