[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Основен слой за буферизация в рантайма hio, осигуряващ подравнено съхранение, компактни изгледи, неатомни локални собственици, странично подравнен пул от блокове и комбинатори за четене и запис без опаковане в Box.

При завършващи си четящи/записващи извиквания, докато ядрото държи буфера, потребителното пространство не може да оставя изключителен посочвател; след завръщане буферът се връща в оригиналното му състояние. `hio_buf` утвърждава тези ограничения като типове: адресът е стабилен през целия живот, собствеността се предава като цяло и се изгражда отново, нито неуспехът, нито отмяната не утекаят памет.

## Основни характеристики

- Прехвърляне без алиаси: жетона държи цялата собственост, по време на използване от ядрото няма висящи препратки.
- Стабилен адрес: вътрешното натоварване се повишава в споделен блок преди предаване на ядрото, премахването на жетона не прави посочвателя невалиден.
- Компактни изгледи: отместванията се съхраняват като `u32`, повторното нарязване не изисква ново разпределение.
- Неатомно броене: в едноядрено пространство се използва обикновено цяло число за поддържане на броя на собствениците, без атомни инструкции.
- Нулево копиране с пул: замразяването само прехвърля собствеността, блокът се връща при освобождаване на последния изглед.
- Свободно възстановяване: по активното високо ниво се решава дали да се размапират или да се изхвърлят на място постоянните страници。
- Няма загуба на буфер при неуспех: комбинаторите връщат грешката и буфера заедно.
- Незадължителен `bytes`: предоставя обвивки за `Bytes` и `BytesMut`.

## Разположение на файловете

- `src/lib.rs`: износване на модули, всички публични типове се импортират от корена на crate-а.
- `src/error.rs`: `BufError` и преобразуването към `io::Error`.
- `src/sys.rs`: частни системни извиквания, подсказки за големи страници, мапиране и освобождаване на странични блокове, изхвърляне на постоянни страници.
- `src/raw.rs`: `IoPair`, както и `ByteBuf` и `ByteBufMut` при опционалната зависимост `bytes`.
- `src/aligned.rs`: `ALIGN_4K` и `AlignedBuf`.
- `src/slice.rs`: `Slice` и разширителните черти за нарязване от двете страни – четене и запис – `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` и жетони `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` и `CLASS_CNT`.
- `src/comb.rs`: четирите комбинаторни черти, както и `copy_managed` и `copy_managed_pooled`.
- `examples/buf_basic.rs`: пълна работеща демонстрация.

## Използване и интерфейс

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

За пълна работеща демонстрация вижте [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Интерфейс

### Подравнено съхранение

Стартовият адрес на `AlignedBuf` е подравнен по `ALIGN_4K` (4096 байта), структурата заема 24 байта и е пригодена за директно четене и записване; тя изключително притежава цялото разпределение, може да се премества между нишки, но не споделя записваемите байтове.

- `try_with_cap` / `with_cap`: разпределя `cap` байта, видимата дължина е нула; когато разположението не може да бъде представено, първото връща `BufError::CapOverflow`, второто директно паникьосва.
- `with_zeroed`: разпределя `cap` байта и ги нулира, видимата дължина е равна на капацитета.
- `from_slice`: разпределя и копира `src`, видимата дължина е равна на дължината на секцията.
- `cap` / `len` / `is_empty`: капацитет, видима дължина и проверка за празнота.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: адрес на първия байт и видимият предфикс.
- `clear` / `truncate` / `set_len`: скриване на всички байтове, отрязване, коригиране на видимата дължина; `set_len` е `unsafe`, при надхвърляне на капацитета се отрязва до капацитета.
- `hint_hugepage`: иска от ядрото да поддържа това разпределение с големи страници, `false` означава неподдържано, отхвърлено или няма байтове за подсказка.

Празната стойност използва висящ посочвател с адрес `ALIGN_4K`, нулева дължина на секцията остава валидна; `Deref`, `AsRef` и `AsMut` всички посочват към видимия предфикс. Жетонът `IoBuf` е адрес, капацитет и дължина, `IoBufMut` допълнително предава целия капацитет на ядрото.

### Компактни изгледи

`Slice<B>` съхранява `start..end` върху базовия буфер, двата отмества се съхраняват като `u32`, `Slice<Vec<u8>>` е точно 32 байта, повторното нарязване не изисква разпределение.

- `Slice::new` / `new_mut`: проверят обхвата съответно спрямо инициализирания предфикс и записвания капацитет; при излизане извън границите връща `BufError::SliceOutOfBound`, при крайно отмествание, което не побира в `u32`, връща `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: вземане или заема на собственика, последните двама излизат извън изгледа.
- `start` / `end` / `range`: абсолютните отмества на изгледа в базовия буфер.
- `sub_slice` / `sub_slice_mut` / `flatten`: продължително нарязване или сливане на два нива изгледи в едно.
- `IoBufExt::try_slice` / `slice`: нарязва изглед за всеки буфер само за четене, `slice` паникьосва при излизане извън границите.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: нарязва записваем изглед за всеки записваем буфер.

`Slice` реализира `IoBuf`, `IoBufMut` и `SetLen`: при разглобяване базовият адрес се премества към видимата начална точка, жетонът държи цялото разпределение, при възстановяване се пръзгражда същият изглед по жетона.

### Двусегментен вектор

`IoPair<A, B>` е двойка от два буфера, полетата са публични, с едно извикване се подават два сегмента.

- `new` / `into_inner`: опаковане и вземане на двата собственика.
- `IoVecBuf`: `vec_len` винаги е 2, `total_len` е сумата на двете инициализирани дължини, `into_raw_vec` пише максимум два елемента.
- `IoVecBufMut`: `total_cap` е сумата на двата капацитета, `into_raw_mut_vec` пише максимум два записваеми елемента, `set_vec_len` първо пълни първия сегмент, после разпределя втория.

След разглобяване на първия буфер пазачът първо държи жетона; при паник при разглобяване на втория пазачът възстановява първия – нито утека, нито двойно освобождаване.

### Локални собственици

`LocalBuf` и `LocalBufMut` принадлежат само на едно ядро, броителят на препратки е в `Cell<u32>`, типовете са отбелязани като нито `Send`, нито `Sync`.

`LocalBuf` има три режима на съхранение: зареждане, не надвишаващо 23 байта (`INLINE_CAP`), се съхранява непосредствено в стойността; статичното зареждане се заема през `&'static [u8]`; по-големите зареждания се поставят в споделен блок. Споделеният блок има два типа заглавка: обикновеният блок поставя 16-байтовия `RcShared` и зареждането в едно и също разпределение, а откъснатата заглавка `DetachedShared` се разпределя отделно и сочи към блок с точен размер. Единствено `LocalBuf` реализира `Clone`: вътрешното зареждане се копира байт по байт, статичното зареждане се споделя, споделеният блок се увеличава с едно.

- `new` / `from_static`: празната стойност не разпределя, статичното натоварване не се копира.
- `copy_from_slice`: копира зареждането във вътрешната стойност или в обикновен споделен блок.
- `from_vec`: зареждане, не надвишаващо `INLINE_CAP`, се копира вътрешно; по-големите зареждания поемат директно струпното разпределение на `Vec`, без копиране и без повторно разпределяне; празният вектор се обработва като обикновено копиране и се освобождава сам.
- `len` / `is_empty` / `as_slice`: видимите байтове.
- `slice`: вътрешното натоварване се копира в нова вътрешна стойност; статичните и споделените блокове се споделят с нулево копиране, споделеният блок първо се увеличава с едно, после посочвателят се премества напред.
- `split_to` / `split_off`: разделя видимите байтове на две на посочената позиция, споделеният блок само увеличава препратката и премества посочвателя, вътрешното натоварване се копира на място.
- `try_into_mut`: успешен е само когато зареждането е обикновен споделен блок или блок с откъсната заглавка и `ref_cnt == 1`; вътрешното, статичното, блокът с други собственици, както и пуловият блок се връщат непроменени. Блокът с откъсната заглавка едновременно се отделя от заглавката си и се възстановява като писаем буфер без заглавка според първоначалния базов адрес и капацитет. При успех, ако `len > 0`, от `ptr` до края на блока е писаем; при `len == 0` префиксът се освобождава директно.

`IoBuf::into_raw` на `LocalBuf` първо повдига непразното вътрешно натоварване в споделен блок, премахването на жетона не прави адреса, предаден на ядрото, невалиден; празното вътрешно връща висящ адрес с нулева дължина. Жетонът `LocalRaw` пълно държи оригиналната стойност, `from_raw` директно я взема.

`LocalBufMut` няма вътрешен път и не реализира `Clone`: `with_cap` при `cap > 0` разпределя директно блок без заглавка с точно `cap` байта, без каквато и да е заглавка, така че заявка от 4 KiB попада точно в 4 KiB размерния клас на разпределителя; при `cap == 0` не разпределя, подобно на `new`. Ексклюзивният деструктор освобождава блога директно.

- `len` / `cap` / `is_empty` / `remaining_mut`: видима дължина, капацитет, проверка за празнота и останалото записваемо.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: четене и записване на видимите байтове и коригиране на дължината, `set_len` е `unsafe`.
- `clear`: скрива всички байтове и, ако е единственият собственик, добавя освободения префикс в началото на блока към капацитета; блокът с откъсната заглавка едновременно се отделя от заглавката си и се възстановява в състояние без заглавка.
- `reserve`: при достатъчен остатъчен капацитет не разпределя; ако е единствен собственик и целият блок стига, премества префикса в началото на блока и го освобождава; в противен случай разпределя нов блок без заглавка, капацитетът е максимум от `len + additional`, `GROW_MIN` (64) и двучисеният стар капацитет, после копира префикса.
- `put_slice` / `put_u8`: първо осигурява място, после приполага.
- `split_to_frozen` / `freeze`: замразява първите `at` байта или целия сегмент като само-за-четене `LocalBuf`, споделийки същия блок с променливата стойност при не-пресичащи се диапазони; блокът без заглавка получава откъсната заглавка при първо споделяне; `freeze` за зареждане, не надвишаващо `INLINE_CAP`, преминава на вътрешно копиране и освобождава блога.

`LocalMutRaw` е жетонът, предаван на ядрото; `into_raw` на `LocalBufMut` предава видимия му предфикс, `into_raw_mut` предава целия капацитет.

### Пул от странични блокове

`SizeClass` е пет класа размери на блокове, `CLASS_CNT` е 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` съответно 1, 2, 4, 16 и 64 KB.
- `block_per_arena`: първите три класа имат 64 блока на странична арена, `K16` – 32 блока, `K64` – 16 блока.
- `arena_byte_len`: размер на блока, умножен по броя, винаги цяло кратно на 4 KB.
- `for_size`: най-малкият клас, който побира дадения размер, нула или повече от 64 KB връщат `None`.

`PoolCfg` описва стратегията за възстановяване, `new` по подразбиране не задържа странични арени, възстановяване след две последователни празни такта.

- `with_min_keep_arena` / `min_keep_arena`: минималният брой странични арени, които да се задържат при празен всеки клас.
- `with_idle_tick_min` / `idle_tick_min`: колко последователни празни такта са необходими преди да се позволи възстановяване.

`BufPool` в едноядрен режим задържа пет ниво странични блок-зони, всяка от които се мапва директно от ядрото; състоянието на блоковете се запазва в `u64` битова маска: битове за наличност на първите 64 странични блок-зони са вътрешно в кофата, по-големият брой — в допълнителна битова маска. Разпределянето и връщането са вътрешни горещи пътеки; при връщане се пише бит за наличност само когато странична блок-зона преминава от напълно зает към имащ свободни блокове, в останалите случаи битовата маска не се докосва. Състоянието на кофата е в `UnsafeCell`, всяка операция взима еднократно ексклюзивно заеждане в рамките на същото обаждане и го приключва веднага — нито възниква конфликт на заеждане, нито се плаща за проверка в `RefCell`; `handle_cnt` е първото поле на структурата, споделийки първата кешова редка със броенето на `Rc` и горещото поле на първата кофа, пътят на връщане първо го чете, после решава дали да докосне състоянието на свободни.

- `new` / `with_cfg` / `cfg`: създаване на пул и четене или задаване на стратегия.
- `alloc` / `alloc_for`: отдава блок от посочения клас или най-малкия, който побира размера, второто връща `None` за нула и прекомерно големи размери.
- `trim_idle_rss`: приема монотонно наносекундно четене, оценява високото ниво чрез експоненциално средно с целочислени тегла, размапират свободни странични арени или изхвърлят постоянни страници на място, връща броя на възстановеното.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: активни блокове, мапирани странични арени и брой мапирани байтове.
- Конирането само увеличава броителя на ручките; при освобождаване на последната ручка напълно свободните арени се размапират веднага, натоварените се освобождават сами при връщане на последния блок.
- Реализира `ReclaimHook`, `on_reclaim` препраща към `trim_idle_rss`.

`PooledBuf` е отдаден записваем блок, декомпозицията, замразяването или освобождаването на жетона връщат блока в страничната арена.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: видима дължина, размер на блока, клас и коригиране на дължината.
- `as_slice` / `as_mut_slice` / `set_len`: видимите байтове и `unsafe` коригиране на дължината.
- `freeze`: замразява видимите байтове в `LocalBuf`, главата се заменя с блокова глава с персонален обратен извик за освобождаване; дори при освобождаване на всички ручки на пула, при декомпозиция на последния изглед блокът се връща в правилната странична арена, празната стойност се връща директно.
- Реализира `IoBuf`, `IoBufMut` и `SetLen`; жетонът `PooledRaw` държи целия блок.

### Комбинатори

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` и `WriteAtRentExt` се реализират автоматично за всички съответни потоци, връщат роден `impl Future`, без опаковане в Box.

- `read_exact`: пълни `0..buf_cap()`; първият път предава буфера директно на потока, без `Slice`, връща веднага при пълно четене, само частично четене или `Interrupted` влизат в цикъл за продължение; нулев капацитет връща успех директно, над `u32::MAX` се отхвърля преди предаване; ранният край на източника дава `UnexpectedEof`, потока, намаляващ буфера, дава `InvalidData`.
- `write_all`: писа целия инициализиран префикс; първият път също предава буфера директно, връща при едно цяло писане; получателят, не приел нито един байт, дава `WriteZero`.
- `write_vec_all`: записва целия вектор според `total_len`, след частичен запис вътрешният курсор скрива приетите байтове, следващата итерация продължава от правилната позиция.
- `read_exact_at`: с `&self` последователно четене на посочена позиция от `off`, отместването се измества напред с прогреса; при събиране на отместванията над `u64` – `BufError::OffsetOverflow`.
- `write_all_at`: с `&mut self` изключително записване на посочена позиция, предотвратява разминаване на записванията на същата ручка.

При грешка във всяка от методите буферът се връща заедно с грешката.

### Управлявано копиране

`copy_managed` и `copy_managed_pooled` записват в изходния край всеки прозорец, който управляваният четец отдава; прозорецът първо се копира в междинна памет, после `consume` го изважда от употреба, и едва тогава се подава за записване, така че изходният край не заема цикличния буфер на четеца.

- `copy_managed`: първият кръг разпределя фиксиран 64 KB блок без заглавка `LocalBufMut` като междинен буфер, след което всяка следваща итерация извиква `clear` и `put_slice`.
- `copy_managed_pooled`: първата итерация взима от пула най-малкия блок, който побира размера на прозореца, при увеличаване на прозореца се катери най-много до `K64`, над всички класове – `InvalidInput`; междинният блок идва от пула, при неуспех или отмяна се връща директно.
- И двете връщат общия брой байтове, приети от изходния край, превишаване на `u64` – `InvalidData`.

Разликата е само в източника на междинната памет: първият създава собствен купчинен блок, вторият повтаря блок от пула.

### Незадължителни байтни обвивки

При активиране на опционалната зависимост `bytes`, `ByteBuf` опакова неизменяеми `Bytes`, `ByteBufMut` опакова `BytesMut`, и двата са `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, с двунаправено преобразуване към `Bytes`; реализира `IoBuf`, жетонът е самият `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; реализира `IoBuf`, `IoBufMut` и `SetLen`, записваният адрес покрива целия капацитет.

### Грешки

`BufError` има трима варианта – `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` и `OffsetOverflow { off, delta }`, при преобразуване към `io::Error` всички се мапират към `InvalidInput`.
