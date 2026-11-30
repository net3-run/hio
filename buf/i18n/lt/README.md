[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio vykdyklo buferių pagrindinis sluoksnis, vienbranduolio įvykio ciklui teikiantis atviestą saugyklą, kompaktiškus vaizdus, neatominius vietinius savininko teises, puslapio atviesas blokų rezervarus bei neapakuotus skaitymo ir rašymo kombinatorius.

Užbaigiamuosius skaitymo ir rašymo kvietimus atlikant, kol branduolys laiko buferį, naudotojo erdvėje negalima laukti ekskliuzinio rodiklio, o grąžus buferį reikia atiduoti nepakeistą. `hio_buf` šiuos apribojimus įtvirtina tipuose: adresai gyvavimo metu stabilūs, savininko teisė perduodama visa ir po to atkurinama, nei nesėkmė, nei atšaukimas nededina priskyrimų.

## Pagrindinės savybės

- Perdavimas be aliasių: žetonas laiko visą bloko savininko teises, branduoliui naudojant nėra paklusios nuorodos.
- Adresų stabilumas: įterti pakrovos prieš perduodant branduoliui pakeliamos į bendrą bloką, žetono perkėlimas neatšaukia rodiklių.
- Kompaktiški vaizdai: poslinkiai saugomi `u32` formatu, pakartotinai skardant nebededa priskyrimo.
- Neatominis skaičiavimas: viename procesoriaus branduolyje savininkų skaičius palaikomas paprastais sveikaisiais, taupant atomines instrukcijas.
- Rezervarinis nulišio kopijavimo: sušaldymas tik perduoda savininko teises, blokas grąžinamas, kai atlaisvinamas paskutinis vaizdas.
- Laisvų išteklių atstatymas: pagal aktyvaus aukščiausio lygio žymeklį sprendžiama, ar atsiimti žemėlapį, ar vietoje numesti reziduojančius puslapius.
- Nesėkmė nenaikina buferio: kombinatorius klaidą ir buferį grąžina kartu.
- Pasirinktinis `bytes`: teikia `Bytes` ir `BytesMut` apvalkalus.

## Failų išdėstymas

- `src/lib.rs`: modulių eksportai, visi vieši tipai importuojami iš crate šaknies.
- `src/error.rs`: `BufError` ir konversija į `io::Error`.
- `src/sys.rs`: privatieji sisteminiai kvietimai, didelių puslapių signalai, puslapio blokų žemėlapioimas ir atlaisvinimas, reziduojančių puslapių numetimas.
- `src/raw.rs`: `IoPair`, taip pat `ByteBuf` ir `ByteBufMut` pasirenkama `bytes` priklausomybė.
- `src/aligned.rs`: `ALIGN_4K` ir `AlignedBuf`.
- `src/slice.rs`: `Slice` ir skaidymo plėtros savybės skaitymo bei rašymo pusėms `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` ir žetonai `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` ir `CLASS_CNT`.
- `src/comb.rs`: keturios kombinatorių savybės, taip pat `copy_managed` ir `copy_managed_pooled`.
- `examples/buf_basic.rs`: pilnas įvykdomas demonstracinis pavyzdys.

## Naudojimas ir sąsaja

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

Pilnas įvykdomas demonstracinis pavyzdys – [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Sąsaja

### Atviesta saugykla

`AlignedBuf` pradinis adresas atviestas pagal `ALIGN_4K` (4096 baigtys), struktūra užima 24 baigtys, skirta tiesiam skaitymui ir rašymui; ji eksklūzviai valdo visą bloko priskyrimą, gali būti perkeliama tarp gijų, bet nesidalina rašomosiomis baitymis.

- `try_with_cap` / `with_cap`: priskiria `cap` baigčių, matomas ilgis lygus nuliui; jei išdėstymas to negali atvaizduoti, pirmasis grąžina `BufError::CapOverflow`, antrasis tiesiog panikuoja.
- `with_zeroed`: priskiria `cap` baigčių ir suinitializuoja nuliais, matomas ilgis lygus talpai.
- `from_slice`: priskiria ir kopijuoja `src`, matomas ilgis lygus skardės ilgiui.
- `cap` / `len` / `is_empty`: talpa, matomas ilgis ir tuštumo tikrinimas.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: pirmos baitys adresas ir matomas prefiksas.
- `clear` / `truncate` / `set_len`: slėpimas visų baigčių, apkarpymas, matomo ilgio koregavimas; `set_len` yra `unsafe`, viršijant talpą apkarpoma iki talpos.
- `hint_hugepage`: prašo branduolį remti šį priskyrimą dideliais puslapiais, `false` reiškia, kad nepalaikoma, atšakoma arba nėra baigčių, kurias galima signalizuoti.

Tuščios reikšmės naudoja paklusią rodiklį adresu `ALIGN_4K`, nulio ilgio skardės vis tiek teisėtos; `Deref`, `AsRef` ir `AsMut` visos rodo į matomą prefiksą. `IoBuf` žetonas yra adresas, talpa ir ilgis, `IoBufMut` be to visą talpą perduoda branduoliui.

### Kompaktiški vaizdai

`Slice<B>` ant pagrindinio buferio saugo `start..end`, du poslinkiai suspausti į `u32`, `Slice<Vec<u8>>` tiksliai 32 baigtys, pakartotinis skardymas nebepriskiria.

- `Slice::new` / `new_mut`: atitinkamai pagal suinitializuotą prefiksą ir rašomąją talpą tikrina diapazoną; viršijant ribas grąžina `BufError::SliceOutOfBound`, kai pabaigos poslinkis netelpa į `u32`, grąžina `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: atsiima arba paskolina savininką, pastarosios dvi išeina iš vaizdo.
- `start` / `end` / `range`: absoliutūs vaizdo poslinkiai pagrindiniame buferiuje.
- `sub_slice` / `sub_slice_mut` / `flatten`: toliau skardyti arba sujungti du vaizdo sluoksnius į vieną.
- `IoBufExt::try_slice` / `slice`: kiekvienam tik skaitymo buferiui iškarpia vaizdą, `slice` viršijant ribas panikuoja.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: kiekvienam rašomam buferiui iškarpia rašomąjį vaizdą.

`Slice` įgyvendina `IoBuf`, `IoBufMut` ir `SetLen`: skaidant pagrindinis adresas perkeltas į matomą pradžią, žetonas laiko visą bloko priskyrimą, atkuriant pagal žetoną atstatomas tas pats vaizdas.

### Dvipadė vektorius

`IoPair<A, B>` yra dviejų buferių pora, laukai vieši, vienu kvietimu galima pateikti abu segmentus.

- `new` / `into_inner`: apvalkymą ir dviejų savininkų atsiėmimą.
- `IoVecBuf`: `vec_len` visada 2, `total_len` – dviejų suinitializuotų ilgių suma, `into_raw_vec` parašo daugiausiai du įrašus.
- `IoVecBufMut`: `total_cap` – dviejų talpų suma, `into_raw_mut_vec` parašo daugiausiai du rašomuosius įrašus, `set_vec_len` pirmiausia užpildo pirmąjį segmentą, tada priskiria antrąjį.

Išskaidžius pirmąjį buferį, žetoną pirmiausia laiko sargas; kai antrasis skaidymas panikuotų, sargas atkurtų pirmąjį – nei nededint, nei dvigubai nenaikinant.

### Vietinis savininkas

`LocalBuf` ir `LocalBufMut` priklauso tik vienam procesoriaus branduoliui, nuorodų skaitiklis – `Cell<u32>` struktūroje, tipas ženklinamas kaip nei `Send`, nei `Sync`.

`LocalBuf` turi tris saugojimo būdus: iki 23 baitų (`INLINE_CAP`) apkrova dedama į pačią reikšmę; statinė apkrova skolinama per `&'static [u8]`; didesnė apkrova dedama į bendrinį bloką. Bendriniai blokai turi dvi antraščių rūšis: paprastas blokas 16 baigtų `RcShared` ir apkrovą deda į tą pačią priskyrimą, atskirta antraštė `DetachedShared` priskiriama atskirai, rodo į tikslaus dydžio žalią bloką. Tik `LocalBuf` įgyvendina `Clone`: įterpta apkrova kopijojama po baitą, statinė apkrova bendrinama, bendriniam blokui skaitiklis padidintas vienu.

- `new` / `from_static`: tuščios reikšmės nepriskiria, statiniai pakrovai nekopijuoja.
- `copy_from_slice`: apkrovą kopijuoja į įterptą reikšmę arba į paprastą bendrinį bloką.
- `from_vec`: iki `INLINE_CAP` apkrovą kopijuoja įterptai; didesnę apkrovą tiesiog perima `Vec` krūvinį priskyrimą, nekopijuoja ir neperiskiria; tuščią vektorių tvarko kaip paprastą kopijavimą ir pats atlaisvina.
- `len` / `is_empty` / `as_slice`: matomos baitys.
- `slice`: įterti pakrovos kopijojamos į naują įtertią reikšmę; statiniai ir bendri blokai dalinami be kopijavimo, bendras blokas pirmiausia didinamas, tada rodiklis perkeliamas.
- `split_to` / `split_off`: nurodytoje vietoje matomos baitys suskaidomos į dvi dalis, bendri blokai tik didina nuorodas ir perkelia rodiklius, įterti pakrovai kopijojami vietoje.
- `try_into_mut`: sėkminga tik tada, kai apkrova yra paprastas bendrinis blokas arba atskirta antraštė blokas ir `ref_cnt == 1`; įterpta, statinė, dar turinti kitų savininkų bei poolizuoti blokai grąžinami nepakeisti. Atskirta antraštė blokas tuo pačiu atskiria antraštę, pagal pradinį bazinį adresą ir talpą atkuriamas be antraštės rašomas buferis. Sėkmės atveju `len > 0` nuo `ptr` iki bloko pabaigos yra rašoma, `len == 0` tiesiog atgaivinamas prefiksas.

`LocalBuf` `IoBuf::into_raw` pirmiausia ne tuščią įtertią pakrovą pakelia į bendrą bloką, žetono perkėlimas neatšaukia branduoliui perduoto adreso; tuščias įtertas grąžina nulio ilgio paklusią adresą. Žetonas `LocalRaw` visiškai laiko originalią reikšmę, `from_raw` ją tiesiogiai atsiima.

`LocalBufMut` neturi įtertojo kelio, taip pat neįgyvendina `Clone`: `with_cap`, kai `cap > 0`, tiesiogiai priskiria tiksliai `cap` baitynų be antraštės žalią bloką, be jokios antraštės, todėl 4 KiB prašymas tiksliai atitinka priskyrimo 4 KiB dydžio klasę; `cap == 0` ir `new` taip pat nepriskiria. Išimtinė destrukcija tiesiog atlaisvina žalią bloką.

- `len` / `cap` / `is_empty` / `remaining_mut`: matomas ilgis, talpa, tuštumo tikrinimas ir likę rašomi.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: matomų baigčių skaitymas, rašymas ir ilgio koregavimas, `set_len` yra `unsafe`.
- `clear`: paslepia visus baitus ir, kai yra vienintelis savininkas, bloko pradą tuštį prefiksą priskaišto talpai; atskirta antraštė blokas tuo pačiu atskiria antraštę, atkuriamas be antraštės būsena.
- `reserve`: likusi talpa pakankama – nepriskiria; vienintelis savininkas ir visas blokas tinka – prefiksą perkelia į bloko pradą ir atgaivina; kitaip priskiria naują žalią bloką, talpa – didžiausia iš `len + additional`, `GROW_MIN` (64) ir senos talpos dvigubo, tada kopijuoja prefiksą.
- `put_slice` / `put_u8`: pirmiausia užtikrinamas vietas, tada pridedama.
- `split_to_frozen` / `freeze`: pirmuosius `at` baitus arba visą segmentą užšalina į skaitomą tik `LocalBuf`, bendrinant tą patį bloką su keičiamąja reikšme ir nesikertančiu diapazonu; be antraštės blokas pirmą kartą bendrinant prideda atskirtą antraštę, `freeze` iki `INLINE_CAP` apkrovai pakeičia įterptu kopijavimu ir atlaisvina žalią bloką.

`LocalMutRaw` yra žetonas, perduodamas branduoliui; `LocalBufMut` `into_raw` perduoda jo matomą prefiksą, `into_raw_mut` – visą talpą.

### Puslapių blokų rezervaras

`SizeClass` – penkios blokų dydžių klasės, `CLASS_CNT` – 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` atitinkamai 1, 2, 4, 16 ir 64 KB.
- `block_per_arena`: pirmosios trys klasės turi po 64 blokus puslapio blokų zonoje, `K16` – 32 blokus, `K64` – 16 blokus.
- `arena_byte_len`: bloko dydis padaugintas iš blokų skaičiaus, visada 4 KB sveikasis daugiklis.
- `for_size`: mažiausia klasė, galinti talvinti nurodytą dydį, nuliui ar virš 64 KB grąžina `None`.

`PoolCfg` apibrėžia atstatymo politiką, `new` pagal nutylėjimą nelaiko puslapių blokų zonų, atstatoma tik po dviejų iš eilės laisvų takso.

- `with_min_keep_arena` / `min_keep_arena`: kiekvienai klasei laisvą būseną bent tiek puslapių blokų zonų turi išlaikyti.
- `with_idle_tick_min` / `idle_tick_min`: kiek iš eilės laisvų takso būtina, prieš leidžiant atstatymą.

`BufPool` viename branduolyje laiko penkių laiptų puslapio blokų zonas, kiekviena zona tiesiogiai atvaizduojama iš branduolio, bloko būsena suspausta į `u64` bitų žemėlapį: pirmųjų 64 zonų laisvumo bitai įterpti skaidytuvėje, likusios dedamos į papildomą bitų žemėlapį. Priskyrimas ir grąžinimas yra įterptas karštas takas; grąžinant tik tada rašomas laisvumo bitas, kai zona pereina iš pilnos į turinčią laisvų, kitais atvejais bitų žemėlapiu nesiliela. Skaidytuvės būsena laikoma `UnsafeCell`, kiekvienas veiksmas to pačiame kvietime tik kartą paima išimtinį skolinimą ir jį iškart baigia, neiškyla skolinimo konfliktų ir neįsiskaičiuojama `RefCell` vykdomojo laiko patikra; `handle_cnt` dedama pirmu struktūros lauku, bendrinant pirmąjį kešo eiluopdį su `Rc` skaitikliu ir pirmos skaidytuvės karštu lauku, grąžinimo takas pirmiausiai jį perskaito, tada nusprendžia, ar liesti laisvumo būseną.

- `new` / `with_cfg` / `cfg`: sukuria rezervarą ir skaito arba nustato politiką.
- `alloc` / `alloc_for`: paskolina nurodytos klasės arba mažiausio talpintojo dydžio bloką, pastarasis nuliui ir per dideliam dydžiui grąžina `None`.
- `trim_idle_rss`: gauna monotoniškus nanosekundžių rodmenis, pagal sveikąjį eksponentinį svirties slenkantįjį vidurkį įvertina aukščiausią lygį, atsiima laisvų puslapių blokų zonų žemėlapius arba vietoje numeta reziduojančius puslapius, grąžina atstatytų skaičių.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: aktyvūs blokai, žemėlapiotos puslapių blokų zonos ir žemėlapiuotos baitys skaičius.
- Kopijavimas tik didina rankovių skaičių; atlaisvinus paskutinę rankovę, visiškai laisvos puslapių blokų zonos nedelsiant atžemėlapiojamos, užimtos zonos atlaisvinamos, kai grąžinamas paskutinis blokas.
- Įgyvendina `ReclaimHook`, `on_reclaim` nukreipia į `trim_idle_rss`.

`PooledBuf` yra paskolintas rašomas blokas, naikinimas, užšaldymas arba žetono atlaisvinimas bloką grąžina į puslapių blokų zoną.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: matomas ilgis, bloko dydis, klasė ir ilgio koregavimas.
- `as_slice` / `as_mut_slice` / `set_len`: matomos baitys ir `unsafe` ilgio koregavimas.
- `freeze`: matomos baitys užšaldomos į `LocalBuf`, antraštė pakeičiama bloko antrašte su savita atlaisvinimo grįžimu; net jei visi rezervaro rankovės atlaisvinamos, paskutinio vaizdo naikinimas bloką vis tiek grąžina į tinkamą puslapių blokų zoną, tuščios reikšmės grąžinamos tiesiogiai.
- Įgyvendina `IoBuf`, `IoBufMut` ir `SetLen`; žetonas `PooledRaw` laiko visą bloką.

### Kombinatoriai

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` ir `WriteAtRentExt` visiems atitinkamiems srautams automatiškai įgyvendinami, grąžina natūralų `impl Future`, neapakuota.

- `read_exact`: užpildo `0..buf_cap()`; pirmas takas tiesiogiai perduoda buferį sraui, be `Slice` apvartymo, užpildžius grąžina, tik dalinis skaitymas arba `Interrupted` eina į tęstinimo ciklą; nulinė talpa tiesiog sėkminga, didesnę nei `u32::MAX` atmetama prieš perduodant; jei šaltinis ankstesne pabaigoje – `UnexpectedEof`, srautas buferį sumažina – `InvalidData`.
- `write_all`: išrašo visą inicijuotą prefiksą; pirmas takas taip pat tiesiogiai perduoda buferį, vienu traukimu užrašius grąžina; gavėjas nei vieno baito nepriėmus – `WriteZero`.
- `write_vec_all`: pagal `total_len` parašo visą vektoriumi, daliniu parašymu vidinė kursorius slepia priimtas baitys, kitas ratas tęsiamas nuo tinkamos vietos.
- `read_exact_at`: su `&self` sekliai skaityti nurodytoje `off` vietoje, poslinkis su progresu perkeliamas; poslinkių sumai, viršijusiai `u64`, – `BufError::OffsetOverflow`.
- `write_all_at`: su `&mut self` eksklūzviai rašyti nurodytoje vietoje, išvengiama rašymų kryžminimo ta pačioje rankovėje.

Kiekvienam metodui klaidos atveju buferis grąžinamas kartu su klaida.

### Valdoma kopija

`copy_managed` ir `copy_managed_pooled` valdomo skaitytojo kiekvieną paskolintą langą rašo į rašymo galą; langas pirmiausia kopijojamas į tarpinį buferį, tada `consume` jį nutraukia, ir tik tada pateikiamas rašymas, todėl rašymas nesinaudoja skaitytojo žiedo buferiu.

- `copy_managed`: pirmame rate priskiria fiksuotą 64 KB be antraštės `LocalBufMut` laikiną, kiekvienam tolesniam takui po `clear` – `put_slice`.
- `copy_managed_pooled`: pirmajame ratui pagal lango dydį iš rezervaro paimamas mažiausias talpintis blokas, lango augant – daugiausiai iki `K64`, viršijant visas klases – `InvalidInput`; tarpinis blokas iš rezervaro, nesėkmei ar atšaukimui tiesiogiai grąžinamas.
- Abu grąžina rašymo galą priimtas baitys bendrą skaičių, skaičiavimui, viršijusiam `u64`, – `InvalidData`.

Skirtumas tik tarpinių šaltiniuose: pirmasis sukasi savo krūvos bloką, antrasis – naudoja rezervaro blokus.

### Pasirenkamos baigčių rankovės

Įjungus pasirenkamą `bytes` priklausomybę, `ByteBuf` apvalkalo nenumojamas `Bytes`, `ByteBufMut` – `BytesMut`, abu – `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, bei abipusė konversija su `Bytes`; įgyvendina `IoBuf`, žetonas yra `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; įgyvendina `IoBuf`, `IoBufMut` ir `SetLen`, rašomas adresas apima visą talpą.

### Klaidos

`BufError` turi tris variantus: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` ir `OffsetOverflow { off, delta }`; konvertuojant į `io::Error`, visi vienaip atvaizduojami į `InvalidInput`.
