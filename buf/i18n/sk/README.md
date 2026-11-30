[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Základná vrstva bufrov v runtime hio, poskytujúca zarovnané úložisko, kompaktné pohľady, neatomárny lokálny vlastník, stránkovú zarovnanú pool stránkového bloku a kombajn čítania a zapisovania bez boxovania.

Pri dokončení čítacích a zapisovacích volaní, zatiaľ čo jadro drží buffer, užívateľský režim nesmie nechať exkluzívny ukazovateľ; po návrate sa buffer vracia v nezmenenom stave. `hio_buf` tieto obmedzenia zakotví v typoch: adresa zostáva stabilná počas celej životnosti, vlastníctvo sa prepisuje v celku a potom sa konštruuje znova, pri zlyhaní aj zrušení nedochádza k úniku alokácie.

## Hlavné vlastnosti

- Prepis bez aliasov: token drží celé vlastníctvo bloku, počas použitia jadrom neexistujú visuté referencie.
- Stabilné adresy: vložené záťaže sa pred odovzdaním jadru presunú do zdieľaného bloku, odobratie tokenu ukazovateľ neplatí.
- Kompaktné pohľady: offsety sa ukladajú v `u32`, opakované krátenie nealokuje.
- Neatomárne počítanie: na jednom jadre sa počet vlastníkov udržiava bežnými celými číslami, šetria sa atomárne inštrukcie.
- Poolovanie bez kopírovania: zamrznutie len prenesie vlastníctvo, blok sa vráti po uvoľnení posledného pohľadu.
- Uvoľňovanie voľných: podľa aktívnej vysokovej hladiny sa rozhodne, či sa odmapuje alebo sa rezidentné stránky zahodia na mieste.
- Zlyhanie nestráca buffer: kombajn vracia chybu spolu s bufferom.
- Voliteľné `bytes`: poskytuje obaly pre `Bytes` aj `BytesMut`.

## Ukladanie súborov

- `src/lib.rs`: export modulov, všetky verejné typy sa importujú z koreňa crate.
- `src/error.rs`: `BufError` a konverzia na `io::Error`.
- `src/sys.rs`: súkromné systémové volania, nápoveď veľkých stránok, mapovanie a uvoľňovanie stránkového bloku, zahodenie rezidentných stránok.
- `src/raw.rs`: `IoPair` a, pri voliteľnej závislosti `bytes`, `ByteBuf` a `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` a `AlignedBuf`.
- `src/slice.rs`: `Slice` a rozšírené črty krátenia pre obe strany čítania a zapisovania `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` a tokeny `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` a `CLASS_CNT`.
- `src/comb.rs`: štyri kombajn črty, ako aj `copy_managed` a `copy_managed_pooled`.
- `examples/buf_basic.rs`: kompletná spustiteľná ukážka.

## Použitie a rozhranie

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

Kompletnú spustiteľnú ukážku nájdete v [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Rozhranie

### Zarovnané úložisko

Počiatočná adresa `AlignedBuf` je zarovnaná podľa `ALIGN_4K` (4096 bajtov), štruktúra zaberá 24 bajtov a slúži na priame čítanie a zapisovanie; exkluzívne vlastní celú alokáciu, dá sa presúvať medzi vláknami, ale nezdieľa zapisovateľné bajty.

- `try_with_cap` / `with_cap`: alokujú `cap` bajtov, viditeľná dĺžka je nulová; ak sa rozloženie nedá reprezentovať, prvý vráti `BufError::CapOverflow`, druhý okamžite spadne.
- `with_zeroed`: alokuje `cap` bajtov a inicializuje nulou, viditeľná dĺžka sa rovná kapacite.
- `from_slice`: alokuje a skopíruje `src`, viditeľná dĺžka sa rovná dĺžke rezu.
- `cap` / `len` / `is_empty`: kapacita, viditeľná dĺžka a test prázdnosti.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adresa prvého bajtu a viditeľná predpona.
- `clear` / `truncate` / `set_len`: skrytie všetkých bajtov, orezanie, úprava viditeľnej dĺžky; `set_len` je `unsafe`, pri prekročení kapacity oreže na kapacitu.
- `hint_hugepage`: žiada jadro o podporu tejto alokácie veľkými stránkami; `false` znamená, že nie je podporovaná, bola odmietnutá alebo nie sú žiadne bajty na nápoveď.

Prázdna hodnota používa visujúci ukazovateľ s adresou `ALIGN_4K`, rez nulovej dĺžky zostáva platný; `Deref`, `AsRef` aj `AsMut` ukazujú na viditeľnú predponu. Token `IoBuf` je adresa, kapacita a dĺžka, `IoBufMut` navyše odovzdá celú kapacitu jadru.

### Kompaktné pohľady

`Slice<B>` ukladá nad podkladovým bufferom rozsah `start..end`, dva offsety sa stlačia do `u32`, `Slice<Vec<u8>>` má presne 32 bajtov, ďalšie krátenie nealokuje.

- `Slice::new` / `new_mut`: kontrolujú rozsah podľa inicializovanej predpony resp. zapisovateľnej kapacity; prekroenie hraníc vráti `BufError::SliceOutOfBound`, ak koncový offset nezmestí do `u32`, vráti `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: vrátia alebo požičajú vlastníka, posledné dva opustia pohľad.
- `start` / `end` / `range`: absolútne offsety pohľadu v podkladovom bufere.
- `sub_slice` / `sub_slice_mut` / `flatten`: pokračujú v krátení, alebo zlúčia dva vrstvy pohľadov do jednej.
- `IoBufExt::try_slice` / `slice`: vytvoria pohľad pre každý len-na-čítanie buffer, `slice` pri prekročení hraníc spadne.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: vytvoria zapisovateľný pohľad pre každý zapisovateľný buffer.

`Slice` implementuje `IoBuf`, `IoBufMut` a `SetLen`: pri rozklade sa podkladová adresa posunie na viditeľný začiatok, token drží celú alokáciu, pri obnovení sa podľa tokenu prestreduje ten istý pohľad.

### Dvojsegmentový vektor

`IoPair<A, B>` je dvojica dvoch bufferov, polia sú verejné, jedným volaním sa odovzdajú obe segmenty.

- `new` / `into_inner`: zabalenie a vrátenie dvoch vlastníkov.
- `IoVecBuf`: `vec_len` je vždy 2, `total_len` je súčet dvoch inicializovaných dĺžok, `into_raw_vec` zapíše najviac dva položky.
- `IoVecBufMut`: `total_cap` je súčet dvoch kapacít, `into_raw_mut_vec` zapíše najviac dva zapisovateľné položky, `set_vec_len` najprv zaplní prvý segment a potom priradí druhý.

Po rozklade prvého bufferu najprv strážca drží token; ak druhý rozklad spadne, strážca obnoví prvý – nijaký únik ani dvojité uvoľnenie.

### Lokálny vlastník

`LocalBuf` aj `LocalBufMut` patria len na jedno jadro, referenčné počítanie je v `Cell<u32>`, typy nesplňajú ani `Send` ani `Sync`.

`LocalBuf` má tri spôsoby úložíska: záťaže nepresahujúce 23 bajtov (`INLINE_CAP`) sa uložia do hodnoty; statické záťaže požičajú `&'static [u8]`; väčšie záťaže sa umiestnia do zdieľaného bloku. Zdieľaný blok má dva typy hláv: bežný blok umiestni 16-bajtovú `RcShared` spolu so záťažou do toho istého alokovania, odpojená hlava `DetachedShared` sa alokuje samostatne a ukazuje na holý blok presnej veľkosti. Len `LocalBuf` implementuje `Clone`: inline záťaž sa kopíruje bajt po bajte, statická záťaž sa zdieľa, zdieľaný blok sa zvýši o 1.

- `new` / `from_static`: prázdna hodnota nealokuje, statická záťaž sa nekopíruje.
- `copy_from_slice`: skopíruje záťaž do inline hodnoty alebo do bežného zdieľaného bloku.
- `from_vec`: záťaže nepresahujúce `INLINE_CAP` sa kopírujú inline; väčšie záťaže priamo prevzímajú heapovú alokáciu `Vec` bez kopírovania ani realokácie; prázdny vektor sa spracuje ako bežná kópia a uvoľní sa sám.
- `len` / `is_empty` / `as_slice`: viditeľné bajty.
- `slice`: vložená záťaž sa skopíruje do novej vloženej hodnoty; statický aj zdieľaný blok sa zdieľa bez kopírovania, u zdieľaného bloku sa najprv zvýši počet a potom sa posunie ukazovateľ.
- `split_to` / `split_off`: na zadanej pozícii rozdelia viditeľné bajty na dve časti, zdieľaný blok len zvýši referenciu a posunie ukazovateľ, vložená záťaž sa kopíruje na mieste.
- `try_into_mut`: úspešné iba vtedy, ak je záťaž bežný zdieľaný blok alebo blok s odpojenou hlavou a `ref_cnt == 1`; inline, statické, stále s iným vlastníkom a poolované bloky sa vrátia bez zmeny. Blok s odpojenou hlavou sa zároveň odpojí od hlavy a obnoví sa na bezhlavý zápisný buffer s pôvodnou základnou adresou a kapacitou. Pri úspechu `len > 0` – všetko od `ptr` po koniec bloku je zápisné, `len == 0` – prefix sa okamžite uvoľní.

`IoBuf::into_raw` v `LocalBuf` najprv presunie nenulovú vloženú záťaž do zdieľaného bloku, odobratie tokenu adresu odovzdávanú jadru neplatí; prázdna vložená vráti visujúcu adresu s nulovou dĺžkou. Token `LocalRaw` celkom drží pôvodnú hodnotu, `from_raw` ju priamo vráti.

`LocalBufMut` nemá inline cestu a neimplementuje `Clone`: `with_cap` pri `cap > 0` priamo alokuje presne `cap`-bajtový bezhlavý holý blok bez akejkoľvek hlavy, takže požiadavka 4 KiB presne zasiahne 4 KiB veľkostnú triedu alokátora; `cap == 0` sa spracuje rovnako ako `new` – nealokuje sa. Exkluzívny deštruktory priamo uvoľní holý blok.

- `len` / `cap` / `is_empty` / `remaining_mut`: viditeľná dĺžka, kapacita, test prázdnosti a zostávajúci zapisovateľný priestor.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: čítanie a zapisovanie viditeľných bajtov a úprava dĺžky, `set_len` je `unsafe`.
- `clear`: skryje všetky bajty a ak je jediný vlastník, vráti voľný prefix na začiatku bloku do kapacity; blok s odpojenou hlavou sa zároveň odpojí od hlavy a obnoví sa do bezhlavého stavu.
- `reserve`: ak zvyšná kapacita stačí, nealokuje sa; ak je jediný vlastník a celý blok postačí, presunie prefix späť na začiatok bloku a uvoľní ho; inak alokuje nový holý blok s kapacitou ako maximum z `len + additional`, `GROW_MIN` (64) a dvojnásobku starej kapacity a skopíruje prefix.
- `put_slice` / `put_u8`: najprv zabezpečia priestor a potom doplnia.
- `split_to_frozen` / `freeze`: zamrazí prvých `at` bajtov alebo celý úsek do read-only `LocalBuf`, zdieľa ten istý blok s mutabilnou hodnotou a rozsahy sa neprekrývajú; bezhlavý blok pri prvom zdieľaní doplní odpojenú hlavu, `freeze` pre záťaže nepresahujúce `INLINE_CAP` prejde na inline kópiu a uvoľní holý blok.

`LocalMutRaw` je token odovzdávaný jadru; `into_raw` v `LocalBufMut` odovzdá jeho viditeľnú predponu, `into_raw_mut` odovzdá celú kapacitu.

### Pool stránkového bloku

`SizeClass` je päť tried veľkosti bloku, `CLASS_CNT` je 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` je 1, 2, 4, 16 a 64 KB.
- `block_per_arena`: prvé tri triedy majú 64 blokov na stránkovú oblasť, `K16` má 32 blokov, `K64` má 16 blokov.
- `arena_byte_len`: veľkosť bloku krát počet blokov, vždy celočíselný násobok 4 KB.
- `for_size`: najmenšia trieda, ktorá danú veľkosť pojme; nula alebo viac ako 64 KB vráti `None`.

`PoolCfg` opisuje stratégiu uvoľňovania, `new` predvolene neponecháva stránkovú oblasť, uvoľnenie nastane až po dvoch po sebe idúcich voľných tepoch.

- `with_min_keep_arena` / `min_keep_arena`: minimálny počet stránkových oblastí ponechaných pri voľnosti každej triedy.
- `with_idle_tick_min` / `idle_tick_min`: po koľkých po sebe idúcich voľných tepoch je uvoľnenie povolené.

`BufPool` v jednojadri drží päť stránkových blokových zón, každá zóna je mapovaná priamo z jadra, stav blokov je stlačený do `u64` bitmapy: dostupné bity prvých 64 stránkových zón sú inline v kôšiku, ďalšie sa dajú do doplňujúcej bitmapy. Alokácia a vrátenie sú inline horúce cesty; pri vrátení sa dostupný bit napíše len ak stránková zóna prejde z plne obsadeného na má voľné bloky, v ostatných prípadoch sa bitmapa nedotkne. Stav kôšika je v `UnsafeCell`, každá operácia berí exkluzívnu požičávku len raz v tom istom volaní a okamžite ju ukončí – nespôsobí konflikt požičania ani neplatí za runtime kontrolu `RefCell`; `handle_cnt` je v prvom poli štruktúry, zdieľa prvú cache líniu s `Rc` počítadlom a horúcim poľom prvého kôšika, cesta vrátenia najprv prečíta a potom rozhodne, či sa má dotknúť voľného stavu.

- `new` / `with_cfg` / `cfg`: vytvorenie poolu a čítanie alebo nastavenie stratégie.
- `alloc` / `alloc_for`: požičanie bloku zadanej triedy resp. najmenšej triedy, ktorá danú veľkosť pojme; druhé pre nulu a prevelkú veľkosť vráti `None`.
- `trim_idle_rss`: prijíma monotónne nanosekundové čítanie, podľa celočíselného exponenciálne váženého posuvného priemeru odhaduje vysokú hladinu, odmapuje voľné stránkové oblasti alebo na mieste zahodí rezidentné stránky, vráti počet uvoľnených.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: aktívne bloky, mapované stránkové oblasti a počet mapovaných bajtov.
- Klonovanie len zvýši počet úchytiek; keď sa uvoľní posledná úchytky, úplne voľné stránkové oblasti sa okamžite odmapujú, zaneprázdnené stránkové oblasti sa uvoľnia, keď sa vráti posledný blok.
- Implementuje `ReclaimHook`, `on_reclaim` prepíše do `trim_idle_rss`.

`PooledBuf` je požičaný zapisovateľný blok, deštrukcia, zamrznutie alebo uvoľnenie tokenu vrátia blok do stránkovej oblasti.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: viditeľná dĺžka, veľkosť bloku, trieda a úprava dĺžky.
- `as_slice` / `as_mut_slice` / `set_len`: viditeľné bajty a `unsafe` úprava dĺžky.
- `freeze`: zamrznú viditeľné bajty do `LocalBuf`, hlavička sa nahradí hlavičkou bloku s vlastnou spätnou väzbou uvoľnenia; aj keď sa uvoľnia všetky úchytky poolu, deštrukcia posledného pohľadu vráti blok do správnej stránkovej oblasti, prázdna hodnota sa odovzdá priamo.
- Implementuje `IoBuf`, `IoBufMut` a `SetLen`; token `PooledRaw` drží celý blok.

### Kombajn

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` aj `WriteAtRentExt` sa automaticky implementujú pre všetky príslušné prúdy, vráťajú natívne `impl Future` bez boxovania.

- `read_exact`: naplní `0..buf_cap()`; prvá prechodka odovzdá buffer prúdu priamo bez obalu v `Slice`, naplnený sa vráti, len pri čiastočnom čítaní alebo `Interrupted` sa prejdí do obnovkového slučky; kapacita nula sa vráti ako úspech, presahovanie `u32::MAX` sa odmietne pred odovzdaním; skoré ukončenie zdroja hlási `UnexpectedEof`, ak prúd zmenší buffer, hlási `InvalidData`.
- `write_all`: napíše celý inicializovaný prefix; prvá prechodka tiež priamo odovzdá buffer, ak sa napíše naraz, vráti sa; ak príjemca neprijme ani jeden bajt, hlási `WriteZero`.
- `write_vec_all`: napíše celý vektor podľa `total_len`, čiastočné zapísanie sa skryje prijaté bajty vnútorným kurzorom, ďalší koliesko pokračuje zo správnej pozície.
- `read_exact_at`: s `&self` vykonáva postupné umiestnené čítanie od `off`, offset sa s postupom posúva; sčítanie offsetov prekročiace `u64` hlási `BufError::OffsetOverflow`.
- `write_all_at`: s `&mut self` vykonáva exkluzívne umiestnené písanie, zabraňuje prekrývaniu zápisov na rovnakej úchytke.

Pri chybe ktoréhokoľvek metódy sa buffer vráti spolu s chybou.

### Spravované kopírovanie

`copy_managed` a `copy_managed_pooled` napíšu okno požičané spravovaným čítačom do zapisovacieho konca; okno sa najprv skopíruje do dočasného priestoru, potom sa `consume` vyradi, až potom sa odovzdá na zápis, takže zapisovanie nepožičiava cirkulárny buffer čítača.

- `copy_managed`: prvé kolo alokuje fixný 64 KB bezhlavý `LocalBufMut` ako dočasný buffer, potom každé ďalšie kolo po `clear` volá `put_slice`.
- `copy_managed_pooled`: prvý koliesko z poolu vezme najmenší blok, ktorý okno pojme, pri zväčšovaní okna maximálne do `K64`, presahovanie všetkých tried hlási `InvalidInput`; dočasný blok pochádza z poolu, pri zlyhaní alebo zrušení sa odovzdá priamo.
- Obe vráťajú celkový počet bajtov prijatých zapisovacím koncom, prekročenie počítania `u64` hlási `InvalidData`.

Rozdiel je len v zdroji dočasného priestoru: prvý si vytvára vlastný kóskový blok, druhý opätovne používa pool block.

### Voliteľný bytový úchytka

Po povolení voliteľnej závislosti `bytes` obalí `ByteBuf` nemenné `Bytes`, `ByteBufMut` obalí `BytesMut`, obe sú `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner` a obojsmerná konverzia s `Bytes`; implementuje `IoBuf`, token je `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; implementuje `IoBuf`, `IoBufMut` a `SetLen`, zapisovateľná adresa pokrýva celú kapacitu.

### Chyby

`BufError` má tri varianty `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` a `OffsetOverflow { off, delta }`, pri konverzii na `io::Error` sa jednotne mapuje na `InvalidInput`.
