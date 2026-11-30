[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

Асинхронен слой на файловата система в hio.

С едно отваряне, двойка позиционни трансфери и набор от свободни операции, покрива всички изисквания на съхранителния двигател към диска: четене и запис по сместване, три нива на персистентност, резервиране на място, подсказки за кеш, създаване на директории, преименуване и изброяване.

Целият интерфейс не съдържа условна компилация по операционна система — същият код задвижва както симулация в памет, така и бекендовете kqueue, io_uring и IOCP.

Параметрите за отваряне се обвързват с конкретен драйвер и връщат директно `File`. `File` имплементира характеристиките за позиционен наем, така че универсалните помощници не трябва да посочват конкретен тип драйвер.

`DirectBufWriter` слива парчета с произволна дължина в цели сектори и ги записва във файл, отворен в небуферизиран режим. `FileBufReader` и `FileBufWriter` заемат по един блок от буферния пул на всяка итерация; когато дескрипторът е в пауза, той вече не задържа буфер.

`send_file` инициира ядрен трансфер само когато файлът и сокът принадлежат на един и същ драйвер; `send_file_fallback` осигурява пул-базиран междинен препуск за бекендове без sendfile.

Всеки пъто-параметър притежава собствен жизнен цикъл. Локални пъто-строки с кратък живот могат да се предадат директно на всяка операция, без да се удължава заемането на драйвера.

## Основни характеристики

- Драйверът е контекст: `OpenOpt::new(driver)` запомня драйвера, `open` връща директно `File`; `File` едновременно имплементира `AsyncReadAtRent`, `AsyncWriteAtRent` и `AsDriverFile` — четене по сместване не напредва курсора, така че няколко читатели могат да споделят едно и също дескриптор.
- Три нива на синхронизация: `sync_data` изчаква само данните, `sync_barrier` изчаква и метаданните на диска, `sync_all` достига записния кеш на устройството (на macOS това е `F_FULLFSYNC`).
- Автоматично сливане на сектори: вътрешно `DirectBufWriter` държи секторно-подравнен буфер; при пълнене на цял сектор той веднага се записва на диск; при `flush` последният блок се допълва според `FlushMode` — нулев комплимент или четене обратно на оригиналния сектор за запазване на неговите крайни байтове. В горещия път няма изделяне от стека.
- Пул-базирани потоково четене и записване: `FileBufReader` и `FileBufWriter` заемат блокове от [BufPool](https://docs.rs/hio_buf) при нужда; след изпразване се връщат, и неактивни дескриптори не заемат памет.
- Нулево копиране без кръстосани зависимости: `send_file` ограничава само `SendFileDriver`, `AsDriverFile` и `AsDriverSock` — първо се валидира, че файлът и сокът идват от един и същ драйвер, после бекендът инициира `sendfile`, `SPLICE` или `TransmitFile`; този пакет съответно не зависи от нито един мрежов протоколен пакет.
- Линейно притежание на дръжката: `close` консумира дръжката и изчака асинхронното затваряне от драйвера; деструкторът я освобождава синхронно в извикващата нишка чрез `file_drop`, без алокации и без зависимост от изпълнителя.

## Модулна структура

- `src/error.rs`: клони на `FsError` — `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch`; псевдоним `Result` и преобразуване към `std::io::Error`.
- `src/opt.rs`: веригов конструктор на `OpenOpt`, покриващ четене и запис, създаване, ексклузивно създаване, изрязване, добавяне, директен запис, заобикаляне на кеш и битове за права.
- `src/file.rs`: отваряне, позиционни трансфери, четене с допълване и записване с изпразване, синхронизация, изрязване, резервиране, подсказки, метаданни и затваряне на `File`.
- `src/op.rs`: свободни функции за четене и записване на цели файлове и управление на директории, приемат драйвер и път.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` и `FileBufWriter`.
- `src/send_file.rs`: `send_file` и `send_file_fallback`.
- `examples/fs_direct.rs`: пълна демонстрация на небуферизирано записване на нечетни парчета и последващо четене обратно чрез пул-базиран читател за проверка.

## Примери за употреба

Следният пълно работещ пример съответства на `examples/fs_direct.rs`:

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

### Отваряне

Всяка метод на `OpenOpt` консумира и връща конструктора; `open` заема конструктора и завършва отварянето. `direct(true)` изисква бекендът да активира нatively небуферизиран трансфер; при невъзможност отварянето се проваля директно, а не се отчайва мълнящо в страничния кеш, така че клонът на извикващата страна винаги е достъпен.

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

`raw_opt` извлича базовия `hio_trait::OpenOpt`, `driver` извлича обвързания драйвер.

### Позиционни трансфери и управление на съхранението

`File::read_at` и `write_at` всеки инициират по един трансфер и връщат действителния брой байтове и буфера. `read_exact_at` и `write_all_at` вътрешно циклят; на всяка итерация се предава на прозорец същия буфер само неизработеният откъс, без копиране на байтове през целия процес.

`sync_data`, `sync_barrier` и `sync_all` съответстват на три нива на перзистентност; `set_len` отрязва или разширява, `allocate` запазва място без да удължава файла, `advise` уведомява за модела на достъп, `stat` чете метаданните, `close` консумира дръжката и изчака освобождаването ѝ; деинституцията я връща синхронно чрез `file_drop` — нито един от двата пътя не изпуска дескриптори.

`File::open` отваря само за четене, `File::create` записва и изрязва, `File::from_raw` поема вече отворен дескриптор на бекенда.

### Секторен запис

`DirectBufWriter::new` използва сектори 4KB; `with_sector` приема всяка степен на 2, не по-малка от 4KB; невалидна стойност връща `FsError::InvalidSectorSize`.

`write` приема парче с произволна дължина; при пълнене на цял сектор той се записва на диск; `flush` допълва последния блок и може да продължи записване; `close` допълва, изрязва до логическата дължина на записването при нужда и затваря. При невъзможен запис, секторът остава временно вътрешно; следващият `write` или `flush` първо го ретраира — извикващата страна не трябва да го подава отново.

`flush_mode` избира начина на допълване: `FlushMode::ZeroPad` прави само нулев комплимент; `FlushMode::ReadModifyWrite` първо чете обратно оригиналния сектор, за да запази запазените байтове след логическия край. `sync_on_flush` кара всяко записване да достигне записния кеш на устройството. `exact_len` прави дължината на файла равна на логическата дължина на записване; действа само при нулев комплимент — четенето-промяната-записването съществува точно за запазване на края на сектора.

### Пул-базирани потоково четене и записване

`FileBufReader::new` използва блокове 64KB; `with_class` посочва `SizeClass`. `fill_buf` дава текущия прозорец; `consume` връща префикса; `read` и `read_exact` директно копират в парчето на извикващата страна. При изпразване на прозореца буферът се връща веднага; `release_idle` връща и неизпразнените прозорци в пула и откатва файловото сместване до нечетените байтове — следващото четене ги взима отново.

`FileBufWriter::new` и `with_class` имат същата употреба. `write_all` временно съхранява байтовете в пул-блок; при пълнене се подава на диска; `flush` подава остатъка и връща буфера. Кратко четене продължава от спрялото сместване; `Interrupted` се ретраира вътрешно и пул-блокът не се взема отново.

За небуферизирани файлове използвайте `DirectBufWriter`: пул-базираният писател при `flush` може да подаде дължина, по-малка от сектор.

### Нулево-копиране прехвърляне на файлове

`send_file` приема `AsDriverFile` и `AsDriverSock`; след валидация, че и двата принадлежат на един и същ драйвер, циклично инициира ядрени трансфери, докато заявената дължина се прехвърли или се достигне края на файла, и връща действителния брой прехвърлени байтове.

`send_file_fallback` е насочен към трансфери с само `AsyncWriteRent`: на 64KB се заемат блокове от пула, четеното се записва веднага, и блокът се връща след всяко подаване. Записваемият обхват на всяко четене се стеснява до заявения интервал — драйверът не чете извън него.

### Свободни операции

`read` чете целия файл, `write` покрива целия файл, `metadata` чете метаданните по пътя, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` и `read_dir` съответстват на еднотипните директорни операции; `list_file_li` връща само имената на редовните файлове в директорията.
