[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_fs

hio динин асинхрондук файл системасы катмары.

Ал бир жолу ачуу, бир жуп ийинди берүү жана бир топ эркин операция менен сактоо механизми дискке болгон бардык талаптарды камтыйт: жылыш боюнча окуу/жазуу, үч деңгээлдүү дайымдуулук, мейкиндикти алдын ала бөлүп берүү, кэшке кеңеш берүү, каталогду жаратуу, атты өзгөртүү жана тизме чыгаруу.

Бут интерфейсте эч бир операциондук системанын шарттуу компиляциясы жок; бир эле чакыруу эске тутуму моделин тең kqueue, io_uring жана IOCP аркаларын тең жетектесе алат.

Ачуу опциялары бир драйверге байланат жана түз `File` кайтараат. `File` ийинди берүү атайын мүнөздөмөсүн ишке ашырат, жалпы жардамчылар конкреттүү драйвер түрүн атоо сүрөтүз колдонуп жетиши мүмкүн.

`DirectBufWriter` каалаган узундуктагы кичине кесиндилерди бүтүндөй секторго бириктирип, буферсиз ачылган файлга жазат. `FileBufReader` жана `FileBufWriter` ар бир жолу буфер пулунан бир гана блок алат, колдонуу токтогондо буферди ээлебей калтырат.

`send_file` файл менен сокет бир эле драйверге таандык болгондо гана ядролук берүүнү баштайт, `send_file_fallback` sendfile болбогон аркалар үчүн пул аркылуу өтмө кызмат көрсөтөт.

Бардык жол параметрлери өз алдынча өмүрлүүлүккө ээ. Кыска өмүрлүү локалдык жолдорду каалаган операцияга түз берүүгө болот, драйвердин колдонуусун узартпай.

## Негизги өзгөчөлүктөр

- Драйвер – контекст: `OpenOpt::new(driver)` драйверди эске тутат, `open` түз `File` кайтараат; `File` бир эле учурда `AsyncReadAtRent`, `AsyncWriteAtRent` жана `AsDriverFile` ишке ашырат, жылыш боюнча окуу курсорду алгакка жылдырбайт, бир нече окуучу бир эле колдунуну бөлүшө алат.
- Үч деңгээлүү синхрондаштыруу: `sync_data` маалыматтарды гана чыгарат, `sync_barrier` метадатаны бирге дискке жазат, `sync_all` түзүлгөн жазма кэшиге чейин жетет (macOS до `F_FULLFSYNC`).
- Секторду автоматтык бириктирүү: `DirectBufWriter` ичинде бир секторго салыштырылган буфер сактайт, бүт сектор толгондо дароо дискке жазат, `flush` учурунда `FlushMode` боюнча акыркы блокту толтурат — ноль менен толтуруу, же баштапкы секторду кайра окуй артындагы байттарды сактап калат. Жылуу жолдо жек жерден бөлүү жок.
- Пул аркылуу агым окуу/жазуу: `FileBufReader` жана `FileBufWriter` [BufPool](https://docs.rs/hio_buf) дан жетишүүчүдөй блок алышат, бошоткондо дароо кайтарышат, бош колдон эсепкө ээлебей калтырат.
- Кесиптеш көз карашсыз нөл кечирүү: `send_file` болгону `SendFileDriver`, `AsDriverFile` жана `AsDriverSock` чектейт, алдымен файл менен сокет бир эле драйверден келгенин текшерет, анан аркага `sendfile`, `SPLICE` же `TransmitFile` баштоого берет; бул пакет ошондуктан эч бир тармак протоколу пакетына көз караш кылбайт.
- Колдоoning сызыктык ээлик: `close` колдоону алып, драйвердин асинхрондук жабылышын күтөт; деструктор болсо `file_drop` аркылуу чакырган потоко синхрондуу түрдө колдоону бошотот — нөл бөлүштүрүү, аткаруучуга көз каранды эмес.

## Модул түзүлүшү

- `src/error.rs`: `FsError` унун `Io`, `Closed`, `InvalidSectorSize`, `DriverMismatch` бутагдары, `Result` алкаштырылышы жана `std::io::Error` га айландыруу.
- `src/opt.rs`: `OpenOpt` чынжырдык куруучу, окуу/жазуу, жаратуу, эксклюзивдүү жаратуу, кесип, кошуп жазуу, түз жазуу, кэшсиз жана укук биттери камтылат.
- `src/file.rs`: `File` ун ачуу, ийинди берүү, толтуруу окуу жана бошотуп жазуу, синхрондаштыруу, кесип, алдын ала бөлүп берүү, кеңеш, метадата жана жабуу.
- `src/op.rs`: Бүт файлды окуу/жазуу жана каталог башкаруу эркин функциялары, драйверди жана жолду кабыл алат.
- `src/buf_io.rs`: `DirectBufWriter`, `FlushMode`, `FileBufReader` жана `FileBufWriter`.
- `src/send_file.rs`: `send_file` жана `send_file_fallback`.
- `examples/fs_direct.rs`: Буферсиз жазуу таптакыр кесиндилерди жазуу, андан кийин пул аркылуу окуучу аркылуу кайра окуп текшерүүнүн толук көрсөтмөсү.

## Колдонуу мисалдары

Төмөндөгү толук иштетүүчү мисал `examples/fs_direct.rs` менен дал келет:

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

### Ачуу

`OpenOpt` унун ар бир ыкмасы куруучуну колдонуп алып кайтарып берет, `open` куруучуну колдонуп ачып жетет. `direct(true)` аркага жеринен буферсиз берүүнү иштетүүнү талап кылат; түзүлгөн жетүү мүмкүндүктү бажкалса ачуу түздөн-түз ийгиликсиз болот, кылым кэшине кайра калтуунун ордуна, чакыруучунун төмөн түзүү бутагы ар дайым жеткиликтүү болот.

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

`raw_opt` негизги `hio_trait::OpenOpt` уну алат, `driver` байланган драйверди алат.

### Ийинди берүү жана сактоо башкаруусу

`File::read_at` жана `write_at` ар бири бир берүү жөнөтөт, чыныгы байт санын жана буферди кайтараат. `read_exact_at` жана `write_all_at` ичинде цикл коюп, ар бир жолу дагы иштелбеген кесиндини эле бир эле буфердин көрүнүшү менен берет, бүт процесс бою байттарды көчүрбөйт.

`sync_data`, `sync_barrier`, `sync_all` үч деңгээлги туруктуулукка туура келет; `set_len` кыскартат же кеңейтет, `allocate` файлды узартпай орун бөлөт, `advise` кирүү режими туурасында билдирет, `stat` метамаалыматты окуйт, `close` колдоону алып бошотулушун күтөт; деструктор болсо `file_drop` аркылуу синхрондуу кайтарып берет, эки жол да дескрипторду жоготпойт.

`File::open` жок эле окуу менен ачат, `File::create` жазып кесип жазат, `File::from_raw` арка аркылуу ачылган колдунуну кабыл алат.

### Секторго жазуу

`DirectBufWriter::new` 4KB секторду колдонот, `with_sector` 4KB тегеректе 2нин каалаан даражасын кабыл алат, мыйзамсыз маани `FsError::InvalidSectorSize` кайтараат.

`write` каалаган узундуктагы кесиндини кабыл алат, бүт сектор толгондо дароо дискке жазат; `flush` акыркы блокту толтурат, андан кийин да жазуу үзөт; `close` толтурат, жетишүүчүдө жазуу узундугуна кесип жабып калтырат. Жазуу ийгиликсиз болсо ал сектор дагы ички жакта убактылуу сакталат, кийинки `write` же `flush` мурун кайра аракет кылат, чакыруучу кайра тапшырбайт.

`flush_mode` толтуруу ыкмасын тандайт: `FlushMode::ZeroPad` гана ноль менен толтурат, `FlushMode::ReadModifyWrite` мурунку секторду кайра окуп, логикалык соңунан кийинки сакталган байттарды коргойт. `sync_on_flush` ар бир дискке жазууну түзүлгөн жазма кэшке чейин жеткизет. `exact_len` файл узундугун логикалык жазуу узундугуна барабар кылат, гана ноль менен толтурууда иштейт — окуу-өзгөртүү-жазуу сектордун аягында сактоо үчүн эле.

### Пул аркылуу агым окуу/жазуу

`FileBufReader::new` 64KB блоктарды колдонот, `with_class` `SizeClass` уну белгилейт. `fill_buf` учурдагы терезени бөлүп берет, `consume` алдыңкы бөлүктү кайтарып берет, `read` жана `read_exact` түз чакыруучунун кесиндисине көчүрөт. Терезе бошоткондо буферди дароо кайтарып берет; `release_idle` дагы окуубаган терезени да буфер пулуна кайтарып берет, жана файл жылышын окуубаган байттарга кайтарат, кийинки окуу аларды кайра алат.

`FileBufWriter::new` жана `with_class` колдонуусу бирдей. `write_all` байттарды пул блогуна убактылуу сактайт, толгондо тапшырат; `flush` калган байттарды тапшырып буферди кайтарып берет. Кыска окуу токтогон жылыштан уланат, `Interrupted` ичинде кайра аракет кылат, буфер блогу себептен кайра алына элек.

Буферсиз файлдар үчүн `DirectBufWriter` коюңуз: пул жазуучусу `flush` учурунда бир сектордон аз узундукту тапшырышы мүмкүн.

### Нөл кечирүү менен файл берүү

`send_file` `AsDriverFile` жана `AsDriverSock` уну кабыл алып, экөө бир эле драйверге таандык экенин текшерип цикл менен ядролук берүүнү баштайт, сураныш узундугу жеткенге же файл аягына жеткенге чейин, чыныгы берилген байт санын кайтараат.

`send_file_fallback` гана `AsyncWriteRent` бар берүүлөр үчүн: 64KB менен буфер пулунан блок алып, окуп жазат, блок ар бир тапшыруудан кийин кайтарылат. Ар бир окуунун жазуу аралыгы сураныш аралыгына тармаланат, драйвер аралыктан тышка окубайт.

### Эркин операциялар

`read` бүт файлды окуйт, `write` бүт файлды жабып жазат, `metadata` жол метадатасын окуйт, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` жана `read_dir` аткаш каталог операцияларына туура келет, `list_file_li` каталогдогу кадимки файлдардын аттарын гана кайтараат.
