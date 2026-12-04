# hio_queue

Componente de colas sin bloqueos y memoria compartida entre procesos del runtime de hio. Ofrece anillos acotados, handoff de capacidad 1, colas segmentadas sin límite, listas enlazadas intrusivas, así como anillos y slabs paginados sobre mapeos de memoria compartida. El lado de activación proporciona banderas de tres estados, reanudación con conciencia de topología, espera de direcciones intra-proceso, y futex y controladores wait-on-address entre procesos.

Las colas solo utilizan operaciones atómicas y llamadas al sistema de la plataforma; no poseen candados globales. Los anillos intra-proceso, colas de un solo slot y colas segmentadas se unifican bajo la interfaz `RawQueue`; la lógica de selección y espera no necesita distinguir entre tipos concretos de cola.

## Evaluación de rendimiento

${ ./bench.md }

## Características principales

- Aislamiento de línea de caché: `CachePad` se alinea a la línea de caché de la arquitectura de destino (128 bytes en x86_64, aarch64, arm64ec, powerpc64); los cursores de productor y consumidor se ubican en líneas distintas para evitar false sharing.
- Anillos acotados: los arrays de slots de `SpscRing`, `MpscRing` y `MpmcRing` se disponen según la capacidad lógica; los ticket numbers omiten las posiciones de cola no utilizadas en cada vuelta; el productor no lee el cursor del consumidor en el camino rápido. `SpscRing` y `LazySpscRing` admiten empuje y extracción por lotes; `MpscRing` admite extracción por lotes; `LazySpscRing` no asigna memoria de slots hasta la primera escritura.
- Handoff de un solo slot: `OneSpsc` utiliza un slot y una palabra de estado atómica; `OneMpsc` y `OneMpmc` utilizan doble slot y ticket numbers; la capacidad lógica es fija en 1, el almacenamiento es inline y no se asigna memoria en el heap.
- Colas segmentadas: la capacidad de `SpscSeg`, `MpscSeg` y `MpmcSeg` es ilimitada. Los bloques de SPSC y MPSC tienen 128 slots; los de MPMC, 63. Los bloques leídos en su totalidad entran al pool de reserva; en estado estacionario no se llama repetidamente al asignador. Cada slot de MPMC lleva estados `WRITE`, `READ` y `DESTROY`; el último lector recicla el bloque completo. El productor reclama ticket numbers mediante CAS; el productor del último slot disponible instala el bloque sucesor antes de escribir el valor; el consumidor solo toma slots ya publicados, de modo que un productor lento al buscar un bloque no salta sobre bloques ya reciclados. El MPMC ilimitado además ofrece `MpmcShardSeg`, particionado por hilo de productor: 16 carriles independientes de `MpmcSeg` que conservan cada uno el protocolo de reciclaje completo; productores y consumidores ya no contenden por la misma línea de ticket numbers; el consumidor solo escanea los carriles utilizados según el mapa de bits `used`. Los carriles en partición se instalan bajo demanda y solo almacenan 1 / 2 bloques de reserva cada uno; un canal vacío de `MpscShardSeg` / `MpmcShardSeg` ocupa aproximadamente 1.2 KB / 0.9 KB (carga de `u64`), y un `SegFifo` de un solo carril, aproximadamente 2.0 KB / 1.4 KB; los carriles no utilizados no asignan bloques de mensajes; cada carril en uso asigna el casco del carril y el primer bloque solo en el primer envío (con `u64`: casco de 512 bytes, bloques de 2072 / 1024 bytes).
- MPSC intrusivo: `IntrusiveMpsc` incrusta `MpscNode` en el objeto de negocio; la inserción en cola es una operación `swap`; la extracción devuelve `PopRes::Item`, `PopRes::Empty` o `PopRes::Busy`; `drain_batch` procesa nodos por lotes.
- Banderas de activación: `AwakeFlag` mantiene tres estados: `IDLE`, `NOTIFIED` y `AWAKE`. `mark_notified` retorna directamente si el destino ya está despierto; si detecta que otra activación aún está en tránsito, espera primero a que la reclamación se concrete; si se revoca, reclama nuevamente y emite la llamada al sistema. `reset_to_idle` devuelve la activación que compite con el sueño, evitando la pérdida de activaciones.
- Puerta de sueño unificada: `SleepGate` agrupa el estado de control de acceso, el relleno de línea de caché y el par `light_barrier` / `heavy_barrier` en un solo lugar, compartido entre el selector, el núcleo del runtime y el bucle de UI. Los estados son `IDLE`, `ARMED`, `PENDING` y `SIGNALED`: tras la reclamación se detiene primero en `PENDING`; solo se marca `SIGNALED` si la activación es exitosa; en caso de fracaso retrocede a `ARMED`. Por tanto, la parte que observa una reclamación en tránsito espera a que se concrete, en lugar de tratar una activación no entregada como ya notificada. `AwakeFlag` retira el bit `NOTIFIED` cuando la activación falla, de modo que los reintentos no se vean bloqueados por la propia marca anterior.
- Handoff unidireccional: `oneshot` publica el valor y la activación con una sola operación `fetch_or`; el receptor lo obtiene con una única lectura. Soporta modo bloqueante, asíncrono, tiempo de espera y cancelación.
- Reanudación y estacionamiento: `Backoff` y `BackoffCfg` avanzan según presupuestos de dos niveles (spín y cesión de CPU); los valores por defecto se eligen según arquitectura y número de CPUs disponibles; `set_cfg` permite sobrescribir la configuración global. El módulo `park` proporciona `wait`, `wait_timeout`, `wake_one`, `wake_all` intra-proceso, así como `Doorbell` con barreras de par asimétricas.
- Interfaz de cola cruda: `RawQueue` unifica operaciones de empuje, extracción, consulta de longitud y capacidad; `RawSelectQueue` usa `try_select` para obtener tokens y `read_token` para mover elementos; las implementaciones MPMC reservan el slot en la fase de selección.
- La huella de layout de la cabecera de memoria compartida se calcula con FNV-1a local; los anillos compartidos y slabs no utilizan ninguna librería de hash. `ihash` solo se emplea en la caché de la tabla de espera de semáforos nombrados en Windows.
- Espera entre procesos: `OsSharedPark` implementa `SharedPark` de [hio_trait](https://atomgit.com/net3/hio/blob/main/trait/src/shm.rs); macOS usa `os_sync_wait_on_address`; Linux emplea `FUTEX_WAIT_BITSET` con plazos de reloj monotónico. `ShmParkTable` y `ShmParkCtx` ubican la tabla de conteo de esperas dentro del mapeo compartido y convierten las direcciones en offsets relativos a la base del mapeo.
- Anillos y slabs de memoria compartida: `ShmSpscRing` y `ShmMpscRing` representan los punteros internos como offsets de bytes relativos a la base del mapeo, permitiendo la adjunción en distintas direcciones virtuales de distintos procesos. `ShmPagedSlab` ofrece lectura por instantánea mediante páginas fijas, mapas de bits y seqlock generacional.

## Control por funciones

| Nombre de función | Activa además | Capacidad añadida |
| --------- | --------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `default` | `std`, `shm` | Activa simultáneamente los dos elementos siguientes |
| `std` | `hio_trait/std`, `thiserror?/std`, `libc`, `ihash` (solo Windows) | Espera de direcciones intra-proceso y timbre (`park`, `Doorbell`, `OsSharedPark`), handoff unidireccional `Oneshot`, conversión de `ShmError` a `std::io::Error`, y detección de configuración de reanudación según número de CPUs; la tabla de espera de semáforos nombrados en Windows usa `ihash` |
| `shm` | Introduce `thiserror` | `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmError`, `ShmSlabHdr` y constantes `TAG_LIVE` / `TAG_RETIRED` / `GEN_MAX` |

Con `std` desactivado (`--no-default-features`), el paquete completo se compila con `#![no_std]` + `alloc`: los anillos intra-proceso, colas de un solo slot, colas segmentadas, MPSC intrusivo, `Backoff`, `AwakeFlag` y `ShmParkTable`/`ShmParkCtx` siguen disponibles; la fase de cesión de la reanudación degenera a `core::hint::spin_loop()` y las barreras usan `fence` de hardware puro. Se eliminan `park`, `Doorbell`, `OsSharedPark` y la conversión a `std::io::Error`. Si además se desactiva `shm`, se retiran los anillos de memoria compartida, el slab de memoria compartida, `ShmError` y la dependencia de `thiserror`; el árbol de dependencias ya no contiene `std`, `libc` ni `windows-sys`.

## Estructura de archivos

Solo los módulos referenciados externamente por ruta conservan `pub mod` (`backoff`, `barrier`, `park`, `spin_stats`); el resto de módulos es privado y los elementos públicos se exportan de forma plana desde la raíz del crate.

- `src/lib.rs`: declaraciones de módulos, control por funciones y exportaciones públicas.
- `src/raw.rs`: traits `RawQueue` y `RawSelectQueue`.
- `src/pad.rs`: envoltura de alineación de línea de caché `CachePad`.
- `src/lap.rs`: aritmética de ticket numbers y mapeo de slots para anillos acotados.
- `src/spsc_ring.rs`: anillo SPSC acotado y su variante de asignación perezosa.
- `src/mpsc_ring.rs`: anillo MPSC acotado.
- `src/mpmc_ring.rs`: anillo MPMC acotado.
- `src/one.rs`: colas SPSC, MPSC y MPMC de capacidad 1.
- `src/seg_spsc.rs`: cola segmentada SPSC sin límite.
- `src/seg_mpsc.rs`: cola segmentada MPSC sin límite, cadena única de ticket numbers, FIFO global entre productores.
- `src/seg_shard.rs`: mecanismo de carriles compartido por colas segmentadas MPSC y MPMC: caché de carril por hilo, tabla de instalación perezosa de 16 slots, contención en la primera instalación, reciclaje de bloques de reserva, escaneo por mapa de bits y destrucción (función `std`).
- `src/seg_mpsc_shard.rs`: variante segmentada por hilo de productor para MPSC sin límite: 16 carriles independientes de `MpscSeg`, FIFO dentro del mismo hilo y desordenado entre hilos (función `std`).
- `src/seg_mpmc.rs`: cola segmentada MPMC sin límite, cadena única de ticket numbers, FIFO global entre productores.
- `src/seg_mpmc_shard.rs`: variante segmentada por hilo de productor para MPMC sin límite: 16 carriles independientes de `MpmcSeg`; el consumidor escanea todos los carriles; FIFO dentro del mismo hilo y desordenado entre hilos (función `std`).
- `src/intrusive.rs`: cola y nodo MPSC intrusivo.
- `src/awake.rs`: bandera de activación de tres estados.
- `src/sleep_gate.rs`: puerta de sueño `SleepGate`, que incluye el estado de reclamación en tránsito `PENDING`.
- `src/oneshot.rs`: handoff unidireccional de un solo valor: `OneshotTx`, `OneshotRx` y `oneshot` (función `std`).
- `src/backoff.rs`: reanudación por spín y cesión.
- `src/park.rs`: espera de direcciones, activación y timbre intra-proceso (función `std`).
- `src/barrier.rs`: barreras de memoria en los límites de activación. `light_barrier` / `heavy_barrier` forman un par asimétrico (en Linux, al registrar `membarrier` expedito, el camino crítico no emite vallas de hardware; en Windows se usa `compiler_fence` + `FlushProcessWriteBuffers` en el camino frío). `sc_fence` es la única valla dura del protocolo SC simétrico. `light_barrier_free` informa si la mitad ligera del protocolo asimétrico local está exenta de vallas de hardware (el llamador elige así entre los dos protocolos).
- `src/park_shared.rs`: controlador `SharedPark` entre procesos (función `std`) y tabla de espera compartida disponible sin `std`.
- `src/shm_ring.rs`: anillos SPSC y MPSC de memoria compartida (función `shm`).
- `src/shm_slab.rs`: slab paginado de memoria compartida (función `shm`).
- `src/error.rs`: `ShmError` (función `shm`).

## Uso e interfaz

Los anillos, colas de un solo slot y colas segmentadas intra-proceso implementan `hio_queue::RawQueue`. Tras importar el trait, se usan `try_push` y `try_pop`. `LazySpscRing` solo implementa `RawQueue`; los demás anillos acotados, colas de un solo slot y colas segmentadas implementan además `RawSelectQueue` para que el selector realice la extracción en dos fases.

### Anillos acotados

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
ring.try_push(1_u32).unwrap();
assert_eq!(ring.try_pop(), Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(ring.push_batch(&mut src), 2);
```

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` y `MpmcRing::new(cap)` crean colas con capacidad lógica `cap`.

`SpscRing` y `LazySpscRing` ofrecen `push_batch` y `pop_batch`; `MpscRing` ofrece `pop_batch`. `LazySpscRing` no asigna el array de slots hasta la primera escritura; `is_allocated` informa de ese estado.

`MpscRing` y `MpmcRing` publican elementos con marcas de slot de tipo `Release` y un par de barreras asimétricas (barrera ligera en el productor, barrera pesada en el lado de espera), acopladas a la detección de cola vacía del selector. El lado de consumo de `MpscRing` solo escribe su palabra en caché, sin CAS.

### Handoff de un solo slot y colas segmentadas

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
seg.push(2_u32);
assert_eq!(seg.try_pop(), Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` y `OneMpmc::new()` no aceptan capacidad; la capacidad lógica es fija en 1, y el estado y el slot son inline en la estructura.

`SpscSeg::new()`, `MpscSeg::new()` y `MpmcSeg::new()` crean colas sin límite. `push` no devuelve fallo; `trim_spare` libera bloques del pool de reserva y devuelve la cantidad. El número de bloques de reserva de las tres clases de cola es 1, 8 y 4 respectivamente.

### Colas intrusivas

```rust
use core::ptr::NonNull;
use hio_queue::{IntrusiveMpsc, MpscNode, PopRes};

let queue = IntrusiveMpsc::new();
let mut node = MpscNode::new();
// SAFETY: node es exclusivo y su dirección se mantiene válida hasta la extracción de la cola
unsafe { queue.push(NonNull::from(&mut node)) };
match unsafe { queue.try_pop() } {
  PopRes::Item(_) => {}
  PopRes::Empty => {}
  PopRes::Busy => {}
}
```

`IntrusiveMpsc::new` asigna un nodo stub en el heap. `push` enlaza el nodo con una sola `swap`; `try_pop` devuelve `PopRes::Busy` mientras el productor no ha completado el enlazado; `drain_batch(limit, on_item)` hace spín ante `Busy` y, bajo la restricción de un solo consumidor, extrae lotes de nodos y devuelve la cantidad.

### Activación, reanudación y estacionamiento

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Lado emisor: si el destino ya está despierto, devuelve true sin llamada al sistema; si una activación en tránsito aún no se ha concretado, emite la llamada al sistema por cuenta propia
let already_awake = flag.mark_notified();
// Bucle del destino: publica IDLE y devuelve si existe una activación en competencia
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

El constructor `new` de `AwakeFlag` devuelve estado `AWAKE`; `set_awake` borra la notificación pendiente; `reset_to_idle` publica `IDLE` antes de dormir. `mark_notified` registra la activación e indica si esta vez es necesaria una llamada al sistema: si el destino está despierto, devuelve verdadero; si solo está el bit `NOTIFIED`, significa que la llamada de otro emisor aún está en tránsito: primero se hace spín acotado y cesión hasta que se concrete; si el destino pasa a `AWAKE`, se considera entregado; si la reclamación se revoca, se reclama de nuevo y se devuelve falso, para que el llamador emita la llamada al sistema.

`BackoffCfg::new(spin_limit, yield_limit)` especifica los presupuestos; `Backoff::new` usa la configuración global actual; `with_cfg` usa una configuración explícita; `with_profile` recibe profundidades de spín y cesión deducidas de `HardwareProfile`; `for_selector_wait` se usa para la espera bloqueante del selector. `spin`, `snooze` y `yield_now` avanzan la secuencia; `is_done` informa del agotamiento del presupuesto; `reset` reinicia. `set_cfg` sobrescribe la configuración a nivel de proceso; `active_cfg` devuelve la configuración en vigor.

Las funciones `wait`, `wait_timeout`, `wake_one` y `wake_all` del módulo `hio_queue::park` operan sobre `AtomicU32`. `Doorbell` ofrece `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` y `park_until`.

### Interfaz de cola cruda

`RawQueue` define `Item` e `IS_BOUNDED` y ofrece los siguientes métodos:

- `unsafe try_push_ptr`: mueve un elemento desde un puntero; en caso de éxito, la propiedad transfiere a la cola.
- `try_push`, `try_push_one`: empujan por valor; si fallan, devuelven el valor original. `try_push_one` solo sondea una vez: si el anillo está lleno, falla de inmediato sin ejecutar el spín de tolerancia de anillo lleno del emisor bloqueante; deja a los envíos asíncronos y a `try_send` la gestión de su presupuesto de reintentos.
- `try_pop`, `try_pop_final`, `try_pop_cached`: extraen elementos; los dos últimos están destinados a las rutas de espera y selección para la re-inspección.
- `len`, `cap`, `is_empty`, `is_full`: consultan longitud y capacidad; en colas sin límite, `cap` devuelve `None`.

`RawSelectQueue` añade `Token` y `CLAIM_ON_SELECT`, y ofrece:

- `try_select`: intenta seleccionar el siguiente elemento legible y devuelve el token; si `CLAIM_ON_SELECT` es true, reserva el slot a la vez.
- `unsafe read_token`: extrae el elemento según el token.
- `unsafe drop_token`: descarta un token de slot no leído; es obligatorio llamarlo cuando `CLAIM_ON_SELECT` es true.

En `MpmcRing`, `OneMpmc` y `MpmcSeg`, `CLAIM_ON_SELECT` es true; en el resto de implementaciones, false.

`CachePad<T>` alinea el valor a línea de caché; `CachePad::new` lo construye y `into_inner` extrae el valor interno.

### Espera entre procesos

`OsSharedPark` implementa `wait_u32`, `wake_one` y `wake_all` de `hio_trait::SharedPark`. macOS resuelve `os_sync_wait_on_address` mediante `dlsym`; Linux usa `FUTEX_WAIT_BITSET` con plazos de reloj monotónico; Miri emplea una tabla intra-proceso; otros sistemas devuelven `Unsupported`.

`ShmParkTable<BUCKET>` es la tabla de conteo de esperas ubicada en la cabecera de la región compartida; contiene `magic`, `region_hash` y `wait_cnt_li`; `init_in_place(region_hash)` completa la inicialización. Cada palabra del bucket aloja el epoch de rotación en los 16 bits altos y el conteo de esperas del epoch actual en los 16 bajos; `waiter_epoch` y `waiter_count` leen cada mitad respectivamente; `pack_waiter(epoch, cnt)` empaqueta según ese layout. La espera entre procesos en Windows rota 16 semáforos nombrados según `epoch & 15`; direcciones distintas dentro del mismo bucket no se roban activaciones entre sí.

`ShmParkCtx { table, base_addr }` enlaza la tabla de esperas con la base del mapeo del proceso actual; `rel_offset` convierte una dirección atómica en offset dentro del mapeo.

### Anillos y estructuras paginadas de memoria compartida

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

La base de la región compartida de `ShmSpscRing` y `ShmMpscRing` está alineada a al menos 128 bytes; `ShmRingHdr`, `ShmProducerLine` y `ShmConsumerLine` se ubican en offsets 0, 128 y 256 respectivamente. El tipo de elemento de ambos anillos y de `ShmPagedSlab` requiere `Copy`.

Construcción y adjunción:

- `required_byte_len(cap)` devuelve el número exacto de bytes.
- `init_in_slice` inicializa dentro de una rebanada (slice) legible y escribible.
- `unsafe init_raw` inicializa sobre un puntero de mapeo crudo.
- `unsafe attach_raw` y `unsafe attach_shm` adjuntan sobre un mapeo ya inicializado; `attach_shm` recibe un `hio_trait::ShmRegion`.

`ShmSpscRing` ofrece `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` y `cap`. `ShmMpscRing` ofrece `try_push`, `try_pop`, `len`, `is_empty` y `cap`.

El anillo SPSC aísla el estado del productor y del consumidor, ideal para que cada PID de proceso de trabajo use un anillo. El anillo MPSC supone confianza mutua entre productores: si un productor se bloquea tras reclamar `tail` pero antes de publicar `slot.turn`, el consumidor se detendrá en ese slot incompleto.

`ShmPagedSlab` asigna slots en una región premapeada fija; ofrece `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` y `for_each_live`.

El estado de los slots se marca con `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` y `TAG_RETIRED`; al alcanzar `GEN_MAX` la generación se jubila permanentemente. `ShmHandle` empaqueta número de página, número de slot y generación; ofrece `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` y `from_u64`.

`ShmError` incluye `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` y `SlabFull`. `ShmSlabHdr` y `ShmSlabSlot` son las estructuras de cabecera y slot del slab exportadas.

## Detalle de la evaluación de rendimiento

${ ./bench/detail.md }
