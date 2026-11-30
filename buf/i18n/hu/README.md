[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

A hio futtató környezet puffer-alaprétege, amely az egyszálas eseményciklus számára biztosít rendezett tárhelyet, tömör nézeteket, nem atomi helyi tulajdonosokat, lap-rendezett lapblokk-pusztítót, valamint dobozolásmentes olvasó-író kombinatorokat.

Befejezett típusú olvasó-író hívások során, amíg a kernel a pufferrel rendelkezik, a felhasználói mód nem hagyhat kizárólagos mutatókat; a visszatérés után a puffer-t eredeti állapotában kell visszatérni. A `hio_buf` ezeket a korlátokat típusokba önti: a címek az élettartam során stabilak, a tulajdonjog egészben átkerül és újraépül, hiba vagy lefoglalás esetén sem szivárog elválasztás.

## Főbb jellemzők

- Az átadás nem hagy álelnevet: a token a teljes blokk tulajdonjogát tartja, a kernel használata során nincs lebegő hivatkozás.
- Stabil cím: a beágyazott terhelést mielőtt a kernelnek adnák, közös blokkba emelik, a token eltávolítása nem teszi érvénytelené a mutatót.
- Tömör nézet: az eltolásokat `u32`-ben tárolják, az ismételt felvágás nem új elválasztást igényel.
- Nem atomi számlálás: egyszálas környezetben szokásos egész számmal tartják nyilván a tulajdonosok számát, elkerülve az atomi utasításokat.
- Pusztító alapelkövetés nélküli másolás: a befagyasztás csak a tulajdonjogot adja át, a blokkot az utolsó nézet felszabadításakor térítik vissza.
- Üresállapotú visszaigénylés: az aktív magasvízszint alapján dönt, hogy feloldja-e a leképezést, vagy helyben eldobja az állandó lapokat.
- Hiba esetén nem vesszük el a puffer-t: a kombinator a hibát és a puffer-t együtt adja vissza.
- Opcionális `bytes`: `Bytes` és `BytesMut` burkolókat biztosít.

## Fájl-elrendezés

- `src/lib.rs`: modulok exportálása, minden nyilvános típust a crate gyökéréből importál.
- `src/error.rs`: `BufError` és a `io::Error`-be való konverzió.
- `src/sys.rs`: privát rendszerszolgáltatások, nagylap-hint, lapblokk-leképezés és felszabadítás, állandó lapok eldobása.
- `src/raw.rs`: `IoPair`, valamint opcionális `bytes` függés esetén a `ByteBuf` és `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` és `AlignedBuf`.
- `src/slice.rs`: `Slice`, valamint az olvasási és írásoldali felvágási bővítő jegyek: `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` és a tokenek: `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` és `CLASS_CNT`.
- `src/comb.rs`: négy kombinator jegy, valamint a `copy_managed` és a `copy_managed_pooled`.
- `examples/buf_basic.rs`: teljes futtatható demonstráció.

## Használat és interfész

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

A teljes futtatható demonstráció [examples/buf_basic.rs](../../examples/buf_basic.rs) linken érhető el.

## Interfész

### Rendezett tárhely

Az `AlignedBuf` kezdőcíme `ALIGN_4K` (4096 bájt) szerint rendezett, a szerkezet 24 bájtot foglal el, közvetlen olvasásra-írásra alkalmas; kizárólagosan birtokolja a teljes elválasztást, szálak között mozog, de nem osztja meg az írható bájtokat.

- `try_with_cap` / `with_cap`: `cap` bájtot válik le, a látható hossz nulla; ha a elrendezés nem fejezhető ki, az előbbi `BufError::CapOverflow`-t ad vissza, az utóbbi pedig panikol.
- `with_zeroed`: `cap` bájtot válik le és nullázva inicializál, a látható hossz a kapacitásnak felel meg.
- `from_slice`: elválaszt és lemásolja az `src`-t, a látható hossz a vágat hosszának felel meg.
- `cap` / `len` / `is_empty`: kapacitás, látható hossz és ürességellenőrzés.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: első bájtcím és látható prefixus.
- `clear` / `truncate` / `set_len`: minden bájt elrejtése, levágása, a látható hossz beállítása; a `set_len` `unsafe`, ha a kapacitást meghaladja, akkor a kapacitásig vág.
- `hint_hugepage`: kérés a kerneltől, hogy a elválasztást nagy lapokkal támogassa; `false` azt jelzi, hogy nem támogatott, elutasított, vagy nincs bájt, amelyre utalni lehetne.

Az ürtérték egy `ALIGN_4K` címmel rendelkező lebegő mutató, a null hosszú vágat érvényes marad; a `Deref`, `AsRef` és `AsMut` mind a látható prefixusra mutat. Az `IoBuf` token cím, kapacitás és hossz; az `IoBufMut` emellett a teljes kapacitást is a kernelnek adja.

### Tömör nézet

A `Slice<B>` az alapbuffer fölött `start..end`-et tárol, a két eltolás `u32`-be préselődik, a `Slice<Vec<u8>>` pontosan 32 bájt, az ismételt felvágás nem válik le.

- `Slice::new` / `new_mut`: az inicializált prefixus illetve az írható kapacitás szerint ellenőrzi a tartományt; határ túllépésnél `BufError::SliceOutOfBound`-t ad vissza, ha a vég-eltolás nem fér bele `u32`-be, akkor `CapOverflow`-t.
- `into_inner` / `as_inner` / `as_inner_mut`: a tulajdonos visszaszerzése vagy kölcsönzése; az utolsó kettő kilép a nézetből.
- `start` / `end` / `range`: a nézet abszolút eltolásai az alapbufferen belül.
- `sub_slice` / `sub_slice_mut` / `flatten`: további felvágás, vagy két szintű nézet egyetlen szintre összefűzése.
- `IoBufExt::try_slice` / `slice`: minden csak-olvasás pufferből nézetet vág, a `slice` határ túllépésnél panikol.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: minden írható pufferből írható nézetet vág.

A `Slice` implementálja az `IoBuf`, `IoBufMut` és `SetLen` jegyet: szétbontáskor az alapszintű címet a látható kezdőpontra tolja, a token a teljes elválasztást tartja, helyreállításkor a token alapján ugyanazt a nézetet építi újra.

### Két szakaszú vektor

Az `IoPair<A, B>` két puffer párosa, a mezők nyilvánosak, egyetlen hívással mindkét szakasz benyújtható.

- `new` / `into_inner`: a két tulajdonos becsomagolása és visszaszerzése.
- `IoVecBuf`: a `vec_len` mindig 2, a `total_len` a két inicializált hossz összege, az `into_raw_vec` legfeljebb két táblázati bejegyzést ír.
- `IoVecBufMut`: a `total_cap` a két kapacitás összege, az `into_raw_mut_vec` legfeljebb két írható táblázati bejegyzést ír, a `set_vec_len` először az első szakaszt tölti meg, aztán a másodikat.

Az első puffer szétbontása után egy őrjárat tartja a tokent; ha a második szétbontás panikol, az őrjárat visszaállítja az elsőt, így sem szivárgás, sem kettős felszabadítás nem történik.

### Helyi tulajdonos

A `LocalBuf` és a `LocalBufMut` egyetlen maghoz tartozik, a referencia-számlálás `Cell<u32>`-ben van, a típus mind `Send`, mind `Sync` jegy nélkül rendelkezik.

A `LocalBuf` három tárolási módot használ: a 23 bájt (`INLINE_CAP`) alatt maradó payload a változóban beágyazva tárolódik; a statikus payload `&'static [u8]`-ből kerül; a nagyobb payload közös blokkba helyezkedik. A közös blokknak két típusú fejléce van: a rendes blokkban a 16 bájt `RcShared` és a payload ugyanabba a memóriafoglalásba kerül, a leválasztott fejléc (`DetachedShared`) pedig külön foglalásban él, és egy pontos méretű nyers blokkra mutat. Csak a `LocalBuf` implementálja a `Clone`-t: a beágyazott payload bájt-bájton másolódik, a statikus payload megoszlik, a közös blokknál a referencia-számláló nő.

- `new` / `from_static`: ürtérték esetén nincs elválasztás, statikus terhelés nem másolódik.
- `copy_from_slice`: a payload-ot beágyazott változóba vagy rendes közös blokkba másolja.
- `from_vec`: a `INLINE_CAP` alatt maradó payload beágyazva másolódik; a nagyobb payload közvetlenül átvesszi a `Vec` heap-foglalását, nem másol és nem foglal újra; az üres vektor rendes másolásként kezelődik és önállóan felszabadul.
- `len` / `is_empty` / `as_slice`: a látható bájtok.
- `slice`: beágyazott terhelés új beágyazott értékként másolódik; statikus és megosztott blokk nulla-másolású megosztás, a megosztott blokknál először a számláló nő egyel, aztán a mutató tolódik előre.
- `split_to` / `split_off`: a megadott pozíciónál a látható bájtok kettére bontása; a megosztott blokknál csak a referencia nő és a mutató mozog, a beágyazott terhelés helyben másolódik.
- `try_into_mut`: csak akkor sikerül, ha a payload rendes közös blokk vagy leválasztott fejléces blokk, és `ref_cnt == 1`; beágyazott, statikus, más tulajdonost is tartalmazó, valamint pool-ból származó blokkok változatlanul visszaadják. A leválasztott fejléces blokk egyben leválasztja a fejlécet, és az eredeti alapcím és kapacitás alapján visszaállítható a fejléctelen írható pufferré. Sikeres esetben `len > 0` esetén a `ptr`-tól a blokk végéig minden írható, `len == 0` esetén a prefixum közvetlenül visszatermelhető.

A `LocalBuf` `IoBuf::into_raw` metódusa a nem-üres beágyazott terhelést először megosztott blokkba emeli, a token eltávolítása nem teszi érvénytelené a kernelnek adott címet; üres beágyazott terhelés esetén nulla hosszú lebegő címet ad vissza. A `LocalRaw` token az eredeti értéket teljes egészében tartja, a `from_raw` közvetlenül visszaveszi.

A `LocalBufMut`-nak nincs beágyazott útja, és nem implementálja a `Clone`-t: a `with_cap` a `cap > 0` esetén közvetlenül pontosan `cap` bájt méretű, fejléctelen nyers blokkot foglal, nem ad hozzá fejlécet, így a 4 KiB kérés pontosan az allocator 4 KiB méretosztályába esik; `cap == 0` esetén a `new`-hez hasonlóan nem foglal. A kizárólagos destructor közvetlenül felszabadítja a nyers blokkot.

- `len` / `cap` / `is_empty` / `remaining_mut`: látható hossz, kapacitás, ürességellenőrzés és maradék írható.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: a látható bájtok olvasása-írása és hosszbeállítás, a `set_len` `unsafe`.
- `clear`: elrejti az összes bájtot, és ha egyedüli tulajdonos, a blokk elején felszabadult prefixumot visszatermeli a kapacitásba; a leválasztott fejléces blokk egyben leválasztja a fejlécet, visszaáll a fejléctelen állapotba.
- `reserve`: ha a megmaradt kapacitás elegendő, nem foglal; ha egyedüli tulajdonos és a teljes blokk elég, a prefixumot visszaköltözteti a blokk elejére és visszatermeli; egyébként új nyers blokkot foglal, a kapacitás a `len + additional`, a `GROW_MIN` (64) és a régi kapacitás kétszerese közül a legnagyobbik, majd másolja a prefixumot.
- `put_slice` / `put_u8`: először biztosítja a helyet, aztán hozzáfügg.
- `split_to_frozen` / `freeze`: az első `at` bájtot vagy a teljes szakaszt csak olvasható `LocalBuf`-fá fagyasztja, a módosítható értékkel közös blokkon, nem-átfedő tartományban; a fejléctelen blokk első megosztásakor leválasztott fejlécet kap, a `freeze` a `INLINE_CAP` alatti payload-ot beágyazott másolattá alakítja és felszabadítja a nyers blokkot.

A `LocalMutRaw` a kernelnek átadott token; a `LocalBufMut` `into_raw` a látható prefixust adja, az `into_raw_mut` pedig a teljes kapacitást.

### Lapblokk-pusztító

A `SizeClass` öt blokkméret-szintet jelent, `CLASS_CNT` értéke 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: a `block_size` értékei rendre 1, 2, 4, 16 és 64 KB.
- `block_per_arena`: az első három szinten lapblokk-területenként 64 blokk, `K16`-nál 32, `K64`-nél 16 blokk.
- `arena_byte_len`: a blokkméret szorozva a blokkok számával, mindig 4 KB egész többszöröse.
- `for_size`: a méret elhelyezésére alkalmas legalacsonyabb szint; nulla vagy 64 KB felett `None`-t ad vissza.

A `PoolCfg` a visszavétel stratégiáját írja le; a `new` alapértelmezetten nem tart meg lapblokk-területeket, csak két egymást követő üres ütem után szabadít fel.

- `with_min_keep_arena` / `min_keep_arena`: szintenként legalább ennyi lapblokk-terület marad üres állapotban is.
- `with_idle_tick_min` / `idle_tick_min`: hány egymást követő üres ütem után engedélyezett a visszavétel.

A `BufPool` magonként öt szintű lapblokk-területet kezel, minden lapblokk-terület közvetlenül a mag memóriájából leképezve; a blokk-állapotok `u64`-es bitkönyvbe tömörítve: az első 64 lapblokk-terület elérhető bitjei a vödörön belül beágyazottak, a továbbiak kiegészítő bitkönyvbe kerülnek. A foglalás és visszaadás beágyazott forróút; visszaadásnál csak akkor ír a bitkönyvbe, ha egy lapblokk-terület teltségről elérhető blokkos állapotba kerül, egyébként nem érinti. A vödör-állapot `UnsafeCell`-ben tárolódik, minden művelet ugyanazon hívás keretében egyetlen kizárólagos kölcsönzést vesz, azonnal befejezve, így nincs kölcsönzési ütközés, és `RefCell` futásidőbeli ellenőrzés sincs; a `handle_cnt` a szerkezet első mezője, az `Rc`-számlálóval és az első vödör forró mezőivel megosztja az első gyorsítótároló-sort, a visszaadási út előbb ezt olvassa, majd dönt el, hogy érinti-e a szabad állapotot.

- `new` / `with_cfg` / `cfg`: pusztító létrehozása, illetve a stratégia beolvasása vagy beállítása.
- `alloc` / `alloc_for`: meghatározott szintű vagy a mérethez minimálisan elegendő blokk kölcsönzése; az utóbbi nullára és túl nagy méretekre `None`-t ad vissza.
- `trim_idle_rss`: monoton nanoszekundumos értékeket fogad, egész számú exponenciális súlyozott mozgó átlaggal becsüli meg a magasvízszintet, feloldja a pihent lapblokk-területek leképezését vagy helyben eldobja az állandó lapokat, a visszatérített mennyiséget adja vissza.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: aktív blokkok, leképezett lapblokk-területek és leképezett bájtszám.
- A klónozás csak a fogantyú-számlálót növeli; az utolsó fogantyú felszabadításakor a teljesen üres lapblokk-területek azonnal leképezés-feloldást szenvednek, a foglaltak pedig az utolsó blokk visszatérítésekor szabadítják fel magukat.
- Implementálja a `ReclaimHook` jegyet, az `on_reclaim` a `trim_idle_rss`-re irányítja.

A `PooledBuf` egy kölcsönzött, írható blokk; a selejtezés, befagyasztás vagy a token felszabadítása mind visszatéríti a blokkot a lapblokk-területre.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: látható hossz, blokkméret, szint és hosszbeállítás.
- `as_slice` / `as_mut_slice` / `set_len`: látható bájtok és `unsafe` hosszbeállítás.
- `freeze`: a látható bájtokat `LocalBuf`-fá befagyasztja, a fejlécet egyedi felszabadítási visszahívású blokkfejléccre cseréli; még akkor is, ha minden pusztító-fogantyú felszabadul, az utolsó nézet selejtezésekor a blokkot a megfelelő lapblokk-területre teszi vissza, ürtérték esetén közvetlenül visszaadja.
- Implementálja az `IoBuf`, `IoBufMut` és `SetLen` jegyet; a `PooledRaw` token a teljes blokkot tartja.

### Kombinatorok

A `ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` és `WriteAtRentExt` minden megfelelő streamre automatikusan implementálva van, natív `impl Future`-t ad vissza, dobozolás nélkül.

- `read_exact`: a `0..buf_cap()` tartományt tölti meg; az első körben közvetlenül a puffert adja át a streamnek, `Slice`-burkolat nélkül, teljesítéskor azonnal visszatér, csak részleges olvasás vagy `Interrupted` esetén lép tovább a folytatási ciklusba; nulla kapacitás esetén közvetlenül siker, `u32::MAX` túllépés esetén az átadás előtt elutasítás; forrás korai befejezése esetén `UnexpectedEof`, ha a stream csökkent a puffert, `InvalidData`.
- `write_all`: a teljes inicializált prefixumot írja ki; az első körben szintén közvetlenül a puffer adása, egyszerben felírva visszatér; ha a fogadó egyetlen bájtot sem fogad el, `WriteZero`-t jelzi.
- `write_vec_all`: `total_len` szerint az egész vektor kiírása; részleges írás után a belső kurzor az elfogadott bájtokat elrejti, a következő kör a megfelelő pozíciónál folytatja.
- `read_exact_at`: `&self` alapján az `off`-tól kezdve folyamatos pozícionált olvasás, az eltolás haladással előre tolódik; ha az eltolások összege meghaladja a `u64`-et, `BufError::OffsetOverflow`-t jelenti.
- `write_all_at`: `&mut self` alapján kizárólagos pozícionált írás, elkerülve az azonos fogantyún belüli írás-átolvasásokat.

Minden metódus hiba esetén a pufferrel együtt adja vissza a hibát.

### Kezelés alá vett másolás

A `copy_managed` és a `copy_managed_pooled` a kezelt olvasó minden alkalommal kölcsönzött ablakát az író felé írja; az ablak először egy ideiglenes pufferbe másolódik, majd `consume`-mal nyugdíjazva, utána adódik át az írásnak, így az írás nem használja az olvasó gyűrűs pufferét.

- `copy_managed`: az első körben rögzített 64 KB-os, fejléctelen `LocalBufMut` puffert foglal, ezután minden körben `clear`-t követően `put_slice`-t hajt végre.
- `copy_managed_pooled`: az első körben az ablakméret szerint a pusztítóból a mérethez minimálisan elegendő blokk válik le, ha az ablak nő, legfeljebb `K64`-ig emelkedik, minden szint túllépésekor `InvalidInput`-ot ad; az ideiglenes blokk a pusztítóból származik, hiba vagy lefoglalás esetén közvetlenül visszaadja.
- Mindkettő az író által fogadott összes bájtszámot adja vissza; ha a számlálás meghaladja a `u64`-et, `InvalidData`-t jelenti.

A kettő közötti különbség csak az ideiglenes puffer forrásában: az előbbi saját heap-blokkot épít, az utóbbi pusztító-blokkot használ újra.

### Opcionális bájtfogantyú

Az opcionális `bytes` függés engedélyezésekor a `ByteBuf` immutable `Bytes`-et, a `ByteBufMut` pedig `BytesMut`-ot csomagol, mindkettő `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, valamint `Bytes`-tel való kölcsönös konverzió; implementálja az `IoBuf`-t, a token maga a `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; implementálja az `IoBuf`, `IoBufMut` és `SetLen` jegyet, az írható cím a teljes kapacitást lefedi.

### Hibák

A `BufError` három változata van: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` és `OffsetOverflow { off, delta }`; `io::Error`-ba konvertáláskor mind az `InvalidInput`-ra képeződik.
