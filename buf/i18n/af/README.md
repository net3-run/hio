[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Die buffer-basislaag van hio se runtime, wat aan 'n enkelkern-gebeurtenissloop gealigneerde stoor, kompakte aansigte, nie-atoomplaaslike eienaars, blaaiegealigneerde blokpoele en verpakkingsvrye lees/skryf-komponerings voorsien.

Voltooiingstipe lees/skryf-aanroepe vereis dat terwyl die kern die buffer hou, die gebruikersmodus geen eksklusiewe wysers mag laat bly nie, en na terugkeer moet die buffer ongewysig teruggegee word. `hio_buf` maak hierdie beperkings in tipes vas: adresse bly oor die lewensduur stabiel, eienaarskap word as geheel oorgegee en heropgebou, en nog 'n toewysing word nie by mislukking of kansellasie gelek nie.

## Kernkenmerke

- Oorgawes laat geen aliase nie: die teken hou die volledige blokeienaarskap, en daar is geen sweefverwysings nie terwyl die kern dit gebruik.
- Adresstabiliteit: inlyn-laades word voor oorgawe aan die kern opgewaart na 'n gedeelde blok, en die verwydering van die teken laat die wysers nie ongeldig word nie.
- Kompakte aansigte: afstande word in `u32` gestoor, herhaaldelike snye allokeer nie meer nie.
- Nie-atoomrekeninge: 'n enkele kern gebruik gewone heelgetalle om die eienaarsaantal te onderhou, en bespaar so atomêre instruksies.
- Gekoeloplose nulle-kopie: bevriesing oordra slegs eienaarskap, blokke word teruggewe wanneer die laaste aansig vrygestel word.
- Vrye herwinning: beslis op grond van die aktiewe hoogwatermerk of onkoppeling of op-plek verworping van permanente blaaie.
- Mislukking verloor nie buffers nie: die komponer gee die fout saam met die buffer terug.
- Opsionele `bytes`: bied verpakkinge van `Bytes` en `BytesMut`.

## Lêeindeling

- `src/lib.rs`: module-eksport, alle openbare tipes word van die crate-wortel geïmporteer.
- `src/error.rs`: `BufError` en die omskakeling na `io::Error`.
- `src/sys.rs`: private stelselaanrope, grootblaaie-aanbevelings, blaaiblok-koppeling en vrygawe, permanente blaaie-verworpde.
- `src/raw.rs`: `IoPair`, asook `ByteBuf` en `ByteBufMut` onder die opsionele `bytes`-afhanklikheid.
- `src/aligned.rs`: `ALIGN_4K` en `AlignedBuf`.
- `src/slice.rs`: `Slice` en die sny-uitbreidingskenmerke vir lees- en skryfkant `IoBufExt` en `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` en die tekens `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` en `CLASS_CNT`.
- `src/comb.rs`: vier komponeringskenmerke, asook `copy_managed` en `copy_managed_pooled`.
- `examples/buf_basic.rs`: volledige uitvoerbare voorbeeld.

## Gebruik en koppelvlak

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

Volledige uitvoerbare voorbeeld, sien [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Koppelvlak

### Gealigneerde stoor

Die beginadres van `AlignedBuf` is gealigneer volgens `ALIGN_4K` (4096 byte), die struktuur beslaan 24 byte, vir direkte lees/skryf; dit het eksklusiewe eienaarskap oor die volledige toewysing, kan oor draadjes beweeg word, maar deel nie skryfbare byte nie.

- `try_with_cap` / `with_cap`: wys `cap` byte toe, sigbare lengte is nul; as die uitleg nie verteenwoordig kan word nie, gee die eerste een `BufError::CapOverflow` terug, die tweede panikeer direk.
- `with_zeroed`: wys `cap` byte toe en nul-initialiseer hulle, sigbare lengte gelyk aan kapasiteit.
- `from_slice`: wys toe en kopieer `src`, sigbare lengte gelyk aan snylengte.
- `cap` / `len` / `is_empty`: kapasiteit, sigbare lengte en leegheidstoets.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adres van die eerste byte en sigbare voorvoeësel.
- `clear` / `truncate` / `set_len`: verberg alle byte, afkap, pas sigbare lengte aan; `set_len` is `unsafe`, oor kapasiteit word tot kapasiteit afgeknipt.
- `hint_hugepage`: versoek die kern om hierdie toewysing met grootblaaie te ondersteun, `false` beteken nie-ondersteun, geweier of geen byte om aan te bevel nie.

Leë waardes gebruik 'n sweefwyser met adres `ALIGN_4K`, nul-lengte snye is steeds geldig; `Deref`, `AsRef` en `AsMut` wys almal na die sigbare voorvoeësel. `IoBuf` se teken is adres, kapasiteit en lengte, `IoBufMut` gee ook die volledige kapasiteit aan die kern oor.

### Kompakte aansigte

`Slice<B>` stoor `start..end` oor die onderliggende buffer, twee afstande word in `u32` saamgepers, `Slice<Vec<u8>>` is presies 32 byte, weer-snye allokeer nie nie.

- `Slice::new` / `new_mut`: toets bereik teenoor gepaste voorvoeësel skryfbare kapasiteit; buite bereik gee `BufError::SliceOutOfBound` terug, as die einde-afstand in `u32` nie inpas nie, gee `CapOverflow` terug.
- `into_inner` / `as_inner` / `as_inner_mut`: haal of leen die eienaar, die laaste twee stap uit die aansig.
- `start` / `end` / `range`: absolute afstande in die onderliggende buffer.
- `sub_slice` / `sub_slice_mut` / `flatten`: verder sny, of twee aansiglae in een saamsmelt.
- `IoBufExt::try_slice` / `slice`: sny 'n aansig vir elke slegs-lees buffer, `slice` panikeer by buite-bereik.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: sny 'n skryfbare aansig vir elke skryfbare buffer.

`Slice` implementeer `IoBuf`, `IoBufMut` en `SetLen`: by ontbinding word die onderliggende adres na die sigbare begin opgeskuif, die teken hou die volledige toewysing, en by herstel word dieselfde aansig volgens die teken heropgebou.

### Tweesegment-vektor

`IoPair<A, B>` is 'n paar van twee buffers, velders is openlik, en een aanroep dien beide segmente in.

- `new` / `into_inner`: verpak en haal die twee eienaars terug.
- `IoVecBuf`: `vec_len` is altyd 2, `total_len` is die som van die twee geïnisialiseerde lengtes, `into_raw_vec` skryf hoogstens twee items.
- `IoVecBufMut`: `total_cap` is die som van twee kapasiteite, `into_raw_mut_vec` skryf hoogstens twee skryfbare items, `set_vec_len` vul eers die eerste segment vol en skakel dan die tweede toe.

Na die eerste buffer se ontbinding hou die wagter eers die teken, as die tweede ontbinding panikeer, herstel die wagter die eerste een, nog geen lekkasie nie en nog geen dubbelvrystelling nie.

### Plaaslike eienaars

`LocalBuf` en `LocalBufMut` behoor slegs tot een kern, verwysingsrekening is in `Cell<u32>`, die tipe is as nog `Send` ook `Sync` gemerk.

`LocalBuf` het drie stoorwyses: payloads van nie meer as 23 byte (`INLINE_CAP`) word binne die waarde self geplaas; statiese payloads len `&'static [u8]`; groter payloads word in 'n gedeelde blok geplaas. Gedeelde blokke het twee koptepes: 'n gewone blok plaas 16 byte `RcShared` saam met die payload in dieselfde toewysing, terwyl 'n losgekop `DetachedShared` aparte toewysing het en na 'n bloot blok van presiese grootte wys. Slegs `LocalBuf` implementeer `Clone`: inline payloads word byt-vir-byt gekopieer, statiese payloads word gedeel, en gedeelde blokke se telling word met een verhoog.

- `new` / `from_static`: leë waardes allokeer nie, statiese laades word nie gekopieer nie.
- `copy_from_slice`: kopieer die payload na 'n inline waarde of 'n gewone gedeelde blok.
- `from_vec`: payloads van nie meer as `INLINE_CAP` word inline gekopieer; groter payloads neem direk die `Vec` se hoop-toewysing oor, sonder kopieer of hertoewysing; 'n leë vektor word as 'n gewone kopieer behandel en self vrygestel.
- `len` / `is_empty` / `as_slice`: sigbare byte.
- `slice`: inlyn-laades word na 'n nuwe inlyn-waarde gekopieer; statiese en gedeelde blokke word null-kopie gedeel, gedeelde blokke word eers met een verhoog voordat die wyser opgeskuif word.
- `split_to` / `split_off`: verdeel sigbare byte by die aangedui posisie in twee, gedeelde blokke voeg slegs verwysings by en skuif die wyser, inlyn-laades word op-plek gekopieer.
- `try_into_mut`: slaag slegs wanneer die payload 'n gewone gedeelde blok of 'n losgekop blok is en `ref_cnt == 1`; inline, staties, nog ander eienaars, en gepoold blokke word ongewysig teruggegee. 'n Losgekop blok los die kop gelyktydig en word volgens die oorspronklike basisadres en kapasiteit herstel na 'n koplose skryfbare buffer. Op sukses is `len > 0` van `ptr` tot die blok-einde skryfbaar, en `len == 0` herwin die voorstuk direk.

`LocalBuf` se `IoBuf::into_raw` skuif nie-leë inlyn-laades eers op na 'n gedeelde blok, die verwydering van die teken laat die aan die kern oorgegee adres nie ongeldig word nie; leë inlyn gee 'n nul-lengte sweefadres terug. Teiken `LocalRaw` hou die oorspronklike waarde volledig, `from_raw` haal dit direk terug.

`LocalBufMut` het geen inline pad nie en implementeer ook nie `Clone` nie: `with_cap` toewys direk presies `cap` byte van 'n koplose bloot blok wanneer `cap > 0`, sonder enige kop, sodat 'n 4 KiB-versoeek presies die toewisser se 4 KiB-grootteklas tref; `cap == 0` toewys nie, soos `new` nie. Uitsluitlike ontmanteling stel die bloot blok direk vry.

- `len` / `cap` / `is_empty` / `remaining_mut`: sigbare lengte, kapasiteit, leegheidstoets en oorblywende skryfbaarheid.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: lees/skryf van sigbare byte en lengte-aanpassing, `set_len` is `unsafe`.
- `clear`: verberg alle bytes en tel die voorstuk wat aan die blok se kop gevry is terug in die kapasiteit wanneer dit die enigste eienaar is; 'n losgekop blok los die kop gelyktydig en herstel na 'n koplose toestand.
- `reserve`: toewys nie wanneer oorblywende kapasiteit toereikend is nie; wanneer dit die enigste eienaar is en die hele blok toereikend is, word die voorstuk terug na die blok se kop geskuif en die voorstuk herwin; anders word 'n nuwe bloot blok toegewys met kapasiteit as die maksimum van `len + additional`, `GROW_MIN` (64) en twee keer die ou kapasiteit, en dan word die voorstuk gekopieer.
- `put_slice` / `put_u8`: verseker eers spasie voordat bygevoeg word.
- `split_to_frozen` / `freeze`: bevries die eerste `at` byte of die hele segment na 'n slegs-leesbare `LocalBuf`, wat dieselfde blok met die veranderbare waarde deel sonder oorvleueling; 'n koplose blok kry by die eerste gedeeld 'n losgekop, en `freeze` vir payloads van nie meer as `INLINE_CAP` skakel na 'n inline kopieer en stel die bloot blok vry.

`LocalMutRaw` is die teken wat aan die kern oorgegee word; `LocalBufMut` se `into_raw` gee die sigbare voorvoeësel oor, `into_raw_mut` gee die volledige kapasiteit oor.

### Bla-blokpoel

`SizeClass` is vyf blokgrootte-vlakke, `CLASS_CNT` is 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` is onderskeidelik 1, 2, 4, 16 en 64 KB.
- `block_per_arena`: die eerste drie vlakke het 64 blokke per blaaiblok-arena, `K16` het 32 blokke, `K64` het 16 blokke.
- `arena_byte_len`: blokgrootte vermenigvuldig blokgetal, altyd 'n heelgetalveelvoud van 4KB.
- `for_size`: die kleinste vlak wat die maat kan akkommodeer, nul of meer as 64 KB gee `None` terug.

`PoolCfg` beskryf die herwinningstrategie, `new` hou standaard geen blaaiblok-arena's nie, herwinnings slegs na twee opeenvolgende vrye tikke.

- `with_min_keep_arena` / `min_keep_arena`: die minimum aantal blaaiblok-arena's om per vlak te hou wanneer dit vry is.
- `with_idle_tick_min` / `idle_tick_min`: hoeveel opeenvolgende vrye tikke voordat herwinning toegelaat word.

`BufPool` hou binne 'n enkele kern vyf vlakke van bloukblokke; elke bloukblok word direk van die kern ingebêlt en blok-toestand word in 'n `u64`-bitkaart verdig: die beskikbare bits vir die eerste 64 bloukblokke is ingebou in die houer, terwyl meer in 'n aanvullende bitkaart geplaas word. Toewysing en terugkeer is ingeboude warm paaie; by terugkeer word beskikbare bits slegs geskryf wanneer 'n bloukblok van vol na beskikbaar verander, in ander gevalle word die bitkaart nie aangerak nie. Houer-toestand word in `UnsafeCell` gehou, en elke operasie neem slegs een eksklusiewe leening binne dieselfde aanroep en eindig dit dadelik, sodat geen leenkonflik ontstaan en geen `RefCell`-tydloop-toetse betaal word nie; `handle_cnt` staan as die struktuur se eerste veld en deel die eerste cache-lyntjie met die `Rc`-telling en die eerste houer se warm velde; die terugkeerpad lees dit eers en besluit dan of beskikbare toestand aangeraak word.

- `new` / `with_cfg` / `cfg`: skep die poel en lees of stel die strategie.
- `alloc` / `alloc_for`: leen 'n blok van 'n aangedui vlak of die kleinste akkommoderende maat, die laaste gee `None` vir nul en oormatige maten terug.
- `trim_idle_rss`: ontvang monotoen nanosekonde-leeswaardes, skat die hoogwatermerk met 'n heelgetal-eksponensiële geweegde bewegende gemiddeld, ontkoppel vrye blaaiblok-arena's of gooi permanente blaaie op-plek weg, gee die herwonne aantal terug.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: aktiewe blokke, gekoppelde blaaiblok-arena's en gekoppelde byte-aantal.
- Kloning verhoog slegs die handvatsel-telling; wanneer die laaste handvatsel vrygestel word, word volledig vrye blaaiblok-arena's onmiddellik ontkoppel, besige blaaiblok-arena's word vrygestel wanneer die laaste blok teruggee word.
- Implementeer `ReclaimHook`, `on_reclaim` stuur na `trim_idle_rss` aan.

`PooledBuf` is 'n geleende skryfbare blok, ontmanteling, bevriesing of teken-vrystelling gee die blok almal terug na die blaaiblok-arena.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: sigbare lengte, blokgrootte, vlak en lengte-aanpassing.
- `as_slice` / `as_mut_slice` / `set_len`: sigbare byte en `unsafe` lengte-aanpassing.
- `freeze`: bevries sigbare byte as `LocalBuf`, die kop word vervang met 'n blokkop met 'n aangepaste vrystellingskallaab; selfs al word alle poel-handvatsels vrygestel, word die blok by die laaste aansig se ontmanteling nog na die korrekte blaaiblok-arena teruggegee, leë waardes word direk teruggegee.
- Implementeer `IoBuf`, `IoBufMut` en `SetLen`; teiken `PooledRaw` hou die volledige blok.

### Komponer

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` en `WriteAtRentExt` word outomaties vir alle ooreenkomen strome geïmplementeer, gee inheemse `impl Future` terug, sonder verpaking.

- `read_exact`: vul `0..buf_cap()` op; die eerste paskie gee die buffer direk aan die stroom sonder 'n `Slice`-pakket, en terugkeer sodra dit vol is; slegs 'n gedeeltelike lees of `Interrupted` betree die hervattingslus; 'n nul-kapasiteit slaag direk, en meer as `u32::MAX` word voor indiening geweier; 'n bron wat vroeër eindig gee `UnexpectedEof`, en 'n stroom wat die buffer kleiner maak gee `InvalidData`.
- `write_all`: skryf die hele gearbeide voorstuk uit; die eerste paskie gee die buffer ook direk oor en terugkeer nadat dit in een keer geskryf is; as die ontvanger nie 'n enkele byte aanvaar nie, word `WriteZero` gerapporteer.
- `write_vec_all`: skryf die volledige vektor volgens `total_len`, na deelskrywing versteek 'n interne kurser die aanvaarde byte, die volgende siklus begin van die korrekte posisie.
- `read_exact_at`: lees aaneenlopende geposisioneerde lees vanaf `off` met `&self`, die afstand skuif saam met vordering; afstand-optelling wat oor `u64` skuif gee `BufError::OffsetOverflow`.
- `write_all_at`: eksklusiewe geposisioneerde skryf met `&mut self`, voorkom skryfverstrengeling op dieselfde handvatsel.

By fout in enige metode word die buffer saam met die fout teruggegee.

### Geraamde kopie

`copy_managed` en `copy_managed_pooled` skryf die geraamde leser se elke geleende venster na die skryfkant, die venster word eers na 'n buffer gekopieer, dan `consume` om dit af te skaf, en dan word dit na die skryfkant oorhandig, dus leen die skryfkant nie die leser se ringbuffer nie.

- `copy_managed`: die eerste ronde toewys 'n vaste 64 KB koplose `LocalBufMut` as tussenopsywing, en elke daaropvolgende ronde word `clear` gevolg deur `put_slice`.
- `copy_managed_pooled`: die eerste siklus neem die kleinste akkommoderende blok van die poel volgens venstermaat, vensters wat groter word styg tot by `K64`, oor alle vlakke gee `InvalidInput`; die bufferblok kom uit die poel, by mislukking of kansellasie word dit direk teruggegee.
- Beide gee die totale aantal byte wat deur die skryfkant aanvaar is terug, telling wat oor `u64` skuif gee `InvalidData`.

Die enigste verskil tussen die twee is die bufferbron: die eerste een skep eie hoopblokke, die tweede hergebruik poelblokke.

### Opsionele byte-handvatsels

Wanneer die opsionele `bytes`-afhanklikheid geaktiveer is, verpak `ByteBuf` onskadebare `Bytes`, `ByteBufMut` verpak `BytesMut`, beide is `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, en twee-rye-omskakeling met `Bytes`; implementeer `IoBuf`, die teken is `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; implementeer `IoBuf`, `IoBufMut` en `SetLen`, skryfbare adres dek die volledige kapasiteit.

### Foute

`BufError` het drie variante: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` en `OffsetOverflow { off, delta }`, omskakeling na `io::Error` kaarte almal na `InvalidInput`.
