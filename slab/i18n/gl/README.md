[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

A capa base de baixa memoria do runtime hio fornece tres estruturas ao bucle de eventos dun só núcleo: a cadea de espera intrusiva, os slots en voo xestionados por páxinas e a táboa que cachea o estado de preparación dos descritores.

As chamadas ao sistema baseadas en completado manteñen o búfer e as estruturas da plataforma ata que retornan, pero a tarefa pode ser cancelada antes; o planificador tamén debe baleirar os espertadores en orde FIFO e deixar no lado de usuario os eventos de bordo que o núcleo só informa unha vez. As tres estruturas pertencen só a un núcleo e non se comparten entre fíos.

## Características principais

- Cadea de espera intrusiva: `LinkNode` ocupa 16 bytes e localízase mediante punteiros anterior e seguinte e un desprazamento fixo; a lista non posúe os elementos, `DrainGuard` usa un sentinela para implementar un baleirado FIFO seguro fronte a reentrada, e os retornos de chamada poden seguir encolando despois do sentinela.
- Slot en voo: `InFlightSlot` ten exactamente 64 bytes, `SlotCtx` está no desprazamento 0, e a estrutura de superposición da plataforma pode entregar directamente ao núcleo o enderezo do slot.
- Carga útil orfa: ao cancelar, as cargas útiles de tamaño non superior a 24 bytes e aliñamento non superior a 8 bytes gárdanse en liña, e o resto gárdase en caixa; ambas se liberan só cando chega a completación, e a destrución segue a cargo do núcleo propietario.
- Lousa paginada: cada páxina de 4KB alberga 64 slots, e os mapas de bits de dous niveis `u64` empregan cada un unha vez `trailing_zeros` para atopar unha páxina baleira e un slot baleiro.
- Recuperación adaptativa: `PagedSlab::reclaim_idle` usa un EWMA enteiro para estimar o número de slots activos e só libera as páxinas con todas as máscaras cheas.
- Prevención de ABA: a xeración máxima das páxinas recuperadas eleva monotonicamente o `gen_floor`; as páxinas novas comezan nunha xeración superior, e as completacións serodias non acadan un slot reutilizado.
- Caché de preparación: `ReadySlot` non supera os 48 bytes e garda `ReadyMask`, o número de bytes lexibles e os espertadores dos lados de lectura e escritura; a recuperación de segmentos tamén require que todos os slots estean baleiros.
- Determinación de vivacidade cunha soa comparación: o slot coloca a xeración tal cal nos 32 bits inferiores dunha palabra de 64 bits, e o bit máis alto resérvase como marca de libre; as claves superiores a `GEN_MAX` rexéitanse de antemán, e cunha soa comparación determina se está vivo. Os slots libres, os slots retirados e as entradas baleiras de directorio non coinciden con ningunha clave, polo que nin os eventos serodios nin as claves falsificadas poden entrar.
- Caché do slot máis recente: o slot entregado ou liberado máis recentemente, xunto co seu enderezo e a súa clave, permanece na táboa; o seu rexistro e a súa baixa non len o directorio nin tocan os mapas de bits; ao pechar unha conexión, o que se acerta é precisamente a liña de caché que se prequentou ao aceptar a conexión.
- Sen dependencias externas: só usa a biblioteca estándar e as asercións de disposición de `hio_trait`, e non introduce bloqueos, atómicos nin tipos compartidos entre núcleos.
- Disposición en tempo de compilación: as estruturas clave fixan o tamaño en bytes e o aliñamento con `assert_size!` e `assert_align!`.

## Disposición dos ficheiros

- `src/lib.rs`: exportación de módulos; os tipos públicos impórtanse todos desde a raíz do crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` e `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` de 64 bytes, clave de xeración e contexto de carga útil orfa.
- `src/paged.rs`: páxinas de 4KB, mapas de bits de dous niveis e recuperación a nivel de páxina.
- `src/ready.rs`: slots preparados de ata 48 bytes, directorio de segmentos e caché de preparación.
- `examples/slab_basic.rs`: demostración completa e executábel.

## Uso e interface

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

Véxase a demostración completa en [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Interface

### Lista encadeada intrusiva

`LinkTarget` indica o desprazamento en bytes `NODE_OFFSET` do `LinkNode` incorporado; unha vez que un valor entra na lista debe manter un enderezo fixo, e a demostración consegue isto cun `Box` fixado (pin).

`IntrusiveList<T>` non posúe os elementos, só reescribe os punteiros dos nodos.

- `new` / `is_empty`: crear unha lista baleira e comprobar se está baleira.
- `push_back` / `push_front`: engadir á cola ou á cabeza da lista; o chamador garante que o destino é fixo e que non está encadeado noutra lista.
- `peek_front` / `peek_back`: ler o destino da cabeza ou da cola sen desencadealo.
- `pop_front` / `pop_back`: desencadear e devolver o destino.
- `remove`: desencadear un destino especificado en tempo constante; se non está na lista, devolve `false`.
- `detach_all`: tomar toda a lista en tempo constante e deixar baleira a lista orixinal.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: o sentinela marca na cola da lista o límite desta quenda de baleirado, e só se extraen os elementos anteriores ao sentinela.

`DrainGuard::new` coloca un sentinela na cola da lista, e `pop_next` devolve sucesivamente os elementos anteriores ao sentinela; cando o garda se destrúe, retírase o sentinela. Durante o baleirado, os retornos de chamada só poden usar `push_back` ou `remove`; os elementos novos quedan despois do sentinela e non alongan esta quenda.

### Slots en voo

`SlotState` é `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` e `OrphanNotif`.

`InFlightSlot` ten un tamaño fixo de 64 bytes, e o estado e a marca de orfo van comprimidos no mesmo byte.

- `new`: crea un slot libre coa xeración especificada.
- `arm`: o slot pasa de libre a `Submitted` e rexistra o tipo de operación e as marcas auxiliares.
- `register_waker` / `complete` / `complete_notif`: rexistrar o espertador e aplicar a completación; nas operacións en dúas fases, primeiro entrase en `PendingNotif` e, cando chega a segunda fase de completación, só entón se esperta.
- `take_result`: despois da completación, extrae o código de resultado e o indicador de completación.
- `abandon`: cando a tarefa se descarta, cédese a carga útil; as cargas útiles de tamaño non superior a 24 bytes e aliñamento non superior a 8 bytes gárdanse en liña, e o resto gárdase en caixa; só se destrúen cando chega a completación, e devolver `true` indica que o slot se pode liberar inmediatamente.
- `abandon_keep_ctx`: cando o núcleo aínda mantén a estrutura de superposición do contexto, só se cambia o estado e non se escribe a carga útil.
- `reset_free`: baleira o slot e avanza a xeración; cando a xeración se esgota, informa de que non se pode reutilizar.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: ler o estado, as marcas e a xeración.
- `ctx_raw_ptr` / `raw_ctx_ptr`: obter o enderezo bruto do contexto; `gen_raw` / `is_free_raw` len a xeración e o estado de libre sen formar unha referencia.

`SlotCtx` é unha unión de 32 bytes, e o seu desprazamento 0 coincide co enderezo do slot.

- `empty` / `is_inline`: crear un contexto baleiro e determinar se a carga útil pode ir en liña.
- `raw_ptr`: a vista bruta de 32 bytes que se entrega á plataforma.
- `store_orphan` / `drop_orphan`: escribir a carga útil orfa e instalar a destrución, ou liberala no núcleo propietario.

`SlotKey` componse de `idx` e `r#gen`; `encode` / `decode` converten entre unha palabra de 64 bits e a clave. `CompleteAction` é `None`, `Wake` e `ReleaseSlot`.

### Lousa paginada

`PagedSlab` xestiona 64 slots en voo con páxinas de 4KB, `SLOT_PER_PAGE` é o número de slots por páxina, `Page` é o tipo de disposición da páxina, e as asercións en tempo de compilación fixan 4096 bytes e aliñamento 4096.

- `new` / `with_min_keep_page`: crear a táboa e estabelecer o número mínimo de páxinas que se conservan.
- `alloc` / `free`: asignar un slot xa cargado e devolver a clave, ou liberar por clave; os slots coa xeración esgotada retíranse e xa non volven ao mapa de bits de libres.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: obter por clave un punteiro bruto, unha vista compartida ou unha vista exclusiva; as claves caducadas devolven `None`.
- `reclaim_idle`: recibe un reloxo monótono en nanosegundos, libera páxinas completamente baleiras segundo o obxectivo EWMA e devolve o número de páxinas.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: número de slots activos, número de páxinas activas, bytes ocupados e punto de partida da xeración das novas páxinas.

### Táboa de preparación

`ReadyTable` garda o estado dos descritores en segmentos de 64 slots, e `READY_PER_SEG` é o número de slots por segmento.

- `new` / `with_min_keep_seg`: crear a táboa e estabelecer o número mínimo de segmentos que se conservan.
- `register` / `unregister`: rexistrar un descritor e devolver `ReadyKey`, ou darlle de baixa por clave e avanzar a xeración; os slots liberados máis recentemente entréganse primeiro, e para os demais tómase o slot libre de índice máis baixo.
- `mark_ready`: combina os bits de preparación coa suxestión de bytes lexibles e devolve os espertadores dos lados de lectura e escritura que foron espertados.
- `take_rd_hint` / `peek_rd_hint`: retirar ou ler a suxestión de bytes lexibles; as claves caducadas devolven `None`.
- `poll_read` / `poll_write`: se xa está preparado, devolve a máscara da caché; se non, rexistra o espertador actual e devolve `Pending`; as claves caducadas devolven `Ready(None)`.
- `clear_ready`: elimina o bit de preparación especificado; ao limpar o bit de lexible, tamén se descarta a suxestión de bytes.
- `reclaim_idle`: libera os segmentos completamente baleiros e devolve o número de segmentos; os segmentos que conteñen slots retirados consérvanse.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: punteiro bruto e estatísticas de actividade.

`ReadyMask` é un conxunto pechado de 4 bits (almacenado nun `u8`); `EMPTY`, `READ`, `WRITE`, `EOF` e `ERR` son bits fixos; `from_raw` descarta os bits descoñecidos, e `raw`, `is_empty`, `has`, `has_any`, `union` e `without` fornecen operacións de bits; ademais, implanta `BitOr`, `BitOrAssign` e `BitAnd`.

`ReadyKey` componse de `idx` e `r#gen`; `encode` / `decode` converten entre unha palabra de 64 bits e a clave. A xeración non supera `GEN_MAX` (2³¹ − 1); os slots que chegan ao límite retíranse e xa non se entregan. `ReadySlot` fornece `new`, `r#gen`, `rd_hint` e `ready_mask`.
