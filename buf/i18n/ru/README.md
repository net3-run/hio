[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Базовый слой буферов рантайма hio: предоставляет для одноядерного event-цикла выровненное хранилище, компактные представления, неатомарный локальный владелец, выровненный по страницам пул страничных блоков и комбинаторы чтения/записи без boxing.

Завершающиеся вызовы чтения/записи: пока ядро держит буфер, в пользовательском режиме нельзя оставлять эксклюзивный указатель, а после возврата буфер сдаётся обратно без изменений. `hio_buf` закрепляет эти ограничения в типах: адрес стабилен на протяжении жизненного цикла, владение передаётся целиком и воссоздаётся, ни ошибка, ни отмена не приводят к утечке.

## Ключевые особенности

- Пердача без алиасов: токен держит целое владение блоком, в течение использования ядром отсутствуют висячие ссылки.
- Стабильность адреса: встроенная полезная нагрузка поднимается в общий блок до передачи ядру, перенос токена не инвалидирует указатель.
- Компактные представления: смещения хранятся в `u32`, повторное разрезание не требует аллокации.
- Неатомарный счётчик: в пределах одного ядра число владельцев поддерживается обычным целым, без атомарных инструкций.
- Пулы без копирования: заморозка лишь передаёт владение, блок возвращается в пул при освобождении последнего представления.
- Освобождение неиспользуемых: по активному максимуму (high-water mark) определяется, размаппировать или оставить резидентные страницы на месте.
- При сбое буфер не теряется: комбинатор возвращает ошибку вместе с буфером.
- Необязательный `bytes`: обёртки над `Bytes` и `BytesMut`.

## Структура файлов

- `src/lib.rs`: экспорт модулей, все публичные типы импортируются из корня crate.
- `src/error.rs`: `BufError` и конвертация в `io::Error`.
- `src/sys.rs`: приватные системные вызовы, подсказки о больших страницах, маппинг и освобождение страничных блоков, удаление резидентных страниц.
- `src/raw.rs`: `IoPair`, а также `ByteBuf` и `ByteBufMut` при необязательной зависимости `bytes`.
- `src/aligned.rs`: `ALIGN_4K` и `AlignedBuf`.
- `src/slice.rs`: `Slice` и трейты-расширения для нарезки на обеих сторонах (чтение/запись) — `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` и токены `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` и `CLASS_CNT`.
- `src/comb.rs`: четыре трейта-комбинатора, а также `copy_managed` и `copy_managed_pooled`.
- `examples/buf_basic.rs`: полный выполнимый пример.

## Использование и интерфейс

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

Полный выполнимый пример — [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Интерфейс

### Выровненное хранилище

Стартовый адрес `AlignedBuf` выровнен по `ALIGN_4K` (4096 байт), структура занимает 24 байта и готова к прямому чтению/записи; она эксклюзивно владеет всей аллокацией, можно перемещать между потоками, но не разделяет записываемые байты.

- `try_with_cap` / `with_cap`: выделяет `cap` байт, видимая длина равна нулю; при невозможности представления в layout первый возвращает `BufError::CapOverflow`, второй паникует.
- `with_zeroed`: выделяет `cap` байт и инициализирует нулями, видимая длина равна вместимости.
- `from_slice`: выделяет и копирует `src`, видимая длина равна длине среза.
- `cap` / `len` / `is_empty`: вместимость, видимая длина и проверка на пустоту.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: адрес первого байта и видимый префикс.
- `clear` / `truncate` / `set_len`: скрыть все байты, усечь, изменить видимую длину; `set_len` — `unsafe`, при превышении вместимости усекает до вместимости.
- `hint_hugepage`: просит ядро поддержать эту аллокацию большими страницами; `false` означает, что не поддерживается, отклонено или нет байтов для подсказки.

Пустое значение использует висящий указатель с адресом `ALIGN_4K`, срез нулевой длины остаётся легитимным; `Deref`, `AsRef` и `AsMut` указывают на видимый префикс. Токен `IoBuf` — это адрес, вместимость и длина; `IoBufMut` дополнительно передаёт ядру всю вместимость.

### Компактные представления

`Slice<B>` хранит `start..end` поверх нижележащего буфера, оба смещения ужимаются в `u32`, `Slice<Vec<u8>>` занимает ровно 32 байта, повторное разрезание не требует аллокации.

- `Slice::new` / `new_mut`: проверяют диапазон по инициализированному префиксу и записываемой вместимости соответственно; выход за границы возвращает `BufError::SliceOutOfBound`, хвостовое смещение, не помещающееся в `u32`, возвращает `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: вернуть или занять владельца; последние два выходят из представления.
- `start` / `end` / `range`: абсолютные смещения представления в нижележащем буфере.
- `sub_slice` / `sub_slice_mut` / `flatten`: продолжить разрезание или слить два уровня представлений в один.
- `IoBufExt::try_slice` / `slice`: нарезает представление для каждого буфера только для чтения, `slice` паникует при выходе за границы.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: нарезает представление с записью для каждого записываемого буфера.

`Slice` реализует `IoBuf`, `IoBufMut` и `SetLen`: при разборе нижележащий адрес сдвигается к видимой стартовой точке, токен держит всю аллокацию, при восстановлении из токена воссоздаётся то же представление.

### Двухсегментный вектор

`IoPair<A, B>` — пара из двух буферов, поля публичные, один вызов отправляет оба сегмента.

- `new` / `into_inner`: обернуть и вернуть двух владельцев.
- `IoVecBuf`: `vec_len` всегда 2, `total_len` — сумма инициализированных длин, `into_raw_vec` записывает не более двух элементов.
- `IoVecBufMut`: `total_cap` — сумма вместимостей, `into_raw_mut_vec` записывает не более двух записываемых элементов, `set_vec_len` сначала заполняет первый сегмент, затем выделяет второй.

После разбора первого буфера токен сначала берёт на себя guard; при панике разбора второго guard восстанавливает первый — ни утечки, ни двойного освобождения.

### Локальный владелец

`LocalBuf` и `LocalBufMut` принадлежат одному ядру, счётчик ссылок хранится в `Cell<u32>`, типы помечены как не `Send` и не `Sync`.

У `LocalBuf` есть три способа хранения: полезная нагрузка размером не более 23 байт (`INLINE_CAP`) размещается внутри значения; статическая полезная нагрузка заимствует `&'static [u8]`; более крупная полезная нагрузка помещается в общий блок. У общих блоков есть два типа заголовков: в обычном блоке 16-байтовый `RcShared` и полезная нагрузка размещаются в одной области памяти, а отдельный заголовок `DetachedShared` выделяется отдельно и указывает на сырой блок точного размера. `Clone` реализован только для `LocalBuf`: встроенная полезная нагрузка копируется побайтово, статическая используется совместно, а счётчик ссылок общего блока увеличивается на единицу.

- `new` / `from_static`: пустое значение не выделяет память, статическая нагрузка не копируется.
- `copy_from_slice`: копирует полезную нагрузку во встроенное значение или обычный общий блок.
- `from_vec`: полезная нагрузка размером не более `INLINE_CAP` копируется во встроенное значение; для более крупной полезной нагрузки напрямую принимается владение кучевым выделением `Vec`, без копирования и повторного выделения; пустой вектор обрабатывается как при обычном копировании, после чего освобождается.
- `len` / `is_empty` / `as_slice`: видимые байты.
- `slice`: встроенная нагрузка копируется в новое встроенное значение; статическая и общий блок делятся без копирования, общий блок сначала инкрементируется, затем указатель сдвигается.
- `split_to` / `split_off`: разбивает видимые байты в указанной точке; общий блок лишь инкрементирует ссылку и сдвигает указатель, встроенная нагрузка копируется на месте.
- `try_into_mut`: успех возможен только тогда, когда полезная нагрузка находится в обычном общем блоке или блоке с отдельным заголовком и `ref_cnt == 1`; во встроенном и статическом случаях, при наличии других владельцев, а также для блоков из пула исходное значение возвращается без изменений. У блока с отдельным заголовком заголовок одновременно отсоединяется, а по исходному базовому адресу и ёмкости восстанавливается доступный для записи буфер без заголовка. При успехе и `len > 0` для записи доступна вся область от `ptr` до конца блока, а при `len == 0` префикс сразу высвобождается.

`IoBuf::into_raw` для `LocalBuf`: ненулевая встроенная нагрузка сначала поднимается в общий блок, перенос токена не инвалидирует адрес, переданный ядру; пустая встроенная возвращает висящий адрес нулевой длины. Токен `LocalRaw` полностью хранит исходное значение, `from_raw` возвращает его непосредственно.

У `LocalBufMut` нет встроенного пути, и он не реализует `Clone`: при `cap > 0` `with_cap` напрямую выделяет сырой блок без заголовка размером ровно `cap` байт, не добавляя никакого заголовка, поэтому запрос на 4 КиБ точно попадает в класс размеров 4 КиБ у распределителя памяти; при `cap == 0`, как и `new`, память не выделяется. Деструктор при единоличном владении напрямую освобождает сырой блок.

- `len` / `cap` / `is_empty` / `remaining_mut`: видимая длина, вместимость, проверка на пустоту и оставшееся записываемое.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: чтение/запись видимых байтов и изменение длины, `set_len` — `unsafe`.
- `clear`: скрывает все байты и, если значение является единственным владельцем, возвращает освободившийся префикс в начале блока в ёмкость; у блока с отдельным заголовком заголовок одновременно отсоединяется, и блок возвращается в состояние без заголовка.
- `reserve`: если оставшейся ёмкости достаточно, память не выделяется; если значение является единственным владельцем и весь блок достаточно велик, префикс переносится обратно в начало блока, а освободившийся префикс высвобождается; иначе выделяется новый сырой блок, ёмкость которого равна максимуму из `len + additional`, `GROW_MIN` (64) и удвоенной старой ёмкости, после чего префикс копируется.
- `put_slice` / `put_u8`: сначала гарантирует место, затем дописывает.
- `split_to_frozen` / `freeze`: превращают первые `at` байт или весь сегмент в `LocalBuf`, доступный только для чтения, который использует тот же блок, что и изменяемое значение, при этом диапазоны не перекрываются; при первом совместном использовании блока без заголовка добавляется отдельный заголовок, а `freeze` для полезной нагрузки размером не более `INLINE_CAP` вместо этого копирует её во встроенное значение и освобождает сырой блок.

`LocalMutRaw` — токен, передаваемый ядру; `into_raw` у `LocalBufMut` отдаёт видимый префикс, `into_raw_mut` — всю вместимость.

### Пул страничных блоков

`SizeClass` — пять классов размеров блоков, `CLASS_CNT` равно 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` — 1, 2, 4, 16 и 64 КБ соответственно.
- `block_per_arena`: первые три класса — 64 блока на арену, `K16` — 32, `K64` — 16.
- `arena_byte_len`: размер блока × число блоков, всегда кратен 4 КБ.
- `for_size`: минимальный класс, вмещающий данный размер; ноль или свыше 64 КБ — `None`.

`PoolCfg` описывает стратегию освобождения; `new` по умолчанию не удерживает арены, освобождение разрешается после двух последовательных idle-тактов.

- `with_min_keep_arena` / `min_keep_arena`: минимальное число арен, удерживаемых на каждый класс при idle.
- `with_idle_tick_min` / `idle_tick_min`: сколько последовательных idle-тактов требуется до разрешения освобождения.

`BufPool` в пределах одного процессорного ядра содержит пять классов областей страничных блоков; каждая такая область напрямую отображается ядром ОС, а состояние блоков упаковывается в битовую карту `u64`: биты доступности первых 64 областей страничных блоков встроены непосредственно в корзину, а биты остальных областей размещаются в дополнительной битовой карте. Выделение и возврат блоков выполняются по встроенному горячему пути; при возврате бит доступности записывается только тогда, когда область страничных блоков из полностью заполненной переходит в состояние со свободным блоком, в остальных случаях битовая карта не затрагивается. Состояние корзины находится в `UnsafeCell`; каждая операция лишь один раз создаёт монопольное заимствование в пределах того же вызова и немедленно завершает его, что исключает конфликты заимствований и избавляет от затрат на проверки `RefCell` во время выполнения; `handle_cnt` размещён первым полем структуры и делит первую строку кэша со счётчиком `Rc` и горячими полями первой корзины, поэтому на пути возврата он считывается первым, после чего принимается решение, нужно ли обращаться к состоянию свободных блоков.

- `new` / `with_cfg` / `cfg`: создать пул и читать или задавать конфигурацию.
- `alloc` / `alloc_for`: выдаёт блок указанного класса или минимального класса, вмещающего размер; последний возвращает `None` для нуля и сверхкрупных размеров.
- `trim_idle_rss`: принимает монотонное значение в наносекундах, оценивает high-water mark через целочисленное экспоненциальное скользящее среднее, размаппировать idle-арены или оставить резидентные страницы на месте; возвращает число освобождённых.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: активные блоки, маппированные арены и число маппированных байтов.
- Клонирование лишь инкрементирует счётчик дескрипторов; при освобождении последнего дескриптора полностью свободные арены размаппируются немедленно, загруженные арены освобождаются при возврате последнего блока.
- Реализует `ReclaimHook`, `on_reclaim` пересылает в `trim_idle_rss`.

`PooledBuf` — выданный записываемый блок; деструкция, заморозка или освобождение токена возвращают блок в арену.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: видимая длина, размер блока, класс и изменение длины.
- `as_slice` / `as_mut_slice` / `set_len`: видимые байты и `unsafe` изменение длины.
- `freeze`: замораживает видимые байты в `LocalBuf`, заголовок заменяется на заголовок блока с кастомным колбэком освобождения; даже после освобождения всех дескрипторов пула, деструкция последнего представления возвращает блок в правильную арену, пустое значение возвращается сразу.
- Реализует `IoBuf`, `IoBufMut` и `SetLen`; токен `PooledRaw` держит весь блок.

### Комбинаторы

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` и `WriteAtRentExt` автоматически реализуются для всех соответствующих стримов, возвращают нативный `impl Future`, без boxing.

- `read_exact`: полностью заполняет диапазон `0..buf_cap()`; на первой итерации буфер напрямую передаётся потоку без обёртки `Slice`, и после заполнения происходит возврат, а в цикл дочитывания вход выполняется только при частичном чтении или `Interrupted`; нулевая ёмкость означает немедленный успех, ёмкость свыше `u32::MAX` отклоняется до передачи буфера; преждевременное завершение источника приводит к `UnexpectedEof`, а уменьшение буфера потоком — к `InvalidData`.
- `write_all`: записывает весь инициализированный префикс; на первой итерации буфер также напрямую передаётся получателю, и после полной записи за один раз происходит возврат; если получатель не принимает ни одного байта, возвращается `WriteZero`.
- `write_vec_all`: записывает весь вектор по `total_len`; после частичной записи внутренний курсор скрывает принятые байты, следующий цикл продолжается с правильной позиции.
- `read_exact_at`: последовательное позиционное чтение с `&self` от `off`, смещение смещается по мере прогресса; переполнение `u64` при сложении смещений — `BufError::OffsetOverflow`.
- `write_all_at`: эксклюзивное позиционное письмо с `&mut self`, предотвращает пересечение записей на одном дескрипторе.

При ошибке в любом методе буфер возвращается вместе с ошибкой.

### Управляемое копирование

`copy_managed` и `copy_managed_pooled` записывают каждое окно, выдаваемое управляемым читателем, в писатель: окно сначала копируется в стейдж, затем `consume` выводит его из обращения, и только потом передаётся на запись, поэтому писатель не заимствует кольцевой буфер читателя.

- `copy_managed`: на первой итерации выделяется промежуточный `LocalBufMut` без заголовка фиксированного размера 64 КБ, после чего на каждой итерации выполняются `clear`, а затем `put_slice`.
- `copy_managed_pooled`: первый раунд берёт из пула минимальный блок, вмещающий размер окна; при увеличении окна растёт до `K64`, превышение всех классов — `InvalidInput`; стейдж из пула, при ошибке или отмене возвращается сразу.
- Оба возвращают общее число байтов, принятых писателем; переполнение `u64` — `InvalidData`.

Единственное различие — источник стейджа: первый создаёт кучевый блок, второй переиспользует пуловый.

### Необязательные дескрипторы байтов

При включении необязательной зависимости `bytes`: `ByteBuf` обёртывает неизменяемые `Bytes`, `ByteBufMut` обёртывает `BytesMut`, оба — `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, двусторонняя конвертация с `Bytes`; реализует `IoBuf`, токен — сам `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; реализует `IoBuf`, `IoBufMut` и `SetLen`, записываемый адрес покрывает всю вместимость.

### Ошибки

`BufError` имеет три варианта: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` и `OffsetOverflow { off, delta }`; при конвертации в `io::Error` все три маппятся в `InvalidInput`.
