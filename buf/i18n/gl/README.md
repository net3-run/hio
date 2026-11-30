[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Capa básica de búfer do tempo de execución de hio, que proporciona ao bucle de eventos de núcleo único almacamento aliñado, vistas compactas, propietario local non atómico, piscina de blocos de páxina aliñada, e combinadores de lectura/escrita sen encaixado.

Nas chamadas de lectura/escrita de tipo completado, mentres o núcleo retén o búfer, o espazo de usuario non pode deixar punteros exclusivos; á volta, o búfer devólvese tal e cal. `hio_buf` fixa estas restricións en tipos: o enderezo é estable durante todo o ciclo de vida, a propiedade entrégase no seu conxunto e reconstrúese, e nin a falla nin a cancelación producen fugal da asignación.

## Características principais

- A entrega non deixa alias: o token retén a propiedade de todo o bloque, e durante o uso do núcleo non hai referencias pendentes.
- Enderezo estable: a carga en liña promóvese a un bloque compartido antes de entregala ao núcleo; retirar o token non invalida o punteiro.
- Vistas compactas: os offsets gárdanse en `u32`, e a reposición non asigna memoria.
- Conteo non atómico: nun só núcleo mantense o número de propietarios con enteiros ordinarios, evitando instrucións atómicas.
- Copia nula na piscina: o xeo só transfire a propiedade; o bloque devólvese cando se libere a última vista.
- Recollida inactiva: segundo o nivel alto de actividade decídese se se desmapea ou se descartan as páxinas residentes in situ.
- A falla non perde o búfer: os combinadores devolven o erro xunto co búfer.
- `bytes` opcional: proporciona envoltorios de `Bytes` e `BytesMut`.

## Disposición de ficheiros

- `src/lib.rs`: exportación de módulos; todos os tipos públicos impórtanse da raíz da crate.
- `src/error.rs`: `BufError` e a conversión a `io::Error`.
- `src/sys.rs`: chamadas de sistema privadas, suxestións de páxinas grandes, mapeo e liberación de blocos de páxina, e descarte de páxinas residentes.
- `src/raw.rs`: `IoPair`, así como `ByteBuf` e `ByteBufMut` baixo a dependencia opcional de `bytes`.
- `src/aligned.rs`: `ALIGN_4K` e `AlignedBuf`.
- `src/slice.rs`: `Slice` e as traits de extensión de partición para lectura e escrita `IoBufExt` e `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` e os tokens `LocalRaw` e `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` e `CLASS_CNT`.
- `src/comb.rs`: as catro traits de combinador, así como `copy_managed` e `copy_managed_pooled`.
- `examples/buf_basic.rs`: demostración completa e executábel.

## Uso e interfaces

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

Véxase a demostración completa e executábel en [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Interfaces

### Almacamento aliñado

O enderezo inicial de `AlignedBuf` alíñase segundo `ALIGN_4K` (4096 bytes), a estrutura ocupa 24 bytes e permítelles lectura/escrita directa; retén en exclusiva todo o bloque asignado, pódese mover entre fios, pero non compite bytes de escritura.

- `try_with_cap` / `with_cap`: asignan `cap` bytes, a lonxitude visible é cero; cando o layout non o pode representar, a primeira devolve `BufError::CapOverflow` e a segunda provoca un pánico.
- `with_zeroed`: asigna `cap` bytes e inicialízaa a cero; a lonxitude visible iguala á capacidade.
- `from_slice`: asigna e copia `src`; a lonxitude visible iguala á da fatía.
- `cap` / `len` / `is_empty`: capacidade, lonxitude visible e comprobación de baleiro.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: enderezo do primeiro byte e prefacio visible.
- `clear` / `truncate` / `set_len`: oculta todos os bytes, trunca, axusta a lonxitude visible; `set_len` é `unsafe`, e ao superar a capacidade tróncase ata ela.
- `hint_hugepage`: pide ao núcleo que soste a asignación con páxinas grandes; `false` indica que non se soporta, que se rexeitou ou que non hai bytes que suxerir.

O valor baleiro emprega un punteiro pendente cun enderezo de `ALIGN_4K`; unha fatía de lonxitude cero segue sendo lícita; `Deref`, `AsRef` e `AsMut` apuntan todos ao prefacio visible. O token de `IoBuf` é un enderezo, capacidade e lonxitude; `IoBufMut` entrega ademais a capacidade enteira ao núcleo.

### Vistas compactas

`Slice<B>` garda `start..end` sobre o búfer subxacente; os dous offsets comprímense a `u32`, `Slice<Vec<u8>>` ocupa exactamente 32 bytes, e a reposición non asigna.

- `Slice::new` / `new_mut`: compróban a gama segundo o prefacio inicializado e a capacidade escribíbel respectivamente; un desbordamento devolve `BufError::SliceOutOfBound`, e cando o offset final non cabe en `u32` devólvese `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: recuperan ou prestan o propietario; as dúas últimas saen da vista.
- `start` / `end` / `range`: offsets absolutos da vista no búfer subxacente.
- `sub_slice` / `sub_slice_mut` / `flatten`: continúan a partición ou fusionan dúas capas de vista nunha só.
- `IoBufExt::try_slice` / `slice`: crean vistas para cada búfer de só lectura; `slice` provoca un pánico ao desbordar.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: crean vistas escribíbeis para cada búfer escribíbel.

`Slice` implementa `IoBuf`, `IoBufMut` e `SetLen`: ao desmontar, o enderezo subxacente desprázase ata o inicio visible; o token retén toda a asignación, e ao restaurar reconstrúese a mesma vista segundo o token.

### Vectores de dous segmentes

`IoPair<A, B>` é un par de dous búferes; os campos son públicos e unha chamada basta para enviar dous segmentes.

- `new` / `into_inner`: encapsulan e recuperan dous propietarios.
- `IoVecBuf`: `vec_len` é sempre 2, `total_len` é a suma das dúas lonxitudes inicializadas, `into_raw_vec` escribe no máximo dous elementos.
- `IoVecBufMut`: `total_cap` é a suma das dúas capacidades, `into_raw_mut_vec` escribe no máximo dous elementos escribíbeis, `set_vec_len` enche primeiro o primeiro segmento e despois asigna o segundo.

Ao desmontar o primeiro búfer, o garda retén antes o token; se o desmonte do segundo provoca un pánico, o garda restaura o primeiro, sen fugas nin liberacións duplicadas.

### Propietario local

`LocalBuf` e `LocalBufMut` pertencen só a un núcleo; a contaxe de referencias gardase nun `Cell<u32>`, e os tipos marcanse como nin `Send` nin `Sync`.

`LocalBuf` ten tres modos de almacenamento: as cargas non superiores a 23 bytes (`INLINE_CAP`) van dentro do valor; as cargas estáticas em empréstimo de `&'static [u8]`; as cargas maiores van nun bloco compartido. O bloco compartido ten dous tipos de cabeceira: no bloco normal, os 16 bytes de `RcShared` e a carga van na mesma asignación; a cabeceira desprendida `DetachedShared` asignase por separado e apunta a un bloco nudo de tamaño exacto. Só `LocalBuf` implementa `Clone`: a carga en liña cópiase byte a byte, a carga estática compártese, e ao bloco compartido súmase un.

- `new` / `from_static`: o valor baleiro non asigna, a carga estática non se copia.
- `copy_from_slice`: copia a carga nun valor en liña ou nun bloco compartido normal.
- `from_vec`: as cargas non superiores a `INLINE_CAP` cópianse en liña; as cargas maiores recollen directamente a asignación en memoria de apilado do `Vec`, sen copiar nin reasignar; o vector baleiro trátase como copia normal e libérase por si só.
- `len` / `is_empty` / `as_slice`: bytes visibles.
- `slice`: a carga en liña cópiase a un novo valor en liña; as estáticas e os blocos compartidos compártense sen copia, e ao bloque compartido súmase un antes de avanzar o punteiro.
- `split_to` / `split_off`: parten os bytes visibles nunha posición dada; ao bloque compartido só súmase unha referencia e móvese o punteiro, a carga en liña cópiase in situ.
- `try_into_mut`: só ten éxito cando a carga é un bloco compartido normal ou un bloco de cabeceira desprendida e `ref_cnt == 1`; a carga en liña, a carga estática, a presenza doutros propietarios e os blocos de puzo devólvense intactos. O bloco de cabeceira desprendida desprende a cabeceira á vez e restablecese como buffer escribible sen cabeceira coa base orixinal e a capacidade. Ao ter éxito, se `len > 0`, dende `ptr` ata o final do bloco é escribíbel; se `len == 0`, recóllese o prefijo baleiro.

O `IoBuf::into_raw` de `LocalBuf` promove primeiro a carga en liña non baleira a un bloque compartido; retirar o token non invalida o enderezo entregado ao núcleo; a en liña baleira devolve un enderezo pendente de lonxitude cero. O token `LocalRaw` retén o valor orixinal completo, e `from_raw` recómpoo directamente.

`LocalBufMut` non ten camiño en liña nin implementa `Clone`: `with_cap` cando `cap > 0` asigna directamente un bloco nudo sen cabeceira de exactamente `cap` bytes, sen engadir ningunha cabeceira, polo que unha solicitude de 4 KiB coincide exactamente coa clase de tamaño de 4 KiB do asignador; `cap == 0` non asigna, igual ca `new`. A destrución exclusiva libera directamente o bloco nudo.

- `len` / `cap` / `is_empty` / `remaining_mut`: lonxitude visible, capacidade, comprobación de baleiro e restantes escribíbeis.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: lectura/escrita dos bytes visibles e axuste de lonxitude; `set_len` é `unsafe`.
- `clear`: oculta todos os bytes, e cando é o único propietario, recóllese o prefijo baleiro á fronte do bloco e cómputase de novo na capacidade; o bloco de cabeceira desprendida desprende a cabeceira á vez, restablecendo o estado sen cabeceira.
- `reserve`: se a capacidade restante é suficiente, non se asigna; se é o único propietario e o bloco completo é suficiente, móvese o prefijo á fronte do bloco e recóllese; en caso contrario, asignase un novo bloco nudo, e a capacidade tómase como o máximo de `len + additional`, `GROW_MIN` (64) e o dobre da capacidade anterior, e cópiase o prefijo.
- `put_slice` / `put_u8`: aseguran espazo antes de anadir.
- `split_to_frozen` / `freeze`: conxela os primeiros `at` bytes ou o tramo completo nun `LocalBuf` so de lectura, compartindo o mesmo bloco co valor mutable sen que os intervalos se superpoñan; ao primeiro compartimento dun bloco sen cabeceira engádese unha cabeceira desprendida, e `freeze` para cargas non superiores a `INLINE_CAP` muda á copia en liña e libera o bloco nudo.

`LocalMutRaw` é o token entregado ao núcleo; `into_raw` de `LocalBufMut` entrega o seu prefacio visible, e `into_raw_mut` entrega a capacidade enteira.

### Piscina de blocos de páxina

`SizeClass` son cinco categorías de tamaño de bloque; `CLASS_CNT` é 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` son 1, 2, 4, 16 e 64 KB respectivamente.
- `block_per_arena`: nas tres primeiras categorías, 64 blocos por zona de páxina; `K16` ten 32 e `K64` ten 16.
- `arena_byte_len`: tamaño de bloque por número de blocos, sempre múltiplo enteiro de 4 KB.
- `for_size`: a mínima categoría que acolla ese tamaño; cero ou máis de 64 KB devolve `None`.

`PoolCfg` describe a estratexia de recollida; `new` por defecto non retén zonas de páxina; recólleses despois de dous tempos de inactividade consecutivos.

- `with_min_keep_arena` / `min_keep_arena`: número mínimo de zonas de páxina a manter en cada categoría cando está inactiva.
- `with_idle_tick_min` / `idle_tick_min`: cantos tempos de inactividade consecutivos antes de permitir a recollida.

`BufPool` mantén dentro dun único núcleo cinco rangos de blocos de páxina, cada rango mapease directamente desde o núcleo, e o estado dos blocos comprímese nun mapa de bits `u64`: os bits de dispoñibilidade dos primeiros 64 rangos van en liña no balde, mentres que os demais van nun mapa de bits complementario. A asignación e a devolución son camiños quentes en liña; á devolución só se escribe o bit de dispoñibilidade cando un rango pasa de completamente cheo a ter un bloco libre, nos demais casos non se toca o mapa de bits. O estado do balde vai nun `UnsafeCell`, cada operación só toma un préstamo exclusivo unha vez dentro da mesma chamada e remátase inmediatamente, polo que non xorde conflito de préstamos nin se paga a verificación en tempo de execución de `RefCell`; `handle_cnt` púxose no primeiro campo da estrutura, comparte a liña de caché principal co recuento de `Rc` e o campo quente do primeiro balde, o camiño de devolución léoo antes de decidir se toca o estado de baleiro.

- `new` / `with_cfg` / `cfg`: crea a piscina e lía ou establece a estratexia.
- `alloc` / `alloc_for`: prestan un bloque da categoría indicada ou da mínima que acolla ese tamaño; a segunda devolve `None` para cero e tamaños excesivos.
- `trim_idle_rss`: recibe lecturas monótonas en nanosegundos, estima o nivel alto cunha media móbil ponderada exponencial en enteiros, desmapea zonas de páxina inactivas ou descarta in situ as páxinas residentes, e devolve a cantidade recollida.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: blocos activos, zonas de páxina mapeadas e bytes mapeados.
- Clonar só incrementa a contaxe de manexas; cando se libere a última manexa, as zonas de páxina totalmente inactivas desmapeanse de inmediato, e as ocupadas libéranse ao devolverse o último bloque.
- Implementa `ReclaimHook`; `on_reclaim` remite a `trim_idle_rss`.

`PooledBuf` é un bloque escribíbel prestado; o desmonte, o xeo ou a liberación do token devolven o bloque á zona de páxina.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: lonxitude visible, tamaño do bloque, categoría e axuste de lonxitude.
- `as_slice` / `as_mut_slice` / `set_len`: bytes visibles e axuste de lonxitude `unsafe`.
- `freeze`: xela os bytes visibles nun `LocalBuf` e cambia o cabezal por un cabezal de bloque con callback de liberación personalizado; aínda que se liberen todas as manexas da piscina, ao desmontarse a última vista devólvese o bloque á zona de páxina correcta; o valor baleiro devólvese directamente.
- Implementa `IoBuf`, `IoBufMut` e `SetLen`; o token `PooledRaw` retén todo o bloque.

### Combinadores

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` e `WriteAtRentExt` implántanse automaticamente para todos os fluxos correspondentes, devolven `impl Future` nativo, sen encaixado.

- `read_exact`: enche `0..buf_cap()`; a primeira pasada entrega o buffer directamente ao fluxo, sen envolver nun `Slice`, cando se enche devolve, só unha lectura parcial ou `Interrupted` entra no bucle de continución; capacidade cero acádese directamente, superar `u32::MAX` recházase antes de entregar; se a fonte remata antes, éronse `UnexpectedEof`, se o fluxo achica o buffer, éronse `InvalidData`.
- `write_all`: escribe todo o prefijo inicializado; a primeira pasada tamén entrega o buffer directamente, cando se escribiu todo á vez devolve; se o receptor non acepta nin un byte, éronse `WriteZero`.
- `write_vec_all`: escribe todo o vector segundo `total_len`; tras unha escritura parcial, o cursor interno oculta os bytes aceptados e a seguinte volda segue pola posición correcta.
- `read_exact_at`: con `&self`, lectura localizada continua desde `off`; o offset avanza co progreso; se a suma de offsets supera `u64` dá `BufError::OffsetOverflow`.
- `write_all_at`: con `&mut self`, escritura localizada exclusiva para evitar o entrelazamento de escrituras na mesma manexa.

Cando algún método dá erro, o búfer devólvese xunto co erro.

### Copia xestionada

`copy_managed` e `copy_managed_pooled` escriben na saída cada xanela que o lector xestionado presta; a xanela cópiase primeiro nun almacenamento temporal, despois retírase con `consume`, e só entón envíase á escritura, de modo que a escritura non preste o búfer circular do lector.

- `copy_managed`: a primeira pasada asigna un `LocalBufMut` sen cabeceira de 64 KB fixos como buffer intermedio, e despois en cada pasada faina `clear` e `put_slice`.
- `copy_managed_pooled`: na primeira volda toma da piscina o bloque mínimo que acolla o tamaño da xanela; cando a xanela crece, sobe ata `K64` como máximo; superar todas as categorías dá `InvalidInput`; o bloque temporal vén da piscina e devólvese directamente en caso de fallo ou cancelación.
- Ambos devolven o total de bytes aceptados pola saída; se a contaxe supera `u64` dá `InvalidData`.

A diferenza entre ambos só está na orixe da temporización: o primeiro crea o seu propio bloque do montón, o segundo reutiliza un bloque da piscina.

### Manexas de bytes opcionais

Coa dependencia opcional de `bytes` activada, `ByteBuf` encapsula un `Bytes` inmutábel e `ByteBufMut` encapsula un `BytesMut`; ambos son `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, e conversión bidireccional con `Bytes`; implementa `IoBuf`, o token é `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; implementa `IoBuf`, `IoBufMut` e `SetLen`, os enderezos escribíbeis cubren a capacidade enteira.

### Erros

`BufError` ten tres variantes: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` e `OffsetOverflow { off, delta }`; ao converterse a `io::Error` mapeándefi unificadamente a `InvalidInput`.
