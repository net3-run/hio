[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Tabaka ya msingi ya buffa katika runtime ya hio; inatoa kwa mzunguko wa matukio ya kiini kimoja: hifadhi iliyosawazishwa, maono mafupi, mwenyeji wa ndani usio-atomiki, kundi la mablock ya kurasa uliosawazishwa kwa ukurasa, na mchanganyiko wa kusoma na kuandika isio-boxed.

Viito vya kusoma na kuandika vya kukamilika: wakati kiume kinashikilia buffa, hali ya mtumiaji haiwezi kuacha kielelezi cha umiliki pekee; baada ya kurudi, buffa lazima ipelekwe tena kama ilivyo. `hio_buf` inajenga vikwazo hivi kama aya: anwani inabaki imara katika muda wa maisha wake, haki ya umiliki inapelekwa kikamilifu kisha kugeuzwa upya, na kushindwa au kufutisha hazitakati ajira.

## Sifa kuu

- Uhamisho haiachwi alias: token ina haki ya umiliki ya block nzima; wakati kiume kinatumia hakuna marejeleo yaliyokatika.
- Anwani imara: mzigo wa ndani unapandishwa block ya pamoja kabla ya kumpatia kiume; kuhamishwa token halifanyai kielelezi.
- Maono mafupi: offset inahifadhiwa kwa `u32`; kukata mara kwa mara haitajibu ajira tena.
- Hesabu isiyotumia atomiki: ndani ya kiini kimoja, idadi ya wenyeji inasimamiwa kwa nambari ya kawaida; inakataa amri za atomiki.
- Kundi bila kopii: kufumisha kinahamisha umiliki pekee; block inarudishwa wakati mwono wa mwisho unalazimishwa.
- Udhibiti wa upotevu: mazingira ya kazi ya kiwango cha juu yanatumika kutambua kufuta muungano au kuachana na kurasa yanayobaki mahali.
- Kushindwa haitakati buffa: mchanganyiko unarudisha kosa na buffa pamoja.
- `bytes` chaguo: inatoa taji la `Bytes` na `BytesMut`.

## Mpangilio wa faili

- `src/lib.rs`: usafirishaji wa moduli; aya zote zilizopo kutoka kizizi cha crate.
- `src/error.rs`: `BufError` na ubadilishaji hadi `io::Error`.
- `src/sys.rs`: viito vya mfumo vya siri; maoni ya kurasa kubwa, muungano na uwepo wa mablock ya kurasa, na kuoza kurasa yanayobaki.
- `src/raw.rs`: `IoPair`, pamoja na `ByteBuf` na `ByteBufMut` chini ya kichaguo cha `bytes`.
- `src/aligned.rs`: `ALIGN_4K` na `AlignedBuf`.
- `src/slice.rs`: `Slice` na sifa za upanuzi wa kukata kwa pande za kusoma na kuandika `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` na token `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` na `CLASS_CNT`.
- `src/comb.rs`: sifa nne za mchanganyiko, pamoja na `copy_managed` na `copy_managed_pooled`.
- `examples/buf_basic.rs`: onyesho kamili linalochanika.

## Matumizi na Mwingiliano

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

Onyesho kamili linalochanika chini [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Mwingiliano

### Hifadhi ya Usawa

Anwani ya mwanzo ya `AlignedBuf` inasawazishwa kwa `ALIGN_4K` (baiti 4096); muundo unatumia baiti 24, kwa ajili ya kusoma na kuandika moja kwa moja; inahudumia block nzima ya ajira inayoweza kuhamishwa kati ya thread, lakini hushiriki baiti zinazoandikika.

- `try_with_cap` / `with_cap`: inajiri `cap` baiti, urefu unaoonekana ni sifuri; ikiwa mpangilio hauwezi kufafanuliwa, ya kwanza inarudisha `BufError::CapOverflow`, ya pili inahuzunika.
- `with_zeroed`: inajiri `cap` baiti na kuzindua sifuri; urefu unaoonekana sawa na uwezo.
- `from_slice`: inajiri na kunukia `src`; urefu unaoonekana sawa na urefu wa kipande.
- `cap` / `len` / `is_empty`: uwezo, urefu unaoonekana na kuamini utupu.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: anwani ya kwanza-baiti na mbele unaoonekana.
- `clear` / `truncate` / `set_len`: kuficha baiti zote, kukata, kurekebisha urefu unaoonekana; `set_len` ni `unsafe`, inapozidi uwezo inakata hadi uwezo.
- `hint_hugepage`: inayomba kiume kutosha ajira hii kwa kurasa kubwa; `false` inamaanisha haitumiki, imengyekwa, au hakuna baiti zinazowezeka kuitaja.

Thamani tupu inatumia kielelezi lililoangamizwa lenye anwani ya `ALIGN_4K`; kipande kirefu bado ni sahihi; `Deref`, `AsRef` na `AsMut` zote zinashirikiana mbele unaoonekana. Token ya `IoBuf` ni anwani, uwezo na urefu; `IoBufMut` inapeleka uwezo mzima kwa kiume.

### Maono Mafupi

`Slice<B>` inahifadhi `start..end` juu ya buffa ya msingi; offset mbili zimepachika kwa `u32`; `Slice<Vec<u8>>` inajaa kwa baiti 32 haswa; kukata tena haitajibu ajira.

- `Slice::new` / `new_mut`: kinachokagua katika mbele iliyowekwa na uwezo wa kuandika; kupoteza mwanga inarudisha `BufError::SliceOutOfBound`, offset ya mwisho isiyowezeka kufika `u32` inarudisha `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: kunukuta au kumbuka mwenyeji; ya pili na ya tatu zinatoka mwono.
- `start` / `end` / `range`: offset za kimwili za mwono ndani ya buffa ya msingi.
- `sub_slice` / `sub_slice_mut` / `flatten`: kukata zaidi, au kuunganisha tabaka mbili za maono kwenye tabaka moja.
- `IoBufExt::try_slice` / `slice`: kutoa maono kwa kila buffa ya kusoma-pekee; `slice` inapozidi mwanga inahuzunika.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: kutoa maono ya kuandika kwa kila buffa ya kuandika.

`Slice` inatekeleza `IoBuf`, `IoBufMut` na `SetLen`: wakati wa kupanga, anwani ya chini hupandishwa hadi mwanzo unaoonekana; token inahudumia block nzima; wakati wa kurudi, mwono ule ule hufanywa upya kwa token.

### Vekta ya Sekta Mbili

`IoPair<A, B>` ni jozi ya buffa mbili; sehemu zipo wazi; simu moja inasubiri sekta mbili.

- `new` / `into_inner`: kuzingatisha na kunukuta wenyeji wawili.
- `IoVecBuf`: `vec_len` daima ni 2; `total_len` ni jumla ya urefu mbili zilizowekwa; `into_raw_vec` huiandika chini ya vitu viwili vya jedwali.
- `IoVecBufMut`: `total_cap` ni jumla ya uwezo mbili; `into_raw_mut_vec` huiandika chini ya vitu viwili vinavyoweza kuandikwa; `set_vec_len` kwanza inajaza sehemu ya kwanza kisha inagawanya sehemu ya pili.

Baada ya kupanga buffa ya kwanza, kizuizi kwanza kinashikilia token; ikiwa kupanga ya pili huhuzunika, kizuizi kinarudisha ya kwanza; haitakati au halazimishwi mara mbili.

### Mwenyeji wa Ndani

`LocalBuf` na `LocalBufMut` zinatoka kiini kimoja; hesabu ya rejeleo inapakwa kwenye `Cell<u32>`; aya imewekwa kuwa si `Send` wala `Sync`.

`LocalBuf` ina njia tatu za uhifadhi: mzigo usiokubalika zaidi ya 23 baiti (`INLINE_CAP`) unawekwa ndani ya thamani; mzigo wa thabiti unatumia `&'static [u8]`; mzigo mkubwa zaidi unakamwa kwenye blok ya pamoja. Blok ya pamoja ina viungo viwili: blok ya kawaida inaweka baiti 16 za `RcShared` na mzigo kwenye ugawaji mmoja, kichwa kilichotengwa `DetachedShared` hugawiwa peke yake, ikieleza kwenye blok chumvi iliyo na ukubwa sahihi. `LocalBuf` pekee ndiyo inayotimiza `Clone`: mzigo wa ndani hukopiwa kwa baiti kwa baiti, mzigo wa thabiti unashirikiwa, na blok ya pamoja huongezewa moja.

- `new` / `from_static`: thamani tupu haitajiri; mzigo thabiti haitanuki.
- `copy_from_slice`: inakamua mzigo kwenye thamani ya ndani au kwenye blok ya kawaida ya pamoja.
- `from_vec`: mzigo usio zaidi ya `INLINE_CAP` hukopiwa wa ndani; mzigo mkubwa zaidi hunakata ugawaji wa heap wa `Vec` moja kwa moja, haikopii wala haigawi upya; vektu tupu hutengenezwa kwa nukuu ya kawaida na kufutwa yenyewe.
- `len` / `is_empty` / `as_slice`: baiti zinazonekana.
- `slice`: mzigo wa ndani unanukuliwa thamani mpya ya ndani; mzigo thabiti na block ya pamoja wanashiriki bila kopii; block ya pamoja inapita kwa kuongeza kwanza kisha kuelekeza kielelezi.
- `split_to` / `split_off`: kutengeneza baiti zinazonekana kwenye sehemu mbili; block ya pamoja huongeza rejeleo tu na kuelekeza kielelezi; mzigo wa ndani unanukuliwa mahali.
- `try_into_mut`: hushinda tu wakati mzigo ni blok ya kawaida ya pamoja au kichwa kilichotengwa na `ref_cnt == 1`; wa ndani, wa thabiti, bado wamekuwa na mwenyeji mwingine, na blok za punzi zote zinarudishwa kama zilizokuwa. Kichwa kilichotengwa kinaondoka kichwa pia, kikirejeshe kwenye bafaa iliyoandika bila kichwa kwa misingi na uwezo wa awali. Inashinda wakati `len > 0`, kutoka `ptr` hadi mwisho wa blok inaweza kuandikwa; `len == 0` hurudisha mwongojo peke yake.

`IoBuf::into_raw` ya `LocalBuf` inapandisha mzigo wa ndani usiotupu block ya pamoja; kuhamishwa token halifanyai anwani iliyompatia kiume; mzigo wa ndani utupu unarudisha anwani uliloangamizwa yenye urefu sifuri. Token `LocalRaw` inahudumia thamani ya awali kamili; `from_raw` inainukuta moja kwa moja.

`LocalBufMut` haina njia ya ndani, wala haitimzi `Clone`: `with_cap` wakati `cap > 0` hugawia moja kwa moja blok chumvi bila kichwa ya baiti hasa `cap`, haijui kichwa chochote, kwa hiyo ombi la 4 KiB linapata kwa usahihi ukubwa wa 4 KiB wa mwalizaji; `cap == 0` kama `new` hayagawii. Kifo la peke yake hurudisha blok chumvi moja kwa moja.

- `len` / `cap` / `is_empty` / `remaining_mut`: urefu unaoonekana, uwezo, kuamini utupu na zilizobaki zinazoweza kuandikwa.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: kusoma na kuandika baiti zinazonekana na kurekebisha urefu; `set_len` ni `unsafe`.
- `clear`: inaficha baiti zote, na wakati ni mwenyeji pekee inarudisha mwongojo uliokwama mwanzo kwenye uwezo; kichwa kilichotengwa kinaondoka kichwa pia, kikirejeshe kwenye hali ya bila kichwa.
- `reserve`: uwezo uliobaki uthiti haiugawii; ni mwenyeji pekee na blok nzima inatosha, inasogea mwongojo kwenye mwanzo wa blok na kurudisha mwongojo; vinginevyo hugawia blok chumvi mpya, uwezo ni thamani ya juu zaidi kati ya `len + additional`, `GROW_MIN` (64) na mara mbili ya uwezo wa zamani, kisha hukamua mwongojo.
- `put_slice` / `put_u8`: kwanza inahakikisha nafasi kisha inongeza.
- `split_to_frozen` / `freeze`: huamuru baiti za kwanza `at` au awamu nzima kwenye `LocalBuf` ya kusoma tu, ikishiriana blok hiyo hiyo na kiwango kisicholingana na thamani inayobadilika; blok bila kichwa ya kwanza kushiriki inapata kichwa kilichotengwa, `freeze` kwa mzigo usio zaidi ya `INLINE_CAP` hubadilisha kukamua wa ndani na kufuta blok chumvi.

`LocalMutRaw` ni token inayopatwa kiume; `into_raw` ya `LocalBufMut` inapeleka mbele unaoonekana; `into_raw_mut` inapeleka uwezo mzima.

### Kundi la Mablock ya Kurasa

`SizeClass` ni daraja tano la ukubwa wa block; `CLASS_CNT` ni 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` kwa mstari ni 1, 2, 4, 16 na 64 KB.
- `block_per_arena`: daraja tatu ya kwanza kila eneo la kurasa block 64; `K16` block 32; `K64` block 16.
- `arena_byte_len`: ukubwa wa block kwa idadi ya block; daima ni kiasi cha 4KB.
- `for_size`: daraja ndogo linachoshika ukubwa huo; sifuri au juu ya 64 KB inarudisha `None`.

`PoolCfg` inaeleza mbinu za kudhibiti upotevu; `new` kwa sasa haitunza eneo la kurasa block; inaruhusiwa baada ya hatua mbili zote za kupumzika.

- `with_min_keep_arena` / `min_keep_arena`: idadi ya eneo la kurasa block iliyobaki wakati wa kupumzika kwa kila daraja.
- `with_idle_tick_min` / `idle_tick_min`: idadi ya hatua za kupumzika kabla ya kuruhusu udhibiti wa upotevu.

`BufPool` inashika matangi matano ya blok za ukurasa kwenye kiini kimoja, kila tangi la blok za ukurasa linatoka moja kwa moja kutoka kwenye kerneli, hali ya blok inapachikwa kwenye ramani ya biti ya `u64`: biti za upatikanaji za blok 64 za kwanza za ukurasa zinaonekana kwenye tangi, nyingi ziniwekwa kwenye ramani ya biti ya ziada. Ugawaji na ukurujishaji ni njia moto za ndani; wakati wa ukurujishaji, tu tangi la blok za ukurasa linalobadilika kutoka kwa jumla kuwa na nafasi tupu ndilo linalandika biti ya upatikanaji, hali nyingine hazigumbuki ramani ya biti. Hali ya tangi inawekwa kwenye `UnsafeCell`, kila vitendo vinauketi kwa mamlaka pekee mara moja ndani ya wito mmoja na kumaliza mara moja, halitengenezi mgongano wa ukutia wala hakulipi ukaguzi wa wakati wa utendaji wa `RefCell`; `handle_cnt` inawekwa kwenye uga wa kwanza wa muundo, inashiriana mstari wa kumbukumbu wa kwanza na hesabu ya `Rc` na uga moto wa tangi la kwanza, njia ya ukurujishaji huchukua mara moja kwanza, kisha inahitimu ikiwa inagusa hali ya nafasi tupu.

- `new` / `with_cfg` / `cfg`: kutengeneza kundi na kusoma au kurekebisha mbinu.
- `alloc` / `alloc_for`: kupa block ya daraja linaloanishwa au daraja ndogo linaloshika ukubwa; ya pili inapata sifuri na ukubwa wa nje inarudisha `None`.
- `trim_idle_rss`: inapokea usomaji wa nanosecond unaondoka; kwa kutumia wastani wa mnyinginyo wa kioo cha exponential ya inta inakadiria kiwango cha juu; hufuta muungano wa eneo la kurasa block linalopumzika au kuachana na kurasa yanayobaki mahali; inarudisha idadi iliyorekebwa.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: block zinazofanya kazi, eneo la kurasa block linalotumika na idadi ya baiti zilizotumika.
- Kunukuta huongeza hesabu ya mtaji tu; wakati mtaji wa mwisho unalazimishwa, eneo la kurasa block linalopumzika kombe hufuta muungano moja kwa moja; eneo linalofanya kazi linarudishwa mara block ya mwisho inarudi.
- Inatekeleza `ReclaimHook`; `on_reclaim` inatuma hadi `trim_idle_rss`.

`PooledBuf` ni block inayoweza kuandika inayotolewa; kufuta, kufumisha au kutolewa token hurudisha block kwenye eneo la kurasa block.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: urefu unaoonekana, ukubwa wa block, daraja na kurekebisha urefu.
- `as_slice` / `as_mut_slice` / `set_len`: baiti zinazonekana na kurekebisha urefu kwa `unsafe`.
- `freeze`: kufumsha baiti zinazonekana kuwa `LocalBuf`, kichwa hupachika kwenye kichwa cha block yenye mwamuli wa kufuta wa kibinafsi; hata kama mtaji wa kundi wote wamelazimishwa, wakati mwono wa mwisho unafutwa block inaruhusishwa kwenye eneo sahihi; thamani tupu inarudishwa moja kwa moja.
- Inatekeleza `IoBuf`, `IoBufMut` na `SetLen`; token `PooledRaw` inahudumia block nzima.

### Mchanganyiko

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` na `WriteAtRentExt` haziutekelezwa kwa hali zote zinazolingana; huzungusha `impl Future` iliyo asili; haidhibiti.

- `read_exact`: inajaza `0..buf_cap()`; ziara ya kwanza inampa bafaa moja kwa moja kwa mtiririko, haina kutumia `Slice`, imejaza inarudi, ni sehemu tu au `Interrupted` inayoingia kwenye mzunguko wa kuendelea; uwezo wa sifuri hushinda moja kwa moja, kupita `u32::MAX` hurujishwa kabla ya kutoa; chanzo linakhatma mapema inaripoti `UnexpectedEof`, mtiririko unapunguza bafaa inaripoti `InvalidData`.
- `write_all`: hutoa awamu nzima iliyoandikwa; ziara ya kwanza pia inatoa bafaa moja kwa moja, imeandika mara moja inarudi; mpokeaji haijubi kilele cha baiti inaripoti `WriteZero`.
- `write_vec_all`: kuandika vekta nzima kwa `total_len`; baada ya kuandika sehemu, kielelezi cha ndani huficha baiti zilizokubalika; zamu ijayo inaendelea kutoka sehemu sahihi.
- `read_exact_at`: kwa `&self` kusoma mstari kutoka `off`; offset inasonga kwa maendeleo; kupata offset zaidi ya `u64` inarudisha `BufError::OffsetOverflow`.
- `write_all_at`: kwa `&mut self` kuandika peke yake kwenye mazingira maalum, kumpuza mchanganyiko wa kuandika kwenye mtaji mmoja.

Kila mbinu inapokosa, buffa inarudishwa na kosa.

### Kunukia Msimamizi

`copy_managed` na `copy_managed_pooled` zinaandika kila dirisha kinachotolewa na msomizi wa usimamizi kwenye mzunguko wa kuandika; dirisha kwanza kunukiwa kwenye hifadhi ya muda, kisha `consume` hufuta; kisha inampa mzunguko wa kuandika; hivyo kuandika haimtumii hifadhi ya mzunguko wa msomizi.

- `copy_managed`: zunguko la kwanza hugawia bafaa ya muda bila kichwa `LocalBufMut` ya 64 KB ya kudumu, zunguko zote zilizofuata `clear` kisha `put_slice`.
- `copy_managed_pooled`: zamu ya kwanza inapata block ndogo zaidi zinazoshika ukubwa wa dirisha kutoka kundi; dirija linapongezeka hufika hadi `K64`; zaidi ya daraja zote inarudisha `InvalidInput`; block ya hifadhi kutoka kundi; kushindwa au kufutisha inarudishwa moja kwa moja.
- Zote zinarudisha jumla ya baiti mzunguko wa kuandika ulizokubali; ukubwa unapozidi `u64` inarudisha `InvalidData`.

Tofauti zao ni kwenye chanzo cha hifadhi: ya kwanza inatengeneza block ya heap; ya pili inatumia block ya kundi.

### Mtaji wa Baiti wa Chaguo

Ikiwa chaguo cha `bytes` kinazinduliwa, `ByteBuf` inazingatisha `Bytes` isiyobadilika, `ByteBufMut` inazingatisha `BytesMut`; zote mbili ziko `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, na kubadilishana `Bytes`; inatekeleza `IoBuf`; token ni `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; inatekeleza `IoBuf`, `IoBufMut` na `SetLen`; anwani ya kuandika inaendelea uwezo mzima.

### Makosa

`BufError` ina vipengele tatu `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` na `OffsetOverflow { off, delta }`; kubadilishwa kuwa `io::Error` inawekwa hadi `InvalidInput` kwa usawa.
