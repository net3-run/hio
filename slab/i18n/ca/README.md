[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Capa fonamental de baixa memòria del runtime de hio, que proporciona tres estructures al bucle d'esdeveniments d'un sol nucli: una llista d'espera intrusiva, emplaçaments en curs gestionats per pàgines i una taula que desa en memòria cau l'estat de prontitud dels descriptors.

Les crides de sistema de tipus completiva mantenen les memòries intermèdies i les estructures de plataforma fins que no retornen, però el tasca pot cancel·lar-se abans; el planificador també ha de drenar els desvetlladors en ordre FIFO i mantenir al costat d'usuari els esdeveniments de front que el nucli informa només un cop. Les tres estructures pertanyen exclusivament a un sol nucli i no es comparteixen entre fites.

## Característiques principals

- Liste d'espera intrusiva: `LinkNode` ocupa 16 bytes i es posiciona mitjançant punters anterior/posterior i un desviament fix; la llista no posseeix els elements, `DrainGuard` utilitza una sentinella per drenar en ordre FIFO amb seguretat contra reentrada, i les reveses poden seguir enfilant elements darrere de la sentinella.
- Emplaçament en curs: `InFlightSlot` ocupa exactament 64 bytes, `SlotCtx` es troba en el desviament 0, i l'estructura de solapament de plataforma pot passar l'adreça de l'emplaçament directament al nucli.
- Càrrega òrfena: en cancel·lar, les càrregues de mida no superior a 24 bytes i alineació no superior a 8 bytes s'emmagatzemen en línia, i la resta s'encapsulen en caixa; totes dues es lliberen només quan arriba la completació, i el desconstructor roman al nucli propietari.
- Tauler per pàgines: cada pàgina de 4 KB conté 64 emplaçaments; dues mapes de bits de dos nivells de tipus `u64` utilitzen cadascuna una sola crida a `trailing_zeros` per trobar una pàgina lliure i un emplaçament lliure.
- Recuperació adaptativa: `PagedSlab::reclaim_idle` estima el nombre d'emplaçaments actius mitjançant una mitjana mòbil exponencial pesada (EWMA) en aritmètica entera i només allibera pàgines amb la màscara completament plena.
- Prevenició ABA: la generació màxima de les pàgines recuperades eleva el `gen_floor` monotònic, les pàgines noves comencen amb una generació superior, i les completacions tardanes no encertaran amb emplaçaments reutilitzats.
- Memòria cau de prontitud: `ReadySlot` no supera els 48 bytes, desa la `ReadyMask`, el nombre de bytes llegibles i els desvetlladors dels costats de lectura i escriptura; la recuperació de segments també requereix que tots els emplaçaments siguin buits.
- Verificació de viabilitat amb una sola comparació: l'emplaçament diposa la generació sense canvis als 32 bits inferiors d'un word de 64 bits, reservant el bit més alt com a marcador de llibertat; les claus que superen `GEN_MAX` es rebutgen d'antuvi, una sola comparació n'assegura la viabilitat, i els emplaçaments lliures, els emplaçaments retirats i els elements buits del directori no coincideixen amb cap clau: ni esdeveniments tardans ni claus falsificades hi tenen pas.
- Memòria cau de l'últim emplaçament: l'emplaçament més recentment lliurat o alliberat, juntament amb la seva adreça i clau, roman a la taula; el seu registre i desregistre no llegeixen el directori ni toquen el mapa de bits; en tancar una connexió, el que s'encerta és exactament la línia de memòria cau preescalfada en acceptar-la.
- Sense dependències externes: només utilitza la biblioteca estàndard i les asserts de disposició de `hio_trait`; no introdueix panyos, operacions atòmiques ni tipus compartits entre nuclis.
- Disposició en temps de compilació: les estructures clau tenen la mida en bytes i l'alineació fixades mitjançant `assert_size!` i `assert_align!`.

## Disposició de fitxers

- `src/lib.rs`: exports de mòduls; tots els tipus públics s'importen des de l'arrel del crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` i `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` de 64 bytes, claus de generació i context de càrrega òrfena.
- `src/paged.rs`: pàgines de 4 KB, mapa de bits de dos nivells i recuperació a nivell de pàgina.
- `src/ready.rs`: emplaçaments de prontitud de fins a 48 bytes, directori de segments i memòria cau de prontitud.
- `examples/slab_basic.rs`: demostració completa i executable.

## Ús i interfície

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

Veu la demostració completa a [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Interfície

### Llista intrusiva

`LinkTarget` indica el desviament en bytes `NODE_OFFSET` del `LinkNode` incrustat; un cop un valor s'insereix a la llista, ha de mantenir una adreça fixa; la demostració ho aconsegueix amb `Box` més pin.

`IntrusiveList<T>` no posseeix els elements; només reescriu els punters dels nodes.

- `new` / `is_empty`: crea una llista buida i comprova si és buida.
- `push_back` / `push_front`: insereix a la cua o al capçal; el crident garanteix que el destí té adreça fixa i no forma part d'una altra llista.
- `peek_front` / `peek_back`: llegeix el destí del cap o de la cua sense extreure'l.
- `pop_front` / `pop_back`: extreu del cap o de la cua i retorna el destí.
- `remove`: extreu un destí determinat en temps constant; retorna `false` si no forma part de la llista.
- `detach_all`: extreu la llista sencera en temps constant; la llista original queda buida.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: la sentinella marca al final de la llista el límit de drenat de la volta actual; només s'extrauen elements anteriors a la sentinella.

`DrainGuard::new` penja una sentinella al final de la llista; `pop_next` retorna successivament els elements anteriors a la sentinella; en destruir-se el guardiò, s'extreu la sentinella. Durant el drenat, les reveses només poden fer `push_back` o `remove`; els elements nous cauen darrere de la sentinella i no allarguen la volta actual.

### Emplaçament en curs

`SlotState` admet `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` i `OrphanNotif`.

`InFlightSlot` és de 64 bytes fixos; l'estat i el marcador d'òrfena comparteixen el mateix byte.

- `new`: crea un emplaçament lliure amb la generació indicada.
- `arm`: l'emplaçament passa de lliure a `Submitted`, registrant el tipus d'operació i el marcador auxiliar.
- `register_waker` / `complete` / `complete_notif`: registra el desvetllador i aplica la completació; les operacions de dos segments entren primer a `PendingNotif` i el desvetllament es fa en arribar la segona completació.
- `take_result`: en arribar la completació, extreu el codi de resultat i el marcador de completació.
- `abandon`: en descartar-se la tasca, transfereix la càrrega; les càrregues de mida ≤ 24 bytes i alineació ≤ 8 bytes s'emmagatzemen en línia, la resta s'encapsula en caixa; el desconstructor només s'executa en arribar la completació, i retorna `true` si l'emplaçament es pot alliberar immediatament.
- `abandon_keep_ctx`: mentre el nucli reté l'estructura de solapament del context, només canvia l'estat sense escriure la càrrega.
- `reset_free`: buida l'emplaçament i fa avançar la generació; quan s'agota la generació, informa que no es pot reutilitzar.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: llegeix l'estat, el marcador i la generació.
- `ctx_raw_ptr` / `raw_ctx_ptr`: obté l'adreça crua del context; `gen_raw` / `is_free_raw` llegeixen la generació i l'estat de llibertat sense formar cap referència.

`SlotCtx` és una unió de 32 bytes; el desviament 0 coincideix amb l'adreça de l'emplaçament.

- `empty` / `is_inline`: crea un context buit i determina si la càrrega pot emmagatzemar-se en línia.
- `raw_ptr`: passa a la plataforma una vista crua de 32 bytes.
- `store_orphan` / `drop_orphan`: escriu la càrrega òrfena i installa el desconstructor, o la allibera al nucli propietari.

`SlotKey` es compon d'`idx` i `r#gen`; `encode` / `decode` converteixen entre un word de 64 bits i la clau. `CompleteAction` admet `None`, `Wake` i `ReleaseSlot`.

### Tauler per pàgines

`PagedSlab` gestiona 64 emplaçaments en curs en pàgines de 4 KB; `SLOT_PER_PAGE` indica el nombre d'emplaçaments per pàgina; `Page` és el tipus de disposició de la pàgina, assercionat en temps de compilació com a 4096 bytes amb alineació 4096.

- `new` / `with_min_keep_page`: crea la taula i estableix el nombre mínim de pàgines a conservar.
- `alloc` / `free`: assigna un emplaçament carregat i retorna la clau, o l'allibera per clau; els emplaçaments amb generació exhaurida es retiren i ja no tornen al mapa de bits de llibertat.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: obté un punter cru, una vista compartida o una vista exclusiva per clau; les claus caducades retornen `None`.
- `reclaim_idle`: rep un rellotge monotò en nanosegons, allibera pàgines completament buides segons l'objectiu EWMA i retorna el nombre de pàgines.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: nombre d'emplaçaments actius, nombre de pàgines actives, bytes ocupats i punt de partida de la generació per a pàgines noves.

### Taula de prontitud

`ReadyTable` desa l'estat dels descriptors en segments de 64 emplaçaments; `READY_PER_SEG` indica el nombre d'emplaçaments per segment.

- `new` / `with_min_keep_seg`: crea la taula i estableix el nombre mínim de segments a conservar.
- `register` / `unregister`: registra un descriptor i retorna `ReadyKey`, o el dona de baixa per clau fent avançar la generació; els emplaçaments més recentment alliberats es lliuren amb prioritat, i la resta pren l'emplaçament lliure de valor mínim.
- `mark_ready`: fusiona els bits de prontitud amb l'indici de bytes llegibles i retorna els desvetlladors activats als costats de lectura i escriptura.
- `take_rd_hint` / `peek_rd_hint`: extreu o llegeix l'indici de bytes llegibles; les claus caducades retornen `None`.
- `poll_read` / `poll_write`: si ja està a punt, retorna la màscara desada en memòria cau; altrament, registra el desvetllador actual i retorna `Pending`; les claus caducades retornen `Ready(None)`.
- `clear_ready`: elimina els bits de prontitud indicats; en netejar el bit de llegible, descarta també l'indici de bytes.
- `reclaim_idle`: allibera segments completament buits i retorna el nombre de segments; els segments que contenen emplaçaments retirats es conserven.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: punter cru i estadístiques d'activitat.

`ReadyMask` és un conjunt tancat de 4 bits (emmagatzemat en `u8`); `EMPTY`, `READ`, `WRITE`, `EOF` i `ERR` són els bits fixos; `from_raw` descarta bits desconeguts; `raw`, `is_empty`, `has`, `has_any`, `union` i `without` proporcionen operacions de bits, i s'implementen també `BitOr`, `BitOrAssign` i `BitAnd`.

`ReadyKey` es compon d'`idx` i `r#gen`; `encode` / `decode` converteixen entre un word de 64 bits i la clau. La generació no supera `GEN_MAX` (2³¹ − 1); quan un emplaçament arriba al màxim, es retira i ja no es lliura. `ReadySlot` ofereix `new`, `r#gen`, `rd_hint` i `ready_mask`.
