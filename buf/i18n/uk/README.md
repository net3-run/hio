[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

Базовий шар буферів рантайму hio: забезпечує вирівнане сховище, компактні вигляди, неатомарні локальні власники, пул блоків сторінок із вирівнюванням за сторінками та комбінатори читання/запису без boxing.

Для викликів читання/запису із завершенням, доки ядро тримає буфер, userspace не може залишати ексклюзивний вказівник; після повернення буфер має бути переданий назад без змін. `hio_buf` закріплює ці обмеження на рівні типів: адреса стабільна протягом усього циклу життя, власність передається цілісно й відновлюється, а помилка чи скасування не призводять до витоку розподілу.

## Основні особливості

- Передача без алиасів: токен тримає всю власність на блок, під час використання ядром відсутні знесені посилання.
- Стабільна адреса: вбудоване навантаження перед передачею ядру піднімається у спільний блок, переміщення токена не робить вказівник ні до чого.
- Компактний вигляд: зміщення зберігаються у `u32`, повторне нарізання не вимагає розподілу.
- Неатомарний лічильник: у межах одного ядра кількість власників обслуговується звичайним цілим числом, без атомарних інструкцій.
- Пул із нульовим копіюванням: заморожування лише передає власність, блок повертається до пулу при звільненні останнього вигляду.
- Звільнення бездіяльних: за активним піковим рівнем визначається, роз'єднати маппінг чи викинути постійні сторінки на місці.
- Помилка не втрачає буфер: комбінатор повертає помилку разом із буфером.
- Опційний `bytes`: обгортки над `Bytes` та `BytesMut`.

## Структура файлів

- `src/lib.rs`: експорт модулів, усі публічні типи імпортується з кореня crate.
- `src/error.rs`: `BufError` та конверсія в `io::Error`.
- `src/sys.rs`: приватні системні виклики, підказка про великі сторінки, маппінг і звільнення блоків сторінок, викидання постійних сторінок.
- `src/raw.rs`: `IoPair`, а також `ByteBuf` і `ByteBufMut` при опційній залежності `bytes`.
- `src/aligned.rs`: `ALIGN_4K` та `AlignedBuf`.
- `src/slice.rs`: `Slice` та розширюючі трейти для нарізання з обох сторін читання/запису `IoBufExt`, `IoBufMutExt`.
- `src/local.rs`: `LocalBuf`, `LocalBufMut` та токени `LocalRaw`, `LocalMutRaw`.
- `src/pool.rs`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` та `CLASS_CNT`.
- `src/comb.rs`: чотири трейти комбінаторів, а також `copy_managed` та `copy_managed_pooled`.
- `examples/buf_basic.rs`: повна робоча демонстрація.

## Використання та інтерфейс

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

Повну робочу демонстрацію див. [examples/buf_basic.rs](../../examples/buf_basic.rs).

## Інтерфейс

### Вирівнане сховище

Початкова адреса `AlignedBuf` вирівняна за `ALIGN_4K` (4096 байтів), структура займає 24 байти та призначена для прямого читання/запису; вона має ексклюзивний розподіл на весь блок, може переміщуватися між потоками, але не ділить записувані байти.

- `try_with_cap` / `with_cap`: розподіляють `cap` байтів, видимая довжина дорівнює нулю; якщо розміщення неможливо представити, перший повертає `BufError::CapOverflow`, другий негайно панікує.
- `with_zeroed`: розподіляє `cap` байтів та ініціалізує нулями, видимая довжина дорівнює вмістності.
- `from_slice`: розподіляє та копіює `src`, видимая довжина дорівнює довжині розрізу.
- `cap` / `len` / `is_empty`: вмісткість, видимая довжина та перевірка порожньості.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: адреса першого байта та видимий префікс.
- `clear` / `truncate` / `set_len`: приховати всі байти, обірвати, змінити видиму довжину; `set_len` є `unsafe`, при перевищенні вмістності обрізає до вмістності.
- `hint_hugepage`: запит ядру використовувати великі сторінки для цього розподілу; `false` означає не підтримується, відхилено або немає байтів для підказки.

Порожнє значення використовує завислий вказівник з адресою `ALIGN_4K`, розріз нульової довжини залишається коректним; `Deref`, `AsRef` та `AsMut` усі вказують на видимий префікс. Токен `IoBuf` — це адреса, вмісткість та довжина, `IoBufMut` додатково передає ядру всю вмісткість.

### Компактні вигляди

`Slice<B>` зберігає `start..end` над базовим буфером, два зміщення стискаються до `u32`, `Slice<Vec<u8>>` точно 32 байти, повторне нарізання не розподіляє.

- `Slice::new` / `new_mut`: перевіряють діапазон відповідно до ініціалізованого префіксу та записуваної вмістності; вихід за межі повертає `BufError::SliceOutOfBound`, кінцеве зміщення, що не вкладається в `u32`, повертає `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: повертають або запозичують власника, останні два виходять за межі вигляду.
- `start` / `end` / `range`: абсолютні зміщення вигляду в базовому буфері.
- `sub_slice` / `sub_slice_mut` / `flatten`: подальше нарізання або злиття двох рівнів виглядів в один.
- `IoBufExt::try_slice` / `slice`: вирізають вигляд з кожного буфера лише для читання, `slice` при виході за межі панікує.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: вирізають записуваний вигляд з кожного буфера для запису.

`Slice` реалізує `IoBuf`, `IoBufMut` та `SetLen`: при розборі базову адресу зміщують до початку видимості, токен тримає весь розподіл, відновлення за токеном відтворює той самий вигляд.

### Двосегментний вектор

`IoPair<A, B>` — пара з двох буферів, поля відкриті, один виклик дозволяє відправити обидва сегменти.

- `new` / `into_inner`: обгортка та повернення двох власників.
- `IoVecBuf`: `vec_len` завжди 2, `total_len` — сума двох ініціалізованих довжин, `into_raw_vec` записує не більше двох записів.
- `IoVecBufMut`: `total_cap` — сума двох вмістностей, `into_raw_mut_vec` записує не більше двох записуваних записів, `set_vec_len` спочатку заповнює перший сегмент, потім розподіляє другий.

Після розбору першого буфера токен тримає вард, при паніці розбору другого вард відновлює перший — ні витоку, ні подвійного звільнення.

### Локальні власники

`LocalBuf` та `LocalBufMut` належать лише одному ядру, лічильник посилань зберігається у `Cell<u32>`, типи позначені як не `Send` і не `Sync`.

`LocalBuf` має три способи зберігання：навантаження, що не перевищують 23 байтів (`INLINE_CAP`), розміщуються безпосередньо у значенні；статичне навантаження запозичує `&'static [u8]`；більші навантаження розміщуються в спільному блоці。У спільного блоку є два типи заголовків：звичайний блок зберігає 16 байтів `RcShared` разом із навантаженням в одній розгортці，а відокремлений заголовок `DetachedShared` розгортається окремо，вказуючи на нетиповий блок точно обраного розміру。Лише `LocalBuf` реалізує `Clone`：вбудоване навантаження копіюється побайтово，статичне — спільне，спільний блок — збільшення відліку。

- `new` / `from_static`: порожнє значення не розподіляє, статичне навантаження не копіюється.
- `copy_from_slice`：копіює навантаження у вбудоване значення або звичайний спільний блок。
- `from_vec`：навантаження, що не перевищує `INLINE_CAP`, копіюється вбудовано；більші навантаження безпосередньо приймають у власність розгортку в кучі `Vec`, без копіювання й повторного розгортання；порожній вектор обробляється як звичайне копіювання та самостійно звільняється。
- `len` / `is_empty` / `as_slice`: видимі байти.
- `slice`: вбудоване навантаження копіюється у нове вбудоване значення; статичне та спільний блок діляться без копіювання, спільний блок збільшує лічильник і зміщує вказівник.
- `split_to` / `split_off`: ділять видимі байти на дві частини за вказаним розділенням, спільний блок лише збільшує посилання та рухає вказівник, вбудоване навантаження копіюється на місці.
- `try_into_mut`：успішно завершується лише тоді, коли навантаження — звичайний спільний блок або відокремлений заголовок і `ref_cnt == 1`；вбудовані, статичні, ті, що ще мають інших власників, а також пулові блоки повертаються без змін。Відокремлений блок одночасно від'єднує заголовок і відновлюється у беззаголовний писанний буфер за початковою базовою адресою та ємністю。При успіху, якщо `len > 0`, писання можливе від `ptr` до кінця блоку；якщо `len == 0`, префікс одразу звільняється。

`IoBuf::into_raw` для `LocalBuf` спочатку піднімає не порожнє вбудоване навантаження у спільний блок, переміщення токена не робить адресу, передану ядру, ні до чого; порожнє вбудоване повертає завислу адресу з нульовою довжиною. Токен `LocalRaw` повністю тримає вихідне значення, `from_raw` повертає його безпосередньо.

`LocalBufMut` не має вбудованого шляху та не реалізує `Clone`：`with_cap` при `cap > 0` одразу розгортає точно `cap` байтів беззаголовного нетипового блоку без жодного заголовка，тож запит у 4 KiB точно влучає у розмірний клас 4 KiB алокатора；`cap == 0` — як і `new` — нічого не розгортає。Ексклюзивний деструктор безпосередньо звільняє нетиповий блок。

- `len` / `cap` / `is_empty` / `remaining_mut`: видимая довжина, вмісткість, перевірка порожньості та залишок для запису.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: читання/запис видимих байтів та зміна довжини, `set_len` є `unsafe`.
- `clear`：приховує всі байти та, якщо це єдиний власник, повертає звільнений префікс на початку блоку до ємності；відокремлений блок одночасно від'єднує заголовок і відновлюється у беззаголовний стан。
- `reserve`：якщо вільної ємності вистачає, не розгортає；якщо єдиний власник і весь блок вистачає, переміщує префікс на початок блоку та перепідкріплює його；інакше розгортає новий нетиповий блок із ємністю, що є максимумом `len + additional`, `GROW_MIN` (64) та подвійної старої ємності, після чого копіює префікс。
- `put_slice` / `put_u8`: спочатку забезпечує місце, потім додає.
- `split_to_frozen` / `freeze`：заморожує перші `at` байти або весь сегмент у нечитаний `LocalBuf`, який ділить той самий блок із мутативним значенням, і діапазони не перекриваються；беззаголовний блок при першому спільному використанні отримує відокремлений заголовок, а `freeze` для навантаження, що не перевищує `INLINE_CAP`, копіює вбудовано та звільняє нетиповий блок。

`LocalMutRaw` — токен, що передається ядру; `into_raw` для `LocalBufMut` передає видимий префікс, `into_raw_mut` передає всю вмісткість.

### Пул блоків сторінок

`SizeClass` — п'ять рівнів розмірів блоків, `CLASS_CNT` дорівнює 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` відповідно 1, 2, 4, 16 та 64 КБ.
- `block_per_arena`: для перших трьох рівнів 64 блоки на арену сторінок, для `K16` — 32, для `K64` — 16.
- `arena_byte_len`: розмір блоку на кількість блоків, завжди кратне 4 КБ.
- `for_size`: найменший рівень, що вміщує даний розмір; нуль або більше 64 КБ повертає `None`.

`PoolCfg` описує стратегію звільнення, `new` за замовчуванням не утримує арени сторінок, звільняє лише після двох послідовних бездіяльних тактів.

- `with_min_keep_arena` / `min_keep_arena`: мінімальна кількість арен сторінок, що утримуються для кожного рівня в стані бездіяльності.
- `with_idle_tick_min` / `idle_tick_min`: кількість послідовних бездіяльних тактів, після яких дозволяється звільнення.

`BufPool` у однокеровинному контексті утримує п'ять рівнів сторінок-блоків，кожен рівень безпосередньо мапиться з ядра，а стан блоків стискається у `u64`-бітову маску：доступні біти перших 64 рівнів вбудовані в відсік，решта — у додаткову бітову маску。Розгортання та повернення — вбудовані гарячі шляхи；при поверненні доступний біт записується лише тоді, коли рівень переходить із повністю зайнятого у стан із вільним блоком，інакше бітова маска не чіпається。Стан відсіку розміщений в `UnsafeCell`，кожна операція бере ексклюзивне запозичення лише в межах того самого виклику та одразу закриває його — не виникає конфлікту запозичень і немає виконаних перевірок `RefCell`；`handle_cnt` розміщено першим полем структури，спільно з лічильником `Rc` та гарячим полем першого відсіку вони ділять першу кеш-рядок，шлях повернення спершу читає його，а потім визначає, чи торкатися стану вільних блоків。

- `new` / `with_cfg` / `cfg`: створення пулу та читання або встановлення конфігурації.
- `alloc` / `alloc_for`: запозичення блоку вказаного рівня або найменшого рівня, що вміщує заданий розмір; друге для нуля та надвеликих розмірів повертає `None`.
- `trim_idle_rss`: приймає монотонне наносекундне читання, оцінює піковий рівень за допомогою цілочисельного експоненціально зваженого ковзного середнього, роз'єднує маппінг бездіяльних арен сторінок або викидає постійні сторінки на місці, повертає кількість звільненого.
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: активні блоки, мапнуті арени сторінок та кількість мапуваних байтів.
- Клонування лише збільшує лічильник дескрипторів; при звільненні останнього дескриптора повністю бездіяльні арени сторінок негайно роз'єднуються, зайняті арени звільняються самостійно при поверненні останнього блоку.
- Реалізує `ReclaimHook`, `on_reclaim` передає у `trim_idle_rss`.

`PooledBuf` — запозичений записуваний блок, знищення, заморожування або звільнення токена повертають блок до арени сторінок.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: видимая довжина, розмір блоку, рівень та зміна довжини.
- `as_slice` / `as_mut_slice` / `set_len`: видимі байти та `unsafe` зміна довжини.
- `freeze`: заморожує видимі байти у `LocalBuf`, заголовок заміняється на заголовок блоку з власним зворотним дзвінком звільнення; навіть після звільнення всіх дескрипторів пулу, знищення останнього вигляду повертає блок до правильної арени сторінок, порожнє значення повертається безпосередньо.
- Реалізує `IoBuf`, `IoBufMut` та `SetLen`; токен `PooledRaw` тримає весь блок.

### Комбінатори

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` та `WriteAtRentExt` автоматично реалізовані для всіх відповідних потоків, повертають нативний `impl Future`, без boxing.

- `read_exact`：заповнює `0..buf_cap()`；у першому проході буфер безпосередньо передається потоку, без обгортки `Slice`, і повертається одразу після заповнення；лише часткове читання або `Interrupted` переходять у цикл продовження；нульова ємність одразу успішна，перевищення `u32::MAX` відхиляється перед передачею；передчасне закінчення джерела — `UnexpectedEof`，зменшення буфера потоком — `InvalidData`。
- `write_all`：записує весь ініціалізований префікс；у першому проході, як і тут, буфер безпосередньо передається, і повертається після одного запису；якщо отримувач не прийняв жодного байта — `WriteZero`。
- `write_vec_all`: записує весь вектор за `total_len`, після часткового запису внутрішній курсор приховує прийняті байти, наступний раунд продовжується з правильної позиції.
- `read_exact_at`: з `&self` послідовне адресне читання від `off`, зміщення просувається разом із прогресом; сума змінень, що перевищує `u64` — `BufError::OffsetOverflow`.
- `write_all_at`: з `&mut self` ексклюзивне адресне записування, запобігає переплетенню записів на тому самому дескрипторі.

При помилці будь-якого методу буфер повертається разом з помилкою.

### Кероємне копіювання

`copy_managed` та `copy_managed_pooled` записують у вивідне кожне запозичене вікно керованого читача: вікно спочатку копіюється у буфер тимчасового сховища, потім `consume` виводить його з обігу, і лише після цього відбувається записування, тому вивідне не запозичує кільцевий буфер читача.

- `copy_managed`：у першому прогоні розгортає беззаголовний `LocalBufMut` на 64 KB для тимчасового зберігання，після чого кожен наступний прогон виконує `clear` і `put_slice`。
- `copy_managed_pooled`: перший раунд бере з пулу найменший блок, що вміщує розмір вікна, при збільшенні вікна максимум до `K64`, перевищення всіх рівнів — `InvalidInput`; блок тимчасового сховища походить з пулу, при помилці чи скасуванні повертається одразу.
- Обидва повертають загальну кількість байтів, прийнятих вивідним; перевищення лічильника `u64` — `InvalidData`.

Відмінність лише у джерелі тимчасового сховища: перший створює власний блок кучі, другий повторно використовує блоки пулу.

### Опційні дескриптори байтів

При увімкненій опційній залежності `bytes`, `ByteBuf` обгортає незмінюваний `Bytes`, `ByteBufMut` обгортає `BytesMut`, обидва мають `#[repr(transparent)]`.

- `ByteBuf`: `new`, `into_inner`, `as_inner`, а також двостороння конверсія з `Bytes`; реалізує `IoBuf`, токен — це `Bytes`.
- `ByteBufMut`: `new`, `with_cap`, `into_inner`, `as_inner`, `as_inner_mut`, `freeze`; реалізує `IoBuf`, `IoBufMut` та `SetLen`, записувана адреса охоплює всю вмісткість.

### Помилки

`BufError` має три варіанти: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` та `OffsetOverflow { off, delta }`; при конверсії в `io::Error` усі мапуються у `InvalidInput`.
