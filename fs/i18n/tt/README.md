[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

hio асинхрон файл системасы катылмы.

Бер ачылу, бер пар офс буенча тапшыру һәм ирекле операцияләр тупланмасы аша ул саклау движиге тарафыннан дискка барлык таләпләрне каплый: офс буенча уку-язу, өч дәрәҗәле даимилек, җир бүлендерү, кэш киңәшләре, каталагы тудыру, исемнән алыштыру һәм исемлек алу.

Бөтен интерфейста бер дә OS шартлы компиляция юк, бер үк чакыру җәд модельләштерүен дә, kqueue, io_uring һәм IOCP backendнәрне дә этерә ала.

Ачылу опцияләре драйверга бәйләнгән һәм турыдан-туры `File` кайтара. `File` офс буенча ияртеп алу трейтын гамәлгә аша, гомуми ярдәмчеләр конкрет драйвер тибын белдерергә кирәк түгел.

`DirectBufWriter` иреле озынлыктагы кечкенә фрагментларны тулы секторларга җыя һәм буферсыз ачылган файлга яза. `FileBufReader` һәм `FileBufWriter` һәр тапшыруда буфер пулыннан бары тик бер блок ала, кулланма буш та булганда буфер тотылмый.

`send_file` файл һәм сокет бер үк драйверга табынганда гына ядро тапшыруын башлый, `send_file_fallback` sendfile юк backend өчен пулланган ара аша тапшыру бирә.

Барлык юл параметры үз тормыш озынлыгына ия. Кыска тормышлы локаль юлларны теләсә кайсы операциягә бирергә мөмкин, драйвер ияртендәрен озыннытмасы.

## Төп үзенчәлекләр

- Драйвер контекст буларак: `OpenOpt::new(driver)` драйверне хәтерли, `open` турыдан-туры `File` кайтара; `File` бер үк вакытта `AsyncReadAtRent`, `AsyncWriteAtRent` һәм `AsDriverFile` трейтларын гамәлгә аша, офс буенча уку курсорны алга этерми, берничә укучы бер үк кулланманы уртак куллана ала.
- Өч дәрәҗәле синхронлашу: `sync_data` бары тик мәгълүматны җыя, `sync_barrier` метамәгълүматны да дискка куйдыра, `sync_all` җайбарыш язу кэше аша бара (macOS-та `F_FULLFSYNC`).
- Секторларны автоматик тоташтыру: `DirectBufWriter` эчендә секторга тиешле буфер тота, тулы сектор язгач җыелмый буферга куйдыра, `flush` чакты `FlushMode` буенча соңгы блокны тулыландыра — нуль белән тоташтыра яки башлангыч секторны кайта укып, аның очындагы битләрне саклый. Тиз юлда җәд бүлендерү юк.
- Пулланган агымчан уку-язу: `FileBufReader` һәм `FileBufWriter` [BufPool](https://docs.rs/hio_buf) дан таләп буенча блок ала, бушатылса кайтарыла, торып торучы кулланма җәд тотмый.
- Чәчмә тәэсирсез нуль кичерү: `send_file` бары тик `SendFileDriver`, `AsDriverFile` һәм `AsDriverSock` чикләүләрен тота, файл белән сокет бер үк драйвердан килүен тикшереп, аннары backend-кә `sendfile`, `SPLICE` яки `TransmitFile` китерү өчен бирә; бу пакет шуңа күрә бер дә сеть протоколы пакетларга тәэсир итми.
- Дескрипторның сызыкча иялек: `close` дескрипторны үзенә ала һәм драйверның асинхрон ябылуын көтә; деструктор исә `file_drop` аша чакыру потогында дескрипторны синхрон рәвештә иреккә бирә, нуль бүленеш, шулай ук башкаручыга бәйле түгел.

## Модуль төзелеше

- `src/error.rs`: `FsError`ның `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch` тармаклары, `Result` алиас һәм `std::io::Error`-га әйләнештерү.
- `src/opt.rs`: `OpenOpt` чылбырлы төзүче, уку-язу, тудыру, эксклюзив тудыру, кисеп кысыру, өстәү, турыдан-туры язу, кэшсез һәм хокук битләре каплый.
- `src/file.rs`: `File` ачылдыру, офс буенча тапшыру, тутыру уку һәм бушату язу, синхронлашу, кисеп кысыру, бүлендерү, киңәш, метамәгълүмат һәм ябу.
- `src/op.rs`: Тулы файл уку-язу һәм каталог башкару ирекле функцияләре, драйвер һәм юл кабул итә.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` һәм `FileBufWriter`.
- `src/send_file.rs`: `send_file` һәм `send_file_fallback`.
- `examples/fs_direct.rs`: Буферсыз язуда так калдыклар, аннары пулланган укучы белән кайта укып тикшерү тулы демонстрациясе.

## Куллану мисаллары

Түбәндәге тулы эшләүче мисал `examples/fs_direct.rs`-ка тиеш:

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

### Ачылдыру

`OpenOpt`ның һәр методы төзүчене куллана һәм кайтара, `open` төзүчедән ияртеп ачылдыруны тәмамлый. `direct(true)` backendнан буферсыз тапшыруны ирештерүне таләп итә; җайбарыш башармаса, ачылдыру турыдан-туры киметә, кызганычсыз язу кэше артына киметми, чакыручының киметү тармагы һәрвакыт ирешкечле.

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

`raw_opt` тирәндәге `hio_trait::OpenOpt` ала, `driver` бәйләнгән драйвер ала.

### Офс буенча тапшыру һәм саклау идарәсе

`File::read_at` һәм `write_at` һәрберсе бер тапшыру башлый, факти битләр санын һәм буферне кайтара. `read_exact_at` һәм `write_all_at` эчтә цикл итеп, һәр тапшыруда башкарылмаган фрагментны бер үк буфер карашына бирә, бөтен процесста битләр килтәргә килми.

`sync_data`, `sync_barrier`, `sync_all` даими саклыкның өч дәрәҗәсенә туры килә; `set_len` файлны кыскарта яки озайта, `allocate` урны бүлә, ләкин файлны озайтмый, `advise` керү режимы турында киңәш бирә, `stat` метамәгълүматны укый, `close` дескрипторны үзенә ала һәм аның иреккә бирелүен көтә; деструктор `file_drop` аша дескрипторны синхрон рәвештә кире бирә, ике юл да дескрипторны югалтмый.

`File::open` укып тикләгәнчә ача, `File::create` язучы һәм кисеп кысып, `File::from_raw` backend буенча ачылган кулланманы ала.

### Сектор язу

`DirectBufWriter::new` 4KB сектор куллана, `with_sector` 4KB дан зуррак һәр 2 җәяе кабул итә, хатали кыйммәт `FsError::InvalidSectorSize` кайтара.

`write` иреле озынлыктагы фрагмент кабул итә, тулы сектор язмасы куйдыра; `flush` соңгы блокны тулыландыра, аннан соң дәвам итеп язу мөмкин; `close` тулыландыра, кирәк булса язу озынлыгына кыса һәм яба. Язу алмасы калганда, бу сектор эчтә саклана, киләсе `write` яки `flush` алдан тәгәрәргә бирә, чакыручы кабат тапшыру мөмкинлеге юк.

`flush_mode` тулыландыру ысулын сайлый: `FlushMode::ZeroPad` бары тик нуль тоташтыру, `FlushMode::ReadModifyWrite` башлангыч секторны кайта укый, логик очыннан соңгы битләрне саклый. `sync_on_flush` һәр куйдыруны җайбарыш язу кэше аша этәргә күне. `exact_len` файл озынлыгын логик язу озынлыгына тиеш итә, бары тик нуль тоташтыруда эшли — уку-үзгәртү-язу сектор очын саклау өчен генә.

### Пулланган агымчан уку-язу

`FileBufReader::new` 64KB блок куллана, `with_class` `SizeClass` билгели. `fill_buf` азым терәзәне ала, `consume` алдангы өлешне кайтара, `read` һәм `read_exact` турыдан-туры чакыручы фрагментына килтәргә бирә. Терәзә бушатылса, буфер дәрә кайтарыла; `release_idle` укылмаган терәзәне дә буфер пулына кайтара, һәм файл офсын укылмаган битләргә кире кайтара, киләсе уку аларны кабат ала.

`FileBufWriter::new` һәм `with_class` бер үк рәвештә кулланыла. `write_all` битләрне пул блокларына саклый, тулы булса куйдыра; `flush` калган битләрне куйдыра һәм буферне кайтара. Кыска уку туктаган офстан дәвам итә, `Interrupted` эчтә тәгәрәргә бирә, буфер блоклары кабат кайтарылмый.

Буферсыз файл өчен `DirectBufWriter` кулланыгыз: пулланган язучы `flush` чакты сектор озынлыгында китерелмәгән куйдыру мөмкинлеге.

### Нуль кичерү белән файл тапшыру

`send_file` `AsDriverFile` һәм `AsDriverSock` кабул итә, икесенең бер үк драйверга табынуын тикшереп, ядро тапшыруларын циклда башлый, таләп озынлыгы җиткәнчә яки файл ахырына очрыйынча, факти тапшырылган битләр санын кайтара.

`send_file_fallback` бары тик `AsyncWriteRent` булган тапшыру өчен: 64KB дан буфер пулыннан блок ала, укып яздыра, блок һәр куйдырудан соң кайтарыла. Һәр укуда язылыш мөмкинлеге таләп интервалына тармаса, драйвер интервалдан тыш укып килми.

### Ирекле операцияләр

`read` бөтен файлны укый, `write` бөтен файлны яңарта, `metadata` юл метамәгълүмат ала, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` һәм `read_dir` бер үк исемле каталог операцияләренә тиеш, `list_file_li` бары тик каталог астындагы гадәти файл исемнәрен кайтара.
