[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

Асинхронний шар файлової системи для hio.

Один запуск відкриття, пара позиційних передавань та набір вільних операторів покривають усі вимоги рушія зберігання до диска: читання й запис за зміщенням, три рівні персистентності, резервування місця, підказки кешування, створення каталогів, перейменування та перелічення.

У всьому інтерфейсі немає жодного умовного компілювання під операційну систему: одна й та сама виклика керує як симуляціями в пам'яті, так і бекендами kqueue, io_uring та IOCP.

Параметри відкриття прив'язуються до конкретного драйвера і безпосередньо повертають `File`. `File` реалізує риси позиційної оренди, тому загальні допоміжні функції не повинні вказувати конкретний тип драйвера.

`DirectBufWriter` збирає фрагменти довільної довжини в цілі сектори й записує їх у файл, відкритий у безбуферному режимі. `FileBufReader` та `FileBufWriter` кожен раз запозичують лише один блок із пулу буферів; якщо дескриптор тимчасово не використовується, він не затримує буфер.

`send_file` ініціалізує передавання ядром лише тоді, коли файл та сокет належать до одного драйвера; `send_file_fallback` забезпечує проміжну передачу через пул для бекендів без sendfile.

Усі параметри шляхів мають незалежні цикли життя. Локальний шлях із коротким циклом життя можна безпосередньо передати будь-якому оператору, не подовжуючи запозичення драйвера.

## Основні особливості

- Драйвер як контекст: `OpenOpt::new(driver)` запам'ятовує драйвер, `open` безпосередньо повертає `File`; `File` водночас реалізує `AsyncReadAtRent`, `AsyncWriteAtRent` та `AsDriverFile`; читання за зміщенням не просуває курсор, тому кілька читачів можуть спільно користуватися одним дескриптором.
- Три рівні синхронізації: `sync_data` прописує лише дані, `sync_barrier` прописує дані разом із метаданими, `sync_all` заходить за межі буфера запису пристрою (на macOS це `F_FULLFSYNC`).
- Автоматичне збирання секторів: `DirectBufWriter` зберігає внутрішній буфер, вирівняний за сектором; коли сектор заповнюється, його одразу прописується; під `flush` останній блок доповнюється згідно з `FlushMode` — нульовим заповненням або читанням вихідного сектора для збереження його кінцевих байтів. На гарячому шляху немає алігацій із кучі.
- Стрімкове читання й запис через пул: `FileBufReader` та `FileBufWriter` запозичують блоки з [BufPool](https://docs.rs/hio_buf) за потреби, повертають одразу після вичерпання; простойовий дескриптор не використовує пам'ять.
- Нульова копія без перехресних залежностей: `send_file` обмежується лише `SendFileDriver`, `AsDriverFile` та `AsDriverSock`, спочатку перевіряє, що файл і сокет походять від одного драйвера, а потім передає бекенду для запуску `sendfile`, `SPLICE` або `TransmitFile`; тому цей пакет не залежить від жодного пакета мережевих протоколів.
- Лінійне володіння дескриптором: `close` споживає дескриптор і чекає асинхронного закриття драйвером; деструктор через `file_drop` синхронно звільняє дескриптор у потоку виклику, без розподілу пам'яті, і без залежності від виконавця.

## Структура модулів

- `src/error.rs`: гілки `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch` для `FsError`, псевдонім `Result` та перетворення на `std::io::Error`.
- `src/opt.rs`: ланцюговий конструктор `OpenOpt`, що покриває читання й запис, створення, ексклюзивне створення, обрізку, дописування, безпосередній запис, обхід кешу та біти дозволів.
- `src/file.rs`: відкриття `File`, позиційні передавання, читання з заповненням і запис з вивільненням, синхронізація, обрізка, резервування, підказки, метадані та закриття.
- `src/op.rs`: вільні функції для читання й запису всього файлу та керування каталогами; приймають драйвер і шлях.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` та `FileBufWriter`.
- `src/send_file.rs`: `send_file` та `send_file_fallback`.
- `examples/fs_direct.rs`: повна демонстрація безбуферного запису фрагментів непарного розміру з наступним відчитуванням і перевіркою через пуловий читач.

## Приклад використання

Нижчий повний робочий приклад відповідає `examples/fs_direct.rs`:

```rust
//! Writes odd-sized chunks to an unbuffered file through the sector-aligned
//! writer, then reads them back through a pooled reader.
//!
//! The mock backend keeps the whole example in memory, so it runs everywhere
//! without touching a real descriptor. Every future is driven by the tiny loop
//! below, which needs no executor crate.

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// Sizes of the chunks handed to the writer, none of them sector aligned.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Directory the example writes into.
const DIR: &str = "/demo";

/// Drives `fut` to completion by polling it between loop steps.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // The mock refuses unbuffered opens until the backend claims support.
  driver.set_direct_supported(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Chunks of any length, streamed into whole sectors.
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // Trims the zero padding of the last sector back to the logical length.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Reading back through one pooled block at a time returns exactly those bytes.
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## Інтерфейс

### Відкриття

Кожен метод `OpenOpt` споживає й повертає конструктор; `open` запозичує конструктор для виконання відкриття. `direct(true)` вимагає, щоб бекенд нативно уключив безбуферне передавання; якщо пристрій не може це виконати, відкриття одразу завершується помилкою, а не мовчки повертається до буфера сторінок, тож гілка деградації на стороні виклику завжди доступна.

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

`raw_opt` повертає базовий `hio_trait::OpenOpt`, `driver` повертає прив'язаний драйвер.

### Позиційні передавання та керування зберіганням

`File::read_at` та `write_at` ініціалізують по одній передачі й повертають фактичну кількість байтів і буфер. `read_exact_at` та `write_all_at` працюють у внутрішньому циклі, кожен раз передаючи лише ще необроблений фрагмент у вигляді перегляду того самого буфера, без копіювання байтів на всьому шляху.

`sync_data`, `sync_barrier`, `sync_all` відповідають трьом рівням персистентності; `set_len` обрізає або розширює, `allocate` резервує простір, не подовжуючи файл, `advise` повідомляє про режим доступу, `stat` читає метадані, `close` споживає дескриптор і чекає звільнення; деструктор через `file_drop` синхронно повертає, жодна з двох гілок не втрачає дескриптор.

`File::open` відкриває у режимі лише читання, `File::create` відкриває для запису з обрізкою, `File::from_raw` приймає дескриптор, уже відкритий бекендом.

### Запис секторів

`DirectBufWriter::new` використовує сектори 4 КБ; `with_sector` приймає будь-яке степеневе значення 2, не менше 4 КБ; некоректне значення повертає `FsError::InvalidSectorSize`.

`write` приймає зріз довільної довжини; коли сектор заповнюється, його одразу прописується; `flush` доповнює останній блок, після чого запис можна продовжити; `close` доповнює, за потреби обрізає до записаної довжини і закриває. Якщо запис зазнав помилки, сектор лишається у внутрішньому буфері — наступний `write` або `flush` спершу його повторить, тому виклику не потрібно надсилати дані заново.

`flush_mode` обирає спосіб доповнення: `FlushMode::ZeroPad` виконує лише нульове заповнення, `FlushMode::ReadModifyWrite` спочатку читає вихідний сектор, зберігаючи існуючі байти після логічного кінця. `sync_on_flush` змушує кожне прописування проходити крізь буфер запису пристрою. `exact_len` робить довжину файлу рівною логічній довжині запису; діє лише при нульовому заповненні — режим читання-модифікації-запису і призначений для збереження кінця сектора.

### Стрімкове читання й запис через пул

`FileBufReader::new` використовує блоки 64 КБ; `with_class` вказує `SizeClass`. `fill_buf` видає поточне вікно, `consume` повертає префікс, `read` та `read_exact` безпосередньо копіюють у зріз викликача. Щойно вікно вичерпується, буфер одразу повертається; `release_idle` повертає до пулу й невичерпане вікно, відступаючи зміщення файлу до непрочитаних байтів — наступне читання знову їх поверне.

Спосіб використання `FileBufWriter::new` та `with_class` ідентичний. `write_all` тимчасово зберігає байти у блоці пулу, коли блок заповнюється — його одразу подається; `flush` подає решту байтів і повертає буфер. Незавершене читання продовжується зі зупиненого зміщення, `Interrupted` повторно обробляється внутрішньо, блок буфера не запозичується знову.

Для файлів без буферизації використовуйте `DirectBufWriter`: пуловий записник під час `flush` може подати довжину, меншу за один сектор.

### Передача файлів без копіювання

`send_file` приймає `AsDriverFile` та `AsDriverSock`, перевіряє, що обидва належать до одного драйвера, і в циклі ініціалізує передавання ядром, доки не буде передано запитану довжину або не буде досягнуто кінця файлу; повертає фактичну кількість переданих байтів.

`send_file_fallback` призначений для передавань, де доступний лише `AsyncWriteRent`: запозичує блоки по 64 КБ із пулу буферів, читає й одразу записує, блок повертається після кожного подавання. Записуваний діапазон кожного читання звужується до запитаного інтервалу, драйвер не читає за його межі.

### Вільні оператори

`read` читає весь файл, `write` перезаписує весь файл, `metadata` читає метадані шляху; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` та `read_dir` відповідають однойменним операціям з каталогами; `list_file_li` повертає лише назви звичайних файлів у каталозі.
