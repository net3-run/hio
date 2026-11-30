[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio runtime-інің буферлік негізгі қабаттысы, бір ядролы оқиғалар циклі үшін теңестірілген сақтау, тығыз көзқарастар, атомсыз жергілікті иелер, бетке теңестірілген беттік блок пулы, сондай-ақ қорапсыз оқу/жазу комбинаторларын қамтамасыз етеді.

Аяқталған оқу/жазу шақырулары ядро буферді ұстап тұрған кезде, қолданушы кеңістігінде эксклюзивті көрсеткіш қалдырмау қажет; қайтарылғаннан кейін буферді бастапқы күйінде қайта беру керек. `hio_buf` бұл шектеулерді типтерге бекітеді: мекен-жай өмір сүру мерзімі бойы тұрақты, иелік толығымен беріліп қайта құрылады, сәтсіздік немесе болдырмау алындыруды шығармайды.

## Негізгі ерекшеліктер

- Тапсырыста алиас қалдырмайды: токен бүтін блок иелігін ұстайды, ядроның қолдану кезеңінде ілінген сілтеме болмайды.
- Мекен-жай тұрақтылығы: ішкі жүктеме ядроға тапсырылғанға дейін ортақ блокқа көтеріледі, токенді жылжыту көрсеткішті жарамсыз етпейді.
- Тығыз көзқарас: ығысулар `u32` ретінде сақталады, қайталанатын кесу алындыуды талап етпейді.
- Атомсыз санау: бір ядрода жай бүтін сан арқылы иелер саны ұсталанады, атомды командалар үнемделеді.
- Пульдік нөлдік көшіру: тоңдыру тек иелікті ғана ауыстырады, блок соңғы көзқарас босатқан кезде қайтарылады.
- Бос қалпына келтіру: белсенді жоғары су деңгейіне сүйеніп, сілтемені алып тастау немесе тұрақты бетті орнында тастау шешіледі.
- Сәтсіздікте буфер жоғалмайды: комбинатор қатені буфермен бірге қайтарады.
- Қажетті емес `bytes`: `Bytes` пен `BytesMut` орауларын ұсынады.

## Файлдар жайласуы

- `src/lib.rs`: модуль экспорттары, барлық ашық типтер crate тамырынан импортталады.
- `src/error.rs`: `BufError` және `io::Error`-ге көшу.
- `src/sys.rs`: жеке жүйелік шақырулар, үлкен беттерге кеңес беру, беттік блоктерді салу және босату, тұрақты беттерді тастау.
- `src/raw.rs`: `IoPair`, сондай-ақ қажетті емес `bytes` тәуелділігі астындағы `ByteBuf` пен `ByteBufMut`.
- `src/aligned.rs`: `ALIGN_4K` және `AlignedBuf`.
- `src/slice.rs`: `Slice` және оқу/жазу жақтарындағы кесу кеңейту қасиеттері `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` және токендер `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` және `CLASS_CNT`.
- `src/comb.rs`: төрт комбинатор қасиеті, сондай-ақ `copy_managed` мен `copy_managed_pooled`.
- `examples/buf_basic.rs`: толық іске қосылатын демонстрация.

## Қолдану және интерфейс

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

Толық іске қосылатын демонстрация [examples/buf_basic.rs](../../examples/buf_basic.rs) деген жерде.

## Интерфейс

### Теңестірілген сақтау

`AlignedBuf`-тің бастапқы мекен-жайы `ALIGN_4K` (4096 байт) бойынша теңестірілген, құрылым 24 байт алады, тікелей оқу/жазу үшін арналған; ол бүтін алындыруды эксклюзивті иеленеді, жібектер арасында жылжытуға болады, бірақ жазуға болатын байттарды бөліспейді.

- `try_with_cap` / `with_cap`: `cap` байт алындырады, көрінетін ұзындық нөл; құрылым сипаттай алмаған кезде біріншісі `BufError::CapOverflow` қайтарады, екіншісі тікелей асады.
- `with_zeroed`: `cap` байт алындырып нольге бастапқы мәнін қояды, көрінетін ұзындық сыйымдылыққа тең.
- `from_slice`: `src`-ті алындырып көшіреді, көрінетін ұзындық кесінді ұзындығына тең.
- `cap` / `len` / `is_empty`: сыйымдылық, көрінетін ұзындық және бос болу тексеруі.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: бірінші байт мекен-жайы мен көрінетін алдыңғы сегмент.
- `clear` / `truncate` / `set_len`: барлық байттарды жасыру, қысқарту, көрінетін ұзындықты реттеу; `set_len` — `unsafe`, сыйымдылықтан асқанда сыйымдылыққа дейін қысқартады.
- `hint_hugepage`: ядродан осы алындыруды үлкен беттермен қамтамасыз етуді сұрайды, `false` қолдау көрсетілмеген, қабылданбаған немесе кеңес берілетін байт жоқ дегенді білдіреді.

Бос мән мекен-жайы `ALIGN_4K` болатын ілінген көрсеткіш қолданады, нөл ұзындықты кесінді әлі де жарамды; `Deref`, `AsRef` және `AsMut` — көрінетін алдыңғы сегментке бағытталған. `IoBuf` токені — мекен-жай, сыйымдылық және ұзындық; `IoBufMut` бүтін сыйымдылықты ядроға тапсырады.

### Тығыз көзқарас

`Slice<B>` негізгі буфердің үстінде `start..end` сақтайды, екі ығысу `u32`-ға қысылады, `Slice<Vec<u8>>` дәл 32 байт, қайта кесу алындыуды талап етпейді.

- `Slice::new` / `new_mut`: сәйкесінше бастапқы қойылған алдыңғы сегмент пен жазуға болатын сыйымдылық бойынша ауқымды тексереді; шекарадан шығу `BufError::SliceOutOfBound` қайтарады, соңғы ығысу `u32`-ге сыймаса `CapOverflow` қайтарады.
- `into_inner` / `as_inner` / `as_inner_mut`: иелерді алу немесе пайдалану, соңғы еуі көзқарастың сыртына шығады.
- `start` / `end` / `range`: көзқарастың негізгі буфердегі абсолютті ығысулары.
- `sub_slice` / `sub_slice_mut` / `flatten`: кесуді жалғастыру немесе екі қабатты көзқарасты бір қабатқа біріктіру.
- `IoBufExt::try_slice` / `slice`: әр оқу-ғана буфер үшін көзқарас кеседі, `slice` шекарадан шыққанда асады.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: әр жазуға болатын буфер үшін жазуға болатын көзқарас кеседі.

`Slice` — `IoBuf`, `IoBufMut` және `SetLen`-ті іске асырады: жіктеуде негізгі мекен-жайды көрінетін бастауға дейін алға жылжытады, токен бүтін алындыруды ұстайды, қайта құру токен бойынша осы көзқарасты қалпына келтіреді.

### Екі сегментті вектор

`IoPair<A, B>` — екі буфердің жұбы, өрістері ашық, бір шақырумен екі сегментті тапсыруға болады.

- `new` / `into_inner`: екі иелерді орау және алу.
- `IoVecBuf`: `vec_len` әрқашан 2, `total_len` — екі бастапқы қойылған ұзындықтың қосындысы, `into_raw_vec` ең көп дегенде екі жазбаны жазады.
- `IoVecBufMut`: `total_cap` — екі сыйымдылықтың қосындысы, `into_raw_mut_vec` ең көп дегенде екі жазуға болатын жазбаны жазады, `set_vec_len` бірінші сегментті толықтырып, екінші сегментті алындырады.

Бірінші буферді жіктегеннен кейін алдымен қорғаныш токенді ұстайды; екіншісі жіктелгенде асса, қорғаныш біріншісін қалпына келтіреді, алындыру да шығармайды, қайта босату да істемейді.

### Жергілікті иелер

`LocalBuf` пен `LocalBufMut` тек бір ядроға ие, сілтеме саны `Cell<u32>`-де ұсталады, тип `Send` те, `Sync` те емес деп белгіленген.

`LocalBuf`-тің сақтаудың үш тәсілі бар: 23 байттан (`INLINE_CAP`) аспайтын жүктеме мәннің ішінде орналасады; статикалық жүктеме `&'static [u8]` арқылы қарызға алынады; үлкенірек жүктеме ортақ блокқа орналастырылады. Ортақ блоктардың тақырыптары екі түрге бөлінеді: қарапайым блокта 16 байттық `RcShared` пен жүктеме бір бөлінген жад аймағында орналасады, ал бөлек тақырыпты `DetachedShared` жеке бөлінеді және нақты өлшемдегі жалаңаш блокқа нұсқайды. `Clone`-ді тек `LocalBuf` іске асырады: кірістірілген жүктеме байт сайын көшіріледі, статикалық жүктеме ортақ қолданылады, ал ортақ блоктың сілтеме санашы бірге ұлғаяды.

- `new` / `from_static`: бос мән алындырмайды, статикалық жүктеме көшірілмейді.
- `copy_from_slice`: жүктемені инлайн мәніне немесе қалыпты бөлісілетін блокқа көшіреді.
- `from_vec`: `INLINE_CAP`-тан аспайтын жүктеме инлайн көшіріледі; үлкенірек жүктеме `Vec`-тің стек бөліндірмесін тікелей иемденеді, көшірме де, қайта бөлу де жасалмайды; бос вектор қалыпты көшірумен өңделіп, өзін-өзі босатады.
- `len` / `is_empty` / `as_slice`: көрінетін байттар.
- `slice`: ішкі жүктеме жаңа ішкі мәнге көшіріледі; статикалық және ортақ блок нөлдік көшірумен бөліседі, ортақ блок алдымен қосылып, көрсеткіш алға жылжиды.
- `split_to` / `split_off`: көрсетілген орында көрінетін байттарды екеуге бөледі, ортақ блок тек сілтемені қосып, көрсеткішті жылжытады, ішкі жүктеме орнында көшіріледі.
- `try_into_mut`: жүктеме қалыпты бөлісілетін блок немесе бөлінген таңба блогы болып, `ref_cnt == 1` болғанда ғана сәтті болады; инлайн, статикалық, басқа иелер бар және пулданған блоklar бүйреп қайтарылады. Бөлінген таңба блогы таңбасымен бірмезет бөлініп, бастапқы базалық мән мен сыйымдылық бойынша таңбасыз жазуға болатын буферге қалпына келтіріледі. Сәтті болғанда `len > 0` болса `ptr`-ден блок соңына дейін жазуға болады, `len == 0` болса префикс тікелей қайтарылады.

`LocalBuf`-тің `IoBuf::into_raw` бос емес ішкі жүктемені алдымен ортақ блокқа көтереді, токенді жылжыту ядроға берілген мекен-жайды жарамсыз етпейді; бос ішкі мән ұзындығы нөлдік ілінген мекен-жайды қайтарады. Токен `LocalRaw` бастапқы мәнді толық ұстайды, `from_raw` тікелей алады.

`LocalBufMut`-те инлайн жолы жоқ, `Clone`-ді іске асырмайды: `with_cap` `cap > 0` болғанда дәл `cap` байтты таңбасыз таза блокті тікелей бөледі, ешқандай таңба қоспайды, сондықтан 4 KiB сұраныс бөлудің 4 KiB өлшем классына дәл тиеді; `cap == 0` `new`-пен бірдей бөлмейді. Эксклюзивті босату таза блокті тікелей босатады.

- `len` / `cap` / `is_empty` / `remaining_mut`: көрінетін ұзындық, сыйымдылық, бос болу және қалған жазуға болатын.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: көрінетін байттарды оқу/жазу және ұзындықты реттеу, `set_len` — `unsafe`.
- `clear`: барлық байтты жасырады, жалғыз ие болғанда блок басында бос қалған префиксті қайта сыйымдылыққа қосады; бөлінген таңба блогы таңбасымен бірмезет бөлініп, таңбасыз күйге қайтады.
- `reserve`: қалған сыйымдылық жеткілікті болса бөлмейді; жалғыз ие болып, бүкіл блок жеткілікті болса префиксті блок басына жылжытып, префиксті қайтарады; болмаса жаңа таза блокті бөледі, сыйымдылық `len + additional`, `GROW_MIN` (64) және ескі сыйымдылықтың екі еселесінің үшеуінің ең үлкені алынады, префикс көшіріледі.
- `put_slice` / `put_u8`: алдымен орын қамтамасыз етіп, одан кейін қосады.
- `split_to_frozen` / `freeze`: алғашқы `at` байты немесе бүкіл кесіндіні оқуға ғана `LocalBuf`-ға қатызады, өзгеру мүмкін мәнімен бір блокті бөлісіп, аралықтар қабаттаспайды; таңбасыз блок бірінші рет бөліскенде бөлінген таңба қосылады, `freeze` `INLINE_CAP`-тан аспайтын жүктеме үшін инлайн көшіруге өтіп таза блокті босатады.

`LocalMutRaw` — ядроға тапсырылатын токен; `LocalBufMut`-тің `into_raw` көрінетін алдыңғы сегментін береді, `into_raw_mut` бүтін сыйымдылықты береді.

### Беттік блок пулы

`SizeClass` — бес деңгейлі блок өлшемдері, `CLASS_CNT` 5-ке тең.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` сәйкесінше 1, 2, 4, 16 және 64 КБ.
- `block_per_arena`: алғашқы үш деңгейде әр беттік алаңда 64 блок, `K16`-да 32 блок, `K64`-те 16 блок.
- `arena_byte_len`: блок өлшеміне блок санын көбею, әрқашан 4КБ-тің бүтін еселенгені.
- `for_size`: осы өлшемі бар ең кіші деңгей, нөл немесе 64 КБ-дан асса `None` қайтарады.

`PoolCfg` қалпына келтіру саясатын сипаттайды, `new` әдетте беттік алаңдарды ұстап қалмайды, қатарымен екі бос тік ұсталғаннан кейін ғана қайтарады.

- `with_min_keep_arena` / `min_keep_arena`: әр деңей бос болғанда сақталатын минималды беттік алаң саны.
- `with_idle_tick_min` / `idle_tick_min`: қалпына келтіруге рұқсат етілетін қатарымен бос тіктер саны.

`BufPool` бір ядрода бес деңгейлі беттік блок аймағын ұстайды, әр беттік блок аймағы ядродан тікелей тиеді, блоктардың күйі `u64` биттік картаға сығылады: алғашқы 64 беттік блок аймағының қолжетімділік биттері себетте инлайн, көбіректері қосымша биттік картаға қойылады. Бөлу және қайтару инлайн ысты жол; қайтаруда тек беттік блок аймағы толығымен толыдан бос блок пайда болғанда ғана қолжетімділік биті жазылады, қалған жағдайларда биттік картаға қол тимейді. Себет күйі `UnsafeCell`-де, әр операция тек сол шақыру ішінде бір рет эксклюзивті алу алып бірден аяқтайды, алу қақтығысы да, `RefCell`-дің орындау кезіндегі тексеруі де болмайды; `handle_cnt` құрылымның бірінші өрісіне қойылады, `Rc` санағы мен бірінші себеттің ысты өрісімен бірінші кэш жолын бөліседі, қайтару жолы алдымен оны оқиды, содан кейін бос күйге қол тиюді шешеді.

- `new` / `with_cfg` / `cfg`: пулды құрып, саясатты оқу немесе орнату.
- `alloc` / `alloc_for`: көрсетілген деңгейді немесе минималды сыйымды өлшемді блокты сәңгуірлейді, екіншісі нөл мен өте үлкен өлшемге `None` қайтарады.
- `trim_idle_rss`: монотонды наносекундтық оқуды қабылдайды, бүтін экспоненциялық салмақталған қимай орташа арқылы жоғары су деңгейін бағалайды, бос беттік алаңдардың сілтемесін алып тастайды немесе тұрақты бетті орнында тастайды, қайтарылған санын қайтарады.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: белсенді блоктар, салынған беттік алаңдар және салынған байт саны.
- Клеон тек хэндл санын қосады; соңғы хэндл босатқанда, толық бос беттік алаңдарда сілтеме лезде алынады, қалыпты беттік алаңдар соңғы блок қайтарылғанда өзін-өзі босатады.
- `ReclaimHook` іске асырылған, `on_reclaim` `trim_idle_rss`-ке бағытталады.

`PooledBuf` — сәңгуірленген жазуға болатын блок, жою, тоңдыру немесе токенді босату — барлығы блокты беттік алаңға қайтарады.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: көрінетін ұзындық, блок өлшемі, деңгей және ұзындықты реттеу.
- `as_slice` / `as_mut_slice` / `set_len`: көрінетін байттар және `unsafe` ұзындықты реттеу.
- `freeze`: көрінетін байттарды `LocalBuf`-ке тоңдырады, тағышты өзара босату керішабасы бар блок тағышына ауыстырады; пул хэндлдерінің бәрі босатылғанда да соңғы көзқарас жойылғанда блок дұрыс беттік алаңға қайтарылады, бос мән тікелей қайтарılır.
- `IoBuf`, `IoBufMut` және `SetLen` іске асырылған; токен `PooledRaw` бүтін блокты ұстайды.

### Комбинаторлар

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` және `WriteAtRentExt` барлық сәйкес ағындар үшін автоматты түрде іске асырылған, тапсырыс `impl Future` қайтарады, қораппен жұмспайды.

- `read_exact`: `0..buf_cap()`-ты толтырады; бірінші рет буферді тікелей ағынға тапсырады, `Slice` орамайды, толық толса қайтарылады, тек бөліктік оқу немесе `Interrupted` болғанда жалғастыру цикліне кіреді; сыйымдылық нөл болса тікелей сәтті, `u32::MAX`-тан асса тапсырмас бұрын бас тартылады; қайнар алдын ала тоқтаса `UnexpectedEof` қатесі, ағын буферді кішірейтсе `InvalidData` қатесі.
- `write_all`: барлық инициализацияланған префиксті жазып шығарады; бірінші рет де буферді тікелей тапсырады, бір рет толық жазылса қайтарылады; қабылдаушы бір байт та қабылдамаса `WriteZero` қатесі.
- `write_vec_all`: `total_len` бойынша бүтін векторды жазады, бөліп жазылғаннан кейін ішкі курсор қабылданған байттарды жасырады, келесі айналым дұрыс орыннан жалғасады.
- `read_exact_at`: `&self` арқылы `off`-тан бастап үздіксіз оқу-орындау оқиды, ығысу орындалу бойынша алға жылжиды; ығысулар қосылуы `u64`-тан асса `BufError::OffsetOverflow` қатесі.
- `write_all_at`: `&mut self` арқылы эксклюзивті орын-орындау жазуы, бір хэндлдегі жазулардың араласуын болдырмайды.

Әдістер қате болғанда буфер қателікпен бірге қайтарылады.

### Бақыланатын көшіру

`copy_managed` және `copy_managed_pooled` бақыланатын оқушы әр рет сәңгуірлейтін терезені жазу тарапқа жазады, терезе алдымен уақытша жадқа көшіріледі, одан `consume` арқылы шығарылады, содан кейін ғана жазу тапсырылады, сондықтан жазу оқушының циклдік буферін пайдаланбайды.

- `copy_managed`: бірінші айналымда тұрақты 64 KB таңбасыз `LocalBufMut` қосымша сақтауға бөлінеді, содан кейін әр айналымда `clear` соң `put_slice` қолданылады.
- `copy_managed_pooled`: алғашқы айналымда терезе өлшемі бойынша пулдан минималды сыйымды блок алынады, терезе үлкейгенде ең көп дегенде `K64`-ке көтеріледі, барлық деңгейден асса `InvalidInput` қатесі; уақытша блок пулдан алынады, сәтсіздік немесе болдырмау кезінде тікелей қайтарылады.
- Екеуі де жазу тарап қабылдаған байттардың жалпы санын қайтарады, санау `u64`-тан асса `InvalidData` қатесі.

Екеуінің айырмашылығы тек уақытша жад көзінде: біріншісі өз кепте блогін жасайды, екіншісі пул блогін қайта пайдаланады.

### Қажетті емес байт хэндлдері

Қажетті емес `bytes` тәуелділігі қосылғанда, `ByteBuf` өзгермейтін `Bytes`-ті орайды, `ByteBufMut` `BytesMut`-ті орайды, екеуі де `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, сондай-ақ `Bytes`-пен екі жақты алмасу; `IoBuf` іске асырылған, токен — `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; `IoBuf`, `IoBufMut` және `SetLen` іске асырылған, жазуға болатын мекен-жай бүтін сыйымдылықты қамтиды.

### Қателер

`BufError`-де `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` және `OffsetOverflow { off, delta }` үш нұсқасы бар, `io::Error`-ге көшкенде бәрі `InvalidInput`-ке қарады.
