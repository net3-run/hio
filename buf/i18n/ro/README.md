[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Stratul de bază pentru bufere al runtime-ului hio, care oferă unei bucle de evenimente unic-nucleu: stocare aliniată, vederi compacte, proprietate locală neatomică, o piscină de blocuri aliniate la pagină și combinatoare de citire/scriere fără învelire.

Apelurile de citire/scriere în stil complet nu permit, pe durata în care nucleul deține tamponul, rămânerea unui indicator exclusiv în spațiul de utilizator; la revenire, tamponul trebuie restituit exact cum a fost predat. `hio_buf` cristalizează aceste constrângeri în tipuri: adresa este stabilă pe toată durata ciclului de viață, proprietatea se predă integral și se reconstruiește, iar eșecul sau anularea nu produc scurgeri de alocare.

## Puncte cheie

- Predarea nu lasă alias-uri: jetonul deține proprietatea peste blocul integral, fără referințe dândalânde pe durata utilizării de către nucleu.
- Adrese stabile: sarcina inline este promovată într-un bloc partajat înainte de predarea către nucleu; mutarea jetonului nu invalidează indicatorii.
- Vederi compacte: deplasările sunt stocate ca `u32`; tăieturile repetate nu mai alocă.
- Numărare neatomică: într-un singur nucleu, numărul de proprietari este menținut cu întregi obișnuiți, eliminând instrucțiunile atomice.
- Zero-copy prin piscină: înghețarea transferă doar proprietatea; blocul este restituit când ultima vedere este eliberată.
- Recuperare a paginilor inacti: pe baza nivelului maxim de activitate, se decide între dezmapare sau abandonare pe loc a paginilor rezidente.
- Eșecul nu pierde tamponul: combinatoarele returnează eroarea împreună cu tamponul.
- Dependența opțională `bytes`: oferă ambalaje pentru `Bytes` și `BytesMut`.

## Structura fișierelor

- `src/lib.rs`: exportarea modulor; toate tipurile publice sunt importate din rădăcina crate-ului.
- `src/error.rs`: `BufError` și conversia spre `io::Error`.
- `src/sys.rs`: apeluri de sistem private, indicii de pagini mari, maparea și eliberarea blocurilor de pagini, abandonarea paginilor rezidente.
- `src/raw.rs`: `IoPair`, precum și `ByteBuf` și `ByteBufMut` sub dependența opțională `bytes`.
- `src/aligned.rs`: `ALIGN_4K` și `AlignedBuf`.
- `src/slice.rs`: `Slice` și trăsăturile de extensie pentru tăiere pe ambele laturi, de citire și scriere: `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` și jetonurile `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` și `CLASS_CNT`.
- `src/comb.rs`: cele patru trăsături de combinatoare, precum și `copy_managed` și `copy_managed_pooled`.
- `examples/buf_basic.rs`: demonstrativ complet, rulabil.

## Utilizare și interfață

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

Pentru un demonstrativ complet și rulabil, vezi [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Interfață

### Stocare aliniată

Adresa de început a `AlignedBuf` este aliniată la `ALIGN_4K` (4096 octeți); structura ocupă 24 de octeți și este destinată citirii/scrierii directe. Deține exclusiv întreaga alocare, poate fi mutată între fire, dar nu împarte octeți scriibili.

- `try_with_cap` / `with_cap`: alocă `cap` octeți, lungimea vizibilă este zero; când layout-ul nu poate fi reprezentat, prima returnează `BufError::CapOverflow`, a doua panichează.
- `with_zeroed`: alocă `cap` octeți și le inițializează cu zero; lungimea vizibilă este egală cu capacitatea.
- `from_slice`: alocă și copiază `src`; lungimea vizibilă este egală cu lungimea secvenței.
- `cap` / `len` / `is_empty`: capacitate, lungime vizibilă și testare de golire.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adresa primului octet și prefixul vizibil.
- `clear` / `truncate` / `set_len`: ascunde toți octeții, trunchiază, ajustează lungimea vizibilă; `set_len` este `unsafe`, iar când depășește capacitatea, trunchiază la capacitate.
- `hint_hugepage`: cere nucleului să suporte alocarea cu pagini mari; `false` indică nesuportare, respingere sau absența oricăror octeți de indicat.

Valoarea goală utilizează un indicator dândalânde la adresa `ALIGN_4K`; secvența de lungime zero rămâne legală. `Deref`, `AsRef` și `AsMut` indică toate spre prefixul vizibil. Jetonul `IoBuf` conține adresa, capacitatea și lungimea; `IoBufMut` predă în plus întreaga capacitate nucleului.

### Vederi compacte

`Slice<B>` păstrează pe tamponul de bază `start..end`; cele două deplasări sunt comprimate în `u32`, iar `Slice<Vec<u8>>` ocupă exact 32 de octeți; tăietura repetată nu alocă.

- `Slice::new` / `new_mut`: verifică intervalul pe prefixul inițializat, respectiv pe capacitatea scriibilă; depășirea graniței returnează `BufError::SliceOutOfBound`, iar când deplasarea finală nu încape în `u32`, returnează `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: recuperează sau împrumută proprietarul; ultimele două ies din vedere.
- `start` / `end` / `range`: deplasările absolute ale vederii în tamponul de bază.
- `sub_slice` / `sub_slice_mut` / `flatten`: continuă tăietura sau unește două niveluri de vederi într-un singur nivel.
- `IoBufExt::try_slice` / `slice`: taie o vedere pentru fiecare tampon doar-citire; `slice` panichează la depășirea graniței.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: taie o vedere scribilă pentru fiecare tampon scriibil.

`Slice` implementează `IoBuf`, `IoBufMut` și `SetLen`: la dezmembrare, adresa de bază este avansată la începutul vizibil; jetonul deține alocarea integrală, iar la reconstrucție aceeași vedere este recreată după jeton.

### Vector pe două segmente

`IoPair<A, B>` este o pereche de două tamponuri, cu câmpuri publice; un singur apel poate supune ambele segmente.

- `new` / `into_inner`: înmânează și recuperează cei doi proprietari.
- `IoVecBuf`: `vec_len` este constant 2, `total_len` este suma celor două lungimi inițializate, iar `into_raw_vec` scrie cel mult două intrări.
- `IoVecBufMut`: `total_cap` este suma celor două capacități, `into_raw_mut_vec` scrie cel mult două intrări scriibile, iar `set_vec_len` umple întâi primul segment, apoi alocă al doilea.

După dezmembrarea primului tampon, jetonul este ținut de un gardian; dacă dezmembrarea celui de-al doilea panichează, gardianul restaurează primul — fără scurgere și fără eliberare dublă.

### Proprietate locală

`LocalBuf` și `LocalBufMut` aparțin unui singur nucleu; numărul de referințe este stocat într-un `Cell<u32>`, iar tipurile sunt marcate ca nefiind nici `Send`, nici `Sync`.

`LocalBuf` are trei moduri de stocare: încărcătura de cel mult 23 de octeți（`INLINE_CAP`）este plasată în valoare; încărcătura statică împrumută `&'static [u8]`; încărcăturile mai mari sunt puse într-un bloc partajat. Blocurile partajate au două tipuri de antet: blocul normal pune cei 16 octeți `RcShared` împreună cu încărcătura în aceeași alocație, antetul detașat `DetachedShared` este alocat separat, indicând un bloc brut de mărime exactă. Numai `LocalBuf` implementează `Clone`: încărcătura inline este copiată octet cu octet, încărcătura statică este partajată, iar blocurile partajate incrementează contorul de referințe.

- `new` / `from_static`: valoarea goală nu alocă; sarcina statică nu este copiată.
- `copy_from_slice`: copiază încărcătura într-o valoare inline sau într-un bloc partajat normal.
- `from_vec`: încărcătura de cel mult `INLINE_CAP` este copiată inline; încărcătura mai mare preia direct alocația de heap a `Vec`-ului, fără copiere și fără realocare; vectorul gol este tratat ca o copiere normală și se eliberează singur.
- `len` / `is_empty` / `as_slice`: octeții vizibili.
- `slice`: sarcina inline este copiată într-o valoare inline nouă; sarcina statică și blocul partajat sunt partajate zero-copy, iar blocul partajat primește +1 înainte de mutarea indicatorului.
- `split_to` / `split_off`: divide octeții vizibili în două la poziția indicată; blocul partajat primește doar o referință suplimentară și mută indicatorul, iar sarcina inline este copiată pe loc.
- `try_into_mut`: reușește doar dacă încărcătura este un bloc partajat normal sau un bloc cu antet detașat și `ref_cnt == 1`; încărcăturile inline, statice, cele încă deținute de alți proprietari, precum și blocurile din pool sunt returnate nealterate. La blocurile cu antet detașat, antetul este detașat simultan, restaurând un buffer scriabil fără antet la adresa de bază și capacitatea originală. La reușită, pentru `len > 0`, toți octeții de la `ptr` până la capătul blocului sunt scriibili; pentru `len == 0`, prefixul este recuperat direct.

`IoBuf::into_raw` pentru `LocalBuf` promovează mai întâi sarcina inline nes goală într-un bloc partajat; mutarea jetonului nu invalidează adresa predată nucleului. Inline-ul gol returnează o adresă dândalânde de lungime zero. Jetonul `LocalRaw` deține integral valoarea originală; `from_raw` o recuperează direct.

`LocalBufMut` nu are cale inline și nu implementează `Clone`: `with_cap` alocă direct, când `cap > 0`, un bloc brut fără antet de exact `cap` octeți, fără niciun antet, astfel încât o cerere de 4 KiB atinge exact clasa de mărime de 4 KiB a alocatorului; `cap == 0` nu alocă, la fel ca `new`. Destructorul exclusiv eliberează direct blocul brut.

- `len` / `cap` / `is_empty` / `remaining_mut`: lungime vizibilă, capacitate, testare de golire și spațiu scriibil rămas.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: citire/scriere a octeților vizibili și ajustare a lungimii; `set_len` este `unsafe`.
- `clear`: ascunde toți octeții și, când este singurul proprietar, reia prefixul eliberat de la începutul blocului în capacitate; blocurile cu antet detașat deteriază simultan antetul, restaurând starea fără antet.
- `reserve`: nu alocă când capacitatea rămasă este suficientă; când este singurul proprietar și întregul bloc este suficient, mută prefixul la începutul blocului și îl recuperează; în caz contrar, alocă un bloc brut nou, cu capacitatea egală cu maximul dintre `len + additional`, `GROW_MIN` (64) și dublul capacității vechi, apoi copiază prefixul.
- `put_slice` / `put_u8`: asigură mai întâi spațiul, apoi adaugă.
- `split_to_frozen` / `freeze`: îngheață primii `at` octeți sau întreaga porțiune într-un `LocalBuf` în doar-citire, partajând același bloc cu valoarea mutabilă, cu intervale care nu se suprapun; blocurile fără antet primesc un antet detașat la prima partajare, iar `freeze` pentru încărcături de cel mult `INLINE_CAP` trece la copiere inline și eliberează blocul brut.

`LocalMutRaw` este jetonul predat nucleului; `into_raw` pentru `LocalBufMut` predă prefixul vizibil, iar `into_raw_mut` predă întreaga capacitate.

### Piscină de blocuri de pagini

`SizeClass` definește cinci clase de mărime a blocurilor; `CLASS_CNT` este 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` este respectiv 1, 2, 4, 16 și 64 KB.
- `block_per_arena`: primele trei clase au câte 64 de blocuri pe zonă, `K16` are 32, iar `K64` are 16.
- `arena_byte_len`: mărimea blocului înmulțită cu numărul de blocuri; întotdeauna multiplu întreg de 4 KB.
- `for_size`: clasa minimă care poate găzdui dimensiunea respectivă; zero sau peste 64 KB returnează `None`.

`PoolCfg` descrie strategia de recuperare; `new` implicit nu menține zone de pagini, iar recuperarea se face abia după două tick-uri consecutive inacti.

- `with_min_keep_arena` / `min_keep_arena`: numărul minim de zone de pagini menținute pentru fiecare clasă în stare inactivă.
- `with_idle_tick_min` / `idle_tick_min`: numărul de tick-uri consecutive inacti după care recuperarea este permisă.

`BufPool` deține, într-un singur nucleu, cinci niveluri de regiuni de pagini; fiecare regiune de pagini este mappată direct de la nucleu, starea blocurilor este împachetată într-o hartă de biți `u64`: biții disponibili ai primelor 64 de regiuni de pagini sunt inline pe coșuri, iar cei în plus sunt plasați într-o hartă de biți suplimentară. Alocarea și returnarea sunt căi calde inline; la returnare, biții disponibili sunt scriși doar când o regiune de pagini trece de la complet ocupată la având cel puțin un bloc liber, în celelalte cazuri harta de biți nu este atinsă. Starea coșurilor este plasată într-un `UnsafeCell`; fiecare operație ia un singur împrumut exclusiv în aceeași apelare și îl încheie imediat, astfel încât nu se generează conflicte de împrumut și nu se plătește costul verificărilor runtime ale `RefCell`; `handle_cnt` este plasat pe primul câmp al structurii, partajând prima linie de cache cu contorul `Rc` și câmpul cald al primului coș; calea de returnare îl citește mai întâi, apoi decide dacă atinge starea liberă.

- `new` / `with_cfg` / `cfg`: creează piscina și citește sau setează strategia.
- `alloc` / `alloc_for`: împrumută un bloc din clasa specificată, respectiv din clasa minimă care poate găzdui dimensiunea; al doilea returnează `None` pentru zero sau dimensiuni excesive.
- `trim_idle_rss`: primește o citire nanosecunde monotonă, estimează nivelul maxim printr-o medie mobilă ponderată exponențială cu valori întregi, dezmapă zonele de pagini inactivate sau abandonează pe loc paginile rezidente și returnează numărul de blocuri recuperate.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: blocuri active, zone de pagini mapate și octeți mapeți.
- Clonarea mărește doar numărul de handle-uri; când ultimul handle este eliberat, zonele de pagini complet inactivate sunt dezmapate imediat, iar cele ocupate se eliberează singure la restituirea ultimului bloc.
- Implementează `ReclaimHook`; `on_reclaim` este redirectionat spre `trim_idle_rss`.

`PooledBuf` este un bloc scriibil împrumutat; distrugerea, înghețarea sau eliberarea jetonului returnează blocul în zona de pagini.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: lungime vizibilă, mărimea blocului, clasa și ajustarea lungimii.
- `as_slice` / `as_mut_slice` / `set_len`: octeți vizibili și ajustare `unsafe` a lungimii.
- `freeze`: îngheață octeții vizibili într-un `LocalBuf`, înlocuind antetul cu un antet de bloc cu callback de eliberare personalizat; chiar și când toate handle-urile piscinei sunt eliberate, distrugerea ultimei vederi returnează blocul în zona de pagini corectă; valoarea goală este restituită direct.
- Implementează `IoBuf`, `IoBufMut` și `SetLen`; jetonul `PooledRaw` deține blocul integral.

### Combinatoare

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` și `WriteAtRentExt` sunt implementate automat pentru toate fluxurile corespunzătoare, returnează `impl Future` nativ, fără învelire.

- `read_exact`: umple `0..buf_cap()`; prima trecere dă direct bufferul curentului, fără învelitoare în `Slice`, returnând imediat la completare; doar citirea parțială sau `Interrupted` intră în bucla de continuare; capacitatea zero reușește direct, depășirea lui `u32::MAX` este respinsă înainte de predare; finalizarea prematură a sursei raportează `UnexpectedEof`, iar reducerea bufferului de către curent raportează `InvalidData`.
- `write_all`: scrie întregul prefix inițializat; prima trecere predă la fel direct bufferul, returnând la scrierea completă; primitorul care nu acceptă niciun octet raportează `WriteZero`.
- `write_vec_all`: scrie întregul vector până la `total_len`; după o scriere parțială, un cursor intern ascunde octeții acceptați, iar următorul ciclu continuă de la poziția corectă.
- `read_exact_at`: citește poziționat continuu de la `off` prin `&self`; deplasarea avansează odată cu progresul; adunarea deplasărilor care depășește `u64` raportează `BufError::OffsetOverflow`.
- `write_all_at`: scriere poziționată exclusiv prin `&mut self`, evitând intercalarea scrierilor pe același handle.

La eroare, fiecare metodă returnează tamponul împreună cu eroarea.

### Copiere gestionată

`copy_managed` și `copy_managed_pooled` scriu fereastra împrumutată de fiecare dată de cititorul gestionat în destinatarul de scriere: fereastra este mai întâi copiată într-un tampon intermediar, apoi `consume` o retrage, abia după aceea se transmite scrierea — astfel scrierea nu împrumută tamponul circular al cititorului.

- `copy_managed`: prima rundă alocă un `LocalBufMut` brut fără antet de 64 KB fixi pentru stocare intermediară, apoi fiecare rundă efectuează `clear` urmat de `put_slice`.
- `copy_managed_pooled`: primul ciclu ia din piscină cel mai mic bloc care poate găzdui dimensiunea ferestrei; când fereastra crește, se urcă maxim până la `K64`; depășirea tuturor claselor raportează `InvalidInput`; blocul intermediar provine din piscină și este restituit direct la eșec sau anulare.
- Ambele returnează numărul total de octeți acceptați de destinatar; depășirea contorului peste `u64` raportează `InvalidData`.

Singura diferență este sursa tamponului intermediar: prima construiește un bloc de stivă propriu, a doua reutilizează blocuri din piscină.

### Handle de octeți opțional

Cu dependența opțională `bytes` activată, `ByteBuf` ambalează `Bytes` imutabil, iar `ByteBufMut` ambalează `BytesMut`; ambele sunt `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, cu conversie bidirecțională cu `Bytes`; implementează `IoBuf`, jetonul fiind `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; implementează `IoBuf`, `IoBufMut` și `SetLen`, iar adresa scriibilă acoperă întreaga capacitate.

### Erori

`BufError` are trei variante: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` și `OffsetOverflow { off, delta }`; la conversia în `io::Error`, toate se mapează uniform la `InvalidInput`.
