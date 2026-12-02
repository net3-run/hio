[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

Capa básica de bajo consumo de memoria del entorno de ejecución hio, que proporciona tres estructuras para un bucle de eventos de un solo núcleo: una lista de espera intrusiva, ranuras en curso gestionadas mediante paginación y una tabla que almacena en caché el estado de disponibilidad de los descriptores.

Las llamadas al sistema basadas en finalización conservan los búferes y las estructuras de la plataforma hasta que regresan, pero la tarea puede cancelarse antes; el planificador también debe vaciar los wakers en orden FIFO y mantener en el espacio de usuario los eventos de flanco que el kernel solo notifica una vez. Las tres estructuras pertenecen a un único núcleo y no se comparten entre hilos.

## Características principales

- Lista de espera intrusiva: `LinkNode` ocupa 16 bytes y se localiza mediante los punteros anterior y posterior y un desplazamiento fijo; la lista no posee los elementos, `DrainGuard` utiliza un centinela para vaciarla en orden FIFO de forma segura frente a la reentrada, y las devoluciones de llamada pueden seguir encolando elementos después del centinela.
- Ranuras en curso: `InFlightSlot` ocupa exactamente 64 bytes, `SlotCtx` está en el desplazamiento 0 y la estructura superpuesta de la plataforma puede entregar la dirección de la ranura directamente al kernel.
- Cargas útiles huérfanas: al cancelar, las cargas útiles de tamaño no superior a 24 bytes y alineación no superior a 8 bytes se almacenan en línea; el resto se asigna en el montón. Ambas se liberan solo cuando llega la finalización y la destrucción sigue realizándose en el núcleo propietario.
- Slab paginado: cada página tiene 4 KB y contiene 64 ranuras; los mapas de bits `u64` de dos niveles usan una llamada a `trailing_zeros` cada uno para localizar una página y una ranura libres.
- Recuperación adaptativa: `PagedSlab::reclaim_idle` utiliza una EWMA entera para estimar el número de ranuras activas y solo libera las páginas cuya máscara está completamente llena.
- Prevención de ABA: la generación máxima de las páginas recuperadas eleva el `gen_floor` monótono; las páginas nuevas empiezan con una generación superior, de modo que las finalizaciones tardías no pueden alcanzar ranuras reutilizadas.
- Caché de disponibilidad: `ReadySlot` no supera los 48 bytes y guarda `ReadyMask`, el número de bytes legibles y los wakers de lectura y escritura; la recuperación de segmentos también exige que todas las ranuras estén vacías.
- Comprobación de vigencia con una sola comparación: la ranura coloca la generación sin modificar en los 32 bits bajos de la palabra de 64 bits y reserva el bit más alto como marca de ranura libre; las claves que superan `GEN_MAX` se rechazan de antemano y una sola comparación basta para determinar si sigue activa. Las ranuras libres, las ranuras retiradas y las entradas de directorio vacías no coinciden con ninguna clave, por lo que no pueden introducirse eventos tardíos ni claves falsificadas.
- Caché de ranuras recientes: la ranura entregada o liberada más recientemente permanece en la tabla junto con su dirección y clave; su registro y su baja no leen el directorio ni tocan el mapa de bits. Al cerrar la conexión, se produce un acierto precisamente en la línea de caché que se precalentó al aceptarla.
- Sin dependencias externas: solo usa la biblioteca estándar y las aserciones de disposición de `hio_trait`; no introduce bloqueos, operaciones atómicas ni tipos compartidos entre núcleos.
- Disposición en tiempo de compilación: `assert_size!` y `assert_align!` fijan el tamaño en bytes y la alineación de las estructuras clave.

## Disposición de los archivos

- `src/lib.rs`: exportaciones de módulos; todos los tipos públicos se importan desde la raíz del crate.
- `src/list.rs`: `LinkNode`, `IntrusiveList` y `DrainGuard`.
- `src/slot.rs`: `InFlightSlot` de 64 bytes, claves de generación y contexto de carga útil huérfana.
- `src/paged.rs`: páginas de 4 KB, mapa de bits de dos niveles y recuperación a nivel de página.
- `src/ready.rs`: ranuras de disponibilidad de hasta 48 bytes, directorio de segmentos y caché de disponibilidad.
- `examples/slab_basic.rs`: demostración completa y ejecutable.

## Uso e interfaces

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

La demostración completa está en [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Interfaz

### Lista intrusiva

`LinkTarget` indica el desplazamiento en bytes `NODE_OFFSET` del `LinkNode` incrustado; una vez enlazado, el valor debe mantener una dirección fija, lo que la demostración consigue con `Box` y pin.

`IntrusiveList<T>` no posee los elementos, solo modifica los punteros de los nodos.

- `new` / `is_empty`: crear una lista vacía y comprobar si está vacía.
- `push_back` / `push_front`: enlazar al final o al principio; el llamador garantiza que el destino está fijado y no está enlazado a otra lista.
- `peek_front` / `peek_back`: leer el destino del principio o del final sin desenlazarlo.
- `pop_front` / `pop_back`: desenlazar y devolver el destino.
- `remove`: retira el destino especificado en tiempo constante y devuelve `false` si no está enlazado.
- `detach_all`: toma toda la lista en tiempo constante y deja vacía la lista original.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: el centinela marca al final de la lista el límite de la ronda de vaciado actual y solo se extraen los elementos anteriores a él.

`DrainGuard::new` coloca un centinela al final de la lista y `pop_next` devuelve sucesivamente los elementos anteriores al centinela; al destruirse el guardia, se retira el centinela. Durante el vaciado, las devoluciones de llamada solo pueden usar `push_back` o `remove`; los elementos nuevos quedan después del centinela y no prolongan la ronda actual.

### Ranuras en curso

`SlotState` puede ser `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` u `OrphanNotif`.

`InFlightSlot` tiene un tamaño fijo de 64 bytes, con el estado y la marca de huérfana comprimidos en el mismo byte.

- `new`: crea una ranura libre con la generación especificada.
- `arm`: la ranura pasa de libre a `Submitted` y registra el tipo de operación y las marcas auxiliares.
- `register_waker` / `complete` / `complete_notif`: registran el waker y aplican la finalización; las operaciones en dos fases pasan primero a `PendingNotif` y se despiertan al completarse la segunda fase.
- `take_result`: extrae el código de resultado y las marcas de finalización una vez completada la operación.
- `abandon`: transfiere la carga útil cuando se descarta la tarea; las cargas útiles de tamaño no superior a 24 bytes y alineación no superior a 8 bytes se almacenan en línea y el resto se asigna en el montón. La destrucción se produce al llegar la finalización y devolver `true` indica que la ranura puede liberarse de inmediato.
- `abandon_keep_ctx`: cuando el kernel aún conserva la estructura superpuesta del contexto, solo cambia el estado y no escribe la carga útil.
- `reset_free`: vacía la ranura y avanza la generación; cuando esta se agota, informa de que la ranura no puede reutilizarse.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: leen el estado, las marcas y la generación.
- `ctx_raw_ptr` / `raw_ctx_ptr`: obtienen la dirección sin procesar del contexto; `gen_raw` / `is_free_raw` leen la generación y el estado de disponibilidad sin crear referencias.

`SlotCtx` es una unión de 32 bytes cuyo desplazamiento 0 coincide con la dirección de la ranura.

- `empty` / `is_inline`: crean un contexto vacío y determinan si la carga útil puede almacenarse en línea.
- `raw_ptr`: vista sin procesar de 32 bytes que se entrega a la plataforma.
- `store_orphan` / `drop_orphan`: escriben la carga útil huérfana e instalan su destructor, o la liberan en el núcleo propietario.

`SlotKey` está formada por `idx` y `r#gen`; `encode` / `decode` convierten entre una palabra de 64 bits y la clave. `CompleteAction` puede ser `None`, `Wake` o `ReleaseSlot`.

### Slab paginado

`PagedSlab` gestiona 64 ranuras en curso en páginas de 4 KB; `SLOT_PER_PAGE` es el número de ranuras por página y `Page` es el tipo de disposición de página, con aserciones en tiempo de compilación de 4096 bytes de tamaño y una alineación de 4096.

- `new` / `with_min_keep_page`: crean la tabla y establecen el número mínimo de páginas que deben conservarse.
- `alloc` / `free`: asignan una ranura preparada y devuelven la clave, o la liberan mediante la clave; las ranuras cuya generación se agota se retiran y no vuelven al mapa de bits de ranuras libres.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: obtienen mediante la clave un puntero sin procesar, una vista compartida o una vista exclusiva; las claves obsoletas devuelven `None`.
- `reclaim_idle`: recibe un reloj monotónico en nanosegundos, libera páginas completamente vacías según el objetivo de la EWMA y devuelve el número de páginas.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: número de ranuras activas, número de páginas activas, bytes ocupados y generación inicial de las páginas nuevas.

### Tabla de disponibilidad

`ReadyTable` guarda el estado de los descriptores en segmentos de 64 ranuras; `READY_PER_SEG` es el número de ranuras por segmento.

- `new` / `with_min_keep_seg`: crean la tabla y establecen el número mínimo de segmentos que deben conservarse.
- `register` / `unregister`: registran un descriptor y devuelven `ReadyKey`, o lo dan de baja mediante la clave y avanzan la generación; la ranura liberada más recientemente se entrega con prioridad y, en los demás casos, se toma la ranura libre con el índice más bajo.
- `mark_ready`: combina los bits de disponibilidad con la indicación de bytes legibles y devuelve los wakers despertados en los lados de lectura y escritura.
- `take_rd_hint` / `peek_rd_hint`: toman o leen la indicación de bytes legibles; las claves obsoletas devuelven `None`.
- `poll_read` / `poll_write`: si ya están disponibles, devuelven la máscara almacenada en caché; en caso contrario, registran el waker actual y devuelven `Pending`. Las claves obsoletas devuelven `Ready(None)`.
- `clear_ready`: elimina los bits de disponibilidad especificados; al borrar el bit de legibilidad, también descarta la indicación de bytes.
- `reclaim_idle`: libera los segmentos completamente vacíos y devuelve su número; se conservan los segmentos que contienen ranuras retiradas.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: puntero sin procesar y estadísticas de actividad.

`ReadyMask` es un conjunto cerrado de 4 bits (almacenado como `u8`); `EMPTY`, `READ`, `WRITE`, `EOF` y `ERR` son bits fijos. `from_raw` descarta los bits desconocidos; `raw`, `is_empty`, `has`, `has_any`, `union` y `without` proporcionan operaciones de bits, y también se implementan `BitOr`, `BitOrAssign` y `BitAnd`.

`ReadyKey` está formada por `idx` y `r#gen`; `encode` / `decode` convierten entre una palabra de 64 bits y la clave. La generación no supera `GEN_MAX` (2³¹ − 1); las ranuras que alcanzan el límite se retiran y no vuelven a entregarse. `ReadySlot` proporciona `new`, `r#gen`, `rd_hint` y `ready_mask`.
