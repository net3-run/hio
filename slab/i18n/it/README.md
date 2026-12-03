[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Livello base a memoria ridotta del runtime hio, che fornisce al ciclo di eventi a nucleo singolo tre strutture: una lista di attesa intrusiva, slot in volo gestiti a pagine e una tabella per il caching dello stato di readiness dei descrittori.

Le syscall a completamento trattengono buffer e strutture di piattaforma fino al ritorno, ma il task può essere annullato prima; lo scheduler deve inoltre svuotare i waker in ordine FIFO e trattenere a livello utente gli eventi a bordo segnalati una sola volta dal kernel. Le tre strutture appartengono tutte a un solo core e non sono condivise tra thread.

## Caratteristiche principali

- Lista di attesa intrusiva: `LinkNode` occupa 16 byte, individuata da puntatori ante/posteri e da un offset fisso; la lista non possiede gli elementi, `DrainGuard` implementa uno svuotamento FIFO sicuro alla ri-entrata tramite un sentinella, e le callback possono continuare a entrare in coda dopo il sentinella.
- Slot in volo: `InFlightSlot` è esattamente 64 byte, `SlotCtx` si trova all'offset 0 e le strutture di override di piattaforma possono passare l'indirizzo dello slot direttamente al kernel.
- Carico orfano: al momento dell'annullamento, i carichi con dimensione ≤ 24 byte e allineamento ≤ 8 byte sono memorizzati inline, gli altri sono boxati; in entrambi i casi la liberazione avviene solo al ricevimento del completamento, la distruzione resta sul core proprietario.
- Pannello a pagine: ogni pagina da 4 KB ospita 64 slot; due bit-mappi a livello di `u64` usano ciascuno un'unica chiamata a `trailing_zeros` per individuare una pagina vuota e uno slot vuoto.
- Raccolta adattiva: `PagedSlab::reclaim_idle` stima il numero di slot attivi con un EWMA a interi e libera solo le pagine con maschera piena.
- Protezione ABA: il massimo codice generazionale delle pagine rilasciate alza il `gen_floor` monotono; le nuove pagine partono da un codice generazionale superiore, quindi i completamenti in ritardo non colpiranno mai slot riutilizzati.
- Cache di readiness: `ReadySlot` non supera i 48 byte, salva `ReadyMask`, il numero di byte leggibili e i waker dei lati read e write; la raccolta dei segmenti richiede anch'essa slot completamente vuoti.
- Verifica di sopravvivenza in un singolo confronto: lo slot inserisce il codice generazionale invariato nei 32 bit bassi di una parola a 64 bit, riservando il bit più significativo come marker di disponibilità; le chiavi oltre `GEN_MAX` vengono rifiutate a priori, un solo confronto stabilisce la sopravvivenza, slot liberi, slot ritirati e voci di directory vuota non corrispondono a nessuna chiave, quindi né eventi in ritardo né chiavi contraffatte possono entrare.
- Cache dell'ultimo slot: l'ultimo slot consegnato o rilasciato, insieme al suo indirizzo e alla sua chiave, resta in tabella; il suo registro e il suo de-registro non leggono la directory né toccano la bit-mappa; alla chiusura della connessione si colpisce proprio la riga di cache pre-riscaldata all'accettazione.
- Nessuna dipendenza esterna: si usano solo la standard library e le asserzioni di layout di `hio_trait`; non si introducono lock, atomici né tipi condivisi tra core.
- Layout a tempo di compilazione: le strutture chiave hanno dimensione e allineamento in byte fissati da `assert_size!` e `assert_align!`.

## Layout dei file

- `src/lib.rs`: esportazione dei moduli, tutti i tipi pubblici sono importati dalla radice della crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` e `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` da 64 byte, chiavi generazionali e contesto del carico orfano.
- `src/paged.rs`: pagine da 4 KB, bit-mappi a due livelli e raccolta a livello di pagina.
- `src/ready.rs`: slot di readiness entro 48 byte, directory a segmenti e cache di readiness.
- `examples/slab_basic.rs`: dimostrazione completa ed eseguibile.

## Uso e interfacce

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

Per una dimostrazione completa vedere [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Interfacce

### Lista intrusiva

`LinkTarget` dichiara l'offset in byte `NODE_OFFSET` dell'`LinkNode` incorporato; una volta entrato nella lista, il valore deve mantenere un indirizzo fisso: nella demo si usa `Box` con pinning.

`IntrusiveList<T>` non possiede gli elementi, riscrive solo i puntatori dei nodi.

- `new` / `is_empty`: crea una lista vuota e verifica se è vuota.
- `push_back` / `push_front`: inserisce in coda o in testa; il chiamante garantisce che il target sia fisso e non collegato a un'altra lista.
- `peek_front` / `peek_back`: legge il target in testa o in coda senza rimuoverlo dalla lista.
- `pop_front` / `pop_back`: rimuove dalla lista e restituisce il target.
- `remove`: rimuove il target specificato in tempo costante; restituisce `false` se non è nella lista.
- `detach_all`: prende l'intera lista in tempo costante, lasciando l'originale vuota.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: il sentinella a coda di lista delimita il confine dello svuotamento corrente; vengono estratti solo gli elementi precedenti al sentinella.

`DrainGuard::new` appende il sentinella in coda; `pop_next` restituisce in sequenza gli elementi precedenti al sentinella; alla distruzione della guardia il sentinella viene rimosso. Durante lo svuotamento le callback possono solo `push_back` o `remove`; i nuovi elementi finiscono dopo il sentinella e non estendono il turno corrente.

### Slot in volo

`SlotState` è `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` e `OrphanNotif`.

`InFlightSlot` è fisso a 64 byte; stato e marker orfano sono compressi nello stesso byte.

- `new`: crea uno slot libero con il codice generazionale specificato.
- `arm`: lo slot passa da libero a `Submitted`, registrando il tipo di operazione e il marker ausiliario.
- `register_waker` / `complete` / `complete_notif`: registrazione del waker, applicazione del completamento; le operazioni a due fasi entrano prima in `PendingNotif`, il waker viene chiamato al completamento della seconda fase.
- `take_result`: dopo il completamento, estrae il codice risultato e la flag di completamento.
- `abandon`: al momento dello scarto del task, trasferisce il carico; i carichi con dimensione ≤ 24 byte e allineamento ≤ 8 byte sono memorizzati inline, gli altri sono boxati; la distruzione avviene solo al completamento, il ritorno di `true` indica che lo slot può essere liberato immediatamente.
- `abandon_keep_ctx`: quando il kernel detiene ancora la struttura di override del contesto, modifica solo lo stato senza scrivere il carico.
- `reset_free`: azzera lo slot e incrementa il codice generazionale; a esaurimento dei codici segnala che il riutilizzo non è possibile.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: leggono stato, marker e codice generazionale.
- `ctx_raw_ptr` / `raw_ctx_ptr`: ottengono l'indirizzo raw del contesto; `gen_raw` / `is_free_raw` leggono il codice generazionale e lo stato di disponibilità senza formare un riferimento.

`SlotCtx` è una union da 32 byte; l'offset 0 coincide con l'indirizzo dello slot.

- `empty` / `is_inline`: crea un contesto vuoto e verifica se il carico può essere memorizzato inline.
- `raw_ptr`: vista raw da 32 byte da passare alla piattaforma.
- `store_orphan` / `drop_orphan`: scrive il carico orfano e installa la distruzione, oppure lo rilascia sul core proprietario.

`SlotKey` è composto da `idx` e `r#gen`; `encode` / `decode` convertono tra una parola a 64 bit e una chiave. `CompleteAction` è `None`, `Wake` e `ReleaseSlot`.

### Pannello a pagine

`PagedSlab` gestisce 64 slot in volo a pagine da 4 KB; `SLOT_PER_PAGE` è il numero di slot per pagina, `Page` è il tipo di layout della pagina, asserito a tempo di compilazione come 4096 byte con allineamento 4096.

- `new` / `with_min_keep_page`: crea la tabella e imposta il numero minimo di pagine da conservare.
- `alloc` / `free`: alloca uno slot popolato e restituisce la chiave, oppure libera per chiave; gli slot a codice generazionale esaurito vengono ritirati e non tornano nella bit-mappa dei liberi.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: ottengono per chiave rispettivamente un puntatore raw, una vista condivisa o una vista esclusiva; una chiave scaduta restituisce `None`.
- `reclaim_idle`: riceve un orologio in nanosecondi monotono, rilascia le pagine vuote secondo l'obiettivo EWMA e restituisce il numero di pagine.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: numero di slot attivi, pagine attive, byte occupati e punto di partenza dei codici generazionali per le nuove pagine.

### Tabella di readiness

`ReadyTable` salva lo stato dei descrittori in segmenti da 64 slot; `READY_PER_SEG` è il numero di slot per segmento.

- `new` / `with_min_keep_seg`: crea la tabella e imposta il numero minimo di segmenti da conservare.
- `register` / `unregister`: registra un descrittore e restituisce una `ReadyKey`, oppure deregistra per chiave e incrementa il codice generazionale; lo slot più recentemente rilasciato ha priorità nella consegna, gli altri prendono il primo slot libero.
- `mark_ready`: unisce i bit di readiness con l'indizio dei byte leggibili e restituisce i waker risvegliati sui lati read e write.
- `take_rd_hint` / `peek_rd_hint`: preleva o legge l'indizio dei byte leggibili; una chiave scaduta restituisce `None`.
- `poll_read` / `poll_write`: se già in readiness restituisce la maschera in cache, altrimenti registra il waker corrente e restituisce `Pending`; una chiave scaduta restituisce `Ready(None)`.
- `clear_ready`: rimuove i bit di readiness specificati; alla cancellazione del bit read viene scartato anche l'indizio dei byte.
- `reclaim_idle`: rilascia i segmenti completamente vuoti e restituisce il numero di segmenti; i segmenti contenenti slot ritirati vengono conservati.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: puntatore raw e statistiche di attività.

`ReadyMask` è un insieme chiuso di 4 bit (memorizzato in `u8`); `EMPTY`, `READ`, `WRITE`, `EOF` ed `ERR` sono bit fissi; `from_raw` scarta i bit sconosciuti, `raw`, `is_empty`, `has`, `has_any`, `union` e `without` forniscono operazioni a bit, oltre alle implementazioni di `BitOr`, `BitOrAssign` e `BitAnd`.

`ReadyKey` è composto da `idx` e `r#gen`; `encode` / `decode` convertono tra una parola a 64 bit e una chiave. Il codice generazionale non supera `GEN_MAX` (2³¹ − 1); gli slot che raggiungono il limite vengono ritirati e non più consegnati. `ReadySlot` fornisce `new`, `r#gen`, `rd_hint` e `ready_mask`.
