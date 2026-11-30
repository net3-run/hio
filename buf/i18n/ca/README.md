[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Capa bàsica de buffers del temps d'execució de hio, que proporciona emmagatzematge alineat, vistes compactes, propietat local no atòmica, un pool de blocs de pàgina alineats a pàgina, i combinadors de lectura/escriptura sense encaixat per a un bucle d'esdeveniments de nucli únic.

Les trucades de lectura/escriptura de tipus de completament no permeten deixar punyers exclusius a l'espai d'usuari mentre el nucli reté el buffer, i en tornar, el buffer s'ha de restituir íntegre. `hio_buf` converteix aquests vincles en tipus: l'adreza roman estable durant tot el cicle de vida, la propietat es lliura íntegra i es reconstrueix, ni l'error ni la cancel·lació fensen assignacions.

## Característiques principals

- Lliurament sense àlies: el testimoni reté la propietat del bloc sencer, i durant la utilització pel nucli no hi ha referències pendents.
- Estabilitat d'adreça: la càrrega en línia es promou a un bloc compartit abans de lliurar-la al nucli; treure el testimoni no invalida els punyers.
- Vistes compactes: els desplaçaments es guarden en `u32`; el re-tallat no genera assignacions.
- Compte no atòmic: dins d'un sol nucli es manté el nombre de propietaris amb enters normals, eliminant instruccions atòmiques。
- Pool sense còpia: la congelació només transfireix la propietat; el bloc es retorna quan es desa la darrera vista.
- Recuperació d'inactius: en funció de la marca d'aigua alta d'activitat, es decideix si es desfà el mapeig o si es descarten in situ les pàgines residents.
- Error sense pèrdua de buffer: els combinadors retornen l'error juntament amb el buffer.
- `bytes` opcional: proporciona envoltadors per a `Bytes` i `BytesMut`.

## Disposició dels fitxers

- `src/lib.rs`: exportació de mòduls; tots els tipus públics s'importen des de l'arrel del crate.
- `src/error.rs`: `BufError` i la conversió cap a `io::Error`.
- `src/sys.rs`: trucades de sistema privades, indicis de pàgines grans, mapeig i alliberament de blocs de pàgina, descart de pàgines residents.
- `src/raw.rs`: `IoPair`, i sota la dependència opcional de `bytes`, `ByteBuf` i `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` i `AlignedBuf`.
- `src/slice.rs`: `Slice` i els trets d'extensió de tallat per a les bandes de lectura i escriptura, `IoBufExt` i `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` i els testimonis `LocalRaw` i `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` i `CLASS_CNT`.
- `src/comb.rs`: els quatre trets de combinador, i `copy_managed` i `copy_managed_pooled`.
- `examples/buf_basic.rs`: demostració completa i executable.

## Ús i interfície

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

Vegeu la demostració completa i executable a [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Interfície

### Emmagatzematge alineat

L'adreza inicial d'`AlignedBuf` està alineada a `ALIGN_4K` (4096 bytes); l'estructura ocupa 24 bytes i permet lectura/escriptura directa. Reté l'assignació sencera en exclusiva, es pot moure entre fils, però no comparteix bytes escripturables.

- `try_with_cap` / `with_cap`: assignen `cap` bytes amb longitud visible zero; si el disseny no el pot representar, el primer retorna `BufError::CapOverflow` i el segon provoca un pànic.
- `with_zeroed`: assigna `cap` bytes i els inicialitza a zero; la longitud visible és igual a la capacitat.
- `from_slice`: assigna i copia `src`; la longitud visible és igual a la longitud de la rodona.
- `cap` / `len` / `is_empty`: capacitat, longitud visible i comprovació de buit.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adreza del primer byte i prefix visible.
- `clear` / `truncate` / `set_len`: amaga tots els bytes, retalla, ajusta la longitud visible; `set_len` és `unsafe` i, si supera la capacitat, retalla fins a la capacitat.
- `hint_hugepage`: sol·licita al nucli que backi aquesta assignació amb pàgines grans; `false` indica que no és compatible, que s'ha rebutgat o que no hi ha bytes per indicar.

El valor buit utilitza un punyer pendent a l'adreça `ALIGN_4K`; una rodona de longitud zero segueix sent vàlida. `Deref`, `AsRef` i `AsMut` apunten tots al prefix visible. El testimoni `IoBuf` conté adreça, capacitat i longitud; `IoBufMut` a més lliura la capacitat sencera al nucli.

### Vistes compactes

`Slice<B>` guarda `start..end` sobre el buffer subjacent; els dos desplaçaments es comprimeixen en `u32`, `Slice<Vec<u8>>` ocupa exactament 32 bytes, i el re-tallat no genera assignacions.

- `Slice::new` / `new_mut`: verifiquen el rang segons el prefix inicialitzat i la capacitat escripturable respectivament; fora de límits retorna `BufError::SliceOutOfBound`, i si el desplaçament final no encaixa en `u32` retorna `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: recuperen o presten el propietari; les dues darreres surten de la vista.
- `start` / `end` / `range`: desplaçaments absoluts de la vista dins del buffer subjacent.
- `sub_slice` / `sub_slice_mut` / `flatten`: segueixen tallant o fusionen dues capes de vista en una.
- `IoBufExt::try_slice` / `slice`: tallen una vista per a cada buffer de només lectura; `slice` provoca pànic en cas de sortir de límits.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: tallen vistes escripturables per a cada buffer escripturable.

`Slice` implementa `IoBuf`, `IoBufMut` i `SetLen`: en descomposar, l'adreza subjacent s'avança fins al començament visible; el testimoni reté l'assignació sencera, i en reconstruir es restaura la mateixa vista a partir del testimoni.

### Vector de dos segments

`IoPair<A, B>` és un parell de dos buffers amb camps públics; una sola crida permet enviar dos segments.

- `new` / `into_inner`: envolten i recuperen dos propietaris.
- `IoVecBuf`: `vec_len` és sempre 2, `total_len` és la suma de les dues longituds inicialitzades, i `into_raw_vec` escriu com a molt dos elements.
- `IoVecBufMut`: `total_cap` és la suma de les dues capacitats, `into_raw_mut_vec` escriu com a molt dos elements escripturables, i `set_vec_len` omple el primer segment abans d'assignar el segon.

Després de descompondre el primer buffer, la guàrdia reté el testimoni; si el desmuntatge del segon provoca pànic, la guàrdia restaura el primer, sense fugi ni alliberament doble.

### Propietat local

`LocalBuf` i `LocalBufMut` només pertanyen a un sol nucli; el comptador de referències resideix en `Cell<u32>` i el tipus està marcat com a ni `Send` ni `Sync`.

`LocalBuf` té tres modes d'emmagatzematge: les càrregues de fins a 23 bytes (`INLINE_CAP`) es col·loquen dins del valor; les càrregues estàtiques s'emprèn com a `&'static [u8]`; les càrregues més grans es desen en un bloc compartit. Els blocs compartits tenen dos tipus de capçalera: el bloc normal col·loca 16 bytes de `RcShared` i la càrrega a la mateixa assignació, mentre que la capçalera separada `DetachedShared` s'assigna per separat i apunta a un bloc nu de mida exacta. Només `LocalBuf` implementa `Clone`: la càrrega en línia es copia byte a byte, la càrrega estàtica es comparteix i el bloc compartit s'incrementa.

- `new` / `from_static`: el valor buit no assigna; la càrrega estàtica no es copia.
- `copy_from_slice`: copia la càrrega al valor en línia o al bloc compartit normal.
- `from_vec`: les càrregues que no superin `INLINE_CAP` es copien en línia; les càrregues més grans prenen directament l'assignació de pila del `Vec`, sense còpia ni reassignació; el vector buit es tracta com a còpia normal i es llibera per si mateix.
- `len` / `is_empty` / `as_slice`: bytes visibles.
- `slice`: la càrrega en línia es copia a un nou valor en línia; les estàtiques i els blocs compartits es comparteixen sense còpia, i els blocs compartits primer incrementen el compte i després avancen el punyer.
- `split_to` / `split_off`: divideixen els bytes visibles en dos a la posició indicada; els blocs compartits només incrementen la referència i mouen el punyer, i les càrregues en línia es copien in situ.
- `try_into_mut`: només té èxit quan la càrrega és un bloc compartit normal o un bloc amb capçalera separada i `ref_cnt == 1`; en línia, estàtic, amb altres propietaris o blocs de pool es retornen sense canvis. El bloc amb capçalera separada també es desliga de la capçalera i es recupera com a buffer escripturable sense capçalera segons la base i la capacitat originals. En tenir èxit, amb `len > 0`, des de `ptr` fins al final del bloc és escripturable; amb `len == 0`, el prefix es recupera directament.

El `IoBuf::into_raw` de `LocalBuf` primer promou la càrrega en línia no buida a un bloc compartit; treure el testimoni no invalida l'adreza lliurada al nucli. Una càrrega en línia buida retorna una adreza pendent de longitud zero. El testimoni `LocalRaw` reté íntegrament el valor original; `from_raw` el recupera directament.

`LocalBufMut` no té camí en línia ni implementa `Clone`: `with_cap`, quan `cap > 0`, assigna directament un bloc nu sense capçalera de just `cap` bytes, sense afegir cap capçalera, de manera que una sol·licitud de 4 KiB encertarà exactament la classe de mida de 4 KiB de l'assignador; `cap == 0` no assigna, igual que `new`. La destrucció exclusiva allibera el bloc nu directament.

- `len` / `cap` / `is_empty` / `remaining_mut`: longitud visible, capacitat, comprovació de buit i rest escripturable.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: lectura/escriptura dels bytes visibles i ajust de longitud; `set_len` és `unsafe`.
- `clear`: amaga tots els bytes i, si és l'únic propietari, torna a comptar el prefix buidat al capdavant del bloc cap a la capacitat; el bloc amb capçalera separada també es desliga de la capçalera i recupera l'estat sense capçalera.
- `reserve`: si la capacitat restant n'és prou, no s'assigna; si és l'únic propietari i tot el bloc n'és prou, es mou el prefix al capdavant del bloc i es recupera el prefix; altrament, s'assigna un bloc nu nou, amb la capacitat presa com a màxim de `len + additional`, `GROW_MIN` (64) i el doble de la capacitat antiga, i després es copia el prefix.
- `put_slice` / `put_u8`: primer assegura l'espai i després hi afegeix darrere.
- `split_to_frozen` / `freeze`: congela els primers `at` bytes o el segment sencer en un `LocalBuf` només de lectura, comparteix el mateix bloc amb el valor mutable i els rangs no se solapen; els blocs sense capçalera hi afegeixen una capçalera separada en compartir-se per primer cop; `freeze`, per a càrregues que no superin `INLINE_CAP`, canvia a còpia en línia i allibera el bloc nu.

`LocalMutRaw` és el testimoni que es lliura al nucli; `into_raw` de `LocalBufMut` lliura el seu prefix visible, i `into_raw_mut` lliura la capacitat sencera.

### Pool de blocs de pàgina

`SizeClass` són cinc classes de mida de bloc; `CLASS_CNT` és 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` és 1, 2, 4, 16 i 64 KB respectivament.
- `block_per_arena`: les tres primeres classes tenen 64 blocs per arena de pàgines, `K16` n'hi té 32 i `K64` n'hi té 16.
- `arena_byte_len`: mida del bloc multiplicada pel nombre de blocs, sempre un múltiple enter de 4 KB.
- `for_size`: la classe mínima que pot contenir la mida indicada; zero o més de 64 KB retorna `None`.

`PoolCfg` descriu l'estratègia de recuperació; `new` per defecte no retén zones de blocs de pàgina i recupera només després de dos cicles d'inactivitat consecutius.

- `with_min_keep_arena` / `min_keep_arena`: nombre mínim de zones de blocs de pàgina a mantenir per classe quan està inactiva.
- `with_idle_tick_min` / `idle_tick_min`: nombre de cicles d'inactivitat consecutius abans de permetre la recuperació.

`BufPool` manté en un sol nucli cinc zones de blocs de pàgina, cadascuna mapejada directament del nucli; l'estat dels blocs s'empaqueta en un mapa de bits `u64`: els bits de disponibilitat de les primeres 64 zones de pàgines van en línia al gou, i els de més zones van en un mapa de bits complementari. L'assignació i la devolució són camins calents en línia; en la devolució, només s'escriu el bit de disponibilitat quan una zona de pàgines passa de plena a tenir espai lliure, i en els altres casos no es toca el mapa de bits. L'estat del gou es guarda en `UnsafeCell`, i cada operació només pren un préstec exclusiu un cop dins de la mateixa crida i el tanca immediatament, de manera que no es generen conflictes de préstec ni es paga la verificació en temps d'execució de `RefCell`; `handle_cnt` es col·loca com a primer camp de l'estructura, compartint el primer lliní de cau amb el comptador de `Rc` i el camp calent del primer gou; el camí de devolució el llegeix primer i després decideix si ha de tocar l'estat lliure.

- `new` / `with_cfg` / `cfg`: creen el pool i llegeixen o estableixen l'estratègia.
- `alloc` / `alloc_for`: presten un bloc de la classe indicada o de la classe mínima que contingui la mida; el segon retorna `None` per a zero o mides excessives.
- `trim_idle_rss`: rep una lectura monòtona en nanosegons, estima la marca d'aigua alta mitjançant una mitjana mòbil ponderada exponencial amb enters, desmapa zones de blocs de pàgina inactives o descarta in situ pàgines residents, i retorna el nombre recuperat.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: blocs actius, zones de blocs de pàgina mapejades i nombre de bytes mapejats.
- El clonat només incrementa el comptador de mànegues; en alliberar la darrera mànega, les zones de blocs de pàgina totalment inactives es desmapen immediatament, i les zones ocupades s'alliberen elles mateixes quan es retorna l'últim bloc.
- Implementa `ReclaimHook`; `on_reclaim` reenvia a `trim_idle_rss`.

`PooledBuf` és un bloc escripturable prestat; el destruidor, la congelació o el lliurament del testimoni tornen el bloc a la zona de blocs de pàgina.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: longitud visible, mida del bloc, classe i ajust de longitud.
- `as_slice` / `as_mut_slice` / `set_len`: bytes visibles i ajust de longitud `unsafe`.
- `freeze`: congela els bytes visibles en un `LocalBuf` i substitueix la capçalera per una capçalera de bloc amb callback d'alliberament personalitzat; fins i tot si es lliuren totes les mànegues del pool, el destruidor de la darrera vista retorna el bloc a la zona de blocs de pàgina correcta; el valor buit es retorna directament.
- Implementa `IoBuf`, `IoBufMut` i `SetLen`; el testimoni `PooledRaw` reté el bloc sencer.

### Combinadors

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` i `WriteAtRentExt` s'implementen automàticament per a tots els fluxos corresponents i retornen `impl Future` natiu, sense encaixat.

- `read_exact`: omple `0..buf_cap()`; la primera passada entrega el buffer directament al flux, sense embolicar-lo en `Slice`; quan està ple, retorna; només si hi ha una lectura parcial o `Interrupted` s'entra al cicle de continuació; amb capacitat zero té èxit directe; superar `u32::MAX` es rebutja abans de la entrega; si la font acaba abans, es notifica `UnexpectedEof`; si el flux redueix el buffer, es notifica `InvalidData`.
- `write_all`: escriu tot el prefix inicialitzat; la primera passada també entrega el buffer directament, i si s'escriu tot d'un cop, retorna; si el receptor no n'accepta ni un byte, es notifica `WriteZero`.
- `write_vec_all`: escriu el vector sencer segons `total_len`; després d'una escriptura parcial, el cursor intern amaga els bytes acceptats i la següent passada continua des de la posició correcta.
- `read_exact_at`: amb `&self` llegeix de manera posicional i contínua des de `off`, i el desplaçament avança amb el progrés; si la suma de desplaçaments supera `u64`, s'informa `BufError::OffsetOverflow`.
- `write_all_at`: amb `&mut self` escriu de manera posicional en exclusiva, evitant el creuament d'escriptures sobre la mateixa mànega.

En cas d'error en qualsevol mètode, el buffer es retorna juntament amb l'error.

### Còpia gestionada

`copy_managed` i `copy_managed_pooled` escriuen al punt de sortida cada finestra que pren el lector gestionat: primer la finestra es copia a un espai temporal, després `consume` la jubila, i només aleshores es lliura l'escriptura; per tant, l'escriptura no presta el buffer circular del lector.

- `copy_managed`: la primera ronda assigna un `LocalBufMut` sense capçalera fix de 64 KB com a memòria intermèdia, i a partir d'aleshores, cada ronda fa `clear` i després `put_slice`.
- `copy_managed_pooled`: la primera passada pren del pool el bloc de la classe mínima que contingui la mida de la finestra; si la finestra creix, puja fins a `K64` com a màxim; si supera totes les classes, s'informa `InvalidInput`; el bloc temporal prové del pool i en cas d'error o cancel·lació es retorna directament.
- Ambdós retornen el nombre total de bytes que el punt de sortida ha acceptat; si el comptatge supera `u64`, s'informa `InvalidData`.

L'única diferència entre ells és l'origen de l'espai temporal: el primer crea un bloc de pilota propi, el segon reutilitza blocs del pool.

### Mànegues de bytes opcionals

Amb la dependència opcional de `bytes` activada, `ByteBuf` envolta un `Bytes` inmutable i `ByteBufMut` envolta un `BytesMut`; tots dos són `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, i conversió bidireccional amb `Bytes`; implementa `IoBuf`, i el testimoni és el `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; implementa `IoBuf`, `IoBufMut` i `SetLen`, i l'adreza escripturable cobreix la capacitat sencera.

### Errors

`BufError` té tres variants: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` i `OffsetOverflow { off, delta }`; en convertir a `io::Error`, totes es mapejen a `InvalidInput`.
