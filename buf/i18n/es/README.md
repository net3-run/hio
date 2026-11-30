[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Capa base de búferes del runtime de hio: proporciona al bucle de eventos de un solo núcleo almacenamiento alineado, vistas compactas, propietarios locales no atómicos, una piscina de bloques de página alineados a página y un compositor de lectura y escritura sin encajonamiento.

En las llamadas de lectura/escritura de tipo completo, mientras el kernel retiene el búfer, el espacio de usuario no puede dejar punteros exclusivos; al retornar, el búfer debe devolverse intacto. `hio_buf` codifica estas restricciones como tipos: la dirección es estable durante el ciclo de vida, la propiedad se transfiere por completo y luego se reconstruye, y ni un fallo ni una cancelación fugan la asignación.

## Características principales

- La entrega no deja alias: el token mantiene la propiedad del bloque completo y durante el uso del kernel no hay referencias colgantes.
- Dirección estable: la carga en línea se promueve a un bloque compartido antes de entregarla al kernel; retirar el token no invalida el puntero.
- Vista compacta: los desplazamientos se guardan en `u32`; los cortes repetidos no generan nuevas asignaciones.
- Conteo no atómico: dentro de un solo núcleo se usa un entero ordinario para mantener el número de propietarios, ahorrando instrucciones atómicas。
- Piscina sin copia: el congelamiento solo transfiere la propiedad; el bloque se devuelve cuando se libera la última vista.
- Reclamación de inactividad: según el nivel máximo de actividad, se decide si se desmapea o se descartan las páginas residentes in situ.
- Fallo sin pérdida de búfer: el compositor devuelve el error junto con el búfer.
- Opcional `bytes`: proporciona envoltorios para `Bytes` y `BytesMut`.

## Estructura de archivos

- `src/lib.rs`: exportación de módulos; todos los tipos públicos se importan desde la raíz del crate.
- `src/error.rs`: `BufError` y la conversión a `io::Error`.
- `src/sys.rs`: llamadas de sistema privadas, indicios de página grande, mapeo y liberación de bloques de página, y descarte de páginas residentes.
- `src/raw.rs`: `IoPair`, y `ByteBuf` y `ByteBufMut` bajo la dependencia opcional de `bytes`.
- `src/aligned.rs`: `ALIGN_4K` y `AlignedBuf`.
- `src/slice.rs`: `Slice` y los rasgos de extensión de corte para lectura `IoBufExt` y escritura `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` y los tokens `LocalRaw` y `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` y `CLASS_CNT`.
- `src/comb.rs`: cuatro rasgos de compositor, además de `copy_managed` y `copy_managed_pooled`.
- `examples/buf_basic.rs`: demostración completa y ejecutable.

## Uso e interfaz

```rust
//! Walks the core of `hio_buf`: aligned storage and compact views, non-atomic
//! local owners, a page-aligned arena pool, and the rental stream combinators,
//! all driven by a tiny single-file executor over fragmented mock transports.

use std::{
  future::Future,
  io::{self, Error, ErrorKind},
  pin::pin,
  ptr::copy_nonoverlapping,
  slice::from_raw_parts,
  task::{Context, Poll, Waker},
};

use hio_buf::{
  ALIGN_4K, AlignedBuf, BufPool, IoBufExt, IoBufMutExt, IoPair, LocalBuf, LocalBufMut, PoolCfg,
  PooledBuf, ReadRentExt, SizeClass, WriteRentExt, copy_managed_pooled,
};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoSliceRaw,
  IoVecBuf, IoVecBufMut, SetLen,
};

/// Drives `fut` to completion on the current thread.
///
/// Every mock transport below finishes without waiting for a wake-up, so one
/// busy loop is enough.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmented source: one `read` hands out at most `frag` bytes.
struct FragRead {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragRead {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadRent for FragRead {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let take = (self.payload.len() - self.pos)
      .min(self.frag)
      .min(buf.buf_cap());
    let head = buf.as_uninit().as_mut_ptr().cast::<u8>();
    // SAFETY: `take` readable bytes start at `pos` inside the payload, and the
    // destination holds `buf_cap()` writable bytes.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: the copy above initialized exactly the first `take` bytes.
    unsafe { SetLen::set_len(&mut buf, take) };
    self.pos += take;
    (Ok(take), buf)
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (
      Err(Error::new(ErrorKind::Unsupported, "read_vec unused")),
      buf,
    )
  }
}

/// Fragmented sink: one `write` accepts at most `frag` bytes.
struct FragSink {
  out: Vec<u8>,
  frag: usize,
}

impl FragSink {
  fn new(frag: usize) -> Self {
    Self {
      out: Vec::new(),
      frag,
    }
  }
}

impl AsyncWriteRent for FragSink {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let take = buf.buf_len().min(self.frag);
    self.out.extend_from_slice(&buf.as_init()[..take]);
    (Ok(take), buf)
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut table = [IoSliceRaw::EMPTY; 2];
    let (raw, cnt) = buf.into_raw_vec(&mut table);
    let mut left = self.frag;
    let mut done = 0;
    for entry in &table[..cnt] {
      if left == 0 {
        break;
      }
      let take = entry.len.min(left);
      if take == 0 {
        continue;
      }
      // SAFETY: the split wrote one live entry per owned buffer, and `take`
      // stays inside that readable span.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` is the one un-restored token of this call.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Managed source: `fill_buf` lends a window of at most `frag` bytes.
struct FragReader {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragReader {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadManaged for FragReader {
  async fn fill_buf(&mut self) -> io::Result<&[u8]> {
    let end = (self.pos + self.frag).min(self.payload.len());
    Ok(&self.payload[self.pos..end])
  }

  fn consume(&mut self, amt: usize) {
    self.pos += amt;
  }
}

fn main() {
  // Aligned storage and compact views. `slice_mut` opens a writable window,
  // `read_exact` fills it, `into_inner` returns the owner, and `slice` then
  // reads the initialized prefix without a second allocation.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Two owned buffers become one scatter/gather vector for a single call.
  let head = aligned.slice(..7);
  let tail = LocalBuf::from_static(b" demo");
  let pair = IoPair::new(head, tail);
  let mut sink = FragSink::new(4);
  let (res, pair) = block_on(sink.write_vec_all(pair));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), b"aligned demo");
  let (head, tail) = pair.into_inner();
  assert_eq!(head.as_init(), b"aligned");
  assert_eq!(tail.as_slice(), b" demo");

  // Local owners. A frozen prefix and the frozen tail share one allocation,
  // slicing costs no copy, and the block is recovered once it is the sole
  // owner.
  let mut local = LocalBufMut::with_cap(64);
  local.put_slice(b"hello world");
  let head = local.split_to_frozen(5);
  let tail = local.freeze();
  assert_eq!(head.as_slice(), b"hello");
  assert_eq!(LocalBuf::slice(&tail, 1..).as_slice(), b"world");

  let mut seed = LocalBufMut::with_cap(64);
  seed.put_slice(b"reuse me: this payload outlives the inline slot");
  let frozen = seed.freeze();
  let view = LocalBuf::slice(&frozen, ..4);
  let frozen = frozen.try_into_mut().unwrap_err();
  drop(view);
  let mut again = frozen.try_into_mut().unwrap();
  again.clear();
  again.put_slice(b"rewritten");
  assert_eq!(again.as_slice(), b"rewritten");

  // Arena pool. One block of the smallest fitting class is filled by a
  // fragmented read and frozen without copying; the block returns when the
  // frozen view drops, and the idle arena is unmapped on the next trim.
  let pool = BufPool::with_cfg(PoolCfg::new().with_idle_tick_min(1));
  let block: PooledBuf = pool.alloc_for(2048).expect("a 2 KB block fits");
  assert_eq!(block.class(), SizeClass::K2);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  let mut stream = FragRead::new(b"pooled block", 3);
  let win = block.slice_mut(0..12);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let block = win.into_inner();
  let frozen = block.freeze();
  assert_eq!(frozen.as_slice(), b"pooled block");
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  drop(frozen);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 0);
  let reclaimed = pool.trim_idle_rss(1);
  assert_eq!(reclaimed, 1);
  assert_eq!(pool.live_arena_cnt(SizeClass::K2), 0);
  println!("pool reclaimed {reclaimed} idle arena");

  // Rental combinators. `read_exact` fills a fragmented source, `write_all`
  // drains a fragmented sink, and `copy_managed_pooled` moves a managed
  // reader's windows through one pooled block.
  let payload = b"fragmented rental transport";
  let mut src = FragRead::new(payload, 3);
  let (res, out) = block_on(src.read_exact(LocalBufMut::with_cap(payload.len())));
  res.unwrap();
  assert_eq!(out.as_slice(), payload);

  let mut sink = FragSink::new(4);
  let (res, back) = block_on(sink.write_all(out.freeze()));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(back.as_slice(), payload);

  let mut reader = FragReader::new(payload, 5);
  let mut sink = FragSink::new(4);
  let pool = BufPool::new();
  let total = block_on(copy_managed_pooled(&mut reader, &mut sink, &pool)).unwrap();
  assert_eq!(total, payload.len() as u64);
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(pool.live_block_cnt(SizeClass::K1), 0);
  println!("copied {total} byte through a pooled block");
}
```

Véase la demostración completa y ejecutable en [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Interfaz

### Almacenamiento alineado

La dirección inicial de `AlignedBuf` está alineada a `ALIGN_4K` (4096 bytes); la estructura ocupa 24 bytes y está pensada para lectura/escritura directa. Detenta la asignación del bloque completo; puede moverse entre hilos, pero no comparte bytes escribibles.

- `try_with_cap` / `with_cap`: asigna `cap` bytes; la longitud visible es cero. Si el layout no puede representarse, el primero devuelve `BufError::CapOverflow` y el segundo lanza un pánico.
- `with_zeroed`: asigna `cap` bytes con inicialización a cero; la longitud visible es igual a la capacidad.
- `from_slice`: asigna y copia `src`; la longitud visible es igual a la longitud del fragmento.
- `cap` / `len` / `is_empty`: capacidad, longitud visible y comprobación de vacío.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: dirección del primer byte y prefijo visible.
- `clear` / `truncate` / `set_len`: oculta todos los bytes, trunca o ajusta la longitud visible; `set_len` es `unsafe` y, al exceder la capacidad, trunca hasta ella.
- `hint_hugepage`: solicita al kernel que respalde esta asignación con páginas grandes; `false` indica que no es compatible, fue denegado o no hay bytes que indicar.

El valor vacío usa un puntero colgante con dirección `ALIGN_4K`; un fragmento de longitud cero sigue siendo válido. `Deref`, `AsRef` y `AsMut` apuntan al prefijo visible. El token de `IoBuf` es una dirección, capacidad y longitud; `IoBufMut` además entrega la capacidad completa al kernel.

### Vistas compactas

`Slice<B>` conserva `start..end` sobre el búfer subyacente; los dos desplazamientos se comprimen en `u32`. `Slice<Vec<u8>>` ocupa exactamente 32 bytes; recortar de nuevo no genera asignaciones.

- `Slice::new` / `new_mut`: comprueban el rango contra el prefijo inicializado y la capacidad escribible, respectivamente. Un desborde devuelve `BufError::SliceOutOfBound`; si el desplazamiento final no cabe en `u32`, devuelve `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: recuperan o prestan el propietario; los dos últimos salen de la vista.
- `start` / `end` / `range`: desplazamientos absolutos de la vista dentro del búfer subyacente.
- `sub_slice` / `sub_slice_mut` / `flatten`: continúan el corte o fusionan dos niveles de vista en uno.
- `IoBufExt::try_slice` / `slice`: crean una vista para cada búfer de solo lectura; `slice` lanza pánico ante un desborde.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: crean una vista escribible para cada búfer escribible.

`Slice` implementa `IoBuf`, `IoBufMut` y `SetLen`: al desmontar, desplaza la dirección subyacente al inicio visible; el token detenta el bloque completo y, al reconstruir, restaura la misma vista según el token.

### Vector de dos segmentos

`IoPair<A, B>` es una pareja de dos búferes; sus campos son públicos y una sola llamada permite enviar los dos segmentos.

- `new` / `into_inner`: envuelven y recuperan los dos propietarios.
- `IoVecBuf`: `vec_len` es siempre 2, `total_len` es la suma de las dos longitudes inicializadas y `into_raw_vec` escribe a lo sumario dos entradas.
- `IoVecBufMut`: `total_cap` es la suma de las dos capacidades; `into_raw_mut_vec` escribe a lo sumario dos entradas escribibles y `set_vec_len` completa primero el primer segmento antes de asignar el segundo.

Tras desmontar el primer búfer, un guardián retiene el token; si el desmontaje del segundo lanza pánico, el guardián restaura el primero: ni fuga ni doble liberación.

### Propietarios locales

`LocalBuf` y `LocalBufMut` pertenecen a un solo núcleo; el recuento de referencias se guarda en `Cell<u32>` y los tipos están marcados como ni `Send` ni `Sync`.

`LocalBuf` tiene tres modos de almacenamiento: las cargas de no más de 23 bytes (`INLINE_CAP`) se guardan en el propio valor; las cargas estáticas se prestan desde `&'static [u8]`; las cargas más grandes se colocan en bloques compartidos. Los bloques compartidos presentan dos tipos de cabecera: un bloque común coloca los 16 bytes de `RcShared` junto con la carga en la misma asignación, mientras que la cabecera separada `DetachedShared` se asigna por separado y apunta a un bloque sin cabecera del tamaño exacto. Solo `LocalBuf` implementa `Clone`: la carga en línea se copia byte a byte, la carga estática se comparte y el bloque compartido incrementa su contador de referencias en uno.

- `new` / `from_static`: el valor vacío no asigna; la carga estática no se copia.
- `copy_from_slice`: copia la carga en el valor en línea o en un bloque compartido común.
- `from_vec`: las cargas de no más de `INLINE_CAP` se copian en línea; las cargas más grandes toman directamente la asignación en el montón de `Vec`, sin copiar ni reasignar; los vectores vacíos se tratan como una copia normal y se liberan por sí solos.
- `len` / `is_empty` / `as_slice`: bytes visibles.
- `slice`: la carga en línea se copia en un nuevo valor en línea; las cargas estáticas y compartidas se comparten sin copia; en el bloque compartido, primero se incrementa el contador y luego se avanza el puntero.
- `split_to` / `split_off`: dividen los bytes visibles en dos en la posición indicada; en un bloque compartido solo se incrementa la referencia y se mueve el puntero, en la carga en línea se copia in situ.
- `try_into_mut`: solo tiene éxito cuando la carga es un bloque compartido común o un bloque con cabecera separada y `ref_cnt == 1`; las cargas en línea, las estáticas, las que aún tienen otros propietarios y los bloques de la pool se devuelven tal cual. El bloque con cabecera separada se desprende simultáneamente de la cabecera y se restaura como un búfer sin cabecera y escribible, usando la dirección base y la capacidad originales. En caso de éxito, si `len > 0`, desde `ptr` hasta el final del bloque todo es escribible; si `len == 0`, se recicla directamente el prefijo.

`IoBuf::into_raw` de `LocalBuf` promueve una carga en línea no vacía a un bloque compartido antes de entregarla; retirar el token no invalida la dirección cedida al kernel. Una carga en línea vacía devuelve una dirección colgante de longitud cero. El token `LocalRaw` retiene el valor original completo; `from_raw` lo recupera directamente.

`LocalBufMut` no tiene un camino en línea ni implementa `Clone`: `with_cap`, cuando `cap > 0`, asigna directamente un bloque sin cabecera de exactamente `cap` bytes, sin añadir ninguna cabecera, de modo que una solicitud de 4 KiB encaja justo en la clase de tamaño de 4 KiB del asignador; `cap == 0` no asigna, al igual que `new`. El destructor exclusivo libera directamente el bloque sin cabecera.

- `len` / `cap` / `is_empty` / `remaining_mut`: longitud visible, capacidad, comprobación de vacío y bytes restantes escribibles.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: lectura/escritura de bytes visibles y ajuste de longitud; `set_len` es `unsafe`.
- `clear`: oculta todos los bytes y, si es el único propietario, cuenta el prefijo liberado al inicio del bloque como capacidad; un bloque con cabecera separada se desprende simultáneamente de la cabecera y se restaura al estado sin cabecera.
- `reserve`: si la capacidad restante es suficiente, no se asigna nada; si es el único propietario y el bloque entero es suficiente, se mueve el prefijo de vuelta al inicio del bloque y se recicla; en caso contrario, se asigna un nuevo bloque sin cabecera cuya capacidad es el máximo entre `len + additional`, `GROW_MIN` (64) y el doble de la capacidad anterior, y luego se copia el prefijo.
- `put_slice` / `put_u8`: reservan espacio antes de añadir.
- `split_to_frozen` / `freeze`: congela los primeros `at` bytes o todo el rango en un `LocalBuf` solo de lectura, compartiendo el mismo bloque con el valor mutable sin superposición de rangos; un bloque sin cabecera obtiene una cabecera separada la primera vez que se comparte; `freeze`, para cargas de no más de `INLINE_CAP`, cambia a copia en línea y libera el bloque sin cabecera.

`LocalMutRaw` es el token que se entrega al kernel; `into_raw` de `LocalBufMut` cede su prefijo visible y `into_raw_mut` cede la capacidad completa.

### Piscina de bloques de página

`SizeClass` define cinco tamaños de bloque; `CLASS_CNT` es 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` son 1, 2, 4, 16 y 64 KB respectivamente.
- `block_per_arena`: las tres primeras clases tienen 64 bloques por área de bloques de página; `K16` tiene 32 y `K64` tiene 16.
- `arena_byte_len`: el tamaño de bloque por el número de bloques; siempre es un múltiplo entero de 4 KB.
- `for_size`: la clase mínima que puede contener ese tamaño; devuelve `None` para cero o superior a 64 KB.

`PoolCfg` describe la estrategia de reclamación; `new` por defecto no retiene áreas de bloques de página y reclama tras dos latidos de inactividad consecutivos.

- `with_min_keep_arena` / `min_keep_arena`: número mínimo de áreas de bloques de página que se retienen por clase cuando está inactiva.
- `with_idle_tick_min` / `idle_tick_min`: número de latidos de inactividad consecutivos antes de permitir la reclamación.

`BufPool` mantiene cinco rangos de zonas de páginas por núcleo; cada zona de páginas se mapea directamente desde el kernel y el estado de los bloques se comprime en un mapa de bits de `u64`: los bits de disponibilidad de las primeras 64 zonas de páginas están en línea en los cubos y las adicionales se colocan en un mapa de bits suplementario. La asignación y el retorno son rutas en línea de alto rendimiento; al devolver, solo se escribe un bit de disponibilidad cuando una zona de páginas pasa de estar completamente llena a tener bloques libres, y en los demás casos no se toca el mapa de bits. El estado de los cubos se guarda en un `UnsafeCell`; cada operación toma un único préstamo exclusivo dentro de la misma llamada y lo termina de inmediato, por lo que no hay conflictos de préstamo ni se paga la comprobación en tiempo de ejecución de `RefCell`; `handle_cnt` se coloca como primer campo de la estructura, compartiendo la primera línea de caché con la cuenta de `Rc` y los campos calientes del primer cubo; la ruta de retorno lo lee primero y luego decide si debe tocar el estado de disponibilidad.

- `new` / `with_cfg` / `cfg`: crea la piscina y lee o fija la estrategia.
- `alloc` / `alloc_for`: presta un bloque de la clase indicada o de la mínima clase que contenga ese tamaño; el segundo devuelve `None` para cero o un tamaño excesivo.
- `trim_idle_rss`: recibe una lectura de nanosegundos monótona, estima el nivel máximo con una media móvil ponderada exponencial de enteros, desmapea áreas de bloques de página inactivas o descarta páginas residentes in situ, y devuelve la cantidad reclamada.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: bloques activos, áreas de bloques de página mapeadas y bytes mapeados.
- Clonar solo incrementa el contador de manejadores; al liberar el último, las áreas de bloques de página completamente inactivas se desmapean de inmediato, mientras las ocupadas se liberan por sí solas al devolver el último bloque.
- Implementa `ReclaimHook`; `on_reclaim` reenvía a `trim_idle_rss`.

`PooledBuf` es un bloque escribible prestado; su destrucción, congelamiento o liberación del token devuelven el bloque al área de bloques de página.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: longitud visible, tamaño del bloque, clase y ajuste de longitud.
- `as_slice` / `as_mut_slice` / `set_len`: bytes visibles y ajuste de longitud `unsafe`.
- `freeze`: congela los bytes visibles en un `LocalBuf` y sustituye la cabecera por una cabecera de bloque con callback de liberación personalizado; incluso si todos los manejadores de la piscina se liberan, al destruirse la última vista el bloque se devuelve al área de bloques de página correcta; un valor vacío se devuelve directamente.
- Implementa `IoBuf`, `IoBufMut` y `SetLen`; el token `PooledRaw` retiene el bloque completo.

### Compositores

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` y `WriteAtRentExt` se implementan automáticamente para todas las corrientes correspondientes; devuelven un `impl Future` nativo, sin encajonar.

- `read_exact`: rellena `0..buf_cap()`; en la primera pasada se entrega directamente el búfer al flujo sin envolverlo en `Slice` y se devuelve al estar lleno; solo una lectura parcial o `Interrupted` entra en el bucle de reanudación; si la capacidad es cero, se resuelve directamente con éxito; si supera `u32::MAX`, se rechaza antes de la entrega; si la fuente termina antes de lo previsto, se emite `UnexpectedEof`; si el flujo reduce el búfer, se emite `InvalidData`.
- `write_all`: escribe todo el prefijo inicializado; en la primera pasada se entrega directamente el búfer y se devuelve al escribirlo todo de una vez; si el receptor no acepta ni un solo byte, se emite `WriteZero`.
- `write_vec_all`: escribe todo el vector según `total_len`; tras una escritura parcial, un cursor interno oculta los bytes aceptados y la siguiente iteración continúa desde la posición correcta.
- `read_exact_at`: lectura posicionada continua desde `off` con `&self`; el desplazamiento avanza con el progreso. Si la suma de desplazamientos excede `u64`, se emite `BufError::OffsetOverflow`.
- `write_all_at`: escritura posicionada exclusiva con `&mut self`, que evita la intercalación de escrituras sobre el mismo manejador.

Cuando un método produce un error, el búfer se devuelve junto con el error.

### Copia administrada

`copy_managed` y `copy_managed_pooled` escriben en el destino la ventana que el lector administrado presta en cada iteración: primero se copia a un área de intercambio, luego se retira con `consume`, y solo después se entrega para escribir, de modo que la escritura no toma prestado el búfer circular del lector.

- `copy_managed`: en la primera pasada se asigna un `LocalBufMut` sin cabecera de 64 KB fijos como almacén temporal y, a partir de entonces, en cada pasada se ejecuta `clear` y luego `put_slice`.
- `copy_managed_pooled`: la primera iteración toma de la piscina el bloque de la clase mínima que contenga el tamaño de la ventana; si la ventana crece, sube hasta `K64` como máximo; si excede todas las clases, se emite `InvalidInput`. El bloque de intercambio proviene de la piscina y se devuelve directamente ante un fallo o cancelación.
- Ambas devuelven el número total de bytes aceptados por el destino; si el recuento excede `u64`, se emite `InvalidData`.

La única diferencia es la procedencia del área de intercambio: el primero crea su propio bloque de montón, el segundo reutiliza un bloque de la piscina.

### Manejadores de bytes opcionales

Con la dependencia opcional de `bytes` activada, `ByteBuf` envuelve el inmutable `Bytes` y `ByteBufMut` envuelve `BytesMut`; ambos son `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, y conversión bidireccional con `Bytes`; implementa `IoBuf`, y el token es el propio `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; implementa `IoBuf`, `IoBufMut` y `SetLen`, y la dirección escribible cubre la capacidad completa.

### Errores

`BufError` tiene tres variantes: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` y `OffsetOverflow { off, delta }`; al convertirse a `io::Error`, todas se mapean a `InvalidInput`.
