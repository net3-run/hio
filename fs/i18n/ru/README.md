[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

Асинхронный файловый уровень hio.

Один вызов открытия, пара позиционных передач и набор свободных операций покрывают все требования storage-движка к диску: чтение и запись по смещению, три уровня персистентности, резервирование пространства, подсказки кэша, создание каталогов, переименование и листинг.

Ни один элемент интерфейса не содержит условной компиляции по ОС: один и тот же вызов управляет как in-memory симуляцией, так и бэкендами kqueue, io_uring и IOCP.

Параметры открытия привязываются к конкретному драйверу и сразу возвращают `File`. `File` реализует черту позиционной аренды, поэтому общие помощники не обязаны указывать конкретный тип драйвера.

`DirectBufWriter` собирает фрагменты произвольной длины в целые сектора и записывает их в файл, открытый без буферизации. `FileBufReader` и `FileBufWriter` каждый раз берут из пула буферов один блок; при приостановке использования дескриптор больше не удерживает буфер.

`send_file` инициирует передачу через ядро только тогда, когда файл и сокет принадлежат одному драйверу; `send_file_fallback` обеспечивает пулевую пересылку для бэкендов без sendfile.

Каждый параметр пути имеет собственный срок жизни. Локальный путь с коротким сроком жизни можно передать в любую операцию без необходимости продлевать заимствование драйвера.

## Ключевые особенности

- Драйвер как контекст: `OpenOpt::new(driver)` запоминает драйвер, `open` сразу возвращает `File`; `File` одновременно реализует `AsyncReadAtRent`, `AsyncWriteAtRent` и `AsDriverFile` — чтение по смещению не двигает курсор, несколько читателей могут делить один дескриптор.
- Три уровня синхронизации: `sync_data` выгружает только данные, `sync_barrier` записывает вместе с метаданными, `sync_all` проходит до кэша записи устройства (на macOS — `F_FULLFSYNC`).
- Автоматическая сборка секторов: внутри `DirectBufWriter` хранится sector-aligned буфер; заполненный до целого сектора он сразу выгружается на диск. При `flush` последний блок дописывается согласно `FlushMode` — нулями или чтением исходного сектора для сохранения хвостовых байтов. В горячем пути отсутствуют аллокации в куче.
- Пулевое потоковое чтение/запись: `FileBufReader` и `FileBufWriter` берут блоки из [BufPool](https://docs.rs/hio_buf) по мере необходимости, освобождают их сразу после опустошения; неиспользуемый дескриптор не занимает память.
- Нулевая копия без перекрёстных зависимостей: `send_file` требует лишь `SendFileDriver`, `AsDriverFile` и `AsDriverSock`; сначала проверяется, что файл и сокет принадлежат одному драйверу, затем бэкенду поручается запуск `sendfile`, `SPLICE` или `TransmitFile`; в результате данный пакет не зависит ни от каких сетевых протокольных пакетов.
- Линейное владение дескриптором: `close` потребляет дескриптор и ожидает асинхронного закрытия драйвером; деструкция через `file_drop` синхронно освобождает дескриптор в потоке вызова — без выделений и без зависимости от исполнителя.

## Структура модулей

- `src/error.rs`: ветви `FsError` — `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch`, псевдоним `Result` и конвертация в `std::io::Error`.
- `src/opt.rs`: цепной билдер `OpenOpt`, покрывающий чтение/запись, создание, эксклюзивное создание, усечение, дозапись, прямой ввод-вывод, обход кэша и биты прав.
- `src/file.rs`: открытие `File`, позиционные передачи, чтение с заполнением и запись с освобождением, синхронизация, усечение, резервирование, подсказки, метаданные и закрытие.
- `src/op.rs`: свободные функции для чтения/записи целого файла и управления каталогами; принимают драйвер и путь.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` и `FileBufWriter`.
- `src/send_file.rs`: `send_file` и `send_file_fallback`.
- `examples/fs_direct.rs`: полный пример — небуферизованная запись нечётных фрагментов с последующим чтением и проверкой через пулевого читателя.

## Примеры использования

Приведённый ниже полностью выполняемый пример соответствует `examples/fs_direct.rs`:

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

## Интерфейс

### Открытие

Каждый метод `OpenOpt` потребляет и возвращает билдер; `open` заимствует билдер для выполнения открытия. `direct(true)` требует от бэкенда нативно включить небуферизованный ввод-вывод; при невозможности со стороны устройства открытие сразу терпит неудачу, а не молча откатывается на page cache — ветка деградации у вызывающего кода всегда достижима.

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

`raw_opt` извлекает базовый `hio_trait::OpenOpt`, `driver` — связанный драйвер.

### Позиционные передачи и управление хранилищем

`File::read_at` и `write_at` инициируют по одной передаче, возвращая фактическое число байтов и буфер. `read_exact_at` и `write_all_at` циклируют внутри: каждый раз в просмотр того же буфера передаётся лишь непереработанный фрагмент — без копирования байтов.

`sync_data`, `sync_barrier`, `sync_all` соответствуют трём уровням персистентности; `set_len` обрывает или расширяет, `allocate` резервирует пространство без удлинения файла, `advise` сообщает режим доступа, `stat` читает метаданные, `close` потребляет дескриптор и ожидает его освобождения; деструкция через `file_drop` синхронно возвращает ресурс — ни одна из двух ветвей не приводит к утечке дескриптора.

`File::open` открывает в режиме только для чтения, `File::create` открывает на запись с усечением, `File::from_raw` принимает уже открытый бэкендом дескриптор.

### Запись секторов

`DirectBufWriter::new` использует сектор 4 КБ; `with_sector` принимает любую степень двойки не менее 4 КБ, некорректное значение возвращает `FsError::InvalidSectorSize`.

`write` принимает срез произвольной длины; заполненный до конца сектор сразу выгружается на диск. `flush` дополняет последний блок, после чего запись можно продолжить; `close` дополняет, при необходимости усекает до фактической длины записи и закрывает. При ошибке записи сектор остаётся во внутреннем буфере — следующий `write` или `flush` сначала повторит попытку, повторная отправка со стороны вызывающего кода не требуется.

`flush_mode` выбирает способ дополнения: `FlushMode::ZeroPad` — только нулевая дозапись; `FlushMode::ReadModifyWrite` — сначала читает исходный сектор, сохраняя байты после логического конца. `sync_on_flush` включает синхронизацию кэша записи устройства при каждой выгрузке. `exact_len` приравнивает длину файла к логической длине записи — действует только при нулевой дозаписи: read-modify-write изначально предназначен для сохранения хвоста сектора.

### Пулевое потоковое чтение/запись

`FileBufReader::new` использует блоки по 64 КБ; `with_class` задаёт `SizeClass`. `fill_buf` выдаёт текущее окно, `consume` возвращает префикс; `read` и `read_exact` копируют непосредственно в срез вызывающего кода. Полностью прочитанное окно немедленно возвращает буфер; `release_idle` возвращает в пул и непрочитанные окна, откатывая смещение файла на непрочитанные байты — при следующем чтении они будут получены заново.

Использование `FileBufWriter::new` и `with_class` аналогично. `write_all` временно хранит байты в блоке пула и отправляет его при заполнении; `flush` отправляет оставшиеся байты и возвращает буфер. Короткое чтение возобновляется с остановившегося смещения; `Interrupted` переисполняется внутри, блок пула при этом не заимствуется заново.

Для небуферизованных файлов используйте `DirectBufWriter`: пулевой писатель при `flush` может отправить длину меньше сектора.

### Передача файла без копирования

`send_file` принимает `AsDriverFile` и `AsDriverSock`; после проверки, что оба принадлежат одному драйверу, циклически инициирует передачу через ядро до отправки запрошенного объёма или достижения конца файла, возвращая фактическое число переданных байтов.

`send_file_fallback` предназначен для транспортов, имеющих лишь `AsyncWriteRent`: блоки по 64 КБ берутся из пула, читаются и сразу записываются; блок возвращается после каждой отправки. Диапазон чтения при каждом акте сужается до запрошенного интервала — драйвер не читает за его пределы.

### Свободные операции

`read` читает весь файл, `write` перезаписывает весь файл, `metadata` читает метаданные пути; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` и `read_dir` соответствуют одноимённым операциям каталогов; `list_file_li` возвращает только имена обычных файлов в каталоге.
