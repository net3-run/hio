[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio рунтаймынын буфердик негизги катмары — бир ядролуу окуя цикли үчүн тууралоо сактоо, компакттуу көрүнүш, атомдук эмес жергиликтүү менчик, бетке туураланган бет-блок пулу жана тикетке салбайбы окуу-жазуу композиторлорун камсыз кылат.

Аяктоочу окуу-жазуу чакырыктары ядро буферди кармаган мезгилде колдонуучу деңгээлинде өзүнчө көрсөткүч калтырбоо керек; кайтып келгенден кийин буфер өз ордунда кайтарылат. `hio_buf` бул чектөөлөрдү типке бекемдейт: дарек өмүрлүк цикл ичинде туруктуу, менчик бүтүндүк менен берилип кайра түзүлөт, ийгиликсиздик же тосуп коюу бөлүштүрүүнү жоготпоот.

## Негизги өзгөчөлүктөр

- Өткөрүүдө алиас калтырбайт: токен бүт блоктуң менчиксин кармат, ядро колдонууда жетим кайсым жок.
- Дарек туруктуулугу: inline жүктөм ядрого берилгенге чейин орток блокко көтөрүлөт, токтон алып салуу көрсөткүчтү жарамсыз кылбайт.
- Компакттуу көрүнүш: оффсеттер `u32` менен сакталат, кайталап бөлүү бөлүштүрүү талап кылбайт.
- Атомдук эмес саноо: бир ядродо кадимки бүтүн сан менен менчик саны кармалып, атомдук буйруктар үнөмдөлөт.
- Пулдогу нөл копиялоо: катыруу менчикти гана өткөрөт, блок акыркы көрүнүш бошотулганда кайтарылат.
- Бош калып кайтаруу: активдүү жогорку деңгээл боюнча маппингди алып салуу же ордуна туруктуу бетти таштоо чечилет.
- Ийгиликсиздикте буферди жоготпоо: композитор катаны жана буферди бирге кайтарат.
- Ырааттуу `bytes`: `Bytes` жана `BytesMut` үчүн капкак сунуштайт.

## Файл жайгашуусу

- `src/lib.rs`: модул эクスпорту, бардык коомдук типтер crate тамырынан алынат.
- `src/error.rs`: `BufError` жана `io::Error` го айландыруу.
- `src/sys.rs`: приваттуу системдик чакырыктар, чоң бетти билдирүү, бет-блок маппинги жана бошотуу, туруктуу бетти таштоо.
- `src/raw.rs`: `IoPair`, ошондой эле ырааттуу `bytes` көз карандылыгы астындагы `ByteBuf` жана `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` жана `AlignedBuf`.
- `src/slice.rs`: `Slice` жана окуу/жазуу эки жагындагы бөлүү кеңейтүү траиттери `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` жана токендер `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` жана `CLASS_CNT`.
- `src/comb.rs`: төрт композитор траиттери, ошондой эле `copy_managed` жана `copy_managed_pooled`.
- `examples/buf_basic.rs`: толук иштешүүчү демонстрация.

## Колдонуу жана интерфейс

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

Толук иштешүүчү демонстрация [examples/buf_basic.rs](../../examples/buf_basic.rs) караңыз.

## Интерфейс

### Тууралоо сактоо

`AlignedBuf` ң баштагы дареги `ALIGN_4K` (4096 байт) боюнча туураланып турат, структура 24 байт ээлеп, түз окуу/жазуу үчүн колдонулат; ал бүт бөлүштүрүүнү өзүнө гана алат, ниттер аркылуу жылдырылуусу мүмкүн, бирок жазуу байттарын орток колдонбойт.

- `try_with_cap` / `with_cap`: `cap` байт бөлүштүрөт, көрүнүүчү узундугу нөл; логистикада көрсөтүү мүмкүн болбосо биринчи `BufError::CapOverflow` кайтарат, экинчи түздөн-түз паника жасат.
- `with_zeroed`: `cap` байт бөлүштүрүп нөл менен инициализациялайт, көрүнүүчү узундук сыйымдуулукка барабар.
- `from_slice`: бөлүштүрүп `src` ти копиялайт, көрүнүүчү узундук чегеринин узундугуна барабар.
- `cap` / `len` / `is_empty`: сыйымдуулук, көрүнүүчү узундук жана бош экенин текшерүү.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: биринчи байттын дареги жана көрүнүүчү алдыңкы бөлүк.
- `clear` / `truncate` / `set_len`: бардык байттарды жашыруу, кыскартуу, көрүнүүчү узундукту жөңдөө; `set_len` `unsafe`, сыйымдуулуктан ашканда сыйымдуулукка чейин кыскартылат.
- `hint_hugepage`: ядродан чоң беттер менен ушул бөлүштүрүүнү камсыз кылууну суранат, `false` — колдоо жок, четке жарылган же билдирүү үчүн байт жок дегенди билдирет.

Бош маани `ALIGN_4K` даректеги жетим көрсөткүчтү колдонот, нөл узундуктагы чегери дагы жарактуу; `Deref`, `AsRef` жана `AsMut` көрүнүүчү алдыңкы бөлүккө багытталат. `IoBuf` токен — дарек, сыйымдуулук жана узундук, `IoBufMut` кошумча бүт сыйымдуулукту ядрого өткөрөт.

### Компакттуу көрүнүш

`Slice<B>` негизги буфердин үстүнөн `start..end` сактайт, эки оффсет `u32` ге кысылып, `Slice<Vec<u8>>` так 32 байт, кайра бөлүү бөлүштүрбөйт.

- `Slice::new` / `new_mut`: тиешелүү инициализацияланган алдыңкы бөлүк жана жазууга мүмкүн болгон сыйымдуулук боюнча аралыкты текшерет; чектен чыгууда `BufError::SliceOutOfBound` кайтарат, аяктоочу оффсет `u32` ге сиңбесе `CapOverflow` кайтарат.
- `into_inner` / `as_inner` / `as_inner_mut`: менчикти алуу же оңойтуу, экинчи жана үчүнчүлөрү көрүнүштөн чыгат.
- `start` / `end` / `range`: көрүнүштүн негизги буфердеги абсолюттук оффсеттери.
- `sub_slice` / `sub_slice_mut` / `flatten`: улантып бөлүү же эки кабат көрүнүштү бир кабатка бириктирүү.
- `IoBufExt::try_slice` / `slice`: ар бир окуу гана буфер үчүн көрүнүш чыгаруу, `slice` чектен чыкканда паника жасат.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: ар бир жазууга мүмкүн буфер үчүн жазууга мүмкүн көрүнүш чыгаруу.

`Slice` `IoBuf`, `IoBufMut` жана `SetLen` иштеп чыгат: чечүүдө негизги даректи көрүнүүчү башталыштка жылдырат, токен бүт бөлүштүрүүнү кармат, калыбына келтирүүдө токен боюнча ошол көрүнүштү кайра түзөт.

### Эки сегменттүү вектор

`IoPair<A, B>` — эки буфердин жупу, талаалары ачык, бир чакырууда эки сегментти жөнөтүүгө мүмкүн.

- `new` / `into_inner`: эки менчикти капкактоо жана кайра алуу.
- `IoVecBuf`: `vec_len` дайыма 2, `total_len` — эки инициализацияланган узундуктун суммасы, `into_raw_vec` эң көп эки элементти жазат.
- `IoVecBufMut`: `total_cap` — эки сыйымдуулуктун суммасы, `into_raw_mut_vec` эң көп эки жазууга мүмкүн элементти жазат, `set_vec_len` биринчи сегментти толтургандан кийин экинчисин бөлүштүрөт.

Биринчи буфер чечилгенден кийин сакчы токтон кармат, экинчиси чечилгенде паника болсо сакчы биринчисин калыбына келтирет — да жабыр, да кайра бошотуу болбойт.

### Жергиликтүү менчик

`LocalBuf` жана `LocalBufMut` бир ядрого гана таандык, референция санары `Cell<u32>` да сакталат, тип `Send` да, `Sync` да эмес деп белгиленген.

`LocalBuf` үч сактоо жолу бар: 23 байттан (`INLINE_CAP`) ашпаган жүк маанинин ичине жайгаштырылат; статикалык жүк `&'static [u8]` аркылуу карыз алынат; чоңураак жүктөр орток блоко коюлат. Орток блоктын эки башы бар: адий блок 16 байттык `RcShared` менен жүктү бир аллокацияга салат, ажыратылган баш `DetachedShared` өзүнчө аллокацияланып, так өлчөмдөгү жалык блокко көрсөтөт. Бакы `LocalBuf` `Clone` ишке ашырат: инлайн жүк байт-байт копияланат, статикалык жүк ортоктошулат, орток блокко бир кошулат.

- `new` / `from_static`: бош маани бөлүштүрбөйт, статикалык жүктөм копияланбайт.
- `copy_from_slice`: жүктү инлайн мааниге же адий орток блокко копиялайт.
- `from_vec`: `INLINE_CAP` тандан ашпаган жүк ичине копияланат; чоңураак жүк `Vec` тинин кучук аллокациясын түздөн-түз алат, копиялоого да, кайра бөлүштүрүүгө да кетпейт; бош вектор адий копиялоо менен өңдөлүп, өзүнчө бошотулат.
- `len` / `is_empty` / `as_slice`: көрүнүүчү байттар.
- `slice`: inline жүктөм жаңы inline маанисине копияланат; статикалык жана орток блок нөл копирөө менен орток колдонулат, орток блок алгач бирге кошулуп анан көрсөткүч алдыга жылдырылат.
- `split_to` / `split_off`: көрсөткөн жерден көрүнүүчү байттарды экиге бөлөт, орток блок референцияны гана кошуп көрсөткүчтү жылдырат, inline жүктөм ордуна копияланат.
- `try_into_mut`: жүк адий орток блок же ажыратылган баш блок болсо жана `ref_cnt == 1` болгондо гана ийгиликтүү; инлайн, статикалык, дагы башка ээси бар жана пулдан чыккан блоктор өзүнчө кайтарылат. Ажыратылган баш блок башы менен бирге ажырап, баштапкы негизги дареги менен сыйымдуулугу боюнча башсыз жазылуучу буферге калыбына келет. Ийгиликтүү болгондо `len > 0` болсо `ptr` дон блоктын аягына чейин жазууга мүмкүн, `len == 0` болсо префикс түздөн-түз бошотулат.

`LocalBuf` үчүн `IoBuf::into_raw` бош эмес inline жүктөмдү алгач орток блокко көтөрөт, токтон алып салуу ядрого берилген даректи жарамсыз кылбайт; бош inline узундугу нөл жетим даректи кайтарат. Токен `LocalRaw` баштапкы маанини толук кармат, `from_raw` түз кайра алат.

`LocalBufMut` тинин инлайн жолу жок жана `Clone` ишке ашпайт: `with_cap` `cap > 0` болгондо так `cap` байттык башсыз жалык блокту түздөн-түз аллокациялайт, эч кандай баш кошпойт, ошондуктан 4 КиБ суроо аллокатордун 4 КиБ өлчөм классына так кабат; `cap == 0` менен `new` бирдей эч нерсе бөлбөйт. Эксклюзивдүү жок кылуу жалык блоктү түздөн-түз бошотот.

- `len` / `cap` / `is_empty` / `remaining_mut`: көрүнүүчү узундук, сыйымдуулук, бош экенин текшерүү жана калган жазууга мүмкүн бөлүк.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: көрүнүүчү байттарды окуу/жазуу жана узундукту жөңдөө, `set_len` `unsafe`.
- `clear`: бардык байтты жашырат жана ал жалгыз ээ болгондо блок башындагы боштукту сыйымдуулукка кайра эсепке салат; ажыратылган баш блок башы менен бирге ажырап, башсыз абалга калыбына келет.
- `reserve`: калган сыйымдуулук жетиштүү болсо аллокацияланбайт; жалгыз ээ жана бүт блок жеткиликтүү болсо префиксти блок башына жылдырып, префиксти бошотот; башка учурда жаңы жалык блок аллокацияланат, сыйымдуулук `len + additional`, `GROW_MIN` (64) жана эски сыйымдуулуктун эки эсесинин эң чоңу алынып, префикс копияланат.
- `put_slice` / `put_u8`: алгач орун камсыз кылып, андан кийин кошот.
- `split_to_frozen` / `freeze`: алгачкы `at` байтты же бүт бөлүктү окууга гана `LocalBuf` ке токтотот, өзгөрмө маани менен бирок блоктошулуп, аралыктар кабатташпайт; башсыз блок биринчи жолу ортоктошкондо ажыратылган баш кошулат, `freeze` `INLINE_CAP` тандан ашпаган жүк үчүн ичине копиялап, жалык блоктү бошотот.

`LocalMutRaw` — ядрого берилүүчү токен; `LocalBufMut` ң `into_raw` анын көрүнүүчү алдындагы бөлүгүн өткөрөт, `into_raw_mut` бүт сыйымдуулукту өткөрөт.

### Бет-блок пулу

`SizeClass` — беш деңгээл блоктук өлчөм, `CLASS_CNT` 5 ге барабар.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` тиешелүү 1, 2, 4, 16 жана 64 KB.
- `block_per_arena`: биринчи үч деңгээлде ар бир бет-бөлүккө 64 блок, `K16` ң 32 блок, `K64` ң 16 блок.
- `arena_byte_len`: блок өлчөмүне блок санын көбөйтүү, дайыма 4KB ң бүтүн эсесине барабар.
- `for_size`: ушул өлчөмдү камсыз кыла арган эң кичине деңгээл, нөл же 64 KB дан ашса `None` кайтарат.

`PoolCfg` кайтаруу стратегиясын сүрөттөйт, `new` бошокто бет-бөлүктөрдү сактабайт, катары менен эки бош такт кайдан кийин гана кайтарат.

- `with_min_keep_arena` / `min_keep_arena`: ар бир деңгээл бошокто эң аз сакталуучу бет-бөлүк саны.
- `with_idle_tick_min` / `idle_tick_min`: катары менен канча бош такт кайдан кийин гана кайтарууга уруксат.

`BufPool` бир ядродо беш деңгээлдеги барак блоктарын сактайт, ар бир барак блоктары түздөн-түз ядродон карталанып, блоктардын абалы `u64` биттик картага басылат: алгачкы 64 барак блоктун жеткиликтүү биттери иди ичине салынат, көбүрөөктөрү толуктоочу биттик картага коюлат. Бөлүштүрүү жана кайтаруу – ичинки ысык жол; кайтарууда бир гана барак блоктары толуктан жетишүүгө өткөндө жеткиликтүү бит жазылат, башка учурларда биттик картага каттырылбайт. Иди абалы `UnsafeCell` де сакталат, ар бир амал бир гана чакыруунун ичинде бир жолу эксклюзивдүү оң жактуу колдонуу алынып дароо аяктайт, ошондуктан оң жактуу колдонуу кагылышы болбойт жана `RefCell` тинин иштөө учурундагы текшерүүсүнө да акы төлөнбөйт; `handle_cnt` структурдун биринчи талаасына коюлуп, `Rc` эсептөөсү менен биринчи идинин ысык талаасын биринчи кэш-сапта бөлүшөт, кайтаруу жолу мурда аны окуп, анан бош абалга каттырыш керекпи жокпу чечим кабыл алат.

- `new` / `with_cfg` / `cfg`: пул түзүп стратегияны окуу же орноштуруу.
- `alloc` / `alloc_for`: көрсөткөн деңгээл же эң кичине камсыз кыла турган өлчөмдөгү блокти оңойлоо, экинчиси нөл жана ашкере чоң өлчөмдөр үчүн `None` кайтарат.
- `trim_idle_rss`: монотондуу нано-санокун кабыл алат, бүтүн экспоненциалдык салмактуу жылмакай орточо менен жогорку деңгээлди баалайт, бош бет-бөлүктөрдүн маппингин алып салат же ордуна туруктуу беттерди таштайт, кайтарылган санын кайтарат.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: активдүү блоктор, маппингденген бет-бөлүктөр жана маппингденген байт саны.
- Клондоо гана сөзөк эсебин кошот; акыркы сөзөк бошотулганда толугу менен бош бет-бөлүк дароо маппингден алынат, иштеп жаткан бет-бөлүк акыркы блок кайтып келгенде өзү бошотулат.
- `ReclaimHook` иштеп чыгат, `on_reclaim` `trim_idle_rss` ге жөнөтөт.

`PooledBuf` — оңойлук берилген жазууга мүмкүн блок, жок кылуу, катыруу же токтон бошотуу блоку кайра бет-бөлүккө кайтарат.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: көрүнүүчү узундук, блок өлчөмү, деңгээл жана узундукту жөңдөө.
- `as_slice` / `as_mut_slice` / `set_len`: көрүнүүчү байттар жана `unsafe` узундукту жөңдөө.
- `freeze`: көрүнүүчү байттарды `LocalBuf` кылып катырат, башы кастомдуу бошотуу callback бар блок башына алмаштырылат; пул сөзөктөрү толугу менен бошотулса да, акыркы көрүнүш жок болгонда блок туура бет-бөлүккө кайтарат, бош маани түз кайтарат.
- `IoBuf`, `IoBufMut` жана `SetLen` иштеп чыгат; токен `PooledRaw` бүт блогу кармат.

### Композиторлор

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` жана `WriteAtRentExt` бардык тиешелүү агымдар үчүн автоматтык түрдө иштеп чыгылат, натив `impl Future` кайтарат, тикетке салбайт.

- `read_exact`: `0..buf_cap()` туура толтурат; биринчи айландоо буферди түздөн-түз агымга тапшырат, `Slice` менен капталбайт, толкондо дароо кайтарат; бир гана кичинекей окуу же `Interrupted` болсо кайра улантуу циклине кирет; сыйымдуулук нөл болсо түздөн-түз ийгиликтүү, `u32::MAX` тан ашса тапшыруудан мурун кабыл алынбайт; булак мурун аяктаса `UnexpectedEof` чыгат, агым буферди кичирейтсе `InvalidData` чыгат.
- `write_all`: бүт башталган префиксти жазат; биринчи айландоо ошондой эле буферди түздөн-түз тапшырат, бир жолу жазып бүткөндө кайтарат; кабыл алгыч бир да байт кабыл албаса `WriteZero` чыгат.
- `write_vec_all`: `total_len` боюнча бүт векторду жазат, кичинекей жазылгандан кийин ички курсор кабыл алынган байттарды жашырат, кийинки туур эң туура ордунан улантылат.
- `read_exact_at`: `&self` менен `off` дан баштап ыргаактуу орду менен окуйт, оффсет илгереги менен алдыга жылдат; оффсеттердин суммасы `u64` дөн ашса `BufError::OffsetOverflow` катасы.
- `write_all_at`: `&mut self` менен өзүнчө орду менен жазуу, бир сөзөктө жазуулардын аралашуусун жанагайт.

Араларындагы ыкмалар ката болгонда буфер кат менен бирге кайтарат.

### Башкаруудагы көчүрүү

`copy_managed` жана `copy_managed_pooled` башкаруудагы окуучу ар бир жолу оңойлогон терезени жазуу чекитине жазат, терезе алгач убактылуу сактагычка копияланат, анан `consume` менен өчүрүлөт, андан кийин гана жазуу жөнөтүлөт, ошондуктан жазуу окуучунун циклдик буферин колдонбойт.

- `copy_managed`: биринчи айландоо туруктуу 64 КиБ башсыз `LocalBufMut` убактылуу сактоо үчүн аллокациялайт, андан кийин ар бир айландоо `clear` дан кийин `put_slice` колдонот.
- `copy_managed_pooled`: биринчи айламда терезенин өлчөмү боюнча пулдан эң кичине камсыз кыла турган блок алынат, терезе чоңойгондо эң көп `K64` ке чейин көтөрүлөт, бардык деңгээлдөн ашса `InvalidInput` катасы; убактылуу блок пулдан алынат, ийгиликсиздик же тосуп коюуда түз кайтарат.
- Экөө тең жазуу чектиги кабыл алган байттардын жалпы санын кайтарат, сан `u64` дөн ашса `InvalidData` катасы.

Экөөсүнүн айырмасы гана убактылуу сактагычтын булагында: биринчи өзүнчө куча блок түзөт, экинчи пул блогу

### Ырааттуу байт сөзөктөр

Ырааттуу `bytes` көз карандылыгы иштетилгенде, `ByteBuf` өзгөрбөгөн `Bytes` ти капкактайт, `ByteBufMut` `BytesMut` ун капкактайт, экөө тең `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, ошондой эле `Bytes` менен эки тараптуу айландыруу; `IoBuf` иштеп чыгат, токен — `Bytes` өзү.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; `IoBuf`, `IoBufMut` жана `SetLen` иштеп чыгат, жазууга мүмкүн дарек бүт сыйымдуулукту камтыйт.

### Каталар

`BufError` дө `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` жана `OffsetOverflow { off, delta }` үч варианты бар; `io::Error` го айландырганда баары бирдей `InvalidInput` ге маппингделет.
